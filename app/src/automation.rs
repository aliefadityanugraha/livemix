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
const WEB_PAGE: &str = r#"<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1,maximum-scale=1,user-scalable=no">
<title>LiveMix Web Controller</title>
<style>
  :root{
    --bg:#0d1117;--panel:#161b22;--card:#1c232d;--border:#2d3643;
    --text:#e6edf3;--dim:#8b949e;--blue:#2f6fed;--blue-soft:rgba(47,111,237,.22);
    --green:#16a34a;--green-soft:rgba(22,163,74,.20);
    --amber:#f59e0b;--amber-soft:rgba(245,158,11,.20);
    --red:#dc2626;--red-soft:rgba(220,38,38,.24);
    --cyan:#06b6d4;--radius:10px;
  }
  *{box-sizing:border-box}
  html,body{margin:0;background:var(--bg);color:var(--text);font:14px/1.35 system-ui,-apple-system,Segoe UI,Roboto,sans-serif;-webkit-tap-highlight-color:transparent}
  .wrap{max-width:1120px;margin:0 auto;padding:12px 14px 72px;display:flex;flex-direction:column;gap:12px}
  header{display:flex;align-items:center;justify-content:space-between;gap:10px;flex-wrap:wrap;background:var(--panel);border:1px solid var(--border);border-radius:var(--radius);padding:10px 14px}
  .brand{display:flex;align-items:center;gap:9px;font-weight:700;font-size:16px;letter-spacing:.2px}
  .dot{width:10px;height:10px;border-radius:50%;background:var(--red);box-shadow:0 0 8px var(--red);flex:none}
  .dot.ok{background:#22c55e;box-shadow:0 0 8px #22c55e}
  .pills{display:flex;align-items:center;gap:6px;flex-wrap:wrap}
  .pill{font-size:11px;font-weight:700;padding:4px 8px;border-radius:999px;background:var(--card);border:1px solid var(--border);color:var(--dim);letter-spacing:.4px}
  .pill.on-red{background:var(--red);border-color:#f87171;color:#fff}
  .pill.on-green{background:var(--green);border-color:#4ade80;color:#fff}
  .pill.on-amber{background:var(--amber);border-color:#fcd34d;color:#111}
  a.nav{color:#fff;text-decoration:none;background:var(--card);border:1px solid var(--border);border-radius:8px;padding:6px 11px;font-size:12px;font-weight:600}
  a.nav:hover{border-color:var(--blue);background:var(--blue-soft)}

  .tally-grid{display:grid;grid-template-columns:1fr 1fr;gap:10px}
  .tally{background:var(--panel);border:2px solid var(--border);border-radius:var(--radius);padding:12px 14px;min-height:68px;display:flex;flex-direction:column;justify-content:center}
  .tally.pvw{border-color:var(--amber);background:linear-gradient(135deg,var(--amber-soft),var(--panel) 60%)}
  .tally.pgm{border-color:var(--green);background:linear-gradient(135deg,var(--green-soft),var(--panel) 60%)}
  .tally small{font-size:11px;font-weight:700;letter-spacing:.9px;color:var(--dim)}
  .tally.pvw small{color:#fbbf24}
  .tally.pgm small{color:#4ade80}
  .tally .name{font-size:20px;font-weight:700;margin-top:2px;white-space:nowrap;overflow:hidden;text-overflow:ellipsis}

  .card{background:var(--panel);border:1px solid var(--border);border-radius:var(--radius);padding:12px}
  .card h2{margin:0 0 10px;font-size:11px;font-weight:700;letter-spacing:.9px;text-transform:uppercase;color:var(--dim);display:flex;justify-content:space-between;align-items:center}

  .actions{display:grid;grid-template-columns:repeat(5,1fr);gap:8px}
  button{font:inherit;cursor:pointer;color:var(--text);background:var(--card);border:1px solid var(--border);border-radius:8px;padding:10px 8px;font-weight:600;transition:.12s ease}
  button:hover:not(:disabled){border-color:#60a5fa;filter:brightness(1.08)}
  button:active:not(:disabled){transform:scale(.97)}
  button:disabled{opacity:.38;cursor:not-allowed}
  .btn-cut{background:#1d4ed8;border-color:#60a5fa;color:#fff;font-size:15px;letter-spacing:.5px}
  .btn-fade{background:#243447;border-color:#4b6b8a;color:#fff}
  .btn-ftb{background:#2d2d33;color:#e5e7eb}
  .btn-ftb.on{background:var(--red);border-color:#f87171;color:#fff}
  .btn-out.on{background:var(--red);border-color:#f87171;color:#fff}

  .inputs-grid{display:grid;grid-template-columns:repeat(auto-fill,minmax(145px,1fr));gap:8px}
  .inp{background:var(--card);border:2px solid var(--border);border-radius:9px;padding:9px;display:flex;flex-direction:column;gap:8px;transition:.12s ease}
  .inp.is-pvw{border-color:var(--amber);background:var(--amber-soft)}
  .inp.is-pgm{border-color:var(--green);background:var(--green-soft)}
  .inp-top{display:flex;align-items:center;gap:6px;min-width:0}
  .inp-num{font-size:11px;font-weight:800;min-width:22px;height:22px;border-radius:5px;display:grid;place-items:center;background:#0d1117;color:var(--dim);flex:none}
  .inp.is-pvw .inp-num{background:var(--amber);color:#111}
  .inp.is-pgm .inp-num{background:var(--green);color:#fff}
  .inp-name{font-size:13px;font-weight:600;white-space:nowrap;overflow:hidden;text-overflow:ellipsis}
  .inp-btns{display:grid;grid-template-columns:1fr 1fr;gap:5px}
  .inp-btns button{padding:6px 4px;font-size:11px;border-radius:6px}
  .inp-btns .cut-mini{background:#1e3a5f;border-color:#3b82f6;color:#fff}

  .ov-grid{display:grid;grid-template-columns:repeat(8,1fr);gap:6px}
  .ov-btn.on{background:var(--cyan);border-color:#67e8f9;color:#082f49;font-weight:800}

  .out-grid{display:grid;grid-template-columns:repeat(4,1fr);gap:8px}

  .audio-list{display:flex;flex-direction:column;gap:8px}
  .aud-row{display:grid;grid-template-columns:150px 42px 1fr 44px;gap:10px;align-items:center;background:var(--card);border:1px solid var(--border);border-radius:8px;padding:8px 10px}
  .aud-name{font-weight:600;font-size:13px;white-space:nowrap;overflow:hidden;text-overflow:ellipsis}
  .aud-mute{padding:6px;font-size:13px;font-weight:700;border-radius:6px;background:#166534;border-color:#22c55e;color:#fff}
  .aud-mute.muted{background:var(--red);border-color:#f87171}
  .aud-val{font-size:12px;color:var(--dim);text-align:right;font-variant-numeric:tabular-nums}
  input[type=range]{width:100%;accent-color:var(--blue);cursor:pointer}

  #authGate{position:fixed;inset:0;background:rgba(13,17,23,.92);display:none;place-items:center;padding:16px;z-index:50}
  #authGate.show{display:grid}
  .auth-box{background:var(--panel);border:1px solid var(--border);border-radius:12px;padding:20px;width:100%;max-width:340px;display:flex;flex-direction:column;gap:10px}
  .auth-box h3{margin:0;font-size:16px}
  .auth-box input{background:var(--card);border:1px solid var(--border);color:var(--text);border-radius:8px;padding:10px;font:inherit}
  .auth-err{color:#f87171;font-size:12px;min-height:16px}
  #toast{position:fixed;left:50%;bottom:14px;transform:translateX(-50%);background:#1f2937;border:1px solid var(--border);color:#fff;padding:8px 16px;border-radius:999px;font-size:12px;font-weight:600;box-shadow:0 8px 24px rgba(0,0,0,.5);opacity:0;pointer-events:none;transition:.18s ease}
  #toast.show{opacity:1}
  #toast.err{background:#7f1d1d;border-color:#f87171}

  @media (max-width:720px){
    .tally-grid{grid-template-columns:1fr}
    .actions{grid-template-columns:repeat(3,1fr)}
    .ov-grid{grid-template-columns:repeat(4,1fr)}
    .out-grid{grid-template-columns:repeat(2,1fr)}
    .aud-row{grid-template-columns:110px 40px 1fr 38px;gap:6px}
  }
</style>
</head>
<body>
<div class="wrap">
  <header>
    <div class="brand"><span id="connDot" class="dot"></span><span>LiveMix Controller</span></div>
    <div class="pills">
      <span id="pillRec" class="pill">REC</span>
      <span id="pillStrm" class="pill">STREAM</span>
      <span id="pillExt" class="pill">EXT</span>
      <span id="pillFps" class="pill">FPS –</span>
      <a class="nav" href="/telestrator/">Telestrator</a>
    </div>
  </header>

  <section class="tally-grid">
    <div class="tally pvw"><small>PREVIEW</small><div id="pvwName" class="name">—</div></div>
    <div class="tally pgm"><small>PROGRAM (ON AIR)</small><div id="pgmName" class="name">—</div></div>
  </section>

  <section class="card">
    <h2><span>Transitions</span><span>Keys: Space Cut · F Fade · 1–9 Preview</span></h2>
    <div class="actions">
      <button class="btn-cut" onclick="send('Cut')">CUT</button>
      <button class="btn-fade" onclick="send('Fade 500')">FADE 0.5s</button>
      <button class="btn-fade" onclick="send('Fade 1000')">FADE 1s</button>
      <button class="btn-fade" onclick="send('Fade 2000')">FADE 2s</button>
      <button id="btnFtb" class="btn-ftb" onclick="send('FTB')">FTB</button>
    </div>
  </section>

  <section class="card">
    <h2><span>Inputs</span><span id="inputCount">0 inputs</span></h2>
    <div id="inputs" class="inputs-grid"></div>
  </section>

  <section class="card">
    <h2>Overlays</h2>
    <div id="overlays" class="ov-grid"></div>
  </section>

  <section class="card">
    <h2>Outputs &amp; Capture</h2>
    <div class="out-grid">
      <button id="btnRec" class="btn-out" onclick="toggleOut('rec')">● Record</button>
      <button id="btnStrm" class="btn-out" onclick="toggleOut('strm')">▲ Stream</button>
      <button id="btnExt" class="btn-out" onclick="toggleOut('ext')">◧ External</button>
      <button onclick="send('Snapshot')">📷 Snapshot</button>
    </div>
  </section>

  <section class="card">
    <h2>Audio Mixer</h2>
    <div id="audio" class="audio-list"></div>
  </section>
</div>
<div id="authGate">
  <form class="auth-box" onsubmit="submitPassword(event)">
    <h3>🔒 LiveMix Controller Locked</h3>
    <div style="font-size:12px;color:var(--dim)">Enter the password set in LiveMix → Settings → Web Controller.</div>
    <input id="pwInput" type="password" placeholder="Password" autocomplete="current-password" required>
    <div id="authErr" class="auth-err"></div>
    <button type="submit" class="btn-cut">Unlock</button>
  </form>
</div>
<div id="toast" role="status"></div>

<script>
let lastState = null;
let prevJson = '';
let toastTimer = null;
let draggingAudio = false;
let webPassword = sessionStorage.getItem('livemix_pw') || '';

function authHeaders(extra){
  const h = Object.assign({}, extra || {});
  if (webPassword) h['X-LiveMix-Password'] = webPassword;
  return h;
}

function showAuth(msg){
  document.querySelector('#authGate').className = 'show';
  document.querySelector('#authErr').textContent = msg || '';
  document.querySelector('#pwInput').focus();
}

function submitPassword(e){
  e.preventDefault();
  webPassword = document.querySelector('#pwInput').value;
  sessionStorage.setItem('livemix_pw', webPassword);
  document.querySelector('#authErr').textContent = '';
  document.querySelector('#authGate').className = '';
  prevJson = '';
  refresh();
}

function showToast(text, isErr){
  const el = document.querySelector('#toast');
  el.textContent = text;
  el.className = 'show' + (isErr ? ' err' : '');
  clearTimeout(toastTimer);
  toastTimer = setTimeout(() => { el.className = ''; }, 2200);
}

async function send(command){
  try {
    const res = await fetch('/command', {
      method:'POST',
      headers:authHeaders({'X-LiveMix-Control':'1'}),
      body:command
    });
    if (res.status === 401) {
      showAuth('Password required or incorrect');
      return;
    }
    const txt = await res.text();
    showToast(txt || (res.ok ? 'OK' : 'Error'), !res.ok);
    if (res.ok) setTimeout(refresh, 80);
  } catch {
    showToast('Connection failed', true);
  }
}

function toggleOut(kind){
  if (!lastState) return;
  if (kind === 'rec') send(lastState.recording ? 'StopRecording' : 'StartRecording');
  if (kind === 'strm') send(lastState.streaming ? 'StopStreaming' : 'StartStreaming');
  if (kind === 'ext') send(lastState.external ? 'StopExternal' : 'StartExternal');
}

function render(s){
  lastState = s;
  const dot = document.querySelector('#connDot');
  dot.className = 'dot ok';
  const findName = id => {
    const found = (s.inputs || []).find(i => i.id === id);
    return found ? (found.number + ' · ' + found.name) : '—';
  };
  document.querySelector('#pvwName').textContent = findName(s.preview);
  document.querySelector('#pgmName').textContent = findName(s.program);
  document.querySelector('#pillRec').className = 'pill' + (s.recording ? ' on-red' : '');
  document.querySelector('#pillStrm').className = 'pill' + (s.streaming ? ' on-red' : '');
  document.querySelector('#pillExt').className = 'pill' + (s.external ? ' on-amber' : '');
  const fps = s.stats && s.stats.fps != null ? Math.round(s.stats.fps) : '–';
  document.querySelector('#pillFps').textContent = 'FPS ' + fps;
  document.querySelector('#btnFtb').className = 'btn-ftb' + (s.ftb ? ' on' : '');
  document.querySelector('#btnRec').className = 'btn-out' + (s.recording ? ' on' : '');
  document.querySelector('#btnRec').textContent = s.recording ? '■ Stop Record' : '● Record';
  document.querySelector('#btnStrm').className = 'btn-out' + (s.streaming ? ' on' : '');
  document.querySelector('#btnStrm').textContent = s.streaming ? '■ Stop Stream' : '▲ Stream';
  document.querySelector('#btnExt').className = 'btn-out' + (s.external ? ' on' : '');
  document.querySelector('#btnExt').textContent = s.external ? '■ Stop External' : '◧ External';

  const inputs = s.inputs || [];
  document.querySelector('#inputCount').textContent = inputs.length + ' inputs';
  document.querySelector('#inputs').replaceChildren(...inputs.map(src => {
    const box = document.createElement('div');
    const cls = src.id === s.program ? ' is-pgm' : src.id === s.preview ? ' is-pvw' : '';
    box.className = 'inp' + cls;
    const top = document.createElement('div');
    top.className = 'inp-top';
    const num = document.createElement('span');
    num.className = 'inp-num';
    num.textContent = src.number;
    const nm = document.createElement('span');
    nm.className = 'inp-name';
    nm.textContent = src.name;
    nm.title = src.name;
    top.append(num, nm);
    const btns = document.createElement('div');
    btns.className = 'inp-btns';
    const pvw = document.createElement('button');
    pvw.textContent = 'PVW';
    pvw.onclick = () => send('Preview ' + src.number);
    const cut = document.createElement('button');
    cut.className = 'cut-mini';
    cut.textContent = 'CUT';
    cut.onclick = () => send('ActiveInput ' + src.number);
    btns.append(pvw, cut);
    box.append(top, btns);
    return box;
  }));

  document.querySelector('#overlays').replaceChildren(...(s.overlays || []).map((ov, i) => {
    const b = document.createElement('button');
    b.className = 'ov-btn' + (ov.on ? ' on' : '');
    b.textContent = 'OV ' + (i + 1);
    b.disabled = !ov.assigned && !ov.on;
    b.setAttribute('aria-pressed', ov.on);
    b.onclick = () => send('Overlay ' + (i + 1));
    return b;
  }));

  if (!draggingAudio) {
    const rows = [];
    rows.push(audioRow('Master', s.master_on !== false, Math.round(s.master_volume ?? 100),
      () => send(s.master_on !== false ? 'MasterAudioOff' : 'MasterAudioOn'),
      v => send('SetMasterVolume ' + v)));
    for (const src of inputs.filter(i => i.has_audio)) {
      const on = src.audio_on !== false;
      rows.push(audioRow(src.number + ' · ' + src.name, on, Math.round(src.volume ?? 100),
        () => send((on ? 'AudioOff ' : 'AudioOn ') + src.number),
        v => send('SetVolume ' + src.number + ' ' + v)));
    }
    document.querySelector('#audio').replaceChildren(...rows);
  }
}

function audioRow(title, on, vol, onMute, onVol){
  const row = document.createElement('div');
  row.className = 'aud-row';
  const name = document.createElement('div');
  name.className = 'aud-name';
  name.textContent = title;
  name.title = title;
  const mute = document.createElement('button');
  mute.className = 'aud-mute' + (on ? '' : ' muted');
  mute.textContent = on ? '🔊' : '🔇';
  mute.title = on ? 'Mute' : 'Unmute';
  mute.onclick = onMute;
  const slider = document.createElement('input');
  slider.type = 'range'; slider.min = 0; slider.max = 100; slider.value = vol;
  const val = document.createElement('div');
  val.className = 'aud-val';
  val.textContent = vol + '%';
  slider.onpointerdown = () => { draggingAudio = true; };
  slider.onpointerup = () => { draggingAudio = false; };
  slider.oninput = () => { val.textContent = slider.value + '%'; };
  slider.onchange = () => { draggingAudio = false; onVol(slider.value); };
  row.append(name, mute, slider, val);
  return row;
}

async function refresh(){
  try {
    const res = await fetch('/state', {cache:'no-store', headers:authHeaders()});
    if (res.status === 401) {
      showAuth(webPassword ? 'Incorrect password' : '');
      return;
    }
    const txt = await res.text();
    if (txt !== prevJson) {
      prevJson = txt;
      render(JSON.parse(txt));
    }
  } catch {
    prevJson = '';
    document.querySelector('#connDot').className = 'dot';
    document.querySelector('#pvwName').textContent = 'Disconnected';
    document.querySelector('#pgmName').textContent = 'Disconnected';
  } finally {
    setTimeout(refresh, 400);
  }
}

document.addEventListener('keydown', e => {
  if (['INPUT','TEXTAREA','SELECT'].includes(e.target.tagName)) return;
  if (e.code === 'Space') { e.preventDefault(); send('Cut'); }
  else if (e.key === 'f' || e.key === 'F') { send('Fade 500'); }
  else if (e.key >= '1' && e.key <= '9') { send('Preview ' + e.key); }
});

refresh();
</script>
</body>
</html>"#;

/// Telestrator page of the original (\telestrator\), drawing over the program picture.
const TELESTRATOR_PAGE: &str = r#"<!doctype html><meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1, maximum-scale=1, user-scalable=no">
<title>LiveMix Telestrator</title>
<style>
  html,body{margin:0;height:100%;background:#111;color:#eee;font:13px system-ui,sans-serif;overflow:hidden}
  #bar{display:flex;gap:6px;align-items:center;padding:6px;flex-wrap:wrap}
  #bar button{background:#293038;color:#eee;border:1px solid #404b56;border-radius:3px;padding:5px 9px}
  .sw{width:26px;height:26px;border-radius:3px;border:2px solid #111;padding:0}
  .sw.on{border-color:#fff}
  #canvas{position:absolute;inset:44px 0 0 0;width:100%;height:calc(100% - 44px);touch-action:none;background:#000}
</style>
<div id="bar">
  <span>Colour</span>
  <button class="sw on" data-c="255,60,60" style="background:rgb(255,60,60)"></button>
  <button class="sw" data-c="60,220,60" style="background:rgb(60,220,60)"></button>
  <button class="sw" data-c="60,120,255" style="background:rgb(60,120,255)"></button>
  <button class="sw" data-c="255,220,60" style="background:rgb(255,220,60)"></button>
  <button class="sw" data-c="255,255,255" style="background:rgb(255,255,255)"></button>
  <span>Width</span><input id="width" type="range" min="1" max="24" value="7">
  <button id="undo">Undo</button><button id="clear">Clear</button>
  <span id="status" role="status"></span>
</div>
<canvas id="canvas"></canvas>
<script>
const canvas = document.querySelector('#canvas'), ctx = canvas.getContext('2d');
const status = document.querySelector('#status');
let colour = [255,60,60], drawing = false, points = [], local = [];
function resize() {
  canvas.width = canvas.clientWidth; canvas.height = canvas.clientHeight;
  redraw();
}
function redraw() {
  ctx.clearRect(0, 0, canvas.width, canvas.height);
  for (const s of local) line(s);
}
function line(s) {
  if (s.points.length < 1) return;
  ctx.strokeStyle = `rgb(${s.colour[0]},${s.colour[1]},${s.colour[2]})`;
  ctx.lineWidth = Math.max(1, s.width * canvas.clientHeight);
  ctx.lineCap = 'round'; ctx.lineJoin = 'round';
  ctx.beginPath();
  const at = p => [p[0] * canvas.width, p[1] * canvas.height];
  let [x, y] = at(s.points[0]); ctx.moveTo(x, y);
  for (const p of s.points.slice(1)) { [x, y] = at(p); ctx.lineTo(x, y); }
  if (s.points.length === 1) ctx.lineTo(x + 0.1, y + 0.1);
  ctx.stroke();
}
async function post(payload) {
  try {
    const response = await fetch('/telestrator/stroke', {method:'POST',
      headers:{'X-LiveMix-Control':'1','Content-Type':'application/json'}, body:JSON.stringify(payload)});
    status.textContent = response.ok ? '' : 'Not accepted';
  } catch { status.textContent = 'Connection failed'; }
}
function point(event) {
  const r = canvas.getBoundingClientRect();
  return [Math.min(1, Math.max(0, (event.clientX - r.left) / r.width)),
          Math.min(1, Math.max(0, (event.clientY - r.top) / r.height))];
}
function stroke() {
  return {points, colour, width: Number(document.querySelector('#width').value) / 1080 * 24};
}
canvas.addEventListener('pointerdown', event => {
  canvas.setPointerCapture(event.pointerId);
  drawing = true; points = [point(event)];
  const preview = stroke(); local.push(preview);
  redraw();
});
canvas.addEventListener('pointermove', event => {
  if (!drawing) return;
  points.push(point(event));
  local[local.length - 1] = stroke();
  redraw();
});
canvas.addEventListener('pointerup', async () => {
  if (!drawing) return;
  drawing = false;
  if (points.length === 0) return;
  await post(stroke());
});
document.querySelectorAll('.sw').forEach(button => button.addEventListener('click', () => {
  document.querySelectorAll('.sw').forEach(other => other.classList.remove('on'));
  button.classList.add('on');
  colour = button.dataset.c.split(',').map(Number);
}));
document.querySelector('#undo').addEventListener('click', async () => {
  local.pop(); redraw(); await post({undo:true});
});
document.querySelector('#clear').addEventListener('click', async () => {
  local.length = 0; redraw(); await post({clear:true});
});
addEventListener('resize', resize);
resize();
</script>"#;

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

#[derive(Clone, Debug)]
pub struct WebConfig {
    pub port: u16,
    pub lan: bool,
    pub password: String,
}

impl Default for WebConfig {
    fn default() -> Self {
        Self {
            port: 8088,
            lan: false,
            password: String::new(),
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

pub struct Remote {
    requests: mpsc::Receiver<String>,
    strokes: mpsc::Receiver<StrokeMessage>,
    snapshot: Arc<Mutex<String>>,
    last_publish: Cell<Option<Instant>>,
    stop: Arc<AtomicBool>,
    port: u16,
    lan: bool,
}

impl Drop for Remote {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
    }
}

impl Remote {
    pub fn start() -> std::io::Result<Self> {
        Self::start_with(&WebConfig::default())
    }

    pub fn start_with(cfg: &WebConfig) -> std::io::Result<Self> {
        let port = if cfg.port == 0 { 8088 } else { cfg.port };
        let bind_ip = if cfg.lan { "0.0.0.0" } else { "127.0.0.1" };
        let listener = TcpListener::bind((bind_ip, port))?;
        listener.set_nonblocking(true)?;
        let (tx, requests) = mpsc::sync_channel(8);
        let (stroke_tx, strokes) = mpsc::sync_channel(64);
        let stop = Arc::new(AtomicBool::new(false));
        let running = stop.clone();
        let snapshot = Arc::new(Mutex::new("{}".into()));
        let worker_snapshot = snapshot.clone();
        let worker_cfg = WebConfig {
            port,
            lan: cfg.lan,
            password: cfg.password.clone(),
        };
        std::thread::spawn(move || {
            while !running.load(Ordering::Acquire) {
                match listener.accept() {
                    Ok((socket, _)) => {
                        let _ = request(socket, &tx, &stroke_tx, &worker_snapshot, &worker_cfg);
                    }
                    Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                        std::thread::sleep(Duration::from_millis(25))
                    }
                    Err(_) => break,
                }
            }
        });
        Ok(Self {
            requests,
            strokes,
            stop,
            snapshot,
            last_publish: Cell::new(None),
            port,
            lan: cfg.lan,
        })
    }

    pub fn url(&self) -> String {
        if self.lan {
            if let Some(ip) = local_lan_ip() {
                return format!("http://{ip}:{}", self.port);
            }
        }
        format!("http://127.0.0.1:{}", self.port)
    }

    pub fn port(&self) -> u16 {
        self.port
    }

    pub fn is_lan(&self) -> bool {
        self.lan
    }

    pub fn publish(&self, switcher: &Switcher, now: Instant, stats: &Stats) {
        if self
            .last_publish
            .get()
            .is_some_and(|last| now.duration_since(last) < Duration::from_millis(250))
        {
            return;
        }
        self.last_publish.set(Some(now));
        let inputs: Vec<_> = switcher
            .inputs
            .iter()
            .enumerate()
            .map(|(index, input)| {
                serde_json::json!({
                    "id": input.id,
                    "number": index + 1,
                    "name": input.title,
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
            "stats": stats.to_json(),
        })
        .to_string();
        *self
            .snapshot
            .lock()
            .unwrap_or_else(|error| error.into_inner()) = snapshot;
    }

    pub fn receive(&self) -> Option<String> {
        self.requests.try_recv().ok()
    }

    /// Latest Telestrator stroke or action from the web page.
    pub fn receive_stroke(&self) -> Option<StrokeMessage> {
        self.strokes.try_recv().ok()
    }
}

fn request(
    mut socket: TcpStream,
    tx: &mpsc::SyncSender<String>,
    strokes: &mpsc::SyncSender<StrokeMessage>,
    snapshot: &Mutex<String>,
    cfg: &WebConfig,
) -> std::io::Result<()> {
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
    let mut host = cfg.lan;
    let mut authorized = false;
    let mut pw_ok = cfg.password.is_empty();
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
            if header.eq_ignore_ascii_case("X-LiveMix-Password") && !cfg.password.is_empty() {
                pw_ok = value.trim() == cfg.password;
            }
            if header.eq_ignore_ascii_case("Content-Length") {
                size = value.trim().parse::<usize>().ok();
            }
        }
    }
    if host && request_line.starts_with("GET /state HTTP/1.") {
        drop(input);
        if !pw_ok {
            return response(
                &mut socket,
                "401 Unauthorized",
                "text/plain",
                "Unauthorized",
            );
        }
        let snapshot = snapshot
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .clone();
        return response(&mut socket, "200 OK", "application/json", &snapshot);
    }
    let (status, mime, body) = if host && request_line.starts_with("GET / HTTP/1.") {
        ("200 OK", "text/html", WEB_PAGE)
    } else if host
        && (request_line.starts_with("GET /telestrator/ HTTP/1.")
            || request_line.starts_with("GET /telestrator HTTP/1."))
    {
        ("200 OK", "text/html", TELESTRATOR_PAGE)
    } else if host && authorized && request_line.starts_with("POST /command HTTP/1.") {
        if !pw_ok {
            return response(
                &mut socket,
                "401 Unauthorized",
                "text/plain",
                "Unauthorized",
            );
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
    } else if host && authorized && request_line.starts_with("POST /telestrator/stroke HTTP/1.") {
        if !pw_ok {
            return response(
                &mut socket,
                "401 Unauthorized",
                "text/plain",
                "Unauthorized",
            );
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
    write!(socket, "HTTP/1.1 {status}\r\nContent-Type: {mime}; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len())
}

pub fn is_web_action(command: &str) -> bool {
    let parts: Vec<&str> = command.split_whitespace().collect();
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
        ),
        [op, n] => match op.to_ascii_lowercase().as_str() {
            "activeinput" | "audioon" | "audiooff" => n.parse::<usize>().is_ok_and(|v| v > 0),
            "setmastervolume" => n.parse::<f32>().is_ok_and(|v| (0.0..=100.0).contains(&v)),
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
    let parts: Vec<&str> = command.split_whitespace().collect();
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
            _ => {}
        },
        [op, n] => match op.to_ascii_lowercase().as_str() {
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
        request(
            listener.accept().unwrap().0,
            &send,
            &stroke_send,
            &Mutex::new("{}".into()),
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
            request(
                listener.accept().unwrap().0,
                &send,
                &strokes,
                &Mutex::new(r#"{"program":3}"#.into()),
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
        lan: false,
        password: "secret".into(),
    };
    let worker = std::thread::spawn(move || {
        let (send, _receive) = mpsc::sync_channel(1);
        let (strokes, _receive_strokes) = mpsc::sync_channel(1);
        request(
            listener.accept().unwrap().0,
            &send,
            &strokes,
            &Mutex::new(r#"{"ok":true}"#.into()),
            &cfg,
        )
        .unwrap();
    });
    let mut client = TcpStream::connect(address).unwrap();
    client
        .set_read_timeout(Some(Duration::from_secs(2)))
        .unwrap();
    write!(client, "GET /state HTTP/1.1\r\nHost: {WEB_ADDRESS}\r\n\r\n").unwrap();
    let mut reply = String::new();
    client.read_to_string(&mut reply).unwrap();
    assert!(reply.starts_with("HTTP/1.1 401"), "{reply}");
    worker.join().unwrap();
}

#[test]
fn web_telestrator_accepts_a_stroke_larger_than_16_kib() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let (send, _receive) = mpsc::sync_channel(1);
    let (stroke_send, stroke_receive) = mpsc::sync_channel(1);
    let worker = std::thread::spawn(move || {
        request(
            listener.accept().unwrap().0,
            &send,
            &stroke_send,
            &Mutex::new("{}".into()),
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
