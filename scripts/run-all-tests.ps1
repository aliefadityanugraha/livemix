# Unified automated test runner for LiveMix (Windows)
# Runs unit/integration tests across all modules, builds the release binary,
# and executes the built-in `--selftest` hardware/backend diagnostic.

param(
    [switch]$IncludeIgnored,
    [int]$TestThreads = 1
)

$ErrorActionPreference = "Stop"
$env:PATH = "$env:USERPROFILE\.cargo\bin;" + $env:PATH

$repoRoot = Split-Path -Parent $PSScriptRoot
$appDir = Join-Path $repoRoot "app"
Push-Location $appDir

try {
    Write-Host "=== 1/3 Running Rust unit & integration tests (threads=$TestThreads) ===" -ForegroundColor Cyan
    cargo test --locked --release -- --skip desktop_capture_delivers_frames --skip first_camera_delivers_frames --test-threads=$TestThreads
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

    if ($IncludeIgnored) {
        Write-Host "=== Running ignored hardware/FFmpeg/network tests ===" -ForegroundColor Yellow
        cargo test --locked --release -- --ignored --test-threads=1
        if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
    }

    Write-Host "=== 2/3 Building release binary ===" -ForegroundColor Cyan
    cargo build --locked --release
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

    Write-Host "=== 3/3 Running livemix --selftest ===" -ForegroundColor Cyan
    & (Join-Path $appDir "target\release\livemix.exe") --selftest
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

    Write-Host "ALL AUTOMATED TESTS PASSED." -ForegroundColor Green
} finally {
    Pop-Location
}
