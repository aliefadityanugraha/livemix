//! Cloud WebSocket STT streaming adapter (Phase 2).
//! Sends 16 kHz mono PCM16 LE frames on a dedicated background thread using `tungstenite`,
//! parses interim/final JSON transcripts (Deepgram-compatible or simple `{kind, text}`),
//! and never blocks the UI, audio, or render threads.
use super::CaptionKind;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, SyncSender, TryRecvError};
use std::sync::Arc;
use std::time::{Duration, Instant};

#[derive(Clone, Debug)]
pub enum SttUpdate {
    Status(String),
    Transcript {
        kind: CaptionKind,
        text: String,
        confidence: f32,
    },
}

pub struct CloudWsWorker {
    pub url: String,
    pub api_key: String,
    pub language: String,
    pub hotwords: String,
    stop: Arc<AtomicBool>,
    audio_tx: SyncSender<Vec<i16>>,
    update_rx: Receiver<SttUpdate>,
}

impl CloudWsWorker {
    pub fn start(url: &str, api_key: &str, language: &str, hotwords: &str) -> Self {
        let stop = Arc::new(AtomicBool::new(false));
        // Bounded queue (~2 s of 100 ms chunks): drops audio instead of blocking the engine.
        let (audio_tx, audio_rx) = mpsc::sync_channel::<Vec<i16>>(20);
        let (update_tx, update_rx) = mpsc::channel::<SttUpdate>();

        let full_url = build_ws_url(url, language, hotwords);
        let auth_key = api_key.trim().to_owned();
        let stop_bg = stop.clone();

        std::thread::spawn(move || {
            run_ws_loop(&full_url, &auth_key, stop_bg, audio_rx, update_tx);
        });

        Self {
            url: url.trim().to_owned(),
            api_key: api_key.trim().to_owned(),
            language: language.trim().to_owned(),
            hotwords: hotwords.trim().to_owned(),
            stop,
            audio_tx,
            update_rx,
        }
    }

    pub fn send_pcm(&self, samples: Vec<i16>) {
        if samples.is_empty() {
            return;
        }
        let _ = self.audio_tx.try_send(samples);
    }

    pub fn poll(&self) -> Vec<SttUpdate> {
        let mut out = Vec::new();
        while let Ok(u) = self.update_rx.try_recv() {
            out.push(u);
        }
        out
    }

    pub fn matches(&self, url: &str, api_key: &str, language: &str, hotwords: &str) -> bool {
        self.url == url.trim()
            && self.api_key == api_key.trim()
            && self.language == language.trim()
            && self.hotwords == hotwords.trim()
    }
}

impl Drop for CloudWsWorker {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

pub fn build_ws_url(base: &str, language: &str, hotwords: &str) -> String {
    let base = base.trim();
    if base.is_empty() {
        return String::new();
    }
    let mut params = Vec::new();
    let lower = base.to_ascii_lowercase();
    if !lower.contains("language=") && !language.trim().is_empty() {
        params.push(format!("language={}", language.trim()));
    }
    if !lower.contains("encoding=") {
        params.push("encoding=linear16".to_owned());
    }
    if !lower.contains("sample_rate=") {
        params.push("sample_rate=16000".to_owned());
    }
    if !lower.contains("channels=") {
        params.push("channels=1".to_owned());
    }
    if !lower.contains("keywords=") && !hotwords.trim().is_empty() {
        let kw = hotwords
            .split(',')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join(",");
        if !kw.is_empty() {
            params.push(format!("keywords={kw}"));
        }
    }
    if params.is_empty() {
        base.to_owned()
    } else if base.contains('?') {
        format!("{base}&{}", params.join("&"))
    } else {
        format!("{base}?{}", params.join("&"))
    }
}

/// Parses common streaming STT JSON payloads into `(CaptionKind, text, confidence)`.
pub fn parse_stt_json(raw: &str) -> Option<(CaptionKind, String, f32)> {
    let v: serde_json::Value = serde_json::from_str(raw.trim()).ok()?;

    // 1. Deepgram-style schema: { is_final: bool, channel: { alternatives: [{ transcript, confidence }] } }
    if let Some(alt) = v
        .get("channel")
        .and_then(|c| c.get("alternatives"))
        .and_then(|a| a.as_array())
        .and_then(|arr| arr.first())
    {
        let text = alt
            .get("transcript")
            .and_then(|t| t.as_str())
            .unwrap_or("")
            .trim();
        if text.is_empty() {
            return None;
        }
        let is_final = v.get("is_final").and_then(|b| b.as_bool()).unwrap_or(false);
        let conf = alt
            .get("confidence")
            .and_then(|c| c.as_f64())
            .unwrap_or(0.0) as f32;
        return Some((
            if is_final {
                CaptionKind::Final
            } else {
                CaptionKind::Interim
            },
            text.to_owned(),
            conf,
        ));
    }

    // 2. Simple schema: { kind: "interim"|"final", text: "...", confidence?: f32 }
    if let Some(text) = v.get("text").and_then(|t| t.as_str()).map(str::trim) {
        if text.is_empty() {
            return None;
        }
        let kind = match v.get("kind").and_then(|k| k.as_str()) {
            Some(k) if k.eq_ignore_ascii_case("final") => CaptionKind::Final,
            Some(_) => CaptionKind::Interim,
            None => {
                if v.get("is_final").and_then(|b| b.as_bool()).unwrap_or(false) {
                    CaptionKind::Final
                } else {
                    CaptionKind::Interim
                }
            }
        };
        let conf = v.get("confidence").and_then(|c| c.as_f64()).unwrap_or(0.9) as f32;
        return Some((kind, text.to_owned(), conf));
    }

    None
}

fn run_ws_loop(
    url: &str,
    api_key: &str,
    stop: Arc<AtomicBool>,
    audio_rx: Receiver<Vec<i16>>,
    update_tx: mpsc::Sender<SttUpdate>,
) {
    use tungstenite::client::IntoClientRequest;
    let mut backoff_ms = 1000u64;
    while !stop.load(Ordering::Relaxed) {
        let _ = update_tx.send(SttUpdate::Status("Connecting (Cloud WS)…".into()));
        let conn = (|| {
            let mut req = url.into_client_request()?;
            if !api_key.is_empty() {
                let header_val = if api_key.contains(' ') {
                    api_key.to_owned()
                } else {
                    format!("Token {api_key}")
                };
                if let Ok(val) = header_val.parse() {
                    req.headers_mut().insert("Authorization", val);
                }
            }
            tungstenite::connect(req)
        })();
        let (mut socket, _) = match conn {
            Ok(pair) => {
                backoff_ms = 1000;
                let _ = update_tx.send(SttUpdate::Status("Connected (Cloud WS)".into()));
                pair
            }
            Err(err) => {
                let _ = update_tx.send(SttUpdate::Status(format!(
                    "Cloud WS offline ({err}) — retrying…"
                )));
                sleep_interruptible(&stop, backoff_ms);
                backoff_ms = (backoff_ms * 2).min(10_000);
                continue;
            }
        };

        // Switch underlying TCP stream to non-blocking so we can duplex send/recv cleanly
        // on both ws:// (Plain) and wss:// (Rustls) connections.
        match socket.get_mut() {
            tungstenite::stream::MaybeTlsStream::Plain(tcp) => {
                let _ = tcp.set_nonblocking(true);
            }
            tungstenite::stream::MaybeTlsStream::Rustls(tls) => {
                let _ = tls.get_mut().set_nonblocking(true);
            }
            _ => {}
        }

        'ws: while !stop.load(Ordering::Relaxed) {
            // Send queued PCM16 LE audio chunks.
            let mut sent_any = false;
            loop {
                match audio_rx.try_recv() {
                    Ok(samples) => {
                        let mut bytes = Vec::with_capacity(samples.len() * 2);
                        for s in samples {
                            bytes.extend_from_slice(&s.to_le_bytes());
                        }
                        match socket.send(tungstenite::Message::Binary(bytes.into())) {
                            Ok(()) => {
                                sent_any = true;
                            }
                            Err(tungstenite::Error::Io(ref e))
                                if e.kind() == std::io::ErrorKind::WouldBlock =>
                            {
                                break;
                            }
                            Err(_) => {
                                let _ = update_tx.send(SttUpdate::Status(
                                    "Cloud WS disconnected — retrying…".into(),
                                ));
                                break 'ws;
                            }
                        }
                    }
                    Err(TryRecvError::Empty) => break,
                    Err(TryRecvError::Disconnected) => return,
                }
            }

            // Read any incoming transcript messages.
            match socket.read() {
                Ok(tungstenite::Message::Text(txt)) => {
                    if let Some((kind, text, confidence)) = parse_stt_json(&txt) {
                        let _ = update_tx.send(SttUpdate::Transcript {
                            kind,
                            text,
                            confidence,
                        });
                    }
                }
                Ok(tungstenite::Message::Close(_)) => {
                    let _ = update_tx.send(SttUpdate::Status("Cloud WS closed — retrying…".into()));
                    break 'ws;
                }
                Err(tungstenite::Error::Io(ref e))
                    if e.kind() == std::io::ErrorKind::WouldBlock => {}
                Err(err) => {
                    let _ = update_tx.send(SttUpdate::Status(format!(
                        "Cloud WS error ({err}) — retrying…"
                    )));
                    break 'ws;
                }
                _ => {}
            }

            if !sent_any {
                std::thread::sleep(Duration::from_millis(15));
            }
        }
        let _ = socket.close(None);
        if !stop.load(Ordering::Relaxed) {
            sleep_interruptible(&stop, backoff_ms);
            backoff_ms = (backoff_ms * 2).min(10_000);
        }
    }
}

fn sleep_interruptible(stop: &AtomicBool, total_ms: u64) {
    let start = Instant::now();
    let target = Duration::from_millis(total_ms);
    while !stop.load(Ordering::Relaxed) && start.elapsed() < target {
        std::thread::sleep(Duration::from_millis(50));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_ws_url_with_defaults_and_hotwords() {
        let u = build_ws_url("ws://127.0.0.1:9000/stt", "id", "LiveMix, NDI");
        assert!(u.contains("language=id"));
        assert!(u.contains("encoding=linear16"));
        assert!(u.contains("sample_rate=16000"));
        assert!(u.contains("channels=1"));
        assert!(u.contains("keywords=LiveMix,NDI"));
    }

    #[test]
    fn parses_deepgram_and_simple_schemas() {
        let dg = r#"{"is_final":true,"channel":{"alternatives":[{"transcript":"Halo Indonesia","confidence":0.97}]}}"#;
        let (k, t, c) = parse_stt_json(dg).unwrap();
        assert_eq!(k, CaptionKind::Final);
        assert_eq!(t, "Halo Indonesia");
        assert!((c - 0.97).abs() < 1e-4);

        let simple = r#"{"kind":"interim","text":"Tes satu dua"}"#;
        let (k2, t2, _) = parse_stt_json(simple).unwrap();
        assert_eq!(k2, CaptionKind::Interim);
        assert_eq!(t2, "Tes satu dua");
    }
}
