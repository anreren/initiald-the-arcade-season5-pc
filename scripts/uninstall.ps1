param(
    [string]$LauncherDir = "E:\InitialDLauncher",
    [string]$RuntimeWin64 = "$env:LOCALAPPDATA\rea-initiald\wal\run\alls\initial-d-the-arcade-season-5\App\DAC\WindowsNoEditor\GameProject\Binaries\Win64"
)

$ErrorActionPreference = "Stop"
$TargetDll = Join-Path $RuntimeWin64 "dxgi.dll"

if (Test-Path $TargetDll) {
    Remove-Item -Path $TargetDll -Force
    Write-Host "dxgi.dll removido de $RuntimeWin64." -ForegroundColor Green
} else {
    Write-Host "dxgi.dll nao encontrado em $RuntimeWin64." -ForegroundColor Yellow
}

$CollabPak = "$env:LOCALAPPDATA\rea-initiald\runtimes\ta5\App\DAC\WindowsNoEditor\GameProject\Content\Paks\GameProject-WindowsNoEditor_99_P.pak"
if (Test-Path $CollabPak) {
    Remove-Item -Path $CollabPak -Force
    Write-Host "GameProject-WindowsNoEditor_99_P.pak removido." -ForegroundColor Green
}

$XeLanTa = "E:\IDACS5\App\DAC\WindowsNoEditor\GameProject\Plugins\XeLan\Content\XeLanConfigTA.ini"
if (Test-Path $XeLanTa) {
    Remove-Item -Path $XeLanTa -Force
    Write-Host "XeLanConfigTA.ini removido." -ForegroundColor Green
}

$UserProfileYaml = Join-Path $LauncherDir "components\wal\userprofiles\alls\initial-d-the-arcade-season-5.yaml"
if (Test-Path $UserProfileYaml) {
    Remove-Item -Path $UserProfileYaml -Force
    Write-Host "Userprofile multiplayer override removido." -ForegroundColor Green
}

$YamlPath = Join-Path $LauncherDir "components\wal\systemprofiles\alls\initial-d-the-arcade-season-5.yaml"
if (Test-Path $YamlPath) {
    $content = Get-Content -Path $YamlPath -Raw
    $restored = $content -replace '(?m)^\s*WAL_ALLS_TITLE_URI:\s*http://127\.0\.0\.1:18310/310/\r?\n', ''
    $restored = $restored -replace 'WAL_ALLS_TITLE_HOST:\s*http://127\.0\.0\.1:18310/310/', 'WAL_ALLS_TITLE_HOST: http://192.168.158.254/310/'
    if ($restored -ne $content) {
        Set-Content -Path $YamlPath -Value $restored -NoNewline
        Write-Host "WAL_ALLS_TITLE_HOST/URI restaurados em $YamlPath." -ForegroundColor Green
    }
}
