use crate::denoise::{Control, Filter, Mode};
use anyhow::{Context, Result, bail};
use cpal::{
    Device, FromSample, SampleFormat, SizedSample, Stream,
    traits::{DeviceTrait, HostTrait, StreamTrait},
};
use std::{
    collections::VecDeque,
    io::Write,
    process::ChildStdin,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicU32, Ordering::Relaxed},
    },
    thread,
    time::{Duration, Instant},
};

pub const RATE: u32 = 48000;
pub const FRAMES: usize = 960;
const MIC: usize = 2;

#[derive(Default)]
pub struct Meter {
    pub peak: AtomicU32,
    pub failed: AtomicBool,
    pub gain: AtomicU32,
    pub name: Mutex<String>,
}
pub type Meters = Arc<[Meter; 3]>;

pub fn devices(mic: bool) -> Vec<String> {
    let host = cpal::default_host();
    if mic {
        host.input_devices()
            .into_iter()
            .flatten()
            .filter_map(|d| d.name().ok())
            .collect()
    } else {
        host.output_devices()
            .into_iter()
            .flatten()
            .filter_map(|d| d.name().ok())
            .collect()
    }
}
fn endpoint(mic: bool, name: &str) -> Result<Device> {
    let host = cpal::default_host();
    if name.is_empty() {
        return if mic {
            host.default_input_device()
        } else {
            host.default_output_device()
        }
        .context("Varsayılan aygıt yok");
    }
    let matches = |d: &Device| d.name().is_ok_and(|n| n == name);
    if mic {
        host.input_devices()?.find(matches)
    } else {
        host.output_devices()?.find(matches)
    }
    .context("Aygıt bağlı değil")
}

type Queue = Arc<Mutex<VecDeque<[f32; 2]>>>;
struct Source {
    _stream: Stream,
    queue: Queue,
    device: String,
    filter: Filter,
}

fn build<T: SizedSample>(
    d: &Device,
    c: &cpal::StreamConfig,
    q: Queue,
    levels: Meters,
    slot: usize,
) -> Result<Stream>
where
    f32: FromSample<T>,
{
    let channels = c.channels as usize;
    let step = c.sample_rate.0 as f64 / RATE as f64;
    let mut position = 0.;
    let mut previous = [0f32; 2];
    // WASAPI render endpoints become loopback streams. Convert each endpoint to
    // stereo 48 kHz before mixing, including mono mics and 44.1 kHz headsets.
    let stream = d.build_input_stream(
        c,
        move |data: &[T], _| {
            let mut q = q.lock().unwrap();
            for frame in data.chunks_exact(channels) {
                let mut pair = [
                    frame[0].to_sample::<f32>(),
                    frame[1.min(channels - 1)].to_sample::<f32>(),
                ];
                if channels >= 6 {
                    let center = frame[2].to_sample::<f32>() * 0.707;
                    pair[0] += center + frame[4].to_sample::<f32>() * 0.5;
                    pair[1] += center + frame[5].to_sample::<f32>() * 0.5;
                    if channels >= 8 {
                        pair[0] += frame[6].to_sample::<f32>() * 0.5;
                        pair[1] += frame[7].to_sample::<f32>() * 0.5;
                    }
                }
                while position < 1. {
                    let t = position as f32;
                    let p = [
                        previous[0] + t * (pair[0] - previous[0]),
                        previous[1] + t * (pair[1] - previous[1]),
                    ];
                    if q.len() >= FRAMES * 6 {
                        q.pop_front();
                    }
                    q.push_back(p);
                    position += step;
                }
                previous = pair;
                position -= 1.;
            }
        },
        move |_| levels[slot].failed.store(true, Relaxed),
        None,
    )?;
    stream.play()?;
    Ok(stream)
}
fn start(input: &Device, slot: usize, levels: Meters) -> Result<Source> {
    let fmt = if slot == 2 {
        input.default_input_config()?
    } else {
        input.default_output_config()?
    };
    let queue = Arc::new(Mutex::new(VecDeque::with_capacity(FRAMES * 6)));
    let config = fmt.config();
    macro_rules! listen {
        ($t:ty) => {
            build::<$t>(input, &config, queue.clone(), levels, slot)?
        };
    }
    let stream = match fmt.sample_format() {
        SampleFormat::F32 => listen!(f32),
        SampleFormat::I16 => listen!(i16),
        SampleFormat::U16 => listen!(u16),
        SampleFormat::I32 => listen!(i32),
        SampleFormat::F64 => listen!(f64),
        _ => bail!("Desteklenmeyen aygıt biçimi"),
    };
    Ok(Source {
        _stream: stream,
        queue,
        device: input.name()?,
        filter: Filter::default(),
    })
}

fn connect(names: &[Option<String>; 3], levels: &Meters, sources: &mut [Option<Source>; 3]) {
    let mut primary = String::new();
    for i in 0..3 {
        let Some(selected) = names[i].as_deref() else {
            continue;
        };
        let meter = &levels[i];
        let result = (|| -> Result<()> {
            let dev = endpoint(i == 2, selected)?;
            let name = dev.name()?;
            if i == 0 {
                primary.clone_from(&name);
            }
            if i == 1 && name == primary {
                bail!("Aynı çıkış iki kez seçildi");
            }
            if sources[i].as_ref().is_some_and(|s| s.device == name) && !meter.failed.load(Relaxed)
            {
                return Ok(());
            }
            meter.failed.store(false, Relaxed);
            sources[i] = Some(start(&dev, i, levels.clone())?);
            *meter.name.lock().unwrap() = name;
            Ok(())
        })();
        if let Err(err) = result {
            sources[i] = None;
            meter.failed.store(true, Relaxed);
            meter.peak.store(0, Relaxed);
            *meter.name.lock().unwrap() = err.to_string();
        }
    }
}
fn mix(
    output: &mut [[f32; 2]; FRAMES],
    queue: &Queue,
    meter: &Meter,
    slot: usize,
    filter: &mut Filter,
    control: &Control,
) {
    let gain = meter.gain.load(Relaxed) as f32 * 0.01;
    let mut peak = 0f32;
    let mut samples = [[0.; 2]; FRAMES];
    {
        let mut q = queue.lock().unwrap();
        let count = q.len().min(FRAMES);
        for (sample, queued) in samples.iter_mut().zip(q.drain(..count)) {
            *sample = queued;
        }
    }
    // Never run the filter on the capture callback or on already mixed audio.
    if slot == MIC {
        let mode = if gain > 0. { control.mode() } else { Mode::Off };
        filter.apply(mode, &mut samples);
    }
    for (pair, input) in output.iter_mut().zip(samples) {
        for i in 0..2 {
            let value = input[i] * gain;
            pair[i] += value;
            peak = peak.max(value.abs());
        }
    }
    let level = (peak.clamp(0.0001, 1.).log10() * 40. + 100.).clamp(0., 100.) as u32;
    meter.peak.store(
        level.max(meter.peak.load(Relaxed).saturating_sub(3)),
        Relaxed,
    );
}
pub fn feed(
    names: [Option<String>; 3],
    levels: Meters,
    control: Arc<Control>,
    mut pipe: ChildStdin,
    stop: Arc<AtomicBool>,
) {
    thread::spawn(move || {
        let mut sources = [None, None, None];
        connect(&names, &levels, &mut sources);
        let start = Instant::now();
        let mut next = start;
        let mut check = start;
        let mut pcm = [0u8; FRAMES * 4];
        while !stop.load(Relaxed) {
            next += Duration::from_millis(20);
            thread::sleep(next.saturating_duration_since(Instant::now()));
            if check.elapsed() >= Duration::from_secs(4) {
                connect(&names, &levels, &mut sources);
                check = Instant::now();
            }
            let mut out = [[0.; 2]; FRAMES];
            for (i, source) in sources.iter_mut().enumerate() {
                if let Some(source) = source {
                    mix(
                        &mut out,
                        &source.queue,
                        &levels[i],
                        i,
                        &mut source.filter,
                        &control,
                    );
                }
            }
            for (sample, bytes) in out.as_flattened().iter().zip(pcm.as_chunks_mut::<2>().0) {
                *bytes = ((*sample * 32767.) as i16).to_le_bytes();
            }
            // Continue sending silence when Windows has no active playback.
            if pipe.write_all(&pcm).is_err() {
                break;
            }
        }
    });
}

#[test]
fn mixer_gain_and_silence() {
    let meter = Meter::default();
    meter.gain.store(50, Relaxed);
    let q = Arc::new(Mutex::new(VecDeque::from([[0.5, -0.25]])));
    let mut out = [[0.; 2]; FRAMES];
    let control = Control::new(Mode::RnNoise);
    mix(&mut out, &q, &meter, 0, &mut Filter::default(), &control);
    assert_eq!(out[..2], [[0.25, -0.125], [0., 0.]]);
    assert!(meter.peak.load(Relaxed) > 0);
    let other = Arc::new(Mutex::new(VecDeque::from([[-0.5, 0.25]])));
    mix(
        &mut out,
        &other,
        &meter,
        1,
        &mut Filter::default(),
        &control,
    );
    assert_eq!(out, [[0., 0.]; FRAMES]);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn noise(seed: &mut u32) -> [[f32; 2]; FRAMES] {
        std::array::from_fn(|_| {
            *seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            [(*seed as i32 as f32 / i32::MAX as f32) * 0.03; 2]
        })
    }

    #[test]
    fn live_mic_modes_and_stereo_isolation() {
        let control = Control::new(Mode::Off);
        let meter = Meter::default();
        meter.gain.store(100, Relaxed);
        let queue = Arc::new(Mutex::new(VecDeque::with_capacity(FRAMES)));
        let mut filter = Filter::default();
        let mut seed = 123;
        for mode in [Mode::Off, Mode::Light, Mode::RnNoise, Mode::Off] {
            control.set(mode);
            let mut before = 0f64;
            let mut after = 0f64;
            for t in 0..150 {
                let input = noise(&mut seed);
                queue.lock().unwrap().extend(input);
                // Simulate left and right content already added by the two playback sources.
                let mut output = [[0.125, -0.25]; FRAMES];
                mix(&mut output, &queue, &meter, MIC, &mut filter, &control);
                for ([l, r], [sample, _]) in output.into_iter().zip(input) {
                    let mic = l - 0.125;
                    assert!((mic - (r + 0.25)).abs() < 1e-6);
                    if mode == Mode::Off {
                        assert!((mic - sample).abs() < 1e-6);
                    }
                    if t >= 100 {
                        before += f64::from(sample).powi(2);
                        after += f64::from(mic).powi(2);
                    }
                }
            }
            let db = 10. * (after / before).log10();
            println!("{mode:?} noise change: {db:.2} dB");
            if mode != Mode::Off {
                assert!(db < -3. && after > 0.);
            }
        }
    }

    #[test]
    fn settings_upgrade() {
        let mut s: crate::app::Settings =
            serde_json::from_str(r#"{"seconds":60,"sources":["",null,""]}"#).unwrap();
        assert_eq!(s.mic_noise, Mode::Light);
        for mode in [Mode::Off, Mode::Light, Mode::RnNoise] {
            s.mic_noise = mode;
            let encoded = serde_json::to_vec(&s).unwrap();
            let saved: crate::app::Settings = serde_json::from_slice(&encoded).unwrap();
            assert_eq!(saved.mic_noise, mode);
            assert_eq!(saved.seconds, 60);
            assert_eq!(saved.sources, s.sources);
        }
    }

    #[test]
    #[ignore = "Isolated, synthetic microphone benchmark. No audio device is opened."]
    fn filter_profile() {
        let mode = match std::env::var("REWIN_MODE").as_deref() {
            Ok("light") => Mode::Light,
            Ok("rnnoise") => Mode::RnNoise,
            _ => Mode::Off,
        };
        let mut state = Filter::default();
        let mut seed = 123;
        let mut ms = 0.;
        for i in 0..1100 {
            let mut block = noise(&mut seed);
            let start = Instant::now();
            state.apply(mode, std::hint::black_box(&mut block));
            if i >= 100 {
                ms += start.elapsed().as_secs_f64() * 1000.;
            }
            std::hint::black_box(&block);
        }
        println!("{mode:?} {ms:.2} ms per 20 s");
        thread::sleep(Duration::from_millis(1500));
    }
}
