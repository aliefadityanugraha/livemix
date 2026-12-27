use crate::model::Switcher;
use std::cell::Cell;
use std::collections::VecDeque;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{
    atomic::{AtomicBool, Ordering},
    mpsc, Arc, Mutex,
};
use std::time::{Duration, Instant};

#[derive(Clone, Copy)]
enum Step {
    Preview(usize),
    Cut,
    Fade(u32),
    Overlay(usize),
    Wait(u32),
}

fn parse(script: &str) -> Result<VecDeque<Step>, String> {
    if script.len() > 8192 {
        return Err("Script exceeds 8 KiB".into());
    }
    let mut steps = VecDeque::new();
    for (index, line) in script.lines().enumerate() {
        let line = line.split('#').next().unwrap_or_default().trim();
        if line.is_empty() {
            continue;
        }
        let fields: Vec<_> = line.split_whitespace().collect();
        let step = match fields.as_slice() {
            [op] if op.eq_ignore_ascii_case("cut") => Some(Step::Cut),
            [op, n] if op.eq_ignore_ascii_case("preview") => n
                .parse::<usize>()
                .ok()
                .filter(|n| *n > 0)
                .map(Step::Preview),
            [op, ms] if op.eq_ignore_ascii_case("fade") => ms
                .parse::<u32>()
                .ok()
                .filter(|ms| (1..=60_000).contains(ms))
                .map(Step::Fade),
            [op, n] if op.eq_ignore_ascii_case("overlay") => n
                .parse::<usize>()
                .ok()
                .filter(|n| (1..=crate::model::OVERLAY_CHANNELS).contains(n))
                .map(Step::Overlay),
            [op, ms] if op.eq_ignore_ascii_case("wait") => ms
                .parse::<u32>()
                .ok()
                .filter(|ms| *ms <= 60_000)
                .map(Step::Wait),
            _ => None,
        };
        steps.push_back(step.ok_or_else(|| format!("Invalid command on line {}", index + 1))?);
    }
    Ok(steps)
}

#[derive(Default)]
pub struct State {
    steps: VecDeque<Step>,
    until: Option<Instant>,
    waiting_for_transition: bool,
    previous_output: Option<Option<u32>>,
    /// A script written in Rhai (its first line is `// rhai`) that is running.
    rhai: Option<crate::rhai_script::Run>,
}

impl State {
    pub fn start(&mut self, script: &str) -> Result<(), String> {
        self.stop();
        if crate::rhai_script::is_rhai(script) {
            self.rhai = Some(crate::rhai_script::Run::start(script)?);
            return Ok(());
        }
        self.steps = parse(script)?;
        Ok(())
    }

    pub fn stop(&mut self) {
        self.steps.clear();
        self.until = None;
        self.waiting_for_transition = false;
        self.rhai = None;
    }

    pub fn active(&self) -> bool {
        self.until.is_some()
            || self.waiting_for_transition
            || !self.steps.is_empty()
            || self
                .rhai
                .as_ref()
                .is_some_and(|run| !run.finished() || run.pending())
    }

    /// Carries out what a Rhai script asked for, and gives it a fresh copy of the desk to read.
    fn run_rhai(&mut self, switcher: &mut Switcher) {
        let Some(run) = &self.rhai else { return };
        run.set_snapshot(crate::rhai_script::Snapshot {
            program: switcher
                .output
                .map_or(0, |id| switcher.number_of(id) as i64),
            preview: switcher
                .preview
                .map_or(0, |id| switcher.number_of(id) as i64),
            recording: switcher.rec.is_some(),
            streaming: switcher.stream_active.contains(&true),
            inputs: switcher
                .inputs
                .iter()
                .map(|input| input.title.clone())
                .collect(),
        });
        // A few commands a tick keep a script that runs ahead from flooding one frame.
        for _ in 0..16 {
            let Some(command) = run.next_command() else {
                break;
            };
            if let Err(error) = switcher.perform_action(&command, 0.0) {
                run.report(format!("{command}: {error}"));
            }
        }
        for message in run.take_messages() {
            switcher.notice(&format!("Script: {message}"));
        }
        if run.finished() && !run.pending() {
            self.rhai = None;
        }
    }

    pub fn tick(switcher: &mut Switcher, now: Instant) {
        let mut state = std::mem::take(&mut switcher.automation);
        let previous = state.previous_output.replace(switcher.output);
        if !state.active() && previous.is_some_and(|id| id != switcher.output) {
            if let Some(script) = switcher
                .output
                .and_then(|id| switcher.input(id))
                .map(|input| input.on_program.clone())
                .filter(|script| !script.trim().is_empty())
            {
                if let Err(error) = state.start(&script) {
                    switcher.notice(&error);
                }
            }
        }
        state.run_rhai(switcher);
        if state.waiting_for_transition && switcher.trans.is_none() {
            state.waiting_for_transition = false;
        }
        if !state.waiting_for_transition && state.until.is_none_or(|until| now >= until) {
            state.until = None;
            if let Some(step) = state.steps.pop_front() {
                match step {
                    Step::Preview(index) => {
                        if let Err(error) =
                            switcher.perform_action(&format!("Preview {index}"), 0.0)
                        {
                            state.stop();
                            switcher.notice(&error);
                        }
                    }
                    // A step that fails stops the script and says why, as the Preview step does: a
                    // script that carried on silently ran its later steps on the wrong picture.
                    Step::Cut | Step::Fade(_) | Step::Overlay(_) => {
                        let command = match step {
                            Step::Cut => "Cut".to_owned(),
                            Step::Fade(ms) => format!("Fade {ms}"),
                            Step::Overlay(channel) => format!("Overlay {channel}"),
                            _ => unreachable!(),
                        };
                        match switcher.perform_action(&command, 0.0) {
                            Ok(_) => {
                                state.waiting_for_transition =
                                    !matches!(step, Step::Overlay(_)) && switcher.trans.is_some()
                            }
                            Err(error) => {
                                state.stop();
                                switcher.notice(&format!("Script stopped at {command}: {error}"));
                            }
                        }
                    }
                    Step::Wait(ms) => {
                        state.until = Some(now + Duration::from_millis(u64::from(ms)))
                    }
                }
            }
        }
        switcher.automation = state;
    }
}

pub const WEB_ADDRESS: &str = "127.0.0.1:8088";
const WEB_PAGE: &str = include_str!("../assets/web/controller.html");

/// Telestrator page of the original (\telestrator\), drawing over the program picture.
const TELESTRATOR_PAGE: &str = include_str!("../assets/web/telestrator.html");
const CAPTION_PAGE: &str = include_str!("../assets/web/caption.html");

/// One stroke received from the Telestrator web page.
#[derive(Clone, Debug, Default, serde::Deserialize)]
pub struct StrokeMessage {
    #[serde(default)]
    pub points: Vec<[f32; 2]>,
    #[serde(default)]
    pub colour: Option<[u8; 3]>,
    #[serde(default)]
    pub width: Option<f32>,
    #[serde(default)]
    pub clear: bool,
    #[serde(default)]
    pub undo: bool,
    /// Optional 1-based input number targeting a specific Telestrator input (None = first).
    #[serde(default)]
    pub input: Option<usize>,
}

/// Load figures a script or control surface can read to tell when the machine is overloaded.
/// Labels and paths are left out on purpose: an output's name can hold a stream address or key.
#[derive(Default)]
pub struct Stats {
    /// Time the last frame took to render, in milliseconds.
    pub render_ms: Option<u64>,
    /// Percent of the processor LiveMix uses.
    pub cpu: Option<u32>,
    /// One entry per running encoder: its kind and the pictures it had to drop.
    pub outputs: Vec<(&'static str, u64)>,
}

impl Stats {
    pub fn to_json(&self) -> serde_json::Value {
        let outputs: Vec<_> = self
            .outputs
            .iter()
            .map(|(kind, dropped)| serde_json::json!({ "type": kind, "dropped": dropped }))
            .collect();
        serde_json::json!({ "renderMs": self.render_ms, "cpu": self.cpu, "outputs": outputs })
    }
}

/// Dedicated Tally Light web page (`/tally`) for phones, tablets, and stage monitors.
const TALLY_PAGE: &str = include_str!("../assets/web/tally.html");

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WebConfig {
    pub port: u16,
    pub lan: bool,
    pub password: String,
    /// 0 = Preview and Output, 1 = Output, 2 = Preview, 3 = None.
    pub video_source: u8,
    /// 0 = Low (5 fps), 1 = Medium (12 fps), 2 = High (24 fps).
    pub video_quality: u8,
    pub username: String,
    pub allow_controller: bool,
    pub allow_tally: bool,
    pub allow_api: bool,
    pub allow_localhost: bool,
    pub lan_only: bool,
    pub tcp_enabled: bool,
    pub tcp_port: u16,
}

impl WebConfig {
    pub fn video_fps(&self) -> u8 {
        match self.video_quality {
            0 => 5,
            2 => 24,
            _ => 12,
        }
    }

    pub fn from_settings(c: &crate::model::Settings) -> Self {
        Self {
            port: c.web_port,
            lan: c.web_lan,
            password: c.web_password.clone(),
            video_source: c.web_video_source,
            video_quality: c.web_video_quality,
            username: c.web_username.clone(),
            allow_controller: c.web_allow_controller,
            allow_tally: c.web_allow_tally,
            allow_api: c.web_allow_api,
            allow_localhost: c.web_allow_localhost,
            lan_only: c.web_lan_only,
            tcp_enabled: c.web_tcp_enabled,
            tcp_port: c.web_tcp_port,
        }
    }
}

impl Default for WebConfig {
    fn default() -> Self {
        Self {
            port: 8088,
            lan: false,
            password: String::new(),
            video_source: 0,
            video_quality: 1,
            username: "admin".into(),
            allow_controller: false,
            allow_tally: true,
            allow_api: false,
            allow_localhost: true,
            lan_only: true,
            tcp_enabled: false,
            tcp_port: 8099,
        }
    }
}

pub fn local_lan_ip() -> Option<String> {
    let socket = std::net::UdpSocket::bind("0.0.0.0:0").ok()?;
    socket.connect("8.8.8.8:80").ok()?;
    let ip = socket.local_addr().ok()?.ip();
    if ip.is_loopback() || ip.is_unspecified() {
        None
    } else {
        Some(ip.to_string())
    }
}

/// Returns true for loopback, private RFC1918, link-local, and IPv6 ULA/link-local addresses.
pub fn is_lan_ip(ip: std::net::IpAddr) -> bool {
    match ip {
        std::net::IpAddr::V4(v4) => v4.is_loopback() || v4.is_private() || v4.is_link_local(),
        std::net::IpAddr::V6(v6) => {
            if let Some(v4) = v6.to_ipv4_mapped() {
                return v4.is_loopback() || v4.is_private() || v4.is_link_local();
            }
            let seg = v6.segments()[0];
            v6.is_loopback() || (seg & 0xfe00) == 0xfc00 || (seg & 0xffc0) == 0xfe80
        }
    }
}

struct SharedState {
    snapshot: Mutex<String>,
    tally_json: Mutex<String>,
    tally_code: Mutex<String>,
    preview_jpg: Mutex<Option<Arc<Vec<u8>>>>,
    output_jpg: Mutex<Option<Arc<Vec<u8>>>>,
    last_video_req: Mutex<Option<Instant>>,
    last_video_push: Mutex<Option<Instant>>,
}

impl Default for SharedState {
    fn default() -> Self {
        Self {
            snapshot: Mutex::new("{}".into()),
            tally_json: Mutex::new(r#"{"program":null,"preview":null,"inputs":[]}"#.into()),
            tally_code: Mutex::new(String::new()),
            preview_jpg: Mutex::new(None),
            output_jpg: Mutex::new(None),
            last_video_req: Mutex::new(None),
            last_video_push: Mutex::new(None),
        }
    }
}

pub struct Remote {
    requests: mpsc::Receiver<String>,
    strokes: mpsc::Receiver<StrokeMessage>,
    shared: Arc<SharedState>,
    last_publish: Cell<Option<Instant>>,
    stop: Arc<AtomicBool>,
    cfg: WebConfig,
    tcp_status: Option<Result<u16, String>>,
}

impl Drop for Remote {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
    }
}

impl Remote {
    pub fn start_with(cfg: &WebConfig) -> std::io::Result<Self> {
        let port = if cfg.port == 0 { 8088 } else { cfg.port };
        let tcp_port = if cfg.tcp_port == 0 {
            8099
        } else {
            cfg.tcp_port
        };
        let bind_ip = if cfg.lan { "0.0.0.0" } else { "127.0.0.1" };
        let listener = TcpListener::bind((bind_ip, port))?;
        listener.set_nonblocking(true)?;
        let (tx, requests) = mpsc::sync_channel(16);
        let (stroke_tx, strokes) = mpsc::sync_channel(64);
        let stop = Arc::new(AtomicBool::new(false));
        let running = stop.clone();
        let shared = Arc::new(SharedState::default());
        let worker_shared = shared.clone();
        let mut worker_cfg = cfg.clone();
        worker_cfg.port = port;
        worker_cfg.tcp_port = tcp_port;
        let http_cfg = worker_cfg.clone();
        let http_tx = tx.clone();
        std::thread::spawn(move || {
            while !running.load(Ordering::Acquire) {
                match listener.accept() {
                    Ok((socket, peer)) => {
                        let _ = request_with_peer(
                            socket,
                            peer.ip(),
                            &http_tx,
                            &stroke_tx,
                            &worker_shared,
                            &http_cfg,
                        );
                    }
                    Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                        std::thread::sleep(Duration::from_millis(20))
                    }
                    Err(_) => break,
                }
            }
        });

        let tcp_status = if worker_cfg.tcp_enabled {
            match TcpListener::bind((bind_ip, tcp_port)) {
                Ok(tcp_listener) => {
                    let _ = tcp_listener.set_nonblocking(true);
                    let tcp_stop = stop.clone();
                    let tcp_shared = shared.clone();
                    let tcp_tx = tx.clone();
                    let lan_only = worker_cfg.lan_only;
                    std::thread::spawn(move || {
                        while !tcp_stop.load(Ordering::Acquire) {
                            match tcp_listener.accept() {
                                Ok((socket, peer)) => {
                                    if lan_only && !is_lan_ip(peer.ip()) {
                                        continue;
                                    }
                                    let c_stop = tcp_stop.clone();
                                    let c_shared = tcp_shared.clone();
                                    let c_tx = tcp_tx.clone();
                                    std::thread::spawn(move || {
                                        let _ =
                                            handle_tcp_client(socket, &c_stop, &c_shared, &c_tx);
                                    });
                                }
                                Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                                    std::thread::sleep(Duration::from_millis(30))
                                }
                                Err(_) => break,
                            }
                        }
                    });
                    Some(Ok(tcp_port))
                }
                Err(err) => Some(Err(err.to_string())),
            }
        } else {
            None
        };

        Ok(Self {
            requests,
            strokes,
            stop,
            shared,
            last_publish: Cell::new(None),
            cfg: worker_cfg,
            tcp_status,
        })
    }

    pub fn config(&self) -> &WebConfig {
        &self.cfg
    }

    pub fn tcp_status(&self) -> Option<&Result<u16, String>> {
        self.tcp_status.as_ref()
    }

    pub fn url(&self) -> String {
        if self.cfg.lan {
            if let Some(ip) = local_lan_ip() {
                return format!("http://{ip}:{}", self.cfg.port);
            }
        }
        format!("http://127.0.0.1:{}", self.cfg.port)
    }

    /// True if a browser recently requested Preview or Output video frames and enough time passed
    /// for the configured `video_quality` FPS.
    pub fn wants_video_due(&self, now: Instant) -> bool {
        if self.cfg.video_source == 3 {
            return false;
        }
        let recent = self
            .shared
            .last_video_req
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .is_some_and(|last| now.duration_since(last) < Duration::from_secs(3));
        if !recent {
            return false;
        }
        let min_gap =
            Duration::from_millis((1000 / u64::from(self.cfg.video_fps().max(1))).max(40));
        let mut last_push = self
            .shared
            .last_video_push
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        if last_push.is_some_and(|t| now.duration_since(t) < min_gap) {
            return false;
        }
        *last_push = Some(now);
        true
    }

    pub fn video_flags(&self) -> (bool, bool, u8) {
        let pvw = self.cfg.video_source == 0 || self.cfg.video_source == 2;
        let pgm = self.cfg.video_source == 0 || self.cfg.video_source == 1;
        let max_w: u32 = match self.cfg.video_quality {
            0 => 480,
            2 => 854,
            _ => 640,
        };
        (pvw, pgm, (max_w / 16) as u8)
    }

    pub fn video_sender(&self) -> impl Fn(Option<Vec<u8>>, Option<Vec<u8>>) + Send + 'static {
        let shared = self.shared.clone();
        move |preview, output| {
            if let Some(bytes) = preview {
                *shared.preview_jpg.lock().unwrap_or_else(|e| e.into_inner()) =
                    Some(Arc::new(bytes));
            }
            if let Some(bytes) = output {
                *shared.output_jpg.lock().unwrap_or_else(|e| e.into_inner()) =
                    Some(Arc::new(bytes));
            }
        }
    }

    pub fn publish(&self, switcher: &Switcher, now: Instant, stats: &Stats) {
        if self
            .last_publish
            .get()
            .is_some_and(|last| now.duration_since(last) < Duration::from_millis(200))
        {
            return;
        }
        self.last_publish.set(Some(now));
        let mut tally_code = String::with_capacity(switcher.inputs.len());
        let mut tally_inputs = Vec::with_capacity(switcher.inputs.len());
        let inputs: Vec<_> = switcher
            .inputs
            .iter()
            .enumerate()
            .map(|(index, input)| {
                let state = if switcher.output == Some(input.id) {
                    tally_code.push('1');
                    "pgm"
                } else if switcher.preview == Some(input.id) {
                    tally_code.push('2');
                    "pvw"
                } else {
                    tally_code.push('0');
                    "off"
                };
                tally_inputs.push(serde_json::json!({
                    "id": input.id,
                    "number": index + 1,
                    "name": input.title,
                    "state": state,
                }));
                let type_label = match &input.kind {
                    crate::model::Kind::Device { link, .. } if link.starts_with("ndi:") => "NDI",
                    crate::model::Kind::Device { link, .. } if link.starts_with("omt:") => "OMT",
                    crate::model::Kind::Device { link, .. } if link.starts_with("srt:") => "SRT",
                    crate::model::Kind::Device { .. } => "Camera",
                    crate::model::Kind::VideoFile { .. } | crate::model::Kind::Video { .. } => {
                        "Video"
                    }
                    crate::model::Kind::ImageFile { .. } | crate::model::Kind::Image(_) => "Image",
                    crate::model::Kind::GtTitle { .. } | crate::model::Kind::Title { .. } => {
                        "Title"
                    }
                    crate::model::Kind::Presentation { .. } => "Presentation",
                    crate::model::Kind::AudioFile { .. } => "Audio",
                    crate::model::Kind::Desktop => "Desktop",
                    crate::model::Kind::Web { .. } => "Web",
                    crate::model::Kind::Clock => "Clock",
                    _ => "Input",
                };
                serde_json::json!({
                    "id": input.id,
                    "number": index + 1,
                    "name": input.title,
                    "type": type_label,
                    "has_audio": input.kind.has_audio(),
                    "audio_on": input.audio_on,
                    "volume": input.volume,
                    "solo": input.solo,
                })
            })
            .collect();
        let overlays: Vec<_> = switcher
            .overlays
            .iter()
            .map(|overlay| {
                serde_json::json!({ "assigned": overlay.assigned.is_some(), "on": overlay.on })
            })
            .collect();
        let snapshot = serde_json::json!({
            "inputs": inputs,
            "program": switcher.output,
            "preview": switcher.preview,
            "overlays": overlays,
            "recording": switcher.rec.is_some(),
            "streaming": switcher.stream_active.contains(&true),
            "external": switcher.external_active(),
            "ftb": switcher.ftb_on,
            "master_on": switcher.master_on,
            "master_volume": switcher.master_volume,
            "video_source": self.cfg.video_source,
            "video_fps": self.cfg.video_fps(),
            "caption": switcher.caption.to_status_json(),
            "stats": stats.to_json(),
        })
        .to_string();
        let tally_json = serde_json::json!({
            "program": switcher.output,
            "preview": switcher.preview,
            "inputs": tally_inputs,
        })
        .to_string();
        *self
            .shared
            .snapshot
            .lock()
            .unwrap_or_else(|e| e.into_inner()) = snapshot;
        *self
            .shared
            .tally_json
            .lock()
            .unwrap_or_else(|e| e.into_inner()) = tally_json;
        *self
            .shared
            .tally_code
            .lock()
            .unwrap_or_else(|e| e.into_inner()) = tally_code;
    }

    pub fn receive(&self) -> Option<String> {
        self.requests.try_recv().ok()
    }

    /// Latest Telestrator stroke or action from the web page.
    pub fn receive_stroke(&self) -> Option<StrokeMessage> {
        self.strokes.try_recv().ok()
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum PageKind {
    Controller,
    Tally,
    Api,
}

fn check_auth(
    cfg: &WebConfig,
    peer_ip: std::net::IpAddr,
    page: PageKind,
    user_hdr: Option<&str>,
    pw_hdr: Option<&str>,
    basic_hdr: Option<&str>,
    query: &str,
) -> bool {
    if cfg.password.is_empty() {
        return true;
    }
    if cfg.allow_localhost && peer_ip.is_loopback() {
        return true;
    }
    match page {
        PageKind::Controller if cfg.allow_controller => return true,
        PageKind::Tally if cfg.allow_tally => return true,
        PageKind::Api if cfg.allow_api => return true,
        _ => {}
    }
    let expected_user = cfg.username.trim();
    let user_matches = |u: &str| expected_user.is_empty() || u == expected_user;

    if let Some(pw) = pw_hdr {
        if pw == cfg.password && user_hdr.is_none_or(user_matches) {
            return true;
        }
    }
    if let Some(basic) = basic_hdr {
        if let Some(encoded) = basic
            .strip_prefix("Basic ")
            .or_else(|| basic.strip_prefix("basic "))
        {
            use base64::Engine;
            if let Ok(decoded) = base64::engine::general_purpose::STANDARD.decode(encoded.trim()) {
                if let Ok(pair) = String::from_utf8(decoded) {
                    if let Some((u, p)) = pair.split_once(':') {
                        if user_matches(u) && p == cfg.password {
                            return true;
                        }
                    }
                }
            }
        }
    }
    if !query.is_empty() {
        let mut qu = None;
        let mut qp = None;
        for (k, v) in parse_query(query) {
            if k.eq_ignore_ascii_case("u") || k.eq_ignore_ascii_case("username") {
                qu = Some(v);
            } else if k.eq_ignore_ascii_case("p") || k.eq_ignore_ascii_case("password") {
                qp = Some(v);
            }
        }
        if let Some(p) = qp {
            if p == cfg.password && qu.as_deref().is_none_or(user_matches) {
                return true;
            }
        }
    }
    false
}

fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'+' => {
                out.push(b' ');
                i += 1;
            }
            b'%' if i + 2 < bytes.len() => {
                if let Ok(hex) = std::str::from_utf8(&bytes[i + 1..i + 3]) {
                    if let Ok(val) = u8::from_str_radix(hex, 16) {
                        out.push(val);
                        i += 3;
                        continue;
                    }
                }
                out.push(b'%');
                i += 1;
            }
            b => {
                out.push(b);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn parse_query(query: &str) -> Vec<(String, String)> {
    query
        .split('&')
        .filter(|part| !part.is_empty())
        .map(|part| {
            let (k, v) = part.split_once('=').unwrap_or((part, ""));
            (percent_decode(k), percent_decode(v))
        })
        .collect()
}

fn api_function_to_command(func: &str, input: Option<&str>, value: Option<&str>) -> Option<String> {
    let f = func.trim().to_ascii_lowercase();
    let num = input
        .and_then(|s| s.trim().parse::<usize>().ok())
        .filter(|n| *n > 0);
    let val = value.map(str::trim).filter(|s| !s.is_empty());
    let cmd = match f.as_str() {
        "cut" => "Cut".into(),
        "fade" | "transition1" => {
            let ms = val
                .and_then(|v| v.parse::<u32>().ok())
                .unwrap_or(500)
                .clamp(1, 60_000);
            format!("Fade {ms}")
        }
        "activeinput" => format!("ActiveInput {}", num?),
        "previewinput" | "preview" => format!("Preview {}", num?),
        "ftb" | "fadetoblack" => "FTB".into(),
        "startrecording" => "StartRecording".into(),
        "stoprecording" => "StopRecording".into(),
        "startstreaming" => "StartStreaming".into(),
        "stopstreaming" => "StopStreaming".into(),
        "startexternal" => "StartExternal".into(),
        "stopexternal" => "StopExternal".into(),
        "snapshot" => "Snapshot".into(),
        "masteraudioon" => "MasterAudioOn".into(),
        "masteraudiooff" => "MasterAudioOff".into(),
        "audioon" => format!("AudioOn {}", num?),
        "audiooff" => format!("AudioOff {}", num?),
        "setmastervolume" => {
            let v = val?.parse::<f32>().ok()?.clamp(0.0, 100.0);
            format!("SetMasterVolume {v}")
        }
        "setvolume" => {
            let v = val?.parse::<f32>().ok()?.clamp(0.0, 100.0);
            format!("SetVolume {} {v}", num?)
        }
        "overlay" => {
            let ch = num.or_else(|| val.and_then(|v| v.parse::<usize>().ok()))?;
            if (1..=crate::model::OVERLAY_CHANNELS).contains(&ch) {
                format!("Overlay {ch}")
            } else {
                return None;
            }
        }
        "nextslide" => "NextSlide".into(),
        "previousslide" => "PreviousSlide".into(),
        "setslide" => format!("SetSlide {}", val?.parse::<usize>().ok()?),
        other if other.starts_with("overlayinput") => {
            let rest = &other["overlayinput".len()..];
            let ch = rest
                .trim_end_matches("in")
                .trim_end_matches("out")
                .parse::<usize>()
                .ok()?;
            if (1..=crate::model::OVERLAY_CHANNELS).contains(&ch) {
                format!("Overlay {ch}")
            } else {
                return None;
            }
        }
        _ => return None,
    };
    if parse(&cmd).is_ok_and(|steps| steps.len() == 1) || is_web_action(&cmd) {
        Some(cmd)
    } else {
        None
    }
}

fn handle_tcp_client(
    socket: TcpStream,
    stop: &AtomicBool,
    shared: &SharedState,
    tx: &mpsc::SyncSender<String>,
) -> std::io::Result<()> {
    socket.set_read_timeout(Some(Duration::from_millis(200)))?;
    socket.set_write_timeout(Some(Duration::from_millis(500)))?;
    let mut writer = socket.try_clone()?;
    let mut reader = BufReader::new(socket);
    write!(writer, "VERSION OK 1.0 LiveMix\r\n")?;
    writer.flush()?;
    let mut subscribed_tally = false;
    let mut last_tally = String::new();
    let mut line = String::new();
    while !stop.load(Ordering::Acquire) {
        if subscribed_tally {
            let cur = shared
                .tally_code
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .clone();
            if cur != last_tally {
                last_tally = cur;
                write!(writer, "TALLY OK {last_tally}\r\n")?;
                writer.flush()?;
            }
        }
        line.clear();
        match reader.read_line(&mut line) {
            Ok(0) => break,
            Ok(_) => {
                let trimmed = line.trim();
                if trimmed.is_empty() {
                    continue;
                }
                let mut parts = trimmed.split_whitespace();
                let cmd = parts.next().unwrap_or_default().to_ascii_uppercase();
                match cmd.as_str() {
                    "VERSION" => {
                        write!(writer, "VERSION OK 1.0 LiveMix\r\n")?;
                    }
                    "TALLY" => {
                        let code = shared
                            .tally_code
                            .lock()
                            .unwrap_or_else(|e| e.into_inner())
                            .clone();
                        write!(writer, "TALLY OK {code}\r\n")?;
                    }
                    "SUBSCRIBE" => {
                        let topic = parts.next().unwrap_or_default().to_ascii_uppercase();
                        if topic == "TALLY" {
                            subscribed_tally = true;
                            last_tally = shared
                                .tally_code
                                .lock()
                                .unwrap_or_else(|e| e.into_inner())
                                .clone();
                            write!(writer, "SUBSCRIBE OK TALLY\r\nTALLY OK {last_tally}\r\n")?;
                        } else {
                            write!(writer, "SUBSCRIBE ER Unknown topic\r\n")?;
                        }
                    }
                    "UNSUBSCRIBE" => {
                        let topic = parts.next().unwrap_or_default().to_ascii_uppercase();
                        if topic == "TALLY" {
                            subscribed_tally = false;
                            write!(writer, "UNSUBSCRIBE OK TALLY\r\n")?;
                        } else {
                            write!(writer, "UNSUBSCRIBE ER Unknown topic\r\n")?;
                        }
                    }
                    "FUNCTION" => {
                        let func = parts.next().unwrap_or_default();
                        let mut input = None;
                        let mut value = None;
                        for token in parts {
                            if let Some((k, v)) = token.split_once('=') {
                                if k.eq_ignore_ascii_case("Input") {
                                    input = Some(v);
                                } else if k.eq_ignore_ascii_case("Value") {
                                    value = Some(v);
                                }
                            } else if input.is_none() && token.parse::<usize>().is_ok() {
                                input = Some(token);
                            } else if value.is_none() {
                                value = Some(token);
                            }
                        }
                        if let Some(mapped) = api_function_to_command(func, input, value) {
                            if tx.try_send(mapped.clone()).is_ok() {
                                write!(writer, "FUNCTION OK {mapped}\r\n")?;
                            } else {
                                write!(writer, "FUNCTION ER Queue full\r\n")?;
                            }
                        } else {
                            write!(writer, "FUNCTION ER Unknown or invalid function\r\n")?;
                        }
                    }
                    "QUIT" => {
                        break;
                    }
                    _ => {
                        write!(writer, "{cmd} ER Unknown command\r\n")?;
                    }
                }
                writer.flush()?;
            }
            Err(e)
                if e.kind() == std::io::ErrorKind::WouldBlock
                    || e.kind() == std::io::ErrorKind::TimedOut =>
            {
                continue;
            }
            Err(_) => break,
        }
    }
    Ok(())
}

fn request_with_peer(
    mut socket: TcpStream,
    peer_ip: std::net::IpAddr,
    tx: &mpsc::SyncSender<String>,
    strokes: &mpsc::SyncSender<StrokeMessage>,
    shared: &SharedState,
    cfg: &WebConfig,
) -> std::io::Result<()> {
    if cfg.lan_only && !is_lan_ip(peer_ip) {
        return response(
            &mut socket,
            "403 Forbidden",
            "text/plain",
            "LAN access only",
        );
    }
    const MAX_HEADERS: usize = 16_384;
    const MAX_REQUEST: u64 = MAX_HEADERS as u64 + 65_536;
    let timeout = Some(Duration::from_millis(250));
    socket.set_read_timeout(timeout)?;
    socket.set_write_timeout(timeout)?;
    let mut input = BufReader::new((&mut socket).take(MAX_REQUEST));
    let mut line = String::new();
    let mut header_bytes = input.read_line(&mut line)?;
    if header_bytes > MAX_HEADERS {
        drop(input);
        return response(
            &mut socket,
            "431 Request Header Fields Too Large",
            "text/plain",
            "Headers too large",
        );
    }
    let request_line = line.trim().to_owned();
    let mut req_parts = request_line.split_whitespace();
    let method = req_parts.next().unwrap_or_default();
    let target = req_parts.next().unwrap_or_default();
    let (path, query) = target.split_once('?').unwrap_or((target, ""));

    let mut host = cfg.lan;
    let mut authorized = false;
    let mut user_hdr: Option<String> = None;
    let mut pw_hdr: Option<String> = None;
    let mut basic_hdr: Option<String> = None;
    let mut size = None;
    let local_127 = format!("127.0.0.1:{}", cfg.port);
    let local_name = format!("localhost:{}", cfg.port);
    loop {
        line.clear();
        let read = input.read_line(&mut line)?;
        if read == 0 {
            return Ok(());
        }
        header_bytes = header_bytes.saturating_add(read);
        if header_bytes > MAX_HEADERS {
            drop(input);
            return response(
                &mut socket,
                "431 Request Header Fields Too Large",
                "text/plain",
                "Headers too large",
            );
        }
        if line.trim().is_empty() {
            break;
        }
        if let Some((header, value)) = line.split_once(':') {
            if header.eq_ignore_ascii_case("Host") {
                let v = value.trim();
                host = cfg.lan || v == local_127 || v.eq_ignore_ascii_case(&local_name);
            }
            if header.eq_ignore_ascii_case("X-LiveMix-Control") {
                authorized = value.trim() == "1";
            }
            if header.eq_ignore_ascii_case("X-LiveMix-Username") {
                user_hdr = Some(value.trim().to_owned());
            }
            if header.eq_ignore_ascii_case("X-LiveMix-Password") {
                pw_hdr = Some(value.trim().to_owned());
            }
            if header.eq_ignore_ascii_case("Authorization") {
                basic_hdr = Some(value.trim().to_owned());
            }
            if header.eq_ignore_ascii_case("Content-Length") {
                size = value.trim().parse::<usize>().ok();
            }
        }
    }
    if !host {
        drop(input);
        return response(&mut socket, "403 Forbidden", "text/plain", "Forbidden");
    }

    let authed = |page: PageKind| {
        check_auth(
            cfg,
            peer_ip,
            page,
            user_hdr.as_deref(),
            pw_hdr.as_deref(),
            basic_hdr.as_deref(),
            query,
        )
    };

    // --- State JSON ---
    if method == "GET" && path == "/state" {
        drop(input);
        if !authed(PageKind::Controller) {
            return response_auth(&mut socket);
        }
        let snapshot = shared
            .snapshot
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone();
        return response(&mut socket, "200 OK", "application/json", &snapshot);
    }

    // --- Tally HTML & JSON ---
    if method == "GET" && (path == "/tally" || path == "/tally/") {
        drop(input);
        return response(&mut socket, "200 OK", "text/html", TALLY_PAGE);
    }
    if method == "GET" && path == "/api/tally" {
        drop(input);
        if !authed(PageKind::Tally) {
            return response_auth(&mut socket);
        }
        let tally = shared
            .tally_json
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone();
        return response(&mut socket, "200 OK", "application/json", &tally);
    }

    // --- Live Preview / Output JPEG snapshots ---
    if method == "GET" && (path == "/video/preview.jpg" || path == "/video/output.jpg") {
        drop(input);
        if !authed(PageKind::Controller) {
            return response_auth(&mut socket);
        }
        let is_preview = path == "/video/preview.jpg";
        let enabled = if is_preview {
            cfg.video_source == 0 || cfg.video_source == 2
        } else {
            cfg.video_source == 0 || cfg.video_source == 1
        };
        if !enabled {
            return response(
                &mut socket,
                "404 Not Found",
                "text/plain",
                "Video source disabled",
            );
        }
        *shared
            .last_video_req
            .lock()
            .unwrap_or_else(|e| e.into_inner()) = Some(Instant::now());
        let jpg = if is_preview {
            shared
                .preview_jpg
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .clone()
        } else {
            shared
                .output_jpg
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .clone()
        };
        if let Some(bytes) = jpg {
            return response_bytes(&mut socket, "200 OK", "image/jpeg", &bytes);
        }
        return response(&mut socket, "204 No Content", "text/plain", "");
    }

    // --- Generic HTTP API (Bitfocus Companion / Stream Deck / scripts) ---
    if (method == "GET" || method == "POST") && (path == "/api" || path == "/api/") {
        drop(input);
        if !authed(PageKind::Api) {
            return response_auth(&mut socket);
        }
        let params = parse_query(query);
        let get = |name: &str| {
            params
                .iter()
                .find(|(k, _)| k.eq_ignore_ascii_case(name))
                .map(|(_, v)| v.as_str())
        };
        let Some(func) = get("Function") else {
            let snapshot = shared
                .snapshot
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .clone();
            return response(&mut socket, "200 OK", "application/json", &snapshot);
        };
        let Some(cmd) = api_function_to_command(func, get("Input"), get("Value")) else {
            return response(
                &mut socket,
                "400 Bad Request",
                "text/plain",
                "Invalid Function",
            );
        };
        if tx.try_send(cmd).is_ok() {
            return response(&mut socket, "200 OK", "text/plain", "Function completed.");
        }
        return response(
            &mut socket,
            "503 Service Unavailable",
            "text/plain",
            "Command queue is full",
        );
    }

    // --- Pages & POST actions ---
    let (status, mime, body) = if method == "GET" && path == "/" {
        ("200 OK", "text/html", WEB_PAGE)
    } else if method == "GET" && (path == "/telestrator/" || path == "/telestrator") {
        ("200 OK", "text/html", TELESTRATOR_PAGE)
    } else if method == "GET" && (path == "/caption/" || path == "/caption") {
        ("200 OK", "text/html", CAPTION_PAGE)
    } else if method == "POST" && path == "/caption/event" {
        if !authed(PageKind::Controller) {
            return response_auth(&mut socket);
        }
        let Some(size) = size.filter(|size| (2..=4096).contains(size)) else {
            return response(
                &mut socket,
                "400 Bad Request",
                "text/plain",
                "Invalid caption length",
            );
        };
        let mut bytes = vec![0; size];
        input.read_exact(&mut bytes)?;
        let parsed = serde_json::from_slice::<serde_json::Value>(&bytes).ok();
        let kind = parsed
            .as_ref()
            .and_then(|v| v.get("kind"))
            .and_then(|k| k.as_str())
            .unwrap_or("interim");
        let text = parsed
            .as_ref()
            .and_then(|v| v.get("text"))
            .and_then(|t| t.as_str())
            .unwrap_or("")
            .trim()
            .to_owned();
        if text.is_empty() {
            ("200 OK", "text/plain", "Ignored empty")
        } else {
            let cmd = if kind.eq_ignore_ascii_case("final") {
                format!("CaptionFinal {text}")
            } else if kind.eq_ignore_ascii_case("status") {
                format!("CaptionStatus {text}")
            } else {
                format!("CaptionInterim {text}")
            };
            if tx.try_send(cmd).is_ok() {
                ("202 Accepted", "text/plain", "Caption queued")
            } else {
                (
                    "503 Service Unavailable",
                    "text/plain",
                    "Command queue is full",
                )
            }
        }
    } else if method == "POST" && authorized && path == "/command" {
        if !authed(PageKind::Controller) {
            return response_auth(&mut socket);
        }
        let Some(size) = size.filter(|size| (1..=256).contains(size)) else {
            return response(
                &mut socket,
                "400 Bad Request",
                "text/plain",
                "Invalid command length",
            );
        };
        let mut bytes = vec![0; size];
        input.read_exact(&mut bytes)?;
        match String::from_utf8(bytes) {
            Ok(command)
                if parse(&command).is_ok_and(|steps| steps.len() == 1)
                    || is_web_action(&command) =>
            {
                if tx.try_send(command).is_ok() {
                    ("202 Accepted", "text/plain", "Command queued")
                } else {
                    (
                        "503 Service Unavailable",
                        "text/plain",
                        "Command queue is full",
                    )
                }
            }
            _ => ("400 Bad Request", "text/plain", "Invalid command"),
        }
    } else if method == "POST" && authorized && path == "/telestrator/stroke" {
        if !authed(PageKind::Controller) {
            return response_auth(&mut socket);
        }
        let Some(size) = size.filter(|size| (2..=65_536).contains(size)) else {
            return response(
                &mut socket,
                "400 Bad Request",
                "text/plain",
                "Invalid stroke length",
            );
        };
        let mut bytes = vec![0; size];
        input.read_exact(&mut bytes)?;
        match serde_json::from_slice::<StrokeMessage>(&bytes) {
            Ok(stroke) if stroke.points.len() <= 4096 => {
                if strokes.try_send(stroke).is_ok() {
                    ("202 Accepted", "text/plain", "Stroke queued")
                } else {
                    (
                        "503 Service Unavailable",
                        "text/plain",
                        "Stroke queue is full",
                    )
                }
            }
            _ => ("400 Bad Request", "text/plain", "Invalid stroke"),
        }
    } else {
        ("403 Forbidden", "text/plain", "Forbidden")
    };
    response(&mut socket, status, mime, body)
}

fn response(socket: &mut TcpStream, status: &str, mime: &str, body: &str) -> std::io::Result<()> {
    write!(socket, "HTTP/1.1 {status}\r\nContent-Type: {mime}; charset=utf-8\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n{body}", body.len())
}

fn response_bytes(
    socket: &mut TcpStream,
    status: &str,
    mime: &str,
    body: &[u8],
) -> std::io::Result<()> {
    write!(socket, "HTTP/1.1 {status}\r\nContent-Type: {mime}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n", body.len())?;
    socket.write_all(body)
}

fn response_auth(socket: &mut TcpStream) -> std::io::Result<()> {
    let body = "Unauthorized";
    write!(socket, "HTTP/1.1 401 Unauthorized\r\nWWW-Authenticate: Basic realm=\"LiveMix\"\r\nContent-Type: text/plain; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len())
}

pub fn is_web_action(command: &str) -> bool {
    let trimmed = command.trim();
    if (trimmed.len() >= 10 && trimmed[..10].eq_ignore_ascii_case("captionpin"))
        || (trimmed.len() >= 12 && trimmed[..12].eq_ignore_ascii_case("captionfinal"))
        || (trimmed.len() >= 14 && trimmed[..14].eq_ignore_ascii_case("captioninterim"))
    {
        return true;
    }
    let parts: Vec<&str> = trimmed.split_whitespace().collect();
    match parts.as_slice() {
        [op] => matches!(
            op.to_ascii_lowercase().as_str(),
            "ftb"
                | "masteraudioon"
                | "masteraudiooff"
                | "startrecording"
                | "stoprecording"
                | "startstreaming"
                | "stopstreaming"
                | "startexternal"
                | "stopexternal"
                | "snapshot"
                | "timerstart"
                | "timerpause"
                | "timerreset"
                | "scorehome"
                | "scoreaway"
                | "scorereset"
                | "captionon"
                | "captionoff"
                | "captionpause"
                | "captionresume"
                | "captionclear"
                | "captionexportsrt"
                | "captionexportvtt"
        ),
        [op, n] => match op.to_ascii_lowercase().as_str() {
            "activeinput" | "audioon" | "audiooff" => n.parse::<usize>().is_ok_and(|v| v > 0),
            "setmastervolume" => n.parse::<f32>().is_ok_and(|v| (0.0..=100.0).contains(&v)),
            "captionprofile" => crate::caption::CaptionProfile::parse(n).is_some(),
            _ => false,
        },
        [op, n, v] => {
            op.eq_ignore_ascii_case("setvolume")
                && n.parse::<usize>().is_ok_and(|i| i > 0)
                && v.parse::<f32>().is_ok_and(|x| (0.0..=100.0).contains(&x))
        }
        _ => false,
    }
}

pub fn execute_web_action(s: &mut Switcher, command: &str, now_secs: f64) {
    let trimmed = command.trim();
    if trimmed.len() >= 10 && trimmed[..10].eq_ignore_ascii_case("captionpin") {
        let rest = trimmed[10..].trim();
        s.caption.pin_manual_text(rest);
        return;
    }
    if trimmed.len() >= 13 && trimmed[..13].eq_ignore_ascii_case("captionstatus") {
        let rest = trimmed[13..].trim();
        if !rest.is_empty() {
            s.caption.status = format!("Browser · {rest}");
        }
        return;
    }
    if trimmed.len() >= 12 && trimmed[..12].eq_ignore_ascii_case("captionfinal") {
        let rest = trimmed[12..].trim();
        if !rest.is_empty() {
            s.caption.cfg.enabled = true;
            s.caption
                .push_event(crate::caption::CaptionKind::Final, rest, 0.95);
            s.caption.status = "Web Speech (Live)".into();
        }
        return;
    }
    if trimmed.len() >= 14 && trimmed[..14].eq_ignore_ascii_case("captioninterim") {
        let rest = trimmed[14..].trim();
        if !rest.is_empty() {
            s.caption.cfg.enabled = true;
            s.caption
                .push_event(crate::caption::CaptionKind::Interim, rest, 0.78);
            s.caption.status = "Web Speech (Live)".into();
        }
        return;
    }
    let parts: Vec<&str> = trimmed.split_whitespace().collect();
    match parts.as_slice() {
        [op] => match op.to_ascii_lowercase().as_str() {
            "ftb" => s.ftb_on = !s.ftb_on,
            "masteraudioon" => s.master_on = true,
            "masteraudiooff" => s.master_on = false,
            "startrecording" => {
                if s.rec.is_none() {
                    s.rec = Some(now_secs);
                }
            }
            "stoprecording" => s.rec = None,
            "startstreaming" => {
                for (active, dest) in s.stream_active.iter_mut().zip(&s.cfg.streams) {
                    *active = dest.enabled && !dest.url.trim().is_empty();
                }
            }
            "stopstreaming" => s.stream_active.fill(false),
            "startexternal" => {
                if !s.external_active() {
                    s.toggle_external_route(0);
                }
            }
            "stopexternal" => {
                if s.external_active() {
                    s.toggle_external_route(0);
                }
            }
            "snapshot" => s.snapshot_req = true,
            "timerstart" => s.livedata.timer.start(std::time::Instant::now()),
            "timerpause" => s.livedata.timer.pause(),
            "timerreset" => s.livedata.timer.reset(),
            "scorehome" => s.livedata.scoreboard.home_score += 1,
            "scoreaway" => s.livedata.scoreboard.away_score += 1,
            "scorereset" => s.livedata.scoreboard.reset_scores(),
            "captionon" => s.caption.set_enabled(true),
            "captionoff" => s.caption.set_enabled(false),
            "captionpause" => s.caption.set_paused(true),
            "captionresume" => s.caption.set_paused(false),
            "captionclear" => s.caption.clear_active(),
            "captionexportsrt" => {
                if let Ok(p) = s.caption.export_srt() {
                    s.notice(&format!("Caption SRT saved: {}", p.display()));
                }
            }
            "captionexportvtt" => {
                if let Ok(p) = s.caption.export_vtt() {
                    s.notice(&format!("Caption VTT saved: {}", p.display()));
                }
            }
            _ => {}
        },
        [op, n] => match op.to_ascii_lowercase().as_str() {
            "captionprofile" => {
                if let Some(p) = crate::caption::CaptionProfile::parse(n) {
                    s.caption.set_profile(p);
                }
            }
            "activeinput" => {
                if let Ok(num) = n.parse::<usize>() {
                    let _ = s.perform_action(&format!("ActiveInput {num}"), now_secs);
                }
            }
            "audioon" => {
                if let Some(inp) = n
                    .parse::<usize>()
                    .ok()
                    .and_then(|i| i.checked_sub(1))
                    .and_then(|i| s.inputs.get_mut(i))
                {
                    inp.audio_on = true;
                }
            }
            "audiooff" => {
                if let Some(inp) = n
                    .parse::<usize>()
                    .ok()
                    .and_then(|i| i.checked_sub(1))
                    .and_then(|i| s.inputs.get_mut(i))
                {
                    inp.audio_on = false;
                }
            }
            "setmastervolume" => {
                if let Ok(v) = n.parse::<f32>() {
                    s.master_volume = v.clamp(0.0, 100.0);
                }
            }
            _ => {}
        },
        [op, n, v] if op.eq_ignore_ascii_case("setvolume") => {
            if let (Some(inp), Ok(vol)) = (
                n.parse::<usize>()
                    .ok()
                    .and_then(|i| i.checked_sub(1))
                    .and_then(|i| s.inputs.get_mut(i)),
                v.parse::<f32>(),
            ) {
                inp.volume = vol.clamp(0.0, 100.0);
            }
        }
        _ => {}
    }
}

#[test]
fn program_trigger_waits_without_blocking_the_switcher() {
    use crate::model::{Input, Kind};
    let mut switcher = Switcher::empty();
    let before = switcher.add(Input::new(0, "Before", Kind::Blank));
    let after = switcher.add(Input::new(0, "After", Kind::Blank));
    switcher.input_mut(after).unwrap().on_program = "Wait 100\nPreview 1".into();
    let start = Instant::now();
    switcher.output = Some(before);
    State::tick(&mut switcher, start);
    switcher.output = Some(after);
    State::tick(&mut switcher, start);
    State::tick(&mut switcher, start + Duration::from_millis(99));
    assert_ne!(switcher.preview, Some(before));
    State::tick(&mut switcher, start + Duration::from_millis(100));
    assert_eq!(switcher.preview, Some(before));
}

#[test]
fn web_controller_accepts_a_local_command() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let (send, receive) = mpsc::sync_channel(1);
    let (stroke_send, _stroke_receive) = mpsc::sync_channel(1);
    let worker = std::thread::spawn(move || {
        let (sock, peer) = listener.accept().unwrap();
        request_with_peer(
            sock,
            peer.ip(),
            &send,
            &stroke_send,
            &SharedState::default(),
            &WebConfig::default(),
        )
        .unwrap()
    });
    let mut client = TcpStream::connect(address).unwrap();
    client
        .set_read_timeout(Some(Duration::from_secs(2)))
        .unwrap();
    write!(client, "POST /command HTTP/1.1\r\nHost: {WEB_ADDRESS}\r\nX-LiveMix-Control: 1\r\nContent-Length: 3\r\n\r\nCut").unwrap();
    let mut response = String::new();
    client.read_to_string(&mut response).unwrap();
    assert!(response.starts_with("HTTP/1.1 202"));
    assert_eq!(receive.recv_timeout(Duration::from_secs(1)).unwrap(), "Cut");
    worker.join().unwrap();
}

#[test]
fn web_state_requires_the_local_host() {
    for host in [WEB_ADDRESS, "example.invalid"] {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let worker = std::thread::spawn(move || {
            let (send, _receive) = mpsc::sync_channel(1);
            let (strokes, _receive_strokes) = mpsc::sync_channel(1);
            let shared = SharedState::default();
            *shared.snapshot.lock().unwrap() = r#"{"program":3}"#.into();
            let (sock, peer) = listener.accept().unwrap();
            request_with_peer(
                sock,
                peer.ip(),
                &send,
                &strokes,
                &shared,
                &WebConfig::default(),
            )
            .unwrap();
        });
        let mut client = TcpStream::connect(address).unwrap();
        client
            .set_read_timeout(Some(Duration::from_secs(2)))
            .unwrap();
        write!(client, "GET /state HTTP/1.1\r\nHost: {host}\r\n\r\n").unwrap();
        let mut reply = String::new();
        client.read_to_string(&mut reply).unwrap();
        assert_eq!(reply.starts_with("HTTP/1.1 200"), host == WEB_ADDRESS);
        assert_eq!(reply.ends_with(r#"{"program":3}"#), host == WEB_ADDRESS);
        worker.join().unwrap();
    }
}

#[test]
fn web_controller_enforces_password_when_set() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let cfg = WebConfig {
        port: 8088,
        lan: true,
        username: "admin".into(),
        password: "secret".into(),
        allow_localhost: false,
        allow_controller: false,
        allow_tally: true,
        allow_api: false,
        ..WebConfig::default()
    };
    let worker = std::thread::spawn(move || {
        let (send, _receive) = mpsc::sync_channel(1);
        let (strokes, _receive_strokes) = mpsc::sync_channel(1);
        let shared = SharedState::default();
        *shared.snapshot.lock().unwrap() = r#"{"ok":true}"#.into();
        let (sock, _) = listener.accept().unwrap();
        request_with_peer(
            sock,
            "192.168.1.50".parse().unwrap(),
            &send,
            &strokes,
            &shared,
            &cfg,
        )
        .unwrap();
    });
    let mut client = TcpStream::connect(address).unwrap();
    client
        .set_read_timeout(Some(Duration::from_secs(2)))
        .unwrap();
    write!(
        client,
        "GET /state HTTP/1.1\r\nHost: 192.168.1.2:8088\r\n\r\n"
    )
    .unwrap();
    let mut reply = String::new();
    client.read_to_string(&mut reply).unwrap();
    assert!(reply.starts_with("HTTP/1.1 401"), "{reply}");
    worker.join().unwrap();
}

#[test]
fn web_controller_http_api_and_auth_exemptions() {
    let cfg = WebConfig {
        lan: true,
        username: "admin".into(),
        password: "secret".into(),
        allow_localhost: true,
        allow_controller: false,
        allow_tally: true,
        allow_api: false,
        lan_only: true,
        ..WebConfig::default()
    };
    let lan_ip: std::net::IpAddr = "192.168.1.20".parse().unwrap();
    let local_ip: std::net::IpAddr = "127.0.0.1".parse().unwrap();
    let public_ip: std::net::IpAddr = "8.8.8.8".parse().unwrap();
    assert!(is_lan_ip(lan_ip));
    assert!(is_lan_ip(local_ip));
    assert!(!is_lan_ip(public_ip));

    // Tally allowed without login from LAN
    assert!(check_auth(
        &cfg,
        lan_ip,
        PageKind::Tally,
        None,
        None,
        None,
        ""
    ));
    // API denied without login from LAN, allowed with Basic Auth, allowed from localhost
    assert!(!check_auth(
        &cfg,
        lan_ip,
        PageKind::Api,
        None,
        None,
        None,
        ""
    ));
    assert!(check_auth(
        &cfg,
        local_ip,
        PageKind::Api,
        None,
        None,
        None,
        ""
    ));
    assert!(check_auth(
        &cfg,
        lan_ip,
        PageKind::Api,
        None,
        None,
        Some("Basic YWRtaW46c2VjcmV0"),
        ""
    ));
    assert!(!check_auth(
        &cfg,
        lan_ip,
        PageKind::Api,
        None,
        None,
        Some("Basic d3Jvbmc6c2VjcmV0"),
        ""
    ));

    // /api/?Function=Cut works
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let (send, receive) = mpsc::sync_channel(1);
    let (stroke_send, _) = mpsc::sync_channel(1);
    let worker = std::thread::spawn(move || {
        let (sock, peer) = listener.accept().unwrap();
        request_with_peer(
            sock,
            peer.ip(),
            &send,
            &stroke_send,
            &SharedState::default(),
            &WebConfig::default(),
        )
        .unwrap();
    });
    let mut client = TcpStream::connect(address).unwrap();
    client
        .set_read_timeout(Some(Duration::from_secs(2)))
        .unwrap();
    write!(
        client,
        "GET /api/?Function=PreviewInput&Input=2 HTTP/1.1\r\nHost: {WEB_ADDRESS}\r\n\r\n"
    )
    .unwrap();
    let mut reply = String::new();
    client.read_to_string(&mut reply).unwrap();
    assert!(reply.starts_with("HTTP/1.1 200"), "{reply}");
    assert_eq!(
        receive.recv_timeout(Duration::from_secs(1)).unwrap(),
        "Preview 2"
    );
    worker.join().unwrap();
}

#[test]
fn tcp_api_handles_version_tally_and_function() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let stop = Arc::new(AtomicBool::new(false));
    let shared = Arc::new(SharedState::default());
    *shared.tally_code.lock().unwrap() = "012".into();
    let (send, receive) = mpsc::sync_channel(2);
    let worker_stop = stop.clone();
    let worker_shared = shared.clone();
    let worker = std::thread::spawn(move || {
        let (sock, _) = listener.accept().unwrap();
        let _ = handle_tcp_client(sock, &worker_stop, &worker_shared, &send);
    });
    let mut client = TcpStream::connect(address).unwrap();
    client
        .set_read_timeout(Some(Duration::from_secs(2)))
        .unwrap();
    let mut reader = BufReader::new(client.try_clone().unwrap());
    let mut line = String::new();
    reader.read_line(&mut line).unwrap();
    assert!(line.starts_with("VERSION OK"), "{line}");
    write!(client, "TALLY\r\nFUNCTION Cut\r\nQUIT\r\n").unwrap();
    client.flush().unwrap();
    line.clear();
    reader.read_line(&mut line).unwrap();
    assert_eq!(line.trim(), "TALLY OK 012");
    line.clear();
    reader.read_line(&mut line).unwrap();
    assert_eq!(line.trim(), "FUNCTION OK Cut");
    assert_eq!(receive.recv_timeout(Duration::from_secs(1)).unwrap(), "Cut");
    stop.store(true, Ordering::Release);
    worker.join().unwrap();
}

#[test]
fn web_telestrator_accepts_a_stroke_larger_than_16_kib() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let (send, _receive) = mpsc::sync_channel(1);
    let (stroke_send, stroke_receive) = mpsc::sync_channel(1);
    let worker = std::thread::spawn(move || {
        let (sock, peer) = listener.accept().unwrap();
        request_with_peer(
            sock,
            peer.ip(),
            &send,
            &stroke_send,
            &SharedState::default(),
            &WebConfig::default(),
        )
        .unwrap()
    });
    let points: Vec<[f32; 2]> = (0..1500).map(|i| [i as f32 / 1500.0, 0.5]).collect();
    let body =
        serde_json::json!({ "points": points, "colour": [255, 60, 60], "width": 0.1 }).to_string();
    assert!(body.len() > 16_384 && body.len() <= 65_536);
    let mut client = TcpStream::connect(address).unwrap();
    client
        .set_read_timeout(Some(Duration::from_secs(2)))
        .unwrap();
    write!(
        client,
        "POST /telestrator/stroke HTTP/1.1\r\nHost: {WEB_ADDRESS}\r\nX-LiveMix-Control: 1\r\nContent-Length: {}\r\n\r\n{body}",
        body.len()
    ).unwrap();
    let mut reply = String::new();
    client.read_to_string(&mut reply).unwrap();
    assert!(reply.starts_with("HTTP/1.1 202"), "{reply}");
    let stroke = stroke_receive.recv_timeout(Duration::from_secs(1)).unwrap();
    assert_eq!(stroke.points.len(), 1500);
    worker.join().unwrap();
}

#[test]
fn extracted_web_assets_are_loaded_and_valid() {
    assert!(WEB_PAGE.contains("<title>LiveMix Web Controller</title>"));
    assert!(WEB_PAGE.contains("/video/preview.jpg"));
    assert!(WEB_PAGE.contains("/video/output.jpg"));
    assert!(WEB_PAGE.contains("href=\"/tally\""));
    assert!(TALLY_PAGE.contains("<title>LiveMix Tally</title>"));
    assert!(TALLY_PAGE.contains("/api/tally"));
    assert!(TELESTRATOR_PAGE.contains("<title>LiveMix Telestrator</title>"));
    assert!(TELESTRATOR_PAGE.contains("/telestrator/stroke"));
}
