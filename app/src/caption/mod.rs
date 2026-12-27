//! Live Caption core state (single source of truth for both desktop UI and Web Controller).
//! Phase 1: non-blocking audio bus tap, lightweight RMS VAD gate, bounded ring buffer,
//! dual-output 16:9 / 9:16 overlay rendering, mock stream, manual pin override, and SRT/VTT export.
pub mod browser;
pub mod bus;
pub mod export;
pub mod failover;
pub mod local;
pub mod stt;

use bus::CaptionBus;
use failover::FailoverStateMachine;
use local::{LocalReadiness, WhisperWorker};
use std::path::PathBuf;
use std::time::Instant;
use stt::{CloudWsWorker, SttUpdate};

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize, Default)]
pub enum CaptionKind {
    #[default]
    Interim,
    Final,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize, Default)]
pub enum CaptionTarget {
    #[default]
    Both,
    Landscape16x9,
    Portrait9x16,
}

impl CaptionTarget {
    pub fn label(self) -> &'static str {
        match self {
            Self::Both => "Both (16:9 & 9:16)",
            Self::Landscape16x9 => "16:9 Only",
            Self::Portrait9x16 => "9:16 Only",
        }
    }

    pub fn allows_landscape(self) -> bool {
        matches!(self, Self::Both | Self::Landscape16x9)
    }

    pub fn allows_portrait(self) -> bool {
        matches!(self, Self::Both | Self::Portrait9x16)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize, Default)]
pub enum CaptionProfile {
    #[default]
    CloudFirst,
    LocalOnly,
    MockTest,
}

impl CaptionProfile {
    pub fn label(self) -> &'static str {
        match self {
            Self::CloudFirst => "Deepgram / Cloud WS (Failover)",
            Self::LocalOnly => "Local Whisper (Offline)",
            Self::MockTest => "Mock Test (Demo)",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "cloud_first" | "cloudfirst" | "cloud" => Some(Self::CloudFirst),
            "local_only" | "localonly" | "local" => Some(Self::LocalOnly),
            "mock" | "mock_test" | "demo" => Some(Self::MockTest),
            _ => None,
        }
    }

    pub fn code(self) -> &'static str {
        match self {
            Self::CloudFirst => "cloud_first",
            Self::LocalOnly => "local_only",
            Self::MockTest => "mock",
        }
    }
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct CaptionEvent {
    pub seq: u64,
    pub utterance_id: u64,
    pub kind: CaptionKind,
    pub text: String,
    pub lang: String,
    pub audio_pts_ms: u64,
    pub confidence: f32,
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct CaptionEntry {
    pub utterance_id: u64,
    pub start_ms: u64,
    pub end_ms: u64,
    pub text: String,
    pub lang: String,
}

#[derive(Clone, Copy, Debug, serde::Serialize, serde::Deserialize)]
pub struct SafeZone {
    pub top_pct: f32,
    pub bottom_pct: f32,
    pub left_pct: f32,
    pub right_pct: f32,
}

impl Default for SafeZone {
    fn default() -> Self {
        Self {
            top_pct: 6.0,
            bottom_pct: 10.0,
            left_pct: 8.0,
            right_pct: 8.0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize, Default)]
pub enum CaptionStylePreset {
    #[default]
    StickerBox,
    MinimalGlass,
    BroadcastLower,
    VibrantPop,
    GradientGlow,
    CinemaSub,
    BreakingAlert,
}

impl CaptionStylePreset {
    pub const ALL: [Self; 7] = [
        Self::StickerBox,
        Self::MinimalGlass,
        Self::BroadcastLower,
        Self::VibrantPop,
        Self::GradientGlow,
        Self::CinemaSub,
        Self::BreakingAlert,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::StickerBox => "Sticker Box",
            Self::MinimalGlass => "Minimal Glass",
            Self::BroadcastLower => "Broadcast Bar",
            Self::VibrantPop => "Vibrant Pop",
            Self::GradientGlow => "Gradient Glow",
            Self::CinemaSub => "Cinema Subtitle",
            Self::BreakingAlert => "Breaking Red",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize, Default)]
pub enum CaptionAnimation {
    None,
    FadeIn,
    #[default]
    SlideUp,
    PopScale,
    Typewriter,
}

impl CaptionAnimation {
    pub const ALL: [Self; 5] = [
        Self::None,
        Self::FadeIn,
        Self::SlideUp,
        Self::PopScale,
        Self::Typewriter,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::None => "None (Instant)",
            Self::FadeIn => "Fade In",
            Self::SlideUp => "Slide Up",
            Self::PopScale => "Pop Scale",
            Self::Typewriter => "Typewriter",
        }
    }
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct CaptionConfig {
    pub enabled: bool,
    /// Audio bus index: 0 = Master, 1..=7 = Bus A..G.
    pub audio_bus: u8,
    pub target: CaptionTarget,
    pub profile: CaptionProfile,
    pub language: String,
    pub delay_offset_ms: i32,
    pub max_lines: u8,
    pub max_words: u8,
    pub auto_clear_secs: f32,
    pub uppercase: bool,
    pub highlight_active: bool,
    pub stroke_enabled: bool,
    /// 0 = Left, 1 = Center, 2 = Right.
    pub align: u8,
    pub correction_dict: String,
    pub font_size: f32,
    pub bg_opacity: f32,
    pub style_preset: CaptionStylePreset,
    pub animation: CaptionAnimation,
    pub safe_16x9: SafeZone,
    pub safe_9x16: SafeZone,
    pub cloud_ws_url: String,
    pub cloud_api_key: String,
    pub hotwords: String,
    #[serde(default)]
    pub model_filename: String,
    /// Empty = listen to Mixer (`audio_bus`); non-empty = capture this system audio device ID directly.
    #[serde(default)]
    pub direct_mic_id: String,
}

impl Default for CaptionConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            audio_bus: 0,
            target: CaptionTarget::Both,
            profile: CaptionProfile::LocalOnly,
            language: "id".into(),
            delay_offset_ms: 0,
            max_lines: 2,
            max_words: 6,
            auto_clear_secs: 2.5,
            uppercase: false,
            highlight_active: true,
            stroke_enabled: true,
            align: 0,
            correction_dict: String::new(),
            font_size: 20.0,
            bg_opacity: 0.80,
            style_preset: CaptionStylePreset::StickerBox,
            animation: CaptionAnimation::SlideUp,
            safe_16x9: SafeZone {
                top_pct: 6.0,
                bottom_pct: 8.0,
                left_pct: 10.0,
                right_pct: 10.0,
            },
            safe_9x16: SafeZone {
                top_pct: 12.0,
                bottom_pct: 22.0,
                left_pct: 8.0,
                right_pct: 8.0,
            },
            cloud_ws_url: String::new(),
            cloud_api_key: String::new(),
            hotwords: String::new(),
            model_filename: String::new(),
            direct_mic_id: String::new(),
        }
    }
}

const MOCK_LINES_ID: &[&str] = &[
    "Selamat datang di siaran langsung LiveMix.",
    "Sistem Live Caption aktif dengan dukungan dua output 16:9 dan 9:16.",
    "Audio bus vokal diproses secara non-blocking melalui ring buffer 16 kHz.",
    "Tekan Pause, Clear, atau Pin Manual Text dari aplikasi maupun Web Controller.",
];

pub struct CaptionState {
    pub cfg: CaptionConfig,
    pub bus: CaptionBus,
    pub paused: bool,
    pub dialog_open: bool,
    pub tab: u8,
    pub manual_draft: String,
    pub pinned_text: Option<String>,
    pub active_event: Option<CaptionEvent>,
    pub session_log: Vec<CaptionEntry>,
    pub status: String,
    pub last_export: String,
    pub failover: FailoverStateMachine,
    pub local_status: LocalReadiness,
    pub model_choice: usize,
    pub model_dl: Option<local::ModelDownload>,
    pub active_started_at: Instant,
    pub last_word_at: Instant,
    pub last_event_at: Instant,
    pub preview_bg: u8, // 0=Transparan, 1=Gelap, 2=Kamera, 3=Terang
    pub preview_portrait: bool,
    seq: u64,
    utterance_id: u64,
    last_word_count: usize,
    last_page_idx: usize,
    session_start: Instant,
    mock_idx: usize,
    ws_worker: Option<CloudWsWorker>,
    whisper_worker: Option<WhisperWorker>,
    direct_mic: Option<(String, std::sync::Arc<crate::media::Shared>)>,
    pub mic_devices: Vec<(String, String)>,
    pub bg_browser: Option<browser::BgBrowserWorker>,
    pub detected_browser: Option<&'static str>,
    local_utterance: Vec<i16>,
    last_final_text: String,
}

impl Drop for CaptionState {
    fn drop(&mut self) {
        self.stop_direct_mic();
        self.bg_browser = None;
    }
}

impl Default for CaptionState {
    fn default() -> Self {
        let local_status = local::detect_local_readiness_for("");
        let model_choice = model_index_for_path(local_status.model.as_deref());
        Self {
            cfg: CaptionConfig::default(),
            bus: CaptionBus::default(),
            paused: false,
            dialog_open: false,
            tab: 0,
            manual_draft: String::new(),
            pinned_text: None,
            active_event: None,
            session_log: Vec::new(),
            status: "Idle (Off)".into(),
            last_export: String::new(),
            failover: FailoverStateMachine::default(),
            local_status,
            model_choice,
            model_dl: None,
            active_started_at: Instant::now(),
            last_word_at: Instant::now(),
            last_event_at: Instant::now(),
            preview_bg: 2, // Kamera gradient
            preview_portrait: false,
            seq: 0,
            utterance_id: 0,
            last_word_count: 0,
            last_page_idx: 0,
            session_start: Instant::now(),
            mock_idx: 0,
            ws_worker: None,
            whisper_worker: None,
            direct_mic: None,
            mic_devices: Vec::new(),
            bg_browser: None,
            detected_browser: browser::detect_speech_browser().map(|(_, n)| n),
            local_utterance: Vec::new(),
            last_final_text: String::new(),
        }
    }
}

impl CaptionState {
    pub fn active_display_text(&self) -> Option<(&str, bool)> {
        if !self.cfg.enabled {
            return None;
        }
        if let Some(pinned) = &self.pinned_text {
            let trimmed = pinned.trim();
            if !trimmed.is_empty() {
                return Some((trimmed, true));
            }
        }
        self.active_event
            .as_ref()
            .filter(|e| !e.text.trim().is_empty())
            .map(|e| (e.text.as_str(), e.kind == CaptionKind::Final))
    }

    pub fn set_enabled(&mut self, on: bool) {
        self.cfg.enabled = on;
        if on {
            self.paused = false;
            self.status = format!("Active · {}", self.cfg.profile.label());
        } else {
            self.status = "Idle (Off)".into();
        }
    }

    pub fn set_paused(&mut self, paused: bool) {
        self.paused = paused;
        if self.cfg.enabled {
            self.status = if paused {
                "Paused".into()
            } else {
                format!("Active · {}", self.cfg.profile.label())
            };
        }
    }

    pub fn clear_active(&mut self) {
        self.active_event = None;
        self.pinned_text = None;
        self.last_word_count = 0;
        self.last_page_idx = 0;
        self.last_final_text.clear();
    }

    pub fn pin_manual_text(&mut self, text: impl Into<String>) {
        let t = text.into();
        let trimmed = t.trim().to_owned();
        if trimmed.is_empty() {
            self.pinned_text = None;
        } else {
            self.pinned_text = Some(trimmed);
            let now = Instant::now();
            self.active_started_at = now;
            self.last_word_at = now;
        }
    }

    pub fn set_profile(&mut self, profile: CaptionProfile) {
        self.cfg.profile = profile;
        if self.cfg.enabled && !self.paused {
            self.status = format!("Active · {}", profile.label());
        }
    }

    pub fn push_event(&mut self, kind: CaptionKind, text: impl Into<String>, confidence: f32) {
        let raw_text = text.into();
        let text = apply_corrections(&raw_text, &self.cfg.correction_dict);
        if text.trim().is_empty() {
            return;
        }
        self.seq += 1;
        if kind == CaptionKind::Final || self.utterance_id == 0 {
            self.utterance_id += 1;
        }
        let elapsed_ms = self.session_start.elapsed().as_millis() as u64;
        let offset = self.cfg.delay_offset_ms;
        let audio_pts_ms = if offset >= 0 {
            elapsed_ms.saturating_add(offset as u64)
        } else {
            elapsed_ms.saturating_sub(offset.unsigned_abs() as u64)
        };
        let event = CaptionEvent {
            seq: self.seq,
            utterance_id: self.utterance_id,
            kind,
            text: text.clone(),
            lang: self.cfg.language.clone(),
            audio_pts_ms,
            confidence,
        };
        let should_animate = match self.active_event.as_ref() {
            None => true,
            Some(prev) => prev.kind == CaptionKind::Final && kind == CaptionKind::Interim,
        };
        let word_count = event.text.split_whitespace().count();
        let max_w = usize::from(self.cfg.max_words.max(1));
        let page_idx = if word_count == 0 {
            0
        } else {
            (word_count - 1) / max_w
        };
        let word_advanced =
            should_animate || word_count != self.last_word_count || page_idx != self.last_page_idx;
        let page_changed = should_animate || page_idx != self.last_page_idx;
        if kind == CaptionKind::Final {
            let start_ms = self
                .session_log
                .last()
                .map_or(elapsed_ms.saturating_sub(2500), |last| {
                    last.end_ms.max(elapsed_ms.saturating_sub(2500))
                });
            self.session_log.push(CaptionEntry {
                utterance_id: event.utterance_id,
                start_ms,
                end_ms: elapsed_ms.max(start_ms + 1500),
                text,
                lang: event.lang.clone(),
            });
            if self.session_log.len() > 2000 {
                self.session_log.remove(0);
            }
        }
        self.active_event = Some(event);
        let now = Instant::now();
        self.last_event_at = now;
        if page_changed {
            self.active_started_at = now;
        }
        if word_advanced {
            self.last_word_at = now;
        }
        self.last_word_count = word_count;
        self.last_page_idx = page_idx;
    }

    pub fn replay_animation(&mut self) {
        let now = Instant::now();
        self.active_started_at = now;
        self.last_word_at = now;
    }

    pub fn send_test_line(&mut self) {
        let line = MOCK_LINES_ID[self.mock_idx % MOCK_LINES_ID.len()];
        self.mock_idx += 1;
        self.push_event(CaptionKind::Final, line, 0.98);
    }

    pub fn refresh_mic_devices(&mut self) {
        self.mic_devices = crate::audio::devices()
            .into_iter()
            .map(|d| {
                let id = d.link.strip_prefix("audio:").unwrap_or(&d.link).to_owned();
                (id, d.name)
            })
            .collect();
    }

    fn stop_direct_mic(&mut self) {
        if let Some((_, sh)) = self.direct_mic.take() {
            sh.stop.store(true, std::sync::atomic::Ordering::Relaxed);
        }
    }

    fn tick_direct_mic(&mut self) {
        let dev_id = self.cfg.direct_mic_id.trim().to_owned();
        if !self.cfg.enabled
            || self.paused
            || self.cfg.profile == CaptionProfile::MockTest
            || dev_id.is_empty()
        {
            self.stop_direct_mic();
            return;
        }
        let need_start = self.direct_mic.as_ref().is_none_or(|(id, _)| id != &dev_id);
        if need_start {
            self.stop_direct_mic();
            let shared = std::sync::Arc::new(crate::media::Shared::default());
            shared.set_status("Opening mic…");
            let sh_bg = shared.clone();
            let id_bg = dev_id.clone();
            std::thread::spawn(move || {
                crate::audio::capture_device(sh_bg, &id_bg);
            });
            self.direct_mic = Some((dev_id, shared));
        }
        if let Some((_, sh)) = &self.direct_mic {
            if let Some(samples) = sh
                .audio
                .lock()
                .ok()
                .map(|mut b| b.drain_stereo())
                .filter(|v| !v.is_empty())
            {
                self.bus.push_stereo_48k(&samples);
            }
        }
    }

    pub fn is_bg_browser_running(&self) -> bool {
        self.bg_browser.is_some()
    }

    pub fn start_bg_browser(&mut self, port: u16) -> Result<(), String> {
        self.bg_browser = None;
        let worker = browser::BgBrowserWorker::start(port, &self.cfg.language)?;
        let name = worker.browser_name;
        self.cfg.profile = CaptionProfile::MockTest;
        self.cfg.enabled = true;
        self.paused = false;
        self.status = format!("Menjalankan {name} di latar belakang…");
        self.bg_browser = Some(worker);
        Ok(())
    }

    pub fn stop_bg_browser(&mut self) {
        self.bg_browser = None;
        if self.cfg.profile == CaptionProfile::MockTest && self.cfg.enabled {
            self.status = "Browser latar belakang dihentikan".into();
        }
    }

    pub fn tick(&mut self, now: Instant) {
        self.tick_direct_mic();
        if self.cfg.auto_clear_secs > 0.0
            && self.pinned_text.is_none()
            && self.active_event.is_some()
            && now.duration_since(self.last_event_at).as_secs_f32() >= self.cfg.auto_clear_secs
        {
            self.active_event = None;
            self.last_final_text.clear();
        }
        if !self.cfg.enabled || self.paused {
            self.ws_worker = None;
            self.whisper_worker = None;
            self.bg_browser = None;
            self.local_utterance.clear();
            self.failover.reset();
            return;
        }
        match self.cfg.profile {
            CaptionProfile::MockTest => {
                self.ws_worker = None;
                self.whisper_worker = None;
                self.local_utterance.clear();
                self.failover.reset();
                // Keep hidden browser worker healthy and restart if language changes.
                let restart_port = if let Some(w) = self.bg_browser.as_mut() {
                    if !w.is_running() {
                        self.bg_browser = None;
                        self.status = "Browser latar belakang berhenti".into();
                        None
                    } else if w.lang != browser::normalize_speech_lang(&self.cfg.language) {
                        Some(w.port)
                    } else {
                        None
                    }
                } else {
                    None
                };
                if let Some(port) = restart_port {
                    let _ = self.start_bg_browser(port);
                }
            }
            CaptionProfile::CloudFirst => {
                self.bg_browser = None;
                let url = self.cfg.cloud_ws_url.trim().to_owned();
                if url.is_empty() {
                    self.ws_worker = None;
                    self.failover.force_local(self.local_status.ready());
                    if self.local_status.ready() {
                        self.tick_local_whisper();
                    } else {
                        self.whisper_worker = None;
                        self.status = "Set Cloud WS URL or install local Whisper".into();
                    }
                    return;
                }
                let need_start = self.ws_worker.as_ref().is_none_or(|w| {
                    !w.matches(
                        &url,
                        &self.cfg.cloud_api_key,
                        &self.cfg.language,
                        &self.cfg.hotwords,
                    )
                });
                if need_start {
                    self.ws_worker = Some(CloudWsWorker::start(
                        &url,
                        &self.cfg.cloud_api_key,
                        &self.cfg.language,
                        &self.cfg.hotwords,
                    ));
                }
                // Drain 16 kHz mono audio chunks (100 ms max per tick).
                let chunk = self.bus.drain_chunk(1600);
                if !chunk.is_empty() {
                    if self.failover.active == failover::ActiveEngine::Local {
                        self.push_local_samples(&chunk);
                    }
                    if let Some(w) = &self.ws_worker {
                        w.send_pcm(chunk);
                    }
                }
                let updates = self
                    .ws_worker
                    .as_ref()
                    .map(CloudWsWorker::poll)
                    .unwrap_or_default();
                let local_ready = self.local_status.ready();
                for upd in updates {
                    match upd {
                        SttUpdate::Status(msg) => {
                            if msg.starts_with("Connected") {
                                self.failover.on_cloud_healthy(now);
                            } else if msg.contains("offline")
                                || msg.contains("error")
                                || msg.contains("disconnected")
                                || msg.contains("closed")
                            {
                                self.failover.on_cloud_error(local_ready);
                            }
                            self.status = if self.failover.active == failover::ActiveEngine::Local {
                                format!("Failover → Local · {msg}")
                            } else {
                                msg
                            };
                        }
                        SttUpdate::Transcript {
                            kind,
                            text,
                            confidence,
                        } => {
                            self.failover.on_cloud_healthy(now);
                            self.apply_transcript(kind, text, confidence);
                        }
                    }
                }
                if self.failover.active == failover::ActiveEngine::Local && local_ready {
                    self.poll_whisper_worker();
                } else {
                    self.whisper_worker = None;
                }
            }
            CaptionProfile::LocalOnly => {
                self.ws_worker = None;
                self.bg_browser = None;
                let ready = self.local_status.ready();
                self.failover.force_local(ready);
                if ready {
                    self.tick_local_whisper();
                } else {
                    self.whisper_worker = None;
                    self.status = self.local_status.summary();
                }
            }
        }
    }

    fn apply_transcript(&mut self, kind: CaptionKind, text: String, confidence: f32) {
        if kind == CaptionKind::Final && text == self.last_final_text {
            return;
        }
        if kind == CaptionKind::Final {
            self.last_final_text = text.clone();
        }
        self.push_event(kind, text, confidence);
    }

    fn ensure_whisper_worker(&mut self) {
        let (Some(bin), Some(model)) = (&self.local_status.binary, &self.local_status.model) else {
            self.whisper_worker = None;
            return;
        };
        let need_start = self.whisper_worker.as_ref().is_none_or(|w| {
            w.language != self.cfg.language.trim() || w.model != *model || w.bin != *bin
        });
        if need_start {
            self.whisper_worker = Some(WhisperWorker::start(
                bin.clone(),
                model.clone(),
                &self.cfg.language,
            ));
        }
    }

    fn push_local_samples(&mut self, chunk: &[i16]) {
        // Adaptive chunk size at 16 kHz mono: ~1.2 s for tiny, ~2.0 s for heavier Pro models
        // so whisper-cli doesn't pile up behind real time and drop audio chunks.
        let is_tiny = self
            .local_status
            .model
            .as_ref()
            .and_then(|p| p.file_name())
            .and_then(|n| n.to_str())
            .is_some_and(|n| n.to_ascii_lowercase().contains("tiny"));
        let min_samples = if is_tiny { 19_200 } else { 32_000 };
        self.local_utterance.extend_from_slice(chunk);
        if self.local_utterance.len() >= min_samples {
            self.ensure_whisper_worker();
            if let Some(w) = &self.whisper_worker {
                let utt = std::mem::take(&mut self.local_utterance);
                w.send_utterance(utt);
            } else {
                self.local_utterance.clear();
            }
        }
    }

    fn poll_whisper_worker(&mut self) {
        self.ensure_whisper_worker();
        let updates = self
            .whisper_worker
            .as_ref()
            .map(WhisperWorker::poll)
            .unwrap_or_default();
        for upd in updates {
            match upd {
                SttUpdate::Status(msg) => self.status = msg,
                SttUpdate::Transcript {
                    kind,
                    text,
                    confidence,
                } => self.apply_transcript(kind, text, confidence),
            }
        }
    }

    fn tick_local_whisper(&mut self) {
        let chunk = self.bus.drain_chunk(1600);
        if !chunk.is_empty() {
            self.push_local_samples(&chunk);
        }
        self.poll_whisper_worker();
    }

    pub fn rescan_local(&mut self) {
        self.local_status = local::detect_local_readiness_for(&self.cfg.model_filename);
        self.model_choice = model_index_for_path(self.local_status.model.as_deref());
        self.whisper_worker = None;
        if self.cfg.enabled && !self.paused && self.cfg.profile == CaptionProfile::LocalOnly {
            self.status = self.local_status.summary();
        }
    }

    pub fn select_local_model(&mut self, choice_idx: usize, path: PathBuf) {
        let filename = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("model.bin")
            .to_owned();
        self.model_choice = choice_idx;
        self.cfg.model_filename = filename.clone();
        self.local_status.model = Some(path);
        self.whisper_worker = None;
        self.status = format!("Local Whisper ready ({filename})");
    }

    pub fn start_model_download(&mut self) {
        if self
            .model_dl
            .as_ref()
            .is_some_and(|dl| !dl.done.load(std::sync::atomic::Ordering::Relaxed))
        {
            return;
        }
        let spec = local::WHISPER_MODELS
            .get(self.model_choice)
            .unwrap_or(&local::WHISPER_MODELS[1]);
        self.model_dl = Some(local::ModelDownload::start(spec));
    }

    pub fn export_srt(&mut self) -> Result<PathBuf, String> {
        let path = crate::media::storage_folder()
            .join("captions")
            .join("session.srt");
        export::write_srt(&path, &self.session_log)?;
        self.last_export = path.display().to_string();
        Ok(path)
    }

    pub fn export_vtt(&mut self) -> Result<PathBuf, String> {
        let path = crate::media::storage_folder()
            .join("captions")
            .join("session.vtt");
        export::write_vtt(&path, &self.session_log)?;
        self.last_export = path.display().to_string();
        Ok(path)
    }

    pub fn to_status_json(&self) -> serde_json::Value {
        serde_json::json!({
            "enabled": self.cfg.enabled,
            "paused": self.paused,
            "profile": self.cfg.profile.code(),
            "language": self.cfg.language,
            "target": format!("{:?}", self.cfg.target),
            "delay_offset_ms": self.cfg.delay_offset_ms,
            "speech_active": self.bus.speech_active,
            "active_text": self.active_display_text().map(|(t, _)| t).unwrap_or(""),
            "pinned": self.pinned_text.is_some(),
            "active_engine": self.failover.active.label(),
            "local_ready": self.local_status.ready(),
            "log_count": self.session_log.len(),
        })
    }
}

pub fn apply_corrections(text: &str, dict: &str) -> String {
    if dict.trim().is_empty() {
        return text.to_owned();
    }
    let pairs: Vec<(String, String)> = dict
        .split(',')
        .filter_map(|entry| {
            let (wrong, right) = entry.split_once('=')?;
            let w = wrong.trim().to_ascii_lowercase();
            let r = right.trim().to_owned();
            (!w.is_empty() && !r.is_empty()).then_some((w, r))
        })
        .collect();
    if pairs.is_empty() {
        return text.to_owned();
    }
    text.split_whitespace()
        .map(|word| {
            let lower = word.to_ascii_lowercase();
            for (wrong, right) in &pairs {
                if lower == *wrong {
                    return right.clone();
                }
            }
            word.to_owned()
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn model_index_for_path(path: Option<&std::path::Path>) -> usize {
    let Some(name) = path.and_then(|p| p.file_name()).and_then(|n| n.to_str()) else {
        return 0;
    };
    local::WHISPER_MODELS
        .iter()
        .position(|spec| spec.filename.eq_ignore_ascii_case(name))
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn correction_dict_replaces_case_insensitively() {
        let out = apply_corrections("cekot bareng riski ya", "cekot=checkout, riski=Rizky");
        assert_eq!(out, "checkout bareng Rizky ya");
    }

    #[test]
    fn final_caption_appends_to_session_log_and_pin_overrides() {
        let mut st = CaptionState::default();
        st.set_enabled(true);
        st.push_event(CaptionKind::Interim, "Halo", 0.7);
        assert_eq!(st.session_log.len(), 0);
        assert_eq!(st.active_display_text().map(|(t, _)| t), Some("Halo"));

        st.push_event(CaptionKind::Final, "Halo semuanya", 0.96);
        assert_eq!(st.session_log.len(), 1);
        assert_eq!(
            st.active_display_text().map(|(t, is_final)| (t, is_final)),
            Some(("Halo semuanya", true))
        );

        st.pin_manual_text("Pengumuman Penting");
        assert_eq!(
            st.active_display_text().map(|(t, _)| t),
            Some("Pengumuman Penting")
        );
        st.clear_active();
        assert_eq!(st.active_display_text(), None);
    }

    #[test]
    fn auto_clear_allows_repeated_phrase_next() {
        let mut st = CaptionState::default();
        st.set_enabled(true);
        st.apply_transcript(CaptionKind::Final, "Halo".into(), 0.95);
        assert_eq!(st.active_display_text().map(|(t, _)| t), Some("Halo"));

        // Duplicate while still active is ignored.
        st.apply_transcript(CaptionKind::Final, "Halo".into(), 0.95);
        assert_eq!(st.session_log.len(), 1);

        // After clear_active(), the same phrase must be accepted again.
        st.clear_active();
        st.apply_transcript(CaptionKind::Final, "Halo".into(), 0.95);
        assert_eq!(st.active_display_text().map(|(t, _)| t), Some("Halo"));
        assert_eq!(st.session_log.len(), 2);

        // Simulate auto-clear timeout.
        st.cfg.auto_clear_secs = 0.01;
        st.tick(st.last_event_at + std::time::Duration::from_secs(1));
        assert_eq!(st.active_display_text(), None);
        st.apply_transcript(CaptionKind::Final, "Halo".into(), 0.95);
        assert_eq!(st.active_display_text().map(|(t, _)| t), Some("Halo"));
        assert_eq!(st.session_log.len(), 3);
    }
}
