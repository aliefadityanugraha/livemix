# Setup and dependencies

## Windows

Install stable Rust and the Visual Studio Build Tools with **Desktop development with C++** and a Windows SDK. The CI build uses the MSVC toolchain. From the repository root:

```powershell
cd app
cargo run --locked --release
```

The executable is `app/target/release/livemix.exe`. Windows uses Media Foundation for supported camera, video decode and recording paths, CPAL for system audio, and WinMM for MIDI input and feedback. Install current drivers for your hardware. Windows editions with optional media components may require those components for Media Foundation codecs.

## Linux

On Ubuntu 24.04 or compatible Debian-based distributions, install the build and runtime dependencies matching `.github/workflows/release.yml`:

```sh
sudo apt-get update
sudo apt-get install -y --no-install-recommends \
  build-essential pkg-config libasound2-dev libx11-dev libxcb-render0-dev \
  libxcb-shape0-dev libxcb-xfixes0-dev libxkbcommon-dev libgl1-mesa-dev \
  libgtk-3-dev ffmpeg zenity curl
cd app
cargo run --locked --release
```

Linux builds use FFmpeg/V4L2 via `media_linux.rs` and DeckLink bindings in `decklink_linux.rs`.

## macOS

Use Apple Silicon and macOS 12 or newer. Install stable Rust, Xcode Command Line Tools, and FFmpeg with its companion FFprobe. The Mac backend uses AVFoundation through FFmpeg for camera and screen capture, and can use VideoToolbox for recording. Allow camera, microphone and screen-recording access as needed. MIDI input and feedback use CoreMIDI.

```sh
cd app
cargo run --locked --release
```

Successful CI runs offer development artifacts, and tagged releases (`v*`) publish Windows x64 (`LiveMix-Setup-Windows-x64-<version>.exe` and `LiveMix-Windows-x64.zip`, bundling FFmpeg, `livemix_vcam.dll`, `whisper-cli.exe` and Title templates) and Linux x64 (`LiveMix-Linux-x64.tar.gz`, bundling `whisper-cli` and Title templates) plus `SHA256SUMS.txt` via `.github/workflows/release.yml`. The macOS CI job in `release.yml` is currently paused; to build the macOS bundle locally on Apple Silicon:

```sh
./scripts/package-macos.sh
```

The bundle is ad-hoc signed for Apple Silicon execution. On first launch from Gatekeeper, right-click `LiveMix.app` and choose **Open** (or run `xattr -cr /Applications/LiveMix.app`). Developer ID signing and notarization are open work. [Workflow runs](https://github.com/aliefadityanugraha/livemix/actions/workflows/rust.yml)

## Install only what you use

| Feature | Extra dependency |
| --- | --- |
| Embedded audio from video files on Windows, Mac media processing, RTMP/RTMPS and SRT | Install FFmpeg or point `LIVEMIX_FFMPEG` to the executable. For Mac playback metadata, keep `ffprobe` beside the selected `ffmpeg` executable. If LiveMix finds FFmpeg through PATH, make both commands available there. Verify that `ffmpeg -protocols` lists SRT for SRT use. |
| Audio-only file inputs | Install FFmpeg and FFprobe. Set `LIVEMIX_FFPROBE` if FFprobe is installed in a separate location. |
| Recording and file decoders | FFmpeg and FFprobe are required for the FFmpeg decoder path and extended recording formats. The recording profiles use the encoders provided by the installed FFmpeg build. Windows MP4 and WMV9 use Media Foundation. |
| Replay playback and export | Install FFmpeg with the `libx264` encoder. Optional active MP4 playback also needs FFprobe and an FFmpeg H.264 or HEVC encoder. Replay uses the platform recorder when that option is off. Playback and export prepare an MP4 from the selected time range and angle. |
| FFmpeg hardware streaming | Use a build with the encoder you need and a compatible driver. Windows tries NVENC, AMF and Quick Sync where available. Mac can use VideoToolbox. LiveMix checks whether the encoder can actually initialize. |
| NDI | **Not bundled** in LiveMix releases. To use NDI input/output, [Download NDI Tools / Runtime](https://ndi.video/tools/) (free from Vizrt NDI AB) and restart LiveMix. Windows also checks `NDI_RUNTIME_DIR_V6` and `NDI_RUNTIME_DIR_V5`. Mac can use `LIVEMIX_NDI_DIR` for the directory containing `libndi.dylib`. |
| NDI direct recording | Install NDI 6 Tools on Windows or install the NDI Record SDK utility and set `LIVEMIX_NDI_RECORD` to its absolute executable path. MultiCorder uses the utility to finalize MOV files. |
| Sony camera control | Install the [Sony Camera Remote SDK](https://support.d-imaging.sony.co.jp/app/sdk/en/) separately and build/run [CameraWebApp](https://crsdk.github.io/alpha-sdk-api/web-api/server/). LiveMix connects on loopback port 8080 by default. Set `LIVEMIX_SONY_BRIDGE_PORT` for a different local port. SRT reception needs FFmpeg with libsrt and works independently of CameraWebApp. |
| OMT | Supply matching native `libomt.dll` and `libvmx.dll` on Windows, or `libomt.dylib` and `libvmx.dylib` on macOS. Place both beside the executable or set `LIVEMIX_OMT_DIR` to their directory. [OMT releases](https://github.com/openmediatransport/libomtnet/releases) |
| DeckLink | Install Blackmagic Desktop Video. Windows uses its installed interfaces. On Mac, set `LIVEMIX_DECKLINK_FFMPEG` to a DeckLink-enabled FFmpeg build for discovery, modes and ordinary capture/playback. Graphics Only uses the installed DeckLink framework directly for playback. Configure connectors in Desktop Video Setup. [Blackmagic keying documentation](https://sdk-doc.blackmagicdesign.com/decklink-sdk/HighLevel/keying.html) |
| Virtual Camera (Windows) | Build and register `livemix_vcam.dll` from [vcam-win](../vcam-win/README.md) (requires Visual Studio 2022 C++ Build Tools and Admin `regsvr32`). Enable under **Settings → External Output → Virtual Cam**. On macOS, use NDI Output with NDI Virtual Input. |
| Live Caption | **Browser Web Speech** uses installed Chrome or Edge (no API key). **Offline Local Whisper AI** uses `whisper-cli` (bundled in Windows/Linux releases) plus optional downloaded GGML models stored persistently under `%LOCALAPPDATA%\LiveMix\models` (or the per-user LiveMix data folder). **Deepgram Cloud** requires a user-supplied Deepgram API key (`wss://`). |
| PTZ | A VISCA-over-IP camera reachable by UDP, normally on port 52381. |


FFmpeg lookup prefers `LIVEMIX_FFMPEG`, then an executable beside LiveMix, then the per-user dependency directory, standard Homebrew paths on Mac, and the system path. The per-user directories include `%LOCALAPPDATA%\LiveMix\dependencies\ffmpeg` on Windows and `~/Library/Application Support/LiveMix/bin` on Mac.

```powershell
$env:LIVEMIX_FFMPEG = 'C:\Tools\ffmpeg\bin\ffmpeg.exe'
.\app\target\release\livemix.exe
```

```sh
LIVEMIX_DECKLINK_FFMPEG=/path/to/decklink-ffmpeg /Applications/LiveMix.app/Contents/MacOS/livemix
```

## Hybrid GPUs on Windows

Set the executable's graphics preference in Windows if you want OpenGL on the dedicated GPU. In **Settings → Performance**, choose **Automatic** to let LiveMix match the OpenGL renderer to a DXGI adapter when it can identify it. An explicit D3D11 choice applies on restart. The GPU texture path requires matching adapters and driver support for OpenGL/D3D11 interoperability. Check **D3D11 input** in recording diagnostics and compare the Program readback counter before and during a recording. See the [roadmap](ROADMAP.md) for the tested scope.

## Web Browser inputs

Install Chrome or Edge in a standard installation location. On macOS, Chromium in the Applications folder also works. LiveMix opens a separate headless browser profile for its page inputs. You can use Web Browser inputs without signing into the browser.

## Presentation inputs

Windows uses installed Microsoft PowerPoint when it can open the deck. The fallback uses LibreOffice Impress and Poppler's `pdftoppm`, with `pdftoppm` available on `PATH`. On macOS, install LibreOffice and Poppler. LiveMix detects the standard LibreOffice app location or `soffice` on `PATH`. Decks are converted on a worker, and presets keep the original presentation path.

## Streaming integration test

Install FFmpeg with H.264, AAC, RTMP and libsrt support. Download a [MediaMTX binary](https://github.com/bluenviron/mediamtx/releases) for your OS. From the repository root, run this in PowerShell:

```powershell
./scripts/test-streaming.ps1 -MediaMTX /path/to/mediamtx
```

The script starts a loopback-only server on TCP 21935 and UDP 28890 by default. The test sends synthetic flashes and stereo tones through one encoder to two RTMP destinations and through another encoder to one SRT destination. It checks the picture, both audio channels and flash-to-tone alignment at the receivers. This exercises the network output chain. Use a rehearsal with a camera and microphone to measure capture latency and long-run drift.
