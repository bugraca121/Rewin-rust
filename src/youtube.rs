//! The Rewin feed only stores the canonical YouTube ID. It never retrieves video bytes.
use crate::{draw::scale, wide};
use anyhow::{Context, Result, ensure};
use base64::{Engine, engine::general_purpose::STANDARD};
use rewin_social::{Board, Post};
use std::{
    cell::{Cell, RefCell},
    fs,
    io::Cursor,
    path::Path,
    rc::Rc,
    time::Duration,
};
use url::Url;
use webview2_com::{Microsoft::Web::WebView2::Win32::*, *};
use webwin::{
    Win32::Foundation::{HWND, RECT},
    core::{Interface, PCWSTR, PWSTR},
};
use windows_sys::Win32::Foundation::HWND as Parent;

pub fn valid(id: &str) -> bool {
    id.len() == 11
        && id
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || c == b'-' || c == b'_')
}
pub fn video_id(link: &str) -> Option<String> {
    let link = link.trim();
    let url = if link.contains("://") {
        Url::parse(link)
    } else {
        Url::parse(&format!("https://{link}"))
    }
    .ok()?;
    if !matches!(url.scheme(), "https" | "http")
        || url.port().is_some()
        || !url.username().is_empty()
        || url.password().is_some()
    {
        return None;
    }
    let parts: Vec<_> = url.path().trim_matches('/').split('/').collect();
    let id = match (url.host_str()?, parts.as_slice()) {
        ("youtu.be", [id]) => id.to_string(),
        ("youtube.com" | "www.youtube.com" | "m.youtube.com" | "music.youtube.com", ["watch"]) => {
            url.query_pairs().find(|(k, _)| k == "v")?.1.into_owned()
        }
        (
            "youtube.com" | "www.youtube.com" | "m.youtube.com",
            ["shorts" | "embed" | "live", id],
        ) => id.to_string(),
        ("www.youtube-nocookie.com", ["embed", id])
        | ("studio.youtube.com", ["video", id, "edit"]) => id.to_string(),
        _ => return None,
    };
    valid(&id).then_some(id)
}
pub fn check_video(agent: &ureq::Agent, id: &str) -> Result<String> {
    ensure!(valid(id), "YouTube bağlantısını kontrol et.");
    let mut reply=agent.get(format!("https://www.youtube.com/oembed?format=json&url=https%3A%2F%2Fwww.youtube.com%2Fwatch%3Fv%3D{id}"))
        .call().context("YouTube'a ulaşılamadı. Daha sonra tekrar dene.")?;
    ensure!(
        reply.status().is_success(),
        "YouTube videoyu doğrulayamadı. İşleme bitince gizlilik ve yerleştirme ayarlarını kontrol et."
    );
    let json: serde_json::Value =
        serde_json::from_slice(&reply.body_mut().with_config().limit(32768).read_to_vec()?)?;
    ensure!(json["type"] == "video", "Video bulunamadı.");
    let name: String = json["title"]
        .as_str()
        .unwrap_or("")
        .chars()
        .filter(|c| !c.is_control())
        .take(64)
        .collect();
    Ok(if name.trim().is_empty() {
        "YouTube klibi".into()
    } else {
        name
    })
}

fn cover(agent: &ureq::Agent, id: &str) -> Option<String> {
    if !valid(id) {
        return None;
    }
    let mut r = agent
        .get(format!("https://i.ytimg.com/vi/{id}/mqdefault.jpg"))
        .call()
        .ok()?;
    let buf = r
        .body_mut()
        .with_config()
        .limit(512 * 1024)
        .read_to_vec()
        .ok()?;
    let mut decoder = jpeg_decoder::Decoder::new(Cursor::new(buf));
    decoder.read_info().ok()?;
    let info = decoder.info()?;
    if (info.width, info.height) != (320, 180)
        || info.pixel_format != jpeg_decoder::PixelFormat::RGB24
    {
        return None;
    }
    let rgb = decoder.decode().ok()?;
    let mut pixels = Vec::with_capacity(rewin_social::PREVIEW);
    for row in rgb.as_chunks::<960>().0.iter().step_by(2) {
        for pixel in row.as_chunks::<6>().0 {
            pixels.extend_from_slice(&[pixel[2], pixel[1], pixel[0]])
        }
    }
    Some(STANDARD.encode(pixels))
}
pub fn thumbnails(board: &mut Board) {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .max_redirects(0)
        .timeout_global(Some(Duration::from_secs(4)))
        .build()
        .into();
    std::thread::scope(|scope| {
        for p in board.posts.iter_mut().take(rewin_social::PAGE) {
            if let Some(id) = p.youtube_id.clone() {
                let http = &agent;
                scope.spawn(move || p.preview = cover(http, &id).unwrap_or_default());
            }
        }
    });
}

// All callbacks hold weak references. Closing the player also cancels a pending initialization.
struct Host {
    controller: RefCell<Option<ICoreWebView2Controller>>,
    state: Cell<&'static str>,
    back: Cell<bool>,
}
impl Drop for Host {
    fn drop(&mut self) {
        if let Some(controller) = self.controller.get_mut().take() {
            unsafe {
                let _ = controller.Close();
            }
        }
    }
}
pub struct Viewer {
    host: Rc<Host>,
    pub id: String,
    pub title: String,
}
impl Viewer {
    pub fn state(&self) -> &str {
        self.host.state.get()
    }
    pub fn take_back(&self) -> bool {
        self.host.back.replace(false)
    }
    pub fn open(parent: Parent, dpi: i32, root: &Path, p: &Post) -> Result<Self> {
        let id = p
            .youtube_id
            .as_deref()
            .filter(|id| valid(id))
            .context("YouTube kimliği geçersiz.")?;
        let dir = root.join("yt-page");
        fs::create_dir_all(&dir)?;
        fs::write(dir.join("index.html"), include_str!("youtube.html"))?;
        let hash = serde_json::to_string(&p.markers)?;
        let url = format!(
            "https://com.rewin.desktop/index.html#{id}:{}",
            STANDARD.encode(hash)
        );
        let host = Rc::new(Host {
            controller: RefCell::new(None),
            state: Cell::new("YouTube oynatıcısı açılıyor…"),
            back: Cell::new(false),
        });
        let weak = Rc::downgrade(&host);
        let bounds = RECT {
            left: 0,
            top: scale(68, dpi),
            right: scale(crate::draw::WIDTH, dpi),
            bottom: scale(crate::draw::HEIGHT, dpi),
        };
        let userdata = wide(&root.join("WebView2").to_string_lossy());
        let init =
            CreateCoreWebView2EnvironmentCompletedHandler::create(Box::new(move |status, env| {
                let Some(host) = weak.upgrade() else {
                    return Ok(());
                };
                let fail = "Oynatıcı açılamadı. WebView2 kurulumunu kontrol et veya YouTube'da aç.";
                let Some(env) = env.filter(|_| status.is_ok()) else {
                    host.state.set(fail);
                    return Ok(());
                };
                let weak = Rc::downgrade(&host);
                let handler = CreateCoreWebView2ControllerCompletedHandler::create(Box::new(
                    move |result, controller| {
                        let Some(controller) = controller.filter(|_| result.is_ok()) else {
                            if let Some(h) = weak.upgrade() {
                                h.state.set(fail)
                            }
                            return Ok(());
                        };
                        let Some(host) = weak.upgrade() else {
                            unsafe {
                                let _ = controller.Close();
                            }
                            return Ok(());
                        };
                        let setup = (|| -> webwin::core::Result<()> {
                            unsafe {
                                controller.SetBounds(bounds)?;
                                let web = controller.CoreWebView2()?;
                                let v3: ICoreWebView2_3 = web.cast()?;
                                v3.SetVirtualHostNameToFolderMapping(
                                    PCWSTR(wide("com.rewin.desktop").as_ptr()),
                                    PCWSTR(wide(&dir.to_string_lossy()).as_ptr()),
                                    COREWEBVIEW2_HOST_RESOURCE_ACCESS_KIND_DENY,
                                )?;
                                let settings = web.Settings()?;
                                settings.SetAreDevToolsEnabled(false)?;
                                settings.SetIsStatusBarEnabled(false)?;
                                settings.SetIsZoomControlEnabled(false)?;
                                let mut token = 0;
                                web.add_WebMessageReceived(
                                    &WebMessageReceivedEventHandler::create(Box::new(
                                        move |_, args| {
                                            if let (Some(a), Some(h)) = (args, weak.upgrade()) {
                                                let mut msg = PWSTR::null();
                                                a.WebMessageAsJson(&mut msg)?;
                                                let msg = CoTaskMemPWSTR::from(msg).to_string();
                                                match msg.as_str() {
                                                    "\"back\"" => h.back.set(true),
                                                    "\"ready\"" => h.state.set(""),
                                                    "\"error\"" => h
                                                        .state
                                                        .set("Bu video YouTube'da açılamadı."),
                                                    _ => {}
                                                }
                                            }
                                            Ok(())
                                        },
                                    )),
                                    &mut token,
                                )?;
                                web.Navigate(PCWSTR(wide(&url).as_ptr()))?;
                                controller.SetIsVisible(true)?;
                            }
                            Ok(())
                        })();
                        if setup.is_err() {
                            host.state.set(fail);
                            unsafe {
                                let _ = controller.Close();
                            }
                        } else {
                            *host.controller.borrow_mut() = Some(controller);
                        }
                        Ok(())
                    },
                ));
                if unsafe { env.CreateCoreWebView2Controller(HWND(parent), &handler) }.is_err() {
                    host.state.set(fail);
                }
                Ok(())
            }));
        unsafe {
            CreateCoreWebView2EnvironmentWithOptions(
                PCWSTR::null(),
                PCWSTR(userdata.as_ptr()),
                None,
                &init,
            )?;
        }
        Ok(Self {
            host,
            id: id.to_owned(),
            title: format!("{}    ·    @{}", p.title, p.name),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn canonical_links() {
        for link in [
            "https://youtu.be/Abc_9Q7-yX0?si=xyz",
            "www.youtube.com/watch?t=9&v=Abc_9Q7-yX0",
            "https://m.youtube.com/shorts/Abc_9Q7-yX0",
            "https://studio.youtube.com/video/Abc_9Q7-yX0/edit",
        ] {
            assert_eq!(video_id(link).as_deref(), Some("Abc_9Q7-yX0"));
        }
        for link in [
            "https://youtube.com.bad.example/watch?v=Abc_9Q7-yX0",
            "https://youtu.be/bad",
            "javascript:alert(1)",
            "https://youtube.com@evil.test/watch?v=Abc_9Q7-yX0",
            "https://youtube.com/watch?v=Abc_9Q7-yX0%26evil",
        ] {
            assert_eq!(video_id(link), None);
        }
    }

    #[test]
    #[ignore = "Needs Windows WebView2 and YouTube access. Checks the official IFrame API demo without playing it."]
    fn embedded_player() -> Result<()> {
        use std::ptr::null_mut;
        use windows_sys::Win32::UI::WindowsAndMessaging::*;
        let _com = crate::player::Apartment::init()?;
        let agent: ureq::Agent = ureq::Agent::config_builder()
            .http_status_as_error(false)
            .timeout_global(Some(Duration::from_secs(10)))
            .build()
            .into();
        let id = "M7lc1UVf-VE";
        let title = check_video(&agent, id)?;
        let thumb = cover(&agent, id).context("thumbnail")?;
        assert_eq!(STANDARD.decode(thumb)?.len(), rewin_social::PREVIEW);
        let post = Post {
            id: 0,
            user: 1,
            name: "test".into(),
            youtube_id: Some(id.into()),
            title,
            preview: String::new(),
            likes: 0,
            liked: false,
            replies: 0,
            ms: 0,
            created: 0,
            markers: vec![(1234, 1)],
            size: 0,
        };
        let dir = std::env::temp_dir().join("Rewin-WebView2-Smoke");
        unsafe {
            let parent = CreateWindowExW(
                0,
                wide("STATIC").as_ptr(),
                null_mut(),
                WS_POPUP | WS_CLIPCHILDREN,
                0,
                0,
                1056,
                724,
                null_mut(),
                null_mut(),
                null_mut(),
                null_mut(),
            );
            ensure!(!parent.is_null());
            let viewer = Viewer::open(parent, 96, &dir, &post)?;
            let started = std::time::Instant::now();
            while started.elapsed() < Duration::from_secs(28) && viewer.state().contains("açılıyor")
            {
                let mut msg = MSG::default();
                while PeekMessageW(&mut msg, null_mut(), 0, 0, PM_REMOVE) != 0 {
                    TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
                std::thread::sleep(Duration::from_millis(10));
            }
            let ok = viewer.state().is_empty();
            println!("player state: {} ready={ok}", viewer.state());
            drop(viewer);
            DestroyWindow(parent);
            ensure!(ok, "iframe did not become ready");
        }
        Ok(())
    }
}
