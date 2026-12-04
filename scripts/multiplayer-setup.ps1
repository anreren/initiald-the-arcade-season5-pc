<#
.SYNOPSIS
    Configures IDACS5 PC Phase 3 Multiplayer (Radmin VPN / LAN Matchmaking + In-Store PvP "VS na mesma cabine").
.EXAMPLE
    # Host (PC 1 - hospeda Matchmaking Online + Relay UDP + Cabine 1 para InStore PvP):
    .\scripts\multiplayer-setup.ps1 -Mode host

    # Host com IP do Radmin explicito:
    .\scripts\multiplayer-setup.ps1 -Mode host -HostIp 26.12.34.56

    # Client (PC 2 - conecta no Host para Matchmaking Online + Cabine 2 para InStore PvP):
    .\scripts\multiplayer-setup.ps1 -Mode client -HostIp 26.12.34.56 -Seat 2

    # Voltar para Solo / Offline:
    .\scripts\multiplayer-setup.ps1 -Mode solo
#>
[CmdletBinding()]
param(
    [Parameter(Mandatory = $true)]
    [ValidateSet("solo", "host", "client")]
    [string]$Mode,

    [string]$HostIp = "",

    [ValidateRange(0, 4)]
    [int]$Seat = -1,

    [ValidateRange(2, 4)]
    [int]$Players = 2,

    [ValidateRange(200, 10000)]
    [int]$MaxPingMs = 2000,

    [int]$MatchingPort = 18310,
    [int]$RelayPort = 18311,

    [string]$LauncherRoot = "E:\InitialDLauncher",
    [string]$GameRoot = "E:\IDACS5"
)

$ErrorActionPreference = "Stop"

# Auto-select default seat per mode if not explicitly provided
if ($Seat -lt 0) {
    $Seat = switch ($Mode) {
        "solo"   { 0 }
        "host"   { 1 }
        "client" { 2 }
    }
}

# Auto-detect Radmin VPN IP (26.x.x.x) or local IPv4 for Host mode if -HostIp omitted
if ($Mode -eq "host" -and [string]::IsNullOrWhiteSpace($HostIp)) {
    $ips = Get-NetIPAddress -AddressFamily IPv4 -ErrorAction SilentlyContinue |
        Where-Object { $_.IPAddress -ne "127.0.0.1" -and $_.IPAddress -notlike "169.254.*" }
    $radmin = $ips | Where-Object { $_.IPAddress -like "26.*" } | Select-Object -First 1
    if ($radmin) {
        $HostIp = $radmin.IPAddress
        Write-Host "[IDACS5] Auto-detected Radmin VPN IP: $HostIp" -ForegroundColor Cyan
    } else {
        $lan = $ips | Where-Object { $_.IPAddress -like "192.168.*" -or $_.IPAddress -like "10.*" } | Select-Object -First 1
        if ($lan) {
            $HostIp = $lan.IPAddress
            Write-Host "[IDACS5] Auto-detected LAN IP: $HostIp (no 26.x Radmin IP found)" -ForegroundColor Yellow
        }
    }
}

if ($Mode -eq "client" -and [string]::IsNullOrWhiteSpace($HostIp)) {
    throw "No modo 'client', informe -HostIp <IP do Radmin VPN ou LAN do Host> (ex: -HostIp 26.12.34.56)."
}

# 1. Update %LOCALAPPDATA%\rea-initiald\idac-server.toml
$cfgDir = Join-Path $env:LOCALAPPDATA "rea-initiald"
New-Item -ItemType Directory -Force -Path $cfgDir | Out-Null
$tomlPath = Join-Path $cfgDir "idac-server.toml"

function Set-TomlKey([string]$content, [string]$key, [string]$rawValue) {
    $pattern = "(?m)^\s*$([regex]::Escape($key))\s*=.*$"
    if ($content -match $pattern) {
        return [regex]::Replace($content, $pattern, "$key = $rawValue")
    }
    return $content.TrimEnd() + "`r`n$key = $rawValue`r`n"
}

$toml = if (Test-Path $tomlPath) { Get-Content -Raw -Path $tomlPath } else { "" }
$mpModeVal = if ($Mode -eq "solo") { '"offline"' } else { "`"$Mode`"" }
$toml = Set-TomlKey $toml "multiplayer_mode" $mpModeVal
$toml = Set-TomlKey $toml "host_ip" "`"$HostIp`""
$toml = Set-TomlKey $toml "matching_port" "$MatchingPort"
$toml = Set-TomlKey $toml "relay_port" "$RelayPort"
$toml = Set-TomlKey $toml "matching_players" "$Players"
$toml = Set-TomlKey $toml "max_ping_ms" "$MaxPingMs"
$toml = Set-TomlKey $toml "cabinet_seat" "$Seat"
Set-Content -Path $tomlPath -Value $toml -Encoding UTF8
Write-Host "[OK] Updated $tomlPath" -ForegroundColor Green

# 2. Configure AMDaemon Seat (WAL_ALLS_DIPSW + WAL_ALLS_HOST) via non-destructive userprofile override
$userProfileDir = Join-Path $env:LOCALAPPDATA "rea-initiald\wal\userprofiles\alls"
$userProfileYaml = Join-Path $userProfileDir "initial-d-the-arcade-season-5.yaml"

if ($Seat -eq 0) {
    if (Test-Path $userProfileYaml) {
        Remove-Item -Force $userProfileYaml
        Write-Host "[OK] Removed seat override $userProfileYaml (back to Single Seat / Solo)" -ForegroundColor Green
    }
} else {
    $seatMap = @{
        1 = @{ dipsw = "03"; host = "6" }
        2 = @{ dipsw = "0B"; host = "7" }
        3 = @{ dipsw = "13"; host = "8" }
        4 = @{ dipsw = "1B"; host = "9" }
    }
    $s = $seatMap[$Seat]
    New-Item -ItemType Directory -Force -Path $userProfileDir | Out-Null
    $yamlContent = @"
# Managed by IDACS5 PC (scripts/multiplayer-setup.ps1) — Seat $Seat ($Mode)
env:
  WAL_ALLS_DIPSW: "$($s.dipsw)"
  WAL_ALLS_HOST: "$($s.host)"
"@
    Set-Content -Path $userProfileYaml -Value $yamlContent -Encoding UTF8
    Write-Host "[OK] Configured AMDaemon Seat $Seat (DIPSW=$($s.dipsw), HOST=192.168.158.$($s.host)) in $userProfileYaml" -ForegroundColor Green
}

# 3. Configure XeLanConfigTA.ini (non-destructive override loaded by XeLanConfig.ini for InStore PvP)
$xelanDir = Join-Path $GameRoot "App\DAC\WindowsNoEditor\GameProject\Plugins\XeLan\Content"
$xelanTaPath = Join-Path $xelanDir "XeLanConfigTA.ini"

if ($Seat -eq 0) {
    if (Test-Path $xelanTaPath) {
        Remove-Item -Force $xelanTaPath
        Write-Host "[OK] Removed $xelanTaPath (Solo)" -ForegroundColor Green
    }
} elseif (Test-Path $xelanDir) {
    $isLanServer = if ($Seat -eq 1) { 1 } else { 0 }
    $findType = if ($Seat -eq 1) { 0 } else { 1 }
    $serverIp = if ($Seat -eq 1 -or [string]::IsNullOrWhiteSpace($HostIp)) { "255.255.255.255" } else { $HostIp }
    $xelanContent = @"
; Managed by IDACS5 PC (scripts/multiplayer-setup.ps1) — Seat $Seat ($Mode)
CONFIG_VER,1006,
CONFIG_LIB_USE,1,
DEBUG_LOG_UDP_CLIENT,0,
TENTATIVE_CABINET_NO,$Seat,
TENTATIVE_LAN_SERVER_ON,$isLanServer,
TENTATIVE_LAN_SERVER_FIND_TYPE,$findType,
TENTATIVE_LAN_SERVER_IP,$serverIp,
TENTATIVE_LAN_SERVER_PORT,32410,
TENTATIVE_LAN_MATCH_PORT,32420,
LAN_CLIENT_FILTER_ON,0,
"@
    Set-Content -Path $xelanTaPath -Value $xelanContent -Encoding ASCII
    Write-Host "[OK] Wrote $xelanTaPath (Seat=$Seat, LanServer=$isLanServer, FindType=$findType, ServerIP=$serverIp)" -ForegroundColor Green
}

Write-Host ""
Write-Host "=== IDACS5 PC Multiplayer Summary ===" -ForegroundColor Cyan
Write-Host "  Mode             : $Mode"
Write-Host "  Host IP          : $(if ($HostIp) { $HostIp } else { '(local)' })"
Write-Host "  Online Matching  : TCP $MatchingPort + UDP Relay $RelayPort ($Players players, max ping ${MaxPingMs}ms)"
Write-Host "  InStore PvP Seat : $Seat (UDP 32410, 32411, 32420)"
if ($Mode -eq "host") {
    Write-Host ""
    Write-Host "  [Dica Firewall] Se o Windows Firewall bloquear seus amigos no Radmin, rode como Admin:" -ForegroundColor Yellow
    Write-Host "    New-NetFirewallRule -DisplayName 'IDACS5 PC Multiplayer TCP' -Direction Inbound -Protocol TCP -LocalPort $MatchingPort -Action Allow"
    Write-Host "    New-NetFirewallRule -DisplayName 'IDACS5 PC Multiplayer UDP' -Direction Inbound -Protocol UDP -LocalPort $RelayPort,32410,32411,32420 -Action Allow"
}
