# IDACS5 PC (`initiald-the-arcade-season5-pc`)

Native PC launcher, graphics configurator, embedded offline/multiplayer server, and gameplay enhancement layer for **Initial D THE ARCADE Season 5** on **Windows** and **Linux** (including Steam Deck).

All patches run non-destructively in memory or via additive override files — your original game dump is never modified.

> **Prebuilt downloads (Windows & Linux):** [Latest Releases](https://github.com/anreren/initiald-the-arcade-season5-pc/releases)

---

## How It Works

IDACS5 PC is split into two lightweight native Rust components plus optional Python asset helpers:

```text
idacs5-launcher (Windows .exe / Linux x86_64)
  ├─ Writes UE4 graphics configs   -> GameUserSettings.ini & Engine.ini
  ├─ Writes server & event config  -> %LOCALAPPDATA%\idacs5\idac-server.toml
  ├─ Writes cabinet seat overrides -> WAL userprofile YAML + XeLanConfigTA.ini
  ├─ Downloads official runtime    -> %LOCALAPPDATA%\idacs5\runtime\ (on demand)
  └─ Launches game via runtime     -> InitialDLauncher (--play ta5) / Proton / Wine
                                         │
                                         ▼
                       GameProject-Win64-Shipping.exe
                                         │ loads
                                         ▼
                                     dxgi.dll
  ├─ IndRun.dll memory patches     -> Mid-race anti-tamper fix + SteerBrake = 0%
  ├─ Latency check memory patch    -> Raises 200ms arcade ping cap -> max_ping_ms
  ├─ WS2_32 connect IAT hook       -> Routes 192.168.158.254:80 -> 127.0.0.1:18310
  ├─ Embedded HTTP server (18310)  -> Events, Collabs, Avatar Gacha, Teams, Matchmaking
  └─ Embedded UDP servers          -> Echo 1/2 (18312/18313) + P2P/Relay (18311)
```

---

## Launcher Features (`idacs5-launcher`)

Minimalist native Rust (`egui`) interface with zero external runtime dependencies:

- **Play:** Live hero attract banner for your active event, compact Display / Network summary cards, and quick shortcuts (`Saves`, `Log`, `UE4 Log`).
- **Game:**
  - **Game Folder** picker with native OS **Browse...** dialog and live validation (`App/`, `system_config.json`, `GameProject-Win64-Shipping.exe`, `GameProject-WindowsNoEditor.pak`).
  - **Runtime** manager with a one-click **Download Runtime** button that fetches the official upstream `InitialDLauncher` runtime from GitHub into `%LOCALAPPDATA%\idacs5\runtime` (Windows) or `~/.local/share/idacs5/runtime` (Linux) — no third-party binaries are bundled in our releases.
- **Graphics (Full UE4 Configurator):**
  - Presets (`720p`, `900p`, `1080p`, `1440p`, `4K`) + custom `W × H`, Borderless / Fullscreen / Windowed, Resolution Scale (`50%`–`200%`), FPS Limit (`60`–`240` / Unlimited), VSync, `16:9` aspect toggle, and Game Language (`EN` / `JA`).
  - Quick Quality presets (`Low`, `Medium`, `High`, `Epic`, `Ultra`) + collapsible **Advanced UE4 Settings** (all 8 Scalability groups, Anti-Aliasing Method `Off`/`FXAA`/`TAA`/`MSAA`, Anisotropic Filtering `1x`–`16x`, Sharpen, Motion Blur, Bloom, Ambient Occlusion, Depth of Field, Lens Flare).
- **Controls (Gamepad Rebinding & Deadzone):**
  - Rebind all 10 cabinet actions (`Accelerate`, `Brake`, `Shift Up`, `Shift Down`, `View Change`, `Start`, `Insert / Remove Card`, `Insert Coin`, `Operator Test Menu`, `Service`) with Primary + Secondary gamepad buttons (`RT/R2`, `LT/L2`, `RB/R1`, `LB/L1`, `A/B/X/Y`, `START/BACK`, `L3/R3`, `GUIDE`), adjust **Stick Deadzone** (`0%`–`30%`), switch quick presets (`Racing (RT/LT)`, `Face (A/B)`, `Reset`), or open the runtime's **Steering Wheel Setup**. Saves directly to `rea-initiald/controls.cfg` and `settings/ta5.cfg`.
- **Multiplayer (Radmin VPN / LAN + Same-Cabinet In-Store PvP):**
  - One-click **Solo**, **Host** (Cabinet 1 + Matchmaking Server + UDP Relay), and **Client** (Cabinet 2–4, saves stay 100% local) cards.
  - Auto-detects your Radmin VPN (`26.x.x.x`) or LAN IP with one-click **Copy**.
  - Visual **In-Store Cabinet** seat selector (`Off`, `1`, `2`, `3`, `4`) for `店内バトル` (`UDP 32410, 32411, 32420`).
  - Adjustable **Players** (`2P`–`4P`), **Max Ping** tolerance (`200`–`5000 ms`, default `2000 ms`), and one-click **Open Firewall Ports**.
- **Events (with Live Attract Screen):**
  - Select any of the **15 Season 5 Collabo events** and **Expansion Modes** (`Kaiji`, `Touhou / Taiken`, `Both`), plus toggles for Play Stamp, Battle Gift, Round Event, Time Trial, League Rewards, Sandbox Tickets, Auto-Card, and Timewarp.
  - Displays the official **16:9 Attract Screen & Rewards** extracted from the game's `.pak` right alongside your selection.
- **Built-In GitHub Self-Update:** One-click **Check Update** / **Update** button in the sidebar that downloads the latest `idacs5-launcher` and `dxgi.dll` directly from GitHub Releases and restarts automatically (Windows & Linux).
- **Proton / Wine *(Linux builds only)*:**
  - Auto-detects **Steam Proton** (native & Flatpak, plus extra libraries in `libraryfolders.vdf` including Steam Deck SD cards), **GE-Proton (`compatibilitytools.d`)**, **Lutris**, **Heroic**, **Bottles**, and **System Wine**.
  - Supports adding custom Proton/Wine directories or executable paths, custom `WINEPREFIX` / compatdata, automatic `WINEDLLOVERRIDES="dxgi=n,b"`, and toggles for **Esync**, **Fsync**, and **Gamescope**.

---

## Built-In Game Enhancements (`dxgi.dll`)

- **Mid-race anti-tamper fix:** Neutralizes arcade environment checks that degrade steering/grip mid-race.
- **Fair, locked PC physics (`SteerBrake = 0%`):** Eliminates artificial steering-induced speed loss while keeping Turn Authority and Drift/Corner Grip at 100% — hardcoded with no sliders so multiplayer stays fair.
- **Unlocked Avatar Shop / Avatar Gacha:** Serves `Boot/getGachaData` with active **Standard** & **Premium** Season 5 Avatar Gacha banners (100 verified non-dummy Season 5 avatar parts with confirmed `T_AvatarIcon_*` textures) so the Factory Avatar Shop unlocks cleanly without placeholder icons.
- **Embedded Offline & Matchmaking Server:** Unlocks **Theory of the Street (PvE)**, **License Plate Number Lottery** (`0000`–`9999` -> Full-Tune Ticket Fragments), **Time Attack Event** (full 26-tier point curve + milestone rewards), **Play Stamp** (real cosmetic rewards + Free Play progression), **Round Event** (`vscount` milestone rewards), **Battle Gift** (full `gift_data` drop table), **League Rewards**, **persistent local Teams** (`teams.json`), **Online PvP Matchmaking** (`initiald-matching/regist` & `status`), and **UDP Relay / Echo responders** (so NAT check always reports `GOOD`).
- **Legacy Collab Stories & Cosmetics on Season 5:** While SEGA removed legacy Season 2/3 `SpecialMode` menus from Season 5's `.pak` (which is why `special_mode_data` is intentionally disabled to prevent null-asset black screens), **all legacy collab cosmetic items** (Tachometers, Auras, Chat Stamps, Keychains, BGMs, Underneons, Avatar Parts, Titles) remain inside Season 5's `.pak` and are awarded through Play Stamp, Battle Gift, Time Trial, and Round Event rewards. Legacy collab stories (`Story_02`–`Story_06`: MF Ghost, Bunta, Touhou, Hatsune Miku DIVA, Hot Version) remain playable inside **Single Story** via `GameProject-WindowsNoEditor_99_P.pak`.

---

## Quick Start

### Windows
1. Download the latest Windows package (`idacs5-pc-*-win64.zip`) from [Releases](https://github.com/anreren/initiald-the-arcade-season5-pc/releases) and extract it.
2. Open **`idacs5-launcher.exe`**, select your game folder in the **Game** tab (e.g. `E:\IDACS5`), and click **Download Runtime** if you don't already have `InitialDLauncher` installed.
3. Ensure `dxgi.dll` is at `App\DAC\WindowsNoEditor\GameProject\Binaries\Win64\dxgi.dll` inside your game/runtime folder (if kept next to `idacs5-launcher.exe`, it is copied automatically on launch).
4. *(Optional)* Run `python scripts\build-collab-pak.py` to restore Kaiji & Touhou/Taiken Expansion Modes, and `python scripts\extract-event-art.py` to extract event attract banners.
5. Click **PLAY**.

### Linux / Steam Deck
1. Download `idacs5-launcher-linux-x86_64` (or `idacs5-pc-linux-x86_64.tar.gz`) and `dxgi.dll` from [Releases](https://github.com/anreren/initiald-the-arcade-season5-pc/releases).
2. Make the launcher executable and run it:
   ```bash
   chmod +x idacs5-launcher-linux-x86_64
   ./idacs5-launcher-linux-x86_64
   ```
3. In the **Game** tab, select your game folder and click **Download Runtime** if you don't already have `InitialDLauncher` installed (downloads the official Linux GPL-3.0 runtime into `~/.local/share/idacs5/runtime`).
4. Ensure `dxgi.dll` is at `App/DAC/WindowsNoEditor/GameProject/Binaries/Win64/dxgi.dll` (if kept next to `idacs5-launcher-linux-x86_64`, it is copied automatically on launch).
5. Pick an auto-detected (or custom) Proton/Wine version in **Proton / Wine**, and click **PLAY**.

### Playing Multiplayer (Radmin VPN / LAN)
1. Connect all players to the same **Radmin VPN** room or local LAN.
2. **Host (PC 1):** Open **Multiplayer** -> select **Host** -> click **Copy** next to your IP -> click **Open Firewall Ports** (TCP `18310`, UDP `18311, 32410, 32411, 32420`) -> **PLAY**.
3. **Clients (PC 2–4):** Open **Multiplayer** -> select **Client** -> paste the Host's IP -> pick a unique **In-Store Cabinet** seat (`2`, `3`, or `4`) -> **PLAY**.

---

## Data Locations

| Platform | IDACS5 PC Config, Logs, Event Art & Managed Runtime |
| :--- | :--- |
| **Windows** | `%LOCALAPPDATA%\idacs5\` (`idac-server.toml`, `idacs5-launcher.toml`, `idacs5-pc.log`, `event-art\`, `runtime\`) |
| **Linux** | `~/.local/share/idacs5/` (or `$XDG_DATA_HOME/idacs5/`) |

---

## Building from Source

```powershell
# Windows: build & install dxgi.dll + idacs5-launcher.exe + collab pak + event art
.\scripts\install.ps1

# Windows: uninstall all overrides cleanly
.\scripts\uninstall.ps1

# Linux: build native launcher binary (requires libxcb, libxkbcommon, libgl dev headers)
cargo build --release --bin idacs5-launcher --features launcher

# Run unit & integration tests
cargo test
```

---

## Third-Party Software, Credits & Licenses

This repository contains **no game files and bundles no third-party binaries**. It interoperates with and credits the following third-party projects:

- **[Initial D Arcade Series Launcher](https://github.com/akitaonrails/rea-teknoparrot-initial-d-series)** (`GPL-3.0`) & **WindowsArcadeLoader (`wal_alls`)** (`GPL-3.0`):
  - Provides ALLS cabinet emulation (keychip, Aime card reader, JVS/I/O board, virtual `E:`/`Y:` drives, RTC sync, and base save server) as well as SDL2 controller/wheel/force-feedback input piping.
  - Downloaded on demand directly from the upstream GitHub Releases page only when the user clicks **Download Runtime**.
- **[Artemis (`titles/idac`)](https://gitea.tendokyu.moe/Dniel97/artemis)**: Open-source arcade network emulator referenced for Season 2/3 IDAC event reward schemas (`number_lottery_data`, `timetrial_event_data`, `battle_gift_event_master`, `round_event`, `stamp_info`, and `RewardCategoryEnum`).
- **SDL2** (`zlib License`): Cross-platform gamepad, steering wheel, and force feedback layer used by the runtime.
- **Proton / GE-Proton / Wine / Gamescope** *(Linux only)*: External compatibility layers auto-detected from the user's system; not bundled.
- **Rust Dependencies:**
  - `eframe` / `egui` (`MIT` / `Apache-2.0`) — native GPU-accelerated launcher UI
  - `image` (`MIT` / `Apache-2.0`) — PNG decoding for event attract banners
  - `serde_json` (`MIT` / `Apache-2.0`) — JSON serialization for the embedded server
  - `windows-sys` (`MIT` / `Apache-2.0`) — Win32 API bindings for `dxgi.dll`
- **Optional Python Script Dependencies** *(only for `scripts/extract-event-art.py`)*:
  - `Pillow` (`MIT-CMU`) and `texture2ddecoder` (`MIT`) for decoding cooked UE4 `UTexture2D` textures from the user's own `.pak` file.

---

## Disclaimer

For personal archival, research, and preservation use. You must supply your own legal game dump; no copyrighted game assets are distributed in this repository or its releases.
