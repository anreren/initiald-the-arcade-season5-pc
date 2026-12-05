param(
    [string]$LauncherDir = "E:\InitialDLauncher",
    [string]$RuntimeWin64 = "$env:LOCALAPPDATA\rea-initiald\wal\run\alls\initial-d-the-arcade-season-5\App\DAC\WindowsNoEditor\GameProject\Binaries\Win64"
)

$ErrorActionPreference = "Stop"
$RepoRoot = Split-Path -Parent $PSScriptRoot

if (-not (Test-Path $RuntimeWin64)) {
    throw "Runtime Win64 directory not found at: $RuntimeWin64. Launch Season 5 once via InitialDLauncher first."
}

Write-Host "[1/5] Building IDACS5 PC (dxgi.dll) in release mode..." -ForegroundColor Cyan
Push-Location $RepoRoot
try {
    cargo build --release --lib
    if ($LASTEXITCODE -ne 0) { throw "cargo build --release --lib failed." }
    Write-Host "[2/5] Building IDACS5 PC Launcher (idacs5-launcher.exe) in release mode..." -ForegroundColor Cyan
    cargo build --release --bin idacs5-launcher --features launcher
    if ($LASTEXITCODE -ne 0) { throw "cargo build --release --bin idacs5-launcher failed." }
} finally {
    Pop-Location
}

$BuiltDll = Join-Path $RepoRoot "target\release\dxgi.dll"
$TargetDll = Join-Path $RuntimeWin64 "dxgi.dll"
$BuiltLauncher = Join-Path $RepoRoot "target\release\idacs5-launcher.exe"
$TargetLauncher = Join-Path $RepoRoot "idacs5-launcher.exe"

Write-Host "[3/5] Installing dxgi.dll -> $TargetDll..." -ForegroundColor Cyan
Copy-Item -Path $BuiltDll -Destination $TargetDll -Force
Copy-Item -Path $BuiltLauncher -Destination $TargetLauncher -Force

Write-Host "[4/5] Verifying default port-80 URL in launcher systemprofile..." -ForegroundColor Cyan
$YamlPath = Join-Path $LauncherDir "components\wal\systemprofiles\alls\initial-d-the-arcade-season-5.yaml"
if (Test-Path $YamlPath) {
    $content = Get-Content -Path $YamlPath -Raw
    $updated = $content -replace '(?m)^\s*WAL_ALLS_TITLE_URI:\s*http://127\.0\.0\.1:18310/310/\r?\n', ''
    $updated = $updated -replace 'WAL_ALLS_TITLE_HOST:\s*http://127\.0\.0\.1:18310/310/', 'WAL_ALLS_TITLE_HOST: http://192.168.158.254/310/'
    if ($updated -ne $content) {
        Set-Content -Path $YamlPath -Value $updated -NoNewline
        Write-Host "  Restored: $YamlPath (routing handled in-memory via WS2_32 IAT hook)" -ForegroundColor Green
    } else {
        Write-Host "  Default profile OK: $YamlPath" -ForegroundColor Green
    }
} else {
    Write-Host "  Warning: YAML not found at $YamlPath" -ForegroundColor Yellow
}

Write-Host "[5/5] Building collab restoration pak & extracting event art..." -ForegroundColor Cyan
$PakScript = Join-Path $PSScriptRoot "build-collab-pak.py"
if (Test-Path $PakScript) {
    python $PakScript
    if ($LASTEXITCODE -ne 0) { Write-Host "  Warning: failed to generate _99_P.pak (close the game if it is running)." -ForegroundColor Yellow }
}
$ArtScript = Join-Path $PSScriptRoot "extract-event-art.py"
if (Test-Path $ArtScript) {
    python $ArtScript
}

Write-Host ""
Write-Host "IDACS5 PC installed successfully!" -ForegroundColor Green
Write-Host "  - Native IndRun.dll patches active (Issue #23 + SteerBrake=0%)"
Write-Host "  - Infinite menu countdown timer active"
Write-Host "  - Embedded offline & matchmaking server on 127.0.0.1:18310 (transparent WS2_32 hook)"
Write-Host "  - Collab Expansion & Story modes restored via GameProject-WindowsNoEditor_99_P.pak"
Write-Host "  - Native Launcher ready: $TargetLauncher"
Write-Host "  - Server config: $env:LOCALAPPDATA\rea-initiald\idac-server.toml"
