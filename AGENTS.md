# Working on LiveMix

The repository root contains documentation and CI. The Rust crate is in `app/`. Read and write text files as UTF-8 without BOM. Check `git status --short` before editing and preserve existing work. See [setup](docs/SETUP.md) for platform prerequisites, the [operator guide](docs/OPERATOR.md) for entry points, and the [roadmap](docs/ROADMAP.md) for open work.

## Source map

| Area | Files under `app/src/` |
| --- | --- |
| Entry point, core state, startup, history, locale, diagnostics | `main.rs`, `app.rs`, `model.rs`, `startup.rs`, `history.rs`, `locale.rs`, `slowframe.rs`, `selftest.rs` |
| Switching desk, monitors, MultiView and output windows | `desk.rs` |
| Input tiles, input settings and camera matching | `sources.rs`, `cammatch.rs` |
| Settings window, pages and XML settings import/export | `settings.rs`, `settings/about.rs`, `settings/display.rs`, `settings/external.rs`, `settings/recording.rs`, `settings/tally.rs`, `settings/web.rs`, `settings_xml.rs` |
| Dialogs, theming, vector icons and studio tools | `ui.rs`, `ui_kit.rs`, `ui/theme.rs`, `ui/gradients.rs`, `ui/icons.rs`, `ui/widgets.rs`, `ui/setup.rs`, `ui/vertical_editor.rs`, `ui/caption.rs`, `ui/livedata.rs`, `ui/audio_check.rs`, `ui/categories.rs`, `ui/video_call.rs` |
| Live Caption pipeline (audio tap, browser, Whisper, Deepgram, export) | `caption/mod.rs`, `caption/bus.rs`, `caption/browser.rs`, `caption/local.rs`, `caption/stt.rs`, `caption/failover.rs`, `caption/export.rs` |
| Titles, Live Data, timers and clocks | `gt.rs`, `gt/json.rs`, `gt/editor.rs`, `livedata.rs`, `timing.rs`, `countdown.rs`, `production_clock.rs` |
| Replay session, engine, setup and controller | `replay.rs`, `replay/engine.rs`, `replay/ui.rs`, `replay/controller.rs` |
| Outputs, recording, presets, bundles and virtual camera | `outputs.rs`, `preset.rs`, `bundle.rs`, `disk_speed.rs`, `reconnect.rs`, `vcam.rs` |
| Media backends and shared frame types | `media.rs` (Windows), `media_macos.rs`, `media_linux.rs`, `media_common.rs`, `ffmpeg_media.rs`, `directshow.rs`, `web_input.rs`, `video_call.rs`, `slides.rs` |
| Program composition, scopes, colour FX and GPU transfers | `program.rs`, `render.rs`, `scopes.rs`, `colour_fx.rs`, `performance.rs`, `dx_interop.rs` |
| Mixing, capture, monitoring, DSP and CLAP plugins | `audio.rs`, `dsp.rs`, `mixer.rs`, `master_audio.rs`, `clap.rs` |
| Physical/network I/O, automation and operator controls | `decklink.rs`, `decklink_macos.rs`, `decklink_linux.rs`, `decklink_keyer_macos.rs`, `decklink_pixels.rs`, `ndi.rs`, `omt.rs`, `omt_record.rs`, `srt.rs`, `stream.rs`, `hyperdeck.rs`, `sony_remote.rs`, `automation.rs`, `rhai_script.rs`, `controls.rs`, `shortcut_ops.rs`, `midi.rs`, `ptz.rs`, `tally.rs`, `livecheck.rs` |

## Implementation checks

- Follow the feature through its UI entry point, routing and teardown. Keep capture, encoder and network work off the UI thread, retain bounded queues, and handle shutdown and restarts. Preserve timestamp relationships between video, audio and replay angles.
- Preserve adapter identity, resource lifetimes and synchronization when changing GPU paths. Validate both the accelerated path and the fallback. Report hardware acceleration only after the encoder or decoder actually initializes.
- Preserve preset defaults and stable input references for older files. Use synthetic fixtures or fixtures explicitly supplied by the operator. Keep proprietary templates, original binaries, decompilation artifacts, logs, machine-specific settings and credentials out of commits.
- Update [the changelog](CHANGELOG.md) when behavior changes, and update the relevant operator or setup section when controls or dependencies change. Keep diffs scoped to the feature.

## Verification

From the repository root, run `git diff --check`. From `app/`, use the applicable commands.

```text
cargo build --locked --release
cargo test --locked --release -- --skip desktop_capture_delivers_frames --skip first_camera_delivers_frames
cargo check --locked --target aarch64-apple-darwin
```

Install the Apple target through Rustup before cross-checking. A cross-check verifies compilation and types. Native macOS CI also links, runs FFmpeg tests and packages the app. Run camera, desktop, network loopback and GPU integration tests separately on a machine with the required devices, libraries and permissions. Find ignored tests with `cargo test -- --list` and opt into the relevant tests by name. Report exact commands and which paths were exercised. Use [the MediaMTX script](docs/SETUP.md#streaming-integration-test) to verify video, stereo audio and timing through two shared RTMP destinations and one SRT output. For media performance changes, record the source, project format, GPU, selected path, frame drops and whether Program frames returned to system memory.
