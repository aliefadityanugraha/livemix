# LiveMix — open-source live video switcher and streaming studio in Rust

[![Rust CI](https://github.com/aliefadityanugraha/livemix/actions/workflows/rust.yml/badge.svg)](https://github.com/aliefadityanugraha/livemix/actions/workflows/rust.yml)
[![Latest release](https://img.shields.io/github/v/release/aliefadityanugraha/livemix?include_prereleases&label=release)](https://github.com/aliefadityanugraha/livemix/releases)
[![Platforms](https://img.shields.io/badge/platforms-Windows%20x64%20%7C%20Linux%20x64%20%7C%20Apple%20Silicon-blue)](docs/SETUP.md)
[![Status](https://img.shields.io/badge/status-alpha-orange)](docs/ROADMAP.md)
[![Project page](https://img.shields.io/badge/project%20page-aliefadityanugraha.github.io%2Flivemix-informational)](https://aliefadityanugraha.github.io/livemix/)

**Switch cameras, clips, graphics and network video, mix stereo audio, record, stream and run instant replay and a teleprompter from one desktop app.** Project page: [aliefadityanugraha.github.io/livemix](https://aliefadityanugraha.github.io/livemix/).

LiveMix is a Rust live video production switcher for Windows x64, Linux x64, and Apple Silicon Macs. It combines camera feeds, clips, desktop capture, network video, graphics, live captions, and stereo audio in a Preview and Program workflow. Operators can prepare a shot in Preview, switch it to Program, and send independently routed feeds to local displays, recorders and network receivers. The egui interface features four modern broadcast themes (`Midnight Slate`, `Obsidian Cyan`, `Studio Graphite`, `Broadcast Emerald`), configurable `Motion Level` (`High`, `Subtle`, `Low Power`), and DPI-independent vector icons.

![LiveMix Preview and Program monitors, transition controls, categories and Audio Mixer](docs/screenshots/screen.png)

## Start here

Test builds for Windows x64 and Linux x64 are published under [GitHub Releases](https://github.com/aliefadityanugraha/livemix/releases). Apple Silicon bundles can be built locally with `./scripts/package-macos.sh`. See the setup guide below for FFmpeg, device runtimes and platform requirements.

| Guide | What it covers |
| --- | --- |
| [Project page](https://aliefadityanugraha.github.io/livemix/) | Overview, screenshots and download links |
| [Documentation index](docs/README.md) | Every guide, grouped by what you want to do |
| [Setup and dependencies](docs/SETUP.md) | Windows and Mac builds, FFmpeg, NDI, OMT, DeckLink, permissions and GPU setup |
| [Windows Virtual Camera](vcam-win/README.md) | Build, register and troubleshoot `livemix_vcam.dll` |
| [Operator guide](docs/OPERATOR.md) | Switching, audio, recording, streaming, replay, telestration and automation |
| [Changes](CHANGELOG.md) | Implemented changes and the conditions under which they work |
| [Roadmap](docs/ROADMAP.md) | Open work, hardware validation and performance priorities |
| [Agent guide](AGENTS.md) | Source map, test commands, safety of project state and contribution workflow |

## What it does

- **Switch and compose.** Use Cut, timed transitions, T-bar, GT stingers, eight overlay channels, layered inputs, position, crop, chroma key, luma key, 3D LUTs and colour adjustments. Monitor the picture with waveform, RGB parade, vectorscope and safe areas.
- **Mix stereo audio and pre-check mics.** Capture and monitor 48 kHz audio (including Windows WASAPI Desktop Audio Loopback), route through Master and buses A–G (including VB-Cable compatible output routing), run ITU-R BS.1770 loudness, Master limiter, CLAP audio plugins, per-input EQ/gate/compression/gain/delay, and check live VU levels before adding an audio input.
- **Live Caption & Subtitles.** Generate real-time captions using (1) Background Chrome/Edge Web Speech, (2) offline local Whisper AI (`whisper-cli` bundled with 6 downloadable GGML models saved on disk), or (3) Deepgram Cloud WebSocket. Includes dual 16:9 & 9:16 overlays, left-to-right word pagination, per-word animations, manual Pin text, Web Controller mirroring, and `.srt`/`.vtt` export.
- **Visual GT Title Editor & Live Data.** Create and edit `formatVersion: 1` JSON title templates in a 3-pane studio editor (Layers, interactive 16:9 Canvas, Inspector, Intro/Outro preview, Undo/Redo). Drive titles in real time with Event Timer (Countdown/Count-up/Clock), 2-team Scoreboard, and JSON/CSV Live Data bindings.
- **Record and distribute.** Route independent outputs to local windows, DeckLink, Virtual Camera (Windows DirectShow), NDI, OMT or SRT as supported. Record two configured routes or use MultiCorder. Stream simultaneously to Landscape (16:9) and Portrait (9:16) destinations—using either automatic center-crop/letterbox or a dedicated **Custom Vertical Layout** 9:16 canvas with per-overlay rotation (`0°/90°/180°/270°`) and safe zones—with a 1-2-3 start/stop countdown marking. Compatible Landscape or Portrait RTMP destinations can share an encoder.
- **Operate a show.** Mark events from up to eight Replay angles and cue the A/B players independently. Use the Telestrator, keyboard and MIDI controls, multi-tab Web Controller (LAN access, QR code, Username/Password auth, HTTP/TCP API), Web & TSL UMD 3.1 Tally Lights, scripts and VISCA over UDP.
- **Capture hardware.** Add webcams, USB cameras, HDMI/SDI capture cards, Blackmagic DeckLink devices, NDI and OMT sources. For cameras, pick the resolution, frame rate (interlaced modes included) and video format the device reports, and attach the card's audio input.
- **Read a script.** The Teleprompter input scrolls a script at a chosen speed, with a reading line, mirror and flip for a prompter glass, text file import and keyboard, MIDI and automation controls. Send it to the presenter's display without putting it on Program.
- **Build studio scenes.** Capture a web page as an input or add a static PowerPoint, LibreOffice or PDF presentation deck with manual slide navigation (`NextSlide` / `PreviousSlide` / `SetSlide` / `GoToSlide` shortcuts). Build a Virtual Set with backdrop, presenter and foreground layers, then switch between animated camera views. Available in English, Português (Brasil) and Bahasa Indonesia.
- **Move projects between sessions.** Save and reopen LiveMix `.livemix` project presets, organize inputs with custom categories and workspace Undo/Redo, or export/import self-contained portable `.zip` **Project Bundles** containing both the preset and referenced media files. The import report lists missing media and unsupported input types. Compatibility with third-party presets and GT templates is partial.

## Screenshots

| Live Caption | Visual Title Editor |
| --- | --- |
| ![Live Caption dialog with Browser Web Speech and offline Local Whisper AI models](docs/screenshots/live-caption.png) | ![Visual GT Title Editor with Layers, interactive 16:9 canvas and Inspector](docs/screenshots/title-editor.png) |

| Vertical Layout Editor (9:16) | Live Data & Timer |
| --- | --- |
| ![Vertical Layout Editor (9:16) with safe zones and rotation controls](docs/screenshots/vertical-layout-editor.png) | ![Live Data & Timer dialog with Event Timer, Scoreboard and JSON/CSV Data Sources](docs/screenshots/live-data.png) |

| Waveform & Vectorscope | Instant Replay Controller |
| --- | --- |
| ![Waveform and vectorscope live video scopes in Preview](docs/screenshots/color-scope.png) | ![Instant Replay controller with A/B players, event lists, playlists and tag controls](docs/screenshots/replay.png) |

| Outputs / NDI / OMT / SRT | Manage Categories |
| --- | --- |
| ![Settings — Outputs / NDI / OMT / SRT and Virtual Cam routing](docs/screenshots/ndi-out.png) | ![Manage Categories dialog with color-coded tabs and filter rules](docs/screenshots/category.png) |

## Quick start

1. Download a test build from [Releases](https://github.com/aliefadityanugraha/livemix/releases), or build from source with `cargo build --locked --release` in `app/` (see [Setup](docs/SETUP.md)).
2. Install FFmpeg (with FFprobe) for RTMP and SRT streaming, audio from video files, Replay playback and export, and on a Mac for media and camera capture. The [setup guide](docs/SETUP.md#install-only-what-you-use) lists what needs it. Then start LiveMix.
3. Open **Add Input**, add a camera, clip or test source, click its card to put it in **Preview**, and press **Cut** or a transition to send it to **Program**.
4. Open the **Record** or **Stream** gear to send Program to a file, RTMP or SRT. The [operator guide](docs/OPERATOR.md) covers each step.

## Frequently asked questions

**Which systems does it run on?** Windows x64, Linux x64, and Apple Silicon Macs. The platforms have separate media backends; see [Setup](docs/SETUP.md) for what each one supports and how releases are packaged.

**Does it need special hardware?** No. A webcam or the built-in test sources are enough to try it. DeckLink, NDI and OMT need their own drivers or runtimes, listed in [Setup](docs/SETUP.md).

**Can I open presets from other switchers?** Partly. The import report lists missing media and unsupported input types. See the [operator guide](docs/OPERATOR.md).

**Is it ready for a live show?** It is alpha software. Rehearse first, and see the [roadmap](docs/ROADMAP.md) for combinations that still need hardware testing.

**How do I help?** Test it on your hardware and report what you find. See [Contributing](CONTRIBUTING.md).

## Contribute

Operators can help validate DeckLink and network video on real hardware, check Replay sync across cameras or record a 30-minute A/V test. Developers can take on browser inputs, GPU readback reduction, or a reproducible GT fixture. See [Contributing](CONTRIBUTING.md) and the [roadmap](docs/ROADMAP.md) for starting points.

## Translations

Choose the interface language in **Settings → Options**. See the [translation guide](app/locales/README.md) to contribute another language.

## Project status

LiveMix is in alpha. Windows can keep compatible decoded clips and eligible hardware recording surfaces on the GPU when OpenGL and D3D11 use the same adapter. Other configurations may use system memory. Apple Silicon has a separate build and media backend. Consult the [roadmap](docs/ROADMAP.md) for the hardware and workflow combinations that still need testing.

The [screenshots](docs/screenshots) show the Windows interface with demo sources. Report bugs with the operating system, GPU and driver, input type, project format, output route and steps to reproduce. [Open an issue](https://github.com/aliefadityanugraha/livemix/issues)

Third-party DSP and VISCA code is covered by the [MIT notice](docs/THIRD-PARTY-MIT.txt).

NDI® is a registered trademark of Vizrt NDI AB. See [NDI-LICENSE.txt](docs/NDI-LICENSE.txt) for runtime and licensing details.
