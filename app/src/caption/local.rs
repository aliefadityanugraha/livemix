//! Optional local `whisper.cpp` sidecar detector AND real offline transcription runner.
//! Neither binaries nor models are bundled into the installer or repository.
use super::stt::SttUpdate;
use super::CaptionKind;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, SyncSender};
use std::sync::{Arc, Mutex};

pub struct WhisperModelSpec {
    pub filename: &'static str,
    pub url: &'static str,
}

pub const WHISPER_MODELS: &[WhisperModelSpec] = &[
    WhisperModelSpec {
        filename: "ggml-tiny.bin",
        url: "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-tiny.bin",
    },
    WhisperModelSpec {
        filename: "ggml-base.bin",
        url: "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-base.bin",
    },
    WhisperModelSpec {
        filename: "ggml-small-q5_1.bin",
        url: "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-small-q5_1.bin",
    },
    WhisperModelSpec {
        filename: "ggml-medium-q5_0.bin",
        url: "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-medium-q5_0.bin",
    },
    WhisperModelSpec {
        filename: "ggml-large-v3-turbo-q5_0.bin",
        url:
            "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-large-v3-turbo-q5_0.bin",
    },
    WhisperModelSpec {
        filename: "ggml-large-v3-q5_0.bin",
        url: "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-large-v3-q5_0.bin",
    },
];

pub fn models_dir() -> PathBuf {
    if let Some(local) = std::env::var_os("LOCALAPPDATA").map(PathBuf::from) {
        local.join("LiveMix").join("models")
    } else {
        crate::media::storage_folder().join("models")
    }
}

pub struct ModelDownload {
    pub downloaded: Arc<AtomicU64>,
    pub total: Arc<AtomicU64>,
    pub done: Arc<AtomicBool>,
    pub status: Arc<Mutex<String>>,
    pub error: Arc<Mutex<Option<String>>>,
}

impl ModelDownload {
    pub fn start(spec: &'static WhisperModelSpec) -> Self {
        let downloaded = Arc::new(AtomicU64::new(0));
        let total = Arc::new(AtomicU64::new(0));
        let done = Arc::new(AtomicBool::new(false));
        let status = Arc::new(Mutex::new(format!("Downloading {}…", spec.filename)));
        let error = Arc::new(Mutex::new(None));

        let dl_c = downloaded.clone();
        let tot_c = total.clone();
        let done_c = done.clone();
        let st_c = status.clone();
        let err_c = error.clone();
        let url = spec.url;
        let fname = spec.filename;

        std::thread::spawn(move || {
            let result = (|| -> Result<PathBuf, String> {
                let dir = models_dir();
                std::fs::create_dir_all(&dir)
                    .map_err(|e| format!("Cannot create models folder: {e}"))?;
                let part = dir.join(format!("{fname}.part"));
                let dest = dir.join(fname);

                let agent = ureq::Agent::config_builder()
                    .timeout_global(Some(std::time::Duration::from_secs(600)))
                    .build()
                    .new_agent();
                let mut resp = agent
                    .get(url)
                    .call()
                    .map_err(|e| format!("Download failed: {e}"))?;
                if let Some(len) = resp
                    .headers()
                    .get("content-length")
                    .and_then(|v| v.to_str().ok())
                    .and_then(|s| s.parse::<u64>().ok())
                {
                    tot_c.store(len, Ordering::Relaxed);
                }

                let mut file = std::fs::File::create(&part)
                    .map_err(|e| format!("Cannot write temp file: {e}"))?;
                let mut reader = resp.body_mut().as_reader();
                let mut buf = [0u8; 32 * 1024];
                let mut written = 0u64;
                loop {
                    let n = reader
                        .read(&mut buf)
                        .map_err(|e| format!("Read stream failed: {e}"))?;
                    if n == 0 {
                        break;
                    }
                    file.write_all(&buf[..n])
                        .map_err(|e| format!("Write failed: {e}"))?;
                    written += n as u64;
                    dl_c.store(written, Ordering::Relaxed);
                }
                file.flush().map_err(|e| format!("Flush failed: {e}"))?;
                drop(file);
                if dest.exists() {
                    let _ = std::fs::remove_file(&dest);
                }
                std::fs::rename(&part, &dest).map_err(|e| format!("Finalize model failed: {e}"))?;
                Ok(dest)
            })();

            match result {
                Ok(path) => {
                    *st_c.lock().unwrap() = format!("Installed: {}", path.display());
                }
                Err(e) => {
                    *st_c.lock().unwrap() = format!("Error: {e}");
                    *err_c.lock().unwrap() = Some(e);
                }
            }
            done_c.store(true, Ordering::Relaxed);
        });

        Self {
            downloaded,
            total,
            done,
            status,
            error,
        }
    }

    pub fn progress(&self) -> f32 {
        let tot = self.total.load(Ordering::Relaxed);
        let dl = self.downloaded.load(Ordering::Relaxed);
        if tot == 0 {
            0.0
        } else {
            (dl as f32 / tot as f32).clamp(0.0, 1.0)
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct LocalReadiness {
    pub binary: Option<PathBuf>,
    pub model: Option<PathBuf>,
}

impl LocalReadiness {
    pub fn ready(&self) -> bool {
        self.binary.is_some() && self.model.is_some()
    }

    pub fn summary(&self) -> String {
        match (&self.binary, &self.model) {
            (Some(_), Some(m)) => {
                let name = m
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("model.bin");
                format!("Ready ({name})")
            }
            (None, Some(_)) => "whisper.cpp binary not found".into(),
            (Some(_), None) => "GGML model (*.bin) not found in LiveMix\\models".into(),
            (None, None) => {
                "Optional: place whisper-cli + ggml*.bin in %LOCALAPPDATA%\\LiveMix".into()
            }
        }
    }
}

const MODEL_PRIORITY: &[&str] = &[
    "ggml-tiny.bin",
    "ggml-base.bin",
    "ggml-small-q5_1.bin",
    "ggml-medium-q5_0.bin",
    "ggml-large-v3-turbo-q5_0.bin",
    "ggml-large-v3-q5_0.bin",
];

pub fn detect_local_readiness_for(preferred: &str) -> LocalReadiness {
    LocalReadiness {
        binary: detect_whisper_binary(),
        model: detect_whisper_model_for(preferred),
    }
}

fn detect_whisper_binary() -> Option<PathBuf> {
    if let Some(env_bin) = std::env::var_os("LIVEMIX_WHISPER_BIN") {
        let p = PathBuf::from(env_bin);
        if p.is_file() {
            return Some(p);
        }
    }
    let names: &[&str] = if cfg!(windows) {
        &["whisper-cli.exe", "main.exe", "whisper.exe"]
    } else {
        &["whisper-cli", "whisper", "main"]
    };
    // 1. Bundled alongside livemix.exe (e.g., installer package).
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            for sub in [dir.join("dependencies").join("whisper"), dir.to_path_buf()] {
                for name in names {
                    let cand = sub.join(name);
                    if cand.is_file() {
                        return Some(cand);
                    }
                }
            }
        }
    }
    // 2. Per-user %LOCALAPPDATA%\LiveMix\dependencies\whisper\.
    if let Some(local) = std::env::var_os("LOCALAPPDATA").map(PathBuf::from) {
        let dir = local.join("LiveMix").join("dependencies").join("whisper");
        for name in names {
            let cand = dir.join(name);
            if cand.is_file() {
                return Some(cand);
            }
        }
    }
    if let Some(path_var) = std::env::var_os("PATH") {
        for dir in std::env::split_paths(&path_var) {
            for name in names {
                let cand = dir.join(name);
                if cand.is_file() {
                    return Some(cand);
                }
            }
        }
    }
    None
}

fn pick_model_in_dirs(dirs: &[PathBuf], preferred: &str) -> Option<PathBuf> {
    let pref = preferred.trim();
    if !pref.is_empty() {
        for dir in dirs {
            let cand = dir.join(pref);
            if cand.is_file() {
                return Some(cand);
            }
        }
    }
    for name in MODEL_PRIORITY {
        for dir in dirs {
            let cand = dir.join(name);
            if cand.is_file() {
                return Some(cand);
            }
        }
    }
    for dir in dirs {
        if let Ok(read) = std::fs::read_dir(dir) {
            let mut fallback: Vec<PathBuf> = read
                .flatten()
                .map(|e| e.path())
                .filter(|p| {
                    p.is_file()
                        && p.extension()
                            .and_then(|e| e.to_str())
                            .is_some_and(|e| e.eq_ignore_ascii_case("bin"))
                })
                .collect();
            fallback.sort();
            if let Some(p) = fallback.into_iter().next() {
                return Some(p);
            }
        }
    }
    None
}

fn detect_whisper_model_for(preferred: &str) -> Option<PathBuf> {
    if let Some(env_model) = std::env::var_os("LIVEMIX_WHISPER_MODEL") {
        let p = PathBuf::from(env_model);
        if p.is_file() {
            return Some(p);
        }
    }
    let mut dirs = Vec::new();
    if let Some(local) = std::env::var_os("LOCALAPPDATA").map(PathBuf::from) {
        dirs.push(local.join("LiveMix").join("models"));
    }
    dirs.push(crate::media::storage_folder().join("models"));
    pick_model_in_dirs(&dirs, preferred)
}

/// Writes a 16 kHz mono 16-bit PCM RIFF/WAVE file without external dependencies.
pub fn encode_wav_16k_mono(samples: &[i16]) -> Vec<u8> {
    let data_bytes = (samples.len() * 2) as u32;
    let riff_size = 36 + data_bytes;
    let mut buf = Vec::with_capacity(44 + data_bytes as usize);
    buf.extend_from_slice(b"RIFF");
    buf.extend_from_slice(&riff_size.to_le_bytes());
    buf.extend_from_slice(b"WAVE");
    buf.extend_from_slice(b"fmt ");
    buf.extend_from_slice(&16u32.to_le_bytes()); // PCM chunk size
    buf.extend_from_slice(&1u16.to_le_bytes()); // PCM format
    buf.extend_from_slice(&1u16.to_le_bytes()); // mono
    buf.extend_from_slice(&16_000u32.to_le_bytes()); // sample rate
    buf.extend_from_slice(&(16_000u32 * 2).to_le_bytes()); // byte rate
    buf.extend_from_slice(&2u16.to_le_bytes()); // block align
    buf.extend_from_slice(&16u16.to_le_bytes()); // bits per sample
    buf.extend_from_slice(b"data");
    buf.extend_from_slice(&data_bytes.to_le_bytes());
    for s in samples {
        buf.extend_from_slice(&s.to_le_bytes());
    }
    buf
}

fn clean_whisper_output(raw: &str) -> String {
    let mut parts = Vec::new();
    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty()
            || trimmed.eq_ignore_ascii_case("[BLANK_AUDIO]")
            || trimmed.eq_ignore_ascii_case("(BLANK_AUDIO)")
            || trimmed.starts_with('[') && trimmed.ends_with(']') && trimmed.len() <= 24
        {
            continue;
        }
        parts.push(trimmed);
    }
    parts.join(" ")
}

/// Background worker running `whisper-cli` on 16 kHz mono utterance chunks.
pub struct WhisperWorker {
    pub bin: PathBuf,
    pub model: PathBuf,
    pub language: String,
    stop: Arc<AtomicBool>,
    audio_tx: SyncSender<Vec<i16>>,
    update_rx: Receiver<SttUpdate>,
}

static WORKER_SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

impl WhisperWorker {
    pub fn start(bin: PathBuf, model: PathBuf, language: &str) -> Self {
        let stop = Arc::new(AtomicBool::new(false));
        let (audio_tx, audio_rx) = mpsc::sync_channel::<Vec<i16>>(6);
        let (update_tx, update_rx) = mpsc::channel::<SttUpdate>();
        let lang = language.trim().to_owned();
        let stop_bg = stop.clone();
        let bin_bg = bin.clone();
        let model_bg = model.clone();
        let seq = WORKER_SEQ.fetch_add(1, Ordering::Relaxed);

        std::thread::spawn(move || {
            let wav_path = std::env::temp_dir()
                .join(format!("livemix-caption-{}-{seq}.wav", std::process::id()));
            let _ = update_tx.send(SttUpdate::Status("Local Whisper ready".into()));
            while !stop_bg.load(Ordering::Relaxed) {
                let Ok(mut samples) = audio_rx.recv() else {
                    break;
                };
                // Drain stale backlog so live captions always stay caught up with real time.
                while let Ok(newer) = audio_rx.try_recv() {
                    samples = newer;
                }
                if stop_bg.load(Ordering::Relaxed) || samples.len() < 4000 {
                    continue;
                }
                // Skip near-silent chunks (~ -55 dBFS) so whisper-cli doesn't stall on dead air
                // while still catching quiet microphones.
                let peak = samples.iter().map(|s| s.unsigned_abs()).max().unwrap_or(0);
                if peak < 60 {
                    continue;
                }
                let wav = encode_wav_16k_mono(&samples);
                if let Err(e) = std::fs::write(&wav_path, &wav) {
                    let _ = update_tx.send(SttUpdate::Status(format!("WAV error: {e}")));
                    continue;
                }
                if stop_bg.load(Ordering::Relaxed) {
                    break;
                }
                let _ = update_tx.send(SttUpdate::Status("Transcribing (Local Whisper)…".into()));
                match run_whisper_once(&bin_bg, &model_bg, &wav_path, &lang, &stop_bg) {
                    Ok(text) => {
                        let cleaned = clean_whisper_output(&text);
                        if !cleaned.is_empty() {
                            let _ = update_tx.send(SttUpdate::Transcript {
                                kind: CaptionKind::Final,
                                text: cleaned,
                                confidence: 0.90,
                            });
                        }
                        let _ = update_tx.send(SttUpdate::Status("Local Whisper ready".into()));
                    }
                    Err(e) => {
                        let _ = update_tx.send(SttUpdate::Status(format!("Whisper error: {e}")));
                    }
                }
            }
            let _ = std::fs::remove_file(&wav_path);
        });

        Self {
            bin,
            model,
            language: language.trim().to_owned(),
            stop,
            audio_tx,
            update_rx,
        }
    }

    pub fn send_utterance(&self, samples: Vec<i16>) {
        if !samples.is_empty() {
            let _ = self.audio_tx.try_send(samples);
        }
    }

    pub fn poll(&self) -> Vec<SttUpdate> {
        let mut out = Vec::new();
        while let Ok(u) = self.update_rx.try_recv() {
            out.push(u);
        }
        out
    }
}

impl Drop for WhisperWorker {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

fn run_whisper_once(
    bin: &Path,
    model: &Path,
    wav: &Path,
    lang: &str,
    stop: &AtomicBool,
) -> Result<String, String> {
    let threads = std::thread::available_parallelism()
        .map(|n| (n.get() / 2).clamp(2, 6))
        .unwrap_or(4);
    let mut cmd = Command::new(bin);
    cmd.arg("-m")
        .arg(model)
        .arg("-f")
        .arg(wav)
        .arg("-t")
        .arg(threads.to_string())
        .arg("-nt")
        .arg("--no-prints")
        .arg("-bo")
        .arg("1")
        .arg("-bs")
        .arg("1")
        .arg("-ml")
        .arg("42")
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped());
    if !lang.is_empty() {
        cmd.arg("-l").arg(lang);
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    let mut child = cmd
        .spawn()
        .map_err(|e| format!("Failed to start whisper-cli: {e}"))?;
    let stdout_pipe = child.stdout.take();
    let stderr_pipe = child.stderr.take();
    let out_thread = std::thread::spawn(move || {
        let mut buf = Vec::new();
        if let Some(mut s) = stdout_pipe {
            let _ = s.read_to_end(&mut buf);
        }
        buf
    });
    let err_thread = std::thread::spawn(move || {
        let mut buf = Vec::new();
        if let Some(mut s) = stderr_pipe {
            let _ = s.read_to_end(&mut buf);
        }
        buf
    });

    let started = std::time::Instant::now();
    let model_name = model
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let timeout_secs = if model_name.contains("tiny") || model_name.contains("base") {
        15
    } else if model_name.contains("small") {
        25
    } else {
        45
    };
    let timeout = std::time::Duration::from_secs(timeout_secs);
    let status = loop {
        match child.try_wait() {
            Ok(Some(st)) => break st,
            Ok(None) => {
                if stop.load(Ordering::Relaxed) {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err("Cancelled".into());
                }
                if started.elapsed() >= timeout {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err(format!(
                        "Timeout (>{timeout_secs}s) — coba model lebih ringan"
                    ));
                }
                std::thread::sleep(std::time::Duration::from_millis(25));
            }
            Err(e) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(format!("Wait error: {e}"));
            }
        }
    };
    let stdout = out_thread.join().unwrap_or_default();
    let stderr = err_thread.join().unwrap_or_default();
    if !status.success() {
        let err = String::from_utf8_lossy(&stderr);
        return Err(err.trim().to_owned());
    }
    Ok(String::from_utf8_lossy(&stdout).into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encodes_valid_16k_mono_wav_header() {
        let wav = encode_wav_16k_mono(&[0, 1000, -1000]);
        assert_eq!(&wav[0..4], b"RIFF");
        assert_eq!(&wav[8..12], b"WAVE");
        assert_eq!(&wav[12..16], b"fmt ");
        assert_eq!(wav.len(), 44 + 6);
    }

    #[test]
    fn cleans_blank_audio_and_markers() {
        let raw = "[BLANK_AUDIO]\nHalo semuanya\n[MUSIC]\nSelamat datang\n";
        assert_eq!(clean_whisper_output(raw), "Halo semuanya Selamat datang");
    }

    #[test]
    fn preferred_model_order_picks_tiny_before_turbo_and_honors_preferred() {
        let dir =
            std::env::temp_dir().join(format!("livemix-whisper-order-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        for name in [
            "ggml-large-v3-turbo-q5_0.bin",
            "ggml-tiny.bin",
            "ggml-small-q5_1.bin",
        ] {
            std::fs::write(dir.join(name), b"stub").unwrap();
        }
        let dirs = vec![dir.clone()];
        assert_eq!(
            pick_model_in_dirs(&dirs, "").and_then(|p| p.file_name().map(|n| n.to_os_string())),
            Some("ggml-tiny.bin".into())
        );
        assert_eq!(
            pick_model_in_dirs(&dirs, "ggml-small-q5_1.bin")
                .and_then(|p| p.file_name().map(|n| n.to_os_string())),
            Some("ggml-small-q5_1.bin".into())
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}
