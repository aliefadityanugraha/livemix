param(
    [switch]$Register
)
$ErrorActionPreference = "Stop"

$vswhere = "${env:ProgramFiles(x86)}\Microsoft Visual Studio\Installer\vswhere.exe"
if (-not (Test-Path $vswhere)) {
    throw "vswhere.exe not found. Install Visual Studio 2022 Build Tools with C++ workload."
}
$vsPath = & $vswhere -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath
if (-not $vsPath) {
    throw "MSVC C++ Build Tools not found."
}
$vcvars = Join-Path $vsPath "VC\Auxiliary\Build\vcvars64.bat"
$root = Split-Path -Parent $MyInvocation.MyCommand.Path
$outDir = Join-Path $root "build"
New-Item -ItemType Directory -Force -Path $outDir | Out-Null

$cmd = "`"$vcvars`" && cl /nologo /O2 /LD /std:c++17 /EHsc `"$root\livemix_vcam.cpp`" /Fo:`"$outDir\livemix_vcam.obj`" /Fe:`"$outDir\livemix_vcam.dll`" /link /DEF:`"$root\livemix_vcam.def`" user32.lib ole32.lib oleaut32.lib advapi32.lib strmiids.lib uuid.lib"
cmd /c $cmd
if ($LASTEXITCODE -ne 0) {
    throw "Failed to compile livemix_vcam.dll (exit $LASTEXITCODE)"
}

$dll = Join-Path $outDir "livemix_vcam.dll"
$releaseDir = Join-Path (Split-Path -Parent $root) "app\target\release"
if (Test-Path $releaseDir) {
    Copy-Item -Force $dll (Join-Path $releaseDir "livemix_vcam.dll")
    Write-Host "Copied to $releaseDir\livemix_vcam.dll"
} else {
    Write-Host "Built $dll"
}

if ($Register) {
    $target = if (Test-Path (Join-Path $releaseDir "livemix_vcam.dll")) { Join-Path $releaseDir "livemix_vcam.dll" } else { $dll }
    regsvr32 /s $target
    if ($LASTEXITCODE -ne 0) {
        throw "regsvr32 failed. Run PowerShell as Administrator to register."
    }
    Write-Host "Registered LiveMix Virtual Camera."
}
