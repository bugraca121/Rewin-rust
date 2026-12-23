//! Google OAuth for installed apps. All network I/O runs in the disposable social worker.
use crate::{
    cloud::{Client, dpapi, owner},
    youtube,
};
use anyhow::{Context, Result, bail, ensure};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use rewin_social::{digest, secret};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File},
    io::{BufRead, BufReader, Read, Seek, SeekFrom, Write},
    net::TcpListener,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};
use url::Url;

const SCOPE: &str = "https://www.googleapis.com/auth/youtube.upload";
const INSERT: &str = "https://www.googleapis.com/upload/youtube/v3/videos?uploadType=resumable&part=snippet,status&notifySubscribers=false";
const UNAVAILABLE: &str =
    "YouTube bağlantısı henüz etkin değil. Şimdilik bağlantı yapıştırarak paylaşabilirsin.";
const AGAIN: &str = "YouTube erişimi sona erdi. Hesabını tekrar bağla.";
pub const PROGRESS: &str = "youtube.progress";

#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Privacy {
    #[default]
    Unlisted,
    Public,
    Private,
}

#[derive(Serialize, Deserialize)]
pub enum Action {
    Connect {
        state: String,
        verifier: String,
    },
    Disconnect,
    Upload {
        description: String,
        privacy: Privacy,
        feed: bool,
    },
}
// Only the public desktop identifier crosses the Rewin API. Endpoints are fixed here.
fn validate_id(id: &str) -> Result<&str> {
    let name = id
        .strip_suffix(".apps.googleusercontent.com")
        .context(UNAVAILABLE)?;
    ensure!(
        (6..=161).contains(&name.len())
            && name.as_bytes()[0].is_ascii_digit()
            && name
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"-_".contains(&b)),
        UNAVAILABLE
    );
    Ok(id)
}
pub(crate) fn desktop_id(rows: &Value) -> Result<&str> {
    let rows = rows.as_array().context(UNAVAILABLE)?;
    ensure!(rows.len() == 1, UNAVAILABLE);
    validate_id(rows[0]["client_id"].as_str().context(UNAVAILABLE)?)
}

fn account(root: &Path) -> Result<PathBuf> {
    Ok(root.join(format!("yt-{}.bin", owner(root)?)))
}
pub fn connected(root: &Path) -> bool {
    account(root).is_ok_and(|p| p.is_file())
}
fn store(path: &Path, v: &impl Serialize) -> Result<()> {
    let tmp = path.with_extension("tmp");
    fs::write(&tmp, dpapi(serde_json::to_vec(v)?, true)?)?;
    fs::rename(tmp, path)?;
    Ok(())
}
fn load<T: serde::de::DeserializeOwned>(path: &Path) -> Result<T> {
    Ok(serde_json::from_slice(&dpapi(fs::read(path)?, false)?)?)
}
#[derive(Serialize, Deserialize)]
struct Grant {
    client: String,
    refresh: String,
    generation: String,
}

fn challenge(verifier: &str) -> String {
    URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()))
}
fn redirect(port: u16) -> String {
    format!("http://127.0.0.1:{port}/")
}
impl Action {
    pub fn connect() -> Self {
        Self::Connect {
            state: secret(),
            verifier: secret(),
        }
    }
    // Launch from the main process so a newly started browser never joins the worker's kill-on-close job.
    pub fn open_browser(&self, root: &Path, h: windows_sys::Win32::Foundation::HWND) -> Result<()> {
        if let Self::Connect { state, verifier } = self {
            let file = root.join(format!("oauth-{state}.port"));
            if !file.exists() {
                return Ok(());
            }
            let (port, client_id): (u16, String) = serde_json::from_slice(&fs::read(&file)?)?;
            fs::remove_file(file)?;
            let mut url = Url::parse("https://accounts.google.com/o/oauth2/v2/auth")?;
            url.query_pairs_mut().extend_pairs([
                ("client_id", validate_id(&client_id)?),
                ("redirect_uri", &redirect(port)),
                ("scope", SCOPE),
                ("response_type", "code"),
                ("state", state),
                ("code_challenge", &challenge(verifier)),
                ("code_challenge_method", "S256"),
                ("access_type", "offline"),
                ("prompt", "select_account consent"),
            ]);
            crate::ui::open(h, Path::new(url.as_str()))
                .context("Google için tarayıcı açılamadı.")?;
        }
        Ok(())
    }
}
fn callback(request: &str, port: u16, state: &str) -> Option<Result<String>> {
    let mut lines = request.lines();
    let mut first = lines.next()?.split_whitespace();
    let method = first.next()?;
    let query = first.next()?.strip_prefix("/?")?;
    if method != "GET"
        || !lines.any(|l| {
            l.split_once(':').is_some_and(|(k, v)| {
                k.eq_ignore_ascii_case("host") && v.trim() == format!("127.0.0.1:{port}")
            })
        })
    {
        return None;
    }
    let mut valid = false;
    let mut code = None;
    for (k, v) in url::form_urlencoded::parse(query.as_bytes()) {
        match k.as_ref() {
            "state" => valid = v == state,
            "code" if !v.is_empty() => code = Some(v.into_owned()),
            _ => (),
        }
    }
    valid.then(|| code.context("Google izni verilmedi."))
}
fn authorize(root: &Path, state: &str, client_id: &str) -> Result<(String, String)> {
    ensure!(
        state.len() == 64 && state.bytes().all(|b| b.is_ascii_hexdigit()),
        "Geçersiz oturum."
    );
    let server = TcpListener::bind(("127.0.0.1", 0))?;
    server.set_nonblocking(true)?;
    let port = server.local_addr()?.port();
    let path = root.join(format!("oauth-{state}.port"));
    fs::write(
        path.with_extension("tmp"),
        serde_json::to_vec(&(port, client_id))?,
    )?;
    fs::rename(path.with_extension("tmp"), &path)?;
    let begin = Instant::now();
    while begin.elapsed() < Duration::from_secs(180) {
        let (mut s, _) = match server.accept() {
            Ok(v) => v,
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                std::thread::sleep(Duration::from_millis(100));
                continue;
            }
            Err(e) => return Err(e.into()),
        };
        s.set_nonblocking(false)?;
        s.set_read_timeout(Some(Duration::from_secs(2)))?;
        s.set_write_timeout(Some(Duration::from_secs(2)))?;
        let mut reader = BufReader::new((&s).take(16384));
        let mut req = String::new();
        while let Ok(1..) = reader.read_line(&mut req) {
            if req.ends_with("\r\n\r\n") {
                break;
            }
        }
        let Some(code) = callback(&req, port, state) else {
            continue;
        };
        let _=s.write_all(concat!("HTTP/1.1 200 OK\r\nContent-Type: text/plain; charset=utf-8\r\n",
            "Cache-Control: no-store\r\nReferrer-Policy: no-referrer\r\nConnection: close\r\n\r\n",
            "Bu sekmeyi kapatabilirsin. Sonucu görmek için Rewin’e dön.").as_bytes());
        return Ok((code?, redirect(port)));
    }
    let _ = fs::remove_file(path);
    bail!("Google onayı zaman aşımına uğradı. Tekrar bağlan.")
}
fn form(pairs: &[(&str, &str)]) -> String {
    url::form_urlencoded::Serializer::new(String::new())
        .extend_pairs(pairs)
        .finish()
}
type Response = ureq::http::Response<ureq::Body>;
fn body(res: &mut Response) -> Result<Value> {
    Ok(serde_json::from_slice(
        &res.body_mut().with_config().limit(131072).read_to_vec()?,
    )?)
}
fn token(client: &Client, client_id: &str, fields: &[(&str, &str)], path: &Path) -> Result<Value> {
    let mut params = json!({"client_id":validate_id(client_id)?});
    for &(key, val) in fields {
        params[key] = json!(val);
    }
    let v = client.youtube_token(params)?;
    if v["error"] == "invalid_grant" {
        if fields.contains(&("grant_type", "refresh_token")) {
            let _ = fs::remove_file(path);
        }
        bail!(AGAIN)
    }
    ensure!(
        v.get("error").is_none(),
        "Google erişimi alınamadı. Hesabı yeniden bağla."
    );
    Ok(v)
}
pub fn link(root: &Path, client: &Client, action: &Action, client_id: Option<&str>) -> Result<()> {
    let path = account(root)?;
    match action {
        Action::Connect { state, verifier } => {
            let id = client_id.context(UNAVAILABLE)?;
            let (code, redirect) = authorize(root, state, id)?;
            let v = token(
                client,
                id,
                &[
                    ("grant_type", "authorization_code"),
                    ("code", &code),
                    ("redirect_uri", &redirect),
                    ("code_verifier", verifier),
                ],
                &path,
            )?;
            let refresh = v["refresh_token"]
                .as_str()
                .filter(|v| !v.is_empty())
                .context("Kalıcı izin alınamadı. Tekrar bağlan.")?
                .to_owned();
            store(
                &path,
                &Grant {
                    client: id.to_owned(),
                    refresh,
                    generation: secret(),
                },
            )?;
        }
        Action::Disconnect => {
            let grant = load::<Grant>(&path);
            fs::remove_file(path)?;
            let revoked = grant.is_ok_and(|g| {
                client
                    .agent
                    .post("https://oauth2.googleapis.com/revoke")
                    .header("Content-Type", "application/x-www-form-urlencoded")
                    .send(form(&[("token", &g.refresh)]))
                    .is_ok_and(|r| r.status().is_success())
            });
            ensure!(
                revoked,
                "Yerel bağlantı kaldırıldı. Google Hesabı → Bağlantılar bölümünden izni de kaldır."
            );
        }
        _ => bail!("Geçersiz işlem."),
    }
    Ok(())
}

fn metadata(title: &str, description: &str, privacy: Privacy) -> Result<Value> {
    ensure!(
        !title.trim().is_empty()
            && !title.chars().any(char::is_control)
            && !title.contains(['<', '>'])
            && !description.contains(['<', '>']),
        "Başlık gir. Başlık ve açıklamada < veya > kullanma."
    );
    Ok(json!({"snippet":{"title":title,"description":description},
        "status":{"privacyStatus":privacy}}))
}
fn valid_session(s: &str) -> bool {
    Url::parse(s).is_ok_and(|u| {
        u.scheme() == "https"
            && u.username().is_empty()
            && u.password().is_none()
            && u.port().is_none()
            && matches!(
                u.host_str(),
                Some(
                    "www.googleapis.com"
                        | "youtube.googleapis.com"
                        | "upload.youtube.googleapis.com"
                )
            )
            && u.path() == "/upload/youtube/v3/videos"
    })
}
fn response_id(v: &Value, privacy: Privacy) -> Result<String> {
    let id = v["id"]
        .as_str()
        .filter(|s| youtube::valid(s))
        .context("Video kimliği alınamadı. YouTube Studio’yu kontrol et.")?;
    let status = &v["status"];
    ensure!(
        matches!(
            status["uploadStatus"].as_str(),
            Some("uploaded" | "processed")
        ),
        "YouTube yüklemeyi onaylamadı. Studio’yu kontrol et."
    );
    ensure!(
        status["privacyStatus"] == json!(privacy),
        "Görünürlük eşleşmedi. Rewin’de paylaşılmadı. Studio’da {id} videosunu kontrol et."
    );
    ensure!(
        privacy == Privacy::Private || status["embeddable"] != false,
        "YouTube yerleştirmeyi engelledi. Studio’da izin verip bağlantıyı paylaş."
    );
    Ok(id.to_owned())
}
fn youtube_error(r: &mut Response) -> anyhow::Error {
    let code = r.status().as_u16();
    let data = body(r).unwrap_or_default();
    let reason = data
        .pointer("/error/errors/0/reason")
        .and_then(Value::as_str)
        .unwrap_or("");
    let message = match reason {
        "quotaExceeded" | "dailyLimitExceeded" | "uploadLimitExceeded" => {
            "YouTube yükleme sınırına ulaşıldı. Daha sonra tekrar dene."
        }
        "youtubeSignupRequired" | "channelNotFound" => {
            "Önce bu Google hesabında bir YouTube kanalı oluştur."
        }
        "accessNotConfigured" => {
            "Rewin’in YouTube bağlantısı kullanılamıyor. Daha sonra tekrar dene."
        }
        _ if code == 401 => AGAIN,
        _ => "YouTube yüklemeyi tamamlamadı. Kanal izinlerini kontrol et ve tekrar dene.",
    };
    anyhow::anyhow!("{message} ({code})")
}
#[derive(Serialize, Deserialize)]
enum Transfer {
    Session(String),
    Finished(String),
}
pub struct Uploaded {
    pub id: String,
    pub receipt: PathBuf,
}
const CHUNK: u64 = 8 * 1024 * 1024;
struct TransferClient<'a> {
    agent: &'a ureq::Agent,
    bearer: String,
    len: u64,
}
impl TransferClient<'_> {
    fn start(&self, data: &Value) -> Result<String> {
        let mut r = self
            .agent
            .post(INSERT)
            .header("Authorization", &self.bearer)
            .header("Content-Type", "application/json; charset=UTF-8")
            .header("X-Upload-Content-Type", "video/mp4")
            .header("X-Upload-Content-Length", self.len.to_string())
            .send(serde_json::to_vec(data)?)
            .context("YouTube yükleme oturumu başlatılamadı.")?;
        if !r.status().is_success() {
            return Err(youtube_error(&mut r));
        }
        let location = r
            .headers()
            .get("location")
            .and_then(|s| s.to_str().ok())
            .filter(|s| valid_session(s))
            .context("YouTube yükleme adresi doğrulanamadı.")?;
        Ok(location.to_owned())
    }
    fn stream(
        &self,
        url: &str,
        mut file: impl Read + Seek,
        resume: bool,
        privacy: Privacy,
        mut progress: impl FnMut(u8),
    ) -> Result<Option<String>> {
        let mut offset = 0;
        let mut query = resume;
        loop {
            let count = if query {
                0
            } else {
                (self.len - offset).min(CHUNK)
            };
            let range = if query {
                format!("bytes */{}", self.len)
            } else {
                format!("bytes {offset}-{}/{}", offset + count - 1, self.len)
            };
            file.seek(SeekFrom::Start(offset))?;
            let mut bytes = (&mut file).take(count);
            let put = self
                .agent
                .put(url)
                .header("Authorization", &self.bearer)
                .header("Content-Type", "video/mp4")
                .header("Content-Length", count.to_string())
                .header("Content-Range", range);
            let mut r = if query {
                put.send_empty()
            } else {
                put.send(ureq::SendBody::from_reader(&mut bytes))
            }
            .context("Yükleme kesildi. Aynı ayarlarla tekrar paylaşarak devam et.")?;
            match r.status().as_u16() {
                200 | 201 => return response_id(&body(&mut r)?, privacy).map(Some),
                404 | 410 => return Ok(None),
                308 => {
                    let next = match r.headers().get("range") {
                        None => 0,
                        Some(range) => range
                            .to_str()?
                            .strip_prefix("bytes=0-")
                            .and_then(|s| s.parse::<u64>().ok())
                            .and_then(|n| n.checked_add(1))
                            .context("YouTube yükleme aralığı okunamadı.")?,
                    };
                    ensure!(
                        next < self.len && (query || (next > offset && next <= offset + count)),
                        "Aktarım beklemede. Biraz sonra tekrar dene."
                    );
                    query = false;
                    offset = next;
                    progress((offset.saturating_mul(100) / self.len) as u8);
                }
                _ => return Err(youtube_error(&mut r)),
            }
        }
    }
}
pub fn upload(
    root: &Path,
    client: &Client,
    source: &Path,
    title: &str,
    description: &str,
    privacy: Privacy,
) -> Result<Uploaded> {
    let path = account(root)?;
    let grant: Grant = load(&path).context(AGAIN)?;
    validate_id(&grant.client)?;
    let data = metadata(title, description, privacy)?;
    let file = File::open(source)?;
    let info = file.metadata()?;
    let len = info.len();
    ensure!(len > 0, "Klip boş.");
    let key = digest(&format!(
        "{}|{:?}|{:?}|{len}|{data}",
        grant.generation,
        source,
        info.modified()?
    ));
    let receipt = root.join(format!("transfer-{key}.bin"));
    let previous = if receipt.exists() {
        Some(load::<Transfer>(&receipt)?)
    } else {
        None
    };
    if let Some(Transfer::Finished(id)) = previous {
        ensure!(youtube::valid(&id), "Video kimliği geçersiz.");
        return Ok(Uploaded { id, receipt });
    }
    let v = token(
        client,
        &grant.client,
        &[
            ("grant_type", "refresh_token"),
            ("refresh_token", &grant.refresh),
        ],
        &path,
    )?;
    let access = v["access_token"].as_str().context(AGAIN)?;
    let client = TransferClient {
        agent: &client.agent,
        bearer: format!("Bearer {access}"),
        len,
    };
    let resume = previous.is_some();
    let url = if let Some(Transfer::Session(url)) = previous {
        ensure!(valid_session(&url), "Geçersiz YouTube oturumu.");
        url
    } else {
        let url = client.start(&data)?;
        store(&receipt, &Transfer::Session(url.clone()))?;
        url
    };
    let mut shown = 0;
    let Some(id) = client.stream(&url, file, resume, privacy, |percent| {
        if percent > shown {
            let _ = fs::write(root.join(PROGRESS), [percent]);
            shown = percent;
        }
    })?
    else {
        fs::remove_file(&receipt)?;
        bail!("Aktarım oturumunun süresi doldu. Studio’yu kontrol edip yüklemeyi yeniden başlat.");
    };
    store(&receipt, &Transfer::Finished(id.clone()))?;
    Ok(Uploaded { id, receipt })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_public_desktop_id_is_used() {
        let id = "123456789-test.apps.googleusercontent.com";
        assert_eq!(desktop_id(&json!([{"client_id":id}])).unwrap(), id);
        for v in [
            json!([]),
            json!(null),
            json!([{"client_id":id},{"client_id":id}]),
            json!([{"client_id":"https://google.example/apps.googleusercontent.com"}]),
            json!([{"client_id":"123456?foo=abc.apps.googleusercontent.com"}]),
            json!([{"client_id":"123456.apps.googleusercontent.com.example.com"}]),
            json!([{"client_id":".apps.googleusercontent.com"}]),
        ] {
            assert!(desktop_id(&v).is_err());
        }
    }
    #[test]
    fn local_grants_are_separate_and_encrypted() -> Result<()> {
        let root = std::env::temp_dir().join(format!("rewin-oauth-{}", secret()));
        fs::create_dir(&root)?;
        let session = root.join(crate::cloud::SESSION);
        let login = |user: &str| {
            let payload = URL_SAFE_NO_PAD.encode(json!({"sub":user}).to_string());
            store(
                &session,
                &json!({"access_token":format!("test.{payload}.test"),"refresh_token":"test","expires_at":1}),
            )
        };
        login("one")?;
        let file = account(&root)?;
        let g = Grant {
            client: "test".into(),
            refresh: secret(),
            generation: secret(),
        };
        store(&file, &g)?;
        assert!(connected(&root));
        assert!(
            !fs::read(&file)?
                .windows(g.refresh.len())
                .any(|b| b == g.refresh.as_bytes())
        );
        login("two")?;
        assert!(!connected(&root));
        login("one")?;
        assert_eq!(load::<Grant>(&account(&root)?)?.refresh, g.refresh);
        fs::remove_file(session)?;
        fs::remove_file(file)?;
        fs::remove_dir(root)?;
        Ok(())
    }
    #[test]
    fn oauth_pkce_and_callback() {
        assert_eq!(
            challenge("dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk"),
            "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM"
        );
        let request = "GET /?code=abc%2B123&state=random HTTP/1.1\r\nHost: 127.0.0.1:1234\r\n\r\n";
        assert_eq!(
            callback(request, 1234, "random").unwrap().unwrap(),
            "abc+123"
        );
        assert!(callback(request, 1234, "other").is_none());
        assert!(callback(request, 1235, "random").is_none());
        assert!(
            callback(&request.replace("code=", "error="), 1234, "random")
                .unwrap()
                .is_err()
        );
    }
    #[test]
    fn unlisted_and_visibility_guard() {
        let p = Privacy::default();
        let mut data = metadata("test", "açıklama", p).unwrap();
        assert_eq!(data["status"]["privacyStatus"], "unlisted");
        data["id"] = json!("abc12345678");
        data["status"]["uploadStatus"] = json!("uploaded");
        assert!(response_id(&data, p).is_ok());
        for privacy in ["public", "private", ""] {
            data["status"]["privacyStatus"] = json!(privacy);
            assert!(response_id(&data, p).is_err());
        }
        data["status"] = json!({"privacyStatus":"unlisted","uploadStatus":"rejected"});
        assert!(response_id(&data, p).is_err());
        assert!(valid_session(INSERT));
        for bad in [
            "http://www.googleapis.com",
            "https://www.googleapis.com.fake.invalid",
            "https://www.googleapis.com@host.invalid",
        ] {
            assert!(!valid_session(&format!("{bad}/upload/youtube/v3/videos")));
        }
    }
    #[test]
    fn resume_original_bytes_over_http() -> Result<()> {
        let listener = TcpListener::bind(("127.0.0.1", 0))?;
        let url = format!("http://{}/test", listener.local_addr()?);
        let server = std::thread::spawn(move || -> Result<()> {
            for (range, expected) in [("bytes */12", ""), ("bytes 4-11/12", "efghijkl")] {
                let (mut socket, _) = listener.accept()?;
                socket.set_read_timeout(Some(Duration::from_secs(5)))?;
                let mut rd = BufReader::new(&socket);
                let mut req = String::new();
                while !req.ends_with("\r\n\r\n") && rd.read_line(&mut req)? > 0 {}
                let req = req.to_lowercase();
                assert!(req.contains(&format!("content-range: {range}")), "{req}");
                assert!(req.contains("authorization: bearer mock"));
                assert!(req.contains(&format!("content-length: {}", expected.len())));
                let mut raw = vec![0; expected.len()];
                rd.read_exact(&mut raw)?;
                assert_eq!(raw, expected.as_bytes());
                if expected.is_empty() {
                    socket.write_all(b"HTTP/1.1 308 Resume Incomplete\r\nRange: bytes=0-3\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")?;
                } else {
                    let body=json!({"id":"abc12345678","status":{"privacyStatus":"unlisted","uploadStatus":"uploaded"}}).to_string();
                    write!(
                        socket,
                        "HTTP/1.1 201 Created\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                        body.len()
                    )?;
                }
            }
            Ok(())
        });
        let agent = ureq::Agent::config_builder()
            .proxy(None)
            .max_redirects(0)
            .http_status_as_error(false)
            .timeout_global(Some(Duration::from_secs(5)))
            .build()
            .into();
        let sender = TransferClient {
            agent: &agent,
            bearer: "Bearer mock".into(),
            len: 12,
        };
        let mut progress = vec![];
        let id = sender.stream(
            &url,
            std::io::Cursor::new(b"abcdefghijkl"),
            true,
            Privacy::Unlisted,
            |p| progress.push(p),
        )?;
        assert_eq!(progress, [33]);
        assert_eq!(id.as_deref(), Some("abc12345678"));
        server.join().unwrap()?;
        Ok(())
    }
}
