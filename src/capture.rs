use crate::{
    app::{Profile, Settings},
    audio,
};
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
        Arc, OnceLock,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Sender, SyncSender},
    },
    thread,
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    Foundation::{LPARAM, RECT},
    Graphics::Gdi::{EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITORINFO},
    System::JobObjects::*,
};

pub const KEEP: usize = 300;
const LOW_GPU_AUDIO_KBPS: &str = "112k";
const LOW_GPU_MUX_QUEUE: &str = "64";
const LOW_GPU_START_WAIT_MS: u64 = 750;
const LOW_VRAM_THRESHOLD_MB: u64 = 4300;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GpuInfo {
    pub vendor_id: u32,
    pub vram_mb: u64,
}
impl GpuInfo {
    pub fn is_low_vram(self) -> bool {
        self.vram_mb > 0 && self.vram_mb <= LOW_VRAM_THRESHOLD_MB
    }
}

#[repr(C)]
struct Guid {
    data1: u32,
    data2: u16,
    data3: u16,
    data4: [u8; 8],
}

#[repr(C)]
struct DxgiAdapterDesc1 {
    description: [u16; 128],
    vendor_id: u32,
    device_id: u32,
    sub_sys_id: u32,
    revision: u32,
    dedicated_video_memory: usize,
    dedicated_system_memory: usize,
    shared_system_memory: usize,
    adapter_luid: [u32; 2],
    flags: u32,
}

#[link(name = "dxgi")]
unsafe extern "system" {
    fn CreateDXGIFactory1(riid: *const Guid, factory: *mut *mut std::ffi::c_void) -> i32;
}

// Queries true 64-bit DedicatedVideoMemory via DXGI (WMI AdapterRAM overflows at 4 GB).
pub fn gpu_info() -> GpuInfo {
    static INFO: OnceLock<GpuInfo> = OnceLock::new();
    *INFO.get_or_init(|| unsafe {
        const IID_FACTORY1: Guid = Guid {
            data1: 0x770aae78,
            data2: 0xf26f,
            data3: 0x4dba,
            data4: [0xa8, 0x29, 0x25, 0x3c, 0x83, 0xd1, 0xb3, 0x87],
        };
        const DXGI_ADAPTER_FLAG_SOFTWARE: u32 = 2;
        type ReleaseFn = unsafe extern "system" fn(*mut std::ffi::c_void) -> u32;
        type EnumAdapters1Fn = unsafe extern "system" fn(
            *mut std::ffi::c_void,
            u32,
            *mut *mut std::ffi::c_void,
        ) -> i32;
        type GetDesc1Fn =
            unsafe extern "system" fn(*mut std::ffi::c_void, *mut DxgiAdapterDesc1) -> i32;

        let mut factory: *mut std::ffi::c_void = std::ptr::null_mut();
        if CreateDXGIFactory1(&IID_FACTORY1, &mut factory) < 0 || factory.is_null() {
            return GpuInfo::default();
        }
        let f_vtbl = *(factory as *const *const *const std::ffi::c_void);
        let enum_adapters1: EnumAdapters1Fn = std::mem::transmute(*f_vtbl.add(12));
        let release_factory: ReleaseFn = std::mem::transmute(*f_vtbl.add(2));

        let mut best = GpuInfo::default();
        for i in 0..16u32 {
            let mut adapter: *mut std::ffi::c_void = std::ptr::null_mut();
            if enum_adapters1(factory, i, &mut adapter) < 0 || adapter.is_null() {
                break;
            }
            let a_vtbl = *(adapter as *const *const *const std::ffi::c_void);
            let get_desc1: GetDesc1Fn = std::mem::transmute(*a_vtbl.add(10));
            let release_adapter: ReleaseFn = std::mem::transmute(*a_vtbl.add(2));
            let mut desc: DxgiAdapterDesc1 = std::mem::zeroed();
            if get_desc1(adapter, &mut desc) >= 0 && (desc.flags & DXGI_ADAPTER_FLAG_SOFTWARE) == 0
            {
                let vram_mb = (desc.dedicated_video_memory as u64) / (1024 * 1024);
                if vram_mb > best.vram_mb || (best.vendor_id == 0 && desc.vendor_id != 0) {
                    best = GpuInfo {
                        vendor_id: desc.vendor_id,
                        vram_mb,
                    };
                }
            }
            release_adapter(adapter);
        }
        release_factory(factory);
        best
    })
}

fn monitor_size(index: u32) -> Option<(u32, u32)> {
    struct State {
        target: u32,
        current: u32,
        size: Option<(u32, u32)>,
    }
    unsafe extern "system" fn visit(
        mon: HMONITOR,
        _dc: HDC,
        _rect: *mut RECT,
        data: LPARAM,
    ) -> i32 {
        unsafe {
            let state = &mut *(data as *mut State);
            if state.current == state.target {
                let mut info = MONITORINFO {
                    cbSize: size_of::<MONITORINFO>() as u32,
                    ..std::mem::zeroed()
                };
                if GetMonitorInfoW(mon, &mut info) != 0 {
                    let w = (info.rcMonitor.right - info.rcMonitor.left).max(0) as u32;
                    let h = (info.rcMonitor.bottom - info.rcMonitor.top).max(0) as u32;
                    if w > 0 && h > 0 {
                        state.size = Some((w, h));
                    }
                }
                return 0;
            }
            state.current += 1;
            1
        }
    }
    let mut state = State {
        target: index,
        current: 0,
        size: None,
    };
    unsafe {
        EnumDisplayMonitors(
            std::ptr::null_mut(),
            null(),
            Some(visit),
            &mut state as *mut State as LPARAM,
        );
    }
    state.size
}

fn scaled_width(src: Option<(u32, u32)>, target_h: u32) -> String {
    if let Some((w, h)) = src
        && h > 0
    {
        let even = ((u64::from(w) * u64::from(target_h) / u64::from(h)) & !1).max(2);
        return even.to_string();
    }
    "-2".into()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Encoder {
    Nvenc,
    Amf,
    Qsv,
    X264,
}
impl Encoder {
    pub fn codec_name(self) -> &'static str {
        match self {
            Self::Nvenc => "h264_nvenc",
            Self::Amf => "h264_amf",
            Self::Qsv => "h264_qsv",
            Self::X264 => "libx264",
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Nvenc => "NVENC",
            Self::Amf => "AMF",
            Self::Qsv => "QSV",
            Self::X264 => "x264",
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct NvencCaps {
    pub present: bool,
    pub preset: Option<&'static str>,
    pub tune: Option<&'static str>,
    pub rc_vbr: bool,
    pub bf: bool,
    pub lookahead: bool,
    pub spatial_aq: bool,
    pub temporal_aq: bool,
    pub surfaces: bool,
    pub delay: bool,
}

#[derive(Clone, Debug, Default)]
pub struct AmfCaps {
    pub present: bool,
    pub usage: Option<&'static str>,
    pub quality_flag: Option<(&'static str, &'static str)>,
    pub rc_vbr_peak: bool,
    pub preanalysis: bool,
    pub vbaq: bool,
    pub bf: bool,
}

#[derive(Clone, Debug, Default)]
pub struct QsvCaps {
    pub present: bool,
    pub preset: bool,
    pub look_ahead: bool,
    pub async_depth: bool,
    pub bf: bool,
}

#[derive(Clone, Debug, Default)]
pub struct X264Caps {
    pub present: bool,
    pub preset: bool,
    pub tune: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Probe {
    pub nvenc: NvencCaps,
    pub amf: AmfCaps,
    pub qsv: QsvCaps,
    pub x264: X264Caps,
    pub max_muxing_queue_size: bool,
}

fn run_probe(exe: &Path, args: &[&str]) -> String {
    Command::new(exe)
        .creation_flags(0x08000000)
        .args(["-hide_banner"])
        .args(args)
        .stdin(Stdio::null())
        .output()
        .map(|o| {
            let mut s = String::from_utf8_lossy(&o.stdout).into_owned();
            s.push_str(&String::from_utf8_lossy(&o.stderr));
            s
        })
        .unwrap_or_default()
}

fn probe_has_option(help: &str, flag: &str) -> bool {
    let needle = format!("-{flag}");
    help.lines()
        .any(|l| l.split_whitespace().next().is_some_and(|tok| tok == needle))
}

fn probe_has_enum(help: &str, value: &str) -> bool {
    help.lines().any(|l| {
        let trimmed = l.trim_start();
        !trimmed.starts_with('-')
            && trimmed
                .split_whitespace()
                .next()
                .is_some_and(|tok| tok == value)
    })
}

fn probe_ffmpeg(exe: &Path) -> Probe {
    let encoders = run_probe(exe, &["-encoders"]);
    let has_enc = |name: &str| {
        encoders
            .lines()
            .any(|l| l.split_whitespace().nth(1).is_some_and(|e| e == name))
    };
    let mut p = Probe {
        // -max_muxing_queue_size has been supported across FFmpeg 4–9.
        max_muxing_queue_size: true,
        ..Default::default()
    };
    if has_enc("h264_nvenc") {
        let h = run_probe(exe, &["-h", "encoder=h264_nvenc"]);
        p.nvenc = NvencCaps {
            present: true,
            preset: ["p1", "p2", "hp", "fast"]
                .into_iter()
                .find(|v| probe_has_enum(&h, v)),
            tune: ["ull", "ll"].into_iter().find(|v| probe_has_enum(&h, v)),
            rc_vbr: probe_has_option(&h, "rc") && probe_has_enum(&h, "vbr"),
            bf: true, // Generic AVCodecContext option
            lookahead: probe_has_option(&h, "rc-lookahead"),
            spatial_aq: probe_has_option(&h, "spatial-aq"),
            temporal_aq: probe_has_option(&h, "temporal-aq"),
            surfaces: probe_has_option(&h, "surfaces"),
            delay: probe_has_option(&h, "delay"),
        };
    }
    if has_enc("h264_amf") {
        let h = run_probe(exe, &["-h", "encoder=h264_amf"]);
        let usage = ["ultralowlatency", "lowlatency"]
            .into_iter()
            .find(|v| probe_has_enum(&h, v));
        let quality_flag = if probe_has_option(&h, "quality") && probe_has_enum(&h, "speed") {
            Some(("-quality", "speed"))
        } else if probe_has_option(&h, "preset") && probe_has_enum(&h, "speed") {
            Some(("-preset", "speed"))
        } else {
            None
        };
        p.amf = AmfCaps {
            present: true,
            usage,
            quality_flag,
            rc_vbr_peak: probe_has_option(&h, "rc") && probe_has_enum(&h, "vbr_peak"),
            preanalysis: probe_has_option(&h, "preanalysis"),
            vbaq: probe_has_option(&h, "vbaq"),
            bf: probe_has_option(&h, "bf"),
        };
    }
    if has_enc("h264_qsv") {
        let h = run_probe(exe, &["-h", "encoder=h264_qsv"]);
        p.qsv = QsvCaps {
            present: true,
            preset: probe_has_option(&h, "preset") && probe_has_enum(&h, "veryfast"),
            look_ahead: probe_has_option(&h, "look_ahead"),
            async_depth: probe_has_option(&h, "async_depth"),
            bf: true,
        };
    }
    if has_enc("libx264") {
        let h = run_probe(exe, &["-h", "encoder=libx264"]);
        p.x264 = X264Caps {
            present: true,
            preset: probe_has_option(&h, "preset"),
            tune: probe_has_option(&h, "tune"),
        };
    }
    p
}

fn cached_probe(exe: &Path) -> &'static Probe {
    static PROBE: OnceLock<Probe> = OnceLock::new();
    PROBE.get_or_init(|| probe_ffmpeg(exe))
}

pub fn encoder_order(vendor_id: u32, probe: &Probe) -> Vec<Encoder> {
    let base: [Encoder; 4] = match vendor_id {
        0x1002 => [Encoder::Amf, Encoder::Qsv, Encoder::Nvenc, Encoder::X264],
        0x8086 => [Encoder::Qsv, Encoder::Nvenc, Encoder::Amf, Encoder::X264],
        _ => [Encoder::Nvenc, Encoder::Qsv, Encoder::Amf, Encoder::X264],
    };
    base.into_iter()
        .filter(|e| match e {
            Encoder::Nvenc => probe.nvenc.present,
            Encoder::Amf => probe.amf.present,
            Encoder::Qsv => probe.qsv.present,
            Encoder::X264 => probe.x264.present,
        })
        .collect()
}

pub fn build_standard_args(s: &Settings, sound: bool) -> Vec<String> {
    let (fps, mbps, monitor) = (s.fps, s.rate, s.display);
    let mut a = Vec::new();
    let push = |v: &mut Vec<String>, items: &[&str]| {
        v.extend(items.iter().map(|s| (*s).to_owned()));
    };
    if sound {
        push(
            &mut a,
            &[
                "-probesize",
                "32",
                "-analyzeduration",
                "0",
                "-f",
                "s16le",
                "-ar",
            ],
        );
        a.push(audio::RATE.to_string());
        push(&mut a, &["-ac", "2", "-i", "pipe:0"]);
    }
    let grab = format!("ddagrab=output_idx={monitor}:framerate={fps}:draw_mouse=1");
    if s.height == 0 {
        push(&mut a, &["-filter_complex_threads", "1", "-filter_complex"]);
        a.push(format!("{grab}[v]"));
        push(&mut a, &["-map", "[v]"]);
    } else {
        // A separate lavfi input keeps the software scaler advancing while
        // WASAPI is streaming, even when the source desktop is static.
        let input = format!(
            "{grab},hwdownload,format=bgra,scale=-2:{}:flags=fast_bilinear:threads=2,format=bgra",
            s.height
        );
        push(&mut a, &["-f", "lavfi", "-i"]);
        a.push(input);
        push(&mut a, &["-map", if sound { "1:v" } else { "0:v" }]);
    }
    if sound {
        push(
            &mut a,
            &[
                "-map",
                "0:a",
                "-c:a",
                "aac",
                "-b:a",
                "160k",
                "-threads:a",
                "1",
                "-shortest",
            ],
        );
    }
    let rate = fps.to_string();
    push(
        &mut a,
        &[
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
        ],
    );
    push(&mut a, &["-b:v"]);
    a.push(format!("{mbps}M"));
    push(&mut a, &["-maxrate"]);
    a.push(format!("{}M", mbps * 3 / 2));
    push(&mut a, &["-bufsize"]);
    a.push(format!("{}M", mbps * 2));
    push(
        &mut a,
        &[
            "-bf",
            "0",
            "-rc-lookahead",
            "0",
            "-surfaces",
            "4",
            "-delay",
            "0",
            "-g",
        ],
    );
    a.push(rate.clone());
    push(&mut a, &["-r"]);
    a.push(rate);
    push(
        &mut a,
        &[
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
        ],
    );
    a
}

pub fn build_low_gpu_args(
    s: &Settings,
    sound: bool,
    encoder: Encoder,
    probe: &Probe,
    src_size: Option<(u32, u32)>,
) -> Vec<String> {
    let (target_h, fps, mbps, maxrate) = s.low_preset.spec();
    let monitor = s.display;
    let mut a = Vec::new();
    let push = |v: &mut Vec<String>, items: &[&str]| {
        v.extend(items.iter().map(|s| (*s).to_owned()));
    };
    if sound {
        push(
            &mut a,
            &[
                "-probesize",
                "32",
                "-analyzeduration",
                "0",
                "-f",
                "s16le",
                "-ar",
            ],
        );
        a.push(audio::RATE.to_string());
        push(&mut a, &["-ac", "2", "-i", "pipe:0"]);
    }
    let grab = format!("ddagrab=output_idx={monitor}:framerate={fps}:draw_mouse=1");
    let native_ok =
        matches!(encoder, Encoder::Nvenc) && src_size.is_some_and(|(_, h)| h > 0 && h <= target_h);
    if native_ok {
        // Keep frames strictly on the D3D11 GPU surface when no downscaling is needed.
        // Do NOT pass -pix_fmt nv12 here: FFmpeg fails with -40 on D3D11 hw frames.
        push(&mut a, &["-filter_complex_threads", "1", "-filter_complex"]);
        a.push(format!("{grab}[v]"));
        push(&mut a, &["-map", "[v]"]);
    } else {
        // Scale down on CPU with fast_bilinear and hand NV12 directly to the encoder.
        // (scale_d3d11 fails with E_INVALIDARG 0x80070057 on ddagrab textures in FFmpeg 9.1.)
        let scale_expr = if src_size.is_some_and(|(_, h)| h > 0 && h <= target_h) {
            String::new()
        } else {
            let w = scaled_width(src_size, target_h);
            format!(",scale={w}:{target_h}:flags=fast_bilinear:threads=2")
        };
        let input = format!("{grab},hwdownload,format=bgra{scale_expr},format=nv12");
        push(&mut a, &["-f", "lavfi", "-i"]);
        a.push(input);
        push(&mut a, &["-map", if sound { "1:v" } else { "0:v" }]);
    }
    if sound {
        push(
            &mut a,
            &[
                "-map",
                "0:a",
                "-c:a",
                "aac",
                "-b:a",
                LOW_GPU_AUDIO_KBPS,
                "-threads:a",
                "1",
                "-shortest",
            ],
        );
    }
    push(&mut a, &["-c:v", encoder.codec_name()]);
    if !native_ok {
        push(&mut a, &["-pix_fmt", "nv12"]);
    }
    match encoder {
        Encoder::Nvenc => {
            if let Some(preset) = probe.nvenc.preset {
                push(&mut a, &["-preset", preset]);
            }
            if let Some(tune) = probe.nvenc.tune {
                push(&mut a, &["-tune", tune]);
            }
            if probe.nvenc.rc_vbr {
                push(&mut a, &["-rc", "vbr"]);
            }
            if probe.nvenc.bf {
                push(&mut a, &["-bf", "0"]);
            }
            if probe.nvenc.lookahead {
                push(&mut a, &["-rc-lookahead", "0"]);
            }
            if probe.nvenc.spatial_aq {
                push(&mut a, &["-spatial-aq", "0"]);
            }
            if probe.nvenc.temporal_aq {
                push(&mut a, &["-temporal-aq", "0"]);
            }
            if probe.nvenc.surfaces {
                push(&mut a, &["-surfaces", "2"]);
            }
            if probe.nvenc.delay {
                push(&mut a, &["-delay", "0"]);
            }
        }
        Encoder::Amf => {
            if let Some(usage) = probe.amf.usage {
                push(&mut a, &["-usage", usage]);
            }
            if let Some((flag, value)) = probe.amf.quality_flag {
                push(&mut a, &[flag, value]);
            }
            if probe.amf.rc_vbr_peak {
                push(&mut a, &["-rc", "vbr_peak"]);
            }
            if probe.amf.preanalysis {
                push(&mut a, &["-preanalysis", "0"]);
            }
            if probe.amf.vbaq {
                push(&mut a, &["-vbaq", "0"]);
            }
            if probe.amf.bf {
                push(&mut a, &["-bf", "0"]);
            }
        }
        Encoder::Qsv => {
            if probe.qsv.preset {
                push(&mut a, &["-preset", "veryfast"]);
            }
            if probe.qsv.look_ahead {
                push(&mut a, &["-look_ahead", "0"]);
            }
            if probe.qsv.async_depth {
                push(&mut a, &["-async_depth", "1"]);
            }
            if probe.qsv.bf {
                push(&mut a, &["-bf", "0"]);
            }
        }
        Encoder::X264 => {
            if probe.x264.preset {
                push(&mut a, &["-preset", "ultrafast"]);
            }
            if probe.x264.tune {
                push(&mut a, &["-tune", "zerolatency"]);
            }
            let threads = thread::available_parallelism()
                .map(|n| (n.get() / 2).clamp(1, 4))
                .unwrap_or(2);
            push(&mut a, &["-threads"]);
            a.push(threads.to_string());
            push(&mut a, &["-bf", "0"]);
        }
    }
    push(&mut a, &["-b:v"]);
    a.push(format!("{mbps}M"));
    push(&mut a, &["-maxrate"]);
    a.push(format!("{maxrate}M"));
    push(&mut a, &["-bufsize"]);
    a.push(format!("{}M", mbps * 2));
    if probe.max_muxing_queue_size {
        push(&mut a, &["-max_muxing_queue_size", LOW_GPU_MUX_QUEUE]);
    }
    let gop = (fps * 2).to_string();
    let rate = fps.to_string();
    push(&mut a, &["-g"]);
    a.push(gop);
    push(&mut a, &["-r"]);
    a.push(rate);
    push(
        &mut a,
        &[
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
        ],
    );
    a
}

fn ffmpeg_exe() -> Result<PathBuf> {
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
    paths
        .into_iter()
        .find(|p| p.is_file())
        .context("FFmpeg bulunamadı. ffmpeg.exe dosyasını Rewin'in yanına koy.")
}

pub fn ffmpeg() -> Result<Command> {
    let exe = ffmpeg_exe()?;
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
    pub encoder: Encoder,
    pub warning: Option<String>,
    done: bool,
}
impl Capture {
    fn spawn_with_args(
        exe: &Path,
        root: &Path,
        s: &Settings,
        args: &[String],
        encoder: Encoder,
        warning: Option<String>,
        wait_check: bool,
    ) -> Result<Self> {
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
        let directory = root.join(format!(
            "ring-{}",
            std::time::UNIX_EPOCH.elapsed()?.as_nanos()
        ));
        fs::create_dir_all(&directory)?;
        let session = Arc::new(Session::new(directory));
        cmd.current_dir(&session.0)
            .stderr(File::create(session.0.join("capture.log"))?)
            .args(args);
        let sound = s.sources.iter().any(Option::is_some);
        let meters: audio::Meters = Arc::new(Default::default());
        let mic_noise = Arc::new(crate::denoise::Control::new(s.mic_noise));
        for (meter, gain) in meters.iter().zip(s.gains) {
            meter.gain.store(gain, Ordering::Relaxed);
        }
        let mut child = cmd.spawn().context("FFmpeg başlatılamadı")?;
        let job = bind_job(&child).inspect_err(|_| {
            let _ = child.kill();
            let _ = child.wait();
        })?;
        if wait_check {
            // Confirm the encoder opened the device/driver before handing off audio.
            let check_start = Instant::now();
            while check_start.elapsed() < Duration::from_millis(LOW_GPU_START_WAIT_MS) {
                if child.try_wait()?.is_some() {
                    let log = fs::read_to_string(session.0.join("capture.log")).unwrap_or_default();
                    bail!(
                        "{} başlatılamadı: {}",
                        encoder.codec_name(),
                        log.trim().chars().take(300).collect::<String>()
                    );
                }
                thread::sleep(Duration::from_millis(35));
            }
        }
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
            encoder,
            warning,
            done: false,
        })
    }

    pub fn start(root: &Path, s: &Settings) -> Result<Self> {
        let exe = ffmpeg_exe()?;
        let sound = s.sources.iter().any(Option::is_some);
        if s.profile == Profile::Standard {
            let args = build_standard_args(s, sound);
            return Self::spawn_with_args(&exe, root, s, &args, Encoder::Nvenc, None, false);
        }
        let vendor_id = gpu_info().vendor_id;
        let probe = cached_probe(&exe);
        let candidates = encoder_order(vendor_id, probe);
        ensure!(
            !candidates.is_empty(),
            "FFmpeg içinde uyumlu H.264 kodlayıcı bulunamadı."
        );
        let src_size = monitor_size(s.display);
        let mut errors = Vec::new();
        for enc in candidates {
            let args = build_low_gpu_args(s, sound, enc, probe, src_size);
            let warn = (enc == Encoder::X264).then(|| {
                "Donanım kodlayıcı açılamadı; yazılım kodlama (x264) kullanılıyor.".to_owned()
            });
            match Self::spawn_with_args(&exe, root, s, &args, enc, warn, true) {
                Ok(cap) => {
                    if !errors.is_empty() {
                        let _ = fs::write(root.join("last-fallback.txt"), errors.join("\n"));
                    }
                    return Ok(cap);
                }
                Err(e) => {
                    errors.push(format!("{}: {e:#}", enc.codec_name()));
                }
            }
        }
        let summary = errors.join(" | ");
        let _ = fs::write(root.join("last-error.txt"), &summary);
        bail!("Düşük GPU Modu başlatılamadı. {summary}");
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
                "Yakalama durdu. {} ve ekran seçimini kontrol et. {}",
                self.encoder.label(),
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::{LowPreset, Profile, Settings};

    fn full_probe() -> Probe {
        Probe {
            nvenc: NvencCaps {
                present: true,
                preset: Some("p1"),
                tune: Some("ull"),
                rc_vbr: true,
                bf: true,
                lookahead: true,
                spatial_aq: true,
                temporal_aq: true,
                surfaces: true,
                delay: true,
            },
            amf: AmfCaps {
                present: true,
                usage: Some("ultralowlatency"),
                quality_flag: Some(("-quality", "speed")),
                rc_vbr_peak: true,
                preanalysis: true,
                vbaq: true,
                bf: true,
            },
            qsv: QsvCaps {
                present: true,
                preset: true,
                look_ahead: true,
                async_depth: true,
                bf: true,
            },
            x264: X264Caps {
                present: true,
                preset: true,
                tune: true,
            },
            max_muxing_queue_size: true,
        }
    }

    #[test]
    fn standard_args_unchanged() {
        let s = Settings::default();
        let args = build_standard_args(&s, true);
        let cmd = args.join(" ");
        assert!(cmd.contains("-b:a 160k"));
        assert!(cmd.contains("-c:v h264_nvenc -preset p4 -tune ll -rc vbr -cq 21"));
        assert!(cmd.contains("-b:v 14M -maxrate 21M -bufsize 28M"));
        assert!(cmd.contains("-surfaces 4"));
        assert!(cmd.contains("-g 60 -r 60"));
        assert!(!cmd.contains("-spatial-aq"));
    }

    #[test]
    fn low_gpu_presets_and_encoders() {
        let probe = full_probe();
        for preset in LowPreset::ALL {
            let s = Settings {
                profile: Profile::LowGpu,
                low_preset: preset,
                ..Default::default()
            };
            let (h, fps, mbps, maxrate) = preset.spec();
            let args = build_low_gpu_args(&s, true, Encoder::Nvenc, &probe, Some((1920, 1080)));
            let cmd = args.join(" ");
            assert!(cmd.contains("-b:a 112k"), "{cmd}");
            assert!(cmd.contains("-preset p1 -tune ull -rc vbr"), "{cmd}");
            assert!(cmd.contains("-spatial-aq 0 -temporal-aq 0"), "{cmd}");
            assert!(cmd.contains("-bf 0 -rc-lookahead 0"), "{cmd}");
            assert!(cmd.contains("-surfaces 2 -delay 0"), "{cmd}");
            assert!(
                cmd.contains(&format!("-b:v {mbps}M -maxrate {maxrate}M")),
                "{cmd}"
            );
            assert!(cmd.contains(&format!("-g {} -r {fps}", fps * 2)), "{cmd}");
            if h == 1080 {
                // Zero-copy D3D11 native path on 1080p monitor: no hwdownload, no -pix_fmt nv12 crash.
                assert!(!cmd.contains("hwdownload"), "{cmd}");
                assert!(!cmd.contains("-pix_fmt nv12"), "{cmd}");
            } else {
                assert!(
                    cmd.contains(&format!("scale=1280:{h}:flags=fast_bilinear")),
                    "{cmd}"
                );
                assert!(cmd.contains("-pix_fmt nv12"), "{cmd}");
            }
            println!("[NVENC {preset:?}] ffmpeg {cmd}");
        }

        let s = Settings {
            profile: Profile::LowGpu,
            low_preset: LowPreset::P720F30,
            ..Default::default()
        };

        let amf = build_low_gpu_args(&s, true, Encoder::Amf, &probe, Some((1920, 1080))).join(" ");
        assert!(amf.contains("-c:v h264_amf -pix_fmt nv12 -usage ultralowlatency -quality speed"));
        assert!(amf.contains("-preanalysis 0 -vbaq 0 -bf 0"));
        println!("[AMF] ffmpeg {amf}");

        let qsv = build_low_gpu_args(&s, true, Encoder::Qsv, &probe, Some((1920, 1080))).join(" ");
        assert!(qsv.contains(
            "-c:v h264_qsv -pix_fmt nv12 -preset veryfast -look_ahead 0 -async_depth 1 -bf 0"
        ));
        println!("[QSV] ffmpeg {qsv}");

        let x264 =
            build_low_gpu_args(&s, true, Encoder::X264, &probe, Some((1920, 1080))).join(" ");
        assert!(x264.contains("-c:v libx264 -pix_fmt nv12 -preset ultrafast -tune zerolatency"));
        assert!(x264.contains("-threads "));
        println!("[X264] ffmpeg {x264}");
    }

    #[test]
    fn vendor_fallback_order() {
        let probe = full_probe();
        assert_eq!(
            encoder_order(0x10DE, &probe),
            vec![Encoder::Nvenc, Encoder::Qsv, Encoder::Amf, Encoder::X264]
        );
        assert_eq!(
            encoder_order(0x1002, &probe),
            vec![Encoder::Amf, Encoder::Qsv, Encoder::Nvenc, Encoder::X264]
        );
        assert_eq!(
            encoder_order(0x8086, &probe),
            vec![Encoder::Qsv, Encoder::Nvenc, Encoder::Amf, Encoder::X264]
        );
    }

    #[test]
    fn live_gpu_info_sanity() {
        let info = gpu_info();
        println!("DXGI gpu_info: {info:?}");
        // Should never wrap 8+ GB VRAM into <= 4 GB like WMI AdapterRAM.
        assert!(info.vendor_id != 0 || info.vram_mb == 0);
    }
}
