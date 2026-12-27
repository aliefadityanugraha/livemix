# Changelog

## v0.0.1-alpha.10 — 2026-12-27

- **Live Caption & Subtitles** (`app/src/caption/`, `app/src/ui/caption.rs`, `app/assets/web/caption.html`): non-blocking 16 kHz mono PCM audio tap with bounded ring buffer, direct system microphone/loopback capture (`audio.rs` `Buffer::drain_stereo`) and live Audio Signal VU meter, failover state machine, and `.srt`/`.vtt` export. Supports three engines:
  1. **Browser Web Speech** (Chrome / Edge) controlled either in the **background headless** directly inside LiveMix or via the standalone `/caption/` studio page (with automatic mic release to prevent Intel SST conflicts and exponential-backoff auto-reconnect).
  2. **Offline Local Whisper AI** (`whisper-cli` bundled in Windows/Linux releases) with persistent on-disk downloader for 6 GGML models (`tiny`, `base`, `small-q5_1`, `medium-q5_0`, `large-v3-turbo-q5_0`, `large-v3-q5_0`), priority detection, adaptive per-model timeouts, CPU thread capping, and unique per-worker temporary WAV filenames.
  3. **Deepgram Cloud WebSocket** (`wss://` via `rustls-tls-webpki-roots` on `tungstenite`) with hotwords and custom correction dictionary.
  Includes dual **16:9 & 9:16** overlay rendering, left-to-right word pagination (`max_words`), per-word animations (`SlideUp`, `PopScale`, `FadeIn`, `Typewriter`) without full-line flicker, a compact **Pratinjau Live** card in `Mesin & Input`, manual Pin text, and Web Controller mirroring (`/api/`).

- **Modular Modern Broadcast Theming** (`app/src/ui/theme.rs`, `app/src/ui/gradients.rs`, `app/src/ui/widgets.rs`, `app/src/settings/display.rs`): added 4 presets (`Midnight Slate`, `Obsidian Cyan`, `Studio Graphite`, `Broadcast Emerald`), `MotionLevel` (`High`, `Subtle`, `Low Power`) with reduced-motion and ambient-glow gating, lightweight `egui::Mesh` backdrop gradients, elevation/tally/meter tokens, `#[serde(default)]` persistence, and a unified **Theme** selector + **Reset to Default** in **Settings → Display**.

- **Vector Icon System & UI/UX Polish** (`app/src/ui/icons.rs`, `app/src/desk.rs`, `app/src/sources.rs`, `app/src/mixer.rs`, `app/src/ui.rs`, `app/src/settings/about.rs`, `app/src/main.rs`): added 23 DPI-independent painted vector icons across the top/bottom bars, **Add Input** 29-item sidebar, **Live Caption**, **Live Data**, and **Settings**; redesigned **Audio Settings — Master** with a vertical left sidebar (**Output**, **Limiter**, **Loudness**); added live previews across **Input Settings** tabs and a **Virtual Set** selector directly in **Add Input**; added **Live Audio Check** with VU meter (`app/src/ui/audio_check.rs`); added **Input Categories** manager (`app/src/ui/categories.rs`); added workspace **Undo/Redo** (`app/src/history.rs`); enriched **Settings → About** with 4 themed cards (version, key features, system/runtime diagnostics, NDI & MIT license viewers); and updated the main window title dynamically to `LiveMix v<version>`.

- **Live Data, Event Timer & Scoreboard** (`app/src/livedata.rs`, `app/src/ui/livedata.rs`): added real-time **Event Timer** (Countdown / Count-up / Clock), 2-team **Scoreboard**, and **JSON/CSV Data Sources** bound to GT Title fields with live field dropdowns, case-insensitive matching, active binding hints, and immediate push.

- **Portable Project Bundles (`.zip`)** (`app/src/bundle.rs`, `app/src/desk.rs`): added streaming export/import of self-contained `.zip` project archives (`.livemix` preset + referenced media files) with XML escaping and path rewriting.

- **Vertical Layout Editor (9:16) Overlay Rotation** (`app/src/model.rs`, `app/src/desk.rs`, `app/src/ui/vertical_editor.rs`): added per-overlay `0° / 90° / 180° / 270°` rotation with preset persistence and mesh rotation rendering.

- **Linux Support & CI Release Packaging** (`.github/workflows/release.yml`, `app/src/media_linux.rs`, `app/src/decklink_linux.rs`): added Linux x64 release packaging (`LiveMix-Linux-x64.tar.gz` with bundled `whisper-cli` and title templates) alongside Windows x64 installer/ZIP, updated `decklink_linux.rs` and `media_linux.rs` (`1280×720` pad/scale `-vf`), and temporarily paused the macOS job in `release.yml` (local `./scripts/package-macos.sh` remains available).

- **Bug Fixes**: enabled `rustls-tls-webpki-roots` TLS and non-blocking reads on `tungstenite` for Deepgram `wss://` (`app/Cargo.toml`, `app/src/caption/stt.rs`); switched `bundle.rs` to streaming `std::io::copy` with safe `xml_escape`; cleared disconnected channel receivers in `livedata.rs`; reset stale out-of-bounds `Input::category` indices on category deletion (`app/src/ui/categories.rs`); wired selected `audio_bus` routing into the Live Caption audio tap (`app/src/main.rs`); and fixed missing `9:16` Live Caption rendering on the main desk (`app/src/desk.rs`).

- UI/UX polish across **Title Editor**, **Inputs Panel**, and **Top Bar**: added **Center H / Center V**, **`Delete`** shortcut, and **Outro Animation** controls to `app/src/gt/editor.rs`; added an empty-state onboarding hint when only the initial `Blank` input is present (`app/src/sources.rs`); added live playing count & active/disabled feedback to **Pause Inputs** (`app/src/desk.rs`); and added a **Title Editor** shortcut button in the main top bar (`app/src/desk.rs`).

- Added a visual **GT Title Editor** (`app/src/gt/editor.rs`, `app/src/gt/json.rs`, `app/src/gt.rs`, `app/src/ui.rs`, `app/src/sources.rs`): operators can create new `formatVersion: 1` JSON title templates or edit existing templates directly from **Add Input → Title** (**New Title…** / **Edit Design…**) and **Input Settings → General** (**Edit Design…**). Includes a 3-pane studio layout with **Layers** (reorder/duplicate/delete/visibility), interactive 16:9 **Canvas** (live `gt::Document::draw_with` rendering, alpha checkerboard, drag/resize, snap-to-center, grid/safe-area toggles, and Intro/Static/Outro animation preview), **Inspector** (geometry, rotation, opacity, solid/linear gradient fill, radius, text styling, editable field toggle, and intro animation), undo/redo (`Ctrl+Z`/`Ctrl+Y`), **Save**, and **Add to Switcher**.

- Redesigned **Camera Match** (`app/src/cammatch.rs`) with a cleaner, more informative studio layout: numbered 1–2–3 step guide pills, symmetric **Reference / Target** selector bar with a painted vector **Swap** button (fixing the missing glyph box), side-by-side 16:9 previews, per-source live frame status cards while waiting, framed score/verdict bar, 2×2 comparison charts, and a balanced two-column recommendations & auto-match panel.

- Centered and width-constrained all popup `egui::Window` dialogs (`app/src/ui.rs`, `app/src/mixer.rs`, `app/src/settings.rs`, `app/src/sources.rs`, `app/src/controls.rs`, `app/src/cammatch.rs`, `app/src/main.rs`, `app/src/replay/controller.rs`, `app/src/replay/ui.rs`) using `.constrain(true)`, `.anchor(Align2::CENTER_CENTER, Vec2::ZERO)`, and explicit `.max_size(...)` bounds so long text wraps cleanly without shifting dialogs off-center or overflowing the window.

- Moved **stream URLs and keys** from global `settings.txt` into project presets (`.livemix` `<LiveMixStreams>`) (`app/src/model.rs`, `app/src/preset.rs`): opening LiveMix without loading a preset now starts with empty stream URLs and keys by default, and saving/loading a `.livemix` preset preserves stream destinations and keys.

- Added **RTSP / RTMP / HLS (`.m3u8`) pull stream URL** support in **Add Input → Stream / SRT** (`app/src/ui.rs`, `app/src/model.rs`): enter an `rtsp://`, `rtsps://`, `rtmp://`, `rtmps://`, `http://`, or `https://` URL directly, or leave it empty to configure an SRT listener/caller.

- Added optional `input` field to `StrokeMessage` (`app/src/automation.rs`, `app/src/main.rs`) so `/telestrator/stroke` can target a specific **Telestrator** input (falling back to the first one when omitted).

- Added native **`Browse…`** file picker button to **Missing File Relink** in **Input Settings → General** (`app/src/media_common.rs`, `app/src/media.rs`, `app/src/app.rs`, `app/src/sources.rs`, `app/src/ui.rs`).

- Standardized mixed Indonesian/English labels in **Settings → Web Controller** (`app/src/settings/web.rs`) to English so they match `tr(ui, ...)` across the rest of the application.

- Bundled and set **Poppins** (`app/assets/fonts/Poppins-Regular.ttf`, `app/assets/fonts/Poppins-SemiBold.ttf`, SIL OFL 1.1) as the primary UI font across proportional and heading text (`apply_fonts` in `app/src/main.rs`), replacing the earlier unused `Inter-*.ttf` font files while preserving `egui`'s built-in fallbacks.

- Hid unavailable **`DVD`** and **`Zoom`** entries from **Add Input** (`app/src/ui.rs`) while keeping enum variants intact for preset compatibility.

- Synced `app/Cargo.toml` and `scripts/livemix-setup.iss` default version to **`0.0.1-alpha.8`** and updated repository/homepage URLs to `aliefadityanugraha/livemix`.

- Removed unsupported **WMV Streaming** and **VMX AVI** entries from **Recording Setup / MultiCorder** (`app/src/settings/recording.rs`) since both were empty placeholders.

- Improved **minimize, idle, and startup stability** (`app/src/main.rs`, `app/src/app.rs`, `app/src/startup.rs`): skipped UI layout, 0×0 GPU draws, and screenshots while the window is minimized (while keeping media, audio, recording, streaming, tally, and automation ticks active at 20–30 Hz), floored repaint intervals at `4 ms` to prevent 100% CPU busy-loops on restore/clock stalls, and gave the startup splash screen an extra painted frame before running `initialize()`.

## v0.0.1-alpha.9 — 2026-12-25

- Added **macOS Apple Silicon (`arm64`) packaging** (`scripts/package-macos.sh`, `.github/workflows/release.yml`, `docs/SETUP.md`): builds `LiveMix.app` with `Info.plist` TCC permissions (Camera, Microphone, Screen Recording, Local Network), bundles `livemix.icns`, licenses, optional FFmpeg/FFprobe (`LIVEMIX_FFMPEG_DIR`), optional `libndi.dylib` (`NDI_MACOS_DYLIB_URL`), and Title templates (`TITLES_BUNDLE_URL`), ad-hoc signs the bundle, and publishes `LiveMix-macOS-arm64-<version>.dmg` and `LiveMix-macOS-arm64.zip` alongside Windows releases.

- Added **live thumbnail preview gallery** for **Add Input → NDI / Desktop Capture** (`app/src/ui.rs`, `app/src/media.rs`, `app/src/media_macos.rs`): switched from a plain dropdown to tabbed **Network** (NDI / OMT) and **Local Desktop Capture** (Displays & Windows) views with **Grid / List** toggles, `DISPLAY` / `WINDOW` / `NDI` / `OMT` badges, selection highlight, and lazy off-thread snapshot capture (`desktop_target_thumbnail`, with one-shot attempt tracking to prevent respawn loops and a 4096×4096 bitmap guard).

- Added **Missing File Relink** and combined **A/V Sync** controls in **Input Settings → General** (`app/src/sources.rs`): file-backed inputs (**Video**, **Audio**, **Image**, **Presentation**, and custom **Title**) now detect missing files with an amber warning and let operators relink to a new valid path in place; a unified **A/V Sync** row exposes both `Video` delay (`frames`) and `Audio` delay (`ms`) with one-click **Reset**.

- Added **Search** filtering in **Add Input** (`app/src/ui.rs`) to filter all input types by label or description, updated the **Title** help text (`app/src/model.rs`) to cover both `.json` and `.gtzip` templates, and added **Duplicate** (`Switcher::duplicate_input`) to the input tile right-click menu (`app/src/sources.rs`, `app/src/model.rs`) to copy visual, position, layer, and audio settings (rejecting duplicate physical camera capture devices).

- Removed the redundant `⚙` gear button beside **Quality** in **Streaming Settings** (`app/src/ui/setup.rs`) so only the single **Advanced** toggle opens extra stream options and the **Quality** dropdown aligns flush with the other fields.

- Redesigned **Vertical Layout Editor (9:16)** (`app/src/ui/vertical_editor.rs`) into a clean, flat 3-pane studio layout with unified `ui_kit` styling: streamlined top toolbar (**Canvas / Preset / Safe Zones / Grid / Snap**), flat dark **LAYERS** sidebar with blue active highlight and compact visibility pills, pure dark studio stage backdrop for the interactive 9:16 preview, crisp **Properties Inspector**, and a full-width footer bar (**Reset** | **Apply & Save / Cancel**).

- Simplified **Input Tile controls** (`app/src/sources.rs`) into a compact **2-row** aligned grid (**Row 1**: `1–4 | GO | Cut | Play/Pause | Loop`; **Row 2**: `5–8 | Audio (or < / > for presentations) | Preview monitor icon | Settings gear`), reducing `tile_size` height by one row (`TILE_ROW * 2.0`).

## v0.0.1-alpha.8 — 2026-12-25

### Web Controller, Tally & Remote API
- **Redesigned Web Controller** (`app/assets/web/controller.html`, `app/src/automation.rs`) as a multi-tab studio console (**Switcher**, **Panel**, **Audio**, **Titles**, **Shortcuts**, **Tally**, plus quick links to **Full Tally** `/tally` and **Telestrator** `/telestrator/`), with top-bar **Record / Stream** controls, live connection indicator, Preview/Output 16:9 monitors, hardware-style matrix panel, horizontal Audio Mixer cards, Title quick controls, API Function runner with keyboard shortcuts, input tally pills, and `type` labels in `/state` JSON.
- **Upgraded Settings → Web Controller** (`automation.rs`, `model.rs`, `settings/web.rs`, `desk.rs`, `app.rs`) with a scannable **QR code** card, **Enabled** toggle, **Port**, LAN access toggle, clickable **Web Site Address** + **Copy**, **Video Source** (`Preview and Output` / `Output` / `Preview` / `None`) and **Video Quality** (`Low 5 fps` / `Medium 12 fps` / `High 24 fps`) live JPEG monitor feeds, **Username & Password** auth (Basic Auth, `X-LiveMix-Password`/`X-LiveMix-Username`, or query params), per-page exemptions (**Controller**, **Tally**, **API**), localhost exemption, **LAN-only** restriction, **Tally Light** page (`/tally` & `/api/tally`), **Generic HTTP API** (`/api/?Function=...&Input=...&Value=...`), and **TCP API** server (default port `8099`).
- **Enabled Settings → Tally Lights** (`tally.rs`, `settings/tally.rs`, `sources.rs`, `model.rs`, `main.rs`, `app.rs`): **Web Tally Lights** (`/tally` URL with Copy, Open, and one-click Web Controller start), live **TSL UMD 3.1** UDP sender (18-byte packets on change + 1 s heartbeat), per-input **Tally Number** override, and persisted **USB Tally Transmitter** & **Arduino Tally Lights** COM port selection and pin mapping table.

### Audio & Studio Dialog Redesign
- **Redesigned Audio Settings** (`app/src/mixer.rs`, `app/src/sources.rs`) into a compact, centered studio 3-column layout: dark left sidebar with green active highlight (**General**, **EQ**, **Compressor**, **Noise Gate**, **Plugins**, **Channel Mixer**, **Channel Matrix**, plus **Bus Mixer / Dynamics / Ducking** below a divider), tall **Pre / Post** stereo vertical meters with blue headers and dBFS scale, tick-marked horizontal/vertical faders, interactive **Channel Matrix** click grid (with advanced presets/direct routes preserved in a collapsible section), and footer bar with mute icon, pan knob, **Visible in Mixer**, **Solo PFL**, and **Close**.
- **Redesigned Settings** (`settings.rs`, `settings/*.rs`) with a full-height dark left sidebar (pinned **Import / Export / Default** footer), blue section header bars, number badges, **On/Off** pill toggles, and unified **OK / Cancel** footers.
- **Redesigned Add Input**, **PlayList**, **Recording Setup**, **Streaming Settings**, and **MultiCorder** (`app/src/ui.rs`, `app/src/ui/setup.rs`) using the shared `ui_kit` studio layout (fixed missing font glyphs and replaced `✓` in External Output tabs with colored `●` status dots).
- **In-place source / device reselection** in **Input Settings → General** (`app/src/sources.rs`): switch disconnected **Camera / Capture Card**, closed **Window / Monitor Capture**, or **NDI / OMT / SRT / Audio** inputs directly to another active source without deleting and recreating the input.
- **Clean startup state** (`app/src/app.rs`): normal launch now starts with a single **Blank** input (`Input 1`) instead of demo test cards.

### Titles, Bundling & Installer
- **JSON Title Template support** (`app/src/gt/json.rs`, `app/src/gt.rs`, `app/src/model.rs`, `app/src/media.rs`, `app/src/ui.rs`): loads `formatVersion: 1` `.json` title templates (shapes, rounded corners, gradients, rotation, text fields, storyboards), ships 4 original built-in templates (`lower-third-clean.json`, `lower-third-gold.json`, `breaking-banner.json`, `minimal-headline.json`), auto-discovers custom `.json`/`.gtzip` templates from `%LOCALAPPDATA%\LiveMix\titles` and `titles/` beside the executable, and renders a 3-column live preview gallery in **Add Input → Title**.
- **Automated Inno Setup Windows Installer** (`.github/workflows/release.yml`, `scripts/livemix-setup.iss`, `docs/INSTALLER-TERMS.txt`): GitHub Actions now builds and publishes `LiveMix-Setup-Windows-x64-<version>.exe` alongside `LiveMix-Windows-x64.zip` and `SHA256SUMS.txt` (bundling `livemix.exe`, `ffmpeg.exe`, `ffprobe.exe`, `livemix_vcam.dll` with optional DirectShow register/unregister, optional `Processing.NDI.Lib.x64.dll` via `NDI_RUNTIME_DLL_URL`, licenses, and mandatory user terms agreement).
- **Bundled external Title Templates** in GitHub Actions (`.github/workflows/release.yml`): downloads and extracts `.json`/`.gtzip` templates from `TITLES_BUNDLE_URL` (defaulting to the `livemix-title-template` archive) into `dist\LiveMix-Windows-x64\titles\`.
- **Bundled NDI Runtime loading & licensing** (`app/src/ndi.rs`, `scripts/package-windows.ps1`, `docs/NDI-LICENSE.txt`, `settings/about.rs`): loads `Processing.NDI.Lib.x64.dll` / `libndi.dylib` placed beside the executable or standard runtime paths, with runtime path and full `NDI-LICENSE.txt` notice displayed in **Settings → About**.

### Architecture, Reliability & Diagnostics
- **Modularized UI & Settings** (`app/src/ui_kit.rs`, `app/src/settings/`, `app/src/ui/`, `app/assets/web/`): extracted shared dialog components (`ui_kit.rs`), split `settings.rs` (3,114 → 1,241 lines) and `ui.rs` (2,925 → 1,126 lines) into focused submodules, and extracted embedded Web Controller/Tally/Telestrator HTML into `app/assets/web/` via `include_str!`.
- **Added crash/panic logger** (`app/src/main.rs`): `install_panic_hook()` now writes panic details and backtraces to `%LOCALAPPDATA%\LiveMix\crash.log` and prints them to the parent console when available.
- **Improved GitHub Release notes** (`.github/workflows/release.yml`): release jobs now automatically extract the matching version section from `CHANGELOG.md` and attach download descriptions to the published GitHub Release page.

### Previous Unreleased Improvements (included in this release)
- Bundled **`ffmpeg.exe`**, **`ffprobe.exe`**, and **`FFMPEG-LICENSE.txt`** (from the official `ffmpeg-release-essentials` build) in Windows release packages (`.github/workflows/release.yml`, `scripts/package-windows.ps1`) so end users can stream, record, and use Replay immediately after extracting `LiveMix-Windows-x64.zip` without installing FFmpeg separately.
- Enhanced **Network Monitor**, **Media Stinger**, and **FFmpeg onboarding** (`stream.rs`, `model.rs`, `outputs.rs`, `desk.rs`, `ui.rs`): clicking the footer Network Monitor now opens a **60-second sparkline popup** showing measured bitrate vs. target dashed line, red drop-spike bars, encoder speed, and weak/poor bitrate tips; **Media Stingers** now automatically play their audio track during the transition (restoring prior mute state afterward); **Streaming Settings** displays a warning banner with copyable install command (`winget install Gyan.FFmpeg` / `brew install ffmpeg`) and a **Re-check** button when FFmpeg is missing.
- Added a **Network Monitor** indicator in the bottom status bar footer (`stream.rs`, `model.rs`, `outputs.rs`, `desk.rs`) that appears only while streaming is active: shows a 3-bar **Signal** icon (**Good** / **Weak** / **Poor** / **Connecting…**), measured **bitrate**, **Stable / Unstable** status, and a tooltip with target bitrate, encoder speed, and dropped frame counts (updated every second from FFmpeg progress output).
- Added **Live bitrate** editor with **`Apply & Restart`** in **Streaming Settings** (`ui.rs`): operators can adjust bitrate (or reset to preset) while a stream is live without accidentally restarting on every drag tick, then click **Apply & Restart** to apply the new bitrate cleanly.
- Reduced live streaming stutter (`stream.rs`): increased the streaming video queue from `12` to `30` frames (audio cap `48`), capped burst duplicate-frame fills at `2` frames, added dynamic mid-stream `NV12 ↔ BGRA` conversion fallback so toggling NDI/OMT/DeckLink while live no longer silently drops frames, removed heavy `nal-hrd=cbr` filler padding for `libx264` RTMP (keeping `force-cfr=1`), and raised `-filter_threads` to `4`.
- Added one-click **Register / Unregister Virtual Camera** buttons in **Settings → External Output → Virtual Cam** (`vcam.rs`, `settings.rs`) using Windows UAC elevation (`ShellExecuteW` `runas` + `regsvr32.exe`), and updated `.github/workflows/release.yml` and `scripts/package-windows.ps1` to automatically build and bundle `livemix_vcam.dll` into `LiveMix-Windows-x64.zip`.
- Added **Media Stinger transitions** (`model.rs`, `desk.rs`) alongside **GT Stinger**: transition dropdowns (`▼`) now list **Video** and **Image Sequence** inputs under **Media Stinger (Video / Seq)** with configurable **Duration (ms)** and **Cut Point (ms)** (persisted as an optional 6th preset field so older presets keep working), automatically restart playback at `0 ms` on trigger, switch Program at the exact cut point, pause when finished, and show clear empty-state hints when no Media or GT Stinger inputs exist yet.
- Added user-friendly **alert notifications and pre-flight validation** (`model.rs`, `ui.rs`, `desk.rs`, `outputs.rs`, `stream.rs`, `main.rs`, `app.rs`): errors/alerts now appear as a dismissible floating **Action Needed** toast banner (plus highlighted `⚠` text in the status bar); clicking **Stream** without a URL/Key or with an invalid URL, **MultiCorder** with no cameras/outputs selected, or **PlayList** with no active inputs opens the relevant setup dialog with a clear alert; DeckLink, NDI, OMT, SRT, and Stream runtime failures (including server-rejected handshakes, dropped connections, and dropped frames ≥15 with a 20 s cooldown) now trigger visible alerts with clearer messages.
- Aligned the **Vertical Layout Editor (9:16)** dialog (`ui.rs`) with the standard popup window chrome and active theme palette (`ui.visuals()`): replaced the custom frameless title bar and hardcoded dark slate colors with the native `egui::Window` title bar/close button and theme-aware surfaces, borders, corner radii, text, and accents across all themes.
- Upgraded **Input Settings → Layers** (`sources.rs`): displayed layers top-to-bottom (front-most `L10` at top, `L1` at bottom) as theme-aware cards with status dots, active count + **`+ Add`** quick button, drag-and-drop reordering (`⋮⋮` handle with live insertion indicator line), **`▲` / `▼`** move buttons, **`On`/`Off`** visibility pill, and **`×`** clear button.
- Added an **exit confirmation dialog** (`main.rs`, `app.rs`) when closing LiveMix: warns about active outputs (Recording, Streaming, SRT, External / Virtual Cam, MultiCorder, Replay) and unsaved workspace changes, with **`Save & Close`**, **`Close Anyway` / `Close`**, and **`Cancel`** (`Esc`) actions.
- Prevented adding the same physical **Camera** twice in **Add Input → Camera** (`model.rs`, `ui.rs`): devices already in the workspace are labeled `[In use · Input N]` with a warning banner directing operators to reuse the existing input in Layers, MultiView, or Virtual Layout, and duplicate additions are rejected with a clear message.
- Upgraded the **startup splash screen** (`startup.rs`) with a deep studio gradient backdrop, subtle broadcast grid, ambient radial glow, elevated glass card with viewfinder corner brackets, circular logo halo, capability pills (`GPU`, `Multi-Cam`, `RTMP / SRT`, `NDI`, `Virtual Cam`), blue-to-cyan gradient progress bar, and version/OS footer.
- Added **custom port, LAN access toggle, password protection, and Copy URL** to **Settings → Web Controller** (`automation.rs`, `model.rs`, `settings.rs`): operators can configure `web_port` (1024–65535), allow phone/tablet connections on the local Wi-Fi (`web_lan`, binding `0.0.0.0` and showing the LAN IP URL), and optionally require a password (`X-LiveMix-Password`, inline browser unlock prompt stored in `sessionStorage`), with a security warning when LAN access has no password.
- Redesigned **Settings → External Output** (`settings.rs`): replaced the 8 crowded tabs with a clean 5-tab row (**`Output 1–4`** + **`Virtual Cam`**) with `●`/`✓` status indicators, simple **`Follow External`** / **`Source`** / **`Local Window`** controls, a dedicated **Virtual Cam** tab showing DLL registration status, and moved DeckLink hardware options into a collapsed **`DeckLink Hardware Output (Optional / SDI)`** section.
- Streamlined **External Outputs** (`settings.rs`, `model.rs`, `desk.rs`, `vcam-win/livemix_vcam.cpp`): displayed **4 External Outputs + 1 Virtual Cam (5 total)** in **Settings → Outputs** and the External gear menu, added persisted **Active** toggles (`external_enabled`, `vcam_enabled`) so clicking **`External`** starts only the selected outputs (e.g., Virtual Camera alone without opening a local window), and added NV12 auto-scaling + seqlock checks in `livemix_vcam.dll` to fix blank frames when resolutions differ.
- UI/UX refinements (`desk.rs`, `sources.rs`): added a vertical divider and subtle border distinguishing the **Output** header **`Layout`** button from `16:9` / `9:16` / `Both`, displayed the enabled stream count and slot names on the bottom **`Stream`** button (`Stream (N)`), replaced the duplicate **`+ Add Input`** button in the input filter toolbar with a compact input count (`N inputs` / `shown / total`), and added an **`All`** label to the first category filter button.
- Added per-stream **`Enable`** toggle in **Streaming Settings** (`stream.rs`, `model.rs`, `ui.rs`, `desk.rs`): each stream slot keeps its saved URL/key/settings independently and can be toggled on/off (persisted as `enabled`, default `true` for older files); tab labels show `●` (live), `✓` (enabled & ready), or `○` (disabled), and the **Stream** button validates/starts only enabled destinations.
- Added **vertical (9:16) resolution selectors** (`model.rs`, `settings.rs`, `ui.rs`, `outputs.rs`): appended `720x1280`, `1080x1920`, `1440x2560`, and `2160x3840` to `OUTPUT_SIZES` (preserving existing indices `0..=10`), labeled them `(9:16)` in **Settings → Display → Output Size**, and replaced the static `1080 × 1920` badge in **Vertical Layout Editor (9:16)** with a persisted resolution dropdown (`res_preset`) used by overlay pixel coordinates, aspect-ratio lock, and custom vertical streams.
- Replaced the Audio Mixer **Mute** button glyph (`♪` / `×`) with a crisp vector-painted **speaker icon** (`draw_mute_icon()` in `mixer.rs`): white speaker with sound waves on green when active, and speaker with `×` mute mark on red when muted, plus `PointingHand` cursors on `M`, `A`, `B`, and `HP`.
- Changed the **Audio Mixer** panel (`mixer.rs`) from horizontal scrolling to vertical row wrapping: channel strips now fill the available width and stack cleanly downward into additional rows with vertical scrolling when there are many audio inputs.
- Improved Audio Mixer **Mute** and **Solo** button visual states (`mixer.rs`): **Mute** now turns bright **red** (`×`) when muted (and green `♪` when active), **Solo (`S`)** turns bright **amber/yellow** with high-contrast dark text when active, and strip buttons (`⚙`, `i`, `S`, `↔`, Mute) now show a `PointingHand` cursor.
- Added native **Windows Desktop Audio (WASAPI Loopback)** entries in **Add Input → Audio Input** (`audio.rs`): output devices are now listed as `Desktop Audio (Loopback) · <device>` (`audio:loopback:<id>`) and captured directly through CPAL without requiring Stereo Mix or a virtual audio cable.
- Added **GPU NV12 input path for FFmpeg streaming on Windows** (`program.rs`, `audio.rs`, `stream.rs`): reuses the existing BT.709 `NV12_FRAGMENT` shader and `AvPipe::new_nv12()` to send NV12 instead of BGRA over the FFmpeg pipe (cutting readback/pipe bandwidth by **62.5%** — 3.1 MB vs 8.3 MB per 1080p frame — and skipping redundant RGB→YUV conversion in FFmpeg), with automatic fallback to BGRA when needed.
- Hardened streaming worker error handling (`stream.rs`): removed runtime `unwrap()` calls on FFmpeg pipe handles, destination URL lookups, and mutex/condvar guards so unexpected pipe failures or poisoned locks report an error status instead of panicking.
- Improved RTMP streaming stability with OBS-style GOP/CBR pacing (`stream.rs`): added `-keyint_min <gop>`, `-sc_threshold 0`, and `-fps_mode cfr` for CPU encoders, plus `-x264-params nal-hrd=cbr:force-cfr=1` for `libx264` RTMP outputs, eliminating sudden scene-cut bitrate spikes and variable frame rate drift.
- Enhanced **Custom Vertical Layout (9:16)** (`model.rs`, `desk.rs`, `ui.rs`): added **`Include Program Overlays`** toggle for `Follow Program` mode (persisted in settings, default off for backward compatibility), accurate per-platform safe zones for **TikTok Live**, **IG Reels**, and **YT Shorts**, direct horizontal `crop_x` panning on the 9:16 canvas, **`Lock Aspect Ratio`** (plus `Shift` modifier) when resizing overlays, and **`Cancel`** (reverts draft changes) / **`Reset`** buttons.
- Redesigned **Instant Replay Setup** (`replay/ui.rs`) into a beginner-friendly 3-step guided layout (status banner, **1. Session & Storage Folder**, **2. Cameras to Record** with active count badge, and **3. Quality & Playback** with buffer estimate), moved technical encoder/storage/sync flags into a collapsed **Advanced Options** section, added a **`Done`** button, bounded window width (`480–620 px`), and added pointing-hand cursors and active red `REC` styling to `replay_strip` and Replay controller monitors (`replay/controller.rs`).
- UI/UX interaction polish across the main desk (`desk.rs`, `sources.rs`, `mixer.rs`, `ui.rs`): added consistent hover highlights and appropriate cursors (`PointingHand`, `Grab`/`Grabbing`, `ResizeVertical`) to custom-drawn controls (top/bottom bar buttons, `EXT`, `gear_btn`/`big_btn`, preview tools, transport slider & play button, T-bar, category squares, input tile headers/close/pictures/buttons, `+ Add Input` card, headphone knob, and Audio Mixer `OUTPUTS`/`INPUTS` bars), widened transition dropdown buttons (`16 → 20 px`), and matched `gear_btn`/`big_btn` corner radii to the active theme.
- Upgraded the default **Test Card (`Kind::Bars`)** and **Test Camera (`Kind::Camera`)** artwork (`render.rs`) with broadcast-style SMPTE bars, an 8-step grayscale luminance wedge, PLUGE calibration bars, corner safe-frame brackets, a center reticle with LiveMix branding and live timecode, and informative standby badges on larger monitors.
- Reduced idle RAM usage without affecting active performance (`program.rs`, `app.rs`, `media.rs`): added `Target::trim_idle_buffers()` to release unused pooled `cpu_frames` (up to 512 MB) 3 seconds after outputs stop, and reused unconsumed RGBA frame buffers in `run_desktop()` / `run_window()`.
- Fixed audible clicking/ticking (`"tek tek"`) in live stream audio after even a single late/repeated frame (`audio.rs`, `stream.rs`): raised the streaming `AvPipe` `AudioFifo` buffer limit to 500 ms (from the default 50 ms `FIFO_LIMIT`) so multi-frame `AudioCursor` windows (e.g. 3200 samples at 30 fps when `gap = 1`) are no longer truncated and padded with silence.
- Added a one-click **`Layout`** button on the Program (Output) monitor header next to the `16:9` / `9:16` / `Both` selector (`desk.rs`) to open or close the **Vertical Layout Editor (9:16)** directly without going through Stream Settings, with pointing-hand cursors on the header buttons.
- Polished the **Vertical Layout Editor (9:16)** dialog (`ui.rs`): fixed layer status dots overlapping layer text in the left sidebar, added hover highlights and pointing-hand cursors across layer cards and action buttons (plus `Grab`/`Grabbing` and `ResizeNwSe` cursors on canvas overlays/handles), stopped deleted overlay input IDs from showing as `"On"`, styled `Framing`/`Rotate`/`Quick Fit` controls consistently with active-border pills and balanced widths, and resolved all `float_literal_f32_fallback` warnings in the editor.
- Added **multi-monitor Desktop Capture** and **Window Capture** (GDI `EnumWindows` + `PrintWindow(PW_RENDERFULLCONTENT)`) under **Add Input → NDI / OMT / Desktop Capture** (`media.rs`, `media_common.rs`, `media_macos.rs`, `model.rs`, `app.rs`, `ui.rs`): operators can now pick any attached display (with resolution and Primary indicator) or any open application window, with dynamic resize/minimized/closed handling, `Refresh` support, and full backward compatibility for existing presets (`desktop_target`).
- Fixed streaming audio dropouts and stutter after brief encoder/network stalls (`stream.rs`): paired audio packets one-to-one with video frames in `stream::run()` instead of draining the entire audio backlog into `AvPipe`'s 50 ms `AudioFifo` at once, and dropped the matching oldest audio packet when the 12-frame video queue overflows so A/V stays synchronized.
- Fixed Audio Mixer channel strips overlapping the vertical `OUTPUTS` / `INPUTS` section labels under non-Classic themes (`mixer.rs`): scoped compact `item_spacing` (`2×2`) and `button_padding` (`4×2`) inside `mixer_strip`, gave the `Master` strip extra width (`112 px`), and added a layout test covering all themes.
- Fixed the monitor transport bar (`seek` slider, `Restart`, and Play/Pause button) being clipped at the bottom edge of the monitors panel (`desk.rs`): reserved the full `30 px` transport row height in `monitors()` to match `monitor()` instead of `24 px`.
- Fixed input tile bottom controls (`Audio`, Play, slide switcher, and `⚙` Input Settings) getting clipped and unreachable by scrolling on compact viewports under non-Classic themes (`sources.rs`, `replay/ui.rs`): scoped compact button padding (`y = 1.0`) and `TILE_ROW` row height inside input tiles and replay strips, used compact `11 pt` tile slide controls, and added top/bottom `TILE_MARGIN` to the input grid scroll area height.
- Added a **`16:9` / `9:16` / `Both`** view selector on the Program (Output) monitor header (`desk.rs`, `app.rs`), defaulting to Horizontal (`16:9`) while letting operators preview the Vertical (`9:16`) canvas or both side-by-side.
- Added Stage 2 **Custom Vertical Layout (9:16)** (`model.rs`, `desk.rs`, `app.rs`, `main.rs`, `outputs.rs`, `ui.rs`, `stream.rs`): Portrait stream destinations can now select `Custom Vertical Layout` to render a dedicated offscreen 9:16 composition (`vertical_target`) independently of the 16:9 Landscape Output, complete with a live 9:16 preview editor, main source selector (`Follow Program` or dedicated input), framing modes (`Fill`, `Fit`, `Top-Third`), rotation (`0°`, `90°`, `180°`, `270°`), background color, two custom overlay slots (`X`/`Y`/`W`/`H`/opacity + `Top`/`Bottom`/`PiP` presets), and preset persistence.
- Added Stage 1 **Portrait (9:16) Vertical Streaming** per destination (`stream.rs`, `outputs.rs`, `ui.rs`, `model.rs`, `desk.rs`): each stream destination can now independently choose `Landscape (16:9)` or `Portrait (9:16)` (e.g. YouTube Landscape + TikTok/Instagram Portrait simultaneously with separate encoders), with `Fill (Crop 9:16)` + `Crop Position` (`-100%..+100%`) or `Fit (Letterbox)`, preset persistence, and a `9:16` safe-zone guide on the Output monitor.
- Added a 1-2-3 countdown marking (`1 · 2 · 3`) when starting or stopping **Stream** (`desk.rs`), with click-again-to-cancel protection against accidental stream toggles.
- Fixed RTMP streaming stutter and audio dropouts (`stream.rs`): decoupled audio buffering from video frame drops so audio packets are never discarded when the video queue fills, increased the video queue from 2 to 12 frames (dropping the oldest frame on overflow), prevented minor UI/PBO timing jitter from dropping frames and duplicating previous frames, skipped redundant `scale`/`pad` work when stream resolution matches the project size, added `-filter_threads 2` and `-preset superfast` for CPU RTMP (`libx264`/`libx265`), relaxed RTMP VBV `-bufsize` to `2×` bitrate, removed `-tune zerolatency` for CPU RTMP, and surfaced `speed` / `dropped` counts in the stream status and log.
- UI/UX polish: prevented top-bar button collisions on narrower windows (`desk.rs`), added clean separators, badge pills, and right-aligned truncated notices to the bottom status bar, added tally-colored monitor borders (green Output, orange Preview), enhanced the horizontal T-bar with progress fill and `%` readout, added a quick input search box and persistent `+ Add Input` button to the input grid header (`sources.rs`), and aligned custom buttons/category squares with active theme corner radii.
- Added `NextSlide`, `PreviousSlide`, `SetSlide` and `GoToSlide` shortcut/MIDI/automation commands for PowerPoint / PDF inputs (defaulting `NextSlide`/`PreviousSlide` to the Preview or Program presentation when no input is specified).
- Expanded the Indonesian (`id`) translation catalog to cover all UI strings in `app/locales/pt-BR.json` and added `scripts/package-windows.ps1` to bundle `livemix.exe` with `libomt.dll`/`libvmx.dll` into a redistributable Windows zip.
- Improved multi-monitor Fullscreen/External playback smoothness by disabling blocking OpenGL VSync (`vsync: false`) on `eframe::NativeOptions` (preventing double `SwapBuffers` VSync stalls across monitors) and removing an extra `+ predicted_dt` frame delay from the `video_clock` repaint scheduler.
- Added direct PDF (`.pdf`) support to the **PowerPoint / PDF** presentation input (`slides.rs`, file picker, and Add Input), rendering PDF pages directly with `pdftoppm` without requiring PowerPoint or LibreOffice.
- UI/UX improvements: wrapped input card status/error messages with error color emphasis and clearer PowerPoint dependency messages, added hover seek previews and direct `‹`/`›` slide controls in the Preview/Program transport bar, replaced the card `Set` text with `⚙`, added amber starting feedback and live `%` readout on the `HP` monitor controls, made setup dialogs resizable for high-DPI/compact screens, switched the default theme to `Modern`, and added a Bahasa Indonesia (`id`) translation catalog.
- Fixed PowerPoint (`Presentation`) inputs autoplaying or restarting when transitioned to Program with global "Automatically Play/Restart Output Input with Transition" enabled; PowerPoint now stays paused on the selected slide unless per-input autoplay/restart is explicitly enabled.
- Fixed PowerPoint (`Presentation`) inputs not showing the Preview/Program transport seek slider and snapping back during slide changes/scrubbing: `Kind::Presentation` is now `playable()` and seekable in `video_transport` (showing `Slide X / Y` and snapping to slides), `update_media` preserves pending seek positions until the slide worker commits `pos_ms`, and new PowerPoint inputs start at `duration = 0.0` until slide conversion completes.
- Moved Headphone Monitoring (`HP`) stream startup and teardown off the UI thread (`audio::HeadphoneMonitor`) and skipped redundant `supported_output_configs()` queries when the output device already defaults to 48 kHz, eliminating the ~1 s UI freeze when toggling `HP`.
- Fixed silent video clip audio and motionless VU meters on Windows when FFmpeg is not on `PATH` or fails to decode: `audio::play_file` now falls back to native Windows Media Foundation audio decoding, Windows FFmpeg discovery also checks WinGet and Chocolatey install locations, `read_pcm` fixes an epoch-mismatch race condition, pause/resume re-anchors the audio clock cleanly, and clicking Play on an ended input card now restarts playback from the beginning.
- Fixed the local Web Controller's HTTP reader truncating `POST /telestrator/stroke` payloads above 16 KiB even though strokes up to 64 KiB are accepted; headers remain capped at 16 KiB while bodies up to 64 KiB are read cleanly.
- Fixed a potential panic in Recording Setup when a preset or config saved with Windows `WMV9` is opened on macOS where `WMV9` is not listed in `recording_groups()`.
- Guarded `omt_record::Mux::new` against zero frame-rate values and removed a duplicate `libloading` entry in `app/Cargo.toml`.
- Updated `docs/ROADMAP.md` to reflect already-implemented GT title features and Video Call (VDO.Ninja) support, and removed obsolete internal Portuguese working notes (`docs/PLANO-ESTABILIZACAO.md`, `docs/AUDITORIA-MODAIS.md`).

## 0.0.1-alpha.4 - 2026-12-09

- **Replay Camera Sync**: Replay Setup → Camera Sync delays each camera from −2000 to +2000 ms against the others, for a camera whose picture arrives early. It applies to frame-by-frame playback, Play to Program and export, and is kept in the session (older sessions read 0). From LiveCraft issue #100.
- **Peak hold** on every audio meter: the highest recent level stays marked for 1.5 seconds and then falls (LiveCraft #96).
- **Next slide** in a PowerPoint input's settings shows the slide after the one on air (LiveCraft #113).
- Three more MultiView layouts: **Nine** (3×3), **Twelve** (3×4) and **Big Output**, a large Output with Preview and six inputs around it (LiveCraft #108).
- Settings that cannot be saved (a full disk, a folder without write access) now say so for 30 seconds instead of failing silently, and a line script whose Cut, Fade or Overlay step fails stops and says why, as its Preview step already did (from LiveCraft's code audit).
- Recordings can be set by **quality** instead of bitrate (Recording Setup → Video rate → Quality, a 1 to 100 slider, 70 by default) for H.264 and HEVC files. The encoder spends few bits on still scenes and more on busy ones. It works through Media Foundation, including the graphics card's encoder, and through FFmpeg (x264, x265, NVENC, AMD AMF, Quick Sync); an encoder that rejects it keeps the bit rate. Checked by `cargo test recording_quality_changes -- --ignored` (a feature from LiveCraft).
- **Deinterlacing** reaches SRT inputs: the Decoders setting (BWDIF, YADIF) now also applies when an SRT input connects, and BWDIF is the default for new settings. Only pictures flagged as interlaced are changed.
- Scripts can be written in **Rhai**: start the script in Settings → Scripting with `// rhai` to read the desk (`program()`, `preview()`, `recording()`, `streaming()`, `input_name(n)`) and decide, with `cut()`, `fade(ms)`, `preview(n)`, `overlay(n)`, `sleep(ms)` and `command("Name", args)`. A script cannot reach files, the network or other programs, **Stop script** ends it even in a loop, and a script with a mistake is refused with its line and column. The line format is unchanged.
- The Web Controller state now carries `stats` (render time, processor use and the pictures each running encoder dropped), and `StartNDIOutput`, `StopNDIOutput`, `StartOMTOutput` and `StopOMTOutput` start and stop those outputs of a route like the SRT ones.
- Measured, no change needed: an SRT input hands the flash and the beep of a signal sent together to the mixer 48 to 55 ms apart (sound late), the same over three connections, inside EBU R37; its memory stays flat over a long run. `cargo test srt_input_keeps_flash_and_beep_together -- --ignored` repeats the first measurement.
- A preset that cannot be opened is now named in the message, which says the previous project is still shown and stays for 30 seconds. Recording and MultiCorder errors also stay for 30 seconds instead of 4, and a recording that failed before writing anything no longer leaves an empty file.
- macOS CI installs FFmpeg before the tests that need it.
- Colours of FFmpeg recordings, streams, SRT outputs and Replay camera files are now converted with BT.709 and tagged as BT.709, limited range. Before, they were converted with the standard-definition BT.601 matrix and carried no tags, while players and platforms read HD as BT.709, so reds and greens came out shifted. RGB profiles and Motion JPEG are unchanged. The DeckLink output on macOS is not changed. Checked by `cargo test recorded_colours -- --ignored` (a problem found with LiveCraft).
- NDI inputs connect in a reopened project without first opening the NDI source list: a source finder now stays running and the receiver is given the address it found, waiting up to 5 seconds for the source to appear. This matters on networks where mDNS does not get through and sources are listed through extra IP addresses (a problem found with LiveCraft).
- Fixes: CLAP plug-ins are re-applied when an input is reopened (they were silently dropped), and the window recording has its own Master limiter state.
- The CrossZoom transition no longer goes dark and muddy in the middle: the old picture stays opaque under the new one that fades in, as in a Fade. `LIVEMIX_TEST_TRANSITION="<effect 0-18>,<progress 0-100>"` with `--screenshot` freezes a transition part-way so each effect can be looked at.
- Input cards, and the Preview and Output title bars, now say **NO PICTURE n s** in red when a live input (camera, capture card, NDI, OMT, SRT or network source) has sent no new picture for 3 seconds. Before, a source that went quiet left its last picture on screen with nothing to say so, and an operator could cut to it believing it was live. Inputs that are paused, have no picture yet or already report a problem are left alone (a problem found with LiveCraft).
- Streams and SRT outputs now reconnect by themselves. When the connection drops, the stream button stays on and the status reads "Connection lost. Reconnecting in N s (attempt M)…". LiveMix starts the output again after 2 s, then 5 s, then every 10 s until it works or you stop it; a connection that lasted 30 seconds starts the count again. Before, the stream stopped for good and stayed off the air until someone pressed Stream again (a problem found with LiveCraft). A wrong address or key also keeps retrying every 10 seconds; the log under the stream's setup shows why. Checked by `cargo test an_rtmp_stream_can_go_back -- --ignored`.

## 0.0.1-alpha.3 - 2026-11-29

- Add a draft-based shortcut editor with named input selection, MIDI fader binding, explicit Save/Cancel, action testing and duplicate-trigger warnings. Learned MIDI shortcuts are scoped to their source controller on Windows and macOS; older shortcuts retain their any-device behavior.

- Web Browser inputs (and so Video Call) deliver up to 30 pictures per second when on air, up from 15: the page is captured with the browser's screencast instead of one PNG screenshot at a time. Pages with **Transparent** on keep the PNG capture, which needs alpha. The picture rate is checked by `cargo test browser_delivers_thirty -- --ignored`.
- **Add Input → Video Call** is available: remote guests join through VDO.Ninja. The dialog creates a room, optionally with a password, and gives the guest and director links with a Copy button. The input is a Web Browser input that shows all guests of the room or one guest, and its room, password, guest and server (for a self-hosted VDO.Ninja) are saved in projects and presets. The embedded browser now allows media to start without a click, and picks up sound from a media element whose audio track arrives after its picture (a guest's microphone). A test against a throwaway VDO.Ninja room with a fake microphone checks that picture and sound reach the input (`cargo test vdo_ninja_guest -- --ignored`). **Control guests from LiveMix** (off by default) lists the guests of the room and can show one guest, switch a guest's microphone and disconnect a guest, through the VDO.Ninja API answered by the director page; it needs the Director link with the generated API key to stay open in a browser.

- CLAP effect plug-ins on audio inputs (**Audio Settings → Plug-ins**): scan the standard CLAP folders and `CLAP_PATH` (each file in a separate process), add, reorder, bypass and remove plug-ins, edit their parameters, and save their state with the project and presets. `livemix --scan-clap <file>` describes one plug-in file as JSON. No plug-in windows, no Master-bus plug-ins, no VST3 or ASIO yet.
- Settings: the **Streaming** section is gone; **Streaming settings…** is now at the top of **Outputs / NDI / OMT / SRT**. **Shortcuts** is a list with a search box, a category filter and per-row on/off, Edit and Delete; **New shortcut** opens an editor with the commands grouped by category, and **MIDI devices…** opens a window to detect and choose the controllers. The function reference is grouped by category.

- Audio: a **Master limiter** (look-ahead, ceiling and release, off by default) on the Program mix, recordings, streams, the Master meter and the Master output device. A **Loudness** meter in the Master audio settings shows momentary, short-term and integrated LUFS and an estimated true peak, following ITU-R BS.1770 and EBU R128 gating. **Audio Settings → Ducking** lowers an input while a trigger input is loud. Capture devices' clock drift is now measured and followed in ppm (shown in the Audio Engine table) instead of being corrected only a few samples at a time. Not yet included: ASIO output and VST/CLAP effect plug-ins.
- Hybrid laptops: LiveMix now asks the NVIDIA Optimus and AMD switchable-graphics drivers to run OpenGL on the dedicated GPU (the choice in Windows Graphics settings still wins). With **Automatic**, the D3D11 adapter follows the OpenGL one, or the high-performance adapter when none matches. **Settings → Graphics** shows the D3D11 adapter in use with its dedicated memory, and warns when OpenGL and D3D11 use different adapters or the adapter has less than 3 GB. `livemix --report` lists the D3D11 adapters with their memory.
- Testing: `livemix --report` prints the version, OS, FFmpeg build, encoders, protocols and graphics adapters for a bug or hardware report. `livemix --selftest <folder>` checks FFmpeg, FFprobe, x264, AAC and RTMP and round-trips a generated clip, writes `selftest.txt` and exits with 1 when a required check fails. New [Testing guide](docs/TESTING.md), [Architecture](docs/ARCHITECTURE.md) and [Security policy](SECURITY.md); a weekly toolchain workflow and a non-blocking formatting and lint job.
- Replay with **Play MP4 while recording (FFmpeg)** now keeps one FFmpeg encoder per camera running for the whole recording. The encoder writes its output as consecutive pieces of about four seconds (`-p00000.fmp4.mp4`, `-p00001`…) cut on the same keyframes for every camera, and the Replay engine takes each piece as a segment when it closes, instead of closing every camera's encoder and opening a new one every four seconds. With a hardware encoder this removes the overlap that opened up to twice as many encoder sessions as cameras, so eight cameras stay within the session limit of NVENC and similar encoders. A camera whose pictures stop repeats its last picture so its pieces keep closing, and a gap of 30 seconds restarts its encoder. An FFmpeg failure, a switch to software encoding or stopping the recording ends the encoders as before. Recordings with an angle recorded as original OMT video, and recordings without the option, keep one encoder per segment. The first piece of a recording carries the AAC encoder delay (about 21 ms) after its first frame; later pieces no longer do.

## 0.0.1-alpha.2 - 2026-11-20

- Documentation: new screenshots of the Replay controller, the Teleprompter and the live timing tower in the README, the project page and the operator guide. `LIVEMIX_OPEN=teleprompter` with `--screenshot` renders the Teleprompter scene.

- External Output Settings: a **Format preset** for the External Renderer (720p50/59.94, 1080i50/59.94, 1080p23.98–59.94, 2160p25–59.94) sets size, rate and interlacing in one step.
- Web Browser input: audio from embedded frames (such as a video player inside the page) now reaches the mixer, and several sounds playing at once are mixed instead of queued one after another.
- Replay: the end-of-segment report also counts frames a camera's encoder could not take in time.

- Add title countdowns: `SetCountdown`, `StartCountdown`, `PauseCountdown`, `SuspendCountdown`, `StopCountdown`, `AdjustCountdown` and `ChangeCountdown` drive a time in a GT title field, following the original's countdown rules (rounding up to the shown second, pause toggling, adjustments kept within the duration).
- Replay reports cameras that skipped frames when a segment closes ("Last segment: camera 2 skipped 14 frames"), counting each missing frame interval as the original's replay writer does.

- Added **Replay → Setup → Record cameras from capture** (off by default). Camera angles are encoded from the source's capture thread (Media Foundation, DirectShow, DeckLink, NDI, OMT, SRT and FFmpeg devices) instead of the Program renderer and a GPU readback, and the update loop sends only their audio. Only inputs whose picture is exactly what the source captures qualify: an input with a position, crop, layers, colour correction or effects, key, mirror, sharpen, deinterlace, aspect ratio or video delay is still rendered, so the recording keeps those settings. Pictures are kept at the replay frame rate. On Windows, a camera that matches the replay size is converted to NV12 once, in integer arithmetic, before reaching the encoder. Recorded inputs switch to system-memory frames. A camera that sends no picture within two seconds is rendered for the rest of the recording. Replay encoders queue 10 frames instead of 5 to hold the separate audio frames.
- Replay performance with many cameras: Windows Media Foundation replay segments are encoded with a keyframe every half second, no B-frames and low-latency mode (an encoder that rejects these settings records with its defaults), so cueing, jog and reverse decode fewer frames. Reverse and backward jog keep the pictures decoded on the way to an earlier frame on the GPU (up to 256 MB per player) and show the next backward steps without seeking again. The Program readback allows 32 frames in flight instead of 16, and its buffer pool holds frames for every output (up to 512 MB, NV12 and BGRA together) instead of one recording's queue, so eight replay cameras reuse buffers instead of allocating each frame.

- GT brushes: a brush with `Type="Transparent"` no longer paints its `Color` (frames with a transparent fill drew as solid panels), gradient stops without a colour are transparent instead of taking the brush colour, gradients follow the brush's `WrapX` (Clamp, Wrap or Mirror), and a shape with a transparent fill casts a shadow only from its outline.

- GT titles: rectangles with the Cube geometry draw as a box that can spin, `Page1`, `Page2`… storyboards play once on request (**Play page** in the Title Editor, or `TitleBeginAnimation <input> Page1`), the Scroll animation moves a brush across its object, images with several pictures in their resource cycle through them (ImageSequenceLoop), 3D rotation about X or Y squashes and mirrors any object, and text can be mirrored. A mask that names an object missing from the title, and the `Style`, `SizeMode`, `Locked`, `DataFlags` and empty `TextDecoration` defaults, no longer count as gaps. Only titles whose pictures are missing from their package still report an unsupported feature: 733 of the 743 titles in a vMix install now open clean (722 before).
- GT titles: `QRCode` objects draw a QR code of the text of the field named like the object, the Skew effect now applies to pictures and text, half turns about X or Y and the FlipX and FlipY effects mirror shapes and pictures, and a mask limits an object to the area of the mask object. A mask is an approximation, so `livemix --gt-report` lists it on an `approximate:` line instead of as unsupported. Against the 743 titles in a vMix install, 722 now open with no unsupported feature (698 before).
- Windows Replay packs eligible H.264 angles to NV12 on the GPU before reading frames into system memory, with BGRA fallback.

- GT titles: `Ticker` objects scroll their items in a loop, horizontally or vertically, with plain text or with the item template of the title. The items are the text of the ticker's field, one per line (`|` separates the fields of a template item), so they can be edited in the title editor. All 19 ticker titles in a vMix install now open with no unsupported feature (698 of 743, up from 592).
- GT titles: rectangles with a `Radius` are drawn with rounded corners, `TextEffect` Uppercase and Lowercase and `FontStretch` are applied, the FlipX and FlipY effects mirror pictures, and bitmaps the package lacks are read from beside the title or from a `textures` folder (the vMix texture library when installed, or the folder in `LIVEMIX_GT_TEXTURES`). The transparent "Clear Image" placeholder no longer counts as missing. Against the 743 titles in a vMix install, 682 now open with no unsupported feature (592 before).
- Fixed Image and Photos inputs failing with "invalid PNG signature" when a picture's extension does not match its contents (for example a JPEG saved as `.png`). The format is now detected from the file contents.

- Added `livemix --gt-report <file or folder>`, which loads every `.gtzip` under a path and lists the GT features LiveMix does not support and the attributes it ignores, per file and by how many files use each. The reader now also reports a layer without a composition and an image without a bitmap, which it used to skip silently.
- GT titles now play continuous **FillOffset** and **StrokeOffset** (scrolling gradient fills and outlines), **Bounce** entrances and exits, and **RotateContinuous** on any object. They also accept a continuous **None**, and draw gradient outlines (shapes previously drew every outline in one colour). Gradients and bitmap fills mirror past their ends like GT brushes, which changes how some static gradients look. Fixed swapped **CubicEasingIn** and **CubicEasingOut** curves, which made eased GT animations start slow where they should start fast and vice versa.
- Draw GT Designer objects rotated with **Transform** (shapes, gradients, pictures and text turn about their centre). 96 of the 101 bundled vMix titles that use it now draw it; 3D tilt, rotated layers and Transform scale or pan are still reported as unsupported. Add an ignored `report_unsupported_gt_features` test that counts missing GT features across a folder of titles.

- Added Live Timing for GT titles: a JSON or XML file or http(s) URL is read on a background thread and mapped onto `Row1…RowN` fields, with lap time, gap to the leader and interval, class filtering or rotation, rows that slide when positions change, and one data-change animation per changed field. Shortcuts `SetTimingMode` and `SetTimingClass` change the view. The `docs/examples/timing-tower` folder has a template generator, sample data and a race simulator.
- Added a live timing tower for GT titles. A title reads a JSON or XML file or URL on a background thread and fills its `Row1…RowN` fields, with lap time, gap to the leader or interval, class filtering and rotation, rows that slide when the order changes, and one data-change animation per changed field. `docs/examples/timing-tower` has a generator for a template, sample data and a race simulator. GT titles can now animate several fields at once; this adds the `ureq` HTTPS client.

- Input and Master faders and the headphone knob now follow the original's audio taper, gain = (fader / 100)⁴ (100 = 0 dB, 50 ≈ −24 dB), instead of a linear gain; fader and knob tooltips show gain and dB. New inputs and Master start at 100. Imported and exported legacy presets store `VolumeF` as gain, and a missing value means full volume. LiveMix presets keep their saved fader positions, so their levels change only through the new curve.

- Speed up Windows Media Foundation recording from system-memory frames: scaling to the Output Size and the RGBA→BGRA swap now happen in one multi-threaded pass straight into the encoder buffer, each recording queues 5 frames like the original encoder pool instead of 3, and the Program readback pool keeps enough frames to recycle buffers during a recording.
- Record MP4 AAC audio at 192 Kbps on Windows (was 128 Kbps), matching the original's default Audio Bit Rate capped to what the Windows AAC encoder accepts.

- Let each Teleprompter follow a selected input's pre-fader audio level and pause scrolling during silence.

- Add a Sony Camera / SRT listener input with optional Sony Camera Remote SDK control through a local REST bridge and Camera Match.

- Add optional fragmented MP4 recording for H.264 and HEVC Replay angles, so Play can read an event from the active recording.
- Isolate Replay encoders from the compositor's Windows graphics device. Replay defaults to software encoding and automatically switches to software after an error in an encoded angle when hardware encoding is enabled.

- Add browser preview mouse and keyboard controls and stereo audio from eligible page sources, GT letter spacing and text shadows, and HyperDeck transport status and ordered playlists.
- Add Windows DirectShow filter properties and per-input field blending, and Camera Match exposure and white balance requests on supported UVC drivers.
- Prepare OMT Replay events from the active recording without forcing segment rotation.
- Allow compatible Windows Media Foundation capture devices to supply GPU textures, retaining CPU frames for raw MultiCorder and effects that require them.

- Add two configurable production clocks, independent stereo output devices for Master and A–G, independent DeckLink Auto formats and optional indexed Replay resume above 0%.
- Add HyperDeck clip, range and recording controls to capture input settings.

- Replay quick marks (**-5** to **-20**) now park the selected player on the new highlight's In Point, waiting for the open recording segment to close when recording live. **Play Selected** and **PL** explain when there is nothing to play, and imported read-only sessions no longer offer playlist edits that could not be saved.
- Add an optional slow-frame log, enabled with `LIVEMIX_SLOW_FRAMES`, that records how long each phase of a slow interface update took.
- Add Camera Match: compare a reference and a target camera, get advice for exposure (shutter, iris, ISO), white balance, tint, contrast and saturation, and optionally match the target in software through its Colour Correction.

- Record original OMT VMX1 video to MKV in MultiCorder and Replay, with source audio and indexed replay timestamps.
- Add optional MKV stream copy after native NDI recording in MultiCorder.

- Add optional native NDI MOV recording in MultiCorder through the NDI Record utility.
- Add separate storage folders per Replay camera and retain each segment's original location for playback and export.

- Add selectable DeckLink embedded audio capture on macOS, 16-channel DeckLink playback for Master and A–G, and per-input reverb tail reduction.

- Add input noise suppression using RNNoise, up to 16 channels of DeckLink capture on Windows and optional v210 DeckLink output.

- Add independent Preview selection, Cut and Fade to each Mix input.

- Add reusable Mix inputs composed of existing layers, with optional Program and Preview tally passthrough.

- Add buses C–G for input routing and monitoring, and select single or combined buses for MultiCorder audio.

- Route original capture channels independently to stereo Master, A, B and headphones.

- Add per-input GO shortcut actions, SRT destinations in Streaming Settings, eight output routes and an optional post-Master headphone feed.

- Add input AGC, adjustable dynamics and routing for additional capture channels on audio devices and NDI/OMT.

- Add pre- and post-fader input meters, a per-input mixer visibility toggle and right-channel gain trim.
- Save named stereo matrix presets with each input.

- Smooth compressor gain changes and preserve its envelope when adjusting or bypassing it during playback.

- Expand input Audio Settings and add Channel Mixer, a stereo Channel Matrix, Bus Mixer and EQ, gate and compressor bypass controls.

- Add a cancellable sequential disk write test to Recording Setup.

- Move advanced External window controls to Outputs / NDI / OMT / SRT.

- Exclude global overlays when showing the Teleprompter in Preview, Program or a routed output.
- Show a status message when Pause Inputs is clicked, including how many video inputs were paused.

- Add a documentation index, a Cameras and capture cards section in the operator guide, a quick start and FAQ in the README, issue and pull request templates, crate metadata, and a project page published with GitHub Pages from `docs/site`.
- Skip drawing and laying out input card controls in rows outside the visible grid when resizing or scrolling.

- Add a LiveMix application icon and a startup screen for the production desk.

- Add a graphics-only DeckLink Key + Fill output on Windows and macOS, with transparent Program overlays and validation of the device profile and video mode.

- Add a Teleprompter input: a script that scrolls at a chosen reading speed (lines per minute) with text size, line spacing, margins, alignment, colours, a highlighted reading line, and mirror or flip for a prompter glass. Play, pause, restart and seek from the input tile or Input Settings → Teleprompter; the script and settings are saved in presets. Load a script from a .txt file (UTF-8, UTF-16 or Windows text) in Add Input or Input Settings, and control the scroll with shortcuts, MIDI or automation: TeleprompterPlayPause, Faster, Slower, Speed, Scroll, Home, End, Bigger, Smaller, FlipSides, FlipVertical and Loop. Settings → Shortcuts → Add Teleprompter keys binds Space, the arrows, Home, + and −.
- Add Input → Camera reads the selected camera's capture options (Resolution, Frame Rate with interlaced modes, Video Format) and an Audio Device row, so capture cards that carry audio on a separate Windows audio input are captured as one input. The same options are in Input Settings, and the audio device is saved in presets.
- Add per-input blur and image alpha masks under Effects, with preset persistence.
- Select the embedded audio bus and delay separately for each DeckLink output.

- Organize External Output into four tabs and automatically detect DeckLink devices at startup and when opening the page.
- List Blackmagic capture devices under Camera. Pause Inputs pauses playable video and both replay channels and stops automatic playlist advancement.

- Add Input → Camera reads the selected camera's capture options (Resolution, Frame Rate with interlaced modes, Video Format) and an Audio Device row, so capture cards that carry audio on a separate Windows audio input are captured as one input. The same options are in Input Settings, and the audio device is saved in presets.

- Fixed crackling and dropouts in audio. The mixer no longer skips an input for a block when a reader holds its buffer, which silenced about 10 ms every few seconds during file playback. File playback uses a clock that moves by at most one sample per update and re-anchors on resume. Recording, streaming, MultiCorder, NDI, OMT and DeckLink take contiguous audio windows, so samples are no longer repeated or skipped between frames, and a short output queue keeps audio and picture in the same frame with no added delay.
- Decoded files that peak above 0 dBFS are rolled off smoothly above 80% of full scale instead of being hard-clipped by the converter.
- Schedule NDI and OMT input audio and video from their sender timestamps on a shared local clock.
- Route delayed source audio through Video Delay inputs and display the newest picture eligible for the configured delay.

- Reuse existing OpenGL texture storage for same-size video uploads and avoid a second upload when an input moves to Preview or Program as a new frame arrives.

- Show the FFmpeg executable in Settings → About and test hardware encoders at the configured output size and frame rate before FFmpeg recording or streaming.
- Upload smaller video textures for input cards that only appear in the grid and restore the original resolution when needed.

- Show the total duration of Media Foundation video files as soon as the reader opens.

- Changing Preview while the T-bar is between endpoints updates the incoming source in Program without moving the fader.

- Replaced the Replay panel with a Replay controller: A/B players beside the camera grid, four Events lists, eight playlists, per-angle Selected and Favourite marks, comments and 56 tags, Shift In/Out, quick marks for the last 5 to 20 seconds, Play Selected, Preview Mode with Take, and an undocked window.
- Playlists keep their own In/Out points, speed and mix per clip, mix between Replay A and B on Program, and are stored with the Events lists and tags in the session manifest.
- Settings and Input Settings use the available screen height and a wider page before scrolling, with compact navigation. Display shows the project format beside the Fullscreen outputs. Audio groups the meter toggles and Fade To Black audio. Options contains Start External Output. Per-input automatic audio mixing is in General, and effect switches appear on the Effects rows.
- Split `main.rs` into `app`, `outputs`, `desk`, `sources`, `mixer`, `settings`, `ui` and `replay` submodules without behavior changes.

- New project presets and automatic recovery use the .livemix extension. Older XML presets open by content, and XML settings exports use a LiveMix section.

- Added per-input 3D LUTs from .cube or tiled PNG files and a luma key with threshold, softness and inversion. D3D11 inputs apply both effects in the OpenGL shader.
- Added Web Browser inputs with an isolated, shared Chromium process and optional transparent backgrounds.

- Added optional D3D11VA decoding for high-resolution FFmpeg file playback on Windows, with background format detection and software recovery.
- Added optional VideoToolbox decoding for high-resolution FFmpeg file playback on macOS with the same software recovery.
- Standardized product-facing labels and documentation, retaining legacy file compatibility and the third-party MIT notice.

- Index Replay frames per angle using capture time and the encoder's file position, including when frames are dropped.
- Added static PowerPoint and LibreOffice presentation inputs with manual slide navigation.
- Added Virtual Set inputs with configurable scene layers and animated wide, left and right views.
- Added a MediaMTX end-to-end test for two RTMP destinations sharing one encoder and one SRT output.

- Kept D3D11 video textures on the GPU while applying chroma key and colour adjustments, with the existing CPU path as fallback.
- Rendered the waveform, RGB parade and vectorscope on the GPU when available. Matched the reference scope texture dimensions and retained the CPU fallback.

- Added Legacy XML settings import and export for mapped preferences alongside native JSON backups.
- Added an optional DirectShow video decoder on Windows with MPEG-2 and H.264 selection, a filter blocklist and FFmpeg fallback.

- Added Settings import, export and confirmed reset with a backup of the previous preferences. Exports omit RTMP destinations and keys and SRT secrets.
- Added per-input decoder diagnostics, including Windows Media Foundation fallback to FFmpeg before the first picture.
- Added live Program, Preview, recording, streaming and overlay status to the local Web Controller, with overlay controls.
- Made unsupported GT features visible in the title editor and reused mix buffers in the headphone audio callback.
- Added a Program readback frame counter and adjusted spacing in Add Input, Input Settings and External settings.

- Added English and Brazilian Portuguese interface options with a persistent language setting and contributor translation catalogs.

- Added the Replay A compact strip with recording, marks, last-event playback, speed and setup.
- Added editable keyboard and MIDI bindings, learn mode, partial shortcut template import, a searchable function reference and shared action dispatch.
- Added configurable MIDI Note and CC feedback for tally and operating states.

- Added Master/source audio selection per stream, a YouTube stereo AAC profile at 44.1 kHz, and copyable RTMP/RTMPS and SRT diagnostics.
- Added live camera previews in the Replay controller and improved recovery and reporting for the Last preset button.
- Expanded Legacy shortcut commands for layers, routing, title text, audio and Replay event management.

- Added session-level Replay monitor options and an optional advanced view with camera assignment and independent Replay B cue, jog and take controls.
- Changed Last to load a separate automatic project recovery preset, refreshed every minute and before New or normal shutdown.

- Exposed independent A/B replay speed controls from 0% to 100%, with 0% pausing the selected channel.
- Added a recorded-position slider for marking replay events from retained footage.
- Replay marks appear immediately. Normal-speed playback on an individual channel opens the recorded segments directly and closes an active segment early only when playback needs it.

## 0.0001.alpha

### Production and operator controls

- Added Graphite, Slate and Midnight themes, editable Preview and Output colors, dual Fullscreen routes and a Production Clock.
- Added audio-only file inputs, recent media selection and optional NDI/OMT source thumbnails.
- Expanded streaming to five slots and added independent sources, resolutions up to 2160p, bitrate overrides and HEVC over RTMP/RTMPS.
- Added a Windows camera low-latency option, headphone device selection and defaults for input audio delay, routing and automatic mixing.

- Reduced the default height of Settings, Input Settings and Audio Settings. Longer pages scroll within the dialog.
- Standardized spacing and added toggle switches in Settings, Input Settings, Recording Setup, MultiCorder and Streaming Settings.

- Redesigned the docked Audio Mixer with collapsible output and input groups, stereo dBFS meters, compact faders, an Audio Engine statistics window, independent headphone volume, and dedicated Master and per-input audio settings. Added headphone Solo with a pre-fader option and made automatic input mixing follow Program transitions.

- Added persistent multicamera replay sessions, rolling capture, shared event time ranges, Replay A/B inputs, per-channel speed, event selection, and MP4 export.
- Added direct playback of finalized replay segments, frame stepping, seek-based reverse, and read-only import of legacy replay metadata and supported media.
- Added stereo meters to audio-capable inputs and configurable Program and input meters to both MultiViews.
- Stabilized the headphone monitor callback clock and kept resampling phase across blocks to reduce discontinuities from callback jitter. Buffered system audio capture so a mixer read can no longer discard a device callback.
- Added a Telestrator input with a freehand editor and local browser drawing. Added a Video Delay input with a configurable buffer.
- Added local web control, VISCA-over-IP PTZ, command scripts and Program-entry triggers. Added MIDI backend and binding models. Device selection and event dispatch are pending.
- Expanded per-input audio processing and color adjustment. Expanded preset import reporting for unsupported inputs and missing assets.

### Media paths

- Added per-slot stereo audio controls and recording profiles for AVI, MKV, MPEG-2, WMV, MOV and MXF. Windows WMV9 now muxes stereo WMA2.
- Enabled Settings → Decoders with extension-based FFmpeg routing on Windows and optional FFmpeg deinterlacing on Windows and macOS.

- Added Windows D3D11 decoder and recorder interop with OpenGL for supported adapter and driver combinations. Program recording can use GPU textures directly when the fast path is available.
- Added shared encoder groups for compatible RTMP destinations. Added replay and delay buffering, with explicit source selection and bounded queues on the live media paths.

### Documentation

- Expanded the project overview and documented setup, optional runtimes, operator workflows, contributor and agent guidance, and remaining work. Added the MIT notice for third-party components.
