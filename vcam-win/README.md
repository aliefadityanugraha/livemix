# LiveMix Virtual Camera (Windows DirectShow DLL)

Lightweight DirectShow video capture filter (`LiveMix Virtual Camera`) that reads NV12 frames
from Windows Named Shared Memory (`Local\LiveMixVirtualCamV1`) written by LiveMix.

On **macOS**, use **NDI Output** with **NDI Virtual Input** (native CoreMediaIO extension requires
an Apple Developer ID certificate).

## Build

From the repository root in PowerShell (requires Visual Studio 2022 Build Tools with C++):

```powershell
.\vcam-win\build.ps1
```

## Register (Run PowerShell as Administrator, once)

```powershell
regsvr32 .\app\target\release\livemix_vcam.dll
```

After registration, **LiveMix Virtual Camera** appears in Zoom, Google Meet, Microsoft Teams,
Discord, and OBS. Enable it inside LiveMix under **Settings → Outputs → Virtual Camera**.

## Unregister

```powershell
regsvr32 /u .\app\target\release\livemix_vcam.dll
```
