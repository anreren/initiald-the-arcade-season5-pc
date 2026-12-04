# IDAC Season 5 Reimagined — Phase 1 Implementation Plan

**Goal:** Build `dxgi.dll` (native x64 Rust DLL loaded automatically by `GameProject-Win64-Shipping.exe`) providing physics-aware **Street Stage-style Smooth Steering** hooked into `IndRun.dll`, dedicated **Controller / Keyboard / Wheel** input modes, **Quick Race Restart**, and a **DirectX 11 In-Game PC Settings & Telemetry Overlay** (`F1` toggle).

**Architecture:**
- `src/proxy.rs`: Transparent `dxgi.dll` proxy forwarding all DXGI exports to `C:\Windows\System32\dxgi.dll`.
- `src/config.rs`: Persistent settings (`idac-reimagined.toml`), input modes (`Controller`, `Keyboard`, `Wheel`, `Raw`), sliders, and thread-safe shared state.
- `src/steering.rs`: Pure, unit-tested physics-aware Smooth Steering engine:
  - `Controller` mode: real speed-sensitive steering lock (read from `IndRun.dll`), zero turn-in delay, smooth anti-jitter, and slip/drift-based countersteer assist.
  - `Keyboard` mode: speed-sensitive progressive ramp with instant opposite-key countersteer and fast center return.
  - `Wheel` mode: 1:1 passthrough with optional lock scale.
  - `Raw` mode: untouched passthrough.
- `src/indrun.rs`: Dynamic `IndRun.dll` discovery, safe `VirtualQuery`-guarded telemetry reader (race state, speed km/h, velocity/slip angle, drift flags), inline x64 detour hooks on `SetSteer` (`+0x5efe0`), `SetAccel` (`+0x5ef80`), `SetBrake` (`+0x5efb0`), `OnTick` (`+0x5e930`), plus `Pause`/`TimerPause`/`RestartRace` wrappers and #23 anti-tamper patch verification.
- `src/overlay.rs`: Dummy-device `IDXGISwapChain::Present` & `ResizeBuffers` hook + pure-Rust D3D11 immediate-mode 2D renderer (embedded 8x8 crisp bitmap font + D3DCompile shader) drawing the `F1` PC Settings Menu and optional live Telemetry HUD, with full D3D11 state save/restore so UE4 rendering is untouched.
- `scripts/install.ps1` & `scripts/uninstall.ps1`: Builds release `dxgi.dll` and deploys it to `%LOCALAPPDATA%\rea-initiald\wal\run\alls\initial-d-the-arcade-season-5\App\DAC\WindowsNoEditor\GameProject\Binaries\Win64\dxgi.dll` (zero changes to `E:\IDACS5\`).

**Tech Stack:** Rust (`x86_64-pc-windows-msvc`, `windows-sys` for Win32/DXGI/D3D11/D3DCompiler), PowerShell.
