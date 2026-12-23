use super::capture::*;
use anyhow::{Result, ensure};
use std::{
    fs,
    process::Command,
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};

struct TestDir(std::path::PathBuf);
impl Drop for TestDir {
    fn drop(&mut self) {
        for entry in fs::read_dir(&self.0).into_iter().flatten().flatten() {
            if entry.path().extension().is_some_and(|s| s == "mp4") {
                let _ = fs::remove_file(entry.path());
            }
        }
        let _ = fs::remove_dir(&self.0);
    }
}

#[test]
#[ignore = "Captures the desktop and loopback to a temporary directory"]
fn desktop() -> Result<()> {
    let path = std::env::temp_dir().join(format!("rewin-check-{}", std::process::id()));
    fs::create_dir(&path)?;
    let temp = TestDir(path);
    let folder = &temp.0;
    let (tx, rx) = mpsc::channel();
    let short = std::env::var_os("REWIN_SHORT").is_some();
    let sound = std::env::var_os("REWIN_MUTE").is_none();
    let start = Instant::now();
    let mut ring = Ring::new();
    let mut settings = crate::app::Settings::default();
    if !sound {
        settings.sources = [None, None, None];
    }
    let mut cap = Capture::start(folder, &settings)?;
    let full = export(folder, "Full", 0, tx.clone(), true)?;
    let target = if short { 5 } else { 65 };
    loop {
        thread::sleep(Duration::from_millis(120));
        cap.poll()?;
        while let Some(chunk) = cap.pop() {
            full.try_send(chunk.clone())?;
            ring.extend(chunk);
            if cap.next == 1 || cap.next % 10 == 0 {
                println!("{} segments at {:?}", cap.next, start.elapsed());
            }
        }
        if cap.next >= target {
            break;
        }
    }
    for len in [30, 60] {
        let clip = export(folder, "Clip", len, tx.clone(), false)?;
        for p in ring.tail(len as usize) {
            clip.try_send(p)?;
        }
    }
    cap.finish();
    while let Some(chunk) = cap.pop() {
        full.try_send(chunk)?;
    }
    drop(full);
    println!("Elapsed {:?}", start.elapsed());
    for _ in 0..3 {
        let saved = rx.recv_timeout(Duration::from_secs(12))?;
        let path = saved.result?;
        let info = Command::new("ffprobe")
            .args([
                "-v",
                "error",
                "-show_entries",
                "stream=codec_name,width,height,duration,start_time,r_frame_rate",
                "-of",
                "json",
            ])
            .arg(&path)
            .output()?;
        println!(
            "{} {} KB {}",
            saved.id,
            fs::metadata(&path)?.len() / 1024,
            String::from_utf8_lossy(&info.stdout)
        );
        let v: serde_json::Value = serde_json::from_slice(&info.stdout)?;
        let streams = v["streams"].as_array().unwrap();
        ensure!(streams.len() == if sound { 2 } else { 1 });
        let duration = |i: usize| {
            streams[i]["duration"]
                .as_str()
                .unwrap()
                .parse::<f64>()
                .unwrap()
        };
        let expected = if saved.id == 0 || short {
            target
        } else {
            saved.id
        };
        ensure!((duration(0) - expected as f64).abs() < 1.3);
        if sound {
            ensure!((duration(0) - duration(1)).abs() < 0.15);
        }
        ensure!(
            Command::new("ffmpeg")
                .args(["-v", "error", "-xerror", "-i"])
                .arg(&path)
                .args(["-t", "0.3", "-f", "null", "NUL"])
                .status()?
                .success()
        );
    }
    Ok(())
}

#[test]
#[ignore = "Plays a quiet tone and verifies loopback in the resulting MP4"]
fn loopback_signal() -> Result<()> {
    use crate::app::Settings;
    use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
    let device = cpal::default_host().default_output_device().unwrap();
    let config = device.default_output_config()?.config();
    let freq = 697f32;
    let phase = std::f32::consts::TAU * freq / config.sample_rate.0 as f32;
    let count = config.sample_rate.0 as usize;
    let mut n = 0usize;
    let path = std::env::temp_dir().join(format!("rewin-tone-{}", std::process::id()));
    fs::create_dir(&path)?;
    let temp = TestDir(path);
    let mut settings = Settings {
        height: 720,
        fps: 90,
        ..Default::default()
    };
    settings.sources[0] = Some(device.name()?);
    println!("Testing {:?}", settings.sources);
    let mut cap = Capture::start(&temp.0, &settings)?;
    thread::sleep(Duration::from_millis(1400));
    cap.poll()?;
    let stream = device.build_output_stream(
        &config,
        move |d: &mut [f32], _| {
            for frame in d.chunks_exact_mut(config.channels as usize) {
                let gain = if n < count {
                    0.003 * (1. - (n as f32 * std::f32::consts::TAU / count as f32).cos())
                } else {
                    0.
                };
                frame.fill(gain * (phase * n as f32).sin());
                n += 1;
            }
        },
        |e| eprintln!("{e}"),
        None,
    )?;
    stream.play()?;
    thread::sleep(Duration::from_millis(2200));
    drop(stream);
    cap.poll()?;
    let first = cap
        .pop()
        .ok_or_else(|| anyhow::anyhow!("No live scaled video segment"))?;
    cap.finish();
    let (tx, rx) = mpsc::channel();
    let clip = export(&temp.0, "Tone", 0, tx, false)?;
    clip.try_send(first)?;
    while let Some(p) = cap.pop() {
        clip.try_send(p)?;
    }
    drop(clip);
    let path = rx.recv_timeout(Duration::from_secs(10))?.result?;
    let info = Command::new("ffprobe")
        .args([
            "-v",
            "error",
            "-show_entries",
            "stream=width,height,codec_name,r_frame_rate",
            "-of",
            "csv",
        ])
        .arg(&path)
        .output()?;
    let video = String::from_utf8(info.stdout)?;
    println!("{video}");
    ensure!(video.contains("720") && video.contains("90/1"));
    let output = Command::new("ffmpeg")
        .args(["-loglevel", "error", "-i"])
        .arg(path)
        .args(["-vn", "-ac", "1", "-ar", "8000", "-f", "f32le", "pipe:1"])
        .output()?;
    let samples: Vec<_> = output
        .stdout
        .as_chunks::<4>()
        .0
        .iter()
        .map(|s| f32::from_le_bytes(*s))
        .collect();
    let peak = samples
        .as_chunks::<800>()
        .0
        .iter()
        .map(|block| {
            let mut re = 0.;
            let mut im = 0.;
            for (i, x) in block.iter().enumerate() {
                let (si, co) = (std::f32::consts::TAU * freq * i as f32 / 8000.).sin_cos();
                re += x * co;
                im += x * si;
            }
            re.hypot(im) / 400.
        })
        .fold(0f32, f32::max);
    println!("697 Hz peak {peak}");
    ensure!(peak > 0.0002, "Test signal not found");
    Ok(())
}
