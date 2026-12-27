//! Built-in Live Data Sources (JSON / CSV / local HTTP), Event Countdown Timer,
//! and quick Scoreboard — bound directly to Title / GT Title input fields.
use std::collections::BTreeMap;
use std::sync::mpsc::{self, Receiver};
use std::time::Instant;

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct EventTimer {
    pub label: String,
    pub duration_secs: f64,
    pub remaining_secs: f64,
    pub count_up: bool,
    pub running: bool,
    pub target_input_id: Option<u32>,
    pub target_field: String,
    #[serde(skip)]
    last_tick: Option<Instant>,
}

impl Default for EventTimer {
    fn default() -> Self {
        Self {
            label: "Event Timer".into(),
            duration_secs: 300.0,
            remaining_secs: 300.0,
            count_up: false,
            running: false,
            target_input_id: None,
            target_field: "Title".into(),
            last_tick: None,
        }
    }
}

impl EventTimer {
    pub fn start(&mut self, now: Instant) {
        self.running = true;
        self.last_tick = Some(now);
    }

    pub fn pause(&mut self) {
        self.running = false;
        self.last_tick = None;
    }

    pub fn reset(&mut self) {
        self.running = false;
        self.last_tick = None;
        self.remaining_secs = if self.count_up {
            0.0
        } else {
            self.duration_secs.max(0.0)
        };
    }

    pub fn set_duration(&mut self, secs: f64) {
        self.duration_secs = secs.max(0.0);
        if !self.count_up {
            self.remaining_secs = self.duration_secs;
        }
    }

    pub fn adjust(&mut self, delta: f64) {
        self.remaining_secs = (self.remaining_secs + delta).max(0.0);
    }

    pub fn tick(&mut self, now: Instant) -> bool {
        if !self.running {
            self.last_tick = None;
            return false;
        }
        let dt = self
            .last_tick
            .map_or(0.0, |prev| now.duration_since(prev).as_secs_f64())
            .clamp(0.0, 1.0);
        self.last_tick = Some(now);
        if dt <= 0.0 {
            return false;
        }
        if self.count_up {
            self.remaining_secs += dt;
        } else {
            self.remaining_secs = (self.remaining_secs - dt).max(0.0);
            if self.remaining_secs <= 0.0 {
                self.running = false;
                self.last_tick = None;
            }
        }
        true
    }

    pub fn finished(&self) -> bool {
        !self.count_up && self.remaining_secs <= 0.0
    }

    pub fn formatted(&self) -> String {
        let total = self.remaining_secs.ceil().max(0.0) as u64;
        let h = total / 3600;
        let m = (total % 3600) / 60;
        let s = total % 60;
        if h > 0 {
            format!("{h:02}:{m:02}:{s:02}")
        } else {
            format!("{m:02}:{s:02}")
        }
    }
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct Scoreboard {
    pub home_name: String,
    pub away_name: String,
    pub home_score: i32,
    pub away_score: i32,
    pub period: String,
    pub target_input_id: Option<u32>,
}

impl Default for Scoreboard {
    fn default() -> Self {
        Self {
            home_name: "HOME".into(),
            away_name: "AWAY".into(),
            home_score: 0,
            away_score: 0,
            period: "1ST".into(),
            target_input_id: None,
        }
    }
}

impl Scoreboard {
    pub fn reset_scores(&mut self) {
        self.home_score = 0;
        self.away_score = 0;
    }

    pub fn summary(&self) -> String {
        format!(
            "{} {} - {} {}",
            self.home_name, self.home_score, self.away_score, self.away_name
        )
    }
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct DataSource {
    pub name: String,
    pub location: String,
    pub interval_secs: u32,
    pub enabled: bool,
    pub target_input_id: Option<u32>,
    #[serde(default)]
    pub key_map: Vec<(String, String)>,
    #[serde(skip)]
    pub values: BTreeMap<String, String>,
    #[serde(skip)]
    pub status: String,
    #[serde(skip)]
    last_poll: Option<Instant>,
}

impl DataSource {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            location: String::new(),
            interval_secs: 5,
            enabled: true,
            target_input_id: None,
            key_map: Vec::new(),
            values: BTreeMap::new(),
            status: "Idle".into(),
            last_poll: None,
        }
    }

    pub fn should_poll(&self, now: Instant) -> bool {
        if !self.enabled || self.location.trim().is_empty() {
            return false;
        }
        let gap = std::time::Duration::from_secs(u64::from(self.interval_secs.max(1)));
        self.last_poll
            .is_none_or(|prev| now.duration_since(prev) >= gap)
    }

    pub fn mark_polled(&mut self, now: Instant) {
        self.last_poll = Some(now);
    }
}

#[derive(Default)]
pub struct LiveDataState {
    pub timer: EventTimer,
    pub scoreboard: Scoreboard,
    pub sources: Vec<DataSource>,
    pub dialog_open: bool,
    pub tab: u8,
    pending_rx: Option<(usize, Receiver<Result<BTreeMap<String, String>, String>>)>,
}

impl LiveDataState {
    pub fn poll_source(&mut self, idx: usize, now: Instant) {
        let Some(src) = self.sources.get_mut(idx) else {
            return;
        };
        let loc = src.location.trim().to_owned();
        if loc.is_empty() {
            src.status = "No file or URL".into();
            return;
        }
        src.mark_polled(now);
        src.status = "Refreshing…".into();
        let (tx, rx) = mpsc::channel();
        self.pending_rx = Some((idx, rx));
        std::thread::spawn(move || {
            let result = fetch_data_source(&loc);
            let _ = tx.send(result);
        });
    }

    pub fn tick(&mut self, now: Instant) -> (bool, Option<(usize, BTreeMap<String, String>)>) {
        let timer_changed = self.timer.tick(now);
        let mut finished = None;
        if let Some((idx, rx)) = &self.pending_rx {
            match rx.try_recv() {
                Ok(result) => {
                    let idx = *idx;
                    self.pending_rx = None;
                    if let Some(src) = self.sources.get_mut(idx) {
                        match result {
                            Ok(values) => {
                                src.status = format!("OK ({} fields)", values.len());
                                src.values = values.clone();
                                finished = Some((idx, values));
                            }
                            Err(err) => {
                                src.status = format!("Error: {err}");
                            }
                        }
                    }
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    let idx = *idx;
                    self.pending_rx = None;
                    if let Some(src) = self.sources.get_mut(idx) {
                        src.status = "Fetch interrupted".into();
                    }
                }
                Err(mpsc::TryRecvError::Empty) => {}
            }
        }
        if self.pending_rx.is_none() {
            if let Some(idx) = self.sources.iter().position(|s| s.should_poll(now)) {
                self.poll_source(idx, now);
            }
        }
        (timer_changed, finished)
    }
}

/// Fetches a JSON or CSV file/HTTP URL and flattens key/value pairs into strings.
pub fn fetch_data_source(location: &str) -> Result<BTreeMap<String, String>, String> {
    let bytes = if location.starts_with("http://") || location.starts_with("https://") {
        let agent = ureq::Agent::config_builder()
            .timeout_global(Some(std::time::Duration::from_secs(5)))
            .build()
            .new_agent();
        let mut resp = agent
            .get(location)
            .call()
            .map_err(|e| format!("HTTP error: {e}"))?;
        resp.body_mut()
            .read_to_vec()
            .map_err(|e| format!("Read error: {e}"))?
    } else {
        std::fs::read(location).map_err(|e| format!("File error: {e}"))?
    };
    parse_data_bytes(&bytes)
}

/// Parses JSON (object or array of objects) or simple CSV (header + first data row).
pub fn parse_data_bytes(bytes: &[u8]) -> Result<BTreeMap<String, String>, String> {
    let text = std::str::from_utf8(bytes)
        .map_err(|_| "Invalid UTF-8 data".to_owned())?
        .trim_start_matches('\u{feff}')
        .trim();
    if text.is_empty() {
        return Err("Empty data".into());
    }
    if text.starts_with('{') || text.starts_with('[') {
        let val: serde_json::Value =
            serde_json::from_str(text).map_err(|e| format!("Invalid JSON: {e}"))?;
        let mut map = BTreeMap::new();
        let root = match &val {
            serde_json::Value::Array(arr) => arr.first().unwrap_or(&val),
            other => other,
        };
        flatten_json("", root, &mut map);
        return Ok(map);
    }
    parse_csv_first_row(text)
}

fn flatten_json(prefix: &str, value: &serde_json::Value, out: &mut BTreeMap<String, String>) {
    match value {
        serde_json::Value::Object(obj) => {
            for (k, v) in obj {
                let key = if prefix.is_empty() {
                    k.clone()
                } else {
                    format!("{prefix}.{k}")
                };
                flatten_json(&key, v, out);
            }
        }
        serde_json::Value::String(s) => {
            if !prefix.is_empty() {
                out.insert(prefix.to_owned(), s.clone());
            }
        }
        serde_json::Value::Number(n) => {
            if !prefix.is_empty() {
                out.insert(prefix.to_owned(), n.to_string());
            }
        }
        serde_json::Value::Bool(b) => {
            if !prefix.is_empty() {
                out.insert(prefix.to_owned(), b.to_string());
            }
        }
        serde_json::Value::Array(arr) => {
            if let Some(first) = arr.first() {
                flatten_json(prefix, first, out);
            }
        }
        serde_json::Value::Null => {}
    }
}

fn parse_csv_first_row(text: &str) -> Result<BTreeMap<String, String>, String> {
    let mut lines = text.lines().filter(|l| !l.trim().is_empty());
    let header_line = lines.next().ok_or("CSV missing header row")?;
    let data_line = lines.next().ok_or("CSV missing data row")?;
    let headers = split_csv_line(header_line);
    let vals = split_csv_line(data_line);
    let mut map = BTreeMap::new();
    for (k, v) in headers.into_iter().zip(vals.into_iter()) {
        let key = k.trim().to_owned();
        if !key.is_empty() {
            map.insert(key, v.trim().to_owned());
        }
    }
    Ok(map)
}

fn split_csv_line(line: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut in_quotes = false;
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '"' => {
                if in_quotes && chars.peek() == Some(&'"') {
                    chars.next();
                    cur.push('"');
                } else {
                    in_quotes = !in_quotes;
                }
            }
            ',' if !in_quotes => {
                out.push(std::mem::take(&mut cur));
            }
            _ => cur.push(c),
        }
    }
    out.push(cur);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_json_object_and_nested_keys() {
        let data = br#"{"home":{"name":"Lions","score":3},"period":"Q2"}"#;
        let map = parse_data_bytes(data).unwrap();
        assert_eq!(map.get("home.name").map(String::as_str), Some("Lions"));
        assert_eq!(map.get("home.score").map(String::as_str), Some("3"));
        assert_eq!(map.get("period").map(String::as_str), Some("Q2"));
    }

    #[test]
    fn parses_csv_with_quotes() {
        let data = b"Title,Subtitle\n\"Main Event\",\"Live, Now\"\n";
        let map = parse_data_bytes(data).unwrap();
        assert_eq!(map.get("Title").map(String::as_str), Some("Main Event"));
        assert_eq!(map.get("Subtitle").map(String::as_str), Some("Live, Now"));
    }

    #[test]
    fn timer_formats_and_counts_down() {
        let mut t = EventTimer::default();
        t.set_duration(65.0);
        assert_eq!(t.formatted(), "01:05");
        let start = Instant::now();
        t.start(start);
        t.tick(start + std::time::Duration::from_secs(1));
        assert_eq!(t.formatted(), "01:04");
        t.reset();
        assert_eq!(t.formatted(), "01:05");
    }
}
