# Package LiveMix for Windows x64 distribution (with optional OMT runtime DLLs).
param(
    [string]$OutDir = "dist\LiveMix-Windows-x64",
    [switch]$SkipBuild
)

$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
Push-Location $root

try {
    if (-not $SkipBuild) {
        cargo build --locked --release --manifest-path app\Cargo.toml
        if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
    }

    $releaseDir = Join-Path $root "app\target\release"
    $exe = Join-Path $releaseDir "livemix.exe"
    if (-not (Test-Path $exe)) {
        throw "Could not find $exe. Build with cargo build --locked --release first."
    }

    $stage = if ([System.IO.Path]::IsPathRooted($OutDir)) { $OutDir } else { Join-Path $root $OutDir }
    if (Test-Path $stage) { Remove-Item -Recurse -Force $stage }
    New-Item -ItemType Directory -Force -Path $stage | Out-Null

    Copy-Item $exe -Destination (Join-Path $stage "livemix.exe")
    Copy-Item (Join-Path $root "README.md") -Destination (Join-Path $stage "README.md")
    Copy-Item (Join-Path $root "CHANGELOG.md") -Destination (Join-Path $stage "CHANGELOG.md")
    Copy-Item (Join-Path $root "docs\THIRD-PARTY-MIT.txt") -Destination (Join-Path $stage "THIRD-PARTY-MIT.txt")
    Copy-Item (Join-Path $root "docs\NDI-LICENSE.txt") -Destination (Join-Path $stage "NDI-LICENSE.txt")

    $ndiFound = $false
    $ndiDirs = @(
        $env:LIVEMIX_NDI_DIR,
        $releaseDir,
        $env:NDI_RUNTIME_DIR_V6,
        $env:NDI_RUNTIME_DIR_V5,
        (Join-Path $env:LOCALAPPDATA "LiveMix\dependencies\ndi"),
        $(if ($env:ProgramFiles) { Join-Path $env:ProgramFiles "NDI\NDI 6 Runtime\v6" }),
        $(if ($env:ProgramFiles) { Join-Path $env:ProgramFiles "NDI\NDI 6 Runtime" }),
        $(if ($env:ProgramFiles) { Join-Path $env:ProgramFiles "NDI\NDI 6 Tools\Runtime" }),
        $(if ($env:ProgramFiles) { Join-Path $env:ProgramFiles "NDI\NDI 5 Runtime\v5" }),
        $(if ($env:ProgramFiles) { Join-Path $env:ProgramFiles "NDI\NDI 5 Runtime" }),
        $(if ($env:ProgramFiles) { Join-Path $env:ProgramFiles "NDI\NDI 5 Tools\Runtime" })
    ) | Where-Object { $_ -and (Test-Path $_) }

    foreach ($dir in $ndiDirs) {
        $ndiDll = Join-Path $dir "Processing.NDI.Lib.x64.dll"
        if (Test-Path $ndiDll) {
            Copy-Item $ndiDll -Destination (Join-Path $stage "Processing.NDI.Lib.x64.dll")
            $ndiFound = $true
            break
        }
    }

    $vcamFound = $false
    $vcamCandidates = @(
        (Join-Path $releaseDir "livemix_vcam.dll"),
        (Join-Path $root "vcam-win\build\livemix_vcam.dll")
    )
    foreach ($vc in $vcamCandidates) {
        if (Test-Path $vc) {
            Copy-Item $vc -Destination (Join-Path $stage "livemix_vcam.dll")
            $vcamFound = $true
            break
        }
    }

    $ffFound = $false
    $ffDirs = @(
        $(if ($env:LIVEMIX_FFMPEG) { Split-Path -Parent $env:LIVEMIX_FFMPEG }),
        $releaseDir,
        (Join-Path $env:LOCALAPPDATA "LiveMix\dependencies\ffmpeg")
    ) | Where-Object { $_ -and (Test-Path $_) }

    foreach ($dir in $ffDirs) {
        $ffmpeg = Join-Path $dir "ffmpeg.exe"
        $ffprobe = Join-Path $dir "ffprobe.exe"
        if (Test-Path $ffmpeg) {
            Copy-Item $ffmpeg -Destination (Join-Path $stage "ffmpeg.exe")
            if (Test-Path $ffprobe) {
                Copy-Item $ffprobe -Destination (Join-Path $stage "ffprobe.exe")
            }
            $ffFound = $true
            break
        }
    }

    $omtFound = $false
    $omtDirs = @(
        $env:LIVEMIX_OMT_DIR,
        $releaseDir,
        (Join-Path $env:LOCALAPPDATA "LiveMix\dependencies\omt\Libraries\Winx64")
    ) | Where-Object { $_ -and (Test-Path $_) }

    foreach ($dir in $omtDirs) {
        $libomt = Join-Path $dir "libomt.dll"
        $libvmx = Join-Path $dir "libvmx.dll"
        if ((Test-Path $libomt) -and (Test-Path $libvmx)) {
            Copy-Item $libomt -Destination (Join-Path $stage "libomt.dll")
            Copy-Item $libvmx -Destination (Join-Path $stage "libvmx.dll")
            $omtFound = $true
            break
        }
    }

    $zip = "$stage.zip"
    if (Test-Path $zip) { Remove-Item -Force $zip }
    Compress-Archive -Path "$stage\*" -DestinationPath $zip -CompressionLevel Optimal

    Write-Host "Packaged folder : $stage"
    Write-Host "Packaged archive: $zip ($([math]::Round((Get-Item $zip).Length / 1MB, 2)) MB)"
    Write-Host "FFmpeg bundled  : $ffFound"
    Write-Host "VCam DLL bundled: $vcamFound"
    Write-Host "OMT DLLs bundled: $omtFound"
    Write-Host "NDI DLL bundled : $ndiFound"
    Get-ChildItem $stage | Select-Object Name, Length | Format-Table -AutoSize
}
finally {
    Pop-Location
}
