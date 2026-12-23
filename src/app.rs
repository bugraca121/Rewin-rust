use crate::{
    capture::{self, Capture, Chunk, Ring, Saved},
    cs2,
    games::{self, Game},
};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::{
    env, fs,
    path::{Path, PathBuf},
    sync::{
        atomic::Ordering,
        mpsc::{self, Receiver, Sender, SyncSender},
    },
    time::{Duration, Instant, SystemTime},
};
use winreg::{RegKey, enums::HKEY_CURRENT_USER};

pub const FRAME_RATES: &[u32] = &[24, 30, 48, 50, 60, 75, 90, 100, 120, 144, 165, 180, 240];
pub const HEIGHTS: &[u32] = &[0, 360, 480, 540, 720, 900, 1080, 1440, 2160];
pub const BITRATES: &[u32] = &[4, 6, 8, 10, 12, 14, 16, 18, 22, 25, 32, 40, 50, 60, 80];

#[derive(Default, Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Profile {
    #[default]
    Standard,
    LowGpu,
}

#[derive(Default, Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LowPreset {
    #[default]
    P720F30,
    P720F60,
    P1080F30,
}

impl LowPreset {
    pub const ALL: [Self; 3] = [Self::P720F30, Self::P720F60, Self::P1080F30];

    pub fn spec(self) -> (u32, u32, u32, u32) {
        // (height, fps, target_mbps, maxrate_mbps)
        match self {
            Self::P720F30 => (720, 30, 7, 9),
            Self::P720F60 => (720, 60, 10, 13),
            Self::P1080F30 => (1080, 30, 12, 16),
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::P720F30 => "720p  ·  30 FPS  ·  7 Mbps",
            Self::P720F60 => "720p  ·  60 FPS  ·  10 Mbps",
            Self::P1080F30 => "1080p  ·  30 FPS  ·  12 Mbps",
        }
    }

    pub fn short(self) -> &'static str {
        match self {
            Self::P720F30 => "720p / 30 FPS",
            Self::P720F60 => "720p / 60 FPS",
            Self::P1080F30 => "1080p / 30 FPS",
        }
    }
}

#[derive(Serialize, Deserialize, Clone)]
#[serde(default)]
pub struct Settings {
    pub desktop: bool,
    pub seconds: usize,
    pub height: u32,
    pub key: u32,
    pub modifiers: u32,
    pub exit_clip: bool,
    pub sources: [Option<String>; 3],
    pub gains: [u32; 3],
    pub mic_noise: crate::denoise::Mode,
    pub fps: u32,
    pub rate: u32,
    pub display: u32,
    pub extra: Vec<String>,
    pub folder: PathBuf,
    pub profile: Profile,
    pub low_preset: LowPreset,
    pub low_gpu_tip_dismissed: bool,
    pub lang: crate::i18n::Lang,
}
impl Default for Settings {
    fn default() -> Self {
        let home = env::var_os("USERPROFILE")
            .map(PathBuf::from)
            .unwrap_or_default();
        let videos = RegKey::predef(HKEY_CURRENT_USER)
            .open_subkey(r"Software\Microsoft\Windows\CurrentVersion\Explorer\Shell Folders")
            .and_then(|k| k.get_value::<String, _>("My Video"))
            .map(PathBuf::from)
            .unwrap_or_else(|_| home.join("Videos"));
        Self {
            desktop: true,
            seconds: 30,
            height: 0,
            key: 0x77,
            modifiers: 0,
            exit_clip: true,
            sources: [Some(String::new()), None, None],
            gains: [100; 3],
            mic_noise: crate::denoise::Mode::default(),
            fps: 60,
            rate: 14,
            display: 0,
            extra: Vec::new(),
            folder: videos.join("Rewin"),
            profile: Profile::Standard,
            low_preset: LowPreset::P720F30,
            low_gpu_tip_dismissed: false,
            lang: crate::i18n::Lang::default(),
        }
    }
}
struct Recording {
    id: u64,
    tx: SyncSender<Chunk>,
    start: Instant,
    stop_at: Option<Instant>,
}
pub struct Recent {
    pub path: PathBuf,
    pub time: SystemTime,
    pub size: u64,
}
pub struct App {
    root: PathBuf,
    pub settings: Settings,
    pub cs_enabled: bool,
    pub cap: Option<Capture>,
    ring: Ring,
    record: Option<Recording>,
    game: Option<Game>,
    active: bool,
    previous_pid: u32,
    retry: Option<Instant>,
    cs: Option<cs2::Listener>,
    kill: Option<Instant>,
    pub jobs: usize,
    seq: u64,
    tx: Sender<Saved>,
    rx: Receiver<Saved>,
    requested: Option<(usize, Instant)>,
    pub message: Option<(String, bool, Instant)>,
    pub notice: bool,
    pub recent: Vec<Recent>,
    pub active_encoder: Option<&'static str>,
    pub low_gpu_hint: Option<String>,
    capture_fails: u32,
}
impl App {
    pub fn new() -> Result<Self> {
        let root = PathBuf::from(env::var_os("LOCALAPPDATA").context("LOCALAPPDATA bulunamadı")?)
            .join("Rewin");
        Self::load(root)
    }
    pub fn load(root: PathBuf) -> Result<Self> {
        fs::create_dir_all(&root)?;
        capture::clean_stale(&root);
        let file = root.join("settings.json");
        let mut settings: Settings = if file.exists() {
            let old: serde_json::Value =
                serde_json::from_slice(&fs::read(file)?).context("settings.json okunamadı")?;
            let mut s: Settings = serde_json::from_value(old.clone())?;
            if old.get("sources").is_none() && old["audio"] == false {
                s.sources = [None, None, None];
            }
            s
        } else {
            Settings::default()
        };
        settings.seconds = settings.seconds.clamp(1, capture::KEEP);
        if !HEIGHTS.contains(&settings.height) {
            settings.height = 0;
        }
        settings.modifiers &= 7;
        for g in &mut settings.gains {
            *g = (*g).min(200);
        }
        if !FRAME_RATES.contains(&settings.fps) {
            settings.fps = 60;
        }
        settings.rate = settings.rate.clamp(4, 80);
        let gpu = capture::gpu_info();
        let low_gpu_hint = (settings.profile == Profile::Standard
            && !settings.low_gpu_tip_dismissed
            && gpu.is_low_vram())
        .then(|| crate::i18n::low_vram_hint(settings.lang, gpu.vram_mb));
        let (tx, rx) = mpsc::channel();
        let mut app = Self {
            root,
            settings,
            cs_enabled: cs2::installed(),
            cap: None,
            ring: Ring::new(),
            record: None,
            game: None,
            active: false,
            previous_pid: 0,
            retry: None,
            cs: None,
            kill: None,
            jobs: 0,
            seq: 0,
            tx,
            rx,
            requested: None,
            message: None,
            notice: false,
            recent: vec![],
            active_encoder: None,
            low_gpu_hint,
            capture_fails: 0,
        };
        app.refresh();
        Ok(app)
    }
    pub fn save(&self) -> Result<()> {
        let tmp = self.root.join("settings.tmp");
        fs::write(&tmp, serde_json::to_vec_pretty(&self.settings)?)?;
        fs::rename(tmp, self.root.join("settings.json"))?;
        Ok(())
    }
    pub fn refresh(&mut self) {
        let mut files = vec![];
        for f in fs::read_dir(&self.settings.folder)
            .into_iter()
            .flatten()
            .flatten()
        {
            if f.path()
                .extension()
                .is_none_or(|s| !s.eq_ignore_ascii_case("mp4"))
            {
                continue;
            }
            if let Ok(m) = f.metadata()
                && let Ok(time) = m.modified()
            {
                files.push(Recent {
                    path: f.path(),
                    size: m.len(),
                    time,
                });
            }
        }
        files.sort_unstable_by_key(|f| std::cmp::Reverse(f.time));
        self.recent = files;
    }
    pub fn tell(&mut self, text: impl ToString, error: bool) {
        self.message = Some((text.to_string(), error, Instant::now()));
        self.notice = true;
    }
    pub fn length(&self) -> usize {
        self.ring.parts.len()
    }
    pub fn elapsed(&self) -> Option<u64> {
        self.record.as_ref().map(|r| r.start.elapsed().as_secs())
    }
    pub fn game_name(&self) -> Option<&str> {
        self.game.as_ref().map(|g| g.name.as_str())
    }
    pub fn audio_ok(&self) -> bool {
        self.cap
            .as_ref()
            .is_none_or(|c| !c.meters.iter().any(|m| m.failed.load(Ordering::Relaxed)))
    }
    pub fn title(&self) -> &str {
        let lang = self.settings.lang;
        if self.cap.is_some() {
            if self.active {
                self.game_name().unwrap_or(crate::i18n::t(lang, "Oyun"))
            } else {
                crate::i18n::t(lang, "Masaüstü")
            }
        } else if self.retry.is_some() {
            crate::i18n::t(lang, "Yakalama hatası")
        } else if self.game.is_some() {
            crate::i18n::t(lang, "Oyun arka planda")
        } else {
            crate::i18n::t(lang, "Oyun bekleniyor")
        }
    }
    pub fn dismiss_low_gpu_hint(&mut self) -> Result<()> {
        self.low_gpu_hint = None;
        self.settings.low_gpu_tip_dismissed = true;
        self.save()
    }
    pub fn configure(&mut self, restart: bool) -> Result<()> {
        if self.settings.profile == Profile::LowGpu {
            self.low_gpu_hint = None;
        }
        self.save()?;
        if restart {
            self.stop_capture();
            self.ring = Ring::new();
            self.retry = None;
            self.capture_fails = 0;
        }
        let limit = self.settings.seconds;
        self.ring.limit = limit;
        while self.length() > limit {
            self.ring.parts.pop_front();
        }
        if let Some(c) = &self.cap {
            c.mic_noise.set(self.settings.mic_noise);
            for (m, gain) in c.meters.iter().zip(self.settings.gains) {
                m.gain.store(gain, Ordering::Relaxed);
            }
        }
        if self.active || self.settings.desktop {
            self.ensure_capture()?;
        }
        Ok(())
    }
    fn ensure_capture(&mut self) -> Result<()> {
        if self.cap.is_none() {
            let cap = Capture::start(&self.root, &self.settings)?;
            self.active_encoder = Some(cap.encoder.label());
            if let Some(warn) = cap.warning.clone() {
                self.tell(warn, true);
            }
            self.ring = Ring::new();
            self.ring.limit = self.settings.seconds;
            self.cap = Some(cap);
            self.retry = None;
            self.capture_fails = 0;
        }
        Ok(())
    }
    fn collect(&mut self) -> bool {
        let mut changed = false;
        while let Some(p) = self.cap.as_mut().and_then(Capture::pop) {
            changed = true;
            if self
                .record
                .as_ref()
                .is_some_and(|r| r.tx.try_send(p.clone()).is_err())
            {
                self.record = None;
                let msg = crate::i18n::t(self.settings.lang, "Diske yazılamıyor. Tam kayıt durdu.");
                self.tell(msg, true);
            }
            self.ring.extend(p);
        }
        changed
    }
    fn stop_capture(&mut self) {
        if let Some(cap) = &mut self.cap {
            cap.finish();
        }
        self.collect();
        self.cap = None;
        self.record = None;
        self.pending(true);
    }
    fn export(&mut self, what: &str, live: bool) -> Result<SyncSender<Chunk>> {
        ensure!(
            self.jobs < 4,
            "{}",
            crate::i18n::t(self.settings.lang, "Kaydetme sürüyor. Biraz bekle.")
        );
        self.seq += 1;
        let label = if let Some(g) = self
            .game_name()
            .filter(|_| self.active || self.cap.is_none())
        {
            format!("{g} - {what}")
        } else {
            what.to_owned()
        };
        let tx = capture::export(
            &self.settings.folder,
            &label,
            self.seq,
            self.tx.clone(),
            live,
        )?;
        self.jobs += 1;
        Ok(tx)
    }
    pub fn toggle_record(&mut self) -> Result<()> {
        if let Some(rec) = &mut self.record {
            if !self.settings.desktop && !self.active {
                self.stop_capture();
                self.ring = Ring::new();
            } else {
                // Include the segment containing the hotkey even while replay stays on.
                rec.stop_at
                    .get_or_insert(Instant::now() + Duration::from_millis(500));
            }
            let msg = crate::i18n::t(self.settings.lang, "Kayıt tamamlanıyor…");
            self.tell(msg, false);
        } else {
            self.retry = None;
            let tx = self.export("Kayıt", true)?;
            self.ensure_capture()?;
            self.record = Some(Recording {
                id: self.seq,
                tx,
                start: Instant::now(),
                stop_at: None,
            });
            let msg = crate::i18n::t(self.settings.lang, "Tam ekran kaydı başladı");
            self.tell(msg, false);
        }
        Ok(())
    }
    pub fn request(&mut self, n: usize) -> Result<()> {
        ensure!(
            self.cap.is_some() || self.length() > 0,
            "{}",
            crate::i18n::t(
                self.settings.lang,
                "Bir oyun aç veya masaüstü kaydını etkinleştir."
            )
        );
        if self.cap.is_none() {
            return self.clip(n, "Klip");
        }
        self.requested = Some((n, Instant::now() + Duration::from_millis(500)));
        let msg = crate::i18n::t(self.settings.lang, "Klip hazırlanıyor…");
        self.tell(msg, false);
        Ok(())
    }
    fn clip(&mut self, n: usize, label: &str) -> Result<()> {
        ensure!(
            self.length() > 0,
            "{}",
            crate::i18n::t(self.settings.lang, "Henüz görüntü yok")
        );
        let output = self.export(label, false)?;
        for part in self.ring.tail(n) {
            output.try_send(part)?;
        }
        Ok(())
    }
    fn pending(&mut self, force: bool) {
        if let Some((n, when)) = self.requested
            && (force || (Instant::now() >= when && self.length() > 0))
        {
            self.requested = None;
            if let Err(e) = self.clip(n, "Klip") {
                self.tell(e, true);
            }
        }
        // The latest finished segment can still precede a recently delivered
        // event, particularly with a one-second replay window.
        if self.kill.is_some_and(|deadline| {
            force
                || self
                    .cap
                    .as_ref()
                    .is_some_and(|cap| cap.exported_until() > deadline)
        }) {
            self.kill = None;
            if let Err(e) = self.clip(self.settings.seconds, "Eleme") {
                self.tell(e, true);
            }
        }
    }
    fn leave_game(&mut self) {
        if self.record.is_none() && !self.settings.desktop {
            self.stop_capture();
        }
        self.pending(true);
        if self.settings.exit_clip
            && self.length() > 0
            && (self.active || self.cap.is_none())
            && let Err(e) = self.clip(self.settings.seconds, "Oyun sonu")
        {
            self.tell(e, true);
        }
        if self.cap.is_none() {
            self.ring = Ring::new();
        }
        self.game = None;
        self.active = false;
        self.retry = None;
        self.cs = None;
    }
    pub fn cs_toggle(&mut self) -> Result<()> {
        self.cs_enabled = cs2::toggle()?;
        self.cs = None;
        self.kill = None;
        let msg = crate::i18n::t(
            self.settings.lang,
            "Değişikliğin uygulanması için CS2'yi yeniden aç.",
        );
        self.tell(msg, false);
        Ok(())
    }
    fn detect(&mut self, pid: u32) {
        // Drain before a focus change finalizes the game or its last segment.
        if let (Some(cs), Some(cap)) = (&self.cs, &self.cap) {
            for (at, count) in cs.events() {
                if self.active {
                    cap.mark(at, count);
                    let tail = self.settings.seconds.saturating_sub(2).min(5) as u64;
                    self.kill = Some(at + Duration::from_secs(tail));
                }
            }
        }
        if self.game.as_ref().is_some_and(|g| !g.running()) {
            self.leave_game();
            self.previous_pid = 0;
        }
        if pid != self.previous_pid {
            self.previous_pid = pid;
            if self.game.as_ref().is_none_or(|g| g.pid != pid)
                && let Some(game) = Game::detect(pid, &self.settings.extra)
            {
                if self.game.is_some() {
                    self.leave_game();
                }
                self.game = Some(game);
                self.retry = None;
            }
        }
        let focus = self.game.as_ref().is_some_and(|g| g.pid == pid);
        if self.active && !focus && !self.settings.desktop && self.record.is_none() {
            self.stop_capture();
        }
        self.active = focus;
        if (self.active || self.settings.desktop)
            && self.retry.is_none_or(|t| t.elapsed().as_secs() >= 12)
            && self.cap.is_none()
            && let Err(e) = self.ensure_capture()
        {
            self.retry = Some(Instant::now());
            self.tell(e, true);
        }
        if self.cs_enabled && self.game_name() == Some("CS2") && self.cs.is_none() {
            match cs2::Listener::start() {
                Ok(l) => self.cs = Some(l),
                Err(_) => {
                    self.cs_enabled = false;
                    let msg = crate::i18n::t(
                        self.settings.lang,
                        "CS2 bağlantı noktası 38942 kullanılıyor.",
                    );
                    self.tell(msg, true);
                }
            }
        }
    }
    pub fn tick(&mut self) {
        self.tick_for(games::foreground());
    }
    fn tick_for(&mut self, pid: u32) {
        self.detect(pid);
        if let Some(cap) = &mut self.cap
            && let Err(e) = cap.poll()
        {
            self.stop_capture();
            self.retry = Some(Instant::now());
            self.capture_fails = self.capture_fails.saturating_add(1);
            if self.capture_fails >= 2
                && self.settings.profile == Profile::Standard
                && !self.settings.low_gpu_tip_dismissed
                && self.low_gpu_hint.is_none()
            {
                self.low_gpu_hint = Some(
                    crate::i18n::t(
                        self.settings.lang,
                        "Tekrarlayan kare gecikmesi/hatası görüldü. İstersen Düşük GPU Modu'nu dene.",
                    )
                    .into(),
                );
            }
            let _ = fs::write(self.root.join("last-error.txt"), e.to_string());
            self.tell(e, true);
        }
        if self.collect() {
            self.pending(false);
            if self
                .record
                .as_ref()
                .and_then(|r| r.stop_at)
                .is_some_and(|deadline| Instant::now() >= deadline)
            {
                self.record = None;
            }
            if self.record.is_none() && !self.active && !self.settings.desktop {
                self.stop_capture();
            }
        }
        self.results();
        if self
            .message
            .as_ref()
            .is_some_and(|(_, err, t)| t.elapsed().as_secs() > if *err { 14 } else { 5 })
        {
            self.message = None;
        }
    }
    fn results(&mut self) {
        while let Ok(saved) = self.rx.try_recv() {
            self.jobs -= 1;
            if self.record.as_ref().is_some_and(|r| r.id == saved.id) {
                self.record = None;
                if !self.active && !self.settings.desktop {
                    self.stop_capture();
                }
            }
            match saved.result {
                Ok(path) => {
                    self.refresh();
                    let name = path.file_name().unwrap().to_string_lossy();
                    let msg = crate::i18n::saved(self.settings.lang, &name);
                    self.tell(msg, false);
                }
                Err(e) => {
                    let msg = crate::i18n::save_error(self.settings.lang, &e.to_string());
                    self.tell(msg, true);
                }
            }
        }
    }
    pub fn shutdown(&mut self) {
        self.stop_capture();
        self.ring = Ring::new();
        while self.jobs > 0 {
            self.results();
            std::thread::sleep(Duration::from_millis(30));
        }
    }
    pub fn extra_game(&mut self, path: &Path) {
        if let Some(name) = path.file_name().and_then(|s| s.to_str()) {
            if let Some(pos) = self
                .settings
                .extra
                .iter()
                .position(|n| n.eq_ignore_ascii_case(name))
            {
                self.settings.extra.remove(pos);
                let msg = crate::i18n::game_list_change(self.settings.lang, name, false);
                self.tell(msg, false);
            } else {
                self.settings.extra.push(name.to_owned());
                let msg = crate::i18n::game_list_change(self.settings.lang, name, true);
                self.tell(msg, false);
            }
            self.previous_pid = 0;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        io::{Read, Write},
        net::TcpStream,
        process::{Command, Stdio},
        thread,
    };

    #[test]
    fn game_fixture() {
        if env::var_os("REWIN_STUB").is_some() {
            let _ = std::io::stdin().read(&mut [0]);
        }
    }

    fn send_event(kills: u32) -> Result<()> {
        let body=serde_json::json!({"map":{"phase":"live"},"provider":{"steamid":"1"},"player":{"steamid":"1","match_stats":{"kills":kills}}}).to_string();
        let mut stream = TcpStream::connect("127.0.0.1:38942")?;
        stream.set_read_timeout(Some(Duration::from_secs(2)))?;
        write!(
            stream,
            "POST /rewin HTTP/1.1\r\nContent-Length: {}\r\n\r\n{}",
            body.len(),
            body
        )?;
        let mut response = String::new();
        stream.read_to_string(&mut response)?;
        ensure!(response.starts_with("HTTP/1.1 200"));
        Ok(())
    }

    #[test]
    #[ignore = "Desktop capture with local CS2 event simulation"]
    fn game_events() -> Result<()> {
        let root = env::temp_dir().join(format!(
            "rewin-events-{}",
            std::time::UNIX_EPOCH.elapsed()?.as_nanos()
        ));
        fs::create_dir(&root)?;
        let mut model = App::load(root.clone())?;
        model.settings.folder = root.clone();
        model.settings.fps = 30;
        model.settings.desktop = false;
        model.settings.seconds = 4;
        model.settings.height = 720;
        model.cs_enabled = true;
        let exe = env::current_exe()?;
        model.extra_game(&exe);
        let mut child = Command::new(&exe)
            .args(["--exact", "app::tests::game_fixture"])
            .env("REWIN_STUB", "1")
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .spawn()?;
        let pid = child.id();
        let outcome = (|| -> Result<()> {
            model.tick_for(pid);
            ensure!(model.cap.is_some() && model.active, "Detection failed");
            model.game.as_mut().unwrap().name = "CS2".into();
            model.tick_for(pid);
            ensure!(model.cs.is_some());
            send_event(0)?;
            model.toggle_record()?;
            for i in 0..84 {
                thread::sleep(Duration::from_millis(110));
                if i == 15 || i == 20 {
                    send_event(if i == 15 { 1 } else { 2 })?;
                }
                if i == 25 {
                    model.request(4)?;
                }
                if i == 36 {
                    model.toggle_record()?;
                }
                model.tick_for(pid);
            }
            ensure!(model.record.is_none() && model.cap.is_some());
            model.tick_for(0);
            ensure!(model.cap.is_none() && model.length() > 0);
            drop(child.stdin.take());
            child.wait()?;
            model.tick_for(0);
            ensure!(model.game.is_none());
            model.shutdown();
            let names: Vec<_> = model
                .recent
                .iter()
                .map(|f| f.path.file_name().unwrap().to_string_lossy().to_string())
                .collect();
            println!("{names:?}");
            ensure!(
                names.len() == 4
                    && ["Eleme", "Oyun sonu", "Kayıt", "Klip"]
                        .iter()
                        .all(|s| names.iter().any(|n| n.contains(s)))
            );
            for f in &model.recent {
                let info = Command::new("ffprobe")
                    .args([
                        "-v",
                        "error",
                        "-show_entries",
                        "stream=codec_name,duration,r_frame_rate,nb_frames",
                        "-of",
                        "json",
                    ])
                    .arg(&f.path)
                    .output()?;
                let data: serde_json::Value = serde_json::from_slice(&info.stdout)?;
                println!("{data}");
                let v = &data["streams"][0];
                let a = &data["streams"][1];
                ensure!(
                    info.status.success() && v["codec_name"] == "h264" && a["codec_name"] == "aac"
                );
                ensure!(v["r_frame_rate"] == "30/1");
                let video = v["duration"].as_str().unwrap().parse::<f64>()?;
                if f.path.to_string_lossy().contains("Eleme") {
                    ensure!((video - 4.).abs() < 0.04);
                }
                let marks = crate::markers::load(&f.path, (video * 1000.) as u64)?;
                println!("markers: {marks:?}");
                if !f.path.to_string_lossy().contains("Oyun sonu") {
                    ensure!(
                        marks.len() == 2
                            && marks[1].ms > marks[0].ms
                            && marks
                                .iter()
                                .all(|m| m.kind == crate::markers::Kind::Cs2 && m.count == 1)
                    );
                }
                let audio = a["duration"].as_str().unwrap().parse::<f64>()?;
                let count = v["nb_frames"].as_str().unwrap().parse::<f64>()?;
                // AAC priming can extend the first MP4 fragment by one packet.
                ensure!((video - count / 30.).abs() < 0.04 && (video - audio).abs() < 0.12);
            }
            Ok(())
        })();
        drop(child.stdin.take());
        let _ = child.wait();
        model.shutdown();
        drop(model);
        let metadata = root.join(".rewin");
        if let Ok(entries) = fs::read_dir(&metadata) {
            for f in entries.flatten() {
                let _ = fs::remove_file(f.path());
            }
            let _ = fs::remove_dir(metadata);
        }
        for entry in fs::read_dir(&root)?.flatten() {
            if entry.path().extension().is_some_and(|s| s == "mp4") {
                fs::remove_file(entry.path())?;
            }
        }
        let _ = fs::remove_dir(root);
        outcome
    }

    #[test]
    fn settings_backward_compat_defaults() -> Result<()> {
        let legacy = serde_json::json!({
            "desktop": true,
            "seconds": 30,
            "height": 0,
            "fps": 60,
            "rate": 14,
            "display": 0
        });
        let s: Settings = serde_json::from_value(legacy)?;
        assert_eq!(s.profile, Profile::Standard);
        assert_eq!(s.low_preset, LowPreset::P720F30);
        assert!(!s.low_gpu_tip_dismissed);
        assert_eq!(s.lang, crate::i18n::Lang::Tr);
        Ok(())
    }
}
