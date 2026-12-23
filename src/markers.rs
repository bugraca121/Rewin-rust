use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Cs2,
    Manual,
    Estimated,
}
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub struct Marker {
    pub ms: u64,
    pub count: u32,
    pub kind: Kind,
}

pub struct Timeline {
    pub origin: Instant,
    pub kills: Vec<(Instant, u32)>,
}
impl Timeline {
    pub fn new() -> Self {
        Self {
            origin: Instant::now(),
            kills: Vec::new(),
        }
    }
    // The first segment can precede the Record button by a fraction of a
    // second. Reference the segment that actually went into this specific file.
    pub fn window(&self, first: u64, duration_ms: u64) -> Vec<Marker> {
        let start = self.origin + Duration::from_secs(first);
        self.kills
            .iter()
            .filter_map(|&(at, count)| {
                let ms = at.checked_duration_since(start)?.as_millis() as u64;
                (ms < duration_ms).then_some(Marker {
                    ms,
                    count,
                    kind: Kind::Cs2,
                })
            })
            .collect()
    }
}

pub fn file(video: &Path) -> PathBuf {
    let mut name = video.file_name().unwrap_or_default().to_os_string();
    name.push(".json");
    video.with_file_name(".rewin").join(name)
}
pub fn save(video: &Path, markers: &[Marker]) -> Result<()> {
    let path = file(video);
    fs::create_dir_all(path.parent().context("İşaret klasörü bulunamadı")?)?;
    let tmp = path.with_extension("json.tmp");
    fs::write(&tmp, serde_json::to_vec_pretty(markers)?)?;
    fs::rename(tmp, path)?;
    Ok(())
}
pub fn legacy(path: &Path) -> bool {
    path.file_name()
        .is_some_and(|n| n.to_string_lossy().starts_with("CS2 - Eleme 20"))
}
pub fn load(video: &Path, duration_ms: u64) -> Result<Vec<Marker>> {
    let path = file(video);
    let mut entries: Vec<Marker> = match fs::metadata(&path) {
        Ok(meta) => {
            ensure!(meta.len() <= 4_194_304, "İşaret dosyası çok büyük.");
            serde_json::from_slice(&fs::read(path)?)?
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            // Before 0.4 only the trailing five-second delay was known.
            if legacy(video) && duration_ms > 5000 {
                vec![Marker {
                    ms: duration_ms - 5000,
                    count: 1,
                    kind: Kind::Estimated,
                }]
            } else {
                vec![]
            }
        }
        Err(e) => return Err(e.into()),
    };
    entries.retain(|m| m.ms < duration_ms && (1..=64).contains(&m.count));
    entries.sort_by_key(|m| m.ms);
    Ok(entries)
}

#[test]
fn relative_times_and_boundaries() {
    let mut t = Timeline::new();
    for ms in [999, 1000, 2563, 4099, 4100] {
        t.kills.push((t.origin + Duration::from_millis(ms), 1));
    }
    assert_eq!(
        t.window(1, 3100).iter().map(|e| e.ms).collect::<Vec<_>>(),
        [0, 1563, 3099]
    );
    assert_eq!(t.window(2, 1000)[0].ms, 563);
}

#[test]
fn legacy_estimate_can_be_replaced_or_removed() -> Result<()> {
    let root = std::env::temp_dir().join(format!(
        "rewin-marks-{}",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)?
            .as_nanos()
    ));
    fs::create_dir(&root)?;
    let video = root.join("CS2 - Eleme 2025-01-01.mp4");
    assert_eq!(
        load(&video, 60000)?,
        [Marker {
            ms: 55000,
            count: 1,
            kind: Kind::Estimated
        }]
    );
    assert!(load(&root.join("CS2 - Klip 2025-01-01.mp4"), 60000)?.is_empty());
    let manual = Marker {
        ms: 12400,
        count: 1,
        kind: Kind::Manual,
    };
    save(&video, &[manual])?;
    assert_eq!(load(&video, 60000)?, [manual]);
    save(&video, &[])?;
    assert!(load(&video, 60000)?.is_empty());
    fs::remove_file(file(&video))?;
    fs::remove_dir(root.join(".rewin"))?;
    fs::remove_dir(root)?;
    Ok(())
}
