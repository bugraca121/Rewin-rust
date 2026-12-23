use crate::{app::Recent, capture};
use std::{
    fs::File,
    io::{Read, Seek, SeekFrom},
    path::{Path, PathBuf},
    process::Stdio,
    sync::mpsc::{self, Receiver},
    thread,
};

pub const W: usize = 320;
pub const H: usize = 180;
pub const ROW: i32 = 223;
pub const SORTS: [&str; 3] = ["En yeni", "En büyük", "En uzun"];
pub fn size(bytes: u64) -> String {
    let mb = bytes as f64 / 1048576.;
    if mb >= 1000. {
        format!("{:.2} GB", mb / 1000.)
    } else {
        format!("{mb:.1} MB")
    }
}
fn fold(s: &str) -> String {
    s.replace('İ', "i").to_lowercase().replace('ı', "i")
}
fn game(f: &Recent) -> String {
    let name = f.path.file_stem().unwrap_or_default().to_string_lossy();
    for suffix in [" - Klip ", " - Kayıt ", " - Eleme ", " - Oyun sonu "] {
        if let Some((title, _)) = name.rsplit_once(suffix) {
            return title.to_owned();
        }
    }
    "Diğer".into()
}
type Times = std::collections::HashMap<PathBuf, (std::time::SystemTime, u64, u64)>;

pub struct Preview {
    pub path: PathBuf,
    pub rgb: Vec<u8>,
    pub duration: String,
    pub badge: Option<String>,
}
pub fn full(f: &Recent) -> bool {
    let name = f.path.file_name().unwrap_or_default().to_string_lossy();
    name.starts_with("Kayıt ") || name.contains(" - Kayıt ")
}
pub fn duration_ms(path: &Path) -> Option<u64> {
    // Skip the video payload and read the MP4 movie header directly.
    let mut f = File::open(path).ok()?;
    let mut header = [0u8; 8];
    let mut pos = 0u64;
    let len = f.metadata().ok()?.len();
    while pos < len {
        f.seek(SeekFrom::Start(pos)).ok()?;
        f.read_exact(&mut header).ok()?;
        let mut size = u32::from_be_bytes(header[..4].try_into().ok()?) as u64;
        if size == 1 {
            let mut extended = [0; 8];
            f.read_exact(&mut extended).ok()?;
            size = u64::from_be_bytes(extended);
        }
        if size < 8 {
            return None;
        }
        match &header[4..] {
            b"moov" => pos = f.stream_position().ok()?,
            b"mvhd" => {
                let mut data = [0; 32];
                f.read_exact(&mut data).ok()?;
                let at = if data[0] == 1 { 20 } else { 12 };
                let scale = u32::from_be_bytes(data[at..at + 4].try_into().ok()?) as f64;
                if scale == 0. {
                    return None;
                }
                let ticks = if at == 20 {
                    u64::from_be_bytes(data[24..].try_into().ok()?)
                } else {
                    u32::from_be_bytes(data[16..20].try_into().ok()?) as u64
                };
                return Some((ticks as f64 * 1000.0 / scale).round() as u64);
            }
            _ => pos = pos.checked_add(size)?,
        }
    }
    None
}
pub(crate) fn frame(path: &Path) -> Option<Vec<u8>> {
    let mut cmd = capture::ffmpeg().ok()?;
    let out = cmd
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .args(["-threads", "1", "-ss", "0.15", "-i"])
        .arg(path)
        .args([
            "-filter_threads",
            "1",
            "-vf",
            &format!("scale={W}:{H}:force_original_aspect_ratio=increase,crop={W}:{H}"),
            "-frames:v",
            "1",
            "-threads",
            "1",
            "-pix_fmt",
            "bgr24",
            "-f",
            "rawvideo",
            "pipe:1",
        ])
        .output()
        .ok()?;
    (out.status.success() && out.stdout.len() == W * H * 3).then_some(out.stdout)
}
#[derive(Default)]
pub struct Library {
    pub filter: usize,
    pub scroll: i32,
    pub target: i32,
    pub query: String,
    pub game: Option<String>,
    pub sort: usize,
    pub games: Vec<String>,
    times: Times,
    durations: Option<Receiver<Times>>,
    pub indices: Vec<usize>,
    pub images: Vec<Preview>,
    pending: Option<Receiver<Preview>>,
}
impl Library {
    pub fn clear_previews(&mut self) {
        self.images.clear();
        self.durations = None;
        self.times.clear();
        self.pending = None;
    }
    pub fn max_scroll(&self) -> i32 {
        (self.indices.len().div_ceil(3) as i32 - 2).max(0) * ROW
    }
    pub fn visible(&self) -> impl Iterator<Item = usize> + '_ {
        self.indices
            .iter()
            .skip((self.scroll / ROW) as usize * 3)
            .take(if self.scroll % ROW == 0 { 6 } else { 9 })
            .copied()
    }
    pub fn moving(&self) -> bool {
        self.scroll != self.target
    }
    pub fn advance(&mut self, files: &[Recent]) {
        let diff = self.target - self.scroll;
        self.scroll += diff.signum() * ((diff.abs() + 2) / 3);
        self.retain_visible(files);
    }
    fn retain_visible(&mut self, files: &[Recent]) {
        let active: Vec<_> = self.visible().map(|i| &files[i].path).collect();
        self.images.retain(|img| active.contains(&&img.path));
    }
    pub fn reset(&mut self, files: &[Recent]) {
        self.scroll = 0;
        self.target = 0;
        self.update(files)
    }
    pub fn sorting(&self) -> bool {
        self.sort == 2 && self.durations.is_some()
    }
    pub fn update(&mut self, files: &[Recent]) {
        let query = fold(self.query.trim());
        self.games = files.iter().map(game).collect();
        self.games.sort();
        self.games.dedup();
        if self.game.as_ref().is_some_and(|g| !self.games.contains(g)) {
            self.game = None
        }
        self.indices = files
            .iter()
            .enumerate()
            .filter(|(_, f)| {
                (match self.filter {
                    1 => !full(f),
                    2 => full(f),
                    _ => true,
                }) && self.game.as_ref().is_none_or(|g| g == &game(f))
                    && (query.is_empty()
                        || fold(&f.path.file_stem().unwrap_or_default().to_string_lossy())
                            .contains(&query))
            })
            .map(|(i, _)| i)
            .collect();
        if self.sort == 1 {
            self.indices
                .sort_by_key(|&i| std::cmp::Reverse(files[i].size))
        }
        if self.sort == 2 {
            self.indices
                .sort_by_key(|&i| std::cmp::Reverse(self.times.get(&files[i].path).map(|t| t.2)));
            if self.durations.is_none() {
                let missing: Vec<_> = self
                    .indices
                    .iter()
                    .map(|&i| &files[i])
                    .filter(|f| {
                        self.times
                            .get(&f.path)
                            .is_none_or(|t| (t.0, t.1) != (f.time, f.size))
                    })
                    .map(|f| (f.path.clone(), f.time, f.size))
                    .collect();
                if !missing.is_empty() {
                    let (tx, rx) = mpsc::channel();
                    self.durations = Some(rx);
                    thread::spawn(move || {
                        let mut times = Times::new();
                        for (path, time, size) in missing {
                            let ms = duration_ms(&path).unwrap_or_default();
                            times.insert(path, (time, size, ms));
                            if times.len() == 64 && tx.send(std::mem::take(&mut times)).is_err() {
                                return;
                            }
                        }
                        let _ = tx.send(times);
                    });
                }
            }
        }
        self.scroll = self.scroll.min(self.max_scroll());
        self.target = self.target.min(self.max_scroll());
        self.retain_visible(files);
    }
    pub fn pump(&mut self, files: &[Recent]) -> bool {
        let mut changed = false;
        if let Some(rx) = &self.durations {
            loop {
                match rx.try_recv() {
                    Ok(batch) => self.times.extend(batch),
                    Err(mpsc::TryRecvError::Empty) => break,
                    Err(_) => {
                        self.durations = None;
                        self.update(files);
                        changed = true;
                        break;
                    }
                }
            }
        }
        if let Some(rx) = &self.pending {
            match rx.try_recv() {
                Ok(preview) => {
                    if self.visible().any(|i| files[i].path == preview.path) {
                        self.images.push(preview);
                        changed = true;
                    }
                    self.pending = None;
                }
                Err(mpsc::TryRecvError::Empty) => return changed,
                Err(_) => self.pending = None,
            }
        }
        let path = self
            .visible()
            .map(|i| &files[i].path)
            .find(|p| !self.images.iter().any(|v| v.path == **p))
            .cloned();
        if let Some(path) = path {
            let (tx, rx) = mpsc::channel();
            self.pending = Some(rx);
            thread::spawn(move || {
                let duration = duration_ms(&path);
                let badge = duration
                    .and_then(|ms| crate::markers::load(&path, ms).ok())
                    .filter(|marks| !marks.is_empty())
                    .map(|marks| {
                        if marks
                            .iter()
                            .any(|m| m.kind == crate::markers::Kind::Estimated)
                        {
                            "Tahmini".to_owned()
                        } else {
                            format!("{} eleme", marks.iter().map(|m| m.count).sum::<u32>())
                        }
                    });
                let _ = tx.send(Preview {
                    badge,
                    duration: duration.map(crate::player::clock).unwrap_or_default(),
                    rgb: frame(&path).unwrap_or_default(),
                    path,
                });
            });
        }
        changed
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn library_filters_and_scroll() {
        let files: Vec<_> = (0..13)
            .map(|i| Recent {
                path: format!(
                    "{} - {} 2026-12-{i}.mp4",
                    if i % 2 == 0 { "CS2" } else { "İzmir" },
                    if i < 5 { "Kayıt" } else { "Klip" }
                )
                .into(),
                time: std::time::UNIX_EPOCH,
                size: i,
            })
            .collect();
        let mut lib = Library::default();
        lib.update(&files);
        assert_eq!(lib.visible().count(), 6);
        lib.target = lib.max_scroll();
        lib.advance(&files);
        assert!(lib.visible().count() <= 9);
        while lib.moving() {
            lib.advance(&files)
        }
        assert_eq!(lib.visible().last(), Some(12));
        lib.query = "izmir".into();
        lib.filter = 2;
        lib.sort = 1;
        lib.reset(&files);
        assert_eq!(lib.indices, [3, 1]);
        lib.query.clear();
        lib.game = Some("CS2".into());
        lib.reset(&files);
        assert_eq!(lib.indices, [4, 2, 0]);
        for f in &files {
            lib.times
                .insert(f.path.clone(), (f.time, f.size, 20 - f.size));
        }
        lib.sort = 2;
        lib.reset(&files);
        assert_eq!(lib.indices, [0, 2, 4]);
        assert_eq!(size(999 * 1048576), "999.0 MB");
        assert_eq!(size(1752 * 1048576), "1.75 GB");
        assert_eq!(crate::player::clock(60000), "1:00");
    }
}
