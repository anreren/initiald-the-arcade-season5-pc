# Design: IDACS5 PC — Phase 2 (Embedded Offline Server: Events, Teams & Unlocks)

## 1. Motivation & Problem
The default embedded server in `wal_alls.dll` (`idac.rs`) was built primarily to let the game boot and save basic races. In **Season 5 (`310`)**:
- **Offline events are disabled:** `battle_gift_event_master`, `round_event`, `stamp_info`, `collabo_id`, `timetrial_event_data`, and `league_rewards` return empty/0.
- **Teams do not persist:** `Team/CreateTeam` returns `team_id: 0` and discards the team on exit.
- **No local event/collab configuration:** there is no easy way to toggle collabs, expansion modes, or offline events without running an external server.

**Phase 2 Goal:** Embed a lightweight **local HTTP server in Rust inside `dxgi.dll`** (`127.0.0.1:18310`, zero external processes) that stays 100% compatible with existing saves (`saves/ta5/idac/1000000001.json`) and unlocks Season 5 offline features.

## 2. Architecture (Enriching Proxy Embedded in `dxgi.dll`)

```text
GameProject-Win64-Shipping.exe
   │  WS2_32.dll!connect / WSAConnect IAT hook (192.168.158.254:80 -> 127.0.0.1:18310)
   ▼
Embedded HTTP Server inside dxgi.dll (127.0.0.1:18310)
   ├── Handles directly:
   │     • Team/*                   -> persistent local teams in Y:\idac\teams.json
   │     • initiald-matching/*      -> Phase 3 Radmin VPN / LAN matchmaking
   │
   └── Proxies to wal_alls (127.0.0.1:<WAL_PORT+104>) and enriches responses:
         • Boot/GetConfigData       -> unlocks PvE Theory, Stamp, Battle Gift, Round, Time Trial,
         │                             Expansion/Collab modes, Echo/Ping endpoints, disconnect_offset
         • User/GetData             -> injects persisted team_info, stamp_event_data, expansion progress
         • Login/*, Factory/*, TimeTrial/*, Theory/*, Advertise/*, Log/*
           (preserves existing saves with zero risk of JSON corruption)
```

## 3. Configuration (`idac-server.toml`)
Stored at `%LOCALAPPDATA%\rea-initiald\idac-server.toml` (auto-created on first run, managed via `idacs5-launcher.exe`):
- **Active Offline Events:** Play Stamp / Collab Rally, Battle Gift, Round Event, Time Trial Event, League Rewards.
- **Collabo & Expansion Selector:** 15 Season 5 `EEventCollaboType` collabs, Kaiji (`03_SOZO`), Touhou / Taiken (`04_TAIKEN`), and Special Mode options.
- **Persistent Local Teams (`Y:\idac\teams.json`):** create/update/leave teams with persisted name, sticker, and points.
- **Normal Progression vs. Sandbox Mode (`sandbox_free_tickets = false` by default).**

## 4. Verification
- Rust unit & end-to-end tests covering HTTP routing, `GetConfigData` enrichment, `Team/*` persistence, `events.json` persistence, and Host/Client matchmaking.
- Live verification in Season 5 via `GameProject.log` and `idacs5-pc.log`.
