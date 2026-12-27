//! Hidden headless Google Chrome / Edge runner for zero-CPU Web Speech Live Caption.
//! Runs invisibly in the background (`--headless=new`, `CREATE_NO_WINDOW`) pointing to
//! LiveMix's local `/caption/?autostart=1&lang=...` page and terminates cleanly on Drop.
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};

static BG_SEQ: AtomicU64 = AtomicU64::new(1);

/// Detects an installed Chromium browser, preferring Google Chrome first because Chrome
/// ships official Web Speech API credentials.
pub fn detect_speech_browser() -> Option<(PathBuf, &'static str)> {
    let mut candidates: Vec<(PathBuf, &'static str)> = Vec::new();
    #[cfg(windows)]
    {
        for root_var in ["ProgramFiles", "ProgramFiles(x86)", "LOCALAPPDATA"] {
            if let Some(root) = std::env::var_os(root_var).map(PathBuf::from) {
                candidates.push((
                    root.join("Google/Chrome/Application/chrome.exe"),
                    "Google Chrome",
                ));
            }
        }
        for root_var in ["ProgramFiles", "ProgramFiles(x86)", "LOCALAPPDATA"] {
            if let Some(root) = std::env::var_os(root_var).map(PathBuf::from) {
                candidates.push((
                    root.join("Microsoft/Edge/Application/msedge.exe"),
                    "Microsoft Edge",
                ));
            }
        }
    }
    #[cfg(target_os = "macos")]
    {
        for (app, name) in [
            ("Google Chrome", "Google Chrome"),
            ("Microsoft Edge", "Microsoft Edge"),
            ("Chromium", "Chromium"),
        ] {
            candidates.push((
                PathBuf::from(format!("/Applications/{app}.app/Contents/MacOS/{app}")),
                name,
            ));
        }
    }
    #[cfg(target_os = "linux")]
    {
        if let Some(path_var) = std::env::var_os("PATH") {
            for (exe, name) in [
                ("google-chrome", "Google Chrome"),
                ("google-chrome-stable", "Google Chrome"),
                ("chromium", "Chromium"),
                ("chromium-browser", "Chromium"),
                ("microsoft-edge", "Microsoft Edge"),
            ] {
                for dir in std::env::split_paths(&path_var) {
                    candidates.push((dir.join(exe), name));
                }
            }
        }
    }
    candidates.into_iter().find(|(p, _)| p.is_file())
}

/// Normalizes short language codes (e.g. `"id"`, `"en"`) into Web Speech BCP-47 tags.
pub fn normalize_speech_lang(lang: &str) -> String {
    let trimmed = lang.trim();
    if trimmed.is_empty() {
        return "id-ID".into();
    }
    if trimmed.contains('-') {
        return trimmed.to_owned();
    }
    match trimmed.to_ascii_lowercase().as_str() {
        "id" => "id-ID".into(),
        "en" => "en-US".into(),
        "ms" => "ms-MY".into(),
        "ja" => "ja-JP".into(),
        "ko" => "ko-KR".into(),
        "zh" => "zh-CN".into(),
        other => other.to_owned(),
    }
}

pub struct BgBrowserWorker {
    pub browser_name: &'static str,
    pub lang: String,
    pub port: u16,
    child: Child,
    profile_dir: PathBuf,
}

impl BgBrowserWorker {
    pub fn start(port: u16, lang: &str) -> Result<Self, String> {
        let (exe, browser_name) = detect_speech_browser()
            .ok_or("Google Chrome / Edge tidak ditemukan di komputer ini")?;
        let bcp47 = normalize_speech_lang(lang);
        let seq = BG_SEQ.fetch_add(1, Ordering::Relaxed);
        let profile_dir =
            std::env::temp_dir().join(format!("livemix-speech-bg-{}-{seq}", std::process::id()));
        std::fs::create_dir_all(&profile_dir)
            .map_err(|e| format!("Gagal membuat folder profil browser: {e}"))?;
        let url = format!("http://127.0.0.1:{port}/caption/?autostart=1&lang={bcp47}");

        let mut cmd = Command::new(exe);
        cmd.args([
            "--headless=new",
            "--no-first-run",
            "--no-default-browser-check",
            "--disable-extensions",
            "--disable-sync",
            "--disable-background-timer-throttling",
            "--disable-renderer-backgrounding",
            "--use-fake-ui-for-media-stream",
            "--autoplay-policy=no-user-gesture-required",
        ])
        .arg(format!("--user-data-dir={}", profile_dir.display()))
        .arg(&url)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());

        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            cmd.creation_flags(CREATE_NO_WINDOW);
        }

        let child = cmd
            .spawn()
            .map_err(|e| format!("Gagal menjalankan {browser_name} di latar belakang: {e}"))?;

        Ok(Self {
            browser_name,
            lang: bcp47,
            port,
            child,
            profile_dir,
        })
    }

    pub fn is_running(&mut self) -> bool {
        matches!(self.child.try_wait(), Ok(None))
    }
}

impl Drop for BgBrowserWorker {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        let _ = std::fs::remove_dir_all(&self.profile_dir);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_short_speech_language_codes() {
        assert_eq!(normalize_speech_lang(""), "id-ID");
        assert_eq!(normalize_speech_lang("id"), "id-ID");
        assert_eq!(normalize_speech_lang("en"), "en-US");
        assert_eq!(normalize_speech_lang("en-GB"), "en-GB");
        assert_eq!(normalize_speech_lang("ja"), "ja-JP");
    }
}
