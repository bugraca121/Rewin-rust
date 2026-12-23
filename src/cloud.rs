use anyhow::{Context, Result, bail, ensure};
use rewin_social::{Board, Op, Query, copy_video};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    fs,
    path::Path,
    ptr::{null, null_mut},
    time::{Duration, UNIX_EPOCH},
};
use windows_sys::Win32::{Foundation::LocalFree, Security::Cryptography::*};

// Public client credentials only. Administrative access is confined to the registration function.
const URL: &str = match option_env!("REWIN_SUPABASE_URL") {
    Some(s) => s,
    None => "",
};
const PUBLIC: &str = match option_env!("REWIN_SUPABASE_PUBLIC") {
    Some(s) => s,
    None => "",
};
const FUNCTION_ANON: &str = match option_env!("REWIN_SUPABASE_ANON") {
    Some(s) => s,
    None => "",
};
pub const MAX_BYTES: u64 = 48_000_000;
pub const NETWORK: &str = "rewin-online-v1";
pub const SESSION: &str = "account.bin";
const UPLOAD: &str = "upload.pending";
#[derive(Serialize, Deserialize)]
pub enum Auth {
    SignIn {
        login: String,
        password: String,
        register: bool,
    },
    Logout,
}

#[derive(Serialize, Deserialize)]
struct Session {
    access_token: String,
    refresh_token: String,
    expires_at: u64,
}

pub(crate) fn dpapi(mut data: Vec<u8>, protect: bool) -> Result<Vec<u8>> {
    let input = CRYPT_INTEGER_BLOB {
        cbData: data.len().try_into()?,
        pbData: data.as_mut_ptr(),
    };
    let mut output = CRYPT_INTEGER_BLOB::default();
    unsafe {
        let ok = if protect {
            CryptProtectData(
                &input,
                null(),
                null(),
                null(),
                null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut output,
            )
        } else {
            CryptUnprotectData(
                &input,
                null_mut(),
                null(),
                null(),
                null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut output,
            )
        };
        ensure!(ok != 0, "Oturum okunamadı. Yeniden giriş yap.");
        let result = std::slice::from_raw_parts(output.pbData, output.cbData as usize).to_vec();
        LocalFree(output.pbData.cast());
        Ok(result)
    }
}

// Only a local storage namespace. The Supabase API still authenticates the session.
pub(crate) fn owner(root: &Path) -> Result<String> {
    use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
    let session: Session = serde_json::from_slice(&dpapi(fs::read(root.join(SESSION))?, false)?)?;
    let claims = session
        .access_token
        .split('.')
        .nth(1)
        .context("Rewin oturumu geçersiz.")?;
    let payload: Value = serde_json::from_slice(&URL_SAFE_NO_PAD.decode(claims)?)?;
    Ok(rewin_social::digest(
        payload["sub"]
            .as_str()
            .filter(|s| !s.is_empty())
            .context("Tekrar giriş yap.")?,
    ))
}

pub(crate) struct Client {
    pub(crate) agent: ureq::Agent,
    token: String,
}
impl Client {
    pub(crate) fn youtube_token(&self, data: Value) -> Result<Value> {
        ensure!(!self.token.is_empty(), "Önce Rewin’e giriş yap.");
        self.post("functions/v1/rewin-youtube-token", data)
    }
    // Fetch only when linking. Subsequent refreshes use the ID stored with the local grant.
    fn youtube_desktop(&self) -> Result<String> {
        let mut reply = self
            .agent
            .get(format!(
                "{URL}/rest/v1/rewin_youtube_config?select=client_id&limit=2"
            ))
            .header("apikey", PUBLIC)
            .header("Authorization", format!("Bearer {}", self.token))
            .header("Cache-Control", "no-cache")
            .call()
            .context("Rewin’e erişilemedi. İnternet bağlantını kontrol et.")?;
        ensure!(
            reply.status().is_success(),
            "YouTube bağlantısı hazırlanamadı. Biraz sonra tekrar dene."
        );
        let bytes = reply.body_mut().with_config().limit(2048).read_to_vec()?;
        Ok(crate::upload::desktop_id(&serde_json::from_slice(&bytes)?)?.to_owned())
    }
    fn post(&self, path: &str, data: Value) -> Result<Value> {
        let register = path == "functions/v1/rewin-register";
        let key = if path.starts_with("functions/") {
            FUNCTION_ANON
        } else {
            PUBLIC
        };
        let mut req = self
            .agent
            .post(format!("{URL}/{path}"))
            .header("apikey", key)
            .header("Content-Type", "application/json");
        if register || !self.token.is_empty() {
            req = req.header(
                "Authorization",
                format!(
                    "Bearer {}",
                    if register {
                        FUNCTION_ANON
                    } else {
                        self.token.as_str()
                    }
                ),
            );
        }
        let mut res = req
            .send(serde_json::to_vec(&data)?)
            .context("Rewin'e ulaşılamadı. İnternet bağlantını kontrol et.")?;
        let status = res.status().as_u16();
        let buf = res.body_mut().with_config().limit(524288).read_to_vec()?;
        if !(200..300).contains(&status) {
            match status {
                409 if register => {
                    bail!("Kullanıcı adı alınmış. Farklı bir ad seç veya giriş yap.")
                }
                429 => bail!("Çok fazla deneme yapıldı. Daha sonra tekrar dene."),
                401 | 403 => bail!("Oturum geçersiz. Yeniden giriş yap."),
                _ if path.ends_with("rewin-youtube-token") => {
                    bail!("YouTube oturumu açılamadı ({status}). Biraz sonra tekrar dene.")
                }
                _ if path.starts_with("auth/") => {
                    bail!("Kullanıcı adı veya parola geçersiz. Tekrar giriş yap.")
                }
                409 if path.ends_with("rewin_feed") => {
                    bail!("Bu YouTube videosunu zaten paylaştın.")
                }
                _ => bail!("Topluluk işlemi tamamlanamadı ({status})."),
            }
        }
        if buf.is_empty() {
            Ok(Value::Null)
        } else {
            Ok(serde_json::from_slice(&buf)?)
        }
    }
    fn remove(&self, name: &str) -> Result<()> {
        ensure!(valid_path(name), "Klip adı geçersiz.");
        let response = self
            .agent
            .delete(format!("{URL}/storage/v1/object/rewin-clips/{name}"))
            .header("apikey", PUBLIC)
            .header("Authorization", format!("Bearer {}", self.token))
            .call()?;
        ensure!(
            response.status().is_success() || response.status().as_u16() == 404,
            "Bulut kopyası silinemedi."
        );
        Ok(())
    }
    fn save_session(&mut self, path: &Path, data: Value) -> Result<()> {
        let s: Session = serde_json::from_value(data).context("Oturum açılamadı.")?;
        let tmp = path.with_extension("tmp");
        fs::write(&tmp, dpapi(serde_json::to_vec(&s)?, true)?)?;
        fs::rename(tmp, path)?;
        self.token = s.access_token;
        Ok(())
    }
    fn open(&mut self, root: &Path, auth: Option<Auth>) -> Result<bool> {
        let path = root.join(SESSION);
        if let Some(Auth::SignIn {
            login,
            password,
            register,
        }) = auth
        {
            let login = login.trim().to_ascii_lowercase();
            ensure!(
                (3..=22).contains(&login.len())
                    && login
                        .bytes()
                        .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'_'),
                "Kullanıcı adı 3–22 karakter olmalı. İngilizce harf, rakam ve alt çizgi kullan."
            );
            ensure!(
                password.chars().count() >= 10 && password.len() <= 72,
                "Parola en az 10 karakter ve en fazla 72 bayt olmalı."
            );
            if register {
                self.post(
                    "functions/v1/rewin-register",
                    json!({"login":login,"password":password}),
                )?;
            }
            let tokens = self.post(
                "auth/v1/token?grant_type=password",
                json!({"email":format!("{login}@accounts.rewin.invalid"),"password":password}),
            )?;
            self.save_session(&path, tokens)?;
            return Ok(true);
        }
        let stored = fs::read(&path)
            .and_then(|v| dpapi(v, false).map_err(std::io::Error::other))
            .ok()
            .and_then(|v| serde_json::from_slice::<Session>(&v).ok());
        if matches!(auth, Some(Auth::Logout)) {
            if path.exists() {
                fs::remove_file(&path)?;
            }
            if let Some(s) = stored {
                self.token = s.access_token;
                let _ = self.post("auth/v1/logout?scope=local", json!({}));
            }
            return Ok(false);
        }
        let session = stored.context("Devam etmek için giriş yap.")?;
        if session.expires_at <= UNIX_EPOCH.elapsed()?.as_secs() + 90 {
            let tokens = self.post(
                "auth/v1/token?grant_type=refresh_token",
                json!({"refresh_token":session.refresh_token}),
            )?;
            self.save_session(&path, tokens)?;
        } else {
            self.token = session.access_token;
        }
        Ok(true)
    }
}
fn valid_path(name: &str) -> bool {
    name.strip_suffix(".mp4")
        .is_some_and(|s| s.len() == 64 && s.bytes().all(|c| c.is_ascii_hexdigit()))
}
pub fn run(
    root: &Path,
    auth: Option<Auth>,
    q: &Query,
    youtube: Option<String>,
    google: Option<crate::upload::Action>,
    source: Option<&Path>,
) -> Result<Board> {
    use crate::upload::{self, Action, Privacy};
    ensure!(
        URL.starts_with("https://") && !PUBLIC.is_empty() && !FUNCTION_ANON.is_empty(),
        "Bu derlemede topluluk yapılandırılmamış. Yerel kayıtları kullanabilirsin."
    );
    let mut client = Client {
        agent: ureq::Agent::config_builder()
            .max_redirects(0)
            .http_status_as_error(false)
            .timeout_connect(Some(Duration::from_secs(8)))
            .timeout_global(Some(Duration::from_secs(180)))
            .build()
            .into(),
        token: String::new(),
    };
    if !client.open(root, auth)? {
        return Ok(Board::default());
    }
    if let Some(action @ (Action::Connect { .. } | Action::Disconnect)) = &google {
        let id = if matches!(action, Action::Connect { .. }) {
            Some(client.youtube_desktop()?)
        } else {
            None
        };
        upload::link(root, &client, action, id.as_deref())?;
        return Ok(Board::default());
    }
    let pending = root.join(UPLOAD);
    if let Ok(name) = fs::read_to_string(&pending) {
        let _ = client.remove(&name);
        let _ = fs::remove_file(&pending);
    }
    let mut data = json!({"tab":q.tab,"page":q.page,"op":q.op,"supports_youtube":true});
    let mut uploaded = None;
    if let Op::Publish {
        title, ms, markers, ..
    } = &q.op
    {
        let (id, name) = if let Some(Action::Upload {
            description,
            privacy,
            feed,
        }) = google
        {
            ensure!(
                !feed || privacy != Privacy::Private,
                "Gizli video Rewin’de paylaşılamaz."
            );
            ensure!(
                !feed
                    || (*ms <= 86_400_000
                        && markers.len() <= 512
                        && markers
                            .iter()
                            .all(|(at, n)| at < ms && (1..=64).contains(n))),
                "Rewin için en fazla 24 saat ve 512 geçerli eleme işareti destekleniyor."
            );
            let video = upload::upload(
                root,
                &client,
                source.context("Klip seçilmedi.")?,
                title,
                &description,
                privacy,
            )?;
            if !feed {
                let _ = fs::remove_file(video.receipt);
                return Ok(Board::default());
            }
            let id = video.id.clone();
            let _ = fs::write(root.join(upload::PROGRESS), [100]);
            uploaded = Some(video);
            (id, String::new())
        } else {
            let id = youtube
                .filter(|id| crate::youtube::valid(id))
                .context("Geçerli bir YouTube bağlantısı gir.")?;
            let name = crate::youtube::check_video(&client.agent, &id)?;
            (id, name)
        };
        let title = if title.is_empty() {
            name
        } else {
            title.clone()
        };
        data["op"] = json!({"YouTube":{"id":id,"title":title,"ms":ms,"markers":markers}});
    }
    let result = client.post("rest/v1/rpc/rewin_feed", json!({"q":data}));
    let reply = if let Some(video) = uploaded {
        let r = result.with_context(|| {
            format!(
                "YouTube’a yüklendi ({}). Rewin’de paylaşmak için aynı ayarlarla tekrar dene.",
                video.id
            )
        })?;
        let _ = fs::remove_file(video.receipt);
        r
    } else {
        result?
    };
    if matches!(q.op, Op::Play(_)) {
        let name = reply["path"]
            .as_str()
            .filter(|s| valid_path(s))
            .context("Klip bulunamadı.")?;
        let size = reply["size"].as_u64().context("Boyut alınamadı.")?;
        ensure!((32..=MAX_BYTES).contains(&size), "Klip boyutu geçersiz.");
        let mut res = client
            .agent
            .get(format!(
                "{URL}/storage/v1/object/authenticated/rewin-clips/{name}"
            ))
            .header("apikey", PUBLIC)
            .header("Authorization", format!("Bearer {}", client.token))
            .call()?;
        ensure!(res.status().is_success(), "Klip indirilemedi.");
        copy_video(res.body_mut().as_reader(), &root.join("watch.mp4"), size)?;
        return Ok(Board {
            video_size: size,
            ..Default::default()
        });
    }
    if let Some(name) = reply["removed"].as_str() {
        fs::write(&pending, name)?;
        client.remove(name)?;
        let _ = fs::remove_file(pending);
    }
    let mut board: Board = serde_json::from_value(reply)?;
    crate::youtube::thumbnails(&mut board);
    Ok(board)
}

#[cfg(test)]
mod tests {
    use super::*;
    use rewin_social::secret;
    #[test]
    #[ignore = "Live Rewin and Google sessions required. Refreshes access without uploading."]
    fn youtube_refresh() -> Result<()> {
        ensure!(
            std::env::var("REWIN_TEST_REFRESH").as_deref() == Ok("1"),
            "Live test disabled."
        );
        let root =
            std::path::PathBuf::from(std::env::var_os("LOCALAPPDATA").context("LOCALAPPDATA")?)
                .join("Rewin/social-dev");
        let mut client = Client {
            agent: ureq::Agent::config_builder()
                .max_redirects(0)
                .http_status_as_error(false)
                .timeout_global(Some(Duration::from_secs(30)))
                .build()
                .into(),
            token: String::new(),
        };
        ensure!(client.open(&root, None)?, "Rewin oturumu gerekli.");
        let id = client.youtube_desktop()?;
        let grant: Value = serde_json::from_slice(&dpapi(
            fs::read(root.join(format!("yt-{}.bin", owner(&root)?)))?,
            false,
        )?)?;
        ensure!(grant["client"] == id, "Kayıtlı YouTube istemcisi farklı.");
        let result = client.youtube_token(
            json!({"client_id":id, "grant_type":"refresh_token","refresh_token":grant["refresh"]}),
        )?;
        ensure!(
            result["access_token"]
                .as_str()
                .is_some_and(|s| !s.is_empty()),
            "YouTube oturumu yenilenemedi."
        );
        ensure!(
            result.as_object().is_some_and(|v| v.len() == 1),
            "Beklenmeyen ek veri."
        );
        Ok(())
    }
    #[test]
    fn local_session() -> Result<()> {
        let plain = secret().into_bytes();
        let protected = dpapi(plain.clone(), true)?;
        assert_ne!(plain, protected);
        assert_eq!(dpapi(protected, false)?, plain);
        assert!(valid_path(&format!("{}.mp4", secret())));
        assert!(!valid_path("../play.mp4"));
        Ok(())
    }
}
