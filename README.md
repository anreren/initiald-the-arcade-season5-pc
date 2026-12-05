# IDACS5 PC (`initiald-the-arcade-season5-pc`)

Native PC launcher, graphics configurator, offline & Radmin VPN multiplayer server, and gameplay enhancement layer for **Initial D THE ARCADE Season 5** on **Windows** and **Linux** (including Steam Deck).

Everything runs non-destructively in memory or via additive override files — your original game files are never modified.

> **Prebuilt downloads (Windows & Linux):** [Latest Releases](https://github.com/anreren/initiald-the-arcade-season5-pc/releases)

---

## Launcher Features (`idacs5-launcher`)

A fast, standalone native Rust (`egui`) launcher with zero external runtime dependencies, organized into 5 tabs:

### 1. Home (Overview & Quick Tools)
- Live summary of your active **Resolution / FPS**, **Multiplayer / Cabinet Seat**, and **Active Collab / Events**.
- Automatic health checks for `dxgi.dll`, `GameProject-WindowsNoEditor_99_P.pak`, and the runtime launcher.
- One-click shortcuts to open your **Saves folder**, **IDACS5 PC log**, and **UE4 `GameProject.log`**.
- Configurable game and launcher directories.

### 2. Graphics (Full Unreal Engine 4 Configurator)
Automatically writes `GameUserSettings.ini`, `Engine.ini` (preserving `[Core.System]`), and launch arguments:
- **Display & Resolution:** One-click presets (`720p`, `900p`, `1080p`, `1440p`, `4K`) or custom width × height.
- **Window Modes:** Borderless Fullscreen, Exclusive Fullscreen, or Windowed, plus `16:9` aspect ratio toggle.
- **Performance:** Resolution Scale (`50%`–`200%` supersampling), FPS Limit (`60`, `90`, `120`, `144`, `240`, or Unlimited), and VSync.
- **Game Language:** Switch between **English (`en`)** and **Japanese (`ja`)**.
- **UE4 Scalability:** 5 quick presets (`Low`, `Medium`, `High`, `Epic`, `Ultra PC 150% SS`) plus individual controls for View Distance, Anti-Aliasing, Shadows, Post-Processing, Textures, Effects, Foliage, and Shading.
- **Advanced Image Settings (`Engine.ini`):** Anti-Aliasing Method (`Off`, `FXAA`, `TAA`, `MSAA`), Anisotropic Filtering (`1x`–`16x`), Sharpen (`0.00`–`2.00`), Motion Blur, Bloom, Ambient Occlusion, Depth of Field, and Lens Flare.

### 3. Multiplayer & Cabinet (In-Store PvP + Online Matchmaking)
Play with friends over **Radmin VPN**, **ZeroTier**, or **local LAN** with zero external servers and without needing 0ms ping:
- **One-Click Mode Cards:**
  - **Solo (Offline):** Single-seat standalone mode.
  - **Host (Cabinet 1 + Server):** Hosts both **Same-Cabinet In-Store PvP (`店内バトル`)** and **Online PvP Matchmaking** (`TCP 18310` + embedded **UDP Relay** on `UDP 18311`).
  - **Client (Cabinet 2 / 3 / 4):** Connects to the Host's Radmin/LAN IP while keeping your own save, cars, and events 100% local.
- **Radmin / LAN IP Helper:** Automatically detects your Radmin VPN (`26.x.x.x`) or LAN IP with a one-click **Copy My IP** button.
- **Easy In-Store PvP Cabinet Setup:** Visual seat selector (`Disabled`, `Cabinet 1–4`) that automatically writes non-destructive WAL `userprofiles` (`DIPSW` / `HOST`) and `XeLanConfigTA.ini` (`UDP 32410, 32411, 32420`).
- **Playable on Real-World Ping:**
  - Built-in dual local UDP Echo/Ping responders so the game's NAT check always passes (`GOOD`, never `NAT-NG`).
  - Adjustable **Max Ping Tolerance** slider (`200 ms`–`5000 ms`, default `2000 ms`) that patches the arcade's hardcoded 200 ms round-trip cap in memory, plus relaxed disconnect timeout.
- **Firewall Helper:** One-click button to open the required TCP/UDP ports (Windows UAC prompt on Windows; `ufw` command hint on Linux).

### 4. Events & Collabs
Customize the embedded offline server (`idac-server.toml`) without editing config files manually:
- **Collabo Event Selector:** Dropdown for all **15 Season 5 `EEventCollaboType` events** (MF Ghost Manga/Anime, Touhou Project 1/2/3, Kaiji, Wangan Midnight, Hatsune Miku Project DIVA, Hot Version, Like a Dragon, maimai, Lifeguard, Pop Team Epic, Quintessential Quintuplets, Initial D 20th Anniversary).
- **Expansion Modes:** Enable **Kaiji (`03_SOZO`)**, **Touhou / Taiken (`04_TAIKEN`, 6 maps)**, or **Both simultaneously** (restored via additive `GameProject-WindowsNoEditor_99_P.pak`).
- **Special Mode Selector:** Optional Special Story override (`Story_02`–`Story_07`).
- **Event Toggles:** Play Stamp / Collab Rally, Battle Gift, Round Event, Time Trial Event, League Rewards, and optional **Sandbox Mode** (auto-refills Full-Tune/Dress-Up/Avatar tickets & Cash).
- **Arcade Extras:** Custom **Store Name** (for teams/cabinet), **Auto-Touch Aime Card**, and **Skip Maintenance Hours (Timewarp)**.

### 5. Proton / Wine (Linux & Steam Deck)
Full native Linux runtime management:
- **Auto-Detection:** Automatically scans **Steam official Proton** (native & Flatpak Steam, including extra libraries in `libraryfolders.vdf` such as Steam Deck SD cards), **GE-Proton / `compatibilitytools.d`**, **Lutris**, **Heroic**, **Bottles**, and **System Wine**.
- **Add Custom Proton / Wine:** Add any custom Proton/Wine directory (e.g. `~/GE-Proton9-20`) or direct executable path (e.g. `/opt/wine-staging/bin/wine`), with validation, persistence, and easy removal.
- **Automatic DLL Override & Tuning:** Automatically injects `WINEDLLOVERRIDES="dxgi=n,b"`, manages `STEAM_COMPAT_DATA_PATH` / `WINEPREFIX`, and provides toggles for **Esync**, **Fsync**, and **Gamescope**.

---

## Built-In Game Enhancements (`dxgi.dll`)

Loaded transparently alongside the game with zero modification to original game files:
- **Mid-race anti-tamper fix:** Neutralizes arcade environment penalties that degrade steering/grip mid-race.
- **Fair, locked PC physics (`SteerBrake = 0%`):** Removes artificial steering-induced speed loss while keeping Turn Authority and Drift/Corner Grip at 100% — hardcoded with no sliders so multiplayer stays fair.
- **Infinite Menu Timers:** Freezes menu countdown timers after a 2.5-second grace period so you never get kicked out of customization or reward screens.
- **Embedded Offline & Matchmaking Server:** Unlocks **Theory of the Street (PvE)**, **Time Attack Event**, **Play Stamp**, **Round Event**, **Battle Gift**, **League Rewards**, and **persistent local Teams** (`teams.json`) — all 100% compatible with existing saves.

---

## Quick Start

### Windows
1. Download the latest Windows package (`idacs5-pc-*-win64.zip`) from [Releases](https://github.com/anreren/initiald-the-arcade-season5-pc/releases) and extract it.
2. Open **`idacs5-launcher.exe`**, select your game folder in the **Game** tab (e.g. `E:\IDACS5`), and click **Download Runtime** if you don't already have `InitialDLauncher` installed (downloads the official GPL-3.0 runtime into `%LOCALAPPDATA%\idacs5\runtime`).
3. Ensure `dxgi.dll` is in `App\DAC\WindowsNoEditor\GameProject\Binaries\Win64\dxgi.dll` (if kept next to `idacs5-launcher.exe`, it is copied automatically on launch).
4. *(Optional)* Run `python scripts\build-collab-pak.py` to restore Kaiji & Touhou/Taiken Expansion Modes, and `python scripts\extract-event-art.py` to extract event attract banners.
5. Click **PLAY**.

### Linux / Steam Deck
1. Download `idacs5-launcher-linux-x86_64` and `dxgi.dll` from [Releases](https://github.com/anreren/initiald-the-arcade-season5-pc/releases).
2. Copy `dxgi.dll` into your game folder at:
   ```text
   App/DAC/WindowsNoEditor/GameProject/Binaries/Win64/dxgi.dll
   ```
3. Make the launcher executable and run it:
   ```bash
   chmod +x idacs5-launcher-linux-x86_64
   ./idacs5-launcher-linux-x86_64
   ```
4. Select your game folder in the **Game** tab, choose an auto-detected (or custom) Proton/Wine version in **Proton / Wine**, and click **PLAY**.

### Playing Multiplayer (Radmin VPN / LAN)
1. Connect all players to the same **Radmin VPN** room (or local LAN).
2. **Host (PC 1):** Open **Multiplayer & Cabinet** -> select **Host (Cabinet 1 + Server)** -> click **Copy My IP** -> click **Open Firewall Ports** (TCP `18310`, UDP `18311, 32410, 32411, 32420`) -> **PLAY NOW**.
3. **Clients (PC 2–4):** Open **Multiplayer & Cabinet** -> select **Client (Cabinet 2 / 3 / 4)** -> paste the Host's IP -> pick a unique Cabinet number (`2`, `3`, or `4`) -> **PLAY NOW**.

---

## Building from Source

### Requirements
- Rust toolchain (`cargo`)
- On Linux: `libxcb-render0-dev libxcb-shape0-dev libxcb-xfixes0-dev libxkbcommon-dev libgl1-mesa-dev`

### Commands
```powershell
# Windows: build & install dxgi.dll + idacs5-launcher.exe + collab pak
.\scripts\install.ps1

# Windows: uninstall all overrides cleanly
.\scripts\uninstall.ps1

# Linux: build native launcher binary
cargo build --release --bin idacs5-launcher --features launcher

# Run unit & integration tests
cargo test
```

---

## License

For personal archival, research, and preservation use.
