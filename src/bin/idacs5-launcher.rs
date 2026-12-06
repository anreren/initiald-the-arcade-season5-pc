#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::mpsc::{self, Receiver};
use std::thread;

use eframe::egui::{self, Color32, ColorImage, Margin, RichText, Rounding, Stroke, TextureHandle, Vec2};

use dxgi::launcher_cfg::{
    APP_VERSION, AaMethod, COLLABO_OPTIONS, CONTROL_ACTIONS, ControlsConfig, EXPANSION_OPTIONS,
    GraphicsConfig, LauncherPaths, NetworkAdapter, PAD_INPUTS, ReleaseInfo, WindowMode,
    apply_github_update, auto_install_adjacent_dxgi, check_github_update,
    cleanup_old_update_binary, detect_network_adapters, detect_radmin_or_lan_ip,
    download_official_runtime, is_valid_game_root, launch_game, open_firewall_ports,
    pad_input_label, pick_folder_dialog, save_all_configs, set_multiplayer_preset,
    test_host_connection,
};
#[cfg(not(windows))]
use dxgi::proton::{RunnerEntry, detect_runners, resolve_custom_runner};
use dxgi::server_config::{MultiplayerMode, ServerConfig};

// === Minimalist Monochrome Dark + Crimson Accent ===
const BG_CANVAS: Color32 = Color32::from_rgb(10, 12, 16);
const BG_NAV: Color32 = Color32::from_rgb(13, 16, 22);
const BG_SURFACE: Color32 = Color32::from_rgb(17, 20, 28);
const BG_SURFACE_ACTIVE: Color32 = Color32::from_rgb(24, 29, 41);
const BORDER_HAIRLINE: Color32 = Color32::from_rgb(32, 38, 52);
const ACCENT: Color32 = Color32::from_rgb(225, 29, 72);
const TEXT_HI: Color32 = Color32::from_rgb(244, 246, 250);
const TEXT_LO: Color32 = Color32::from_rgb(138, 148, 168);
const OK_GREEN: Color32 = Color32::from_rgb(34, 197, 94);
const WARN_AMBER: Color32 = Color32::from_rgb(245, 158, 11);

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
enum EventPreviewFocus {
    Collabo,
    Expansion,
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
    #[cfg(not(windows))]
    runners: Vec<RunnerEntry>,
    #[cfg(not(windows))]
    custom_runner_input: String,
    preview_focus: EventPreviewFocus,
    textures: HashMap<String, Option<TextureHandle>>,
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
        apply_minimal_theme(&cc.egui_ctx);

        let default_gfx = GraphicsConfig::default();
        let initial_paths = LauncherPaths::discover(&default_gfx);
        let mut gfx = GraphicsConfig::load_or_default(&initial_paths.launcher_toml);
        let mut paths = LauncherPaths::discover(&gfx);
        // Auto-select managed runtime folder (%LOCALAPPDATA%/idacs5/runtime) if present and default is missing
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
            #[cfg(not(windows))]
            runners,
            #[cfg(not(windows))]
            custom_runner_input: String::new(),
            preview_focus: EventPreviewFocus::Expansion,
            textures: HashMap::new(),
            runtime_dl_rx: None,
            update_check_rx: None,
            update_apply_rx: None,
            available_update: None,
            update_checked_latest: false,
            status_msg: String::new(),
            status_is_err: false,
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

    fn poll_update(&mut self) {
        let checked = self
            .update_check_rx
            .as_ref()
            .and_then(|rx| rx.try_recv().ok());
        if let Some(res) = checked {
            self.update_check_rx = None;
            match res {
                Ok(info) => {
                    if info.is_newer {
                        self.set_ok(format!("Update available: {}", info.tag));
                        self.available_update = Some(info);
                        self.update_checked_latest = false;
                    } else {
                        self.available_update = None;
                        self.update_checked_latest = true;
                        self.set_ok(format!("Up to date ({APP_VERSION})"));
                    }
                }
                Err(e) => self.set_err(format!("Update check failed: {e}")),
            }
        }

        let applied = self
            .update_apply_rx
            .as_ref()
            .and_then(|rx| rx.try_recv().ok());
        if let Some(res) = applied {
            self.update_apply_rx = None;
            match res {
                Ok(()) => std::process::exit(0),
                Err(e) => self.set_err(format!("Update failed: {e}")),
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
            let res = download_official_runtime(&dest);
            let _ = tx.send(res);
        });
    }

    fn poll_runtime_download(&mut self) {
        let done = self
            .runtime_dl_rx
            .as_ref()
            .and_then(|rx| rx.try_recv().ok());
        if let Some(res) = done {
            self.runtime_dl_rx = None;
            match res {
                Ok(dir) => {
                    self.gfx.launcher_root = dir.to_string_lossy().into_owned();
                    self.paths = LauncherPaths::discover(&self.gfx);
                    let _ = self.gfx.save_to(&self.paths.launcher_toml);
                    self.set_ok("Runtime installed");
                }
                Err(e) => self.set_err(e),
            }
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

    #[cfg(not(windows))]
    fn refresh_runners(&mut self) {
        self.runners = detect_runners(&self.gfx.custom_runners);
        if self.gfx.proton_wine_path.is_empty() {
            if let Some(first) = self.runners.first() {
                self.gfx.proton_wine_path = first.path.clone();
            }
        }
    }

    fn save_all(&mut self) -> bool {
        self.paths = LauncherPaths::discover(&self.gfx);
        if let Err(e) = save_all_configs(&self.gfx, &self.srv, &self.paths) {
            self.set_err(e);
            return false;
        }
        if let Err(e) = self
            .ctrl
            .save(&self.paths.controls_cfg, &self.paths.ta5_settings_cfg)
        {
            self.set_err(e);
            return false;
        }
        self.set_ok("Saved");
        true
    }

    fn save_and_launch(&mut self) {
        if !self.save_all() {
            return;
        }
        auto_install_adjacent_dxgi(&self.paths);
        if cfg!(windows)
            && !self.paths.initiald_launcher_exe.exists()
            && !self.paths.arcade_launcher_exe.exists()
        {
            self.tab = Tab::Game;
            self.start_runtime_download();
            return;
        }
        match launch_game(&self.gfx, &self.paths) {
            Ok(()) => self.set_ok("Launched"),
            Err(e) => self.set_err(e),
        }
    }

    fn get_art_texture(&mut self, ctx: &egui::Context, filename: &str) -> Option<&TextureHandle> {
        if !self.textures.contains_key(filename) {
            let full = self.paths.event_art_dir.join(filename);
            let loaded = load_png_texture(ctx, filename, &full);
            self.textures.insert(filename.to_owned(), loaded);
        }
        self.textures.get(filename).and_then(|o| o.as_ref())
    }

    fn current_event_preview(&self) -> (&'static str, String, &'static str, &'static [&'static str]) {
        match self.preview_focus {
            EventPreviewFocus::Expansion if self.srv.expansion_content_id > 0 => {
                match self.srv.expansion_content_id {
                    3 => (
                        "expansion_3.png",
                        "Kaiji Collab".into(),
                        "Expansion Mode",
                        &[
                            "Kaiji Tachometer & Gauges",
                            "Manga Chat Stamps & Avatars",
                            "Chinchirorin Bonus Mini-Game",
                            "Kaiji Kei-Truck Special Rival",
                        ],
                    ),
                    4 => (
                        "expansion_4.png",
                        "Touhou Project · Taiken".into(),
                        "Expansion Mode (6 Maps)",
                        &[
                            "Itasha Vinyls & Underneon",
                            "Touhou Acrylic Stands",
                            "Collab Eurobeat BGM Tracks",
                            "6 Story Event Maps",
                        ],
                    ),
                    _ => (
                        "expansion_99.png",
                        "Kaiji + Touhou / Taiken".into(),
                        "All Expansions Active",
                        &[
                            "Both Expansion Modes Unlocked",
                            "Kaiji Meter, Stamps & Mini-Game",
                            "Touhou Vinyls, Underneon & BGM",
                            "All 6 Taiken Event Maps",
                        ],
                    ),
                }
            }
            _ => {
                let name = COLLABO_OPTIONS
                    .iter()
                    .find(|(id, _)| *id == self.srv.collabo_id)
                    .map(|(_, s)| *s)
                    .unwrap_or("Collabo Event");
                let file = match self.srv.collabo_id {
                    0 => "collabo_0.png",
                    6 => "collabo_6.png",
                    7 => "collabo_7.png",
                    8 => "collabo_8.png",
                    9 => "collabo_9.png",
                    12 => "collabo_12.png",
                    13 => "collabo_13.png",
                    _ => "collabo_default.png",
                };
                let rewards: &'static [&'static str] = match self.srv.collabo_id {
                    12 => &["MF Ghost Play Stamp Sheet", "All Car Cosmetics, BGMs & Stickers", "Event Stamps & Tickets"],
                    6 | 9 => &["Touhou Play Stamp Sheet", "All Car Cosmetics, BGMs & Stickers", "Touhou Title & Mode Assets"],
                    7 => &["Project DIVA Stamp Sheet", "All Car Cosmetics, BGMs & Stickers", "DIVA Title & Video Assets"],
                    8 => &["Hot Version Stamp Sheet", "All Car Cosmetics, BGMs & Stickers", "Hot Version Tips & Story"],
                    13 => &["Kaiji Play Stamp Sheet", "All Car Cosmetics, BGMs & Stickers", "Kaiji Expansion & Chinchirorin"],
                    _ => &["Standard Season 5 Menu", "All 820 Play Stamp Rewards", "Cosmetics, BGMs, Stickers & Tickets"],
                };
                (file, name.to_owned(), "Collabo Rally", rewards)
            }
        }
    }
}

fn load_png_texture(ctx: &egui::Context, name: &str, path: &Path) -> Option<TextureHandle> {
    let bytes = std::fs::read(path).ok()?;
    let img = image::load_from_memory(&bytes).ok()?.to_rgba8();
    let size = [img.width() as usize, img.height() as usize];
    let color_img = ColorImage::from_rgba_unmultiplied(size, img.as_raw());
    Some(ctx.load_texture(name, color_img, egui::TextureOptions::LINEAR))
}

fn apply_minimal_theme(ctx: &egui::Context) {
    let mut v = egui::Visuals::dark();
    v.panel_fill = BG_CANVAS;
    v.window_fill = BG_SURFACE;
    v.faint_bg_color = BG_NAV;
    v.extreme_bg_color = Color32::from_rgb(8, 10, 14);
    v.widgets.noninteractive.bg_fill = BG_SURFACE;
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, BORDER_HAIRLINE);
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, TEXT_HI);
    v.widgets.inactive.bg_fill = Color32::from_rgb(22, 26, 36);
    v.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, BORDER_HAIRLINE);
    v.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, TEXT_HI);
    v.widgets.hovered.bg_fill = Color32::from_rgb(30, 36, 50);
    v.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, Color32::from_rgb(72, 82, 104));
    v.widgets.active.bg_fill = ACCENT;
    v.widgets.active.fg_stroke = Stroke::new(1.2_f32, Color32::WHITE);
    v.selection.bg_fill = Color32::from_rgba_unmultiplied(225, 29, 72, 75);
    v.selection.stroke = Stroke::new(1.0_f32, ACCENT);
    ctx.set_visuals(v);

    let mut style = (*ctx.style()).clone();
    style.spacing.item_spacing = Vec2::new(10.0, 10.0);
    style.spacing.button_padding = Vec2::new(12.0, 6.0);
    style.interaction.selectable_labels = false;
    ctx.set_style(style);
}

fn surface() -> egui::Frame {
    egui::Frame::none()
        .fill(BG_SURFACE)
        .stroke(Stroke::new(1.0_f32, BORDER_HAIRLINE))
        .rounding(Rounding::same(10.0))
        .inner_margin(Margin::same(16.0))
}

fn open_path(path: &Path) {
    #[cfg(windows)]
    let _ = Command::new("explorer").arg(path).spawn();
    #[cfg(not(windows))]
    let _ = Command::new("xdg-open").arg(path).spawn();
}

impl eframe::App for IdacLauncherApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll_runtime_download();
        self.poll_update();
        if self.runtime_dl_rx.is_some()
            || self.update_check_rx.is_some()
            || self.update_apply_rx.is_some()
        {
            ctx.request_repaint();
        }
        // === Slim Minimalist Sidebar ===
        egui::SidePanel::left("nav")
            .resizable(false)
            .exact_width(176.0)
            .frame(
                egui::Frame::none()
                    .fill(BG_NAV)
                    .stroke(Stroke::new(1.0_f32, BORDER_HAIRLINE))
                    .inner_margin(Margin::same(16.0)),
            )
            .show(ctx, |ui| {
                ui.add_space(4.0);
                ui.label(RichText::new("IDACS5").size(22.0).strong().color(TEXT_HI));
                ui.label(RichText::new("SEASON 5 PC").size(10.0).strong().color(ACCENT));
                ui.add_space(22.0);

                let nav_items: &[(Tab, &str)] = &[
                    (Tab::Play, "Play"),
                    (Tab::Game, "Game"),
                    (Tab::Graphics, "Graphics"),
                    (Tab::Controls, "Controls"),
                    (Tab::Multiplayer, "Multiplayer"),
                    (Tab::Events, "Events"),
                    #[cfg(not(windows))]
                    (Tab::Proton, "Proton / Wine"),
                ];
                for &(tab, label) in nav_items {
                    let active = self.tab == tab;
                    let resp = egui::Frame::none()
                        .fill(if active { BG_SURFACE_ACTIVE } else { Color32::TRANSPARENT })
                        .stroke(if active {
                            Stroke::new(1.0_f32, ACCENT)
                        } else {
                            Stroke::NONE
                        })
                        .rounding(Rounding::same(7.0))
                        .inner_margin(Margin::symmetric(12.0, 9.0))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.label(
                                RichText::new(label)
                                    .size(13.5)
                                    .strong()
                                    .color(if active { Color32::WHITE } else { TEXT_LO }),
                            );
                        })
                        .response
                        .interact(egui::Sense::click());
                    if resp.clicked() {
                        self.tab = tab;
                    }
                    ui.add_space(2.0);
                }

                ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT), |ui| {
                    if !self.detected_ip.is_empty() {
                        ui.label(RichText::new(&self.detected_ip).size(11.0).color(TEXT_LO));
                    }
                    let ready = self.paths.dxgi_dll.exists();
                    ui.label(
                        RichText::new(if ready { "● Ready" } else { "● dxgi.dll missing" })
                            .size(11.5)
                            .color(if ready { OK_GREEN } else { WARN_AMBER }),
                    );
                    ui.add_space(6.0);

                    if self.update_apply_rx.is_some() {
                        ui.add_enabled(
                            false,
                            egui::Button::new(RichText::new("Updating...").size(11.5))
                                .min_size(Vec2::new(ui.available_width(), 26.0)),
                        );
                    } else if self.update_check_rx.is_some() {
                        ui.add_enabled(
                            false,
                            egui::Button::new(RichText::new("Checking...").size(11.5))
                                .min_size(Vec2::new(ui.available_width(), 26.0)),
                        );
                    } else if let Some(ref info) = self.available_update {
                        let btn = egui::Button::new(
                            RichText::new(format!("Update {}", info.tag))
                                .size(11.5)
                                .strong()
                                .color(Color32::WHITE),
                        )
                        .fill(ACCENT)
                        .rounding(Rounding::same(6.0))
                        .min_size(Vec2::new(ui.available_width(), 26.0));
                        if ui.add(btn).clicked() {
                            self.start_update_apply();
                        }
                    } else {
                        let lbl = if self.update_checked_latest {
                            format!("Up to date ({APP_VERSION})")
                        } else {
                            format!("Check Update · {APP_VERSION}")
                        };
                        let btn = egui::Button::new(RichText::new(lbl).size(11.0).color(TEXT_LO))
                            .rounding(Rounding::same(6.0))
                            .min_size(Vec2::new(ui.available_width(), 26.0));
                        if ui.add(btn).clicked() {
                            self.start_update_check();
                        }
                    }
                });
            });

        // === Slim Bottom Bar ===
        egui::TopBottomPanel::bottom("footer")
            .exact_height(60.0)
            .frame(
                egui::Frame::none()
                    .fill(BG_NAV)
                    .stroke(Stroke::new(1.0_f32, BORDER_HAIRLINE))
                    .inner_margin(Margin::symmetric(20.0, 10.0)),
            )
            .show(ctx, |ui| {
                ui.horizontal_centered(|ui| {
                    if !self.status_msg.is_empty() {
                        let col = if self.status_is_err { ACCENT } else { OK_GREEN };
                        ui.label(RichText::new(&self.status_msg).size(12.0).color(col));
                    }

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let play = egui::Button::new(
                            RichText::new("  ▶  PLAY  ").size(14.0).strong().color(Color32::WHITE),
                        )
                        .fill(ACCENT)
                        .rounding(Rounding::same(7.0))
                        .min_size(Vec2::new(132.0, 36.0));
                        if ui.add(play).clicked() {
                            self.save_and_launch();
                        }

                        ui.add_space(6.0);
                        let save = egui::Button::new(RichText::new("Save").size(13.0))
                            .rounding(Rounding::same(7.0))
                            .min_size(Vec2::new(82.0, 36.0));
                        if ui.add(save).clicked() {
                            self.save_all();
                        }
                    });
                });
            });

        // === Main Content ===
        egui::CentralPanel::default()
            .frame(egui::Frame::none().fill(BG_CANVAS).inner_margin(Margin::same(24.0)))
            .show(ctx, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| match self.tab {
                    Tab::Play => self.ui_play(ui, ctx),
                    Tab::Game => self.ui_game(ui),
                    Tab::Graphics => self.ui_graphics(ui),
                    Tab::Controls => self.ui_controls(ui),
                    Tab::Multiplayer => self.ui_multiplayer(ui, ctx),
                    Tab::Events => self.ui_events(ui, ctx),
                    #[cfg(not(windows))]
                    Tab::Proton => self.ui_proton(ui),
                });
            });
    }
}

impl IdacLauncherApp {
    fn ui_play(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        ui.label(RichText::new("Initial D THE ARCADE").size(24.0).strong().color(TEXT_HI));
        ui.add_space(12.0);

        // Minimal Hero Attract Banner
        let (art_file, title, tag, _) = self.current_event_preview();
        surface().show(ui, |ui| {
            let avail_w = ui.available_width();
            let banner_h = (avail_w * 0.40).clamp(180.0, 270.0);
            if let Some(tex) = self.get_art_texture(ctx, art_file) {
                ui.add(
                    egui::Image::new(tex)
                        .fit_to_exact_size(Vec2::new(avail_w, banner_h))
                        .rounding(Rounding::same(6.0)),
                );
            } else {
                egui::Frame::none()
                    .fill(BG_CANVAS)
                    .rounding(Rounding::same(6.0))
                    .show(ui, |ui| {
                        ui.set_min_size(Vec2::new(avail_w, 130.0));
                        ui.centered_and_justified(|ui| {
                            ui.label(RichText::new("INITIAL D · SEASON 5").size(18.0).strong().color(TEXT_LO));
                        });
                    });
            }
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new(tag).size(11.0).strong().color(ACCENT));
                ui.label(RichText::new("·").color(TEXT_LO));
                ui.label(RichText::new(title).size(13.0).strong().color(TEXT_HI));
            });
        });

        ui.add_space(14.0);

        // 3 Minimal Summary Pills
        ui.columns(3, |cols| {
            surface().show(&mut cols[0], |ui| {
                ui.label(RichText::new("DISPLAY").size(10.0).strong().color(TEXT_LO));
                ui.label(
                    RichText::new(format!("{}×{}", self.gfx.width, self.gfx.height))
                        .size(16.0)
                        .strong(),
                );
                let fps = if self.gfx.fps_limit == 0 {
                    "Uncapped".into()
                } else {
                    format!("{} FPS", self.gfx.fps_limit)
                };
                ui.label(RichText::new(format!("{} · {fps}", self.gfx.window_mode.as_str())).size(11.5).color(TEXT_LO));
            });

            surface().show(&mut cols[1], |ui| {
                ui.label(RichText::new("NETWORK").size(10.0).strong().color(TEXT_LO));
                let m = match self.srv.multiplayer_mode {
                    MultiplayerMode::Offline => "Solo",
                    MultiplayerMode::Host => "Host",
                    MultiplayerMode::Client => "Client",
                };
                ui.label(RichText::new(m).size(16.0).strong());
                let seat = if self.srv.cabinet_seat == 0 {
                    "Single Seat".to_owned()
                } else {
                    format!("Cabinet {}", self.srv.cabinet_seat)
                };
                ui.label(RichText::new(seat).size(11.5).color(TEXT_LO));
            });

            surface().show(&mut cols[2], |ui| {
                ui.label(RichText::new("TOOLS").size(10.0).strong().color(TEXT_LO));
                ui.add_space(4.0);
                ui.horizontal_wrapped(|ui| {
                    if ui.small_button("Saves").clicked() {
                        open_path(&self.paths.saves_dir);
                    }
                    if ui.small_button("Log").clicked() {
                        open_path(&self.paths.idacs5_log);
                    }
                    if ui.small_button("UE4 Log").clicked() {
                        open_path(&self.paths.game_log);
                    }
                });
            });
        });
    }

    fn ui_game(&mut self, ui: &mut egui::Ui) {
        ui.label(RichText::new("Game").size(20.0).strong());
        ui.add_space(10.0);

        let valid = is_valid_game_root(&self.gfx.game_root);
        surface().show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new("GAME FOLDER").size(10.0).strong().color(TEXT_LO));
                ui.label(
                    RichText::new(if valid { "● Valid" } else { "● App/ not found" })
                        .size(11.5)
                        .color(if valid { OK_GREEN } else { WARN_AMBER }),
                );
            });
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                let resp = ui.add(
                    egui::TextEdit::singleline(&mut self.gfx.game_root)
                        .hint_text(r"E:\IDACS5")
                        .desired_width(ui.available_width() - 160.0),
                );
                if resp.changed() {
                    self.paths = LauncherPaths::discover(&self.gfx);
                }
                if ui.button("Browse...").clicked() {
                    if let Some(chosen) = pick_folder_dialog(&self.gfx.game_root) {
                        self.gfx.game_root = chosen;
                        self.paths = LauncherPaths::discover(&self.gfx);
                        self.set_ok("Game folder updated");
                    }
                }
                if ui.small_button("Open").clicked() {
                    open_path(Path::new(&self.gfx.game_root));
                }
            });

            ui.add_space(12.0);
            let root = Path::new(self.gfx.game_root.trim());
            let checks = [
                ("App/", root.join("App").is_dir()),
                ("system_config.json", root.join("system_config.json").is_file()),
                ("GameProject-Win64-Shipping.exe", self.paths.game_exe.is_file()),
                ("GameProject-WindowsNoEditor.pak", self.paths.game_pak.is_file()),
            ];
            ui.horizontal_wrapped(|ui| {
                for (name, ok) in checks {
                    ui.label(
                        RichText::new(format!("{} {name}", if ok { "✓" } else { "✗" }))
                            .size(11.5)
                            .color(if ok { OK_GREEN } else { TEXT_LO }),
                    );
                }
            });
        });

        ui.add_space(12.0);

        surface().show(ui, |ui| {
            let has_rt = self.paths.initiald_launcher_exe.exists()
                || self.paths.arcade_launcher_exe.exists();
            let downloading = self.runtime_dl_rx.is_some();
            ui.horizontal(|ui| {
                ui.label(RichText::new("RUNTIME").size(10.0).strong().color(TEXT_LO));
                if downloading {
                    ui.spinner();
                    ui.label(RichText::new("Downloading...").size(11.5).color(WARN_AMBER));
                } else {
                    ui.label(
                        RichText::new(if has_rt { "● Ready" } else { "● Not installed" })
                            .size(11.5)
                            .color(if has_rt { OK_GREEN } else { WARN_AMBER }),
                    );
                }
            });
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                let resp = ui.add(
                    egui::TextEdit::singleline(&mut self.gfx.launcher_root)
                        .hint_text(r"%LOCALAPPDATA%\idacs5\runtime")
                        .desired_width(ui.available_width() - 285.0),
                );
                if resp.changed() {
                    self.paths = LauncherPaths::discover(&self.gfx);
                }
                if ui.add_enabled(!downloading, egui::Button::new("Download Runtime")).clicked() {
                    self.start_runtime_download();
                }
                if ui.button("Browse...").clicked() {
                    if let Some(chosen) = pick_folder_dialog(&self.gfx.launcher_root) {
                        self.gfx.launcher_root = chosen;
                        self.paths = LauncherPaths::discover(&self.gfx);
                        self.set_ok("Runtime folder updated");
                    }
                }
                if ui.small_button("Open").clicked() {
                    open_path(Path::new(&self.gfx.launcher_root));
                }
            });
        });
    }

    fn ui_graphics(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label(RichText::new("Graphics").size(20.0).strong());
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.small_button("Reset").clicked() {
                    let (g, l, p, c, w) = (
                        self.gfx.game_root.clone(),
                        self.gfx.launcher_root.clone(),
                        self.gfx.proton_wine_path.clone(),
                        self.gfx.custom_runners.clone(),
                        self.gfx.wine_prefix.clone(),
                    );
                    self.gfx = GraphicsConfig::default();
                    self.gfx.game_root = g;
                    self.gfx.launcher_root = l;
                    self.gfx.proton_wine_path = p;
                    self.gfx.custom_runners = c;
                    self.gfx.wine_prefix = w;
                    self.set_ok("Reset to defaults");
                }
            });
        });
        ui.add_space(10.0);

        surface().show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                for (w, h, lbl) in [
                    (1280, 720, "720p"),
                    (1600, 900, "900p"),
                    (1920, 1080, "1080p"),
                    (2560, 1440, "1440p"),
                    (3840, 2160, "4K"),
                ] {
                    if ui.selectable_label(self.gfx.width == w && self.gfx.height == h, lbl).clicked() {
                        self.gfx.width = w;
                        self.gfx.height = h;
                    }
                }
            });
            ui.add_space(8.0);

            egui::Grid::new("gfx_basic").num_columns(4).spacing([18.0, 10.0]).show(ui, |ui| {
                ui.label("Resolution");
                ui.horizontal(|ui| {
                    ui.add(egui::DragValue::new(&mut self.gfx.width).range(640..=7680).speed(10));
                    ui.label("×");
                    ui.add(egui::DragValue::new(&mut self.gfx.height).range(480..=4320).speed(10));
                });

                ui.label("Window");
                egui::ComboBox::from_id_salt("wm_cb")
                    .selected_text(match self.gfx.window_mode {
                        WindowMode::Borderless => "Borderless",
                        WindowMode::Fullscreen => "Fullscreen",
                        WindowMode::Windowed => "Windowed",
                    })
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut self.gfx.window_mode, WindowMode::Borderless, "Borderless");
                        ui.selectable_value(&mut self.gfx.window_mode, WindowMode::Fullscreen, "Fullscreen");
                        ui.selectable_value(&mut self.gfx.window_mode, WindowMode::Windowed, "Windowed");
                    });
                ui.end_row();

                ui.label("Render Scale");
                ui.add(egui::Slider::new(&mut self.gfx.resolution_scale, 50..=200).suffix("%"));

                ui.label("FPS Limit");
                egui::ComboBox::from_id_salt("fps_cb")
                    .selected_text(if self.gfx.fps_limit == 0 {
                        "Unlimited".into()
                    } else {
                        format!("{} FPS", self.gfx.fps_limit)
                    })
                    .show_ui(ui, |ui| {
                        for (v, lbl) in [(60, "60"), (90, "90"), (120, "120"), (144, "144"), (240, "240"), (0, "Unlimited")] {
                            ui.selectable_value(&mut self.gfx.fps_limit, v, lbl);
                        }
                    });
                ui.end_row();

                ui.label("Language");
                ui.horizontal(|ui| {
                    ui.selectable_value(&mut self.gfx.culture, "en".into(), "EN");
                    ui.selectable_value(&mut self.gfx.culture, "ja".into(), "JA");
                });

                ui.label("Sync");
                ui.horizontal(|ui| {
                    ui.checkbox(&mut self.gfx.vsync, "VSync");
                    ui.checkbox(&mut self.gfx.keep_aspect_ratio, "16:9");
                });
                ui.end_row();
            });
        });

        ui.add_space(12.0);

        surface().show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new("Quality").strong());
                for (lvl, name) in [(0, "Low"), (1, "Medium"), (2, "High"), (3, "Epic"), (4, "Ultra")] {
                    if ui.button(name).clicked() {
                        self.gfx.apply_preset(lvl);
                        self.set_ok(format!("Preset: {name}"));
                    }
                }
            });

            ui.add_space(8.0);
            egui::CollapsingHeader::new(RichText::new("Advanced UE4 Settings").size(12.5).color(TEXT_LO))
                .default_open(false)
                .show(ui, |ui| {
                    egui::Grid::new("gfx_adv").num_columns(4).spacing([16.0, 8.0]).show(ui, |ui| {
                        quality_combo(ui, "View Distance", "vd", &mut self.gfx.view_distance);
                        quality_combo(ui, "Anti-Aliasing", "aa", &mut self.gfx.anti_aliasing);
                        ui.end_row();

                        quality_combo(ui, "Shadows", "sh", &mut self.gfx.shadows);
                        quality_combo(ui, "Post-Process", "pp", &mut self.gfx.post_process);
                        ui.end_row();

                        quality_combo(ui, "Textures", "tx", &mut self.gfx.textures);
                        quality_combo(ui, "Effects", "fx", &mut self.gfx.effects);
                        ui.end_row();

                        quality_combo(ui, "Foliage", "fl", &mut self.gfx.foliage);
                        quality_combo(ui, "Shading", "sd", &mut self.gfx.shading);
                        ui.end_row();

                        ui.label("AA Method");
                        egui::ComboBox::from_id_salt("aam")
                            .selected_text(self.gfx.aa_method.label())
                            .show_ui(ui, |ui| {
                                for m in [AaMethod::Off, AaMethod::Fxaa, AaMethod::Taa, AaMethod::Msaa] {
                                    ui.selectable_value(&mut self.gfx.aa_method, m, m.label());
                                }
                            });

                        ui.label("Anisotropy");
                        egui::ComboBox::from_id_salt("af")
                            .selected_text(format!("{}x", self.gfx.anisotropy))
                            .show_ui(ui, |ui| {
                                for v in [1u8, 2, 4, 8, 16] {
                                    ui.selectable_value(&mut self.gfx.anisotropy, v, format!("{v}x"));
                                }
                            });
                        ui.end_row();

                        ui.label("Sharpen");
                        ui.add(egui::Slider::new(&mut self.gfx.sharpen, 0.0..=2.0).fixed_decimals(2));

                        ui.label("Motion Blur");
                        level_combo(ui, "mb", &mut self.gfx.motion_blur, &["Off", "Low", "Med", "High", "Max"]);
                        ui.end_row();

                        ui.label("Bloom");
                        level_combo(ui, "bl", &mut self.gfx.bloom, &["Off", "Low", "Med", "High", "Epic", "Ultra"]);

                        ui.label("AO");
                        level_combo(ui, "ao", &mut self.gfx.ambient_occlusion, &["Off", "Low", "Med", "High"]);
                        ui.end_row();

                        ui.label("Depth of Field");
                        level_combo(ui, "dof", &mut self.gfx.depth_of_field, &["Off", "Low", "Med", "High", "Max"]);

                        ui.label("Lens Flare");
                        level_combo(ui, "lf", &mut self.gfx.lens_flare, &["Off", "Low", "Med", "High"]);
                        ui.end_row();
                    });
                });
        });
    }

    fn ui_controls(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label(RichText::new("Controls").size(20.0).strong());
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.small_button("Reset").clicked() {
                    self.ctrl = ControlsConfig::default();
                    self.set_ok("Reset to default gamepad layout");
                }
                if ui.small_button("Face (A/B)").clicked() {
                    self.ctrl.preset_face_buttons();
                    self.set_ok("Applied Face Buttons preset");
                }
                if ui.small_button("Racing (RT/LT)").clicked() {
                    self.ctrl = ControlsConfig::default();
                    self.set_ok("Applied Standard Racing preset");
                }
            });
        });
        ui.add_space(10.0);

        surface().show(ui, |ui| {
            egui::Grid::new("ctrl_top")
                .num_columns(2)
                .spacing([18.0, 10.0])
                .show(ui, |ui| {
                    ui.label("Steering");
                    ui.label(RichText::new("Left Stick / D-Pad").color(TEXT_LO));
                    ui.end_row();

                    ui.label("Stick Deadzone");
                    let mut dz_pct = (self.ctrl.deadzone * 100.0).round() as u32;
                    if ui
                        .add(egui::Slider::new(&mut dz_pct, 0..=30).suffix("%"))
                        .changed()
                    {
                        self.ctrl.deadzone = (dz_pct as f32) / 100.0;
                    }
                    ui.end_row();
                });

            ui.add_space(10.0);
            ui.separator();
            ui.add_space(8.0);

            egui::Grid::new("ctrl_binds")
                .num_columns(3)
                .spacing([16.0, 8.0])
                .show(ui, |ui| {
                    ui.label(RichText::new("Action").size(11.5).strong().color(TEXT_LO));
                    ui.label(RichText::new("Primary").size(11.5).strong().color(TEXT_LO));
                    ui.label(RichText::new("Secondary").size(11.5).strong().color(TEXT_LO));
                    ui.end_row();

                    for (idx, (_, label)) in CONTROL_ACTIONS.iter().enumerate() {
                        ui.label(*label);

                        let pri_lbl = pad_input_label(&self.ctrl.bindings[idx].0);
                        egui::ComboBox::from_id_salt(format!("ctrl_p_{idx}"))
                            .width(150.0)
                            .selected_text(pri_lbl)
                            .show_ui(ui, |ui| {
                                for &(k, name) in PAD_INPUTS {
                                    ui.selectable_value(
                                        &mut self.ctrl.bindings[idx].0,
                                        k.to_owned(),
                                        name,
                                    );
                                }
                            });

                        let sec_lbl = pad_input_label(&self.ctrl.bindings[idx].1);
                        egui::ComboBox::from_id_salt(format!("ctrl_s_{idx}"))
                            .width(150.0)
                            .selected_text(sec_lbl)
                            .show_ui(ui, |ui| {
                                for &(k, name) in PAD_INPUTS {
                                    ui.selectable_value(
                                        &mut self.ctrl.bindings[idx].1,
                                        k.to_owned(),
                                        name,
                                    );
                                }
                            });
                        ui.end_row();
                    }
                });

            ui.add_space(10.0);
            ui.horizontal(|ui| {
                if ui.small_button("Steering Wheel Setup").clicked() {
                    if self.paths.initiald_launcher_exe.is_file() {
                        match Command::new(&self.paths.initiald_launcher_exe).spawn() {
                            Ok(_) => self.set_ok("Opened runtime wheel setup"),
                            Err(e) => self.set_err(format!("Failed to open runtime: {e}")),
                        }
                    } else {
                        self.set_err("Runtime not installed (download it in the Game tab)");
                    }
                }
                ui.label(
                    RichText::new("Saves to rea-initiald/controls.cfg")
                        .size(11.0)
                        .color(TEXT_LO),
                );
            });
        });
    }

    fn ui_multiplayer(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        ui.label(RichText::new("Multiplayer").size(20.0).strong());
        ui.add_space(10.0);

        // 3 Clean Mode Cards
        ui.columns(3, |cols| {
            for (idx, (mode, title, sub)) in [
                (MultiplayerMode::Offline, "Solo", "Offline"),
                (MultiplayerMode::Host, "Host", "Cabinet 1 + Matchmaking"),
                (MultiplayerMode::Client, "Client", "Join via Host IP"),
            ]
            .into_iter()
            .enumerate()
            {
                let active = self.srv.multiplayer_mode == mode;
                let resp = egui::Frame::none()
                    .fill(if active { BG_SURFACE_ACTIVE } else { BG_SURFACE })
                    .stroke(Stroke::new(
                        if active { 1.5_f32 } else { 1.0_f32 },
                        if active { ACCENT } else { BORDER_HAIRLINE },
                    ))
                    .rounding(Rounding::same(10.0))
                    .inner_margin(Margin::same(14.0))
                    .show(&mut cols[idx], |ui| {
                        ui.set_width(ui.available_width());
                        ui.label(RichText::new(title).size(15.0).strong().color(TEXT_HI));
                        ui.label(RichText::new(sub).size(11.5).color(TEXT_LO));
                    })
                    .response
                    .interact(egui::Sense::click());
                if resp.clicked() {
                    let det = self.detected_ip.clone();
                    set_multiplayer_preset(&mut self.srv, mode, &det);
                }
            }
        });

        ui.add_space(12.0);

        // In-Store Cabinet + Host IP
        surface().show(ui, |ui| {
            egui::Grid::new("mp_grid").num_columns(2).spacing([18.0, 12.0]).show(ui, |ui| {
                ui.label("Network Adapter");
                ui.horizontal(|ui| {
                    if self.adapters.is_empty() {
                        let show = if self.detected_ip.is_empty() { "—" } else { &self.detected_ip };
                        ui.label(RichText::new(show).strong());
                    } else {
                        let idx = self.selected_adapter.min(self.adapters.len() - 1);
                        let cur_label = self.adapters[idx].display_label();
                        let prev_idx = idx;
                        egui::ComboBox::from_id_salt("net_adapter_cb")
                            .width(240.0)
                            .selected_text(cur_label)
                            .show_ui(ui, |ui| {
                                for (i, a) in self.adapters.iter().enumerate() {
                                    ui.selectable_value(&mut self.selected_adapter, i, a.display_label());
                                }
                            });
                        if self.selected_adapter != prev_idx {
                            if let Some(a) = self.adapters.get(self.selected_adapter) {
                                self.detected_ip = a.ip.clone();
                                if self.srv.multiplayer_mode == MultiplayerMode::Host {
                                    self.srv.host_ip = a.ip.clone();
                                }
                            }
                        }
                    }
                    if !self.detected_ip.is_empty() && ui.small_button("Copy").clicked() {
                        ctx.copy_text(self.detected_ip.clone());
                        self.set_ok(format!("Copied {}", self.detected_ip));
                    }
                    if ui.small_button("Refresh").clicked() {
                        let prev_ip = self.detected_ip.clone();
                        self.adapters = detect_network_adapters();
                        self.selected_adapter = self
                            .adapters
                            .iter()
                            .position(|a| a.ip == prev_ip)
                            .unwrap_or(0);
                        self.detected_ip = self
                            .adapters
                            .get(self.selected_adapter)
                            .map(|a| a.ip.clone())
                            .unwrap_or_else(detect_radmin_or_lan_ip);
                        if self.srv.multiplayer_mode == MultiplayerMode::Host && !self.detected_ip.is_empty() {
                            self.srv.host_ip = self.detected_ip.clone();
                        }
                    }
                });
                ui.end_row();

                ui.label("Host IP");
                ui.add(
                    egui::TextEdit::singleline(&mut self.srv.host_ip)
                        .hint_text("26.x.x.x")
                        .desired_width(210.0),
                );
                ui.end_row();

                ui.label("In-Store Cabinet");
                ui.horizontal(|ui| {
                    for (seat, lbl) in [(0u8, "Off"), (1, "1"), (2, "2"), (3, "3"), (4, "4")] {
                        let sel = self.srv.cabinet_seat == seat;
                        let btn = egui::Button::new(RichText::new(lbl).strong())
                            .fill(if sel { ACCENT } else { Color32::from_rgb(24, 29, 41) })
                            .rounding(Rounding::same(6.0))
                            .min_size(Vec2::new(38.0, 26.0));
                        if ui.add(btn).clicked() {
                            self.srv.cabinet_seat = seat;
                        }
                    }
                });
                ui.end_row();

                ui.label("Players");
                ui.horizontal(|ui| {
                    for n in [2usize, 3, 4] {
                        ui.selectable_value(&mut self.srv.matching_players, n, format!("{n}P"));
                    }
                });
                ui.end_row();

                ui.label("Max Ping");
                ui.add(egui::Slider::new(&mut self.srv.max_ping_ms, 200..=5000).suffix(" ms"));
                ui.end_row();
            });

            ui.add_space(10.0);
            ui.horizontal(|ui| {
                if ui.small_button("Open Firewall Ports").clicked() {
                    let preferred = self
                        .adapters
                        .get(self.selected_adapter)
                        .map(|a| a.name.as_str());
                    match open_firewall_ports(self.srv.matching_port, self.srv.relay_port, preferred) {
                        Ok(msg) => self.set_ok(msg),
                        Err(e) => self.set_err(e),
                    }
                }
                if self.srv.multiplayer_mode == MultiplayerMode::Client
                    && ui.small_button("Test Connection").clicked()
                {
                    match test_host_connection(&self.srv.host_ip, self.srv.matching_port) {
                        Ok(msg) => self.set_ok(msg),
                        Err(e) => self.set_err(e),
                    }
                }
            });
        });
    }

    fn ui_events(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        ui.label(RichText::new("Events").size(20.0).strong());
        ui.add_space(10.0);

        ui.columns(2, |cols| {
            // Left Column: Minimal Event Selectors
            surface().show(&mut cols[0], |ui| {
                egui::Grid::new("evt_grid").num_columns(2).spacing([12.0, 10.0]).show(ui, |ui| {
                    ui.label("Collabo");
                    let cur_c = COLLABO_OPTIONS
                        .iter()
                        .find(|(id, _)| *id == self.srv.collabo_id)
                        .map(|(_, s)| *s)
                        .unwrap_or("MF Ghost");
                    let prev_c = self.srv.collabo_id;
                    egui::ComboBox::from_id_salt("c_cb")
                        .width(210.0)
                        .selected_text(cur_c)
                        .show_ui(ui, |ui| {
                            for &(id, label) in COLLABO_OPTIONS {
                                ui.selectable_value(&mut self.srv.collabo_id, id, label);
                            }
                        });
                    if self.srv.collabo_id != prev_c {
                        self.preview_focus = EventPreviewFocus::Collabo;
                    }
                    ui.end_row();

                    ui.label("Expansion");
                    let cur_e = EXPANSION_OPTIONS
                        .iter()
                        .find(|(id, _)| *id == self.srv.expansion_content_id)
                        .map(|(_, s)| *s)
                        .unwrap_or("Both");
                    let prev_e = self.srv.expansion_content_id;
                    egui::ComboBox::from_id_salt("e_cb")
                        .width(210.0)
                        .selected_text(cur_e)
                        .show_ui(ui, |ui| {
                            for &(id, label) in EXPANSION_OPTIONS {
                                ui.selectable_value(&mut self.srv.expansion_content_id, id, label);
                            }
                        });
                    if self.srv.expansion_content_id != prev_e {
                        self.preview_focus = EventPreviewFocus::Expansion;
                    }
                    ui.end_row();

                    ui.label("Store Name");
                    ui.add(egui::TextEdit::singleline(&mut self.srv.store_name).desired_width(210.0));
                    ui.end_row();
                });

                ui.add_space(12.0);
                ui.separator();
                ui.add_space(8.0);

                ui.columns(2, |c| {
                    c[0].checkbox(&mut self.srv.enable_stamp_event, "Play Stamp");
                    c[0].checkbox(&mut self.srv.enable_round_event, "Round Event");
                    c[0].checkbox(&mut self.srv.enable_timetrial_event, "Time Trial");
                    c[1].checkbox(&mut self.srv.sandbox_free_tickets, "Sandbox Tickets");
                    c[1].checkbox(&mut self.gfx.auto_card, "Auto-Card");
                    c[1].checkbox(&mut self.gfx.skip_maintenance, "Timewarp");
                });
            });

            // Right Column: Live Game Attract Screen + Rewards Preview
            let (art_file, title, badge, rewards) = self.current_event_preview();
            surface().show(&mut cols[1], |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(badge).size(10.5).strong().color(ACCENT));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        for (f, lbl) in [
                            (EventPreviewFocus::Expansion, "Expansion"),
                            (EventPreviewFocus::Collabo, "Collabo"),
                        ] {
                            ui.selectable_value(&mut self.preview_focus, f, lbl);
                        }
                    });
                });
                ui.add_space(6.0);

                let avail_w = ui.available_width();
                let img_h = (avail_w * 9.0 / 16.0).clamp(160.0, 240.0);
                if let Some(tex) = self.get_art_texture(ctx, art_file) {
                    ui.add(
                        egui::Image::new(tex)
                            .fit_to_exact_size(Vec2::new(avail_w, img_h))
                            .rounding(Rounding::same(6.0)),
                    );
                } else {
                    egui::Frame::none()
                        .fill(BG_CANVAS)
                        .rounding(Rounding::same(6.0))
                        .show(ui, |ui| {
                            ui.set_min_size(Vec2::new(avail_w, img_h));
                            ui.centered_and_justified(|ui| {
                                ui.label(RichText::new("Run extract-event-art.py to load attract screen").size(11.5).color(TEXT_LO));
                            });
                        });
                }

                ui.add_space(10.0);
                ui.label(RichText::new(title).size(15.5).strong().color(TEXT_HI));
                ui.add_space(4.0);
                for r in rewards {
                    ui.label(RichText::new(format!("• {r}")).size(12.0).color(TEXT_LO));
                }
            });
        });
    }

    #[cfg(not(windows))]
    fn ui_proton(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label(RichText::new("Proton / Wine").size(20.0).strong());
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.small_button("Rescan").clicked() {
                    self.refresh_runners();
                    self.set_ok(format!("{} runner(s) found", self.runners.len()));
                }
            });
        });
        ui.add_space(10.0);

        surface().show(ui, |ui| {
            egui::Grid::new("proton_grid").num_columns(2).spacing([14.0, 12.0]).show(ui, |ui| {
                ui.label("Runner");
                if self.runners.is_empty() {
                    ui.label(RichText::new("None detected").color(WARN_AMBER));
                } else {
                    let sel_lbl = self
                        .runners
                        .iter()
                        .find(|r| r.path == self.gfx.proton_wine_path)
                        .map(RunnerEntry::display_label)
                        .unwrap_or_else(|| "Auto".into());
                    egui::ComboBox::from_id_salt("pw_cb")
                        .width(420.0)
                        .selected_text(sel_lbl)
                        .show_ui(ui, |ui| {
                            for r in &self.runners {
                                ui.selectable_value(&mut self.gfx.proton_wine_path, r.path.clone(), r.display_label());
                            }
                        });
                }
                ui.end_row();

                ui.label("Add Custom");
                ui.horizontal(|ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut self.custom_runner_input)
                            .hint_text("~/GE-Proton9-20 or /usr/bin/wine")
                            .desired_width(350.0),
                    );
                    if ui.button("Add").clicked() {
                        let raw = self.custom_runner_input.trim().to_owned();
                        match resolve_custom_runner(&raw) {
                            Ok(entry) => {
                                if !self.gfx.custom_runners.iter().any(|p| p == &entry.path) {
                                    self.gfx.custom_runners.push(entry.path.clone());
                                }
                                self.gfx.proton_wine_path = entry.path.clone();
                                self.custom_runner_input.clear();
                                self.refresh_runners();
                                self.set_ok(format!("Added {}", entry.name));
                            }
                            Err(e) => self.set_err(e),
                        }
                    }
                });
                ui.end_row();

                ui.label("Prefix");
                ui.add(
                    egui::TextEdit::singleline(&mut self.gfx.wine_prefix)
                        .hint_text("~/.local/share/idacs5/wine-prefix/initiald")
                        .desired_width(420.0),
                );
                ui.end_row();

                ui.label("Options");
                ui.horizontal(|ui| {
                    ui.checkbox(&mut self.gfx.enable_esync, "Esync");
                    ui.checkbox(&mut self.gfx.enable_fsync, "Fsync");
                    ui.checkbox(&mut self.gfx.enable_gamescope, "Gamescope");
                });
                ui.end_row();
            });

            if !self.gfx.custom_runners.is_empty() {
                ui.add_space(10.0);
                let mut remove_idx: Option<usize> = None;
                for (i, p) in self.gfx.custom_runners.iter().enumerate() {
                    ui.horizontal(|ui| {
                        if ui.selectable_label(self.gfx.proton_wine_path == *p, p).clicked() {
                            self.gfx.proton_wine_path = p.clone();
                        }
                        if ui.small_button("×").clicked() {
                            remove_idx = Some(i);
                        }
                    });
                }
                if let Some(i) = remove_idx {
                    let rem = self.gfx.custom_runners.remove(i);
                    if self.gfx.proton_wine_path == rem {
                        self.gfx.proton_wine_path.clear();
                    }
                    self.refresh_runners();
                }
            }
        });
    }
}

fn quality_combo(ui: &mut egui::Ui, label: &str, id: &str, value: &mut u8) {
    let names = ["Low", "Medium", "High", "Epic"];
    ui.label(label);
    let idx = (*value as usize).min(names.len() - 1);
    egui::ComboBox::from_id_salt(id)
        .selected_text(names[idx])
        .show_ui(ui, |ui| {
            for (i, n) in names.iter().enumerate() {
                ui.selectable_value(value, i as u8, *n);
            }
        });
}

fn level_combo(ui: &mut egui::Ui, id: &str, value: &mut u8, names: &[&str]) {
    let idx = (*value as usize).min(names.len() - 1);
    egui::ComboBox::from_id_salt(id)
        .selected_text(names[idx])
        .show_ui(ui, |ui| {
            for (i, n) in names.iter().enumerate() {
                ui.selectable_value(value, i as u8, *n);
            }
        });
}

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("IDACS5 PC")
            .with_inner_size([960.0, 620.0])
            .with_min_inner_size([840.0, 560.0]),
        ..Default::default()
    };
    eframe::run_native(
        "IDACS5 PC",
        options,
        Box::new(|cc| Ok(Box::new(IdacLauncherApp::new(cc)))),
    )
}
