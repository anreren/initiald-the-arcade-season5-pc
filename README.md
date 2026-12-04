# IDACS5 PC (`initiald-the-arcade-season5-pc`)

Native PC enhancement layer, embedded offline/multiplayer server, and standalone launcher for **Initial D THE ARCADE Season 5**.

All patches run cleanly in memory or via additive, non-destructive override files — original game files are never modified.

---

## Features

### Phase 1 — Native Physics & Stability (`dxgi.dll` proxy)
- **Non-destructive `IndRun.dll` memory patches:**
  - **Mid-race anti-tamper fix (Issue #23):** neutralizes mid-race steering/grip penalties (`+0x0e8a1`, `+0x1c54c`, `+0x2876f`).
  - **Locked PC Physics (`SteerBrake = 0%`):** removes artificial steering-induced speed loss (`+0x27345`) while keeping Turn Authority and Drift/Corner Grip at 100% — hardcoded with no sliders to keep multiplayer fair.
- **Infinite Menu Countdown Timers:** hooks `UObject::ProcessEvent` to freeze `BP_CountDownTimer_C::ReceiveTick` after a 2.5s grace period so menus never time out while still allowing input-unlock animations (such as Reward List `START Next`) to complete.

### Phase 2 — Embedded Offline Server & Collab Restoration
- **Zero external server required:** embedded HTTP server inside `dxgi.dll` (`127.0.0.1:18310`), transparently routed via `WS2_32.dll!connect`/`WSAConnect` IAT hook (`192.168.158.254:80 -> 127.0.0.1:18310`).
- **PvE (Theory of the Street / 公道最速理論) unlocked:** fixes *"Unable to select because it is not the latest version."*
- **Offline Events & Collabo Selector:** Play Stamp / Collab Rally (all 15 `EEventCollaboType` events), Battle Gift, Round Event, Time Trial Event, League Rewards, and persistent local **Teams** (`teams.json`).
- **Hidden Expansion & Story Modes Restored:** `scripts/build-collab-pak.py` builds a non-destructive additive pak (`GameProject-WindowsNoEditor_99_P.pak`) restoring **Kaiji (`03_SOZO`)** and **Touhou / Taiken (`04_TAIKEN`, 6 maps)** without touching any original `.pak` files.

### Phase 3 — Multiplayer (Radmin VPN / LAN) & Latency Tolerance
- **Online PvP Matchmaking (`initiald-matching/regist` & `status`):**
  - **Host mode** serves HTTP matchmaking on `0.0.0.0:18310` (only matching endpoints are exposed to peers; local saves stay restricted to loopback) plus an embedded **UDP Relay Server** (`0.0.0.0:18311`) implementing SEGA's 16-byte big-endian `FRelaySession` protocol.
  - **Client mode** proxies only `initiald-matching/*` to the Host's Radmin VPN / LAN IP while keeping every player's save, cars, and events 100% local.
- **Same-Cabinet In-Store PvP (`店内バトル`):** 1-click Cabinet Seat 1–4 configuration using non-destructive WAL `userprofiles` (`WAL_ALLS_DIPSW`/`WAL_ALLS_HOST`) and `XeLanConfigTA.ini` (UDP `32410`, `32411`, `32420`).
- **Playable Without 0ms Ping:**
  - Embedded dual UDP Echo responders (`127.0.0.1:18312` & `18313`) + local `domain_ping` so `cNetworkTestTool` always passes with `"GOOD"` (never `NAT-NG`).
  - In-memory patch on `FLatencyCheckHandler` (`+0x7d08b6`) raising the hardcoded arcade **200 ms** round-trip cap to `max_ping_ms` (default **2000 ms**), plus relaxed `disconnect_offset`.

### Native PC Launcher (`idacs5-launcher.exe`)
Standalone Rust (`eframe`/`egui`) launcher with full configuration UI:
- **Graphics (UE4):** Resolution presets (`720p`–`4K`) + custom size, Borderless / Fullscreen / Windowed, Resolution Scale (`50%`–`200%`), FPS Limit (`60`–`240` / Unlimited), VSync, Game Language (`en`/`ja`), 5 Quality Presets + all 8 UE4 Scalability groups, Anti-Aliasing Method (`Off`/`FXAA`/`TAA`/`MSAA`), Anisotropic Filtering (`1x`–`16x`), Sharpen, Motion Blur, Bloom, Ambient Occlusion, Depth of Field, and Lens Flare.
- **Multiplayer & Cabinet:** 1-click Solo / Host / Client cards, auto-detected Radmin VPN IP with 1-click Copy, Cabinet Seat `0`–`4` selector, Max Ping slider, and 1-click Windows Firewall rule helper.
- **Events & Collabs:** Dropdowns for all 16 Collabo events, Expansion Modes, Special Modes, Store Name, event toggles, Sandbox mode, Auto-Card, and Timewarp.

---

## Build & Install

### Requirements
- Rust toolchain (`cargo`)
- Python 3 (for `scripts/build-collab-pak.py`)
- Initial D THE ARCADE Season 5 set up with `InitialDLauncher`

### Quick Install
```powershell
.\scripts\install.ps1
```
This builds `dxgi.dll` and `idacs5-launcher.exe` in release mode, installs `dxgi.dll`, builds the additive collab `.pak`, and places `idacs5-launcher.exe` in the repository root.

### Uninstall
```powershell
.\scripts\uninstall.ps1
```

### Run Tests
```powershell
cargo test
```

---

## Multiplayer Quick Start (Radmin VPN / LAN)

1. Connect all players to the same **Radmin VPN** network (or local LAN).
2. Open **`idacs5-launcher.exe`** -> **Multiplayer & Cabinet**:
   - **Host (PC 1):** Select **Host (Cabinet 1 + Server)**, click **Copy My IP**, and optionally click **Open Windows Firewall Ports (Admin)** (TCP `18310`, UDP `18311, 32410, 32411, 32420`).
   - **Clients (PC 2–4):** Select **Client (Cabinet 2 / 3 / 4)**, paste the Host's Radmin IP, pick a unique Cabinet number (`2`, `3`, or `4`), and click **PLAY NOW**.

*(CLI alternative: `.\scripts\multiplayer-setup.ps1 -Mode host` / `-Mode client -HostIp <IP> -Seat 2` / `-Mode solo`.)*

---

## License

For personal archival, research, and preservation use.
