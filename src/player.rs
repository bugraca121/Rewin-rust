use crate::{
    draw::scale,
    library,
    markers::{self, Kind, Marker},
    wide,
};
use anyhow::{Context, Result, ensure};
use std::{
    path::{Path, PathBuf},
    ptr::null_mut,
    time::{Duration, Instant},
};
use windows::{
    Win32::{Foundation::HWND as MediaHwnd, Media::MediaFoundation::*, System::Com::*},
    core::{PCWSTR, PROPVARIANT},
};
use windows_sys::Win32::{Foundation::HWND, UI::WindowsAndMessaging::*};

pub const VIDEO_ID: usize = 101;
pub const LIST_ROWS: usize = 8;
pub const LEFT: i32 = 26;
pub const SPAN: i32 = 736;

pub fn clock(ms: u64) -> String {
    let secs = ms / 1000;
    format!("{}:{:02}", secs / 60, secs % 60)
}

struct Video(HWND);
impl Drop for Video {
    fn drop(&mut self) {
        unsafe {
            DestroyWindow(self.0);
        }
    }
}
pub struct Apartment;
impl Apartment {
    pub fn init() -> Result<Self> {
        unsafe {
            CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
        }
        Ok(Self)
    }
}
impl Drop for Apartment {
    fn drop(&mut self) {
        unsafe {
            CoUninitialize();
        }
    }
}

pub struct Player {
    media: IMFPMediaPlayer,
    _video: Video,
    pub path: PathBuf,
    pub duration: u64,
    pub position: u64,
    pub playing: bool,
    pub muted: bool,
    pub marks: Vec<Marker>,
    pub offset: usize,
    pub selected: Option<usize>,
    pub warning: Option<String>,
    last_command: Instant,
    editable: bool,
    finished: bool,
    started: bool,
}
impl Player {
    pub fn open(parent: HWND, dpi: i32, path: &Path) -> Result<Self> {
        let duration = library::duration_ms(path)
            .filter(|d| *d > 0)
            .context("Video henüz hazır değil veya okunamıyor.")?;
        let (marks, warning) = match markers::load(path, duration) {
            Ok(m) => (m, None),
            Err(_) => (
                vec![],
                Some("İşaret dosyası okunamadı. Video oynatılabilir.".into()),
            ),
        };
        let s = |n| scale(n, dpi);
        let hwnd = unsafe {
            CreateWindowExW(
                0,
                wide("STATIC").as_ptr(),
                null_mut(),
                WS_CHILD | WS_VISIBLE | WS_CLIPSIBLINGS | 0x100, // SS_NOTIFY
                s(LEFT),
                s(86),
                s(SPAN),
                s(414),
                parent,
                VIDEO_ID as _,
                null_mut(),
                null_mut(),
            )
        };
        ensure!(!hwnd.is_null(), "Video alanı oluşturulamadı.");
        let video = Video(hwnd);
        let mut media = None;
        let url = wide(&path.to_string_lossy());
        unsafe {
            MFPCreateMediaPlayer(
                PCWSTR(url.as_ptr()),
                true,
                MFP_CREATION_OPTIONS(0),
                None,
                MediaHwnd(hwnd as isize),
                Some(&mut media),
            )?;
        }
        let media = media.context("Video açılamadı")?;
        Ok(Self {
            media,
            _video: video,
            path: path.to_owned(),
            duration,
            position: 0,
            playing: true,
            muted: false,
            marks,
            offset: 0,
            selected: None,
            editable: warning.is_none(),
            warning,
            last_command: Instant::now(),
            finished: false,
            started: false,
        })
    }
    pub fn tick(&mut self) {
        if self.last_command.elapsed() < Duration::from_millis(180) || self.finished {
            return;
        }
        unsafe {
            if let Ok(state) = self.media.GetState() {
                if state == MFP_MEDIAPLAYER_STATE_PLAYING {
                    self.started = true;
                }
                if state == MFP_MEDIAPLAYER_STATE_STOPPED && self.playing && self.started {
                    self.started = false;
                    self.finished = true;
                    self.position = self.duration;
                    self.playing = false;
                    return;
                }
                if state == MFP_MEDIAPLAYER_STATE_EMPTY
                    && self.last_command.elapsed() > Duration::from_secs(4)
                {
                    self.warning = Some("Windows bu videoyu oynatamadı.".into());
                    self.playing = false;
                }
            }
            if let Ok(p) = self.media.GetPosition(&MFP_POSITIONTYPE_100NS)
                && let Ok(t) = u64::try_from(&p)
            {
                self.position = (t / 10000).min(self.duration);
            }
        }
    }
    pub fn pause(&mut self) -> Result<()> {
        if self.playing {
            unsafe {
                self.media.Pause()?;
            }
            self.playing = false;
            self.last_command = Instant::now();
        }
        Ok(())
    }
    pub fn toggle(&mut self) -> Result<()> {
        if self.playing {
            return self.pause();
        }
        if self.finished {
            self.seek(0)?;
        }
        unsafe {
            self.media.Play()?;
        }
        self.playing = true;
        self.last_command = Instant::now();
        Ok(())
    }
    pub fn mute(&mut self) -> Result<()> {
        unsafe {
            self.media.SetMute(!self.muted)?;
        }
        self.muted = !self.muted;
        Ok(())
    }
    pub fn seek(&mut self, ms: u64) -> Result<()> {
        let target = ms.min(self.duration.saturating_sub(1));
        let val = PROPVARIANT::from((target * 10000) as i64);
        unsafe {
            self.media.SetPosition(&MFP_POSITIONTYPE_100NS, &val)?;
        }
        self.finished = false;
        self.position = target;
        self.selected = None;
        self.last_command = Instant::now();
        Ok(())
    }
    pub fn jump(&mut self, i: usize) -> Result<()> {
        if let Some(m) = self.marks.get(i) {
            self.seek(m.ms)?;
            self.selected = Some(i);
            self.offset = (i / LIST_ROWS) * LIST_ROWS;
        }
        Ok(())
    }
    pub fn change_mark(&mut self, remove: Option<usize>) -> Result<()> {
        ensure!(self.editable, "İşaretler salt okunur.");
        let mut marks = self.marks.clone();
        let mut selected = None;
        if let Some(i) = remove {
            ensure!(i < marks.len(), "İşaret bulunamadı.");
            marks.remove(i);
        } else {
            self.tick();
            let ms = self.position.min(self.duration.saturating_sub(1));
            ensure!(
                !marks.iter().any(|m| m.ms.abs_diff(ms) < 80),
                "Bu anda zaten bir işaret var."
            );
            let i = marks.partition_point(|m| m.ms < ms);
            marks.insert(
                i,
                Marker {
                    ms,
                    count: 1,
                    kind: Kind::Manual,
                },
            );
            selected = Some(i);
        }
        markers::save(&self.path, &marks)?;
        self.selected = selected;
        self.marks = marks;
        self.offset = (selected
            .unwrap_or(self.offset)
            .min(self.marks.len().saturating_sub(1))
            / LIST_ROWS)
            * LIST_ROWS;
        Ok(())
    }
}
impl Drop for Player {
    fn drop(&mut self) {
        unsafe {
            let _ = self.media.Shutdown();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn pump(p: &mut Player, millis: u64) {
        let start = Instant::now();
        while start.elapsed() < Duration::from_millis(millis) {
            unsafe {
                let mut msg = MSG::default();
                while PeekMessageW(&mut msg, null_mut(), 0, 0, PM_REMOVE) != 0 {
                    TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
            }
            p.tick();
            std::thread::sleep(Duration::from_millis(15));
        }
        println!(
            "play={} pos={} duration={} state={:?}",
            p.playing,
            p.position,
            p.duration,
            unsafe { p.media.GetState() }
        );
    }
    #[test]
    #[ignore = "Hidden Windows playback test using a local fixture"]
    fn playback() -> Result<()> {
        let _com = Apartment::init()?;
        let path = PathBuf::from(std::env::var_os("REWIN_TEST_VIDEO").context("REWIN_TEST_VIDEO")?);
        let parent = Video(unsafe {
            CreateWindowExW(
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
            )
        });
        let mut p = Player::open(parent.0, 96, &path)?;
        p.mute()?;
        pump(&mut p, 1300);
        ensure!(p.position > 200 && p.position < 3000 && p.playing);
        p.pause()?;
        pump(&mut p, 350);
        let at = p.position;
        pump(&mut p, 260);
        ensure!(p.position.abs_diff(at) < 40);
        p.marks = vec![Marker {
            ms: 3200,
            kind: Kind::Cs2,
            count: 1,
        }];
        p.jump(0)?;
        ensure!(p.selected == Some(0));
        pump(&mut p, 500);
        ensure!(p.position.abs_diff(3200) < 130);
        p.toggle()?;
        pump(&mut p, 700);
        ensure!(p.position > 3400);
        p.seek(p.duration - 400)?;
        pump(&mut p, 1100);
        ensure!(p.finished && !p.playing);
        p.jump(0)?;
        p.toggle()?;
        pump(&mut p, 800);
        ensure!(p.position > 3400 && p.position < 4500 && p.playing);
        Ok(())
    }
}
