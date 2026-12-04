param(
    [string]$LauncherDir = "E:\InitialDLauncher",
    [string]$RuntimeWin64 = "$env:LOCALAPPDATA\rea-initiald\wal\run\alls\initial-d-the-arcade-season-5\App\DAC\WindowsNoEditor\GameProject\Binaries\Win64"
)

$ErrorActionPreference = "Stop"
$RepoRoot = Split-Path -Parent $PSScriptRoot

if (-not (Test-Path $RuntimeWin64)) {
    throw "Pasta Win64 do runtime nao encontrada em: $RuntimeWin64. Abra o Season 5 uma vez pelo launcher primeiro."
}

Write-Host "[1/3] Compilando IDACS5 PC (dxgi.dll) em release..." -ForegroundColor Cyan
Push-Location $RepoRoot
try {
    cargo build --release
    if ($LASTEXITCODE -ne 0) { throw "cargo build --release falhou." }
} finally {
    Pop-Location
}

$BuiltDll = Join-Path $RepoRoot "target\release\dxgi.dll"
$TargetDll = Join-Path $RuntimeWin64 "dxgi.dll"

Write-Host "[2/3] Instalando dxgi.dll em $TargetDll..." -ForegroundColor Cyan
Copy-Item -Path $BuiltDll -Destination $TargetDll -Force

Write-Host "[3/4] Garantindo URL padrao (porta 80) no perfil do launcher..." -ForegroundColor Cyan
$YamlPath = Join-Path $LauncherDir "components\wal\systemprofiles\alls\initial-d-the-arcade-season-5.yaml"
if (Test-Path $YamlPath) {
    $content = Get-Content -Path $YamlPath -Raw
    $updated = $content -replace '(?m)^\s*WAL_ALLS_TITLE_URI:\s*http://127\.0\.0\.1:18310/310/\r?\n', ''
    $updated = $updated -replace 'WAL_ALLS_TITLE_HOST:\s*http://127\.0\.0\.1:18310/310/', 'WAL_ALLS_TITLE_HOST: http://192.168.158.254/310/'
    if ($updated -ne $content) {
        Set-Content -Path $YamlPath -Value $updated -NoNewline
        Write-Host "  Restaurado: $YamlPath (roteamento feito em memoria via WS2_32 IAT hook)" -ForegroundColor Green
    } else {
        Write-Host "  Perfil padrao OK: $YamlPath" -ForegroundColor Green
    }
} else {
    Write-Host "  Aviso: YAML nao encontrado em $YamlPath" -ForegroundColor Yellow
}

Write-Host "[4/4] Gerando patch de collabs (GameProject-WindowsNoEditor_99_P.pak)..." -ForegroundColor Cyan
$PakScript = Join-Path $PSScriptRoot "build-collab-pak.py"
if (Test-Path $PakScript) {
    python $PakScript
    if ($LASTEXITCODE -ne 0) { Write-Host "  Aviso: falha ao gerar _99_P.pak (feche o jogo se estiver aberto)." -ForegroundColor Yellow }
}

Write-Host ""
Write-Host "IDACS5 PC (Fases 1 + 2) instalado com sucesso!" -ForegroundColor Green
Write-Host "  - Patches IndRun.dll ativos (#23 + SteerBrake=0%)"
Write-Host "  - Timer infinito nos menus ativo"
Write-Host "  - Servidor offline embutido em 127.0.0.1:18310 (hook transparente em 192.168.158.254:80)"
Write-Host "  - Collabs/Expansion/Special restaurados via GameProject-WindowsNoEditor_99_P.pak"
Write-Host "  - Configuracao: $env:LOCALAPPDATA\rea-initiald\idac-server.toml"
