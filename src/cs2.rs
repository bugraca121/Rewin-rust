use anyhow::{Context, Result, ensure};
use serde_json::Value;
use std::{
    fs,
    io::{self, Read, Write},
    net::{TcpListener, TcpStream},
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::{Duration, Instant},
};
use winreg::{RegKey, enums::HKEY_CURRENT_USER};

const CONFIG: &str = r#""Rewin"
{
    "uri" "http://127.0.0.1:38942/rewin"
    "timeout" "2.0"
    "buffer" "0.1"
    "throttle" "0.2"
    "heartbeat" "5.0"
    "data"
    {
        "provider" "1"
        "map" "1"
        "player_id" "1"
        "player_match_stats" "1"
    }
}
"#;
fn config_path() -> Result<PathBuf> {
    let steam: String = RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey(r"Software\Valve\Steam")?
        .get_value("SteamPath")?;
    let steam = PathBuf::from(steam);
    let libraries =
        fs::read_to_string(steam.join("steamapps/libraryfolders.vdf")).unwrap_or_default();
    let dirs = libraries
        .lines()
        .filter(|s| s.trim_start().starts_with("\"path\""))
        .filter_map(|s| s.split('"').nth(3))
        .map(|s| PathBuf::from(s.replace("\\\\", "\\")));
    let path = std::iter::once(steam)
        .chain(dirs)
        .map(|d| d.join("steamapps/common/Counter-Strike Global Offensive/game/csgo/cfg"))
        .find(|p| p.is_dir())
        .context("CS2 klasörü bulunamadı")?;
    Ok(path.join("gamestate_integration_rewin.cfg"))
}
pub fn installed() -> bool {
    config_path()
        .ok()
        .and_then(|p| fs::read_to_string(p).ok())
        .as_deref()
        == Some(CONFIG)
}
pub fn toggle() -> Result<bool> {
    let path = config_path()?;
    if path.exists() {
        ensure!(
            fs::read_to_string(&path)? == CONFIG,
            "Bu dosya elle değiştirilmiş. Üzerine yazılmadı."
        );
        fs::remove_file(path)?;
        Ok(false)
    } else {
        fs::File::create_new(path)?.write_all(CONFIG.as_bytes())?;
        Ok(true)
    }
}

#[derive(Default)]
struct Stats {
    last: Option<(String, u64)>,
}
impl Stats {
    fn kill(&mut self, v: &Value) -> u32 {
        let id = v["provider"]["steamid"].as_str();
        if id.is_none() || id != v["player"]["steamid"].as_str() || v["map"]["phase"] != "live" {
            self.last = None;
            return 0;
        }
        let Some(now) = v["player"]["match_stats"]["kills"].as_u64() else {
            return 0;
        };
        let id = id.unwrap();
        let before = self.last.replace((id.to_owned(), now));
        let old = before
            .filter(|(player, _)| player == id)
            .map(|(_, value)| value)
            .or_else(|| {
                let prev = &v["previously"]["player"];
                if prev["steamid"].as_str().is_some_and(|p| p != id) {
                    return None;
                }
                prev["match_stats"]["kills"].as_u64()
            })
            .unwrap_or(now);
        now.saturating_sub(old).min(64) as u32
    }
}

fn read_request(mut peer: &TcpStream) -> Option<Value> {
    peer.set_read_timeout(Some(Duration::from_millis(350)))
        .ok()?;
    peer.set_write_timeout(Some(Duration::from_millis(350)))
        .ok()?;
    let mut bytes = [0u8; 16384];
    let mut n = 0;
    let (offset, len) = loop {
        let count = peer.read(&mut bytes[n..]).ok()?;
        if count == 0 {
            return None;
        }
        n += count;
        if let Some(end) = bytes[..n].windows(4).position(|p| p == b"\r\n\r\n") {
            let mut header = std::str::from_utf8(&bytes[..end]).ok()?.lines();
            if !header.next()?.starts_with("POST /rewin HTTP/") {
                return None;
            }
            let length = header.find_map(|line| {
                let (k, v) = line.split_once(':')?;
                if k.eq_ignore_ascii_case("content-length") {
                    v.trim().parse::<usize>().ok()
                } else {
                    None
                }
            })?;
            break (end + 4, length);
        }
    };
    if len > bytes.len() - offset {
        return None;
    }
    if n < offset + len {
        peer.read_exact(&mut bytes[n..offset + len]).ok()?;
    }
    let json = serde_json::from_slice(&bytes[offset..offset + len]).ok()?;
    let _ = peer.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
    Some(json)
}

pub struct Listener {
    signal: std::sync::mpsc::Receiver<(Instant, u32)>,
    stop: Arc<AtomicBool>,
}
impl Listener {
    pub fn start() -> io::Result<Self> {
        let socket = TcpListener::bind("127.0.0.1:38942")?;
        socket.set_nonblocking(true)?;
        let (event, signal) = std::sync::mpsc::sync_channel(128);
        let stop = Arc::new(AtomicBool::new(false));
        let done = stop.clone();
        thread::spawn(move || {
            let mut state = Stats::default();
            while !done.load(Ordering::Relaxed) {
                match socket.accept() {
                    Ok((peer, _)) => {
                        if let Some(json) = read_request(&peer) {
                            let count = state.kill(&json);
                            if count > 0 {
                                let _ = event.try_send((Instant::now(), count));
                            }
                        }
                    }
                    Err(_) => thread::sleep(Duration::from_millis(50)),
                }
            }
        });
        Ok(Self { signal, stop })
    }
    pub fn events(&self) -> impl Iterator<Item = (Instant, u32)> + '_ {
        self.signal.try_iter()
    }
}
impl Drop for Listener {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

#[test]
fn kills_only() {
    let event = |id: &str, k: u32| serde_json::json!({"provider":{"steamid":"7"},"map":{"phase":"live"},"player":{"steamid":id,"match_stats":{"kills":k}}});
    let mut s = Stats::default();
    assert_eq!(s.kill(&event("7", 2)), 0);
    assert_eq!(s.kill(&event("7", 3)), 1);
    assert_eq!(s.kill(&event("7", 3)), 0);
    assert_eq!(s.kill(&event("8", 10)), 0);
    assert_eq!(s.kill(&event("7", 0)), 0);
    assert_eq!(s.kill(&event("7", 1)), 1);
    assert_eq!(s.kill(&event("7", 3)), 2);
}
