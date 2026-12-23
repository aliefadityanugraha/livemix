# LiveMix Virtual Camera (Windows)

Lightweight DirectShow video capture filter (`LiveMix Virtual Camera`) that reads NV12 frames
from Windows Named Shared Memory (`Local\LiveMixVirtualCamV1`) published by LiveMix.

- **Format:** NV12 (2-slot ring buffer with seqlock, default pin `1920×1080`, automatic scaling in the DLL).
- **Consumers:** Zoom, Google Meet, Microsoft Teams, Discord, OBS, and any DirectShow-compatible app.
- **macOS:** Use **NDI Output** with **NDI Virtual Input** (native CoreMediaIO extensions require an Apple Developer ID certificate).

## Files

| File | Purpose |
| --- | --- |
| `livemix_vcam.h` | Shared-memory header layout (must match `app/src/vcam.rs`). |
| `livemix_vcam.cpp` | DirectShow filter implementation, seqlock reader, and NV12 scaler. |
| `livemix_vcam.def` | DLL exports (`DllRegisterServer`, `DllUnregisterServer`, etc.). |
| `build.ps1` | Compiles `build\livemix_vcam.dll` and copies it to `app\target\release\`. |

## Build

Requires **Visual Studio 2022 Build Tools** with **Desktop development with C++**. From the repository root in PowerShell:

```powershell
.\vcam-win\build.ps1
```

To build and register in one step (PowerShell as **Administrator**):

```powershell
.\vcam-win\build.ps1 -Register
```

## Register / Unregister

In LiveMix, open **Settings → External Output → Virtual Cam** and click **Register Virtual Camera** (or **Unregister Virtual Camera**) — Windows will show an Admin (UAC) prompt automatically when `livemix_vcam.dll` is next to `livemix.exe`.

Manual alternative (PowerShell as **Administrator**):

```powershell
# Register
regsvr32 .\app\target\release\livemix_vcam.dll

# Unregister
regsvr32 /u .\app\target\release\livemix_vcam.dll
```

## Use in LiveMix

1. Open **Settings → External Output → Virtual Cam**.
2. Turn **Active** on and pick the source (`Output`, `Preview`, `MultiView`, etc.).
3. Toggle the main **External** button on the bottom bar to start sending frames.
4. Select **LiveMix Virtual Camera** in your meeting or streaming app.

## Troubleshooting

- **`regsvr32` error `0x80070005` (Access Denied):** Re-run PowerShell as **Administrator**.
- **`Copy-Item` cannot overwrite `livemix_vcam.dll`:** Close LiveMix and any app holding the camera (including background browser capture processes such as Chrome/Edge `video_capture`).
- **Blank picture in receiver app:** Confirm the **External** button is active and **Virtual Cam → Active** is enabled in **Settings → External Output**.
