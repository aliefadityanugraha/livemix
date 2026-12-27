//! Linux DeckLink stub module (compiles cleanly without the Blackmagic SDK).
use crate::media;
use std::sync::Arc;

pub const CONNECTIONS: [(&str, u32); 7] = [
    ("Auto", 0),
    ("SDI", 1),
    ("HDMI", 2),
    ("Optical SDI", 3),
    ("Component", 4),
    ("Composite", 5),
    ("S-Video", 6),
];

pub fn connection_name(value: u32) -> &'static str {
    CONNECTIONS
        .iter()
        .find(|(_, v)| *v == value)
        .map_or("Auto", |(name, _)| name)
}

pub fn device_index(link: &str) -> Option<usize> {
    link.strip_prefix("decklink:")
        .and_then(|rest| rest.parse().ok())
}

#[derive(Clone, Debug)]
pub struct Device {
    pub index: usize,
    pub name: String,
    pub capture: bool,
    pub playback: bool,
}

pub fn devices_cached() -> Vec<Device> {
    Vec::new()
}

pub fn refresh_devices() -> Vec<Device> {
    Vec::new()
}

#[derive(Clone, Debug)]
pub struct Mode {
    pub mode: u32,
}

impl Mode {
    pub fn label(&self) -> String {
        String::new()
    }
}

pub fn display_modes(_index: usize, _playback: bool) -> Vec<Mode> {
    Vec::new()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CaptureConfig {
    pub device: usize,
    pub port: u32,
    pub mode: u32,
    pub audio_channels: u8,
}

pub fn run_capture(shared: Arc<media::Shared>, _config: CaptureConfig) {
    shared.set_status("DeckLink capture is not yet available on Linux");
}

#[derive(Clone, Copy, PartialEq)]
pub struct OutputConfig {
    pub target_size: (u32, u32),
    pub target_fps: f32,
    pub device: usize,
    pub key_fill: bool,
    pub ten_bit: bool,
    pub audio_channels: u8,
    pub port: u32,
    pub mode: u32,
    pub size: (u32, u32),
    pub fps: f32,
    pub interlaced: bool,
}

#[derive(Clone)]
pub struct OutputSink;

impl OutputSink {
    pub fn start(_config: OutputConfig) -> Self {
        Self
    }

    pub fn submit(&self, _pixels: Arc<Vec<u8>>, _w: usize, _h: usize, _audio: Arc<[i16]>) {}

    pub fn stop(&self) {}

    pub fn error(&self) -> Option<String> {
        Some("DeckLink output is not yet available on Linux".into())
    }

    pub fn frames(&self) -> u64 {
        0
    }

    pub fn finished(&self) -> bool {
        true
    }
}
