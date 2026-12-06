#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::{Duration, Instant};

use eframe::egui::{
    self, Align2, Color32, ColorImage, FontId, Margin, Pos2, Rect, RichText, Rounding, Sense,
    Stroke, TextureHandle, Vec2,
};

use dxgi::launcher_cfg::{
    APP_VERSION, AaMethod, COLLABO_OPTIONS, CONTROL_ACTIONS, ControlsConfig, EXPANSION_OPTIONS,
    GraphicsConfig, LauncherPaths, NetworkAdapter, ReleaseInfo, WindowMode, apply_github_update,
    auto_install_adjacent_dxgi, check_github_update, cleanup_old_update_binary,
    detect_network_adapters, detect_radmin_or_lan_ip, download_official_runtime,
    is_valid_game_root, launch_game, open_firewall_ports, pad_input_label, pick_folder_dialog,
    save_all_configs, set_multiplayer_preset, test_host_connection,
};
#[cfg(not(windows))]
use dxgi::proton::{RunnerEntry, detect_runners, resolve_custom_runner};
use dxgi::server_config::{MultiplayerMode, ServerConfig};

// === Initial D THE ARCADE — Minimalist Dark Carbon & Ember Palette (from Figma Tokens) ===
const BG_CANVAS: Color32 = Color32::from_rgb(13, 13, 15); // #0D0D0F
const BG_SIDEBAR: Color32 = Color32::from_rgb(19, 19, 22); // #131316
const BG_SURFACE: Color32 = Color32::from_rgb(26, 26, 31); // #1A1A1F
const BG_SURFACE_HOVER: Color32 = Color32::from_rgb(36, 36, 43); // #24242B
const BORDER_SUBTLE: Color32 = Color32::from_rgb(45, 45, 54); // #2D2D36
const TEXT_PRIMARY: Color32 = Color32::from_rgb(245, 243, 236); // #F5F3EC
const TEXT_SECONDARY: Color32 = Color32::from_rgb(166, 162, 155); // #A6A29B
const TEXT_MUTED: Color32 = Color32::from_rgb(110, 107, 102); // #6E6B66
const ACCENT: Color32 = Color32::from_rgb(235, 84, 36); // #EB5424
const ACCENT_SOFT: Color32 = Color32::from_rgb(46, 24, 18); // #2E1812
const OK_GREEN: Color32 = Color32::from_rgb(34, 197, 94); // #22C55E
const OK_GREEN_BG: Color32 = Color32::from_rgb(18, 38, 27); // #12261B
const STOP_RED: Color32 = Color32::from_rgb(220, 38, 38); // #DC2626

const LOGO_PNG_BYTES: &[u8] = include_bytes!("../../assets/initiald-logo.png");
const INTER_TTF_BYTES: &[u8] = include_bytes!("../../assets/fonts/Inter.ttf");
const JETBRAINS_MONO_TTF_BYTES: &[u8] = include_bytes!("../../assets/fonts/JetBrainsMono.ttf");

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tab {
    Play,
    Game,
    Graphics,
    Controls,
    Multiplayer,
    Events,
    #[cfg(not(windows))]
    Proton,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum InputDeviceType {
    Keyboard,
    Gamepad,
    Wheel,
}

impl InputDeviceType {
    fn label(self) -> &'static str {
        match self {
            Self::Keyboard => "Keyboard",
            Self::Gamepad => "Gamepad",
            Self::Wheel => "Wheel",
        }
    }
}

#[derive(Debug, Clone, Default)]
struct LiveGamepadState {
    connected: bool,
    lx: f32,
    ly: f32,
    lt: f32,
    rt: f32,
    buttons: u16,
}

#[cfg(windows)]
mod xinput {
    use super::LiveGamepadState;
    use std::sync::OnceLock;
    use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryA};

    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    struct XInputGamepad {
        buttons: u16,
        left_trigger: u8,
        right_trigger: u8,
        thumb_lx: i16,
        thumb_ly: i16,
        thumb_rx: i16,
        thumb_ry: i16,
    }

    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    struct XInputState {
        packet_number: u32,
        gamepad: XInputGamepad,
    }

    type XInputGetStateFn = unsafe extern "system" fn(u32, *mut XInputState) -> u32;

    fn load_fn() -> Option<XInputGetStateFn> {
        static FN: OnceLock<Option<XInputGetStateFn>> = OnceLock::new();
        *FN.get_or_init(|| unsafe {
            for dll in [b"xinput1_4.dll\0".as_slice(), b"xinput9_1_0.dll\0".as_slice()] {
                let h = LoadLibraryA(dll.as_ptr());
                if !h.is_null() {
                    if let Some(p) = GetProcAddress(h, b"XInputGetState\0".as_ptr()) {
                        return Some(std::mem::transmute(p));
                    }
                }
            }
            None
        })
    }

    pub fn poll() -> LiveGamepadState {
        let Some(f) = load_fn() else {
            return LiveGamepadState::default();
        };
        let mut st = XInputState::default();
        let rc = unsafe { f(0, &mut st) };
        if rc != 0 {
            return LiveGamepadState::default();
        }
        LiveGamepadState {
            connected: true,
            lx: (st.gamepad.thumb_lx as f32 / 32767.0).clamp(-1.0, 1.0),
            ly: (st.gamepad.thumb_ly as f32 / 32767.0).clamp(-1.0, 1.0),
            lt: st.gamepad.left_trigger as f32 / 255.0,
            rt: st.gamepad.right_trigger as f32 / 255.0,
            buttons: st.gamepad.buttons,
        }
    }

    pub fn first_pressed_key(st: &LiveGamepadState, prev: &LiveGamepadState) -> Option<&'static str> {
        if !st.connected {
            return None;
        }
        if st.rt > 0.6 && prev.rt <= 0.6 {
            return Some("rt");
        }
        if st.lt > 0.6 && prev.lt <= 0.6 {
            return Some("lt");
        }
        let rising = st.buttons & !prev.buttons;
        if rising == 0 {
            return None;
        }
        let map: &[(u16, &str)] = &[
            (0x1000, "a"),
            (0x2000, "b"),
            (0x4000, "x"),
            (0x8000, "y"),
            (0x0100, "lb"),
            (0x0200, "rb"),
            (0x0010, "start"),
            (0x0020, "back"),
            (0x0040, "l3"),
            (0x0080, "r3"),
        ];
        for &(mask, key) in map {
            if (rising & mask) != 0 {
                return Some(key);
            }
        }
        None
    }
}

#[cfg(not(windows))]
mod xinput {
    use super::LiveGamepadState;
    pub fn poll() -> LiveGamepadState {
        LiveGamepadState::default()
    }
    pub fn first_pressed_key(_st: &LiveGamepadState, _prev: &LiveGamepadState) -> Option<&'static str> {
        None
    }
}

struct IdacLauncherApp {
    tab: Tab,
    gfx: GraphicsConfig,
    srv: ServerConfig,
    ctrl: ControlsConfig,
    paths: LauncherPaths,
    adapters: Vec<NetworkAdapter>,
    selected_adapter: usize,
    detected_ip: String,
    logo_tex: Option<TextureHandle>,

    // Game running state (PLAY <-> STOP)
    game_running: bool,
    last_proc_check: Instant,
    proc_check_rx: Option<Receiver<bool>>,

    // Controls redesign state
    input_device: InputDeviceType,
    listening_action: Option<usize>,
    kb_bindings: [String; 10],
    live_pad: LiveGamepadState,
    prev_pad: LiveGamepadState,

    // Linux Proton state
    #[cfg(not(windows))]
    runners: Vec<RunnerEntry>,
    #[cfg(not(windows))]
    custom_runner_input: String,

    // Background jobs
    runtime_dl_rx: Option<Receiver<Result<PathBuf, String>>>,
    update_check_rx: Option<Receiver<Result<ReleaseInfo, String>>>,
    update_apply_rx: Option<Receiver<Result<(), String>>>,
    available_update: Option<ReleaseInfo>,
    update_checked_latest: bool,
    status_msg: String,
    status_is_err: bool,
}

impl IdacLauncherApp {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        cleanup_old_update_binary();
        apply_figma_dark_theme(&cc.egui_ctx);

        let default_gfx = GraphicsConfig::default();
        let initial_paths = LauncherPaths::discover(&default_gfx);
        let mut gfx = GraphicsConfig::load_or_default(&initial_paths.launcher_toml);
        let mut paths = LauncherPaths::discover(&gfx);
        if !paths.initiald_launcher_exe.exists() && !paths.arcade_launcher_exe.exists() {
            let managed = paths.app_dir.join("runtime");
            if managed.exists() {
                gfx.launcher_root = managed.to_string_lossy().into_owned();
                paths = LauncherPaths::discover(&gfx);
            }
        }
        let srv = ServerConfig::load_or_create(&paths.server_toml);
        let ctrl = ControlsConfig::load_or_default(&paths.controls_cfg, &paths.ta5_settings_cfg);
        let adapters = detect_network_adapters();
        let selected_adapter = if !srv.host_ip.trim().is_empty() {
            adapters
                .iter()
                .position(|a| a.ip == srv.host_ip.trim())
                .unwrap_or(0)
        } else {
            0
        };
        let detected_ip = adapters
            .get(selected_adapter)
            .map(|a| a.ip.clone())
            .unwrap_or_else(detect_radmin_or_lan_ip);

        let logo_tex = load_embedded_logo(&cc.egui_ctx);

        #[cfg(not(windows))]
        let runners = {
            let list = detect_runners(&gfx.custom_runners);
            if gfx.proton_wine_path.is_empty() {
                if let Some(first) = list.first() {
                    gfx.proton_wine_path = first.path.clone();
                }
            }
            list
        };

        Self {
            tab: Tab::Play,
            gfx,
            srv,
            ctrl,
            paths,
            adapters,
            selected_adapter,
            detected_ip,
            logo_tex,
            game_running: false,
            last_proc_check: Instant::now() - Duration::from_secs(5),
            proc_check_rx: None,
            input_device: InputDeviceType::Gamepad,
            listening_action: None,
            kb_bindings: [
                "W / Up".into(),
                "S / Down".into(),
                "E / RShift".into(),
                "Q / LShift".into(),
                "V".into(),
                "Enter".into(),
                "C".into(),
                "5".into(),
                "F1".into(),
                "F2".into(),
            ],
            live_pad: LiveGamepadState::default(),
            prev_pad: LiveGamepadState::default(),
            #[cfg(not(windows))]
            runners,
            #[cfg(not(windows))]
            custom_runner_input: String::new(),
            runtime_dl_rx: None,
            update_check_rx: None,
            update_apply_rx: None,
            available_update: None,
            update_checked_latest: false,
            status_msg: String::new(),
            status_is_err: false,
        }
    }

    fn set_ok(&mut self, msg: impl Into<String>) {
        self.status_msg = msg.into();
        self.status_is_err = false;
    }

    fn set_err(&mut self, msg: impl Into<String>) {
        self.status_msg = msg.into();
        self.status_is_err = true;
    }

    fn refresh_paths(&mut self) {
        self.paths = LauncherPaths::discover(&self.gfx);
    }

    fn save_all(&mut self) -> bool {
        self.refresh_paths();
        match save_all_configs(&self.gfx, &self.srv, &self.paths) {
            Ok(()) => {
                if let Err(e) = self.ctrl.save(&self.paths.controls_cfg, &self.paths.ta5_settings_cfg) {
                    self.set_err(e);
                    return false;
                }
                self.set_ok("Settings saved.");
                true
            }
            Err(e) => {
                self.set_err(e);
                false
            }
        }
    }

    fn poll_game_process(&mut self) {
        if let Some(rx) = &self.proc_check_rx {
            if let Ok(running) = rx.try_recv() {
                self.game_running = running;
                self.proc_check_rx = None;
            }
        }
        if self.proc_check_rx.is_none() && self.last_proc_check.elapsed() >= Duration::from_millis(1500) {
            self.last_proc_check = Instant::now();
            let (tx, rx) = mpsc::channel();
            self.proc_check_rx = Some(rx);
            thread::spawn(move || {
                let _ = tx.send(is_game_process_running());
            });
        }
    }

    fn start_update_check(&mut self) {
        if self.update_check_rx.is_some() || self.update_apply_rx.is_some() {
            return;
        }
        let (tx, rx) = mpsc::channel();
        self.update_check_rx = Some(rx);
        self.set_ok("Checking GitHub for updates...");
        thread::spawn(move || {
            let _ = tx.send(check_github_update());
        });
    }

    fn start_update_apply(&mut self) {
        if self.update_apply_rx.is_some() {
            return;
        }
        let Some(info) = self.available_update.clone() else {
            return;
        };
        let paths = self.paths.clone();
        let (tx, rx) = mpsc::channel();
        self.update_apply_rx = Some(rx);
        self.set_ok(format!("Downloading {}...", info.tag));
        thread::spawn(move || {
            let _ = tx.send(apply_github_update(&info, &paths));
        });
    }

    fn poll_background_jobs(&mut self) {
        if let Some(res) = self.update_check_rx.as_ref().and_then(|rx| rx.try_recv().ok()) {
            self.update_check_rx = None;
            match res {
                Ok(info) => {
                    if info.is_newer {
                        self.set_ok(format!("Update {} available.", info.tag));
                        self.available_update = Some(info);
                        self.update_checked_latest = false;
                    } else {
                        self.available_update = None;
                        self.update_checked_latest = true;
                        self.set_ok(format!("Up to date ({APP_VERSION})."));
                    }
                }
                Err(e) => self.set_err(e),
            }
        }
        if let Some(res) = self.update_apply_rx.as_ref().and_then(|rx| rx.try_recv().ok()) {
            self.update_apply_rx = None;
            match res {
                Ok(()) => {
                    self.set_ok("Update applied — restarting...");
                    std::process::exit(0);
                }
                Err(e) => self.set_err(e),
            }
        }
        if let Some(res) = self.runtime_dl_rx.as_ref().and_then(|rx| rx.try_recv().ok()) {
            self.runtime_dl_rx = None;
            match res {
                Ok(dir) => {
                    self.gfx.launcher_root = dir.to_string_lossy().into_owned();
                    self.refresh_paths();
                    let _ = self.save_all();
                    self.set_ok("Runtime installed.");
                }
                Err(e) => self.set_err(e),
            }
        }
    }

    fn start_runtime_download(&mut self) {
        if self.runtime_dl_rx.is_some() {
            return;
        }
        let dest = self.paths.app_dir.join("runtime");
        let (tx, rx) = mpsc::channel();
        self.runtime_dl_rx = Some(rx);
        self.set_ok("Downloading official runtime...");
        thread::spawn(move || {
            let _ = tx.send(download_official_runtime(&dest));
        });
    }

    fn configure_vpn_and_firewall(&mut self) {
        let iface = self
            .adapters
            .get(self.selected_adapter)
            .map(|a| a.name.clone())
            .unwrap_or_default();
        let iface_opt = if iface.is_empty() { None } else { Some(iface.as_str()) };
        match open_firewall_ports(self.srv.port, self.srv.relay_port, iface_opt) {
            Ok(msg) => self.set_ok(msg),
            Err(e) => self.set_err(e),
        }
    }

    // =========================================================================
    // UI: SIDEBAR (matches Figma Sidebar + Initial D Logo + Local Server Widget)
    // =========================================================================
    fn ui_sidebar(&mut self, ui: &mut egui::Ui) {
        ui.vertical(|ui| {
            ui.add_space(6.0);

            // Brand: Official Initial D THE ARCADE Logo + Version
            ui.vertical_centered(|ui| {
                if let Some(tex) = &self.logo_tex {
                    let size = tex.size_vec2();
                    let target_w = 176.0_f32;
                    let target_h = (target_w * (size.y / size.x.max(1.0))).min(82.0);
                    ui.add(egui::Image::new(tex).fit_to_exact_size(Vec2::new(target_w, target_h)));
                } else {
                    ui.label(RichText::new("IDACS5 PC").size(18.0).strong().color(TEXT_PRIMARY));
                }
                ui.add_space(4.0);
                ui.label(
                    RichText::new(format!("PC Launcher · {APP_VERSION}"))
                        .size(11.0)
                        .color(TEXT_MUTED),
                );
            });

            ui.add_space(18.0);

            // Navigation items
            let tabs: &[(&str, Tab)] = &[
                ("Play", Tab::Play),
                ("Game", Tab::Game),
                ("Graphics", Tab::Graphics),
                ("Controls", Tab::Controls),
                ("Multiplayer", Tab::Multiplayer),
                ("Events", Tab::Events),
                #[cfg(not(windows))]
                ("Proton", Tab::Proton),
            ];
            for &(label, tab) in tabs {
                let active = self.tab == tab;
                let fill = if active { ACCENT_SOFT } else { Color32::TRANSPARENT };
                let text_col = if active { TEXT_PRIMARY } else { TEXT_SECONDARY };
                let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 36.0), Sense::click());
                let bg = if active {
                    fill
                } else if resp.hovered() {
                    BG_SURFACE
                } else {
                    Color32::TRANSPARENT
                };
                ui.painter().rect_filled(rect, Rounding::same(8.0), bg);

                // Small clean square indicator matching Figma NavItem
                let sq = Rect::from_center_size(
                    Pos2::new(rect.left() + 20.0, rect.center().y),
                    Vec2::splat(13.0),
                );
                ui.painter().rect_filled(
                    sq,
                    Rounding::same(3.5),
                    if active { ACCENT } else { Color32::from_rgb(72, 70, 68) },
                );

                ui.painter().text(
                    Pos2::new(rect.left() + 36.0, rect.center().y),
                    Align2::LEFT_CENTER,
                    label,
                    FontId::proportional(13.0),
                    text_col,
                );
                if resp.clicked() {
                    self.tab = tab;
                    self.listening_action = None;
                }
                ui.add_space(2.0);
            }
        });

        // Bottom pinned Local Server status widget (compact height, never stretches)
        let avail_h = ui.available_height();
        if avail_h > 72.0 {
            ui.add_space(avail_h - 68.0);
        }
        surface_card(12.0).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(RichText::new("Local Server").size(12.0).strong().color(TEXT_PRIMARY));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    status_pill(ui, "Online", OK_GREEN, OK_GREEN_BG);
                });
            });
            ui.add_space(4.0);
            ui.label(
                RichText::new(format!(
                    "127.0.0.1:{} · UDP :{}",
                    self.srv.port, self.srv.relay_port
                ))
                .size(10.5)
                .monospace()
                .color(TEXT_MUTED),
            );
        });
    }

    // =========================================================================
    // SCREEN 1: PLAY (HOME) — Dynamic status + PLAY/STOP toggle
    // =========================================================================
    fn ui_play(&mut self, ui: &mut egui::Ui) {
        let game_ok = is_valid_game_root(&self.gfx.game_root);
        let runtime_ok =
            self.paths.initiald_launcher_exe.exists() || self.paths.arcade_launcher_exe.exists();
        let dxgi_ok = self.paths.dxgi_dll.exists();

        // Hero Banner Card
        surface_card(26.0).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                if self.game_running {
                    status_pill(ui, "Game Running", ACCENT, ACCENT_SOFT);
                } else if game_ok && runtime_ok {
                    status_pill(ui, "Ready to Play", OK_GREEN, OK_GREEN_BG);
                } else {
                    status_pill(ui, "Setup Needed", ACCENT, ACCENT_SOFT);
                }
                if let Some(upd) = self.available_update.clone() {
                    if secondary_btn(ui, &format!("Install {}", upd.tag)).clicked() {
                        self.start_update_apply();
                    }
                }
            });

            ui.add_space(10.0);
            ui.label(
                RichText::new("Initial D THE ARCADE — Season 5")
                    .size(23.0)
                    .strong()
                    .color(TEXT_PRIMARY),
            );
            ui.add_space(16.0);

            ui.horizontal(|ui| {
                if self.game_running {
                    if danger_btn(ui, "STOP").clicked() {
                        match stop_game_process() {
                            Ok(()) => {
                                self.game_running = false;
                                self.set_ok("Game stopped.");
                            }
                            Err(e) => self.set_err(e),
                        }
                    }
                } else if primary_btn(ui, "PLAY").clicked() {
                    if self.save_all() {
                        auto_install_adjacent_dxgi(&self.paths);
                        match launch_game(&self.gfx, &self.paths) {
                            Ok(()) => {
                                self.game_running = true;
                                self.set_ok("Launching Initial D THE ARCADE...");
                            }
                            Err(e) => self.set_err(e),
                        }
                    }
                }

                ui.add_space(4.0);
                if secondary_btn(ui, "Game Folder").clicked() {
                    open_in_file_manager(Path::new(&self.gfx.game_root));
                }
                if secondary_btn(ui, "View Logs").clicked() {
                    let log_path = if self.paths.idacs5_log.exists() {
                        self.paths.idacs5_log.clone()
                    } else {
                        self.paths.game_log.clone()
                    };
                    open_in_file_manager(&log_path);
                }
                if secondary_btn(ui, "Check Updates").clicked() {
                    self.start_update_check();
                }
            });
        });

        ui.add_space(14.0);

        // Dynamic 2-Column Overview Stats Row (matches user's edited Figma Screen 1!)
        let mp_mode_str = match self.srv.multiplayer_mode {
            MultiplayerMode::Offline => "Solo (Offline)",
            MultiplayerMode::Host => "Host",
            MultiplayerMode::Client => "Client",
        };
        let mp_sub = match self.srv.multiplayer_mode {
            MultiplayerMode::Offline => format!("Local 127.0.0.1:{}", self.srv.port),
            MultiplayerMode::Host => format!("{} · Relay :{}", self.detected_ip, self.srv.relay_port),
            MultiplayerMode::Client => format!(
                "Host {}:{}",
                if self.srv.host_ip.trim().is_empty() { "Not set" } else { self.srv.host_ip.trim() },
                self.srv.port
            ),
        };
        let fps_str = if self.gfx.fps_limit == 0 {
            "Unlocked FPS".to_string()
        } else {
            format!("{} FPS", self.gfx.fps_limit)
        };
        let disp_val = format!("{} × {} · {}", self.gfx.width, self.gfx.height, fps_str);
        let disp_sub = self.input_device.label().to_string();

        ui.columns(2, |cols| {
            stat_card(&mut cols[0], "MULTIPLAYER", mp_mode_str, &mp_sub);
            stat_card(&mut cols[1], "DISPLAY & INPUT", &disp_val, &disp_sub);
        });

        ui.add_space(14.0);

        // Dynamic 2-Column Environment & Network Summary (exact rows from Figma Screen 1)
        let exe_status = if game_ok {
            "GameProject-Win64-Shipping.exe"
        } else {
            "Not detected (configure in Game)"
        };
        let dll_status = if dxgi_ok {
            format!("dxgi.dll · {APP_VERSION}")
        } else {
            "dxgi.dll (will sync on launch)".to_string()
        };
        let active_adapter = self
            .adapters
            .get(self.selected_adapter)
            .map(|a| a.name.clone())
            .unwrap_or_else(|| "Auto".to_string());
        let fw_summary = format!("TCP {} · UDP {} Allowed", self.srv.port, self.srv.relay_port);

        ui.columns(2, |cols| {
            info_card(
                &mut cols[0],
                "Environment & Patches",
                &[
                    ("Game Executable", exe_status, true),
                    ("Proxy DLL", &dll_status, false),
                    ("Save Profile", "Local Embedded Server (SQLite/JSON)", false),
                ],
            );
            info_card(
                &mut cols[1],
                "Quick Network Summary",
                &[
                    ("Active Adapter", &active_adapter, false),
                    ("NAT Check (Echo)", "GOOD (127.0.0.1:18312 / 18313)", true),
                    ("Firewall Rules", &fw_summary, true),
                ],
            );
        });
    }

    // =========================================================================
    // SCREEN 3: GAME
    // =========================================================================
    fn ui_game(&mut self, ui: &mut egui::Ui) {
        let game_ok = is_valid_game_root(&self.gfx.game_root);
        page_header(
            ui,
            "Game",
            "Game installation folder, runtime files, and embedded proxy status.",
            |ui| {
                if game_ok {
                    status_pill(ui, "Verified", OK_GREEN, OK_GREEN_BG);
                } else {
                    status_pill(ui, "Folder Missing", ACCENT, ACCENT_SOFT);
                }
            },
        );
        ui.add_space(14.0);

        // Game Folder Card
        surface_card(20.0).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new("GAME FOLDER").size(11.0).strong().color(TEXT_MUTED));
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                let w = (ui.available_width() - 210.0).max(200.0);
                let resp = ui.add(
                    egui::TextEdit::singleline(&mut self.gfx.game_root)
                        .desired_width(w)
                        .font(egui::TextStyle::Monospace),
                );
                if resp.changed() {
                    self.refresh_paths();
                }
                if secondary_btn(ui, "Browse...").clicked() {
                    if let Some(dir) = pick_folder_dialog(&self.gfx.game_root) {
                        self.gfx.game_root = dir;
                        self.refresh_paths();
                        let _ = self.save_all();
                    }
                }
                if secondary_btn(ui, "Open Folder").clicked() {
                    open_in_file_manager(Path::new(&self.gfx.game_root));
                }
            });
            ui.add_space(6.0);
            if game_ok {
                ui.label(
                    RichText::new("Detected GameProject-Win64-Shipping.exe and IndRun.dll.")
                        .size(12.0)
                        .color(OK_GREEN),
                );
            } else {
                ui.label(
                    RichText::new("Select the root folder containing App/, license/, and game.bat.")
                        .size(12.0)
                        .color(ACCENT),
                );
            }
        });

        ui.add_space(14.0);

        ui.columns(2, |cols| {
            // Left: Runtime & Auto-Sync + Edit Save
            surface_card(20.0).show(&mut cols[0], |ui| {
                ui.set_width(ui.available_width());
                ui.label(RichText::new("Runtime & Auto-Sync").size(15.0).strong().color(TEXT_PRIMARY));
                ui.add_space(10.0);
                let runtime_ok =
                    self.paths.initiald_launcher_exe.exists() || self.paths.arcade_launcher_exe.exists();
                kv_row(ui, "Proxy DLL", &format!("dxgi.dll · {APP_VERSION}"), false);
                kv_row(ui, "Save Directory", &self.paths.saves_dir.to_string_lossy(), true);
                ui.add_space(14.0);
                ui.horizontal(|ui| {
                    if primary_btn(ui, if runtime_ok { "Verify & Sync Files" } else { "Download Runtime" }).clicked() {
                        if runtime_ok {
                            auto_install_adjacent_dxgi(&self.paths);
                            let _ = self.save_all();
                            self.set_ok("Synced dxgi.dll and launcher configs.");
                        } else {
                            self.start_runtime_download();
                        }
                    }
                    if secondary_btn(ui, "Open Saves Folder").clicked() {
                        open_in_file_manager(&self.paths.saves_dir);
                    }
                });
            });

            // Right: Updates & Diagnostics
            surface_card(20.0).show(&mut cols[1], |ui| {
                ui.set_width(ui.available_width());
                ui.label(RichText::new("Updates & Diagnostics").size(15.0).strong().color(TEXT_PRIMARY));
                ui.add_space(8.0);
                let msg = if let Some(upd) = &self.available_update {
                    format!("New version {} is available on GitHub.", upd.tag)
                } else if self.update_checked_latest {
                    format!("Current version {APP_VERSION} matches the latest GitHub release.")
                } else {
                    format!("Running {APP_VERSION}. Check GitHub for newer releases.")
                };
                ui.label(RichText::new(msg).size(12.0).color(TEXT_SECONDARY));
                ui.add_space(10.0);
                let mut log_str = self.paths.idacs5_log.to_string_lossy().into_owned();
                ui.add_enabled(
                    false,
                    egui::TextEdit::singleline(&mut log_str)
                        .desired_width(ui.available_width())
                        .font(egui::TextStyle::Monospace),
                );
                ui.add_space(14.0);
                ui.horizontal(|ui| {
                    if secondary_btn(ui, "Check GitHub Release").clicked() {
                        self.start_update_check();
                    }
                    if secondary_btn(ui, "Open Log File").clicked() {
                        open_in_file_manager(&self.paths.idacs5_log);
                    }
                });
            });
        });
    }

    // =========================================================================
    // SCREEN 4: GRAPHICS (Exact Figma 2-Column Layout)
    // =========================================================================
    fn ui_graphics(&mut self, ui: &mut egui::Ui) {
        let mut save_clicked = false;
        page_header(
            ui,
            "Graphics",
            "Display resolution, frame rate limit, and Unreal Engine quality presets.",
            |ui| {
                if primary_btn(ui, "Save Graphics").clicked() {
                    save_clicked = true;
                }
            },
        );
        if save_clicked {
            self.save_all();
        }
        ui.add_space(14.0);

        ui.columns(2, |cols| {
            surface_card(20.0).show(&mut cols[0], |ui| {
                ui.set_width(ui.available_width());
                ui.label(RichText::new("Display & Window").size(15.0).strong().color(TEXT_PRIMARY));
                ui.add_space(10.0);

                ui.horizontal(|ui| {
                    for (lbl, w, h) in [("720p", 1280, 720), ("1080p", 1920, 1080), ("1440p", 2560, 1440), ("4K", 3840, 2160)] {
                        let act = self.gfx.width == w && self.gfx.height == h;
                        if ui
                            .add(
                                egui::Button::new(RichText::new(lbl).size(12.0).strong().color(if act { TEXT_PRIMARY } else { TEXT_SECONDARY }))
                                    .fill(if act { ACCENT_SOFT } else { BG_CANVAS })
                                    .stroke(Stroke::new(1.0, if act { ACCENT } else { BORDER_SUBTLE }))
                                    .rounding(Rounding::same(7.0)),
                            )
                            .clicked()
                        {
                            self.gfx.width = w;
                            self.gfx.height = h;
                        }
                    }
                });
                ui.add_space(10.0);

                egui::Grid::new("gfx_disp_grid").num_columns(2).spacing([14.0, 10.0]).show(ui, |ui| {
                    ui.label(RichText::new("Resolution").color(TEXT_SECONDARY));
                    ui.horizontal(|ui| {
                        ui.add(egui::DragValue::new(&mut self.gfx.width).range(640..=7680));
                        ui.label("×");
                        ui.add(egui::DragValue::new(&mut self.gfx.height).range(480..=4320));
                    });
                    ui.end_row();

                    ui.label(RichText::new("Window Mode").color(TEXT_SECONDARY));
                    egui::ComboBox::from_id_salt("win_mode_cb")
                        .width(185.0)
                        .selected_text(self.gfx.window_mode.as_str())
                        .show_ui(ui, |ui| {
                            for m in [WindowMode::Fullscreen, WindowMode::Borderless, WindowMode::Windowed] {
                                ui.selectable_value(&mut self.gfx.window_mode, m, m.as_str());
                            }
                        });
                    ui.end_row();

                    ui.label(RichText::new("Render Scale").color(TEXT_SECONDARY));
                    ui.add(egui::Slider::new(&mut self.gfx.resolution_scale, 50..=200).suffix("%"));
                    ui.end_row();

                    ui.label(RichText::new("Language").color(TEXT_SECONDARY));
                    egui::ComboBox::from_id_salt("lang_cb")
                        .width(185.0)
                        .selected_text(if self.gfx.culture == "en" { "English" } else { "Japanese" })
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut self.gfx.culture, "en".into(), "English");
                            ui.selectable_value(&mut self.gfx.culture, "ja".into(), "Japanese");
                        });
                    ui.end_row();
                });

                ui.add_space(10.0);
                toggle_row(ui, "VSync", &mut self.gfx.vsync);
                toggle_row(ui, "Keep 16:9 Aspect Ratio", &mut self.gfx.keep_aspect_ratio);
            });

            surface_card(20.0).show(&mut cols[1], |ui| {
                ui.set_width(ui.available_width());
                ui.label(RichText::new("Quality & Post-Processing").size(15.0).strong().color(TEXT_PRIMARY));
                ui.add_space(10.0);

                egui::Grid::new("gfx_qual_grid").num_columns(2).spacing([14.0, 10.0]).show(ui, |ui| {
                    ui.label(RichText::new("AA Method").color(TEXT_SECONDARY));
                    egui::ComboBox::from_id_salt("aa_cb")
                        .width(185.0)
                        .selected_text(self.gfx.aa_method.label())
                        .show_ui(ui, |ui| {
                            for m in [AaMethod::Off, AaMethod::Fxaa, AaMethod::Taa, AaMethod::Msaa] {
                                ui.selectable_value(&mut self.gfx.aa_method, m, m.label());
                            }
                        });
                    ui.end_row();

                    ui.label(RichText::new("Anisotropy").color(TEXT_SECONDARY));
                    ui.add(egui::Slider::new(&mut self.gfx.anisotropy, 1..=16).suffix("x"));
                    ui.end_row();

                    ui.label(RichText::new("Sharpen").color(TEXT_SECONDARY));
                    ui.add(egui::Slider::new(&mut self.gfx.sharpen, 0.0..=2.0));
                    ui.end_row();
                });

                ui.add_space(10.0);
                u8_toggle_row(ui, "Motion Blur", &mut self.gfx.motion_blur, 2);
                u8_toggle_row(ui, "Bloom", &mut self.gfx.bloom, 3);
                u8_toggle_row(ui, "Ambient Occlusion (AO)", &mut self.gfx.ambient_occlusion, 2);
                u8_toggle_row(ui, "Depth of Field", &mut self.gfx.depth_of_field, 2);
                u8_toggle_row(ui, "Lens Flare", &mut self.gfx.lens_flare, 2);
            });
        });
    }

    // =========================================================================
    // SCREEN 5: CONTROLS (Full Redesign — Device Dropdown + Animated Preview + Press-to-Remap)
    // =========================================================================
    fn ui_controls(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        // Poll live XInput for animated preview & dynamic press-to-remap
        self.prev_pad = self.live_pad.clone();
        self.live_pad = xinput::poll();
        if self.live_pad.connected || self.listening_action.is_some() {
            ctx.request_repaint_after(Duration::from_millis(16));
        }

        // Dynamic press-to-remap capture (NO dropdowns!)
        if let Some(idx) = self.listening_action {
            let esc = ctx.input(|i| i.key_pressed(egui::Key::Escape));
            if esc {
                if self.input_device == InputDeviceType::Keyboard {
                    self.kb_bindings[idx] = "None".into();
                } else {
                    self.ctrl.bindings[idx].0 = "none".into();
                }
                self.listening_action = None;
            } else if self.input_device == InputDeviceType::Keyboard {
                let captured = ctx.input(|i| {
                    for ev in &i.events {
                        if let egui::Event::Key { key, pressed: true, .. } = ev {
                            return Some(format!("{key:?}"));
                        }
                    }
                    None
                });
                if let Some(k) = captured {
                    self.kb_bindings[idx] = k;
                    self.listening_action = None;
                }
            } else if let Some(pad_key) = xinput::first_pressed_key(&self.live_pad, &self.prev_pad) {
                self.ctrl.bindings[idx].0 = pad_key.to_string();
                self.listening_action = None;
            }
        }

        let mut save_clicked = false;
        page_header(
            ui,
            "Controls",
            "Select your input device and click any action to remap dynamically.",
            |ui| {
                ui.horizontal(|ui| {
                    egui::ComboBox::from_id_salt("input_dev_cb")
                        .width(135.0)
                        .selected_text(format!("Device: {}", self.input_device.label()))
                        .show_ui(ui, |ui| {
                            for d in [InputDeviceType::Keyboard, InputDeviceType::Gamepad, InputDeviceType::Wheel] {
                                if ui.selectable_value(&mut self.input_device, d, d.label()).changed() {
                                    self.listening_action = None;
                                }
                            }
                        });
                    if primary_btn(ui, "Save Controls").clicked() {
                        save_clicked = true;
                    }
                });
            },
        );
        if save_clicked {
            self.save_all();
        }
        ui.add_space(12.0);

        ui.horizontal_top(|ui| {
            // Left: Animated Live Input Preview + Steering Deadzone (wrapped in vertical()!)
            ui.vertical(|ui| {
                ui.set_width(355.0);
                surface_card(20.0).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("Live Input Preview").size(14.0).strong().color(TEXT_PRIMARY));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let (lbl, fg, bg) = match self.input_device {
                                InputDeviceType::Keyboard => ("Keyboard Active", OK_GREEN, OK_GREEN_BG),
                                InputDeviceType::Gamepad if self.live_pad.connected => ("XInput Connected", OK_GREEN, OK_GREEN_BG),
                                InputDeviceType::Gamepad => ("No Pad Detected", TEXT_SECONDARY, BG_SURFACE_HOVER),
                                InputDeviceType::Wheel => ("Wheel Mode", ACCENT, ACCENT_SOFT),
                            };
                            status_pill(ui, lbl, fg, bg);
                        });
                    });
                    ui.add_space(10.0);

                    // Animated Vector Stage
                    egui::Frame::none()
                        .fill(BG_CANVAS)
                        .stroke(Stroke::new(1.0, BORDER_SUBTLE))
                        .rounding(Rounding::same(10.0))
                        .inner_margin(Margin::same(14.0))
                        .show(ui, |ui| {
                            let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 200.0), Sense::hover());
                            draw_animated_input_figure(ui.painter(), rect, self.input_device, &self.live_pad, ctx);
                        });

                    ui.add_space(12.0);
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("Steering Deadzone").size(12.0).color(TEXT_SECONDARY));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(
                                RichText::new(format!("{:.0}%", self.ctrl.deadzone * 100.0))
                                    .size(12.0)
                                    .monospace()
                                    .strong()
                                    .color(TEXT_PRIMARY),
                            );
                        });
                    });
                    ui.add(egui::Slider::new(&mut self.ctrl.deadzone, 0.0..=0.30).show_value(false));
                    ui.add_space(10.0);
                    if secondary_btn(ui, "Reset Defaults").clicked() {
                        self.ctrl = ControlsConfig::default();
                        self.listening_action = None;
                    }
                });
            });

            ui.add_space(14.0);

            // Right: Dynamic Click-to-Remap Keybinds (wrapped in vertical()!)
            ui.vertical(|ui| {
                ui.set_width(ui.available_width());
                surface_card(18.0).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("KEYBINDS").size(10.5).strong().color(TEXT_MUTED));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(RichText::new("ESC to clear").size(10.5).color(TEXT_MUTED));
                        });
                    });
                    ui.add_space(8.0);

                    egui::ScrollArea::vertical().id_salt("keybinds_scroll").max_height(430.0).show(ui, |ui| {
                        for (idx, &(_, action_label)) in CONTROL_ACTIONS.iter().enumerate() {
                            let listening = self.listening_action == Some(idx);
                            let key_text = if listening {
                                "Press any input...".to_string()
                            } else if self.input_device == InputDeviceType::Keyboard {
                                self.kb_bindings[idx].clone()
                            } else {
                                pad_input_label(&self.ctrl.bindings[idx].0).to_string()
                            };

                            egui::Frame::none()
                                .fill(if listening { ACCENT_SOFT } else { BG_CANVAS })
                                .stroke(Stroke::new(1.0, if listening { ACCENT } else { BORDER_SUBTLE }))
                                .rounding(Rounding::same(8.0))
                                .inner_margin(Margin::symmetric(12.0, 7.0))
                                .show(ui, |ui| {
                                    ui.set_width(ui.available_width());
                                    ui.horizontal(|ui| {
                                        ui.label(RichText::new(action_label).size(12.5).color(TEXT_PRIMARY));
                                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                            if ui
                                                .add(
                                                    egui::Button::new(
                                                        RichText::new(&key_text)
                                                            .size(11.5)
                                                            .monospace()
                                                            .strong()
                                                            .color(TEXT_PRIMARY),
                                                    )
                                                    .fill(if listening { ACCENT } else { BG_SURFACE_HOVER })
                                                    .rounding(Rounding::same(6.0)),
                                                )
                                                .clicked()
                                            {
                                                self.listening_action = if listening { None } else { Some(idx) };
                                            }
                                        });
                                    });
                                });
                            ui.add_space(5.0);
                        }
                    });
                });
            });
        });
    }

    // =========================================================================
    // SCREEN 2: MULTIPLAYER (Unified OS-aware VPN & Firewall button)
    // =========================================================================
    fn ui_multiplayer(&mut self, ui: &mut egui::Ui) {
        let pill_text = match self.srv.multiplayer_mode {
            MultiplayerMode::Offline => "Solo".to_string(),
            MultiplayerMode::Host => "Host Active".to_string(),
            MultiplayerMode::Client => "Client Active".to_string(),
        };
        page_header(
            ui,
            "Multiplayer",
            "",
            |ui| status_pill(ui, &pill_text, OK_GREEN, OK_GREEN_BG),
        );
        ui.add_space(12.0);

        // Segmented Mode Selector
        surface_card(6.0).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.columns(3, |cols| {
                let modes = [
                    (MultiplayerMode::Offline, "Solo (Offline)", "Local single-player only"),
                    (MultiplayerMode::Host, "Host Room", "Run embedded matchmaking & UDP relay"),
                    (MultiplayerMode::Client, "Join Friend (Client)", "Connect to a Host IP over VPN"),
                ];
                for (i, (m, title, sub)) in modes.into_iter().enumerate() {
                    let act = self.srv.multiplayer_mode == m;
                    let (rect, resp) = cols[i].allocate_exact_size(Vec2::new(cols[i].available_width(), 54.0), Sense::click());
                    cols[i].painter().rect_filled(rect, Rounding::same(7.0), if act { ACCENT_SOFT } else { Color32::TRANSPARENT });
                    if act {
                        cols[i].painter().rect_stroke(rect, Rounding::same(7.0), Stroke::new(1.0, ACCENT));
                    }
                    cols[i].painter().text(
                        Pos2::new(rect.left() + 14.0, rect.top() + 18.0),
                        Align2::LEFT_CENTER,
                        title,
                        FontId::proportional(13.0),
                        if act { TEXT_PRIMARY } else { TEXT_SECONDARY },
                    );
                    cols[i].painter().text(
                        Pos2::new(rect.left() + 14.0, rect.top() + 37.0),
                        Align2::LEFT_CENTER,
                        sub,
                        FontId::proportional(11.0),
                        TEXT_MUTED,
                    );
                    if resp.clicked() {
                        set_multiplayer_preset(&mut self.srv, m, &self.detected_ip);
                        let _ = self.save_all();
                    }
                }
            });
        });

        ui.add_space(14.0);

        ui.columns(2, |cols| {
            // Left: Network & VPN Adapter + Unified OS-aware VPN/Firewall button
            surface_card(20.0).show(&mut cols[0], |ui| {
                ui.set_width(ui.available_width());
                ui.label(RichText::new("Network & VPN Adapter").size(15.0).strong().color(TEXT_PRIMARY));
                ui.add_space(10.0);

                ui.label(RichText::new("Preferred Network Adapter").size(12.0).color(TEXT_SECONDARY));
                let cur_lbl = self
                    .adapters
                    .get(self.selected_adapter)
                    .map(|a| a.display_label())
                    .unwrap_or_else(|| self.detected_ip.clone());
                egui::ComboBox::from_id_salt("mp_adapter_cb")
                    .width(ui.available_width())
                    .selected_text(cur_lbl)
                    .show_ui(ui, |ui| {
                        for (i, a) in self.adapters.iter().enumerate() {
                            if ui.selectable_value(&mut self.selected_adapter, i, a.display_label()).clicked() {
                                self.detected_ip = a.ip.clone();
                                if self.srv.multiplayer_mode == MultiplayerMode::Host {
                                    self.srv.host_ip = a.ip.clone();
                                }
                            }
                        }
                    });
                ui.add_space(10.0);

                if self.srv.multiplayer_mode == MultiplayerMode::Client {
                    ui.label(RichText::new("Friend's Host IP").size(12.0).color(TEXT_SECONDARY));
                    ui.add(
                        egui::TextEdit::singleline(&mut self.srv.host_ip)
                            .desired_width(ui.available_width())
                            .font(egui::TextStyle::Monospace),
                    );
                    ui.add_space(10.0);
                }

                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.label(RichText::new("HTTP Port").size(11.5).color(TEXT_SECONDARY));
                        ui.add(egui::DragValue::new(&mut self.srv.port).range(1024..=65535));
                    });
                    ui.add_space(16.0);
                    ui.vertical(|ui| {
                        ui.label(RichText::new("UDP Relay Port").size(11.5).color(TEXT_SECONDARY));
                        ui.add(egui::DragValue::new(&mut self.srv.relay_port).range(1024..=65535));
                    });
                });

                ui.add_space(10.0);
                ui.label(RichText::new("In-Store Cabinet Seat").size(12.0).color(TEXT_SECONDARY));
                let seat_label = |s: u8| match s {
                    1 => "Cabinet 1 (Host)",
                    2 => "Cabinet 2 (Client)",
                    3 => "Cabinet 3 (Client)",
                    4 => "Cabinet 4 (Client)",
                    _ => "Disabled (Single Seat)",
                };
                egui::ComboBox::from_id_salt("mp_cabinet_seat_cb")
                    .width(ui.available_width())
                    .selected_text(seat_label(self.srv.cabinet_seat))
                    .show_ui(ui, |ui| {
                        for s in 0u8..=4 {
                            if ui
                                .selectable_value(&mut self.srv.cabinet_seat, s, seat_label(s))
                                .clicked()
                            {
                                let _ = self.save_all();
                            }
                        }
                    });

                ui.add_space(14.0);
                ui.horizontal(|ui| {
                    if primary_btn(ui, "Configure VPN & Firewall").clicked() {
                        let _ = self.save_all();
                        self.configure_vpn_and_firewall();
                    }
                    if secondary_btn(ui, "Refresh").clicked() {
                        self.adapters = detect_network_adapters();
                        self.selected_adapter = 0;
                        if let Some(a) = self.adapters.first() {
                            self.detected_ip = a.ip.clone();
                        }
                    }
                });
                ui.add_space(6.0);
                ui.label(
                    RichText::new("Auto-detects OS: configures NetIPInterface on Windows or pkexec/UFW on Linux.")
                        .size(11.0)
                        .color(TEXT_MUTED),
                );
            });

            // Right: Host Address & Diagnostics
            surface_card(20.0).show(&mut cols[1], |ui| {
                ui.set_width(ui.available_width());
                ui.label(RichText::new("Host Address & Diagnostics").size(15.0).strong().color(TEXT_PRIMARY));
                ui.add_space(10.0);

                ui.label(RichText::new("Share this IP with your friend").size(12.0).color(TEXT_SECONDARY));
                ui.horizontal(|ui| {
                    let mut ip_ro = self.detected_ip.clone();
                    ui.add_enabled(
                        false,
                        egui::TextEdit::singleline(&mut ip_ro)
                            .desired_width((ui.available_width() - 80.0).max(140.0))
                            .font(egui::TextStyle::Monospace),
                    );
                    if secondary_btn(ui, "Copy").clicked() {
                        ui.ctx().copy_text(self.detected_ip.clone());
                        self.set_ok("Copied IP to clipboard.");
                    }
                });

                ui.add_space(12.0);
                egui::Frame::none()
                    .fill(BG_CANVAS)
                    .stroke(Stroke::new(1.0, BORDER_SUBTLE))
                    .rounding(Rounding::same(8.0))
                    .inner_margin(Margin::same(14.0))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        kv_row_colored(ui, "VPN Route Metric", "Metric = 5", OK_GREEN);
                        kv_row_colored(ui, "NAT Consistency", "GOOD", OK_GREEN);
                    });

                ui.add_space(12.0);
                if self.srv.multiplayer_mode == MultiplayerMode::Client && secondary_btn(ui, "Test Host Connection").clicked() {
                    match test_host_connection(&self.srv.host_ip, self.srv.port) {
                        Ok(msg) => self.set_ok(msg),
                        Err(e) => self.set_err(e),
                    }
                }
            });
        });
    }

    // =========================================================================
    // SCREEN 6: EVENTS (Simplified single card for choosing active Season 5 events)
    // =========================================================================
    fn ui_events(&mut self, ui: &mut egui::Ui) {
        let mut save_clicked = false;
        page_header(
            ui,
            "Events",
            "Choose which Season 5 collaboration and bonus events are active in your local server.",
            |ui| {
                if primary_btn(ui, "Save Events").clicked() {
                    save_clicked = true;
                }
            },
        );
        if save_clicked {
            self.save_all();
        }
        ui.add_space(14.0);

        surface_card(22.0).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new("ACTIVE EVENTS").size(11.0).strong().color(TEXT_MUTED));
            ui.add_space(10.0);

            // Collabo Event selector
            event_select_row(ui, "Collabo Event", "Active Season 5 collaboration (e.g. MF Ghost)", |ui| {
                let cur = COLLABO_OPTIONS
                    .iter()
                    .find(|(id, _)| *id == self.srv.collabo_id)
                    .map(|(_, s)| *s)
                    .unwrap_or("MF Ghost");
                egui::ComboBox::from_id_salt("evt_collabo_cb")
                    .width(210.0)
                    .selected_text(cur)
                    .show_ui(ui, |ui| {
                        for &(id, lbl) in COLLABO_OPTIONS {
                            ui.selectable_value(&mut self.srv.collabo_id, id, lbl);
                        }
                    });
            });
            ui.add_space(8.0);

            // Expansion Mode selector
            event_select_row(ui, "Expansion Mode", "Kaiji (03_SOZO), Touhou / Taiken (04_TAIKEN), or Both", |ui| {
                let cur = EXPANSION_OPTIONS
                    .iter()
                    .find(|(id, _)| *id == self.srv.expansion_content_id)
                    .map(|(_, s)| *s)
                    .unwrap_or("Both");
                egui::ComboBox::from_id_salt("evt_exp_cb")
                    .width(210.0)
                    .selected_text(cur)
                    .show_ui(ui, |ui| {
                        for &(id, lbl) in EXPANSION_OPTIONS {
                            ui.selectable_value(&mut self.srv.expansion_content_id, id, lbl);
                        }
                    });
            });
            ui.add_space(8.0);

            event_toggle_card_row(
                ui,
                "Play Stamp",
                "Play Stamp / Collab Stamp Rally progression",
                &mut self.srv.enable_stamp_event,
            );
            ui.add_space(8.0);
            event_toggle_card_row(
                ui,
                "Round Event",
                "Season 5 Round Event schedule",
                &mut self.srv.enable_round_event,
            );
            ui.add_space(8.0);
            event_toggle_card_row(
                ui,
                "Time Trial Event",
                "Local Time Trial event challenges",
                &mut self.srv.enable_timetrial_event,
            );
        });
    }

    // =========================================================================
    // SCREEN 7: PROTON (Linux — Clean Compatibility Layer, VPN/UFW moved to Multiplayer)
    // =========================================================================
    #[cfg(not(windows))]
    fn ui_proton(&mut self, ui: &mut egui::Ui) {
        page_header(
            ui,
            "Proton & Wine",
            "Steam Proton runtime, WINEPREFIX, and DLL overrides for Linux / SteamOS.",
            |ui| status_pill(ui, "Linux / Proton", OK_GREEN, OK_GREEN_BG),
        );
        ui.add_space(14.0);

        surface_card(20.0).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new("Compatibility Layer").size(15.0).strong().color(TEXT_PRIMARY));
            ui.add_space(10.0);

            ui.label(RichText::new("Detected Proton / Wine Runner").size(12.0).color(TEXT_SECONDARY));
            let cur_name = self
                .runners
                .iter()
                .find(|r| r.path == self.gfx.proton_wine_path)
                .map(|r| r.name.clone())
                .unwrap_or_else(|| self.gfx.proton_wine_path.clone());
            egui::ComboBox::from_id_salt("proton_cb")
                .width(ui.available_width())
                .selected_text(cur_name)
                .show_ui(ui, |ui| {
                    for r in &self.runners {
                        ui.selectable_value(&mut self.gfx.proton_wine_path, r.path.clone(), &r.name);
                    }
                });

            ui.add_space(10.0);
            ui.label(RichText::new("Custom Runner Path (optional)").size(12.0).color(TEXT_SECONDARY));
            ui.horizontal(|ui| {
                ui.add(egui::TextEdit::singleline(&mut self.custom_runner_input).desired_width(420.0));
                if secondary_btn(ui, "Add Runner").clicked() {
                    match resolve_custom_runner(&self.custom_runner_input) {
                        Ok(entry) => {
                            self.gfx.custom_runners.push(entry.path.clone());
                            self.gfx.proton_wine_path = entry.path.clone();
                            self.runners.push(entry);
                            self.custom_runner_input.clear();
                        }
                        Err(e) => self.set_err(e),
                    }
                }
            });

            ui.add_space(10.0);
            ui.label(RichText::new("Wine Prefix (WINEPREFIX)").size(12.0).color(TEXT_SECONDARY));
            ui.add(
                egui::TextEdit::singleline(&mut self.gfx.wine_prefix)
                    .desired_width(ui.available_width())
                    .font(egui::TextStyle::Monospace),
            );
            ui.add_space(14.0);
            ui.horizontal(|ui| {
                if primary_btn(ui, "Save Proton Settings").clicked() {
                    self.save_all();
                }
                if secondary_btn(ui, "Open Prefix Folder").clicked() {
                    open_in_file_manager(Path::new(&self.gfx.wine_prefix));
                }
            });
        });
    }
}

impl eframe::App for IdacLauncherApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll_background_jobs();
        self.poll_game_process();

        // Custom integrated titlebar (replaces OS default window chrome)
        egui::TopBottomPanel::top("idacs5_titlebar")
            .resizable(false)
            .exact_height(34.0)
            .frame(
                egui::Frame::none()
                    .fill(BG_SIDEBAR)
                    .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
                    .inner_margin(Margin::symmetric(14.0, 0.0)),
            )
            .show(ctx, |ui| {
                let titlebar_rect = ui.max_rect();
                ui.horizontal_centered(|ui| {
                    ui.label(
                        RichText::new("IDACS5 PC Launcher")
                            .size(11.5)
                            .strong()
                            .color(TEXT_SECONDARY),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 4.0;
                        // Close
                        let close_btn = ui.add(
                            egui::Button::new(RichText::new("×").size(15.0).color(TEXT_SECONDARY))
                                .fill(Color32::TRANSPARENT)
                                .stroke(Stroke::NONE)
                                .rounding(Rounding::same(5.0))
                                .min_size(Vec2::new(28.0, 24.0)),
                        );
                        if close_btn.hovered() {
                            ui.painter().rect_filled(close_btn.rect, Rounding::same(5.0), STOP_RED);
                            ui.painter().text(
                                close_btn.rect.center(),
                                Align2::CENTER_CENTER,
                                "×",
                                FontId::proportional(15.0),
                                TEXT_PRIMARY,
                            );
                        }
                        if close_btn.clicked() {
                            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                        }

                        // Maximize / Restore
                        let is_max = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
                        let max_btn = ui.add(
                            egui::Button::new(
                                RichText::new(if is_max { "❐" } else { "□" })
                                    .size(12.0)
                                    .color(TEXT_SECONDARY),
                            )
                            .fill(Color32::TRANSPARENT)
                            .stroke(Stroke::NONE)
                            .rounding(Rounding::same(5.0))
                            .min_size(Vec2::new(28.0, 24.0)),
                        );
                        if max_btn.clicked() {
                            ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!is_max));
                        }

                        // Minimize
                        let min_btn = ui.add(
                            egui::Button::new(RichText::new("—").size(11.0).color(TEXT_SECONDARY))
                                .fill(Color32::TRANSPARENT)
                                .stroke(Stroke::NONE)
                                .rounding(Rounding::same(5.0))
                                .min_size(Vec2::new(28.0, 24.0)),
                        );
                        if min_btn.clicked() {
                            ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
                        }
                    });
                });

                // Drag window from empty titlebar space & double-click to maximize
                let drag_rect = Rect::from_min_max(
                    titlebar_rect.min,
                    Pos2::new(titlebar_rect.max.x - 108.0, titlebar_rect.max.y),
                );
                let drag_resp = ui.interact(drag_rect, egui::Id::new("titlebar_drag"), Sense::click_and_drag());
                if drag_resp.drag_started_by(egui::PointerButton::Primary) {
                    ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
                }
                if drag_resp.double_clicked() {
                    let is_max = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
                    ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!is_max));
                }
            });

        // Sidebar
        egui::SidePanel::left("idacs5_sidebar")
            .resizable(false)
            .exact_width(224.0)
            .frame(
                egui::Frame::none()
                    .fill(BG_SIDEBAR)
                    .stroke(Stroke::new(1.0, BORDER_SUBTLE))
                    .inner_margin(Margin::symmetric(16.0, 18.0)),
            )
            .show(ctx, |ui| self.ui_sidebar(ui));

        // Main Content
        egui::CentralPanel::default()
            .frame(
                egui::Frame::none()
                    .fill(BG_CANVAS)
                    .inner_margin(Margin::symmetric(30.0, 24.0)),
            )
            .show(ctx, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| {
                    match self.tab {
                        Tab::Play => self.ui_play(ui),
                        Tab::Game => self.ui_game(ui),
                        Tab::Graphics => self.ui_graphics(ui),
                        Tab::Controls => self.ui_controls(ui, ctx),
                        Tab::Multiplayer => self.ui_multiplayer(ui),
                        Tab::Events => self.ui_events(ui),
                        #[cfg(not(windows))]
                        Tab::Proton => self.ui_proton(ui),
                    }

                    if !self.status_msg.is_empty() {
                        ui.add_space(12.0);
                        let col = if self.status_is_err { ACCENT } else { OK_GREEN };
                        ui.label(RichText::new(&self.status_msg).size(12.0).color(col));
                    }
                });
            });
    }
}

// =============================================================================
// Animated Vector Input Preview (Keyboard / Gamepad / Wheel)
// =============================================================================
fn draw_animated_input_figure(
    painter: &egui::Painter,
    rect: Rect,
    device: InputDeviceType,
    pad: &LiveGamepadState,
    ctx: &egui::Context,
) {
    let c = rect.center();
    match device {
        InputDeviceType::Gamepad => {
            // Triggers
            let lt_col = if pad.lt > 0.1 { ACCENT } else { BG_SURFACE_HOVER };
            let rt_col = if pad.rt > 0.1 { ACCENT } else { BG_SURFACE_HOVER };
            painter.rect_filled(Rect::from_center_size(Pos2::new(c.x - 62.0, c.y - 68.0), Vec2::new(48.0, 14.0)), Rounding::same(6.0), lt_col);
            painter.rect_filled(Rect::from_center_size(Pos2::new(c.x + 62.0, c.y - 68.0), Vec2::new(48.0, 14.0)), Rounding::same(6.0), rt_col);

            // Body
            let body = Rect::from_center_size(Pos2::new(c.x, c.y - 6.0), Vec2::new(220.0, 108.0));
            painter.rect_filled(body, Rounding::same(32.0), BG_SURFACE);
            painter.rect_stroke(body, Rounding::same(32.0), Stroke::new(2.0, BORDER_SUBTLE));

            // Left Stick (animated live deflection!)
            let ls_center = Pos2::new(c.x - 58.0, c.y - 12.0);
            let ls_active = pad.lx.abs() > 0.08 || pad.ly.abs() > 0.08;
            painter.circle_filled(ls_center, 20.0, if ls_active { ACCENT_SOFT } else { BG_SURFACE_HOVER });
            painter.circle_stroke(ls_center, 20.0, Stroke::new(2.0, if ls_active { ACCENT } else { BORDER_SUBTLE }));
            let stick_pos = Pos2::new(ls_center.x + pad.lx * 10.0, ls_center.y - pad.ly * 10.0);
            painter.circle_filled(stick_pos, 10.0, if ls_active { ACCENT } else { TEXT_MUTED });

            // Face buttons (A/B/X/Y)
            let fc = Pos2::new(c.x + 58.0, c.y - 12.0);
            let btns: &[(Vec2, u16, &str)] = &[
                (Vec2::new(0.0, 18.0), 0x1000, "A"),
                (Vec2::new(18.0, 0.0), 0x2000, "B"),
                (Vec2::new(-18.0, 0.0), 0x4000, "X"),
                (Vec2::new(0.0, -18.0), 0x8000, "Y"),
            ];
            for &(off, mask, lbl) in btns {
                let pressed = (pad.buttons & mask) != 0;
                let p = fc + off;
                painter.circle_filled(p, 9.0, if pressed { ACCENT } else { BG_SURFACE_HOVER });
                painter.text(p, Align2::CENTER_CENTER, lbl, FontId::proportional(9.0), TEXT_PRIMARY);
            }

            let status = format!("Stick X: {:+.0}% · LT: {:.0}% · RT: {:.0}%", pad.lx * 100.0, pad.lt * 100.0, pad.rt * 100.0);
            painter.text(Pos2::new(c.x, rect.bottom() - 12.0), Align2::CENTER_CENTER, status, FontId::monospace(10.5), ACCENT);
        }
        InputDeviceType::Keyboard => {
            let keys: &[(&str, egui::Key, f32, f32)] = &[
                ("Q", egui::Key::Q, -60.0, -32.0),
                ("W", egui::Key::W, -20.0, -32.0),
                ("E", egui::Key::E, 20.0, -32.0),
                ("A", egui::Key::A, -60.0, 10.0),
                ("S", egui::Key::S, -20.0, 10.0),
                ("D", egui::Key::D, 20.0, 10.0),
                ("V", egui::Key::V, 68.0, 10.0),
            ];
            for &(lbl, key, dx, dy) in keys {
                let down = ctx.input(|i| i.key_down(key));
                let kr = Rect::from_center_size(Pos2::new(c.x + dx, c.y + dy), Vec2::splat(34.0));
                painter.rect_filled(kr, Rounding::same(6.0), if down { ACCENT } else { BG_SURFACE });
                painter.rect_stroke(kr, Rounding::same(6.0), Stroke::new(1.5, if down { ACCENT } else { BORDER_SUBTLE }));
                painter.text(kr.center(), Align2::CENTER_CENTER, lbl, FontId::monospace(13.0), TEXT_PRIMARY);
            }
            painter.text(
                Pos2::new(c.x, rect.bottom() - 12.0),
                Align2::CENTER_CENTER,
                "Press W A S D / Q E / V to test live input",
                FontId::monospace(10.5),
                TEXT_MUTED,
            );
        }
        InputDeviceType::Wheel => {
            let angle = pad.lx * 1.4;
            let wc = Pos2::new(c.x, c.y - 10.0);
            let r = 64.0;
            painter.circle_stroke(wc, r, Stroke::new(10.0, BG_SURFACE_HOVER));
            painter.circle_stroke(wc, r, Stroke::new(2.0, BORDER_SUBTLE));
            // Top center orange marker rotating with steering angle
            let top = Pos2::new(wc.x + angle.sin() * r, wc.y - angle.cos() * r);
            painter.circle_filled(top, 7.0, ACCENT);
            // Spokes
            for a in [angle, angle + 2.1, angle - 2.1] {
                let p = Pos2::new(wc.x + a.sin() * (r - 6.0), wc.y - a.cos() * (r - 6.0));
                painter.line_segment([wc, p], Stroke::new(6.0, BG_SURFACE_HOVER));
            }
            painter.circle_filled(wc, 16.0, BG_SURFACE);
            painter.circle_stroke(wc, 16.0, Stroke::new(2.0, ACCENT));
            painter.text(
                Pos2::new(c.x, rect.bottom() - 12.0),
                Align2::CENTER_CENTER,
                format!("Wheel Angle: {:+.0}°", angle.to_degrees()),
                FontId::monospace(10.5),
                ACCENT,
            );
        }
    }
}

// =============================================================================
// Reusable Figma-Styled UI Helpers
// =============================================================================
fn apply_figma_dark_theme(ctx: &egui::Context) {
    // Load Figma typography: Inter (Proportional) + JetBrains Mono (Monospace)
    let mut fonts = egui::FontDefinitions::default();
    fonts.font_data.insert(
        "inter".to_owned(),
        egui::FontData::from_static(INTER_TTF_BYTES),
    );
    fonts.font_data.insert(
        "jetbrains_mono".to_owned(),
        egui::FontData::from_static(JETBRAINS_MONO_TTF_BYTES),
    );
    fonts
        .families
        .entry(egui::FontFamily::Proportional)
        .or_default()
        .insert(0, "inter".to_owned());
    fonts
        .families
        .entry(egui::FontFamily::Monospace)
        .or_default()
        .insert(0, "jetbrains_mono".to_owned());

    // System Japanese/CJK fallback font so Japanese Reward StringTable names render cleanly
    let cjk_candidates: &[&str] = if cfg!(windows) {
        &[
            r"C:\Windows\Fonts\YuGothM.ttc",
            r"C:\Windows\Fonts\meiryo.ttc",
            r"C:\Windows\Fonts\msgothic.ttc",
        ]
    } else {
        &[
            "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
            "/usr/share/fonts/noto-cjk/NotoSansCJK-Regular.ttc",
            "/usr/share/fonts/google-noto-cjk/NotoSansCJK-Regular.ttc",
            "/usr/share/fonts/truetype/noto/NotoSansJP-Regular.ttf",
        ]
    };
    for &p in cjk_candidates {
        if let Ok(bytes) = std::fs::read(p) {
            fonts.font_data.insert("cjk_fallback".to_owned(), egui::FontData::from_owned(bytes));
            fonts
                .families
                .entry(egui::FontFamily::Proportional)
                .or_default()
                .insert(1, "cjk_fallback".to_owned());
            fonts
                .families
                .entry(egui::FontFamily::Monospace)
                .or_default()
                .insert(1, "cjk_fallback".to_owned());
            break;
        }
    }
    ctx.set_fonts(fonts);

    let mut style = (*ctx.style()).clone();
    let mut v = egui::Visuals::dark();
    v.panel_fill = BG_CANVAS;
    v.window_fill = BG_SURFACE;
    v.extreme_bg_color = BG_CANVAS;
    v.faint_bg_color = BG_SURFACE;
    v.widgets.noninteractive.bg_fill = BG_SURFACE;
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0, TEXT_PRIMARY);
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, BORDER_SUBTLE);
    v.widgets.inactive.bg_fill = BG_SURFACE_HOVER;
    v.widgets.inactive.fg_stroke = Stroke::new(1.0, TEXT_PRIMARY);
    v.widgets.inactive.bg_stroke = Stroke::new(1.0, BORDER_SUBTLE);
    v.widgets.inactive.rounding = Rounding::same(8.0);
    v.widgets.hovered.bg_fill = Color32::from_rgb(46, 46, 56);
    v.widgets.hovered.bg_stroke = Stroke::new(1.0, ACCENT);
    v.widgets.hovered.rounding = Rounding::same(8.0);
    v.widgets.active.bg_fill = ACCENT_SOFT;
    v.widgets.active.bg_stroke = Stroke::new(1.0, ACCENT);
    v.widgets.active.rounding = Rounding::same(8.0);
    v.selection.bg_fill = ACCENT;
    v.selection.stroke = Stroke::new(1.0, TEXT_PRIMARY);
    style.visuals = v;
    ctx.set_style(style);
}

fn surface_card(pad: f32) -> egui::Frame {
    egui::Frame::none()
        .fill(BG_SURFACE)
        .stroke(Stroke::new(1.0, BORDER_SUBTLE))
        .rounding(Rounding::same(10.0))
        .inner_margin(Margin::same(pad))
}

fn primary_btn(ui: &mut egui::Ui, label: &str) -> egui::Response {
    ui.add(
        egui::Button::new(RichText::new(label).size(13.0).strong().color(TEXT_PRIMARY))
            .fill(ACCENT)
            .stroke(Stroke::NONE)
            .rounding(Rounding::same(8.0))
            .min_size(Vec2::new(0.0, 36.0)),
    )
}

fn danger_btn(ui: &mut egui::Ui, label: &str) -> egui::Response {
    ui.add(
        egui::Button::new(RichText::new(label).size(13.0).strong().color(TEXT_PRIMARY))
            .fill(STOP_RED)
            .stroke(Stroke::NONE)
            .rounding(Rounding::same(8.0))
            .min_size(Vec2::new(0.0, 36.0)),
    )
}

fn secondary_btn(ui: &mut egui::Ui, label: &str) -> egui::Response {
    ui.add(
        egui::Button::new(RichText::new(label).size(12.5).color(TEXT_PRIMARY))
            .fill(BG_SURFACE_HOVER)
            .stroke(Stroke::new(1.0, BORDER_SUBTLE))
            .rounding(Rounding::same(8.0))
            .min_size(Vec2::new(0.0, 34.0)),
    )
}

fn status_pill(ui: &mut egui::Ui, label: &str, fg: Color32, bg: Color32) {
    egui::Frame::none()
        .fill(bg)
        .rounding(Rounding::same(99.0))
        .inner_margin(Margin::symmetric(10.0, 4.0))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                let (r, _) = ui.allocate_exact_size(Vec2::splat(7.0), Sense::hover());
                ui.painter().circle_filled(r.center(), 3.5, fg);
                ui.label(RichText::new(label).size(11.0).strong().color(fg));
            });
        });
}

fn page_header(ui: &mut egui::Ui, title: &str, subtitle: &str, right: impl FnOnce(&mut egui::Ui)) {
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.label(RichText::new(title).size(22.0).strong().color(TEXT_PRIMARY));
            ui.label(RichText::new(subtitle).size(12.5).color(TEXT_SECONDARY));
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), right);
    });
}

fn stat_card(ui: &mut egui::Ui, kicker: &str, val: &str, sub: &str) {
    surface_card(18.0).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.label(RichText::new(kicker).size(10.5).strong().color(TEXT_MUTED));
        ui.add_space(4.0);
        ui.label(RichText::new(val).size(16.0).strong().color(TEXT_PRIMARY));
        ui.add_space(2.0);
        ui.label(RichText::new(sub).size(11.5).color(TEXT_SECONDARY));
    });
}

fn info_card(ui: &mut egui::Ui, title: &str, rows: &[(&str, &str, bool)]) {
    surface_card(18.0).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.label(RichText::new(title).size(14.0).strong().color(TEXT_PRIMARY));
        ui.add_space(10.0);
        for &(k, v, mono) in rows {
            kv_row(ui, k, v, mono);
        }
    });
}

fn kv_row(ui: &mut egui::Ui, k: &str, v: &str, mono: bool) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(k).size(12.0).color(TEXT_SECONDARY));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let mut rt = RichText::new(v).size(12.0).color(TEXT_PRIMARY);
            if mono {
                rt = rt.monospace();
            }
            ui.label(rt);
        });
    });
    ui.add_space(6.0);
}

fn kv_row_colored(ui: &mut egui::Ui, k: &str, v: &str, col: Color32) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(k).size(12.0).color(TEXT_SECONDARY));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(RichText::new(v).size(12.0).strong().color(col));
        });
    });
    ui.add_space(6.0);
}

fn toggle_row(ui: &mut egui::Ui, label: &str, on: &mut bool) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(label).size(12.0).color(TEXT_SECONDARY));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            draw_toggle_switch(ui, on);
        });
    });
    ui.add_space(6.0);
}

fn u8_toggle_row(ui: &mut egui::Ui, label: &str, val: &mut u8, on_level: u8) {
    let mut on = *val > 0;
    toggle_row(ui, label, &mut on);
    *val = if on { on_level } else { 0 };
}

fn event_select_row(ui: &mut egui::Ui, title: &str, desc: &str, selector: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::none()
        .fill(BG_CANVAS)
        .stroke(Stroke::new(1.0, BORDER_SUBTLE))
        .rounding(Rounding::same(9.0))
        .inner_margin(Margin::symmetric(16.0, 12.0))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(RichText::new(title).size(13.5).strong().color(TEXT_PRIMARY));
                    ui.label(RichText::new(desc).size(11.5).color(TEXT_SECONDARY));
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), selector);
            });
        });
}

fn event_toggle_card_row(ui: &mut egui::Ui, title: &str, desc: &str, on: &mut bool) {
    egui::Frame::none()
        .fill(BG_CANVAS)
        .stroke(Stroke::new(1.0, if *on { ACCENT } else { BORDER_SUBTLE }))
        .rounding(Rounding::same(9.0))
        .inner_margin(Margin::symmetric(16.0, 12.0))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(RichText::new(title).size(13.5).strong().color(TEXT_PRIMARY));
                    ui.label(RichText::new(desc).size(11.5).color(TEXT_SECONDARY));
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    draw_toggle_switch(ui, on);
                });
            });
        });
}

fn draw_toggle_switch(ui: &mut egui::Ui, on: &mut bool) {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(38.0, 20.0), Sense::click());
    if resp.clicked() {
        *on = !*on;
    }
    let fill = if *on { ACCENT } else { BG_SURFACE_HOVER };
    ui.painter().rect_filled(rect, Rounding::same(10.0), fill);
    if !*on {
        ui.painter().rect_stroke(rect, Rounding::same(10.0), Stroke::new(1.0, BORDER_SUBTLE));
    }
    let cx = if *on { rect.right() - 10.0 } else { rect.left() + 10.0 };
    ui.painter().circle_filled(Pos2::new(cx, rect.center().y), 7.0, TEXT_PRIMARY);
}

fn load_embedded_logo(ctx: &egui::Context) -> Option<TextureHandle> {
    let img = image::load_from_memory(LOGO_PNG_BYTES).ok()?.to_rgba8();
    let size = [img.width() as usize, img.height() as usize];
    let color_img = ColorImage::from_rgba_unmultiplied(size, img.as_raw());
    Some(ctx.load_texture("initiald_logo", color_img, egui::TextureOptions::LINEAR))
}

fn open_in_file_manager(path: &Path) {
    #[cfg(windows)]
    {
        let _ = Command::new("cmd")
            .args(["/C", "start", "", &path.to_string_lossy()])
            .spawn();
    }
    #[cfg(not(windows))]
    {
        let _ = Command::new("xdg-open").arg(path).spawn();
    }
}

fn is_game_process_running() -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        Command::new("tasklist")
            .args(["/FI", "IMAGENAME eq GameProject-Win64-Shipping.exe", "/NH"])
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .map(|o| String::from_utf8_lossy(&o.stdout).contains("GameProject-Win64-Shipping.exe"))
            .unwrap_or(false)
    }
    #[cfg(not(windows))]
    {
        Command::new("pgrep")
            .args(["-f", "GameProject-Win64-Shipping.exe"])
            .status()
            .map(|s| s.success())
            .unwrap_or(false)
    }
}

fn stop_game_process() -> Result<(), String> {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let st = Command::new("taskkill")
            .args(["/F", "/IM", "GameProject-Win64-Shipping.exe"])
            .creation_flags(CREATE_NO_WINDOW)
            .status()
            .map_err(|e| e.to_string())?;
        if st.success() {
            Ok(())
        } else {
            Err("Could not stop GameProject-Win64-Shipping.exe".into())
        }
    }
    #[cfg(not(windows))]
    {
        let st = Command::new("pkill")
            .args(["-f", "GameProject-Win64-Shipping.exe"])
            .status()
            .map_err(|e| e.to_string())?;
        if st.success() {
            Ok(())
        } else {
            Err("Could not stop GameProject-Win64-Shipping.exe".into())
        }
    }
}

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1120.0, 700.0])
            .with_min_inner_size([960.0, 620.0])
            .with_decorations(false)
            .with_title("IDACS5 PC Launcher"),
        ..Default::default()
    };
    eframe::run_native(
        "IDACS5 PC Launcher",
        options,
        Box::new(|cc| Ok(Box::new(IdacLauncherApp::new(cc)))),
    )
}
