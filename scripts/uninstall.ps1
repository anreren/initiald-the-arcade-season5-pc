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
