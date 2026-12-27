//! Linux media backend: V4L2 camera capture via FFmpeg, X11 desktop capture via FFmpeg,
//! native file dialogs via `zenity`/`kdialog`, and recording via `ffmpeg_media`.
pub(crate) use crate::ffmpeg_media::publish;
pub use crate::media_common::*;

use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::atomic::Ordering::Relaxed;
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Mutex};

pub fn blackmagic_driver_installed() -> bool {
    false
}

/// Lists V4L2 video capture devices (`/dev/video*`) using sysfs device names.
pub fn list_devices() -> Vec<DeviceInfo> {
    let mut devices = Vec::new();
    let Ok(entries) = std::fs::read_dir("/sys/class/video4linux") else {
        return devices;
    };
    let mut nodes: Vec<_> = entries
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| n.starts_with("video"))
        .collect();
    nodes.sort();
    for node in nodes {
        let dev_path = format!("/dev/{node}");
        if !std::path::Path::new(&dev_path).exists() {
            continue;
        }
        let name_path = format!("/sys/class/video4linux/{node}/name");
        let name = std::fs::read_to_string(&name_path)
            .map(|s| s.trim().to_owned())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|_| node.clone());
        devices.push(DeviceInfo {
            name,
            link: format!("v4l2:{dev_path}"),
            blackmagic: false,
        });
    }
    devices
}

pub fn camera_modes(_link: &str) -> Vec<CamMode> {
    Vec::new()
}

pub fn start_with_pause(src: Source, paused: bool) -> Arc<Shared> {
    let shared = Arc::new(Shared::default());
    shared.paused.store(paused, Relaxed);
    shared.set_status("Starting…");
    if let Source::File(path) | Source::FfmpegFile(path, _, _) = &src {
        let (source, path) = (shared.clone(), path.clone());
        std::thread::spawn(move || crate::audio::play_file(source, path));
    }
    if let Source::Device(_, _, Some(audio)) = &src {
        let (source, audio) = (shared.clone(), audio.clone());
        std::thread::spawn(move || crate::audio::capture_device(source, &audio));
    }
    let worker = shared.clone();
    std::thread::spawn(move || match src {
        Source::DeckLink(config) => crate::decklink::run_capture(worker, config),
        Source::Ndi(name) => crate::ndi::run_capture(worker, &name),
        Source::Omt(name) => crate::omt::run_capture(worker, &name),
        Source::Srt(config) => crate::srt::run_capture(worker, config),
        Source::AudioDevice(device) => crate::audio::capture_device(worker, &device),
        Source::AudioFile(path) => crate::audio::play_audio_input(worker, path),
        Source::Presentation(path) => crate::slides::run(worker, path),
        Source::Web(url, transparent) => crate::web_input::run(worker, url, transparent),
        Source::Sequence(folder, fps) => run_pictures(worker, folder, true, fps, 0.0),
        Source::Photos(folder, secs) => run_pictures(worker, folder, false, 0.0, secs),
        Source::Desktop(_target) => capture_x11(&worker),
        Source::Device(link, mode, _) => match link.strip_prefix("v4l2:") {
            Some(dev_path) if !dev_path.is_empty() => capture_v4l2(&worker, dev_path, mode),
            _ => worker.set_status("Select a V4L2 camera available on this system"),
        },
        Source::File(path) => crate::ffmpeg_media::play(&worker, &path, 0),
        Source::FfmpegFile(path, deinterlace, hardware) => {
            crate::ffmpeg_media::play_configured(&worker, &path, deinterlace, hardware, None)
        }
    });
    shared
}

pub fn start_for_gl(src: Source, paused: bool) -> Arc<Shared> {
    start_with_pause(src, paused)
}

fn capture_v4l2(shared: &Shared, dev_path: &str, mode: Option<CamMode>) {
    let mut cmd = crate::stream::command();
    cmd.args(["-f", "v4l2"]);
    if let Some(m) = mode {
        let rate = format!("{}/{}", m.fps_n, m.fps_d.max(1));
        cmd.args([
            "-framerate",
            &rate,
            "-video_size",
            &format!("{}x{}", m.w, m.h),
        ]);
    }
    cmd.args(["-i", dev_path]);
    if !read_video(shared, cmd) && !shared.stop.load(Relaxed) {
        shared.set_status("Could not open V4L2 camera. Check device permissions and FFmpeg.");
    }
}

fn capture_x11(shared: &Shared) {
    let display = std::env::var("DISPLAY").unwrap_or_else(|_| ":0.0".into());
    let mut cmd = crate::stream::command();
    cmd.args(["-f", "x11grab", "-framerate", "30", "-i", &display]);
    if !read_video(shared, cmd) && !shared.stop.load(Relaxed) {
        shared.set_status("Could not capture desktop via X11. Check DISPLAY and FFmpeg.");
    }
}

fn read_video(shared: &Shared, mut cmd: Command) -> bool {
    let (w, h) = (1280usize, 720usize);
    cmd.args([
        "-vf",
        "scale=1280:720:force_original_aspect_ratio=decrease,pad=1280:720:(ow-iw)/2:(oh-ih)/2",
        "-an",
        "-pix_fmt",
        "rgba",
        "-f",
        "rawvideo",
        "-v",
        "error",
        "pipe:1",
    ])
    .stdout(Stdio::piped())
    .stderr(Stdio::null());
    let Ok(mut child) = cmd.spawn() else {
        return false;
    };
    let Some(mut stdout) = child.stdout.take() else {
        let _ = child.kill();
        return false;
    };
    let mut frame_buf = vec![0u8; w * h * 4];
    use std::io::Read;
    let mut got_any = false;
    while !shared.stop.load(Relaxed) {
        if stdout.read_exact(&mut frame_buf).is_err() {
            break;
        }
        got_any = true;
        publish(shared, w, h, frame_buf.clone());
    }
    let _ = child.kill();
    let _ = child.wait();
    got_any
}

pub(crate) fn record_thread(
    path: String,
    rx: Receiver<RecFrame>,
    error: Arc<Mutex<String>>,
    status: Arc<Mutex<String>>,
    opts: RecOpts,
    index: Option<ReplayIndex>,
) {
    if let Err(message) = crate::ffmpeg_media::record(&path, rx, &status, opts, index.as_ref()) {
        *error.lock().unwrap() = message;
    }
}

pub fn storage_folder() -> PathBuf {
    let base = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join("Documents")))
        .unwrap_or_else(|| PathBuf::from("."));
    let dir = base.join("LiveMixStorage");
    let _ = std::fs::create_dir_all(&dir);
    dir
}

pub fn browse(kind: PickKind) -> Receiver<Option<String>> {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let is_folder = matches!(kind, PickKind::Folder);
        let is_save = matches!(kind, PickKind::PresetSave);
        let out = if is_folder {
            Command::new("zenity")
                .args(["--file-selection", "--directory"])
                .output()
                .or_else(|_| {
                    Command::new("kdialog")
                        .arg("--getexistingdirectory")
                        .output()
                })
        } else if is_save {
            Command::new("zenity")
                .args(["--file-selection", "--save", "--confirm-overwrite"])
                .output()
                .or_else(|_| Command::new("kdialog").arg("--getsavefilename").output())
        } else {
            Command::new("zenity")
                .arg("--file-selection")
                .output()
                .or_else(|_| Command::new("kdialog").arg("--getopenfilename").output())
        };
        let picked = out
            .ok()
            .filter(|o| o.status.success())
            .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_owned())
            .filter(|s| !s.is_empty());
        let _ = tx.send(picked);
    });
    rx
}

pub fn save_picture_dialog(default_name: String, filter: u32) -> Receiver<Option<(String, u32)>> {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let out = Command::new("zenity")
            .args([
                "--file-selection",
                "--save",
                "--confirm-overwrite",
                &format!("--filename={default_name}"),
            ])
            .output()
            .ok()
            .filter(|o| o.status.success())
            .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_owned())
            .filter(|s| !s.is_empty())
            .map(|p| (p, filter));
        let _ = tx.send(out);
    });
    rx
}

pub fn local_clock_ms() -> u32 {
    let now = unsafe { libc::time(std::ptr::null_mut()) };
    let mut tm = unsafe { std::mem::zeroed::<libc::tm>() };
    unsafe { libc::localtime_r(&now, &mut tm) };
    ((tm.tm_hour * 3600 + tm.tm_min * 60 + tm.tm_sec) as u32) * 1000
}

pub fn recording_name(base: &str) -> String {
    let now = unsafe { libc::time(std::ptr::null_mut()) };
    format!("{base} - {now}")
}

pub fn snapshot_name(prefix: &str) -> String {
    let now = unsafe { libc::time(std::ptr::null_mut()) };
    format!("{prefix}_{now}.png")
}

pub fn list_windows() -> Vec<WindowInfo> {
    Vec::new()
}

pub fn desktop_target_thumbnail(_target: &str) -> Option<(usize, usize, Vec<u8>)> {
    None
}

pub fn monitors() -> Vec<[i32; 4]> {
    vec![[0, 0, 1920, 1080]]
}
