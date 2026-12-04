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

Write-Host "[3/3] Configurando WAL_ALLS_TITLE_HOST e WAL_ALLS_TITLE_URI para 127.0.0.1:18310..." -ForegroundColor Cyan
$YamlPath = Join-Path $LauncherDir "components\wal\systemprofiles\alls\initial-d-the-arcade-season-5.yaml"
if (Test-Path $YamlPath) {
    $content = Get-Content -Path $YamlPath -Raw
    $updated = $content -replace 'WAL_ALLS_TITLE_HOST:\s*http://192\.168\.158\.254/310/', 'WAL_ALLS_TITLE_HOST: http://127.0.0.1:18310/310/'
    if ($updated -notmatch 'WAL_ALLS_TITLE_URI:') {
        $updated = $updated -replace '(WAL_ALLS_TITLE_HOST:\s*http://127\.0\.0\.1:18310/310/)', "`$1`r`n  WAL_ALLS_TITLE_URI: http://127.0.0.1:18310/310/"
    } else {
        $updated = $updated -replace 'WAL_ALLS_TITLE_URI:\s*\S+', 'WAL_ALLS_TITLE_URI: http://127.0.0.1:18310/310/'
    }
    if ($updated -ne $content) {
        Set-Content -Path $YamlPath -Value $updated -NoNewline
        Write-Host "  Atualizado: $YamlPath" -ForegroundColor Green
    } else {
        Write-Host "  Ja configurado em: $YamlPath" -ForegroundColor Yellow
    }
} else {
    Write-Host "  Aviso: YAML nao encontrado em $YamlPath" -ForegroundColor Yellow
}

Write-Host ""
Write-Host "IDACS5 PC (Fases 1 + 2) instalado com sucesso!" -ForegroundColor Green
Write-Host "  - Patches IndRun.dll ativos (#23 + SteerBrake=0%)"
Write-Host "  - Servidor offline embutido em http://127.0.0.1:18310/310/ (PvE Theory desbloqueado, eventos + times)"
Write-Host "  - Configuracao: $env:LOCALAPPDATA\rea-initiald\idac-server.toml"
