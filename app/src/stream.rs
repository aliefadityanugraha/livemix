use crate::program::NetworkFrame;
use std::collections::VecDeque;
use std::io::{BufRead, BufReader};
#[cfg(windows)]
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

#[derive(Clone, PartialEq, Eq)]
pub struct Destination {
    pub provider: u8,
    pub url: String,
    pub key: String,
    pub quality: u8,
    pub source: usize,
    pub hardware: bool,
    pub hevc: bool,
    pub direct: Option<u32>,
    pub bitrate: Option<u32>,
    pub source_audio: bool,
    pub vertical: bool,
    pub vertical_fit: u8,
    pub crop_x: i8,
    pub custom_vertical: bool,
    pub enabled: bool,
}

impl Default for Destination {
    fn default() -> Self {
        Self {
            provider: 0,
            url: String::new(),
            key: String::new(),
            quality: 1,
            source: 0,
            hardware: false,
            hevc: false,
            direct: None,
            bitrate: None,
            source_audio: false,
            vertical: false,
            vertical_fit: 0,
            crop_x: 0,
            custom_vertical: false,
            enabled: true,
        }
    }
}

impl Destination {
    pub fn is_srt(&self) -> bool {
        self.url.trim().starts_with("srt://")
    }

    pub fn target_resolution(&self) -> [u32; 2] {
        let [w, h] = QUALITIES[usize::from(self.quality).min(QUALITIES.len() - 1)].1;
        if self.vertical {
            [h, w]
        } else {
            [w, h]
        }
    }

    pub fn audio_rate(&self) -> u32 {
        let host = self
            .url
            .split_once("://")
            .map(|(_, rest)| rest.split(['/', ':']).next().unwrap_or(""));
        if self.provider == 1
            || host.is_some_and(|host| host == "youtube.com" || host.ends_with(".youtube.com"))
        {
            44_100
        } else {
            48_000
        }
    }
}

impl std::fmt::Debug for Destination {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Destination")
            .field("provider", &self.provider)
            .field("quality", &self.quality)
            .field("source", &self.source)
            .field("hardware", &self.hardware)
            .finish_non_exhaustive()
    }
}

pub const COUNT: usize = 5;
pub const QUALITIES: [(&str, [u32; 2], u32); 10] = [
    ("720p", [1280, 720], 3),
    ("1080p", [1920, 1080], 6),
    ("1080p High", [1920, 1080], 9),
    ("240p", [426, 240], 1),
    ("360p", [640, 360], 2),
    ("480p", [854, 480], 3),
    ("540p", [960, 540], 4),
    ("900p", [1600, 900], 5),
    ("1440p", [2560, 1440], 15),
    ("2160p (4K)", [3840, 2160], 30),
];
pub const HARDWARE_ENCODER_LABEL: &str = if cfg!(target_os = "macos") {
    "Use Apple VideoToolbox when available"
} else {
    "Use NVIDIA NVENC, AMD AMF or Intel Quick Sync when available"
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SignalQuality {
    Connecting,
    Good,
    Weak,
    Poor,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct StreamHealth {
    pub bitrate_kbps: Option<u32>,
    pub target_kbps: u32,
    pub speed: Option<f32>,
    pub dropped: u64,
    pub recent_drops: u64,
    pub stable: bool,
}

impl StreamHealth {
    pub fn signal(&self) -> SignalQuality {
        if self.bitrate_kbps.is_none() && self.speed.is_none() {
            return SignalQuality::Connecting;
        }
        let ratio = match (self.bitrate_kbps, self.target_kbps) {
            (Some(actual), target) if target > 0 => Some(actual as f32 / target as f32),
            _ => None,
        };
        if self.speed.is_some_and(|s| s < 0.85)
            || self.recent_drops >= 10
            || ratio.is_some_and(|r| r < 0.60)
        {
            SignalQuality::Poor
        } else if self.speed.is_some_and(|s| s < 0.96)
            || self.recent_drops > 0
            || ratio.is_some_and(|r| !(0.78..=1.28).contains(&r))
            || !self.stable
        {
            SignalQuality::Weak
        } else {
            SignalQuality::Good
        }
    }

    pub fn format_bitrate(&self) -> String {
        match self.bitrate_kbps {
            Some(kbps) if kbps >= 1000 => format!("{:.1} Mbps", kbps as f32 / 1000.0),
            Some(kbps) => format!("{kbps} kbps"),
            None => "–".into(),
        }
    }
}

fn parse_ffmpeg_bitrate_kbps(raw: &str) -> Option<u32> {
    let s = raw.trim();
    if let Some(num) = s.strip_suffix("kbits/s") {
        num.trim()
            .parse::<f32>()
            .ok()
            .filter(|v| v.is_finite() && *v >= 0.0)
            .map(|v| v.round() as u32)
    } else if let Some(num) = s.strip_suffix("Mbits/s") {
        num.trim()
            .parse::<f32>()
            .ok()
            .filter(|v| v.is_finite() && *v >= 0.0)
            .map(|v| (v * 1000.0).round() as u32)
    } else {
        None
    }
}

fn parse_ffmpeg_speed(raw: &str) -> Option<f32> {
    raw.trim()
        .strip_suffix('x')
        .and_then(|s| s.trim().parse::<f32>().ok())
        .filter(|v| v.is_finite() && *v >= 0.0)
}

#[derive(Clone)]
pub struct Output {
    queue: Arc<(Mutex<FrameBuffer>, Condvar)>,
    state: Arc<Mutex<State>>,
    /// Pictures the encoder was too slow to take.
    dropped: Arc<std::sync::atomic::AtomicU64>,
}

struct FrameBuffer {
    video: VecDeque<(NetworkFrame, std::time::Instant)>,
    audio: VecDeque<crate::audio::Packet>,
    closed: bool,
}

fn lock_unpoisoned<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

struct State {
    status: String,
    child: Option<Child>,
    stop: bool,
    failed: bool,
    log: VecDeque<String>,
    started: std::time::Instant,
    health: StreamHealth,
}

impl State {
    fn log(&mut self, line: impl Into<String>) {
        if self.log.len() == 80 {
            self.log.pop_front();
        }
        let line = line.into();
        let seconds = self.started.elapsed().as_secs();
        self.log.push_back(format!(
            "[+{seconds}s] {}",
            line.chars().take(1024).collect::<String>()
        ));
    }
}

fn redact(line: &str, secrets: &[String]) -> String {
    let mut cleaned = line
        .split_whitespace()
        .map(|part| {
            if part.contains("://") {
                "[destination hidden]"
            } else {
                part
            }
        })
        .collect::<Vec<_>>()
        .join(" ");
    for secret in secrets.iter().filter(|secret| !secret.is_empty()) {
        cleaned = cleaned.replace(secret, "[hidden]");
    }
    cleaned
}

pub(crate) fn publish_url(dest: &Destination) -> Result<String, String> {
    let url = dest.url.trim();
    let (_, host) = url.split_once("://").filter(|(scheme, _)| matches!(*scheme, "rtmp" | "rtmps" | "srt"))
        .ok_or("Enter a valid server URL starting with rtmp://, rtmps://, or srt:// (example: rtmp://a.rtmp.youtube.com/live2)")?;
    let key = dest.key.trim();
    let endpoint = host.split(['/', '?']).next().unwrap_or("");
    if endpoint.is_empty()
        || url.chars().any(char::is_whitespace)
        || (!dest.is_srt() && key.chars().any(char::is_whitespace))
    {
        return Err(
            "The Stream URL or Stream Key is invalid. Check for typos or extra spaces.".into(),
        );
    }
    if dest.is_srt() {
        if endpoint.rsplit_once(':').is_none_or(|(address, port)| {
            address.is_empty() || port.parse::<u16>().ok().is_none_or(|port| port == 0)
        }) {
            return Err(
                "SRT URL must include a host and port (example: srt://127.0.0.1:9000).".into(),
            );
        }
        return Ok(url.into());
    }
    Ok(if key.is_empty() {
        url.into()
    } else {
        format!("{}/{}", url.trim_end_matches('/'), key)
    })
}

#[test]
fn apply_encoder_tuning_locks_gop_and_cbr_for_rtmp_libx264() {
    let mut cmd = Command::new("ffmpeg");
    apply_encoder_tuning(&mut cmd, "libx264", "libx264", false, "60");
    let args: Vec<_> = cmd
        .get_args()
        .map(|a| a.to_string_lossy().into_owned())
        .collect();
    assert!(args.windows(2).any(|w| w == ["-preset", "superfast"]));
    assert!(args.windows(2).any(|w| w == ["-keyint_min", "60"]));
    assert!(args.windows(2).any(|w| w == ["-sc_threshold", "0"]));
    assert!(args
        .windows(2)
        .any(|w| w == ["-x264-params", "force-cfr=1"]));
    assert!(args.windows(2).any(|w| w == ["-fps_mode", "cfr"]));

    let mut srt_cmd = Command::new("ffmpeg");
    apply_encoder_tuning(&mut srt_cmd, "libx264", "libx264", true, "60");
    let srt_args: Vec<_> = srt_cmd
        .get_args()
        .map(|a| a.to_string_lossy().into_owned())
        .collect();
    assert!(srt_args.windows(2).any(|w| w == ["-tune", "zerolatency"]));
    assert!(!srt_args.iter().any(|a| a == "-x264-params"));
}

#[test]
fn submit_audio_keeps_video_and_audio_queues_aligned_on_overflow() {
    let queue = Arc::new((
        Mutex::new(FrameBuffer {
            video: VecDeque::with_capacity(VIDEO_QUEUE_LIMIT),
            audio: VecDeque::with_capacity(48),
            closed: false,
        }),
        Condvar::new(),
    ));
    let state = Arc::new(Mutex::new(State {
        status: String::new(),
        child: None,
        stop: true,
        failed: false,
        log: VecDeque::new(),
        started: std::time::Instant::now(),
        health: StreamHealth::default(),
    }));
    let dropped = Arc::new(std::sync::atomic::AtomicU64::new(0));
    let out = Output {
        queue: Arc::clone(&queue),
        state,
        dropped: Arc::clone(&dropped),
    };
    let pixels: Arc<Vec<u8>> = Arc::new(vec![0; 4]);
    let frame = NetworkFrame {
        pixels,
        width: 1,
        height: 1,
    };
    let now = std::time::Instant::now();
    for i in 0..38_i16 {
        out.submit_audio(frame.clone(), vec![[i, i]].into(), now);
    }
    assert_eq!(dropped.load(std::sync::atomic::Ordering::Relaxed), 8);
    let buf = queue.0.lock().unwrap();
    assert_eq!(buf.video.len(), VIDEO_QUEUE_LIMIT);
    assert_eq!(buf.audio.len(), VIDEO_QUEUE_LIMIT);
    assert_eq!(buf.audio.front().unwrap()[0], [8, 8]);
}

#[test]
fn srt_stream_preserves_provider_url_options() {
    let mut dest = Destination {
        url: "srt://[::1]:9000?streamid=publish:test&latency=120000".into(),
        key: "unused RTMP key".into(),
        ..Destination::default()
    };
    assert_eq!(publish_url(&dest).unwrap(), dest.url);
    dest.url = "srt://example.test".into();
    assert!(publish_url(&dest).is_err());
}

#[test]
fn vertical_stream_swaps_dimensions_and_builds_crop_or_pad_filter() {
    let mut dest = Destination {
        quality: 1,
        vertical: false,
        ..Default::default()
    };
    assert_eq!(dest.target_resolution(), [1920, 1080]);
    dest.vertical = true;
    assert_eq!(dest.target_resolution(), [1080, 1920]);
    let fill = vertical_bt709_filter((1080, 1920), 0, 0, "yuv420p");
    assert!(fill.contains("crop="));
    assert!(fill.contains("(iw-ow)*0.500"));
    assert!(fill.contains("scale=1080:1920:"));
    let fit = vertical_bt709_filter((1080, 1920), 1, 0, "yuv420p");
    assert!(fit.contains("pad=1080:1920:"));
}

#[cfg(windows)]
fn windows_installed_ffmpeg(exe: &str) -> Option<PathBuf> {
    if let Some(local) = std::env::var_os("LOCALAPPDATA").map(PathBuf::from) {
        let winget_link = local
            .join("Microsoft")
            .join("WinGet")
            .join("Links")
            .join(exe);
        if winget_link.is_file() {
            return Some(winget_link);
        }
        let packages = local.join("Microsoft").join("WinGet").join("Packages");
        if let Ok(entries) = std::fs::read_dir(packages) {
            for entry in entries.flatten() {
                let name = entry.file_name();
                if !name
                    .to_string_lossy()
                    .to_ascii_lowercase()
                    .contains("ffmpeg")
                {
                    continue;
                }
                let direct = entry.path().join("bin").join(exe);
                if direct.is_file() {
                    return Some(direct);
                }
                if let Ok(children) = std::fs::read_dir(entry.path()) {
                    for child in children.flatten() {
                        let nested = child.path().join("bin").join(exe);
                        if nested.is_file() {
                            return Some(nested);
                        }
                    }
                }
            }
        }
    }
    let choco = PathBuf::from(r"C:\ProgramData\chocolatey\bin").join(exe);
    choco.is_file().then_some(choco)
}

fn ffmpeg_path() -> PathBuf {
    let exe = if cfg!(windows) {
        "ffmpeg.exe"
    } else {
        "ffmpeg"
    };
    let found = std::env::var_os("LIVEMIX_FFMPEG")
        .map(PathBuf::from)
        .or_else(|| {
            std::env::current_exe()
                .ok()
                .map(|p| p.with_file_name(exe))
                .filter(|p| p.is_file())
        })
        .or_else(|| {
            ["LOCALAPPDATA", "HOME"]
                .into_iter()
                .filter_map(std::env::var_os)
                .map(PathBuf::from)
                .flat_map(|p| {
                    [
                        p.join("LiveMix/dependencies/ffmpeg"),
                        p.join("Library/Application Support/LiveMix/bin"),
                    ]
                })
                .map(|p| p.join(exe))
                .find(|p| p.is_file())
        })
        .or_else(|| {
            ["/opt/homebrew/bin", "/usr/local/bin"]
                .into_iter()
                .filter(|_| cfg!(target_os = "macos"))
                .map(|p| PathBuf::from(p).join(exe))
                .find(|p| p.is_file())
        })
        .or_else(|| {
            std::env::var_os("PATH").and_then(|path| {
                std::env::split_paths(&path)
                    .map(|dir| dir.join(exe))
                    .find(|path| path.is_file())
            })
        });
    #[cfg(windows)]
    let found = found.or_else(|| windows_installed_ffmpeg(exe));
    found.unwrap_or_else(|| PathBuf::from(exe))
}

pub(crate) fn command() -> Command {
    #[allow(unused_mut)]
    let mut command = Command::new(ffmpeg_path());
    #[cfg(windows)]
    command.creation_flags(0x08000000);
    #[cfg(target_os = "macos")]
    command.env(
        "PATH",
        format!(
            "/opt/homebrew/bin:/usr/local/bin:{}",
            std::env::var("PATH").unwrap_or_default()
        ),
    );
    command
}

pub(crate) fn ffmpeg_available() -> bool {
    ffmpeg_path().is_file()
}

pub(crate) fn ffmpeg_location() -> String {
    let path = ffmpeg_path();
    if path.is_file() {
        path.display().to_string()
    } else {
        format!("{} (not found on configured paths)", path.display())
    }
}

pub(crate) fn hardware_encoder(
    hevc: bool,
    [width, height]: [u32; 2],
    (n, d): (u32, u32),
    options: &[&str],
    cancelled: impl Fn() -> bool,
) -> Option<&'static str> {
    let candidates: &[&str] = match (cfg!(windows), hevc) {
        (true, false) => &["h264_nvenc", "h264_qsv", "h264_amf"],
        (true, true) => &["hevc_nvenc", "hevc_qsv", "hevc_amf"],
        (false, false) => &["h264_videotoolbox"],
        (false, true) => &["hevc_videotoolbox"],
    };
    candidates
        .iter()
        .copied()
        .take_while(|_| !cancelled())
        .find(|encoder| {
            let mut cmd = command();
            cmd.args([
                "-hide_banner",
                "-loglevel",
                "error",
                "-nostdin",
                "-f",
                "lavfi",
                "-i",
                &format!("color=size={width}x{height}:rate={n}/{d}"),
                "-frames:v",
                "1",
                "-c:v",
                encoder,
                "-pix_fmt",
                "yuv420p",
            ]);
            hardware_only(&mut cmd, encoder);
            let Ok(mut child) = cmd
                .args(options)
                .args(["-f", "null", "-"])
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
            else {
                return false;
            };
            let deadline = std::time::Instant::now() + Duration::from_secs(3);
            loop {
                match child.try_wait() {
                    Ok(Some(status)) => return status.success(),
                    Ok(None) if !cancelled() && std::time::Instant::now() < deadline => {
                        std::thread::sleep(Duration::from_millis(20));
                    }
                    _ => {
                        let _ = child.kill();
                        let _ = child.wait();
                        return false;
                    }
                }
            }
        })
}

/// Output options that say in the file that its colours are BT.709, limited range.
pub(crate) const BT709_TAGS: [&str; 8] = [
    "-colorspace",
    "bt709",
    "-color_primaries",
    "bt709",
    "-color_trc",
    "bt709",
    "-color_range",
    "tv",
];

/// The filter that turns LiveMix's RGB pictures into BT.709 YUV of the encoder's pixel format.
/// Without it FFmpeg converts with the standard-definition BT.601 matrix and says nothing about it,
/// while players and platforms read HD as BT.709, so reds and greens came out shifted.
/// `size` scales the picture, `letterbox` keeps its shape inside that size with black around it.
/// The `format` step must follow the scale in the same chain, or FFmpeg converts later with 601.
pub(crate) fn bt709_filter(size: Option<(u32, u32)>, letterbox: bool, pixel: &str) -> String {
    let scale = match size {
        Some((width, height)) if letterbox => format!(
            "scale={width}:{height}:force_original_aspect_ratio=decrease:force_divisible_by=2:"
        ),
        Some((width, height)) => format!("scale={width}:{height}:"),
        None => "scale=".to_owned(),
    };
    let pad = match size {
        Some((width, height)) if letterbox => format!(",pad={width}:{height}:(ow-iw)/2:(oh-ih)/2"),
        _ => String::new(),
    };
    format!("{scale}out_color_matrix=bt709:out_range=tv,format={pixel}{pad},setparams=colorspace=bt709:color_primaries=bt709:color_trc=bt709:range=tv")
}

/// Builds a BT.709 filter chain for vertical (9:16) output from a landscape source.
/// `fit == 0` crops to 9:16 using `crop_x` (-100 = left, 0 = center, +100 = right);
/// `fit != 0` scales the full picture inside 9:16 with letterboxing.
pub(crate) fn vertical_bt709_filter(
    (width, height): (u32, u32),
    fit: u8,
    crop_x: i8,
    pixel: &str,
) -> String {
    if fit != 0 {
        return bt709_filter(Some((width, height)), true, pixel);
    }
    let pos = (f32::from(crop_x.clamp(-100, 100)) + 100.0) / 200.0;
    format!(
        "crop=w='min(iw,trunc(ih*{width}/{height}/2)*2)':h='min(ih,trunc(iw*{height}/{width}/2)*2)':x='(iw-ow)*{pos:.3}':y='(ih-oh)/2',\
        scale={width}:{height}:out_color_matrix=bt709:out_range=tv,format={pixel},setparams=colorspace=bt709:color_primaries=bt709:color_trc=bt709:range=tv"
    )
}

pub(crate) fn hardware_only(cmd: &mut Command, encoder: &str) {
    if encoder.ends_with("_videotoolbox") {
        cmd.args(["-allow_sw", "0"]);
    }
}

/// Bounded streaming queue capacity (~0.5 s at 60 fps / 1.0 s at 30 fps) to absorb brief
/// UI, PBO readback, or network jitter without dropping live frames.
const VIDEO_QUEUE_LIMIT: usize = 30;
const AUDIO_QUEUE_LIMIT: usize = 48;

impl Output {
    pub fn start_group(
        destinations: &[&Destination],
        size: [u32; 2],
        fps: f64,
    ) -> Result<Self, String> {
        let dest = destinations.first().ok_or("No streaming destinations")?;
        let urls = destinations
            .iter()
            .map(|dest| publish_url(dest))
            .collect::<Result<Vec<_>, _>>()?;
        let secrets = destinations
            .iter()
            .flat_map(|dest| {
                let embedded = dest
                    .url
                    .split_once("://")
                    .and_then(|(_, rest)| rest.rsplit_once('/'))
                    .map(|(_, suffix)| suffix.to_owned())
                    .unwrap_or_default();
                [dest.key.trim().to_owned(), embedded]
            })
            .collect();
        if destinations
            .iter()
            .any(|destination| destination.is_srt() != dest.is_srt())
        {
            return Err("Streaming groups must use the same transport".into());
        }
        let (muxer, url) = if dest.is_srt() {
            if urls.len() != 1 {
                return Err("Each SRT stream uses its own encoder".into());
            }
            (
                "mpegts",
                urls.into_iter()
                    .next()
                    .ok_or("Missing SRT destination URL")?,
            )
        } else if urls.len() == 1 {
            (
                "flv",
                urls.into_iter()
                    .next()
                    .ok_or("Missing RTMP destination URL")?,
            )
        } else {
            let slaves = urls
                .iter()
                .map(|url| {
                    let escaped = url
                        .replace('\\', "\\\\")
                        .replace('\'', "\\'")
                        .replace('|', "\\|");
                    format!("[f=flv:onfail=ignore:flvflags=no_duration_filesize]{escaped}")
                })
                .collect::<Vec<_>>()
                .join("|");
            ("tee", slaves)
        };
        let (_, _, mbps) = QUALITIES[usize::from(dest.quality).min(QUALITIES.len() - 1)];
        let resolution = dest.target_resolution();
        Ok(Self::start_encoder(
            Encoding {
                url,
                muxer,
                resolution: Some(resolution),
                kbps: dest.bitrate.unwrap_or(mbps) * 1000,
                audio_kbps: 128,
                audio_rate: dest.audio_rate(),
                gop_seconds: 2,
                hardware: dest.hardware,
                hevc: dest.hevc,
                vertical: dest.vertical && !dest.custom_vertical,
                vertical_fit: dest.vertical_fit,
                crop_x: dest.crop_x,
                secrets,
            },
            size,
            fps,
        ))
    }

    pub fn start_srt(
        config: &crate::srt::Settings,
        size: [u32; 2],
        fps: f64,
    ) -> Result<Self, String> {
        Ok(Self::start_encoder(
            Encoding {
                url: config.connection.url()?,
                muxer: "mpegts",
                resolution: None,
                kbps: config.video_kbps,
                audio_kbps: config.audio_kbps,
                audio_rate: 48_000,
                gop_seconds: config.gop_seconds,
                hardware: config.hardware,
                hevc: config.hevc,
                vertical: false,
                vertical_fit: 0,
                crop_x: 0,
                secrets: vec![config.connection.passphrase.clone()],
            },
            size,
            fps,
        ))
    }

    fn start_encoder(encoding: Encoding, size: [u32; 2], fps: f64) -> Self {
        let queue = Arc::new((
            Mutex::new(FrameBuffer {
                video: VecDeque::with_capacity(VIDEO_QUEUE_LIMIT),
                audio: VecDeque::with_capacity(AUDIO_QUEUE_LIMIT),
                closed: false,
            }),
            Condvar::new(),
        ));
        let target_kbps = encoding.kbps.clamp(100, 100_000) + encoding.audio_kbps.clamp(32, 384);
        let state = Arc::new(Mutex::new(State {
            status: "Connecting…".into(),
            child: None,
            stop: false,
            failed: false,
            log: VecDeque::new(),
            started: std::time::Instant::now(),
            health: StreamHealth {
                target_kbps,
                stable: true,
                ..StreamHealth::default()
            },
        }));
        let dropped = Arc::new(std::sync::atomic::AtomicU64::new(0));
        let worker = Arc::clone(&state);
        let worker_queue = Arc::clone(&queue);
        let worker_dropped = Arc::clone(&dropped);
        std::thread::spawn(move || {
            let result = run(
                &worker,
                &worker_queue,
                &worker_dropped,
                &encoding,
                size,
                fps,
            );
            let mut state = lock_unpoisoned(&worker);
            if let Some(mut child) = state.child.take() {
                let _ = child.kill();
                let _ = child.wait();
            }
            if !state.stop {
                state.failed = true;
                state.status = result.err().unwrap_or_else(|| "FFmpeg stopped".into());
                let message = state.status.clone();
                state.log(message);
            }
        });
        Self {
            queue,
            state,
            dropped,
        }
    }

    pub fn submit_audio(
        &self,
        frame: NetworkFrame,
        audio: crate::audio::Packet,
        captured: std::time::Instant,
    ) {
        let (lock, cvar) = &*self.queue;
        let mut buf = lock_unpoisoned(lock);
        if buf.closed {
            return;
        }
        // Keep audio and video queues aligned so a brief stall never dumps seconds of
        // audio into AvPipe's AudioFifo (which truncates older samples and causes clicks).
        if buf.video.len() >= VIDEO_QUEUE_LIMIT {
            buf.video.pop_front();
            if buf.audio.len() >= VIDEO_QUEUE_LIMIT {
                buf.audio.pop_front();
            }
            self.dropped
                .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        }
        if buf.audio.len() >= AUDIO_QUEUE_LIMIT {
            buf.audio.pop_front();
        }
        buf.audio.push_back(audio);
        buf.video.push_back((frame, captured));
        cvar.notify_one();
    }

    /// Pictures dropped because the encoder could not keep up.
    pub fn dropped(&self) -> u64 {
        self.dropped.load(std::sync::atomic::Ordering::Relaxed)
    }

    /// Live bitrate, speed, drop rate, and signal quality for the footer network monitor.
    pub fn health(&self) -> StreamHealth {
        lock_unpoisoned(&self.state).health
    }

    pub fn status(&self) -> (String, bool) {
        let state = lock_unpoisoned(&self.state);
        (state.status.clone(), state.failed)
    }

    pub fn diagnostics(&self) -> String {
        lock_unpoisoned(&self.state)
            .log
            .iter()
            .cloned()
            .collect::<Vec<_>>()
            .join("\n")
    }

    pub fn stop(&self) {
        {
            let (lock, cvar) = &*self.queue;
            let mut buf = lock_unpoisoned(lock);
            buf.closed = true;
            cvar.notify_all();
        }
        let mut state = lock_unpoisoned(&self.state);
        state.stop = true;
        if let Some(child) = &mut state.child {
            let _ = child.kill();
        }
    }
}

struct Encoding {
    url: String,
    muxer: &'static str,
    resolution: Option<[u32; 2]>,
    kbps: u32,
    audio_kbps: u32,
    audio_rate: u32,
    gop_seconds: u32,
    hardware: bool,
    hevc: bool,
    vertical: bool,
    vertical_fit: u8,
    crop_x: i8,
    secrets: Vec<String>,
}

fn apply_encoder_tuning(cmd: &mut Command, encoder: &str, cpu: &str, srt: bool, gop: &str) {
    if encoder == cpu {
        if srt {
            cmd.args(["-preset", "veryfast", "-tune", "zerolatency"]);
        } else {
            cmd.args(["-preset", "superfast"]);
        }
        // Lock keyframes strictly to the configured GOP and disable scene-cut spikes,
        // matching OBS Studio's RTMP pacing.
        cmd.args(["-keyint_min", gop, "-sc_threshold", "0"]);
        if encoder == "libx264" && !srt {
            // Avoid nal-hrd=cbr filler padding which adds heavy CPU/VBV spikes on live RTMP.
            cmd.args(["-x264-params", "force-cfr=1"]);
        }
    }
    hardware_only(cmd, encoder);
    cmd.args(["-fps_mode", "cfr"]);
}

/// Builds the video filter for an already-BT.709 limited-range NV12 input from the GPU shader,
/// skipping redundant RGB->YUV conversion in FFmpeg.
fn nv12_bt709_filter(
    size: Option<(u32, u32)>,
    letterbox: bool,
    vertical: bool,
    vertical_fit: u8,
    crop_x: i8,
) -> String {
    if vertical {
        if let Some((width, height)) = size {
            if vertical_fit != 0 {
                return format!(
                    "scale={width}:{height}:force_original_aspect_ratio=decrease:force_divisible_by=2,\
                    pad={width}:{height}:(ow-iw)/2:(oh-ih)/2,\
                    setparams=colorspace=bt709:color_primaries=bt709:color_trc=bt709:range=tv"
                );
            }
            let pos = (f32::from(crop_x.clamp(-100, 100)) + 100.0) / 200.0;
            return format!(
                "crop=w='min(iw,trunc(ih*{width}/{height}/2)*2)':h='min(ih,trunc(iw*{height}/{width}/2)*2)':x='(iw-ow)*{pos:.3}':y='(ih-oh)/2',\
                scale={width}:{height},setparams=colorspace=bt709:color_primaries=bt709:color_trc=bt709:range=tv"
            );
        }
    }
    let scale = match size {
        Some((width, height)) if letterbox =>
            format!("scale={width}:{height}:force_original_aspect_ratio=decrease:force_divisible_by=2,pad={width}:{height}:(ow-iw)/2:(oh-ih)/2,"),
        Some((width, height)) => format!("scale={width}:{height},"),
        None => String::new(),
    };
    format!("{scale}format=yuv420p,setparams=colorspace=bt709:color_primaries=bt709:color_trc=bt709:range=tv")
}

fn run(
    state: &Arc<Mutex<State>>,
    queue: &Arc<(Mutex<FrameBuffer>, Condvar)>,
    dropped: &Arc<std::sync::atomic::AtomicU64>,
    encoding: &Encoding,
    [w, h]: [u32; 2],
    fps: f64,
) -> Result<(), String> {
    let (n, d) = crate::media::rate_fraction(fps as f32);
    let srt = encoding.muxer == "mpegts";
    if srt {
        crate::srt::check_ffmpeg()?;
    }
    let bgra_len = (w as usize) * (h as usize) * 4;
    let nv12_len = (w as usize) * (h as usize) * 3 / 2;
    let (lock, cvar) = &**queue;
    // Peek at the first frame's pixel layout so GPU NV12 frames use the low-bandwidth pipe path.
    let use_nv12 = loop {
        if lock_unpoisoned(state).stop {
            return Ok(());
        }
        let mut buf = lock_unpoisoned(lock);
        if let Some((first, _)) = buf.video.front() {
            if first.width == w as usize && first.height == h as usize {
                break first.pixels.len() == nv12_len;
            }
            buf.video.pop_front();
            continue;
        }
        if buf.closed {
            return Ok(());
        }
        let _ = cvar
            .wait_timeout(buf, Duration::from_millis(100))
            .unwrap_or_else(|poisoned| poisoned.into_inner());
    };
    let expected_len = if use_nv12 { nv12_len } else { bgra_len };
    let cpu = if encoding.hevc { "libx265" } else { "libx264" };
    let kbps = encoding.kbps.clamp(100, 100_000);
    let bitrate = format!("{kbps}k");
    let bufsize = format!("{}k", if srt { kbps } else { (kbps * 2).min(200_000) });
    let gop = (fps * f64::from(encoding.gop_seconds.clamp(1, 10)))
        .round()
        .to_string();
    let video_options = [
        "-b:v", &bitrate, "-maxrate", &bitrate, "-bufsize", &bufsize, "-g", &gop, "-bf", "0",
    ];
    let encoder = if encoding.hardware {
        hardware_encoder(
            encoding.hevc,
            encoding.resolution.unwrap_or([w, h]),
            (n, d),
            &video_options,
            || lock_unpoisoned(state).stop,
        )
        .unwrap_or(cpu)
    } else {
        cpu
    };
    let mut state_lock = lock_unpoisoned(state);
    if state_lock.stop {
        return Ok(());
    }
    if encoding.hardware && encoder == cpu {
        state_lock.log(format!(
            "No hardware encoder passed the output format test. Using {cpu}."
        ));
    }
    let mut cmd = command();
    cmd.args([
        "-hide_banner",
        "-loglevel",
        "error",
        "-nostats",
        "-progress",
        "pipe:1",
        "-nostdin",
    ])
    .args([
        "-probesize",
        "32",
        "-analyzeduration",
        "1",
        "-f",
        "matroska",
        "-i",
        "pipe:0",
    ])
    .args(["-map", "0:v:0", "-map", "0:a:0", "-c:v", encoder]);
    apply_encoder_tuning(&mut cmd, encoder, cpu, srt, &gop);
    let filter = if use_nv12 {
        let scale_target = if encoding.vertical {
            Some(
                encoding
                    .resolution
                    .map(|[tw, th]| (tw, th))
                    .unwrap_or((h, w)),
            )
        } else {
            encoding
                .resolution
                .filter(|&res| res != [w, h])
                .map(|[width, height]| (width, height))
        };
        nv12_bt709_filter(
            scale_target,
            scale_target.is_some(),
            encoding.vertical,
            encoding.vertical_fit,
            encoding.crop_x,
        )
    } else if encoding.vertical {
        let [tw, th] = encoding.resolution.unwrap_or([h, w]);
        vertical_bt709_filter((tw, th), encoding.vertical_fit, encoding.crop_x, "yuv420p")
    } else {
        let scale_target = encoding
            .resolution
            .filter(|&res| res != [w, h])
            .map(|[width, height]| (width, height));
        bt709_filter(scale_target, scale_target.is_some(), "yuv420p")
    };
    cmd.args(["-filter_threads", "4", "-vf", &filter]);
    if encoding.muxer == "tee" {
        cmd.args(["-flags", "+global_header", "-use_fifo", "1"]);
    }
    cmd.args(["-pix_fmt", "yuv420p"])
        .args(BT709_TAGS)
        .args(video_options)
        .args([
            "-c:a",
            "aac",
            "-ac",
            "2",
            "-ar",
            &encoding.audio_rate.to_string(),
            "-b:a",
            &format!("{}k", encoding.audio_kbps.clamp(32, 384)),
            "-rw_timeout",
            "5000000",
            "-flush_packets",
            "1",
            "-f",
            encoding.muxer,
            &encoding.url,
        ]);
    let input_path = if use_nv12 { "GPU NV12" } else { "BGRA" };
    state_lock.log(format!(
        "Starting {encoder} ({input_path} input), {bitrate} video, AAC stereo at {} Hz and {} kbps",
        encoding.audio_rate, encoding.audio_kbps
    ));
    let mut child = cmd
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| {
            format!("Could not start FFmpeg: {e}. Set LIVEMIX_FFMPEG or install FFmpeg.")
        })?;
    let input = child
        .stdin
        .take()
        .ok_or("Could not open FFmpeg stdin pipe")?;
    let progress = child
        .stdout
        .take()
        .ok_or("Could not open FFmpeg progress pipe")?;
    let errors = child
        .stderr
        .take()
        .ok_or("Could not open FFmpeg stderr pipe")?;
    let error_state = Arc::clone(state);
    let secrets = encoding.secrets.clone();
    std::thread::spawn(move || {
        for line in BufReader::new(errors).lines().map_while(Result::ok) {
            lock_unpoisoned(&error_state).log(format!("FFmpeg: {}", redact(&line, &secrets)));
        }
    });
    state_lock.child = Some(child);
    drop(state_lock);

    let progress_state = Arc::clone(state);
    let progress_dropped = Arc::clone(dropped);
    let target_kbps = encoding.kbps.clamp(100, 100_000) + encoding.audio_kbps.clamp(32, 384);
    std::thread::spawn(move || {
        let mut live = false;
        let mut frame = String::new();
        let mut speed = String::new();
        let mut bitrate = String::new();
        let mut last_log = std::time::Instant::now();
        let mut last_health = std::time::Instant::now();
        let mut last_drops = 0_u64;
        for line in BufReader::new(progress).lines().map_while(Result::ok) {
            if let Some(value) = line.strip_prefix("frame=") {
                frame = value.to_owned();
            }
            if let Some(value) = line.strip_prefix("speed=") {
                speed = value.to_owned();
            }
            if let Some(value) = line.strip_prefix("bitrate=") {
                bitrate = value.to_owned();
            }
            if line.starts_with("progress=") && last_health.elapsed() >= Duration::from_secs(1) {
                let drops = progress_dropped.load(std::sync::atomic::Ordering::Relaxed);
                let recent_drops = drops.saturating_sub(last_drops);
                last_drops = drops;
                let parsed_bitrate = parse_ffmpeg_bitrate_kbps(&bitrate);
                let parsed_speed = parse_ffmpeg_speed(&speed);
                let ratio_ok = match (parsed_bitrate, target_kbps) {
                    (Some(b), t) if t > 0 => {
                        let r = b as f32 / t as f32;
                        (0.78..=1.28).contains(&r)
                    }
                    _ => true,
                };
                let stable =
                    recent_drops == 0 && parsed_speed.is_none_or(|s| s >= 0.96) && ratio_ok;
                let mut state = lock_unpoisoned(&progress_state);
                state.health = StreamHealth {
                    bitrate_kbps: parsed_bitrate,
                    target_kbps,
                    speed: parsed_speed,
                    dropped: drops,
                    recent_drops,
                    stable,
                };
                if last_log.elapsed() >= Duration::from_secs(5) {
                    state.log(format!("Published frames {frame} · speed {speed} · bitrate {bitrate} · dropped {drops}"));
                    if live && !state.stop && !state.failed {
                        let slow = parsed_speed.is_some_and(|s| s < 0.95);
                        state.status = match (slow, drops > 0) {
                            (true, true) => {
                                format!("Live · {encoder} · speed {speed} · {drops} dropped")
                            }
                            (true, false) => format!("Live · {encoder} · speed {speed}"),
                            (false, true) => format!("Live · {encoder} · {drops} dropped"),
                            (false, false) => format!("Live · {encoder} · stereo AAC"),
                        };
                    }
                    last_log = std::time::Instant::now();
                }
                last_health = std::time::Instant::now();
            }
            if !live
                && line
                    .strip_prefix("frame=")
                    .and_then(|n| n.trim().parse::<u64>().ok())
                    .is_some_and(|n| n > 0)
            {
                let mut state = lock_unpoisoned(&progress_state);
                if !state.stop && !state.failed {
                    state.status = format!("Live · {encoder} · stereo AAC");
                }
                live = true;
            }
        }
    });

    let failure = if srt {
        "SRT disconnected. Check mode, host, port, passphrase and encoder."
    } else {
        "FFmpeg exited. Check the server, key and encoder."
    };
    let mut input = if use_nv12 {
        crate::audio::AvPipe::new_nv12(input, w, h, n, d)
    } else {
        crate::audio::AvPipe::new(input, w, h, n, d)
    }
    .map_err(|_| failure)?;
    // Allow multi-frame audio windows emitted after late/repeated frames (e.g. 3200 samples
    // at 30 fps when gap=1) to pass through without 50 ms truncation clicks ("tek tek").
    input.set_audio_limit(crate::audio::RATE as usize / 2);
    let mut start: Option<std::time::Instant> = None;
    let mut last_accepted: Option<std::time::Instant> = None;
    let mut next = 0_u64;
    let mut previous: Option<Arc<Vec<u8>>> = None;
    let mut format_scratch = Vec::new();
    let mut peak = 0.0_f32;
    let mut audio_samples = 0;
    let mut audio_interval = std::time::Instant::now();
    loop {
        if lock_unpoisoned(state).stop {
            return Ok(());
        }
        let (next_video, pending_audio, closed) = {
            let mut buf = lock_unpoisoned(lock);
            if buf.video.is_empty() && !buf.closed {
                let (waited, _) = cvar
                    .wait_timeout(buf, Duration::from_millis(100))
                    .unwrap_or_else(|poisoned| poisoned.into_inner());
                buf = waited;
            }
            let video = buf.video.pop_front();
            // Pair each video frame with its audio packet instead of draining the whole
            // backlog into AvPipe's AudioFifo at once.
            let mut audio = Vec::with_capacity(2);
            if video.is_some() {
                if let Some(pkt) = buf.audio.pop_front() {
                    audio.push(pkt);
                }
                if buf.audio.len() > buf.video.len() + 1 {
                    if let Some(extra) = buf.audio.pop_front() {
                        audio.push(extra);
                    }
                }
            } else {
                audio.extend(buf.audio.drain(..));
            }
            (video, audio, buf.closed)
        };
        for pkt in &pending_audio {
            input.queue_audio(pkt);
            peak = crate::audio::stereo_peaks(pkt)
                .into_iter()
                .fold(peak, f32::max);
            audio_samples += pkt.len();
        }
        match next_video {
            Some((frame, at)) if frame.width == w as usize && frame.height == h as usize => {
                // Convert dynamically if Program switched between GPU NV12 and BGRA mid-stream
                // (e.g. NDI/OMT/DeckLink toggled while live) instead of silently dropping frames.
                let frame_pixels: Arc<Vec<u8>> = if frame.pixels.len() == expected_len {
                    frame.pixels
                } else if use_nv12 && frame.pixels.len() == bgra_len {
                    if crate::vcam::bgra_to_nv12(w, h, &frame.pixels, &mut format_scratch).is_none()
                    {
                        continue;
                    }
                    Arc::new(format_scratch.clone())
                } else if !use_nv12 && frame.pixels.len() == nv12_len {
                    nv12_to_bgra(w, h, &frame.pixels, &mut format_scratch);
                    Arc::new(format_scratch.clone())
                } else {
                    continue;
                };
                let origin = *start.get_or_insert(at);
                let slot =
                    (at.saturating_duration_since(origin).as_secs_f64() * fps).round() as u64;
                let effective_slot = if slot < next {
                    // Minor UI/PBO timing jitter can round an on-time frame to `next - 1`;
                    // accept it instead of dropping it and duplicating the previous frame.
                    if last_accepted.is_some_and(|prev| {
                        at.saturating_duration_since(prev).as_secs_f64() < 0.45 / fps
                    }) {
                        continue;
                    }
                    next
                } else {
                    slot
                };
                if let Some(previous) = &previous {
                    let gap = effective_slot.saturating_sub(next);
                    // Cap burst duplication so late frames do not stall the FFmpeg stdin pipe.
                    let fill = gap.min(2);
                    for _ in 0..fill {
                        input.frame(previous, &[]).map_err(|_| failure)?;
                    }
                    if gap > fill {
                        if let Some(s0) = &mut start {
                            *s0 += Duration::from_secs_f64((gap - fill) as f64 / fps);
                        }
                    }
                    next += fill;
                }
                input.frame(&frame_pixels, &[]).map_err(|_| failure)?;
                if audio_interval.elapsed() >= Duration::from_secs(5) {
                    lock_unpoisoned(state).log(format!(
                        "Audio input: {audio_samples} stereo samples, peak {:.1} dBFS",
                        20.0 * peak.max(0.000_01).log10()
                    ));
                    peak = 0.0;
                    audio_samples = 0;
                    audio_interval = std::time::Instant::now();
                }
                previous = Some(frame_pixels);
                last_accepted = Some(at);
                next += 1;
            }
            Some(_) => {}
            None if closed => return Ok(()),
            None => {
                let mut state = lock_unpoisoned(state);
                if state
                    .child
                    .as_mut()
                    .and_then(|child| child.try_wait().ok())
                    .flatten()
                    .is_some()
                {
                    return Err(failure.into());
                }
            }
        }
    }
}

/// Converts BT.709 limited-range NV12 to packed BGRA8 as a mid-stream format fallback.
fn nv12_to_bgra(width: u32, height: u32, nv12: &[u8], out: &mut Vec<u8>) {
    let w = width as usize;
    let h = height as usize;
    let y_bytes = w * h;
    out.resize(y_bytes * 4, 255);
    if nv12.len() < y_bytes + y_bytes / 2 {
        return;
    }
    let (y_plane, uv_plane) = nv12.split_at(y_bytes);
    for row in 0..h {
        let uv_row = (row / 2) * w;
        let y_row = row * w;
        let dst_row = y_row * 4;
        for col in 0..w {
            let y = y_plane[y_row + col] as i32;
            let uv_idx = uv_row + (col & !1);
            let u = uv_plane[uv_idx] as i32 - 128;
            let v = uv_plane[uv_idx + 1] as i32 - 128;
            let c = (y - 16).max(0) * 298;
            let r = ((c + 459 * v + 128) >> 8).clamp(0, 255) as u8;
            let g = ((c - 55 * u - 136 * v + 128) >> 8).clamp(0, 255) as u8;
            let b = ((c + 541 * u + 128) >> 8).clamp(0, 255) as u8;
            let p = dst_row + col * 4;
            out[p] = b;
            out[p + 1] = g;
            out[p + 2] = r;
            out[p + 3] = 255;
        }
    }
}

#[test]
#[ignore = "requires an FFmpeg build with RTMP listen support"]
fn ffmpeg_rtmp_loopback() {
    rtmp_loopback(1, false, false);
    rtmp_loopback(5, false, false);
    rtmp_loopback(1, true, false);
    rtmp_loopback(1, false, true);
}

#[cfg(test)]
fn rtmp_loopback(count: usize, hevc: bool, youtube: bool) {
    use std::net::TcpListener;
    use std::time::Instant;
    let mut servers = Vec::new();
    let mut destinations = Vec::new();
    for index in 0..count {
        let socket = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = socket.local_addr().unwrap().port();
        drop(socket);
        let url = format!("rtmp://127.0.0.1:{port}/live/test");
        let path = std::env::temp_dir().join(format!(
            "livemix-rtmp-test-{}-{index}.flv",
            std::process::id()
        ));
        let server = command()
            .args([
                "-hide_banner",
                "-loglevel",
                "error",
                "-y",
                "-listen",
                "1",
                "-i",
                &url,
                "-map",
                "0:v:0",
                "-map",
                "0:a:0",
                "-c",
                "copy",
                "-t",
                "1",
                "-f",
                "flv",
            ])
            .arg(&path)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        servers.push((server, path));
        destinations.push(Destination {
            url,
            quality: 4,
            hevc,
            provider: u8::from(youtube),
            ..Default::default()
        });
    }
    std::thread::sleep(Duration::from_millis(250));
    let destinations: Vec<_> = destinations.iter().collect();
    let output = Output::start_group(&destinations, [320, 180], 25.0).unwrap();
    let frame = NetworkFrame {
        pixels: Arc::new([20, 55, 180, 255].repeat(320 * 180)),
        width: 320,
        height: 180,
    };
    let deadline = Instant::now() + Duration::from_secs(12);
    let packet = crate::audio::test_tone(1920);
    let received = loop {
        if servers.iter_mut().all(|(server, _)| {
            server
                .try_wait()
                .unwrap()
                .is_some_and(|exit| exit.success())
        }) {
            break true;
        }
        if Instant::now() >= deadline || output.status().1 {
            break false;
        }
        output.submit_audio(frame.clone(), packet.clone(), Instant::now());
        std::thread::sleep(Duration::from_millis(40));
    };
    output.stop();
    for (mut server, path) in servers {
        let _ = server.kill();
        let server = server.wait_with_output().unwrap();
        let bytes = std::fs::metadata(&path).map_or(0, |m| m.len());
        assert!(
            received && bytes > 500,
            "publisher {:?}, receiver {}",
            output.status(),
            String::from_utf8_lossy(&server.stderr)
        );
        crate::audio::assert_audio_file(&path);
        let probe = crate::audio::ffprobe_command()
            .args([
                "-v",
                "error",
                "-select_streams",
                "a:0",
                "-show_entries",
                "stream=sample_rate",
                "-of",
                "csv=p=0",
            ])
            .arg(&path)
            .output()
            .unwrap();
        assert!(probe.status.success());
        assert_eq!(
            String::from_utf8_lossy(&probe.stdout).trim(),
            if youtube { "44100" } else { "48000" }
        );
        let _ = std::fs::remove_file(path);
    }
}

/// Starts the same show six times, each a few milliseconds off the picture ticks, and measures where
/// the first flash and the first beep land in what a receiver gets. LiveCraft found its lip-sync
/// was set at random by the moment its output started; this reports the spread here.
#[test]
#[ignore = "requires an FFmpeg build with RTMP listen support"]
fn stream_lip_sync_does_not_depend_on_when_it_starts() {
    use std::time::Instant;
    let frame = |white: bool| NetworkFrame {
        pixels: Arc::new(
            [
                if white { 250 } else { 5 },
                if white { 250 } else { 5 },
                if white { 250 } else { 5 },
                255,
            ]
            .repeat(320 * 180),
        ),
        width: 320,
        height: 180,
    };
    let (dark, light) = (frame(false), frame(true));
    let silence: crate::audio::Packet = vec![[0i16; 2]; 1920].into();
    let tone = crate::audio::test_tone(1920);
    let mut offsets = Vec::new();
    for run in 0..6u64 {
        let socket = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = socket.local_addr().unwrap().port();
        drop(socket);
        let url = format!("rtmp://127.0.0.1:{port}/live/test");
        let path =
            std::env::temp_dir().join(format!("livemix-sync-{}-{run}.flv", std::process::id()));
        let mut receiver = command()
            .args([
                "-hide_banner",
                "-loglevel",
                "error",
                "-y",
                "-listen",
                "1",
                "-i",
                &url,
                "-map",
                "0:v:0",
                "-map",
                "0:a:0",
                "-c",
                "copy",
                "-t",
                "5",
                "-f",
                "flv",
            ])
            .arg(&path)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        std::thread::sleep(Duration::from_millis(400));
        // The picture ticks run from `epoch`; the output starts `run * 7` ms after one of them.
        let epoch = Instant::now() + Duration::from_millis(50);
        std::thread::sleep(
            epoch.saturating_duration_since(Instant::now()) + Duration::from_millis(run * 7),
        );
        let destination = Destination {
            url,
            quality: 4,
            ..Default::default()
        };
        let output = Output::start_group(&[&destination], [320, 180], 25.0).unwrap();
        let deadline = Instant::now() + Duration::from_secs(20);
        let mut slot = 0u64;
        while Instant::now() < deadline && receiver.try_wait().unwrap().is_none() {
            let at = epoch + Duration::from_millis(slot * 40);
            std::thread::sleep(at.saturating_duration_since(Instant::now()));
            // The flash and the beep start together at slot 75 (3 s) and last 6 slots.
            let on = (75..81).contains(&slot);
            output.submit_audio(
                if on { light.clone() } else { dark.clone() },
                if on { tone.clone() } else { silence.clone() },
                at,
            );
            slot += 1;
        }
        output.stop();
        let _ = receiver.kill();
        let _ = receiver.wait();
        // First bright picture, by its time in the file.
        let info = command()
            .args(["-hide_banner", "-i"])
            .arg(&path)
            .args([
                "-vf",
                "scale=1:1,format=gray,showinfo",
                "-an",
                "-f",
                "null",
                "-",
            ])
            .output()
            .unwrap();
        let text = String::from_utf8_lossy(&info.stderr).into_owned();
        let flash = text
            .lines()
            .filter(|line| line.contains("pts_time:"))
            .find_map(|line| {
                let time: f64 = line
                    .split("pts_time:")
                    .nth(1)?
                    .split_whitespace()
                    .next()?
                    .parse()
                    .ok()?;
                let mean: f64 = line
                    .split("mean:[")
                    .nth(1)?
                    .split(']')
                    .next()?
                    .split_whitespace()
                    .next()?
                    .parse()
                    .ok()?;
                (mean > 150.0).then_some(time * 1000.0)
            });
        // First sample of the beep, in the same clock.
        let sound = command()
            .args(["-v", "error", "-i"])
            .arg(&path)
            .args(["-vn", "-ar", "48000", "-ac", "2", "-f", "s16le", "pipe:1"])
            .output()
            .unwrap()
            .stdout;
        let beep = sound
            .chunks_exact(4)
            .position(|s| i16::from_le_bytes([s[0], s[1]]).unsigned_abs() > 1600)
            .map(|index| index as f64 / 48.0);
        let _ = std::fs::remove_file(&path);
        let (flash, beep) = (
            flash.expect("no flash in the file"),
            beep.expect("no beep in the file"),
        );
        println!(
            "start +{} ms: flash {flash:.0} ms, beep {beep:.0} ms, sound minus picture {:+.0} ms",
            run * 7,
            beep - flash
        );
        offsets.push(beep - flash);
    }
    let (low, high) = offsets.iter().fold((f64::MAX, f64::MIN), |(low, high), v| {
        (low.min(*v), high.max(*v))
    });
    println!(
        "spread over six starts: {:.0} ms ({low:+.0} to {high:+.0})",
        high - low
    );
    assert!(
        high - low <= 25.0,
        "the offset depends on when the output starts: {offsets:?}"
    );
}

/// A stream whose receiver disappears reports a failure, and a new output on the same address
/// reaches the receiver once it is back: what the automatic reconnection in `outputs.rs` relies on.
#[test]
#[ignore = "requires an FFmpeg build with RTMP listen support"]
fn an_rtmp_stream_can_go_back_on_air_after_the_receiver_returns() {
    use std::time::Instant;
    let socket = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = socket.local_addr().unwrap().port();
    drop(socket);
    let url = format!("rtmp://127.0.0.1:{port}/live/test");
    let receiver = |seconds: &str, path: &std::path::Path| {
        command()
            .args([
                "-hide_banner",
                "-loglevel",
                "error",
                "-y",
                "-listen",
                "1",
                "-i",
                &url,
                "-map",
                "0:v:0",
                "-map",
                "0:a:0",
                "-c",
                "copy",
                "-t",
                seconds,
                "-f",
                "flv",
            ])
            .arg(path)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap()
    };
    let frame = NetworkFrame {
        pixels: Arc::new([20, 55, 180, 255].repeat(320 * 180)),
        width: 320,
        height: 180,
    };
    let packet = crate::audio::test_tone(1920);
    let destination = Destination {
        url: url.clone(),
        quality: 4,
        ..Default::default()
    };
    let feed = |output: &Output, until: &mut dyn FnMut() -> bool, limit: Duration| {
        let deadline = Instant::now() + limit;
        while Instant::now() < deadline && !until() {
            output.submit_audio(frame.clone(), packet.clone(), Instant::now());
            std::thread::sleep(Duration::from_millis(40));
        }
    };

    // The first receiver runs, then goes away while the stream is on air.
    let first_path =
        std::env::temp_dir().join(format!("livemix-reconnect-a-{}.flv", std::process::id()));
    let mut first = receiver("30", &first_path);
    std::thread::sleep(Duration::from_millis(300));
    let output = Output::start_group(&[&destination], [320, 180], 25.0).unwrap();
    feed(&output, &mut || false, Duration::from_secs(3));
    assert!(
        !output.status().1,
        "the stream failed while the receiver was up: {:?}",
        output.status()
    );
    let _ = first.kill();
    let _ = first.wait();
    feed(&output, &mut || output.status().1, Duration::from_secs(20));
    assert!(
        output.status().1,
        "the stream never noticed the receiver was gone: {:?}",
        output.status()
    );
    output.stop();

    // The pause before the next try, then a new output reaches the receiver that came back.
    let mut retry = crate::reconnect::Retry::default();
    let wait = retry.failed(Instant::now());
    assert_eq!(wait, Duration::from_secs(2));
    let second_path =
        std::env::temp_dir().join(format!("livemix-reconnect-b-{}.flv", std::process::id()));
    let mut second = receiver("1", &second_path);
    std::thread::sleep(Duration::from_millis(300));
    let output = Output::start_group(&[&destination], [320, 180], 25.0).unwrap();
    feed(
        &output,
        &mut || second.try_wait().unwrap().is_some(),
        Duration::from_secs(15),
    );
    let bytes = std::fs::metadata(&second_path).map_or(0, |m| m.len());
    output.stop();
    let _ = second.kill();
    let _ = second.wait();
    let _ = std::fs::remove_file(&first_path);
    let _ = std::fs::remove_file(&second_path);
    assert!(
        bytes > 500,
        "nothing reached the receiver after the new start ({bytes} bytes)"
    );
}

#[test]
fn stream_diagnostics_redact_destinations_and_keys() {
    let line = "Connection failed: rtmps://user:pw@example.test/live/secret (secret)";
    let cleaned = redact(line, &["secret".to_owned()]);
    assert_eq!(
        cleaned,
        "Connection failed: [destination hidden] ([hidden])"
    );
    let dest = Destination {
        url: "rtmps://a.rtmps.youtube.com/live2".into(),
        ..Default::default()
    };
    assert_eq!(dest.audio_rate(), 44_100);
}
