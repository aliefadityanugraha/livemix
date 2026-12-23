# Stress test & real-time CPU/RAM/Handle monitor for LiveMix (Windows)
# Usage:
#   powershell -ExecutionPolicy Bypass -File scripts\stress-test.ps1 -DurationSeconds 60
#   powershell -ExecutionPolicy Bypass -File scripts\stress-test.ps1 -DurationSeconds 30 -SyntheticLoad

param(
    [int]$DurationSeconds = 60,
    [int]$IntervalMs = 1000,
    [switch]$SyntheticLoad,
    [string]$WebUrl = "http://127.0.0.1:8088/state",
    [string]$CsvOut = ""
)

$ErrorActionPreference = "Stop"
$env:PATH = "$env:USERPROFILE\.cargo\bin;" + $env:PATH

$repoRoot = Split-Path -Parent $PSScriptRoot
$appDir = Join-Path $repoRoot "app"
$exePath = Join-Path $appDir "target\release\livemix.exe"

if (-not (Test-Path $exePath)) {
    Write-Host "Release binary not found. Building..." -ForegroundColor Yellow
    Push-Location $appDir
    cargo build --locked --release
    if ($LASTEXITCODE -ne 0) { Pop-Location; exit $LASTEXITCODE }
    Pop-Location
}

$startedByScript = $false
$proc = Get-Process -Name "livemix" -ErrorAction SilentlyContinue | Select-Object -First 1
if (-not $proc -and -not $SyntheticLoad) {
    Write-Host "Starting livemix.exe for live stress monitoring..." -ForegroundColor Cyan
    $proc = Start-Process -FilePath $exePath -WorkingDirectory $appDir -PassThru
    $startedByScript = $true
    Start-Sleep -Seconds 2
}

$stressJob = $null
if ($SyntheticLoad) {
    Write-Host "Launching synthetic multi-threaded encode/replay stress load..." -ForegroundColor Yellow
    $stressJob = Start-Job -ScriptBlock {
        param($dir, $cargoBin)
        $env:PATH = "$cargoBin;" + $env:PATH
        Set-Location $dir
        while ($true) {
            cargo test --locked --release media:: -- --test-threads=4 | Out-Null
        }
    } -ArgumentList $appDir, "$env:USERPROFILE\.cargo\bin"
}

$cpuCounter = $null
try {
    $cpuCounter = [System.Diagnostics.PerformanceCounter]::new('Processor', '% Processor Time', '_Total')
    # First read initializes the baseline (always returns 0).
    $null = $cpuCounter.NextValue()
} catch {
    $cpuCounter = $null
}

$cores = [Environment]::ProcessorCount
$samples = New-Object System.Collections.Generic.List[object]
$startTime = Get-Date
$prevTime = $startTime
$prevCpu = if ($proc -and -not $proc.HasExited) { $proc.TotalProcessorTime.TotalMilliseconds } else { 0.0 }

Write-Host ""
Write-Host ("Monitoring for {0}s ({1} logical CPU cores)..." -f $DurationSeconds, $cores) -ForegroundColor Green
Write-Host ("{0,-8} {1,9} {2,10} {3,9} {4,9} {5,8} {6,8} {7,10}" -f "Time", "LiveMix%", "TotalCPU%", "WS(MB)", "Priv(MB)", "Handles", "Threads", "Render(ms)")
Write-Host ("-" * 78)

try {
    $endAt = $startTime.AddSeconds($DurationSeconds)
    while ((Get-Date) -lt $endAt) {
        Start-Sleep -Milliseconds $IntervalMs
        $now = Get-Date
        $elapsedSec = [math]::Round(($now - $startTime).TotalSeconds, 1)
        $dtMs = ($now - $prevTime).TotalMilliseconds
        $prevTime = $now

        $lmCpu = 0.0
        $wsMb = 0.0
        $privMb = 0.0
        $handles = 0
        $threads = 0

        if ($SyntheticLoad) {
            $procs = Get-Process -Name "livemix*" -ErrorAction SilentlyContinue
            if ($procs) {
                $wsMb = [math]::Round(($procs | Measure-Object WorkingSet64 -Sum).Sum / 1MB, 1)
                $privMb = [math]::Round(($procs | Measure-Object PrivateMemorySize64 -Sum).Sum / 1MB, 1)
                $handles = ($procs | Measure-Object HandleCount -Sum).Sum
                $threads = ($procs | ForEach-Object { $_.Threads.Count } | Measure-Object -Sum).Sum
            }
        } elseif ($proc) {
            $proc.Refresh()
            if (-not $proc.HasExited) {
                $curCpu = $proc.TotalProcessorTime.TotalMilliseconds
                $dCpu = [math]::Max(0.0, $curCpu - $prevCpu)
                $prevCpu = $curCpu
                if ($dtMs -gt 0) {
                    $lmCpu = [math]::Round(($dCpu / ($dtMs * $cores)) * 100.0, 1)
                }
                $wsMb = [math]::Round($proc.WorkingSet64 / 1MB, 1)
                $privMb = [math]::Round($proc.PrivateMemorySize64 / 1MB, 1)
                $handles = $proc.HandleCount
                $threads = $proc.Threads.Count
            }
        }

        $totalCpu = 0.0
        if ($cpuCounter) {
            try {
                $totalCpu = [math]::Round($cpuCounter.NextValue(), 1)
            } catch {
                $totalCpu = 0.0
            }
        }
        if ($SyntheticLoad -and $lmCpu -eq 0.0) { $lmCpu = $totalCpu }

        $renderMs = "-"
        try {
            $web = Invoke-RestMethod -Uri $WebUrl -TimeoutSec 1 -ErrorAction Stop
            if ($null -ne $web.stats.render_ms) { $renderMs = "$($web.stats.render_ms)" }
        } catch { }

        $row = [PSCustomObject]@{
            ElapsedSec = $elapsedSec
            LiveMixCpu = $lmCpu
            TotalCpu   = $totalCpu
            WsMB       = $wsMb
            PrivMB     = $privMb
            Handles    = $handles
            Threads    = $threads
            RenderMs   = $renderMs
        }
        $samples.Add($row)
        Write-Host ("{0,-8} {1,8}% {2,9}% {3,9} {4,9} {5,8} {6,8} {7,10}" -f ("+" + $elapsedSec + "s"), $lmCpu, $totalCpu, $wsMb, $privMb, $handles, $threads, $renderMs)
    }
} finally {
    if ($cpuCounter) {
        $cpuCounter.Dispose()
    }
    if ($stressJob) {
        Stop-Job $stressJob -ErrorAction SilentlyContinue
        Remove-Job $stressJob -Force -ErrorAction SilentlyContinue
    }
    if ($startedByScript -and $proc -and -not $proc.HasExited) {
        $proc.CloseMainWindow() | Out-Null
        if (-not $proc.WaitForExit(1500)) {
            Stop-Process -Id $proc.Id -Force -ErrorAction SilentlyContinue
        }
    }
}

if ($samples.Count -gt 0) {
    $lmAvg = [math]::Round(($samples | Measure-Object LiveMixCpu -Average).Average, 1)
    $lmMax = [math]::Round(($samples | Measure-Object LiveMixCpu -Maximum).Maximum, 1)
    $totAvg = [math]::Round(($samples | Measure-Object TotalCpu -Average).Average, 1)
    $totMax = [math]::Round(($samples | Measure-Object TotalCpu -Maximum).Maximum, 1)
    $wsMax = [math]::Round(($samples | Measure-Object WsMB -Maximum).Maximum, 1)
    $privMin = [math]::Round(($samples | Measure-Object PrivMB -Minimum).Minimum, 1)
    $privMax = [math]::Round(($samples | Measure-Object PrivMB -Maximum).Maximum, 1)
    $handlesMin = ($samples | Measure-Object Handles -Minimum).Minimum
    $handlesMax = ($samples | Measure-Object Handles -Maximum).Maximum

    Write-Host ""
    Write-Host "=== Stress Test Summary ===" -ForegroundColor Cyan
    Write-Host ("Samples     : {0} over {1}s" -f $samples.Count, $samples[-1].ElapsedSec)
    Write-Host "LiveMix CPU : avg $lmAvg% | peak $lmMax%"
    Write-Host "Total CPU   : avg $totAvg% | peak $totMax%"
    Write-Host "Peak WS RAM : $wsMax MB"
    Write-Host "Private RAM : min $privMin MB | peak $privMax MB"
    Write-Host "Handles     : min $handlesMin | peak $handlesMax"

    if ($CsvOut -ne "") {
        $samples | Export-Csv -NoTypeInformation -Path $CsvOut -Encoding UTF8
        Write-Host "Saved CSV   : $CsvOut" -ForegroundColor Green
    }
}
