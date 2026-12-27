//! SRT and WebVTT exporter for finalized Live Caption session logs.
use super::CaptionEntry;
use std::path::Path;

fn format_ts_srt(ms: u64) -> String {
    let h = ms / 3_600_000;
    let m = (ms % 3_600_000) / 60_000;
    let s = (ms % 60_000) / 1000;
    let rem = ms % 1000;
    format!("{h:02}:{m:02}:{s:02},{rem:03}")
}

fn format_ts_vtt(ms: u64) -> String {
    let h = ms / 3_600_000;
    let m = (ms % 3_600_000) / 60_000;
    let s = (ms % 60_000) / 1000;
    let rem = ms % 1000;
    format!("{h:02}:{m:02}:{s:02}.{rem:03}")
}

pub fn render_srt(entries: &[CaptionEntry]) -> String {
    let mut out = String::new();
    for (idx, e) in entries.iter().enumerate() {
        let start = e.start_ms;
        let end = e.end_ms.max(start + 1500);
        out.push_str(&format!(
            "{}\n{} --> {}\n{}\n\n",
            idx + 1,
            format_ts_srt(start),
            format_ts_srt(end),
            e.text.trim()
        ));
    }
    out
}

pub fn render_vtt(entries: &[CaptionEntry]) -> String {
    let mut out = String::from("WEBVTT\n\n");
    for e in entries {
        let start = e.start_ms;
        let end = e.end_ms.max(start + 1500);
        out.push_str(&format!(
            "{} --> {}\n{}\n\n",
            format_ts_vtt(start),
            format_ts_vtt(end),
            e.text.trim()
        ));
    }
    out
}

pub fn write_srt(path: &Path, entries: &[CaptionEntry]) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    std::fs::write(path, render_srt(entries)).map_err(|e| format!("Write SRT failed: {e}"))
}

pub fn write_vtt(path: &Path, entries: &[CaptionEntry]) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    std::fs::write(path, render_vtt(entries)).map_err(|e| format!("Write VTT failed: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_valid_srt_and_vtt() {
        let entries = vec![CaptionEntry {
            utterance_id: 1,
            start_ms: 1_250,
            end_ms: 4_500,
            text: "Selamat datang di LiveMix".into(),
            lang: "id".into(),
        }];
        let srt = render_srt(&entries);
        assert!(srt.contains("00:00:01,250 --> 00:00:04,500"));
        assert!(srt.contains("Selamat datang di LiveMix"));

        let vtt = render_vtt(&entries);
        assert!(vtt.starts_with("WEBVTT"));
        assert!(vtt.contains("00:00:01.250 --> 00:00:04.500"));
    }
}
