param(
    [string]$LauncherDir = "E:\InitialDLauncher",
    [string]$RuntimeWin64 = "$env:LOCALAPPDATA\rea-initiald\wal\run\alls\initial-d-the-arcade-season-5\App\DAC\WindowsNoEditor\GameProject\Binaries\Win64"
)

$ErrorActionPreference = "Stop"
$TargetDll = Join-Path $RuntimeWin64 "dxgi.dll"

if (Test-Path $TargetDll) {
    Remove-Item -Path $TargetDll -Force
    Write-Host "Removed dxgi.dll from $RuntimeWin64." -ForegroundColor Green
} else {
    Write-Host "dxgi.dll not found in $RuntimeWin64." -ForegroundColor Yellow
}

$CollabPak = "$env:LOCALAPPDATA\rea-initiald\runtimes\ta5\App\DAC\WindowsNoEditor\GameProject\Content\Paks\GameProject-WindowsNoEditor_99_P.pak"
if (Test-Path $CollabPak) {
    Remove-Item -Path $CollabPak -Force
    Write-Host "Removed GameProject-WindowsNoEditor_99_P.pak." -ForegroundColor Green
}

$XeLanTa = "E:\IDACS5\App\DAC\WindowsNoEditor\GameProject\Plugins\XeLan\Content\XeLanConfigTA.ini"
if (Test-Path $XeLanTa) {
    Remove-Item -Path $XeLanTa -Force
    Write-Host "Removed XeLanConfigTA.ini." -ForegroundColor Green
}

$UserProfileYaml = "$env:LOCALAPPDATA\rea-initiald\wal\userprofiles\alls\initial-d-the-arcade-season-5.yaml"
if (Test-Path $UserProfileYaml) {
    Remove-Item -Path $UserProfileYaml -Force
    Write-Host "Removed multiplayer/graphics userprofile override." -ForegroundColor Green
}

$YamlPath = Join-Path $LauncherDir "components\wal\systemprofiles\alls\initial-d-the-arcade-season-5.yaml"
if (Test-Path $YamlPath) {
    $content = Get-Content -Path $YamlPath -Raw
    $restored = $content -replace '(?m)^\s*WAL_ALLS_TITLE_URI:\s*http://127\.0\.0\.1:18310/310/\r?\n', ''
    $restored = $restored -replace 'WAL_ALLS_TITLE_HOST:\s*http://127\.0\.0\.1:18310/310/', 'WAL_ALLS_TITLE_HOST: http://192.168.158.254/310/'
    if ($restored -ne $content) {
        Set-Content -Path $YamlPath -Value $restored -NoNewline
        Write-Host "Restored WAL_ALLS_TITLE_HOST/URI in $YamlPath." -ForegroundColor Green
    }
}
