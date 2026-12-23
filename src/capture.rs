use crate::{app::Settings, audio};
use anyhow::{Context, Result, bail, ensure};
use chrono::Local;
use std::{
    collections::VecDeque,
    env,
    fs::{self, File},
    io::{self, Read, Write},
    os::windows::{
        io::{AsRawHandle, FromRawHandle, OwnedHandle},
        process::CommandExt,
    },
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    ptr::null,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Sender, SyncSender},
    },
    thread,
    time::{Duration, Instant},
};
use windows_sys::Win32::System::JobObjects::*;

pub const KEEP: usize = 300;

pub fn ffmpeg() -> Result<Command> {
    let mut paths = vec![env::current_exe()?.with_file_name("ffmpeg.exe")];
    if let Some(local) = env::var_os("LOCALAPPDATA") {
        let winget = PathBuf::from(local).join("Microsoft/WinGet");
        paths.push(winget.join("Links/ffmpeg.exe"));
        let pkg = winget.join("Packages/Gyan.FFmpeg_Microsoft.Winget.Source_8wekyb3d8bbwe");
        for dir in fs::read_dir(pkg).into_iter().flatten().flatten() {
            paths.push(dir.path().join("bin/ffmpeg.exe"));
        }
    }
    paths.extend(
        env::split_paths(&env::var_os("PATH").unwrap_or_default())
            .filter(|p| p.is_absolute())
            .map(|p| p.join("ffmpeg.exe")),
    );
    let exe = paths
        .into_iter()
        .find(|p| p.is_file())
        .context("FFmpeg bulunamadı. ffmpeg.exe dosyasını Rewin'in yanına koy.")?;
    let mut cmd = Command::new(exe);
    cmd.creation_flags(0x08000000)
        .args([
            "-hide_banner",
            "-nostats",
            "-loglevel",
            "error",
            "-xerror",
            "-n",
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::null());
    Ok(cmd)
}

// The OS terminates the encoder even if the tray process crashes.
pub(crate) fn bind_job(child: &Child) -> io::Result<OwnedHandle> {
    unsafe {
        let raw = CreateJobObjectW(null(), null());
        if raw.is_null() {
            return Err(io::Error::last_os_error());
        }
        let job = OwnedHandle::from_raw_handle(raw);
        let mut info: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
        info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        if SetInformationJobObject(
            raw,
            JobObjectExtendedLimitInformation,
            (&info as *const JOBOBJECT_EXTENDED_LIMIT_INFORMATION).cast(),
            size_of_val(&info) as u32,
        ) == 0
            || AssignProcessToJobObject(raw, child.as_raw_handle()) == 0
        {
            return Err(io::Error::last_os_error());
        }
        Ok(job)
    }
}

struct Session(PathBuf, std::sync::Mutex<crate::markers::Timeline>);
impl Session {
    fn new(path: PathBuf) -> Self {
        Self(path, std::sync::Mutex::new(crate::markers::Timeline::new()))
    }
}
impl Drop for Session {
    fn drop(&mut self) {
        for entry in fs::read_dir(&self.0).into_iter().flatten().flatten() {
            let name = entry.file_name();
            let name = name.to_string_lossy();
            if name == "capture.log"
                || name
                    .strip_suffix(".ts")
                    .is_some_and(|s| s.len() == 9 && s.bytes().all(|b| b.is_ascii_digit()))
            {
                let _ = fs::remove_file(entry.path());
            }
        }
        let _ = fs::remove_dir(&self.0);
    }
}
pub fn clean_stale(root: &Path) {
    for entry in fs::read_dir(root).into_iter().flatten().flatten() {
        let name = entry.file_name();
        if name
            .to_string_lossy()
            .strip_prefix("ring-")
            .is_some_and(|s| s.parse::<u128>().is_ok())
            && entry
                .file_type()
                .is_ok_and(|x| x.is_dir() && !x.is_symlink())
        {
            drop(Session::new(entry.path()))
        }
    }
}

pub struct Part {
    path: PathBuf,
    session: Arc<Session>,
    index: u64,
}
impl Drop for Part {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.path);
    }
}
pub type Chunk = Arc<Part>;

pub struct Ring {
    pub parts: VecDeque<Chunk>,
    pub limit: usize,
}
impl Ring {
    pub fn new() -> Self {
        Self {
            parts: VecDeque::new(),
            limit: 60,
        }
    }
    pub fn extend(&mut self, part: Chunk) {
        while self.parts.len() >= self.limit.max(1) {
            self.parts.pop_front();
        }
        self.parts.push_back(part);
    }
    pub fn tail(&self, n: usize) -> impl Iterator<Item = Chunk> + '_ {
        self.parts
            .iter()
            .skip(self.parts.len().saturating_sub(n))
            .cloned()
    }
}

pub struct Capture {
    child: Child,
    _job: OwnedHandle,
    session: Arc<Session>,
    pub next: u64,
    pub last: Instant,
    stop: Arc<AtomicBool>,
    pub meters: audio::Meters,
    pub mic_noise: Arc<crate::denoise::Control>,
    done: bool,
}
impl Capture {
    pub fn start(root: &Path, s: &Settings) -> Result<Self> {
        let (fps, mbps, monitor) = (s.fps, s.rate, s.display);
        let mut cmd = ffmpeg()?;
        let directory = root.join(format!(
            "ring-{}",
            std::time::UNIX_EPOCH.elapsed()?.as_nanos()
        ));
        fs::create_dir_all(&directory)?;
        let session = Arc::new(Session::new(directory));
        cmd.current_dir(&session.0)
            .stderr(File::create(session.0.join("capture.log"))?);
        let sound = s.sources.iter().any(Option::is_some);
        let meters: audio::Meters = Arc::new(Default::default());
        let mic_noise = Arc::new(crate::denoise::Control::new(s.mic_noise));
        for (meter, gain) in meters.iter().zip(s.gains) {
            meter.gain.store(gain, Ordering::Relaxed);
        }
        if sound {
            cmd.args([
                "-probesize",
                "32",
                "-analyzeduration",
                "0",
                "-f",
                "s16le",
                "-ar",
                &audio::RATE.to_string(),
                "-ac",
                "2",
                "-i",
                "pipe:0",
            ]);
        }
        let grab = format!("ddagrab=output_idx={monitor}:framerate={fps}:draw_mouse=1");
        if s.height == 0 {
            cmd.args([
                "-filter_complex_threads",
                "1",
                "-filter_complex",
                &format!("{grab}[v]"),
                "-map",
                "[v]",
            ]);
        } else {
            // A separate lavfi input keeps the software scaler advancing while
            // WASAPI is streaming, even when the source desktop is static.
            let input = format!(
                "{grab},hwdownload,format=bgra,scale=-2:{}:flags=fast_bilinear:threads=2,format=bgra",
                s.height
            );
            cmd.args([
                "-f",
                "lavfi",
                "-i",
                &input,
                "-map",
                if sound { "1:v" } else { "0:v" },
            ]);
        }
        if sound {
            cmd.args([
                "-map",
                "0:a",
                "-c:a",
                "aac",
                "-b:a",
                "160k",
                "-threads:a",
                "1",
                "-shortest",
            ]);
        }
        let rate = fps.to_string();
        cmd.args([
            "-c:v",
            "h264_nvenc",
            "-preset",
            "p4",
            "-tune",
            "ll",
            "-rc",
            "vbr",
            "-cq",
            "21",
            "-b:v",
            &format!("{mbps}M"),
            "-maxrate",
            &format!("{}M", mbps * 3 / 2),
            "-bufsize",
            &format!("{}M", mbps * 2),
            "-bf",
            "0",
            "-rc-lookahead",
            "0",
            "-surfaces",
            "4",
            "-delay",
            "0",
            "-g",
            &rate,
            "-r",
            &rate,
            "-fps_mode",
            "cfr",
            "-f",
            "segment",
            "-segment_time",
            "1",
            "-segment_format",
            "mpegts",
            "-segment_format_options",
            "mpegts_flags=+initial_discontinuity+resend_headers",
            "%09d.ts",
        ]);
        let mut child = cmd.spawn().context("FFmpeg başlatılamadı")?;
        let job = bind_job(&child).inspect_err(|_| {
            let _ = child.kill();
        })?;
        let stop = Arc::new(AtomicBool::new(false));
        if sound {
            audio::feed(
                s.sources.clone(),
                meters.clone(),
                mic_noise.clone(),
                child.stdin.take().unwrap(),
                stop.clone(),
            );
        }
        Ok(Self {
            child,
            _job: job,
            session,
            next: 0,
            last: Instant::now(),
            stop,
            meters,
            mic_noise,
            done: false,
        })
    }
    fn file(&self, n: u64) -> PathBuf {
        self.session.0.join(format!("{n:09}.ts"))
    }
    pub fn mark(&self, at: Instant, count: u32) {
        self.session.1.lock().unwrap().kills.push((at, count));
    }
    pub fn exported_until(&self) -> Instant {
        self.session.1.lock().unwrap().origin + Duration::from_secs(self.next)
    }
    pub fn poll(&mut self) -> Result<()> {
        if self.child.try_wait()?.is_some() || self.last.elapsed() > Duration::from_secs(9) {
            let log = fs::read_to_string(self.session.0.join("capture.log")).unwrap_or_default();
            bail!(
                "Yakalama durdu. NVENC ve ekran seçimini kontrol et. {}",
                log.chars().take(400).collect::<String>()
            );
        }
        Ok(())
    }
    // Only hand off a segment after FFmpeg has opened its successor.
    pub fn pop(&mut self) -> Option<Chunk> {
        if !self.done && !self.file(self.next + 1).exists() {
            return None;
        }
        let path = self.file(self.next);
        let metadata = fs::metadata(&path).ok()?;
        if metadata.len() == 0 {
            return None;
        }
        if self.next == 0
            && let Ok(created) = metadata.created()
            && let Ok(age) = created.elapsed()
            && age < Duration::from_secs(15)
        {
            self.session.1.lock().unwrap().origin = Instant::now() - age;
        }
        self.next += 1;
        self.last = Instant::now();
        Some(Arc::new(Part {
            path,
            session: self.session.clone(),
            index: self.next - 1,
        }))
    }
    pub fn finish(&mut self) {
        if self.done {
            return;
        }
        self.stop.store(true, Ordering::Relaxed);
        if let Some(mut pipe) = self.child.stdin.take() {
            let _ = pipe.write_all(b"q\n");
        }
        let start = Instant::now();
        while matches!(self.child.try_wait(), Ok(None))
            && start.elapsed() < Duration::from_millis(1600)
        {
            thread::sleep(Duration::from_millis(20));
        }
        let _ = self.child.kill();
        let _ = self.child.wait();
        self.done = true;
    }
}
impl Drop for Capture {
    fn drop(&mut self) {
        self.finish();
    }
}

pub struct Saved {
    pub id: u64,
    pub result: Result<PathBuf>,
}

pub fn export(
    folder: &Path,
    label: &str,
    id: u64,
    notify: Sender<Saved>,
    live: bool,
) -> Result<SyncSender<Chunk>> {
    fs::create_dir_all(folder)?;
    let path = folder.join(format!(
        "{} {}-{:03}.mp4",
        label,
        Local::now().format("%Y-%m-%d %H.%M.%S%.3f"),
        id
    ));
    let mut cmd = ffmpeg()?;
    cmd.stderr(Stdio::piped()).args([
        "-probesize",
        "1M",
        "-analyzeduration",
        "800000",
        "-f",
        "mpegts",
        "-i",
        "pipe:0",
        "-map",
        "0:v:0",
        "-map",
        "0:a?",
        "-c",
        "copy",
        "-bsf:a",
        "aac_adtstoasc",
    ]);
    if live {
        cmd.args(["-movflags", "+hybrid_fragmented+frag_keyframe"]);
    }
    cmd.arg(&path);
    let (tx, rx) = mpsc::sync_channel::<Chunk>(KEEP + 4);
    thread::spawn(move || {
        let result = (|| -> Result<PathBuf> {
            let mut child = cmd.spawn()?;
            let mut pipe = child.stdin.take().unwrap();
            let stderr = child.stderr.take().unwrap();
            let errors = thread::spawn(move || {
                let mut bytes = Vec::new();
                let _ = stderr.take(16384).read_to_end(&mut bytes);
                String::from_utf8_lossy(&bytes).into_owned()
            });
            let mut first = None;
            let write = (|| -> io::Result<()> {
                for part in rx {
                    first.get_or_insert_with(|| (part.session.clone(), part.index));
                    io::copy(&mut File::open(&part.path)?, &mut pipe)?;
                }
                Ok(())
            })();
            drop(pipe);
            let status = child.wait()?;
            let error = errors.join().unwrap_or_default();
            ensure!(status.success(), "MP4 oluşturulamadı. {error}");
            write?;
            ensure!(fs::metadata(&path)?.len() > 0, "Dosya boş");
            if let Some((session, index)) = first
                && let Some(ms) = crate::library::duration_ms(&path)
            {
                let marks = session.1.lock().unwrap().window(index, ms);
                if !marks.is_empty() || crate::markers::legacy(&path) {
                    crate::markers::save(&path, &marks)
                        .context("Video kaydedildi ancak eleme işaretleri yazılamadı")?;
                }
            }
            Ok(path)
        })();
        #[cfg(test)]
        eprintln!("{result:?}");
        let _ = notify.send(Saved { id, result });
    });
    Ok(tx)
}
