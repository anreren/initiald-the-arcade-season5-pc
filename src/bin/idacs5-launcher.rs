#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::path::Path;
use std::process::Command;

use eframe::egui::{self, Color32, Margin, RichText, Rounding, Stroke, Vec2};

use dxgi::launcher_cfg::{
    AaMethod, COLLABO_OPTIONS, EXPANSION_OPTIONS, GraphicsConfig, LauncherPaths,
    SPECIAL_STORY_OPTIONS, WindowMode, detect_radmin_or_lan_ip, launch_game, open_firewall_ports,
    save_all_configs, set_multiplayer_preset,
};
use dxgi::server_config::{MultiplayerMode, ServerConfig};

// === Touge Dark Carbon Palette ===
const BG_DARK: Color32 = Color32::from_rgb(13, 16, 23);
const BG_SIDEBAR: Color32 = Color32::from_rgb(18, 22, 32);
const BG_CARD: Color32 = Color32::from_rgb(23, 28, 40);
const BG_CARD_ACTIVE: Color32 = Color32::from_rgb(31, 39, 56);
const BORDER_SUBTLE: Color32 = Color32::from_rgb(42, 51, 70);
const ACCENT_RED: Color32 = Color32::from_rgb(239, 68, 68);
const ACCENT_AMBER: Color32 = Color32::from_rgb(245, 158, 11);
const ACCENT_CYAN: Color32 = Color32::from_rgb(34, 211, 238);
const ACCENT_GREEN: Color32 = Color32::from_rgb(34, 197, 94);
const TEXT_PRIMARY: Color32 = Color32::from_rgb(241, 245, 249);
const TEXT_MUTED: Color32 = Color32::from_rgb(148, 163, 184);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tab {
    Home,
    Graphics,
    Multiplayer,
    Events,
}

struct IdacLauncherApp {
    tab: Tab,
    gfx: GraphicsConfig,
    srv: ServerConfig,
    paths: LauncherPaths,
    detected_ip: String,
    status_msg: String,
    status_is_err: bool,
}

impl IdacLauncherApp {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        apply_touge_theme(&cc.egui_ctx);

        let default_gfx = GraphicsConfig::default();
        let initial_paths = LauncherPaths::discover(&default_gfx);
        let gfx = GraphicsConfig::load_or_default(&initial_paths.launcher_toml);
        let paths = LauncherPaths::discover(&gfx);
        let srv = ServerConfig::load_or_create(&paths.server_toml);
        let detected_ip = detect_radmin_or_lan_ip();

        Self {
            tab: Tab::Home,
            gfx,
            srv,
            paths,
            detected_ip,
            status_msg: "Pronto para correr.".into(),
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

    fn save_all(&mut self) -> bool {
        self.paths = LauncherPaths::discover(&self.gfx);
        match save_all_configs(&self.gfx, &self.srv, &self.paths) {
            Ok(()) => {
                self.set_ok("Todas as configuracoes foram salvas (Graficos, Multiplayer e Eventos).");
                true
            }
            Err(e) => {
                self.set_err(e);
                false
            }
        }
    }

    fn save_and_launch(&mut self) {
        if !self.save_all() {
            return;
        }
        match launch_game(&self.gfx, &self.paths) {
            Ok(()) => self.set_ok("Initial D THE ARCADE Season 5 iniciado com suporte a controle!"),
            Err(e) => self.set_err(e),
        }
    }
}

fn apply_touge_theme(ctx: &egui::Context) {
    let mut visuals = egui::Visuals::dark();
    visuals.panel_fill = BG_DARK;
    visuals.window_fill = BG_CARD;
    visuals.faint_bg_color = BG_SIDEBAR;
    visuals.extreme_bg_color = Color32::from_rgb(10, 12, 18);
    visuals.widgets.noninteractive.bg_fill = BG_CARD;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, BORDER_SUBTLE);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, TEXT_PRIMARY);
    visuals.widgets.inactive.bg_fill = Color32::from_rgb(30, 36, 52);
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, BORDER_SUBTLE);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, TEXT_PRIMARY);
    visuals.widgets.hovered.bg_fill = Color32::from_rgb(42, 52, 74);
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, ACCENT_RED);
    visuals.widgets.active.bg_fill = ACCENT_RED;
    visuals.widgets.active.fg_stroke = Stroke::new(1.5, Color32::WHITE);
    visuals.selection.bg_fill = Color32::from_rgba_unmultiplied(239, 68, 68, 85);
    visuals.selection.stroke = Stroke::new(1.0, ACCENT_RED);
    ctx.set_visuals(visuals);

    let mut style = (*ctx.style()).clone();
    style.spacing.item_spacing = Vec2::new(10.0, 8.0);
    style.spacing.button_padding = Vec2::new(12.0, 6.0);
    ctx.set_style(style);
}

fn card_frame() -> egui::Frame {
    egui::Frame::none()
        .fill(BG_CARD)
        .stroke(Stroke::new(1.0, BORDER_SUBTLE))
        .rounding(Rounding::same(8.0))
        .inner_margin(Margin::same(14.0))
}

fn section_title(ui: &mut egui::Ui, title: &str, subtitle: &str) {
    ui.label(RichText::new(title).size(16.0).strong().color(TEXT_PRIMARY));
    if !subtitle.is_empty() {
        ui.label(RichText::new(subtitle).size(12.0).color(TEXT_MUTED));
    }
    ui.add_space(6.0);
}

fn status_pill(ui: &mut egui::Ui, label: &str, ok: bool) {
    let color = if ok { ACCENT_GREEN } else { ACCENT_AMBER };
    egui::Frame::none()
        .fill(Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 28))
        .stroke(Stroke::new(1.0, color))
        .rounding(Rounding::same(12.0))
        .inner_margin(Margin::symmetric(10.0, 3.0))
        .show(ui, |ui| {
            ui.label(RichText::new(label).size(11.5).strong().color(color));
        });
}

fn open_in_explorer(path: &Path) {
    let _ = Command::new("explorer").arg(path).spawn();
}

impl eframe::App for IdacLauncherApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // === Left Navigation Sidebar ===
        egui::SidePanel::left("sidebar")
            .resizable(false)
            .exact_width(225.0)
            .frame(
                egui::Frame::none()
                    .fill(BG_SIDEBAR)
                    .stroke(Stroke::new(1.0, BORDER_SUBTLE))
                    .inner_margin(Margin::same(16.0)),
            )
            .show(ctx, |ui| {
                ui.add_space(4.0);
                ui.label(RichText::new("IDACS5 PC").size(24.0).strong().color(ACCENT_RED));
                ui.label(
                    RichText::new("INITIAL D THE ARCADE · S5")
                        .size(10.5)
                        .strong()
                        .color(TEXT_MUTED),
                );
                ui.add_space(16.0);
                ui.separator();
                ui.add_space(10.0);

                for (tab, label, sub) in [
                    (Tab::Home, "Inicio", "Resumo & Status"),
                    (Tab::Graphics, "Graficos", "Tela, UE4 & Nitidez"),
                    (Tab::Multiplayer, "Multiplayer & Cabine", "In-Store PvP & Radmin"),
                    (Tab::Events, "Eventos & Collabs", "Stamp, Kaiji, Touhou"),
                ] {
                    let active = self.tab == tab;
                    let fill = if active { BG_CARD_ACTIVE } else { Color32::TRANSPARENT };
                    let stroke = if active {
                        Stroke::new(1.2, ACCENT_RED)
                    } else {
                        Stroke::NONE
                    };
                    let resp = egui::Frame::none()
                        .fill(fill)
                        .stroke(stroke)
                        .rounding(Rounding::same(8.0))
                        .inner_margin(Margin::symmetric(12.0, 9.0))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.label(
                                RichText::new(label)
                                    .size(14.0)
                                    .strong()
                                    .color(if active { Color32::WHITE } else { TEXT_PRIMARY }),
                            );
                            ui.label(RichText::new(sub).size(11.0).color(TEXT_MUTED));
                        })
                        .response
                        .interact(egui::Sense::click());
                    if resp.clicked() {
                        self.tab = tab;
                    }
                    ui.add_space(4.0);
                }

                ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT), |ui| {
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new("Fisica travada (SteerBrake 0%)\nJusto para Multiplayer")
                            .size(10.5)
                            .color(TEXT_MUTED),
                    );
                    ui.add_space(8.0);
                    let ip_display = if self.detected_ip.is_empty() {
                        "Sem IP Radmin/LAN".to_owned()
                    } else {
                        format!("IP: {}", self.detected_ip)
                    };
                    egui::Frame::none()
                        .fill(BG_CARD)
                        .stroke(Stroke::new(1.0, BORDER_SUBTLE))
                        .rounding(Rounding::same(6.0))
                        .inner_margin(Margin::same(8.0))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.label(
                                RichText::new("REDE DETECTADA")
                                    .size(9.5)
                                    .strong()
                                    .color(ACCENT_CYAN),
                            );
                            ui.label(RichText::new(ip_display).size(12.5).strong().color(TEXT_PRIMARY));
                        });
                });
            });

        // === Bottom Action Bar ===
        egui::TopBottomPanel::bottom("action_bar")
            .exact_height(66.0)
            .frame(
                egui::Frame::none()
                    .fill(BG_SIDEBAR)
                    .stroke(Stroke::new(1.0, BORDER_SUBTLE))
                    .inner_margin(Margin::symmetric(20.0, 12.0)),
            )
            .show(ctx, |ui| {
                ui.horizontal_centered(|ui| {
                    let msg_color = if self.status_is_err {
                        ACCENT_RED
                    } else {
                        ACCENT_GREEN
                    };
                    ui.label(RichText::new(&self.status_msg).size(12.5).color(msg_color));

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let play_btn = egui::Button::new(
                            RichText::new("  ▶  JOGAR AGORA  ")
                                .size(15.0)
                                .strong()
                                .color(Color32::WHITE),
                        )
                        .fill(ACCENT_RED)
                        .rounding(Rounding::same(8.0))
                        .min_size(Vec2::new(180.0, 40.0));
                        if ui.add(play_btn).clicked() {
                            self.save_and_launch();
                        }

                        ui.add_space(8.0);
                        let save_btn = egui::Button::new(
                            RichText::new("Salvar Configuracoes").size(13.5).strong(),
                        )
                        .rounding(Rounding::same(8.0))
                        .min_size(Vec2::new(165.0, 40.0));
                        if ui.add(save_btn).clicked() {
                            self.save_all();
                        }
                    });
                });
            });

        // === Main Content Area ===
        egui::CentralPanel::default()
            .frame(egui::Frame::none().fill(BG_DARK).inner_margin(Margin::same(22.0)))
            .show(ctx, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| match self.tab {
                    Tab::Home => self.ui_home(ui),
                    Tab::Graphics => self.ui_graphics(ui),
                    Tab::Multiplayer => self.ui_multiplayer(ui, ctx),
                    Tab::Events => self.ui_events(ui),
                });
            });
    }
}

impl IdacLauncherApp {
    fn ui_home(&mut self, ui: &mut egui::Ui) {
        ui.label(
            RichText::new("Initial D THE ARCADE — Season 5 PC")
                .size(22.0)
                .strong()
                .color(TEXT_PRIMARY),
        );
        ui.label(
            RichText::new("Launcher autoral unificado: Graficos UE4, In-Store PvP (mesma cabine), Matchmaking Radmin VPN e Eventos.")
                .size(13.0)
                .color(TEXT_MUTED),
        );
        ui.add_space(14.0);

        // Status cards row
        ui.columns(3, |cols| {
            card_frame().show(&mut cols[0], |ui| {
                ui.label(RichText::new("GRAFICOS").size(11.0).strong().color(ACCENT_AMBER));
                ui.add_space(4.0);
                ui.label(
                    RichText::new(format!("{} x {}", self.gfx.width, self.gfx.height))
                        .size(18.0)
                        .strong(),
                );
                let fps_txt = if self.gfx.fps_limit == 0 {
                    "FPS Ilimitado".into()
                } else {
                    format!("{} FPS", self.gfx.fps_limit)
                };
                ui.label(
                    RichText::new(format!(
                        "{} · Escala {}% · {}",
                        self.gfx.window_mode.as_str(),
                        self.gfx.resolution_scale,
                        fps_txt
                    ))
                    .size(12.0)
                    .color(TEXT_MUTED),
                );
                ui.add_space(8.0);
                if ui.button("Ajustar Graficos →").clicked() {
                    self.tab = Tab::Graphics;
                }
            });

            card_frame().show(&mut cols[1], |ui| {
                ui.label(RichText::new("MULTIPLAYER & CABINE").size(11.0).strong().color(ACCENT_CYAN));
                ui.add_space(4.0);
                let mode_label = match self.srv.multiplayer_mode {
                    MultiplayerMode::Offline => "Solo (Offline)",
                    MultiplayerMode::Host => "Host (Servidor)",
                    MultiplayerMode::Client => "Client (Conectar)",
                };
                ui.label(RichText::new(mode_label).size(18.0).strong());
                let seat_txt = if self.srv.cabinet_seat == 0 {
                    "In-Store: Desativado".to_owned()
                } else {
                    format!("Cabine {} · Ping max {}ms", self.srv.cabinet_seat, self.srv.max_ping_ms)
                };
                ui.label(RichText::new(seat_txt).size(12.0).color(TEXT_MUTED));
                ui.add_space(8.0);
                if ui.button("Configurar Rede →").clicked() {
                    self.tab = Tab::Multiplayer;
                }
            });

            card_frame().show(&mut cols[2], |ui| {
                ui.label(RichText::new("EVENTOS & COLLABS").size(11.0).strong().color(ACCENT_RED));
                ui.add_space(4.0);
                let collabo_name = COLLABO_OPTIONS
                    .iter()
                    .find(|(id, _)| *id == self.srv.collabo_id)
                    .map(|(_, n)| *n)
                    .unwrap_or("Custom");
                ui.label(RichText::new(collabo_name).size(14.5).strong());
                let exp_txt = match self.srv.expansion_content_id {
                    99 => "Expansion: Kaiji + Touhou/Taiken",
                    3 => "Expansion: Kaiji",
                    4 => "Expansion: Touhou/Taiken",
                    _ => "Expansion: Off",
                };
                ui.label(RichText::new(exp_txt).size(12.0).color(TEXT_MUTED));
                ui.add_space(8.0);
                if ui.button("Trocar Eventos →").clicked() {
                    self.tab = Tab::Events;
                }
            });
        });

        ui.add_space(14.0);

        // Installation Health Card
        card_frame().show(ui, |ui| {
            section_title(
                ui,
                "Status da Instalacao",
                "Verificacao automatica dos modulos nativos do IDACS5 PC.",
            );
            ui.horizontal_wrapped(|ui| {
                let has_dxgi = self.paths.dxgi_dll.exists();
                let has_pak = self.paths.collab_pak.exists();
                let has_wal = self.paths.arcade_launcher_exe.exists();
                status_pill(
                    ui,
                    if has_dxgi { "dxgi.dll: OK" } else { "dxgi.dll: Ausente" },
                    has_dxgi,
                );
                status_pill(
                    ui,
                    if has_pak { "Collabs _99_P.pak: OK" } else { "_99_P.pak: Ausente" },
                    has_pak,
                );
                status_pill(
                    ui,
                    if has_wal { "arcade-launcher.exe: OK" } else { "arcade-launcher.exe: Nao encontrado" },
                    has_wal,
                );
            });
            ui.add_space(10.0);
            ui.horizontal_wrapped(|ui| {
                if ui.button("Abrir Pasta de Saves").clicked() {
                    open_in_explorer(&self.paths.saves_dir);
                }
                if ui.button("Abrir Log IDACS5 PC").clicked() {
                    open_in_explorer(&self.paths.idacs5_log);
                }
                if ui.button("Abrir Log UE4 (GameProject.log)").clicked() {
                    open_in_explorer(&self.paths.game_log);
                }
            });
        });

        ui.add_space(14.0);

        // Paths Card
        card_frame().show(ui, |ui| {
            section_title(
                ui,
                "Diretorios do Jogo",
                "Altere apenas se o seu jogo ou InitialDLauncher estiver em outro disco.",
            );
            egui::Grid::new("paths_grid")
                .num_columns(2)
                .spacing([12.0, 8.0])
                .show(ui, |ui| {
                    ui.label("Pasta do Jogo (IDACS5):");
                    ui.add(egui::TextEdit::singleline(&mut self.gfx.game_root).desired_width(420.0));
                    ui.end_row();
                    ui.label("Pasta do InitialDLauncher:");
                    ui.add(egui::TextEdit::singleline(&mut self.gfx.launcher_root).desired_width(420.0));
                    ui.end_row();
                });
        });
    }

    fn ui_graphics(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label(RichText::new("Opcoes Graficas (Unreal Engine 4)").size(20.0).strong());
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button("Restaurar Padrao").clicked() {
                    let game_root = self.gfx.game_root.clone();
                    let launcher_root = self.gfx.launcher_root.clone();
                    self.gfx = GraphicsConfig::default();
                    self.gfx.game_root = game_root;
                    self.gfx.launcher_root = launcher_root;
                    self.set_ok("Graficos restaurados para o padrao.");
                }
            });
        });
        ui.label(
            RichText::new("Grava automaticamente em GameUserSettings.ini, Engine.ini e nos argumentos de inicializacao.")
                .size(12.5)
                .color(TEXT_MUTED),
        );
        ui.add_space(12.0);

        // Display & Window Card
        card_frame().show(ui, |ui| {
            section_title(ui, "Tela, Resolucao & Desempenho", "");

            ui.horizontal_wrapped(|ui| {
                ui.label("Presets de Resolucao:");
                for (w, h, lbl) in [
                    (1280, 720, "720p"),
                    (1600, 900, "900p"),
                    (1920, 1080, "1080p"),
                    (2560, 1440, "1440p (2K)"),
                    (3840, 2160, "2160p (4K)"),
                ] {
                    let sel = self.gfx.width == w && self.gfx.height == h;
                    if ui.selectable_label(sel, lbl).clicked() {
                        self.gfx.width = w;
                        self.gfx.height = h;
                    }
                }
            });
            ui.add_space(6.0);

            egui::Grid::new("display_grid")
                .num_columns(4)
                .spacing([16.0, 10.0])
                .show(ui, |ui| {
                    ui.label("Resolucao Manual:");
                    ui.horizontal(|ui| {
                        ui.add(egui::DragValue::new(&mut self.gfx.width).range(640..=7680).speed(10));
                        ui.label("x");
                        ui.add(egui::DragValue::new(&mut self.gfx.height).range(480..=4320).speed(10));
                    });

                    ui.label("Modo de Tela:");
                    egui::ComboBox::from_id_salt("window_mode_cb")
                        .selected_text(match self.gfx.window_mode {
                            WindowMode::Borderless => "Sem Bordas (Borderless)",
                            WindowMode::Fullscreen => "Tela Cheia (Fullscreen)",
                            WindowMode::Windowed => "Janela (Windowed)",
                        })
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut self.gfx.window_mode, WindowMode::Borderless, "Sem Bordas (Borderless)");
                            ui.selectable_value(&mut self.gfx.window_mode, WindowMode::Fullscreen, "Tela Cheia (Fullscreen)");
                            ui.selectable_value(&mut self.gfx.window_mode, WindowMode::Windowed, "Janela (Windowed)");
                        });
                    ui.end_row();

                    ui.label("Escala de Resolucao:");
                    ui.add(egui::Slider::new(&mut self.gfx.resolution_scale, 50..=200).suffix("%"));

                    ui.label("Limite de FPS:");
                    egui::ComboBox::from_id_salt("fps_limit_cb")
                        .selected_text(if self.gfx.fps_limit == 0 {
                            "Ilimitado".to_owned()
                        } else {
                            format!("{} FPS", self.gfx.fps_limit)
                        })
                        .show_ui(ui, |ui| {
                            for (v, lbl) in [
                                (60, "60 FPS (Padrao Arcade)"),
                                (90, "90 FPS"),
                                (120, "120 FPS"),
                                (144, "144 FPS"),
                                (240, "240 FPS"),
                                (0, "Ilimitado (0)"),
                            ] {
                                ui.selectable_value(&mut self.gfx.fps_limit, v, lbl);
                            }
                        });
                    ui.end_row();

                    ui.label("Idioma do Jogo:");
                    ui.horizontal(|ui| {
                        ui.selectable_value(&mut self.gfx.culture, "en".to_owned(), "English (en)");
                        ui.selectable_value(&mut self.gfx.culture, "ja".to_owned(), "日本語 (ja)");
                    });

                    ui.label("Sincronizacao:");
                    ui.horizontal(|ui| {
                        ui.checkbox(&mut self.gfx.vsync, "VSync");
                        ui.checkbox(&mut self.gfx.keep_aspect_ratio, "Manter Aspecto 16:9");
                    });
                    ui.end_row();
                });
        });

        ui.add_space(12.0);

        // UE4 Quality Presets + Scalability Card
        card_frame().show(ui, |ui| {
            section_title(ui, "Qualidade Grafica UE4 (Scalability)", "");
            ui.horizontal_wrapped(|ui| {
                ui.label("Preset Rapido:");
                for (lvl, name) in [
                    (0, "Baixo"),
                    (1, "Medio"),
                    (2, "Alto"),
                    (3, "Epico (Arcade+)"),
                    (4, "Ultra PC (150% SS)"),
                ] {
                    if ui.button(name).clicked() {
                        self.gfx.apply_preset(lvl);
                        self.set_ok(format!("Preset grafico '{name}' aplicado."));
                    }
                }
            });
            ui.add_space(8.0);

            egui::Grid::new("scalability_grid")
                .num_columns(4)
                .spacing([16.0, 10.0])
                .show(ui, |ui| {
                    quality_combo(ui, "Distancia de Visao:", "sg_vd", &mut self.gfx.view_distance);
                    quality_combo(ui, "Anti-Aliasing:", "sg_aa", &mut self.gfx.anti_aliasing);
                    ui.end_row();

                    quality_combo(ui, "Sombras:", "sg_sh", &mut self.gfx.shadows);
                    quality_combo(ui, "Pos-Processamento:", "sg_pp", &mut self.gfx.post_process);
                    ui.end_row();

                    quality_combo(ui, "Texturas:", "sg_tx", &mut self.gfx.textures);
                    quality_combo(ui, "Efeitos (Fumaca/Faiscas):", "sg_fx", &mut self.gfx.effects);
                    ui.end_row();

                    quality_combo(ui, "Vegetacao (Foliage):", "sg_fl", &mut self.gfx.foliage);
                    quality_combo(ui, "Shading / Iluminacao:", "sg_sd", &mut self.gfx.shading);
                    ui.end_row();
                });
        });

        ui.add_space(12.0);

        // Advanced Engine.ini Card
        card_frame().show(ui, |ui| {
            section_title(
                ui,
                "Efeitos Avancados & Nitidez (Engine.ini)",
                "Ajustes finos de imagem aplicados em [SystemSettings].",
            );
            egui::Grid::new("advanced_gfx_grid")
                .num_columns(4)
                .spacing([16.0, 10.0])
                .show(ui, |ui| {
                    ui.label("Metodo de Anti-Aliasing:");
                    egui::ComboBox::from_id_salt("aa_method_cb")
                        .selected_text(self.gfx.aa_method.label())
                        .show_ui(ui, |ui| {
                            for m in [AaMethod::Off, AaMethod::Fxaa, AaMethod::Taa, AaMethod::Msaa] {
                                ui.selectable_value(&mut self.gfx.aa_method, m, m.label());
                            }
                        });

                    ui.label("Filtragem Anisotropica:");
                    egui::ComboBox::from_id_salt("af_cb")
                        .selected_text(format!("{}x", self.gfx.anisotropy))
                        .show_ui(ui, |ui| {
                            for v in [1u8, 2, 4, 8, 16] {
                                ui.selectable_value(&mut self.gfx.anisotropy, v, format!("{v}x"));
                            }
                        });
                    ui.end_row();

                    ui.label("Nitidez (Sharpen):");
                    ui.add(egui::Slider::new(&mut self.gfx.sharpen, 0.0..=2.0).fixed_decimals(2));

                    ui.label("Motion Blur:");
                    level_combo(ui, "mb_cb", &mut self.gfx.motion_blur, &["Desligado", "Baixo", "Medio", "Alto", "Maximo"]);
                    ui.end_row();

                    ui.label("Bloom (Farois/Neon):");
                    level_combo(ui, "bl_cb", &mut self.gfx.bloom, &["Desligado", "Baixo", "Medio", "Alto", "Epico", "Ultra"]);

                    ui.label("Ambient Occlusion:");
                    level_combo(ui, "ao_cb", &mut self.gfx.ambient_occlusion, &["Desligado", "Baixo", "Medio", "Alto"]);
                    ui.end_row();

                    ui.label("Depth of Field (DoF):");
                    level_combo(ui, "dof_cb", &mut self.gfx.depth_of_field, &["Desligado", "Baixo", "Medio", "Alto", "Maximo"]);

                    ui.label("Lens Flare:");
                    level_combo(ui, "lf_cb", &mut self.gfx.lens_flare, &["Desligado", "Baixo", "Medio", "Alto"]);
                    ui.end_row();
                });
        });
    }

    fn ui_multiplayer(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        ui.label(RichText::new("Multiplayer — In-Store PvP & Matchmaking (Radmin VPN / LAN)").size(20.0).strong());
        ui.label(
            RichText::new("Configure em 1 clique para jogar VS na mesma 'cabine' (店内バトル) ou Online PvP com amigos sem precisar de ping 0.")
                .size(12.5)
                .color(TEXT_MUTED),
        );
        ui.add_space(12.0);

        // 3 Big Mode Cards
        ui.columns(3, |cols| {
            let modes = [
                (
                    MultiplayerMode::Offline,
                    "Solo (Offline)",
                    "Single Seat · Sem rede\nIdeal para jogar sozinho",
                ),
                (
                    MultiplayerMode::Host,
                    "Host (Cabine 1 + Servidor)",
                    "Hospeda In-Store PvP (Seat 1)\n+ Matchmaking & Relay UDP",
                ),
                (
                    MultiplayerMode::Client,
                    "Client (Cabine 2 / 3 / 4)",
                    "Conecta no IP do Host\nSave & carros 100% locais",
                ),
            ];
            for (idx, (mode, title, desc)) in modes.into_iter().enumerate() {
                let active = self.srv.multiplayer_mode == mode;
                let frame = egui::Frame::none()
                    .fill(if active { BG_CARD_ACTIVE } else { BG_CARD })
                    .stroke(Stroke::new(
                        if active { 2.0 } else { 1.0 },
                        if active { ACCENT_CYAN } else { BORDER_SUBTLE },
                    ))
                    .rounding(Rounding::same(10.0))
                    .inner_margin(Margin::same(14.0));
                let resp = frame
                    .show(&mut cols[idx], |ui| {
                        ui.set_width(ui.available_width());
                        ui.label(
                            RichText::new(title)
                                .size(14.5)
                                .strong()
                                .color(if active { ACCENT_CYAN } else { TEXT_PRIMARY }),
                        );
                        ui.add_space(4.0);
                        ui.label(RichText::new(desc).size(11.5).color(TEXT_MUTED));
                    })
                    .response
                    .interact(egui::Sense::click());
                if resp.clicked() {
                    let det = self.detected_ip.clone();
                    set_multiplayer_preset(&mut self.srv, mode, &det);
                    self.set_ok(format!("Modo alterado para: {title}. Clique em Salvar ou Jogar."));
                }
            }
        });

        ui.add_space(14.0);

        // Radmin / Host IP Card
        card_frame().show(ui, |ui| {
            section_title(
                ui,
                "Conexao Radmin VPN / LAN",
                "Todos os jogadores devem estar na mesma sala do Radmin VPN (ou na mesma rede local).",
            );

            ui.horizontal_wrapped(|ui| {
                ui.label("Seu IP detectado:");
                let ip_show = if self.detected_ip.is_empty() {
                    "(nenhum)".to_owned()
                } else {
                    self.detected_ip.clone()
                };
                ui.label(RichText::new(&ip_show).size(14.0).strong().color(ACCENT_CYAN));
                if !self.detected_ip.is_empty() && ui.button("Copiar meu IP").clicked() {
                    ctx.copy_text(self.detected_ip.clone());
                    self.set_ok(format!("IP {} copiado para a area de transferencia!", self.detected_ip));
                }
                if ui.button("Atualizar IP").clicked() {
                    self.detected_ip = detect_radmin_or_lan_ip();
                    if self.srv.multiplayer_mode == MultiplayerMode::Host && !self.detected_ip.is_empty() {
                        self.srv.host_ip = self.detected_ip.clone();
                    }
                    self.set_ok("IP da rede atualizado.");
                }
            });

            ui.add_space(8.0);
            egui::Grid::new("mp_ip_grid")
                .num_columns(2)
                .spacing([14.0, 10.0])
                .show(ui, |ui| {
                    let ip_lbl = if self.srv.multiplayer_mode == MultiplayerMode::Client {
                        "IP do Host (Radmin do amigo):"
                    } else {
                        "IP do Host (seu Radmin IP):"
                    };
                    ui.label(ip_lbl);
                    ui.horizontal(|ui| {
                        ui.add(
                            egui::TextEdit::singleline(&mut self.srv.host_ip)
                                .hint_text("ex: 26.15.92.155")
                                .desired_width(220.0),
                        );
                        if self.srv.multiplayer_mode == MultiplayerMode::Host
                            && !self.detected_ip.is_empty()
                            && ui.button("Usar meu IP").clicked()
                        {
                            self.srv.host_ip = self.detected_ip.clone();
                        }
                    });
                    ui.end_row();
                });
        });

        ui.add_space(12.0);

        // In-Store PvP ("VS na mesma cabine") Card
        card_frame().show(ui, |ui| {
            section_title(
                ui,
                "VS na Mesma Cabine (In-Store PvP / 店内バトル)",
                "Cada PC da sala precisa de um numero de Cabine diferente (1 = Host, 2/3/4 = Clients).",
            );
            ui.horizontal_wrapped(|ui| {
                for (seat, lbl) in [
                    (0u8, "Desativado (Solo)"),
                    (1, "Cabine 1 (Host)"),
                    (2, "Cabine 2"),
                    (3, "Cabine 3"),
                    (4, "Cabine 4"),
                ] {
                    let sel = self.srv.cabinet_seat == seat;
                    let btn = egui::Button::new(RichText::new(lbl).strong())
                        .fill(if sel { ACCENT_RED } else { Color32::from_rgb(30, 36, 52) })
                        .rounding(Rounding::same(6.0));
                    if ui.add(btn).clicked() {
                        self.srv.cabinet_seat = seat;
                    }
                }
            });
            ui.add_space(6.0);
            let detail = match self.srv.cabinet_seat {
                0 => "Single Seat (DIPSW 07 · 192.168.158.5) — In-Store PvP fica travado.".to_owned(),
                1 => "Seat 1 Host (DIPSW 03 · 192.168.158.6 · UDP 32410/32411/32420) — In-Store PvP DESBLOQUEADO!".to_owned(),
                s => format!(
                    "Seat {s} Client (UDP 32410/32420 -> {}) — In-Store PvP DESBLOQUEADO!",
                    if self.srv.host_ip.is_empty() {
                        "informe o IP do Host acima"
                    } else {
                        &self.srv.host_ip
                    }
                ),
            };
            ui.label(RichText::new(detail).size(12.0).color(ACCENT_AMBER));
        });

        ui.add_space(12.0);

        // Online Matchmaking & Latency Card
        card_frame().show(ui, |ui| {
            section_title(
                ui,
                "Matchmaking Online & Tolerancia de Ping",
                "Patch em memoria remove o limite rigido de 200ms do arcade para jogar suave no Radmin VPN.",
            );
            egui::Grid::new("mp_tuning_grid")
                .num_columns(2)
                .spacing([16.0, 10.0])
                .show(ui, |ui| {
                    ui.label("Jogadores por Sala (Matchmaking):");
                    ui.horizontal(|ui| {
                        for n in [2usize, 3, 4] {
                            ui.selectable_value(&mut self.srv.matching_players, n, format!("{n} jogadores"));
                        }
                    });
                    ui.end_row();

                    ui.label("Tolerancia Maxima de Ping:");
                    ui.add(egui::Slider::new(&mut self.srv.max_ping_ms, 200..=5000).suffix(" ms"));
                    ui.end_row();

                    ui.label("Portas (Host):");
                    ui.horizontal(|ui| {
                        ui.label("Matching TCP:");
                        ui.add(egui::DragValue::new(&mut self.srv.matching_port).range(1024..=65535));
                        ui.add_space(10.0);
                        ui.label("Relay UDP:");
                        ui.add(egui::DragValue::new(&mut self.srv.relay_port).range(1024..=65535));
                    });
                    ui.end_row();
                });

            ui.add_space(10.0);
            if ui.button("Abrir Portas no Windows Firewall (Admin)").clicked() {
                match open_firewall_ports(self.srv.matching_port, self.srv.relay_port) {
                    Ok(()) => self.set_ok("Solicitacao de Firewall aberta (aceite o UAC para liberar as portas)."),
                    Err(e) => self.set_err(e),
                }
            }
        });
    }

    fn ui_events(&mut self, ui: &mut egui::Ui) {
        ui.label(RichText::new("Eventos Offline & Collabs (Season 5)").size(20.0).strong());
        ui.label(
            RichText::new("Escolha qual Collab, Expansion Mode e eventos ficam ativos no servidor embutido (idac-server.toml).")
                .size(12.5)
                .color(TEXT_MUTED),
        );
        ui.add_space(12.0);

        card_frame().show(ui, |ui| {
            section_title(ui, "Collabs & Modos Especiais", "");
            egui::Grid::new("collab_grid")
                .num_columns(2)
                .spacing([16.0, 10.0])
                .show(ui, |ui| {
                    ui.label("Nome da Loja (Times/Cabine):");
                    ui.add(egui::TextEdit::singleline(&mut self.srv.store_name).desired_width(260.0));
                    ui.end_row();

                    ui.label("Evento Collabo Ativo (Stamp/Rally):");
                    let current_collabo = COLLABO_OPTIONS
                        .iter()
                        .find(|(id, _)| *id == self.srv.collabo_id)
                        .map(|(_, s)| *s)
                        .unwrap_or("12 - MF Ghost (Anime)");
                    egui::ComboBox::from_id_salt("collabo_cb")
                        .width(300.0)
                        .selected_text(current_collabo)
                        .show_ui(ui, |ui| {
                            for &(id, label) in COLLABO_OPTIONS {
                                ui.selectable_value(&mut self.srv.collabo_id, id, label);
                            }
                        });
                    ui.end_row();

                    ui.label("Expansion Mode (Kaiji / Touhou):");
                    let current_exp = EXPANSION_OPTIONS
                        .iter()
                        .find(|(id, _)| *id == self.srv.expansion_content_id)
                        .map(|(_, s)| *s)
                        .unwrap_or("Ambos");
                    egui::ComboBox::from_id_salt("expansion_cb")
                        .width(300.0)
                        .selected_text(current_exp)
                        .show_ui(ui, |ui| {
                            for &(id, label) in EXPANSION_OPTIONS {
                                ui.selectable_value(&mut self.srv.expansion_content_id, id, label);
                            }
                        });
                    ui.end_row();

                    ui.label("Mapa Inicial do Expansion (0..5):");
                    ui.add(egui::Slider::new(&mut self.srv.expansion_map_id, 0..=5));
                    ui.end_row();

                    ui.label("Special Mode no Mode Select:");
                    let current_sp = SPECIAL_STORY_OPTIONS
                        .iter()
                        .find(|(id, _)| *id == self.srv.special_story_type)
                        .map(|(_, s)| *s)
                        .unwrap_or("Desativado");
                    egui::ComboBox::from_id_salt("special_cb")
                        .width(300.0)
                        .selected_text(current_sp)
                        .show_ui(ui, |ui| {
                            for &(id, label) in SPECIAL_STORY_OPTIONS {
                                ui.selectable_value(&mut self.srv.special_story_type, id, label);
                            }
                        });
                    ui.end_row();
                });
        });

        ui.add_space(12.0);

        card_frame().show(ui, |ui| {
            section_title(ui, "Eventos Ativos & Extras", "");
            ui.columns(2, |cols| {
                cols[0].checkbox(&mut self.srv.enable_stamp_event, "Play Stamp / Collab Rally");
                cols[0].checkbox(&mut self.srv.enable_battle_gift_event, "Battle Gift Event");
                cols[0].checkbox(&mut self.srv.enable_round_event, "Round Event");
                cols[0].checkbox(&mut self.srv.enable_timetrial_event, "Time Trial Event");

                cols[1].checkbox(&mut self.srv.enable_league_rewards, "League Rewards");
                cols[1].checkbox(
                    &mut self.srv.sandbox_free_tickets,
                    "Modo Sandbox (Tickets FT/Dressup & Cash)",
                );
                cols[1].separator();
                cols[1].checkbox(&mut self.gfx.auto_card, "Auto-Touch Aime Card ao iniciar");
                cols[1].checkbox(&mut self.gfx.skip_maintenance, "Pular horario de manutencao (Timewarp)");
            });
        });
    }
}

fn quality_combo(ui: &mut egui::Ui, label: &str, id: &str, value: &mut u8) {
    let names = ["Baixo (0)", "Medio (1)", "Alto (2)", "Epico (3)"];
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
            .with_title("IDACS5 PC — Initial D THE ARCADE Season 5 Launcher")
            .with_inner_size([1060.0, 720.0])
            .with_min_inner_size([900.0, 620.0]),
        ..Default::default()
    };
    eframe::run_native(
        "IDACS5 PC Launcher",
        options,
        Box::new(|cc| Ok(Box::new(IdacLauncherApp::new(cc)))),
    )
}
