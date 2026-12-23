use nnnoiseless::DenoiseState;
use serde::{Deserialize, Serialize};
use sonora::three_band_filter_bank::{
    FULL_BAND_SIZE, NUM_BANDS, SPLIT_BAND_SIZE, ThreeBandFilterBank,
};
use sonora_ns::{config::NsConfig, noise_suppressor::NoiseSuppressor};
use std::sync::atomic::{AtomicU8, Ordering::Relaxed};

#[derive(Default, Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[repr(u8)]
pub enum Mode {
    Off,
    #[default]
    Light,
    #[serde(rename = "rnnoise")]
    RnNoise,
}

// A single lock-free control shared by the UI and the audio thread. Publishing
// just the mode keeps DSP state local to the microphone that produced it.
pub struct Control(AtomicU8);
impl Control {
    pub fn new(mode: Mode) -> Self {
        Self(AtomicU8::new(mode as u8))
    }
    pub fn set(&self, mode: Mode) {
        self.0.store(mode as u8, Relaxed);
    }
    pub fn mode(&self) -> Mode {
        match self.0.load(Relaxed) {
            n if n == Mode::Light as u8 => Mode::Light,
            n if n == Mode::RnNoise as u8 => Mode::RnNoise,
            _ => Mode::Off,
        }
    }
}

const N: usize = DenoiseState::FRAME_SIZE;
const _: () = assert!(N == FULL_BAND_SIZE && N * 100 == crate::audio::RATE as usize);
struct Light {
    bank: ThreeBandFilterBank,
    suppressor: NoiseSuppressor,
}
impl Light {
    fn new() -> Self {
        Self {
            bank: ThreeBandFilterBank::new(),
            suppressor: NoiseSuppressor::new_with_bands(NsConfig::default(), NUM_BANDS),
        }
    }
    fn run(&mut self, input: &[f32; N], out: &mut [f32; N]) {
        let mut bands = [[0.; SPLIT_BAND_SIZE]; NUM_BANDS];
        self.bank.analysis(input, &mut bands);
        self.suppressor.analyze(&bands[0]);
        self.suppressor.process(&mut bands[0]);
        let gain = self.suppressor.upper_band_gain();
        for (i, band) in bands[1..].iter_mut().enumerate() {
            self.suppressor.process_upper_band(band, i, gain);
        }
        self.bank.synthesis(&bands, out);
    }
}

#[derive(Default)]
enum Processor {
    #[default]
    Off,
    Light(Box<Light>),
    RnNoise(Box<DenoiseState<'static>>),
}

#[derive(Default)]
pub struct Filter(Processor);
impl Filter {
    fn select(&mut self, mode: Mode) {
        match (&self.0, mode) {
            (Processor::Off, Mode::Off)
            | (Processor::Light(_), Mode::Light)
            | (Processor::RnNoise(_), Mode::RnNoise) => {}
            (_, Mode::Off) => self.0 = Processor::Off,
            (_, Mode::Light) => self.0 = Processor::Light(Box::new(Light::new())),
            (_, Mode::RnNoise) => self.0 = Processor::RnNoise(DenoiseState::new()),
        }
    }

    // The stream is continuous. Keep filter history between successive 10 ms
    // frames, including across clip boundaries. Both APIs expect S16-scale float.
    pub fn apply(&mut self, mode: Mode, block: &mut [[f32; 2]; crate::audio::FRAMES]) {
        self.select(mode);
        if mode == Mode::Off {
            return;
        }
        const _: () = assert!(crate::audio::FRAMES.is_multiple_of(N));
        for frame in block.as_chunks_mut::<N>().0 {
            let input = std::array::from_fn(|i| {
                ((frame[i][0] + frame[i][1]) * 0.5).clamp(-1., 1.) * 32767.
            });
            let mut out = [0.; N];
            match &mut self.0 {
                Processor::Off => return,
                Processor::Light(filter) => filter.run(&input, &mut out),
                Processor::RnNoise(filter) => {
                    filter.process_frame(&mut out, &input);
                }
            }
            for (pair, sample) in frame.iter_mut().zip(out) {
                *pair = [(sample / 32767.).clamp(-1., 1.); 2];
            }
        }
    }
}
