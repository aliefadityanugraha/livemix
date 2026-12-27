# Architecture

A short orientation for contributors. The source map in [AGENTS.md](../AGENTS.md) lists which file owns
which feature; this page explains how the pieces fit.

```text
 inputs ──► media backends ──► frames ──► mixer / render ──► Program ──► outputs
 (camera,    (media.rs,         (media_common.rs)   │            │         (record, stream,
  NDI, OMT,   ffmpeg_media.rs,                      │            │          SRT, DeckLink,
  SRT, web,   media_macos.rs,                       ▼            ▼          NDI, OMT, VCam)
  files)      media_linux.rs)                    scopes     Replay engine
 audio ───► audio.rs / dsp.rs / mixer.rs ──────────┬────────────┘
                                                   └──► caption/ (16 kHz tap → Browser / Whisper / Deepgram → 16:9 & 9:16 overlays, SRT/VTT)
 titles & data ──► gt/ (json.rs, editor.rs) + livedata.rs / timing.rs ──► overlays
 theme & icons ──► ui/theme.rs + ui/gradients.rs + ui/icons.rs + ui/widgets.rs ──► desk.rs / ui/
 keys, MIDI, scripts, browser ──► automation.rs / midi.rs ──► desk.rs
```

## Principles

- **The UI thread only draws and sends commands.** Capture, decoding, encoding, speech recognition and network work run on
  their own threads with bounded queues, and every feature must shut down and restart cleanly.
- **Timestamps are the contract.** Video, audio and Replay angles keep their timestamp relationships
  from capture to file. A late or dropped frame is repeated or skipped by timestamp, never by counting.
- **GPU paths always have a fallback.** Report hardware acceleration only after the encoder or decoder
  has actually initialized, and test both the accelerated path and the fallback.
- **Old files keep opening.** Presets and stable input references gain new fields with defaults.

## Platform split

| Concern | Windows | Linux | macOS |
| --- | --- | --- | --- |
| Media backend | `media.rs` (Media Foundation, D3D11) | `media_linux.rs` (FFmpeg / V4L2) | `media_macos.rs` (FFmpeg) |
| DeckLink | `decklink.rs` | `decklink_linux.rs` | `decklink_macos.rs`, `decklink_keyer_macos.rs` |
| Virtual Camera | `vcam.rs` + `vcam-win/` (DirectShow DLL) | none | none (use NDI Output) |
| GPU interop | `dx_interop.rs` | none | none |
| Shared frame types | `media_common.rs` | `media_common.rs` | `media_common.rs` |

## Where tests live

Unit tests sit beside the code in `#[cfg(test)]` modules. Tests that need FFmpeg, devices or
fixtures are `#[ignore]`d with a reason. `selftest.rs` implements `--report` and `--selftest`. See
[Testing](TESTING.md).
