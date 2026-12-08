//! Launcher configuration, UE4 graphics INI writers, In-Store PvP (`XeLanConfigTA.ini`),
//! WAL userprofile YAML generator, and game launcher helpers for `idacs5-launcher.exe`.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::server_config::{MultiplayerMode, ServerConfig};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowMode {
    Borderless,
    Fullscreen,
    Windowed,
}

impl WindowMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Borderless => "borderless",
            Self::Fullscreen => "fullscreen",
            Self::Windowed => "windowed",
        }
    }

    pub fn parse(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "fullscreen" => Self::Fullscreen,
            "windowed" => Self::Windowed,
            _ => Self::Borderless,
        }
    }

    /// UE4 `FullscreenMode` value (`0 = Fullscreen`, `1 = WindowedFullscreen`, `2 = Windowed`).
    pub fn ue4_mode(self) -> u8 {
        match self {
            Self::Fullscreen => 0,
            Self::Borderless => 1,
            Self::Windowed => 2,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AaMethod {
    Off = 0,
    Fxaa = 1,
    Taa = 2,
    Msaa = 3,
}

impl AaMethod {
    pub fn from_u8(v: u8) -> Self {
        match v {
            0 => Self::Off,
            1 => Self::Fxaa,
            3 => Self::Msaa,
            _ => Self::Taa,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Off => "Off",
            Self::Fxaa => "FXAA (Fast)",
            Self::Taa => "TAA (UE4 Default)",
            Self::Msaa => "MSAA (Sharp)",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct GraphicsConfig {
    // Display & Window
    pub width: u32,
    pub height: u32,
    pub window_mode: WindowMode,
    pub keep_aspect_ratio: bool,
    pub culture: String, // "en" or "ja"
    pub vsync: bool,
    pub fps_limit: u32, // 0 = unlimited, 60, 120, 144, etc.
    pub resolution_scale: u32, // 50..200 (%)

    // UE4 Scalability (0 = Low, 1 = Medium, 2 = High, 3 = Epic)
    pub view_distance: u8,
    pub anti_aliasing: u8,
    pub shadows: u8,
    pub post_process: u8,
    pub textures: u8,
    pub effects: u8,
    pub foliage: u8,
    pub shading: u8,

    // Advanced Engine.ini [SystemSettings]
    pub aa_method: AaMethod,
    pub anisotropy: u8,       // 1, 2, 4, 8, 16
    pub sharpen: f32,         // 0.0 .. 2.0
    pub motion_blur: u8,      // 0..4
    pub bloom: u8,            // 0..5
    pub ambient_occlusion: u8,// 0..3
    pub depth_of_field: u8,   // 0..4
    pub lens_flare: u8,       // 0..3

    // Arcade launcher extras
    pub auto_card: bool,
    pub skip_maintenance: bool,
    pub launcher_root: String,
    pub game_root: String,

    // Linux Proton / Wine settings
    pub proton_wine_path: String,
    pub custom_runners: Vec<String>,
    pub wine_prefix: String,
    pub enable_esync: bool,
    pub enable_fsync: bool,
    pub enable_gamescope: bool,
}

impl Default for GraphicsConfig {
    fn default() -> Self {
        #[cfg(windows)]
        let (launcher_root, game_root, wine_prefix) = (
            r"E:\InitialDLauncher".to_owned(),
            r"E:\IDACS5".to_owned(),
            String::new(),
        );
        #[cfg(not(windows))]
        let (launcher_root, game_root, wine_prefix) = {
            let home = std::env::var("HOME").unwrap_or_else(|_| "/home/user".into());
            (
                format!("{home}/InitialDLauncher"),
                format!("{home}/IDACS5"),
                format!("{home}/.local/share/idacs5/wine-prefix/initiald"),
            )
        };

        Self {
            width: 1920,
            height: 1080,
            window_mode: WindowMode::Borderless,
            keep_aspect_ratio: false,
            culture: "en".into(),
            vsync: false,
            fps_limit: 60,
            resolution_scale: 100,
            view_distance: 3,
            anti_aliasing: 3,
            shadows: 3,
            post_process: 3,
            textures: 3,
            effects: 3,
            foliage: 3,
            shading: 3,
            aa_method: AaMethod::Taa,
            anisotropy: 16,
            sharpen: 0.4,
            motion_blur: 0,
            bloom: 3,
            ambient_occlusion: 2,
            depth_of_field: 1,
            lens_flare: 1,
            auto_card: true,
            skip_maintenance: true,
            launcher_root,
            game_root,
            proton_wine_path: String::new(),
            custom_runners: Vec::new(),
            wine_prefix,
            enable_esync: true,
            enable_fsync: true,
            enable_gamescope: false,
        }
    }
}

impl GraphicsConfig {
    pub fn apply_preset(&mut self, level: u8) {
        match level {
            0 => {
                // Low
                self.resolution_scale = 85;
                self.view_distance = 0;
                self.anti_aliasing = 0;
                self.shadows = 0;
                self.post_process = 0;
                self.textures = 1;
                self.effects = 0;
                self.foliage = 0;
                self.shading = 0;
                self.aa_method = AaMethod::Off;
                self.anisotropy = 2;
                self.motion_blur = 0;
                self.bloom = 0;
                self.ambient_occlusion = 0;
                self.depth_of_field = 0;
                self.lens_flare = 0;
            }
            1 => {
                // Medium
                self.resolution_scale = 100;
                self.view_distance = 1;
                self.anti_aliasing = 1;
                self.shadows = 1;
                self.post_process = 1;
                self.textures = 2;
                self.effects = 1;
                self.foliage = 1;
                self.shading = 1;
                self.aa_method = AaMethod::Fxaa;
                self.anisotropy = 4;
                self.motion_blur = 0;
                self.bloom = 2;
                self.ambient_occlusion = 1;
                self.depth_of_field = 0;
                self.lens_flare = 0;
            }
            2 => {
                // High
                self.resolution_scale = 100;
                self.view_distance = 2;
                self.anti_aliasing = 2;
                self.shadows = 2;
                self.post_process = 2;
                self.textures = 3;
                self.effects = 2;
                self.foliage = 2;
                self.shading = 2;
                self.aa_method = AaMethod::Taa;
                self.anisotropy = 8;
                self.motion_blur = 0;
                self.bloom = 3;
                self.ambient_occlusion = 2;
                self.depth_of_field = 1;
                self.lens_flare = 1;
            }
            3 => {
                // Epic (Arcade+ Default)
                self.resolution_scale = 100;
                self.view_distance = 3;
                self.anti_aliasing = 3;
                self.shadows = 3;
                self.post_process = 3;
                self.textures = 3;
                self.effects = 3;
                self.foliage = 3;
                self.shading = 3;
                self.aa_method = AaMethod::Taa;
                self.anisotropy = 16;
                self.sharpen = 0.4;
                self.motion_blur = 0;
                self.bloom = 4;
                self.ambient_occlusion = 3;
                self.depth_of_field = 2;
                self.lens_flare = 2;
            }
            _ => {
                // Ultra PC (150% Supersampling + 16x AF + Sharpen)
                self.resolution_scale = 150;
                self.view_distance = 3;
                self.anti_aliasing = 3;
                self.shadows = 3;
                self.post_process = 3;
                self.textures = 3;
                self.effects = 3;
                self.foliage = 3;
                self.shading = 3;
                self.aa_method = AaMethod::Taa;
                self.anisotropy = 16;
                self.sharpen = 0.6;
                self.motion_blur = 0;
                self.bloom = 5;
                self.ambient_occlusion = 3;
                self.depth_of_field = 2;
                self.lens_flare = 2;
            }
        }
    }

    pub fn parse_toml(text: &str) -> Self {
        let mut g = Self::default();
        for raw in text.lines() {
            let line = raw.split('#').next().unwrap_or("").trim();
            let Some((k, v)) = line.split_once('=') else {
                continue;
            };
            let key = k.trim().to_ascii_lowercase();
            let val = v.trim().trim_matches('"').trim_matches('\'');
            match key.as_str() {
                "width" => if let Ok(n) = val.parse::<u32>() { g.width = n.clamp(640, 7680); },
                "height" => if let Ok(n) = val.parse::<u32>() { g.height = n.clamp(480, 4320); },
                "window_mode" => g.window_mode = WindowMode::parse(val),
                "keep_aspect_ratio" => g.keep_aspect_ratio = val == "true" || val == "1",
                "culture" => if val == "en" || val == "ja" { g.culture = val.to_owned(); },
                "vsync" => g.vsync = val == "true" || val == "1",
                "fps_limit" => if let Ok(n) = val.parse::<u32>() { g.fps_limit = n.min(360); },
                "resolution_scale" => if let Ok(n) = val.parse::<u32>() { g.resolution_scale = n.clamp(50, 200); },
                "view_distance" => if let Ok(n) = val.parse::<u8>() { g.view_distance = n.min(3); },
                "anti_aliasing" => if let Ok(n) = val.parse::<u8>() { g.anti_aliasing = n.min(3); },
                "shadows" => if let Ok(n) = val.parse::<u8>() { g.shadows = n.min(3); },
                "post_process" => if let Ok(n) = val.parse::<u8>() { g.post_process = n.min(3); },
                "textures" => if let Ok(n) = val.parse::<u8>() { g.textures = n.min(3); },
                "effects" => if let Ok(n) = val.parse::<u8>() { g.effects = n.min(3); },
                "foliage" => if let Ok(n) = val.parse::<u8>() { g.foliage = n.min(3); },
                "shading" => if let Ok(n) = val.parse::<u8>() { g.shading = n.min(3); },
                "aa_method" => if let Ok(n) = val.parse::<u8>() { g.aa_method = AaMethod::from_u8(n); },
                "anisotropy" => if let Ok(n) = val.parse::<u8>() { g.anisotropy = n.clamp(1, 16); },
                "sharpen" => if let Ok(f) = val.parse::<f32>() { g.sharpen = f.clamp(0.0, 2.0); },
                "motion_blur" => if let Ok(n) = val.parse::<u8>() { g.motion_blur = n.min(4); },
                "bloom" => if let Ok(n) = val.parse::<u8>() { g.bloom = n.min(5); },
                "ambient_occlusion" => if let Ok(n) = val.parse::<u8>() { g.ambient_occlusion = n.min(3); },
                "depth_of_field" => if let Ok(n) = val.parse::<u8>() { g.depth_of_field = n.min(4); },
                "lens_flare" => if let Ok(n) = val.parse::<u8>() { g.lens_flare = n.min(3); },
                "auto_card" => g.auto_card = val == "true" || val == "1",
                "skip_maintenance" => g.skip_maintenance = val == "true" || val == "1",
                "launcher_root" => if !val.is_empty() { g.launcher_root = val.to_owned(); },
                "game_root" => if !val.is_empty() { g.game_root = val.to_owned(); },
                "proton_wine_path" => g.proton_wine_path = val.to_owned(),
                "custom_runners" => {
                    g.custom_runners = val
                        .split('|')
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        .map(str::to_owned)
                        .collect();
                }
                "wine_prefix" => if !val.is_empty() { g.wine_prefix = val.to_owned(); },
                "enable_esync" => g.enable_esync = val == "true" || val == "1",
                "enable_fsync" => g.enable_fsync = val == "true" || val == "1",
                "enable_gamescope" => g.enable_gamescope = val == "true" || val == "1",
                _ => {}
            }
        }
        g
    }

    pub fn to_toml(&self) -> String {
        format!(
            "# IDACS5 PC Launcher — Graphics & Runtime Settings\n\
             width = {}\n\
             height = {}\n\
             window_mode = \"{}\"\n\
             keep_aspect_ratio = {}\n\
             culture = \"{}\"\n\
             vsync = {}\n\
             fps_limit = {}\n\
             resolution_scale = {}\n\
             view_distance = {}\n\
             anti_aliasing = {}\n\
             shadows = {}\n\
             post_process = {}\n\
             textures = {}\n\
             effects = {}\n\
             foliage = {}\n\
             shading = {}\n\
             aa_method = {}\n\
             anisotropy = {}\n\
             sharpen = {:.2}\n\
             motion_blur = {}\n\
             bloom = {}\n\
             ambient_occlusion = {}\n\
             depth_of_field = {}\n\
             lens_flare = {}\n\
             auto_card = {}\n\
             skip_maintenance = {}\n\
             launcher_root = \"{}\"\n\
             game_root = \"{}\"\n\
             proton_wine_path = \"{}\"\n\
             custom_runners = \"{}\"\n\
             wine_prefix = \"{}\"\n\
             enable_esync = {}\n\
             enable_fsync = {}\n\
             enable_gamescope = {}\n",
            self.width,
            self.height,
            self.window_mode.as_str(),
            self.keep_aspect_ratio,
            self.culture,
            self.vsync,
            self.fps_limit,
            self.resolution_scale,
            self.view_distance,
            self.anti_aliasing,
            self.shadows,
            self.post_process,
            self.textures,
            self.effects,
            self.foliage,
            self.shading,
            self.aa_method as u8,
            self.anisotropy,
            self.sharpen,
            self.motion_blur,
            self.bloom,
            self.ambient_occlusion,
            self.depth_of_field,
            self.lens_flare,
            self.auto_card,
            self.skip_maintenance,
            self.launcher_root.replace('"', ""),
            self.game_root.replace('"', ""),
            self.proton_wine_path.replace('"', ""),
            self.custom_runners.join("|").replace('"', ""),
            self.wine_prefix.replace('"', ""),
            self.enable_esync,
            self.enable_fsync,
            self.enable_gamescope,
        )
    }

    pub fn load_or_default(path: &Path) -> Self {
        fs::read_to_string(path)
            .map(|s| Self::parse_toml(&s))
            .unwrap_or_default()
    }

    pub fn save_to(&self, path: &Path) -> std::io::Result<()> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(path, self.to_toml())
    }

    /// Generates UE4 `GameUserSettings.ini` content.
    pub fn build_game_user_settings_ini(&self) -> String {
        let mode = self.window_mode.ue4_mode();
        let vsync = if self.vsync { "True" } else { "False" };
        format!(
            "[/Script/Engine.GameUserSettings]\r\n\
             bUseVSync={vsync}\r\n\
             bUseDynamicResolution=False\r\n\
             ResolutionSizeX={}\r\n\
             ResolutionSizeY={}\r\n\
             LastUserConfirmedResolutionSizeX={}\r\n\
             LastUserConfirmedResolutionSizeY={}\r\n\
             WindowPosX=-1\r\n\
             WindowPosY=-1\r\n\
             FullscreenMode={mode}\r\n\
             LastConfirmedFullscreenMode={mode}\r\n\
             PreferredFullscreenMode={mode}\r\n\
             FrameRateLimit={:.6}\r\n\
             DesiredScreenWidth={}\r\n\
             DesiredScreenHeight={}\r\n\
             LastUserConfirmedDesiredScreenWidth={}\r\n\
             LastUserConfirmedDesiredScreenHeight={}\r\n\
             Version=5\r\n\
             \r\n\
             [ScalabilityGroups]\r\n\
             sg.ResolutionQuality={:.6}\r\n\
             sg.ViewDistanceQuality={}\r\n\
             sg.AntiAliasingQuality={}\r\n\
             sg.ShadowQuality={}\r\n\
             sg.PostProcessQuality={}\r\n\
             sg.TextureQuality={}\r\n\
             sg.EffectsQuality={}\r\n\
             sg.FoliageQuality={}\r\n\
             sg.ShadingQuality={}\r\n",
            self.width,
            self.height,
            self.width,
            self.height,
            self.fps_limit as f32,
            self.width,
            self.height,
            self.width,
            self.height,
            self.resolution_scale as f32,
            self.view_distance,
            self.anti_aliasing,
            self.shadows,
            self.post_process,
            self.textures,
            self.effects,
            self.foliage,
            self.shading,
        )
    }

    /// Merges `[SystemSettings]` into existing `Engine.ini` while preserving `[Core.System]` etc.
    pub fn merge_engine_ini(&self, existing: &str) -> String {
        let mut kept = Vec::new();
        let mut in_sys = false;
        for line in existing.lines() {
            let trimmed = line.trim();
            if trimmed.starts_with('[') && trimmed.ends_with(']') {
                in_sys = trimmed.eq_ignore_ascii_case("[SystemSettings]");
            }
            if !in_sys {
                kept.push(line);
            }
        }
        let mut base = kept.join("\r\n").trim_end().to_owned();
        if !base.is_empty() {
            base.push_str("\r\n\r\n");
        }
        let vsync_int = if self.vsync { 1 } else { 0 };
        base.push_str(&format!(
            "[SystemSettings]\r\n\
             r.ScreenPercentage={}\r\n\
             r.DefaultFeature.AntiAliasing={}\r\n\
             r.MaxAnisotropy={}\r\n\
             r.Tonemapper.Sharpen={:.2}\r\n\
             r.MotionBlurQuality={}\r\n\
             r.BloomQuality={}\r\n\
             r.AmbientOcclusionLevels={}\r\n\
             r.DepthOfFieldQuality={}\r\n\
             r.LensFlareQuality={}\r\n\
             r.VSync={vsync_int}\r\n\
             t.MaxFPS={}\r\n",
            self.resolution_scale,
            self.aa_method as u8,
            self.anisotropy,
            self.sharpen,
            self.motion_blur,
            self.bloom,
            self.ambient_occlusion,
            self.depth_of_field,
            self.lens_flare,
            self.fps_limit,
        ));
        base
    }
}

fn last_ipv4_octet(ip: &str) -> Option<String> {
    let parsed: std::net::Ipv4Addr = ip.trim().parse().ok()?;
    let last = parsed.octets()[3];
    if last == 0 || last == 255 {
        return None;
    }
    Some(last.to_string())
}

/// Generates WAL `userprofiles/alls/initial-d-the-arcade-season-5.yaml` override content.
/// - `WAL_ALLS_DIPSW`: bit 0 (`dipsw1`) = Server (`1` for Seat 1 only, `0` for Clients Seat 2..4);
///   bits 3..4 (`dipsw4`, `dipsw5`) = Seat index (`00`=1, `01`=2, `10`=3, `11`=4).
/// - `WAL_ALLS_HOST` (`addrsuffix`): uses the local VPN/LAN IP's last octet when available so
///   ZeroTier / Radmin In-Store matches each player's real adapter suffix.
pub fn build_wal_userprofile_yaml(gfx: &GraphicsConfig, srv: &ServerConfig) -> String {
    let (dipsw, default_octet) = match srv.cabinet_seat {
        1 => ("03", "6"),
        2 => ("0A", "7"),
        3 => ("12", "8"),
        4 => ("1A", "9"),
        _ => ("07", "5"),
    };
    let local_ip = if srv.cabinet_seat == 1 && !srv.host_ip.trim().is_empty() {
        srv.host_ip.trim().to_owned()
    } else {
        detect_radmin_or_lan_ip()
    };
    let (subnet, router, host_octet) = if srv.cabinet_seat >= 1 {
        let parts: Vec<&str> = local_ip.split('.').collect();
        if parts.len() == 4 && parts[0] == "192" && parts[1] == "168" {
            (
                format!("{}.{}.{}.0", parts[0], parts[1], parts[2]),
                format!("{}.{}.{}.254", parts[0], parts[1], parts[2]),
                parts[3].to_owned(),
            )
        } else {
            (
                "192.168.158.0".to_owned(),
                "192.168.158.254".to_owned(),
                last_ipv4_octet(&local_ip).unwrap_or_else(|| default_octet.to_owned()),
            )
        }
    } else {
        (
            "192.168.158.0".to_owned(),
            "192.168.158.254".to_owned(),
            default_octet.to_owned(),
        )
    };
    let mut args = vec![
        "launch=Cabinet".to_owned(),
        "-Master".to_owned(),
        format!("-culture={}", gfx.culture),
        format!("-ResX={}", gfx.width),
        format!("-ResY={}", gfx.height),
        "-NotInstalled".to_owned(),
    ];
    match gfx.window_mode {
        WindowMode::Fullscreen => args.push("-fullscreen".to_owned()),
        WindowMode::Windowed => args.push("-windowed".to_owned()),
        WindowMode::Borderless => {}
    }

    let popup = match gfx.window_mode {
        WindowMode::Borderless => "1",
        WindowMode::Fullscreen | WindowMode::Windowed => "0",
    };
    let keep_aspect = if gfx.keep_aspect_ratio { "1" } else { "0" };
    let auto_card = if gfx.auto_card { "1" } else { "0" };
    let timewarp = if gfx.skip_maintenance { "1" } else { "0" };

    let args_yaml = args.join(", ");
    format!(
        "# Managed by IDACS5 PC Launcher — do not edit systemprofiles\n\
         args: [{args_yaml}]\n\
         env:\n\
         \x20\x20WAL_ALLS_DIPSW: \"{dipsw}\"\n\
         \x20\x20WAL_ALLS_SUBNET: \"{subnet}\"\n\
         \x20\x20WAL_ALLS_HOST: \"{host_octet}\"\n\
         \x20\x20WAL_ALLS_ROUTER: \"{router}\"\n\
         \x20\x20WAL_WINDOW_POPUP: \"{popup}\"\n\
         \x20\x20WAL_KEEP_ASPECT_RATIO: \"{keep_aspect}\"\n\
         \x20\x20WAL_ALLS_AUTO_CARD: \"{auto_card}\"\n\
         \x20\x20WAL_ALLS_TIMEWARP: \"{timewarp}\"\n\
         input:\n\
         \x20\x20keyboard:\n\
         \x20\x20\x20\x20p1:\n\
         \x20\x20\x20\x20\x20\x20KEY_LEFT: left\n\
         \x20\x20\x20\x20\x20\x20KEY_RIGHT: right\n\
         \x20\x20\x20\x20\x20\x20KEY_UP: accel,up\n\
         \x20\x20\x20\x20\x20\x20KEY_DOWN: brake,down\n\
         \x20\x20\x20\x20\x20\x20KEY_LEFTCTRL: b1\n\
         \x20\x20\x20\x20\x20\x20KEY_A: b6\n\
         \x20\x20\x20\x20\x20\x20KEY_S: b7\n\
         \x20\x20\x20\x20\x20\x20KEY_KP1: kp1\n\
         \x20\x20\x20\x20\x20\x20KEY_KP2: kp2\n\
         \x20\x20\x20\x20\x20\x20KEY_KP3: kp3\n\
         \x20\x20\x20\x20\x20\x20KEY_KP4: kp4\n\
         \x20\x20\x20\x20\x20\x20KEY_KP5: kp5\n\
         \x20\x20\x20\x20\x20\x20KEY_KP6: kp6\n"
    )
}

/// Generates `XeLanConfigTA.ini` content for In-Store PvP (`cabinet_seat` 1..4), or `None` for Solo (`0`).
/// When `host_ip` is provided, BOTH Host (Seat 1) and Clients (Seat 2..4) use direct unicast
/// (`FIND_TYPE=1`, `LAN_SERVER_IP=<host_ip>`) so Windows does not bind Seat 1 to a virtual
/// WSL/Hyper-V adapter (e.g. `172.x.x.x`) via `255.255.255.255` broadcast.
pub fn build_xelan_ta_ini(srv: &ServerConfig) -> Option<String> {
    if srv.cabinet_seat == 0 {
        return None;
    }
    let seat = srv.cabinet_seat.min(4);
    let is_lan_server = if seat == 1 { 1 } else { 0 };
    let ip = srv.host_ip.trim();
    let (find_type, server_ip) = if !ip.is_empty() {
        (1, ip)
    } else {
        (0, "255.255.255.255")
    };
    Some(format!(
        "; Managed by IDACS5 PC Launcher — Seat {seat} ({})\r\n\
         CONFIG_VER,1006,\r\n\
         CONFIG_LIB_USE,1,\r\n\
         DEBUG_LOG_UDP_CLIENT,0,\r\n\
         TENTATIVE_CABINET_NO,{seat},\r\n\
         TENTATIVE_LAN_SERVER_ON,{is_lan_server},\r\n\
         TENTATIVE_LAN_SERVER_FIND_TYPE,{find_type},\r\n\
         TENTATIVE_LAN_SERVER_IP,{server_ip},\r\n\
         TENTATIVE_LAN_SERVER_PORT,32410,\r\n\
         TENTATIVE_LAN_MATCH_PORT,32420,\r\n\
         LAN_CLIENT_FILTER_ON,0,\r\n",
        srv.multiplayer_mode.as_str()
    ))
}

#[derive(Debug, Clone)]
pub struct LauncherPaths {
    pub app_dir: PathBuf,
    pub server_toml: PathBuf,
    pub launcher_toml: PathBuf,
    pub wal_root: PathBuf,
    pub runtime_dir: PathBuf,
    pub wal_userprofile_yaml: PathBuf,
    pub ue4_config_dir: PathBuf,
    pub dxgi_dll: PathBuf,
    pub collab_pak: PathBuf,
    pub xelan_ta_ini: PathBuf,
    pub wal_xelan_ta_ini: PathBuf,
    pub controls_cfg: PathBuf,
    pub ta5_settings_cfg: PathBuf,
    pub initiald_launcher_exe: PathBuf,
    pub arcade_launcher_exe: PathBuf,
    pub idacs5_log: PathBuf,
    pub game_log: PathBuf,
    pub saves_dir: PathBuf,
    pub event_art_dir: PathBuf,
    pub game_exe: PathBuf,
    pub game_pak: PathBuf,
}

impl LauncherPaths {
    pub fn discover(gfx: &GraphicsConfig) -> Self {
        #[cfg(windows)]
        let (app_dir, wal_base) = {
            let local = std::env::var("LOCALAPPDATA").unwrap_or_else(|_| ".".into());
            (
                PathBuf::from(&local).join("idacs5"),
                PathBuf::from(&local).join("rea-initiald"),
            )
        };
        #[cfg(not(windows))]
        let (app_dir, wal_base) = {
            let base = std::env::var("XDG_DATA_HOME")
                .ok()
                .filter(|s| !s.is_empty())
                .map(PathBuf::from)
                .unwrap_or_else(|| {
                    let home = std::env::var("HOME").unwrap_or_else(|_| ".".into());
                    PathBuf::from(home).join(".local/share")
                });
            (base.join("idacs5"), base.join("rea-initiald"))
        };

        let wal_root = wal_base.join("wal");
        let run_dir = wal_root
            .join("run")
            .join("alls")
            .join("initial-d-the-arcade-season-5");
        let runtime_dir = wal_base.join("runtimes").join("ta5");
        let ue4_config_dir = run_dir
            .join("App/DAC/WindowsNoEditor/GameProject/Saved/Config/WindowsNoEditor");

        let launcher_bin = if cfg!(windows) {
            "initiald-launcher.exe"
        } else {
            "initiald-launcher"
        };
        let wal_bin = if cfg!(windows) {
            "components/wal/arcade-launcher.exe"
        } else {
            "components/wal/arcade-launcher"
        };

        Self {
            server_toml: app_dir.join("idac-server.toml"),
            launcher_toml: app_dir.join("idacs5-launcher.toml"),
            wal_userprofile_yaml: wal_root
                .join("userprofiles/alls/initial-d-the-arcade-season-5.yaml"),
            dxgi_dll: run_dir.join("App/DAC/WindowsNoEditor/GameProject/Binaries/Win64/dxgi.dll"),
            collab_pak: runtime_dir.join(
                "App/DAC/WindowsNoEditor/GameProject/Content/Paks/GameProject-WindowsNoEditor_99_P.pak",
            ),
            xelan_ta_ini: PathBuf::from(&gfx.game_root)
                .join("App/DAC/WindowsNoEditor/GameProject/Plugins/XeLan/Content/XeLanConfigTA.ini"),
            wal_xelan_ta_ini: run_dir
                .join("App/DAC/WindowsNoEditor/GameProject/Plugins/XeLan/Content/XeLanConfigTA.ini"),
            controls_cfg: wal_base.join("controls.cfg"),
            ta5_settings_cfg: wal_base.join("settings/ta5.cfg"),
            initiald_launcher_exe: PathBuf::from(&gfx.launcher_root).join(launcher_bin),
            arcade_launcher_exe: PathBuf::from(&gfx.launcher_root).join(wal_bin),
            idacs5_log: app_dir.join("idacs5-pc.log"),
            game_log: run_dir.join("App/DAC/WindowsNoEditor/GameProject/Saved/Logs/GameProject.log"),
            saves_dir: app_dir.clone(),
            event_art_dir: app_dir.join("event-art"),
            game_exe: PathBuf::from(&gfx.game_root)
                .join("App/DAC/WindowsNoEditor/GameProject/Binaries/Win64/GameProject-Win64-Shipping.exe"),
            game_pak: PathBuf::from(&gfx.game_root)
                .join("App/DAC/WindowsNoEditor/GameProject/Content/Paks/GameProject-WindowsNoEditor.pak"),
            ue4_config_dir,
            runtime_dir,
            wal_root,
            app_dir,
        }
    }
}

/// All gamepad inputs supported by `InitialDLauncher` (`controls.cfg`).
pub const PAD_INPUTS: &[(&str, &str)] = &[
    ("none", "None"),
    ("rt", "RT / R2"),
    ("lt", "LT / L2"),
    ("rb", "RB / R1"),
    ("lb", "LB / L1"),
    ("a", "A / Cross"),
    ("b", "B / Circle"),
    ("x", "X / Square"),
    ("y", "Y / Triangle"),
    ("start", "START / Options"),
    ("back", "BACK / Share"),
    ("l3", "L3"),
    ("r3", "R3"),
    ("guide", "GUIDE / Home"),
];

pub fn pad_input_label(key: &str) -> &'static str {
    PAD_INPUTS
        .iter()
        .find(|(k, _)| k.eq_ignore_ascii_case(key.trim()))
        .map(|(_, l)| *l)
        .unwrap_or("None")
}

/// Ordered cabinet actions matching `initiald-core::input::Button` + `Action`.
pub const CONTROL_ACTIONS: &[(&str, &str)] = &[
    ("pad_accel", "Accelerate"),
    ("pad_brake", "Brake"),
    ("pad_gear_up", "Shift Up"),
    ("pad_gear_down", "Shift Down"),
    ("pad_view", "View Change"),
    ("pad_start", "Start"),
    ("pad_card", "Insert / Remove Card"),
    ("pad_coin", "Insert Coin"),
    ("pad_test", "Operator Test Menu"),
    ("pad_service", "Service"),
];

/// Gamepad rebinding + deadzone configuration synced to `rea-initiald/controls.cfg`
/// and `rea-initiald/settings/ta5.cfg`.
#[derive(Debug, Clone, PartialEq)]
pub struct ControlsConfig {
    /// `(primary, secondary)` `PadInput` keys (`"none"` when unbound) per `CONTROL_ACTIONS` index.
    pub bindings: [(String, String); 10],
    /// Steering stick deadzone (`0.00`..=`0.30`, saved in `settings/ta5.cfg`).
    pub deadzone: f32,
}

impl Default for ControlsConfig {
    fn default() -> Self {
        Self {
            bindings: [
                ("rt".into(), "none".into()),      // Accelerate
                ("lt".into(), "none".into()),      // Brake
                ("rb".into(), "none".into()),      // Shift Up
                ("lb".into(), "none".into()),      // Shift Down
                ("y".into(), "none".into()),       // View Change
                ("start".into(), "a".into()),      // Start
                ("x".into(), "none".into()),       // Card
                ("back".into(), "none".into()),    // Coin
                ("none".into(), "none".into()),    // Test
                ("none".into(), "none".into()),    // Service
            ],
            deadzone: 0.05,
        }
    }
}

impl ControlsConfig {
    pub fn preset_face_buttons(&mut self) {
        *self = Self::default();
        self.bindings[0] = ("a".into(), "rt".into());   // Accelerate: A / RT
        self.bindings[1] = ("b".into(), "lt".into());   // Brake: B / LT
        self.bindings[2] = ("rb".into(), "none".into());
        self.bindings[3] = ("lb".into(), "none".into());
        self.bindings[4] = ("y".into(), "none".into());
        self.bindings[5] = ("start".into(), "none".into());
        self.bindings[6] = ("x".into(), "none".into());
        self.bindings[7] = ("back".into(), "none".into());
    }

    pub fn parse_cfg(controls_text: &str, ta5_text: &str) -> Self {
        let mut cfg = Self::default();
        for raw in controls_text.lines() {
            let line = raw.split('#').next().unwrap_or("").trim();
            let Some((k, v)) = line.split_once('=') else {
                continue;
            };
            let key = k.trim().to_ascii_lowercase();
            let val = v.trim().to_ascii_lowercase();
            if let Some(idx) = CONTROL_ACTIONS.iter().position(|(ak, _)| *ak == key) {
                let parts: Vec<&str> = val
                    .split(',')
                    .map(|s| s.trim())
                    .filter(|s| !s.is_empty() && *s != "none")
                    .filter(|s| PAD_INPUTS.iter().any(|(pk, _)| pk == s))
                    .collect();
                let first = parts.first().copied().unwrap_or("none").to_owned();
                let second = parts.get(1).copied().unwrap_or("none").to_owned();
                cfg.bindings[idx] = (first, second);
            }
        }
        for raw in ta5_text.lines() {
            let line = raw.split('#').next().unwrap_or("").trim();
            if let Some((k, v)) = line.split_once('=') {
                if k.trim().eq_ignore_ascii_case("deadzone") {
                    if let Ok(dz) = v.trim().parse::<f32>() {
                        cfg.deadzone = dz.clamp(0.0, 0.30);
                    }
                }
            }
        }
        cfg
    }

    pub fn load_or_default(controls_path: &Path, ta5_path: &Path) -> Self {
        let c_txt = fs::read_to_string(controls_path).unwrap_or_default();
        let t_txt = fs::read_to_string(ta5_path).unwrap_or_default();
        Self::parse_cfg(&c_txt, &t_txt)
    }

    pub fn merge_controls_cfg(&self, existing: &str) -> String {
        let mut out_lines: Vec<String> = Vec::new();
        let mut written = [false; 10];
        for line in existing.lines() {
            let stripped = line.split('#').next().unwrap_or("").trim();
            if let Some((k, _)) = stripped.split_once('=') {
                let key = k.trim().to_ascii_lowercase();
                if let Some(idx) = CONTROL_ACTIONS.iter().position(|(ak, _)| *ak == key) {
                    if !written[idx] {
                        out_lines.push(format!("{key} = {}", self.format_binding(idx)));
                        written[idx] = true;
                    }
                    continue;
                }
            }
            out_lines.push(line.to_owned());
        }
        for (idx, (key, _)) in CONTROL_ACTIONS.iter().enumerate() {
            if !written[idx] {
                out_lines.push(format!("{key} = {}", self.format_binding(idx)));
            }
        }
        out_lines.join("\n") + "\n"
    }

    pub fn merge_ta5_deadzone(&self, existing: &str) -> String {
        let dz_line = format!("deadzone = {:.2}", self.deadzone.clamp(0.0, 0.30));
        let mut out_lines: Vec<String> = Vec::new();
        let mut found = false;
        for line in existing.lines() {
            let stripped = line.split('#').next().unwrap_or("").trim();
            if let Some((k, _)) = stripped.split_once('=') {
                if k.trim().eq_ignore_ascii_case("deadzone") {
                    if !found {
                        out_lines.push(dz_line.clone());
                        found = true;
                    }
                    continue;
                }
            }
            out_lines.push(line.to_owned());
        }
        if !found {
            out_lines.push(dz_line);
        }
        out_lines.join("\n") + "\n"
    }

    fn format_binding(&self, idx: usize) -> String {
        let (ref a, ref b) = self.bindings[idx];
        match (a.as_str(), b.as_str()) {
            ("none", "none") => "none".into(),
            (p, "none") => p.to_owned(),
            ("none", s) => s.to_owned(),
            (p, s) if p == s => p.to_owned(),
            (p, s) => format!("{p},{s}"),
        }
    }

    pub fn save(&self, controls_path: &Path, ta5_path: &Path) -> Result<(), String> {
        if let Some(parent) = controls_path.parent() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("Failed to create controls dir: {e}"))?;
        }
        let existing_c = fs::read_to_string(controls_path).unwrap_or_default();
        fs::write(controls_path, self.merge_controls_cfg(&existing_c))
            .map_err(|e| format!("Failed to save controls.cfg: {e}"))?;

        if let Some(parent) = ta5_path.parent() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("Failed to create settings dir: {e}"))?;
        }
        let existing_t = fs::read_to_string(ta5_path).unwrap_or_default();
        fs::write(ta5_path, self.merge_ta5_deadzone(&existing_t))
            .map_err(|e| format!("Failed to save ta5.cfg: {e}"))?;
        Ok(())
    }
}

/// Persists all launcher, server, graphics, WAL profile, and In-Store PvP files cleanly.
pub fn save_all_configs(
    gfx: &GraphicsConfig,
    srv: &ServerConfig,
    paths: &LauncherPaths,
) -> Result<(), String> {
    gfx.save_to(&paths.launcher_toml)
        .map_err(|e| format!("Failed to save idacs5-launcher.toml: {e}"))?;
    srv.save_to(&paths.server_toml)
        .map_err(|e| format!("Failed to save idac-server.toml: {e}"))?;

    // UE4 GameUserSettings.ini & Engine.ini
    fs::create_dir_all(&paths.ue4_config_dir)
        .map_err(|e| format!("Failed to create UE4 Config directory: {e}"))?;
    let gus_path = paths.ue4_config_dir.join("GameUserSettings.ini");
    fs::write(&gus_path, gfx.build_game_user_settings_ini())
        .map_err(|e| format!("Failed to save GameUserSettings.ini: {e}"))?;

    let eng_path = paths.ue4_config_dir.join("Engine.ini");
    let existing_eng = fs::read_to_string(&eng_path).unwrap_or_default();
    fs::write(&eng_path, gfx.merge_engine_ini(&existing_eng))
        .map_err(|e| format!("Failed to save Engine.ini: {e}"))?;

    // WAL userprofile YAML
    if let Some(parent) = paths.wal_userprofile_yaml.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("Failed to create userprofiles directory: {e}"))?;
    }
    fs::write(&paths.wal_userprofile_yaml, build_wal_userprofile_yaml(gfx, srv))
        .map_err(|e| format!("Failed to save userprofile YAML: {e}"))?;

    // XeLanConfigTA.ini (non-destructive InStore PvP override in both game_root and WAL run_dir)
    for target in [&paths.xelan_ta_ini, &paths.wal_xelan_ta_ini] {
        if let Some(ref ini) = build_xelan_ta_ini(srv) {
            if let Some(parent) = target.parent() {
                if parent.exists() {
                    fs::write(target, ini)
                        .map_err(|e| format!("Failed to save XeLanConfigTA.ini: {e}"))?;
                }
            }
        } else if target.exists() {
            let _ = fs::remove_file(target);
        }
    }

    Ok(())
}

/// Checks whether `game_root` looks like a valid Initial D THE ARCADE Season 5 dump
/// (contains `App/` alongside `system_config.json` or `GameProject-Win64-Shipping.exe`).
pub fn is_valid_game_root(game_root: &str) -> bool {
    let root = Path::new(game_root.trim());
    if !root.is_dir() {
        return false;
    }
    let has_exe = root
        .join("App/DAC/WindowsNoEditor/GameProject/Binaries/Win64/GameProject-Win64-Shipping.exe")
        .is_file();
    let has_layout = root.join("App").is_dir() && root.join("system_config.json").is_file();
    has_exe || has_layout
}

/// Opens a native OS folder picker dialog without requiring extra GUI crates.
pub fn pick_folder_dialog(initial_dir: &str) -> Option<String> {
    #[cfg(windows)]
    {
        let escaped = initial_dir.replace('\'', "''");
        let ps = format!(
            "Add-Type -AssemblyName System.Windows.Forms; \
             $d = New-Object System.Windows.Forms.FolderBrowserDialog; \
             $d.Description = 'Select Initial D THE ARCADE Season 5 Game Folder (e.g. E:\\IDACS5)'; \
             $d.UseDescriptionForTitle = $true; \
             if (Test-Path '{escaped}') {{ $d.SelectedPath = '{escaped}'; }} \
             if ($d.ShowDialog() -eq [System.Windows.Forms.DialogResult]::OK) {{ Write-Output $d.SelectedPath }}"
        );
        let out = Command::new("powershell")
            .args(["-NoProfile", "-STA", "-WindowStyle", "Hidden", "-Command", &ps])
            .output()
            .ok()?;
        let s = String::from_utf8_lossy(&out.stdout).trim().to_owned();
        if s.is_empty() { None } else { Some(s) }
    }
    #[cfg(not(windows))]
    {
        if let Ok(out) = Command::new("zenity")
            .args(["--file-selection", "--directory", "--title=Select IDACS5 Game Folder"])
            .output()
        {
            if out.status.success() {
                let s = String::from_utf8_lossy(&out.stdout).trim().to_owned();
                if !s.is_empty() {
                    return Some(s);
                }
            }
        }
        if let Ok(out) = Command::new("kdialog")
            .args(["--getexistingdirectory", initial_dir])
            .output()
        {
            if out.status.success() {
                let s = String::from_utf8_lossy(&out.stdout).trim().to_owned();
                if !s.is_empty() {
                    return Some(s);
                }
            }
        }
        None
    }
}

/// Downloads and extracts the latest official `InitialDLauncher` runtime (GPL-3.0)
/// from GitHub into `dest_dir` (e.g. `%LOCALAPPDATA%\idacs5\runtime` or `~/.local/share/idacs5/runtime`).
/// Returns the resolved directory containing `initiald-launcher(.exe)`.
pub fn download_official_runtime(dest_dir: &Path) -> Result<PathBuf, String> {
    fs::create_dir_all(dest_dir)
        .map_err(|e| format!("Failed to create runtime directory: {e}"))?;

    #[cfg(windows)]
    {
        let dest = dest_dir.to_string_lossy().replace('\'', "''");
        let ps = format!(
            "$ErrorActionPreference = 'Stop'; \
             [Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12; \
             $rel = Invoke-RestMethod -Uri 'https://api.github.com/repos/akitaonrails/rea-teknoparrot-initial-d-series/releases/latest' -Headers @{{'User-Agent'='idacs5-launcher'}}; \
             $asset = $rel.assets | Where-Object {{ $_.name -like '*windows-x86_64.zip' }} | Select-Object -First 1; \
             if (-not $asset) {{ throw 'Windows runtime asset not found in latest release.' }}; \
             $tmpZip = Join-Path $env:TEMP 'idacs5-runtime-win64.zip'; \
             $tmpExt = Join-Path $env:TEMP 'idacs5-runtime-extract'; \
             if (Test-Path $tmpExt) {{ Remove-Item -Recurse -Force $tmpExt }}; \
             Invoke-WebRequest -Uri $asset.browser_download_url -OutFile $tmpZip -UseBasicParsing; \
             Expand-Archive -Path $tmpZip -DestinationPath $tmpExt -Force; \
             $exe = Get-ChildItem -Path $tmpExt -Recurse -Filter 'initiald-launcher.exe' | Select-Object -First 1; \
             $srcRoot = if ($exe) {{ $exe.DirectoryName }} else {{ $tmpExt }}; \
             Copy-Item -Path (Join-Path $srcRoot '*') -Destination '{dest}' -Recurse -Force; \
             Remove-Item -Force $tmpZip -ErrorAction SilentlyContinue; \
             Remove-Item -Recurse -Force $tmpExt -ErrorAction SilentlyContinue"
        );
        let out = Command::new("powershell")
            .args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", &ps])
            .output()
            .map_err(|e| format!("Failed to start PowerShell downloader: {e}"))?;
        if !out.status.success() {
            let err = String::from_utf8_lossy(&out.stderr).trim().to_owned();
            return Err(if err.is_empty() {
                "Runtime download failed.".into()
            } else {
                format!("Runtime download failed: {err}")
            });
        }
        Ok(dest_dir.to_path_buf())
    }

    #[cfg(not(windows))]
    {
        let dest = dest_dir.to_string_lossy().replace('\'', "'\\''");
        let sh = format!(
            "set -e; \
             URL=$(curl -fsSL -H 'User-Agent: idacs5-launcher' https://api.github.com/repos/akitaonrails/rea-teknoparrot-initial-d-series/releases/latest \
               | grep -oE 'https://[^\"]+linux-x86_64\\.tar\\.gz' | head -n1); \
             [ -n \"$URL\" ] || {{ echo 'Linux runtime asset not found' >&2; exit 1; }}; \
             TMP=$(mktemp -d); \
             curl -fL \"$URL\" -o \"$TMP/runtime.tar.gz\"; \
             tar -xzf \"$TMP/runtime.tar.gz\" -C \"$TMP\"; \
             BIN=$(find \"$TMP\" -maxdepth 3 -name 'initiald-launcher' -type f | head -n1); \
             SRC=$([ -n \"$BIN\" ] && dirname \"$BIN\" || echo \"$TMP\"); \
             mkdir -p '{dest}'; \
             cp -a \"$SRC/.\" '{dest}/'; \
             rm -rf \"$TMP\""
        );
        let out = Command::new("sh")
            .args(["-c", &sh])
            .output()
            .map_err(|e| format!("Failed to start runtime downloader: {e}"))?;
        if !out.status.success() {
            let err = String::from_utf8_lossy(&out.stderr).trim().to_owned();
            return Err(if err.is_empty() {
                "Runtime download failed.".into()
            } else {
                format!("Runtime download failed: {err}")
            });
        }
        Ok(dest_dir.to_path_buf())
    }
}

pub const APP_VERSION: &str = concat!("v", env!("CARGO_PKG_VERSION"));
pub const GITHUB_REPO: &str = "anreren/initiald-the-arcade-season5-pc";

#[derive(Debug, Clone)]
pub struct ReleaseInfo {
    pub tag: String,
    pub launcher_url: String,
    pub dxgi_url: Option<String>,
    pub is_newer: bool,
}

pub fn parse_semver(tag: &str) -> (u32, u32, u32) {
    let clean = tag.trim().trim_start_matches(['v', 'V']);
    let core = clean.split('-').next().unwrap_or(clean);
    let mut parts = core.split('.').map(|p| p.parse::<u32>().unwrap_or(0));
    (
        parts.next().unwrap_or(0),
        parts.next().unwrap_or(0),
        parts.next().unwrap_or(0),
    )
}

pub fn is_newer_version(current: &str, latest: &str) -> bool {
    parse_semver(latest) > parse_semver(current)
}

/// Removes a leftover `.old` launcher binary from a previous Windows self-update.
pub fn cleanup_old_update_binary() {
    if let Ok(exe) = std::env::current_exe() {
        let old = exe.with_extension("old");
        if old.is_file() {
            let _ = fs::remove_file(&old);
        }
    }
}

fn fetch_url_text(url: &str) -> Result<String, String> {
    #[cfg(windows)]
    {
        let u = url.replace('\'', "''");
        let ps = format!(
            "$ErrorActionPreference = 'Stop'; \
             [Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12; \
             (Invoke-WebRequest -Uri '{u}' -Headers @{{'User-Agent'='idacs5-launcher'}} -UseBasicParsing).Content"
        );
        let out = Command::new("powershell")
            .args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", &ps])
            .output()
            .map_err(|e| format!("Failed to run PowerShell: {e}"))?;
        if !out.status.success() {
            let err = String::from_utf8_lossy(&out.stderr).trim().to_owned();
            return Err(if err.is_empty() {
                "GitHub request failed".into()
            } else {
                err
            });
        }
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    }
    #[cfg(not(windows))]
    {
        let out = Command::new("curl")
            .args(["-fsSL", "-H", "User-Agent: idacs5-launcher", url])
            .output()
            .map_err(|e| format!("Failed to run curl: {e}"))?;
        if !out.status.success() {
            let err = String::from_utf8_lossy(&out.stderr).trim().to_owned();
            return Err(if err.is_empty() {
                "GitHub request failed".into()
            } else {
                err
            });
        }
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    }
}

fn download_file(url: &str, dest: &Path) -> Result<(), String> {
    if let Some(parent) = dest.parent() {
        let _ = fs::create_dir_all(parent);
    }
    #[cfg(windows)]
    {
        let u = url.replace('\'', "''");
        let d = dest.to_string_lossy().replace('\'', "''");
        let ps = format!(
            "$ErrorActionPreference = 'Stop'; \
             [Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12; \
             Invoke-WebRequest -Uri '{u}' -Headers @{{'User-Agent'='idacs5-launcher'}} -OutFile '{d}' -UseBasicParsing"
        );
        let out = Command::new("powershell")
            .args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", &ps])
            .output()
            .map_err(|e| format!("Failed to run PowerShell: {e}"))?;
        if !out.status.success() {
            let err = String::from_utf8_lossy(&out.stderr).trim().to_owned();
            return Err(if err.is_empty() {
                "Download failed".into()
            } else {
                err
            });
        }
        Ok(())
    }
    #[cfg(not(windows))]
    {
        let out = Command::new("curl")
            .args([
                "-fL",
                "-H",
                "User-Agent: idacs5-launcher",
                url,
                "-o",
                &dest.to_string_lossy(),
            ])
            .output()
            .map_err(|e| format!("Failed to run curl: {e}"))?;
        if !out.status.success() {
            let err = String::from_utf8_lossy(&out.stderr).trim().to_owned();
            return Err(if err.is_empty() {
                "Download failed".into()
            } else {
                err
            });
        }
        Ok(())
    }
}

/// Checks GitHub Releases for the latest `initiald-the-arcade-season5-pc` build.
pub fn check_github_update() -> Result<ReleaseInfo, String> {
    let api_url = format!("https://api.github.com/repos/{GITHUB_REPO}/releases/latest");
    let body = fetch_url_text(&api_url)?;
    let json: serde_json::Value =
        serde_json::from_str(&body).map_err(|e| format!("Invalid GitHub API response: {e}"))?;

    let tag = json["tag_name"]
        .as_str()
        .ok_or_else(|| "Release tag missing".to_owned())?
        .to_owned();

    let expected_launcher = if cfg!(windows) {
        "idacs5-launcher.exe"
    } else {
        "idacs5-launcher-linux-x86_64"
    };

    let mut launcher_url = String::new();
    let mut dxgi_url = None;
    if let Some(assets) = json["assets"].as_array() {
        for a in assets {
            let name = a["name"].as_str().unwrap_or("");
            let dl = a["browser_download_url"].as_str().unwrap_or("");
            if dl.is_empty() {
                continue;
            }
            if name.eq_ignore_ascii_case(expected_launcher) {
                launcher_url = dl.to_owned();
            } else if name.eq_ignore_ascii_case("dxgi.dll") {
                dxgi_url = Some(dl.to_owned());
            }
        }
    }

    if launcher_url.is_empty() {
        return Err(format!("Asset '{expected_launcher}' not found in {tag}"));
    }

    let is_newer = is_newer_version(APP_VERSION, &tag);
    Ok(ReleaseInfo {
        tag,
        launcher_url,
        dxgi_url,
        is_newer,
    })
}

/// Downloads the latest `dxgi.dll` and launcher binary from GitHub, replaces the running
/// executable cleanly, and spawns the updated launcher.
pub fn apply_github_update(info: &ReleaseInfo, paths: &LauncherPaths) -> Result<(), String> {
    let cur_exe = std::env::current_exe()
        .map_err(|e| format!("Cannot resolve current executable path: {e}"))?;
    let exe_dir = cur_exe
        .parent()
        .ok_or_else(|| "Cannot resolve executable directory".to_owned())?;

    // 1. Update dxgi.dll (adjacent + WAL runtime Win64 + game Win64 if present)
    if let Some(ref dxgi_url) = info.dxgi_url {
        let tmp_dxgi = exe_dir.join("dxgi.dll.new");
        download_file(dxgi_url, &tmp_dxgi)?;
        let adj_dxgi = exe_dir.join("dxgi.dll");
        let _ = fs::copy(&tmp_dxgi, &adj_dxgi);
        if let Some(parent) = paths.dxgi_dll.parent() {
            if parent.is_dir() {
                let _ = fs::copy(&tmp_dxgi, &paths.dxgi_dll);
            }
        }
        if let Some(game_bin) = paths.game_exe.parent() {
            if game_bin.is_dir() {
                let _ = fs::copy(&tmp_dxgi, game_bin.join("dxgi.dll"));
            }
        }
        let _ = fs::remove_file(&tmp_dxgi);
    }

    // 2. Download new launcher binary into same directory for atomic rename
    let tmp_exe = exe_dir.join(if cfg!(windows) {
        "idacs5-launcher.exe.new"
    } else {
        ".idacs5-launcher.new"
    });
    download_file(&info.launcher_url, &tmp_exe)?;

    #[cfg(not(windows))]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(&tmp_exe, fs::Permissions::from_mode(0o755));
        fs::rename(&tmp_exe, &cur_exe)
            .map_err(|e| format!("Failed to replace launcher binary: {e}"))?;
    }

    #[cfg(windows)]
    {
        let old_exe = cur_exe.with_extension("old");
        let _ = fs::remove_file(&old_exe);
        fs::rename(&cur_exe, &old_exe)
            .map_err(|e| format!("Failed to stage current executable: {e}"))?;
        if let Err(e) = fs::rename(&tmp_exe, &cur_exe) {
            let _ = fs::rename(&old_exe, &cur_exe);
            return Err(format!("Failed to install updated executable: {e}"));
        }
    }

    // 3. Relaunch updated binary
    Command::new(&cur_exe)
        .spawn()
        .map_err(|e| format!("Updated, but failed to restart launcher: {e}"))?;
    Ok(())
}

/// Tests TCP connectivity to a Host's embedded IDACS5 PC server (`GET /health`).
pub fn test_host_connection(host_ip: &str, port: u16) -> Result<String, String> {
    use std::io::{Read, Write};
    use std::net::{SocketAddr, TcpStream};
    use std::time::Duration;

    let ip = host_ip.trim();
    if ip.is_empty() {
        return Err("Enter Host IP first".into());
    }
    let addr: SocketAddr = format!("{ip}:{port}")
        .parse()
        .map_err(|_| format!("Invalid Host IP: {ip}"))?;
    let mut stream = TcpStream::connect_timeout(&addr, Duration::from_secs(2))
        .map_err(|_| format!("Unreachable ({ip}:{port}) — check VPN, Firewall, and Host game running"))?;
    let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(2)));
    let req = format!("GET /health HTTP/1.1\r\nHost: {ip}:{port}\r\nConnection: close\r\n\r\n");
    stream
        .write_all(req.as_bytes())
        .map_err(|e| format!("Send failed: {e}"))?;
    let mut buf = Vec::new();
    let _ = stream.read_to_end(&mut buf);
    if let Some(split) = buf.windows(4).position(|w| w == b"\r\n\r\n").map(|i| i + 4) {
        if let Ok(v) = serde_json::from_slice::<serde_json::Value>(&buf[split..]) {
            if v["status"].as_str() == Some("ok") {
                let ver = v["version"].as_str().unwrap_or("");
                let mode = v["mode"].as_str().unwrap_or("host");
                return Ok(format!("Connected to Host {ip}:{port} ({mode} {ver})"));
            }
        }
    }
    Ok(format!("TCP connected to {ip}:{port}"))
}

/// If `dxgi.dll` sits next to `idacs5-launcher(.exe)` and is missing from the runtime/game Win64 folder,
/// copies it into place automatically so users don't have to install it manually.
pub fn auto_install_adjacent_dxgi(paths: &LauncherPaths) {
    let Ok(exe) = std::env::current_exe() else {
        return;
    };
    let Some(dir) = exe.parent() else {
        return;
    };
    let src = dir.join("dxgi.dll");
    if !src.is_file() {
        return;
    }
    if let Some(parent) = paths.dxgi_dll.parent() {
        if parent.is_dir() && !paths.dxgi_dll.exists() {
            let _ = fs::copy(&src, &paths.dxgi_dll);
        }
    }
    if let Some(game_bin) = paths.game_exe.parent() {
        let dst = game_bin.join("dxgi.dll");
        if game_bin.is_dir() && !dst.exists() {
            let _ = fs::copy(&src, &dst);
        }
    }
}

/// Launches Initial D THE ARCADE Season 5.
/// - On Windows: invokes `initiald-launcher.exe --play ta5 --render <WxH>` for full SDL2 input.
/// - On Linux: configures `WINEDLLOVERRIDES="dxgi=n,b"`, Esync/Fsync, selected Proton/Wine runner,
///   optional Gamescope wrapper, and launches via native Linux `initiald-launcher` or directly via
///   the chosen Proton / Wine executable.
pub fn launch_game(gfx: &GraphicsConfig, paths: &LauncherPaths) -> Result<(), String> {
    #[cfg(windows)]
    {
        if paths.initiald_launcher_exe.exists() {
            let render = format!("{}x{}", gfx.width, gfx.height);
            let mut cmd = Command::new(&paths.initiald_launcher_exe);
            if is_valid_game_root(&gfx.game_root) {
                cmd.arg("--library").arg(gfx.game_root.trim());
            }
            cmd.arg("--play")
                .arg("ta5")
                .arg("--render")
                .arg(&render)
                .spawn()
                .map_err(|e| format!("Failed to launch game via initiald-launcher.exe: {e}"))?;
            return Ok(());
        }
        if !paths.arcade_launcher_exe.exists() {
            return Err(format!(
                "initiald-launcher.exe / arcade-launcher.exe not found at {}",
                paths.initiald_launcher_exe.display()
            ));
        }
        if !paths.runtime_dir.exists() {
            return Err(format!(
                "Runtime directory not found at {}",
                paths.runtime_dir.display()
            ));
        }
        Command::new(&paths.arcade_launcher_exe)
            .arg("run")
            .arg(&paths.runtime_dir)
            .arg("--root")
            .arg(&paths.wal_root)
            .arg("--profile")
            .arg(&paths.wal_userprofile_yaml)
            .spawn()
            .map_err(|e| format!("Failed to launch game: {e}"))?;
        Ok(())
    }

    #[cfg(not(windows))]
    {
        use crate::proton::{RunnerKind, detect_runners, detect_steam_root, resolve_custom_runner};

        let runner = if !gfx.proton_wine_path.trim().is_empty() {
            resolve_custom_runner(&gfx.proton_wine_path)?
        } else {
            detect_runners(&gfx.custom_runners)
                .into_iter()
                .next()
                .ok_or_else(|| {
                    "No Proton or Wine installation detected. Open the 'Proton / Wine' tab to add a custom path.".to_owned()
                })?
        };

        let raw_prefix = gfx.wine_prefix.trim();
        let prefix = if raw_prefix.is_empty()
            || Path::new(raw_prefix)
                .join("GameProject-Win64-Shipping.exe")
                .is_file()
        {
            paths.app_dir.join("wine-prefix/initiald")
        } else {
            PathBuf::from(raw_prefix)
        };
        let _ = fs::create_dir_all(&prefix);

        // Expose Linux `idac-server.toml` to Windows `dxgi.dll` inside Proton/Wine via `Z:\...`
        let wine_server_toml = format!(
            "Z:{}",
            paths.server_toml.to_string_lossy().replace('/', "\\")
        );

        let mut env_pairs: Vec<(&str, String)> = vec![
            ("WINEDLLOVERRIDES", "dxgi=n,b".into()),
            ("IDACS5_SERVER_TOML", wine_server_toml),
            ("WINEESYNC", if gfx.enable_esync { "1" } else { "0" }.into()),
            ("WINEFSYNC", if gfx.enable_fsync { "1" } else { "0" }.into()),
            ("PROTON_NO_ESYNC", if gfx.enable_esync { "0" } else { "1" }.into()),
            ("PROTON_NO_FSYNC", if gfx.enable_fsync { "0" } else { "1" }.into()),
        ];

        match runner.kind {
            RunnerKind::Proton => {
                env_pairs.push(("STEAM_COMPAT_DATA_PATH", prefix.to_string_lossy().into_owned()));
                env_pairs.push(("STEAM_COMPAT_CLIENT_INSTALL_PATH", detect_steam_root()));
                env_pairs.push(("PROTON_PATH", runner.path.clone()));
            }
            RunnerKind::Wine => {
                env_pairs.push(("WINEPREFIX", prefix.to_string_lossy().into_owned()));
                env_pairs.push(("WAL_WINE", runner.path.clone()));
                env_pairs.push(("WINE", runner.path.clone()));
            }
        }

        // Prefer native Linux `initiald-launcher` if present (handles WAL + SDL2 controller input).
        let (prog, args): (String, Vec<String>) = if paths.initiald_launcher_exe.exists() {
            let mut a = Vec::new();
            if is_valid_game_root(&gfx.game_root) {
                a.push("--library".into());
                a.push(gfx.game_root.trim().to_owned());
            }
            a.push("--play".into());
            a.push("ta5".into());
            a.push("--render".into());
            a.push(format!("{}x{}", gfx.width, gfx.height));
            (paths.initiald_launcher_exe.to_string_lossy().into_owned(), a)
        } else {
            // Direct Proton/Wine fallback to GameProject-Win64-Shipping.exe
            let game_exe = PathBuf::from(&gfx.game_root)
                .join("App/DAC/WindowsNoEditor/GameProject/Binaries/Win64/GameProject-Win64-Shipping.exe");
            let win_exe = if paths.dxgi_dll.parent().map(|d| d.join("GameProject-Win64-Shipping.exe")).filter(|p| p.exists()).is_some() {
                paths.dxgi_dll.parent().unwrap().join("GameProject-Win64-Shipping.exe")
            } else if game_exe.exists() {
                game_exe
            } else {
                return Err(format!(
                    "Neither initiald-launcher nor GameProject-Win64-Shipping.exe found. Check Game Directories in Home tab."
                ));
            };
            let mut a = Vec::new();
            if runner.kind == RunnerKind::Proton {
                a.push("run".into());
            }
            a.push(win_exe.to_string_lossy().into_owned());
            a.push("launch=Cabinet".into());
            a.push("-Master".into());
            a.push(format!("-culture={}", gfx.culture));
            a.push(format!("-ResX={}", gfx.width));
            a.push(format!("-ResY={}", gfx.height));
            a.push("-NotInstalled".into());
            (runner.path.clone(), a)
        };

        let mut cmd = if gfx.enable_gamescope {
            let mut c = Command::new("gamescope");
            c.args([
                "-W",
                &gfx.width.to_string(),
                "-H",
                &gfx.height.to_string(),
                "-f",
                "--",
                &prog,
            ]);
            c.args(&args);
            c
        } else {
            let mut c = Command::new(&prog);
            c.args(&args);
            c
        };

        for (k, v) in env_pairs {
            cmd.env(k, v);
        }
        cmd.spawn()
            .map_err(|e| format!("Failed to launch via {} ({}): {e}", runner.name, prog))?;
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NetworkAdapter {
    pub name: String,
    pub ip: String,
}

impl NetworkAdapter {
    pub fn display_label(&self) -> String {
        format!("{} ({})", self.name, self.ip)
    }
}

fn adapter_sort_rank(a: &NetworkAdapter) -> (u8, String) {
    let low = a.name.to_ascii_lowercase();
    let is_vpn = low.contains("zerotier")
        || low.contains("radmin")
        || low.contains("tailscale")
        || low.contains("hamachi")
        || low.contains("wireguard")
        || low.starts_with("zt")
        || a.ip.starts_with("26.")
        || a.ip.starts_with("100.");
    let rank = if is_vpn {
        0
    } else if a.ip.starts_with("192.168.") || a.ip.starts_with("10.") || a.ip.starts_with("172.") {
        1
    } else {
        2
    };
    (rank, low)
}

/// Detects active IPv4 network adapters (VPNs like ZeroTier / Radmin prioritized first).
pub fn detect_network_adapters() -> Vec<NetworkAdapter> {
    let mut out: Vec<NetworkAdapter> = Vec::new();

    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let ps = "Get-NetIPAddress -AddressFamily IPv4 -ErrorAction SilentlyContinue | Where-Object { $_.IPAddress -notmatch '^(127\\.|169\\.254\\.)' } | ForEach-Object { \"$($_.InterfaceAlias)|$($_.IPAddress)\" }";
        if let Ok(res) = Command::new("powershell")
            .args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", ps])
            .creation_flags(CREATE_NO_WINDOW)
            .output()
        {
            let text = String::from_utf8_lossy(&res.stdout);
            for line in text.lines() {
                if let Some((name, ip)) = line.trim().split_once('|') {
                    let name = name.trim();
                    let ip = ip.trim();
                    if !name.is_empty()
                        && !ip.is_empty()
                        && !out.iter().any(|e| e.name == name && e.ip == ip)
                    {
                        out.push(NetworkAdapter {
                            name: name.to_owned(),
                            ip: ip.to_owned(),
                        });
                    }
                }
            }
        }
    }

    #[cfg(not(windows))]
    {
        if let Ok(res) = Command::new("ip").args(["-4", "-o", "addr", "show"]).output() {
            let text = String::from_utf8_lossy(&res.stdout);
            for line in text.lines() {
                let parts: Vec<&str> = line.split_whitespace().collect();
                // Format: "2: eth0    inet 192.168.1.10/24 ..."
                if parts.len() >= 4 && parts[2] == "inet" {
                    let iface = parts[1].trim_end_matches(':');
                    let ip = parts[3].split('/').next().unwrap_or("");
                    if iface != "lo"
                        && !ip.starts_with("127.")
                        && !ip.starts_with("169.254.")
                        && !ip.is_empty()
                        && !out.iter().any(|e| e.name == iface && e.ip == ip)
                    {
                        out.push(NetworkAdapter {
                            name: iface.to_owned(),
                            ip: ip.to_owned(),
                        });
                    }
                }
            }
        }
    }

    if out.is_empty() {
        let fallback = detect_radmin_or_lan_ip();
        if !fallback.is_empty() {
            out.push(NetworkAdapter {
                name: "Default".into(),
                ip: fallback,
            });
        }
    }

    out.sort_by_key(adapter_sort_rank);
    out
}

/// Opens multiplayer firewall ports (Windows UAC PowerShell; Linux returns instructions).
/// On Windows, also prioritizes the selected network adapter's IPv4 metric (`5`) so XeLan
/// binds to the chosen VPN/LAN interface.
pub fn open_firewall_ports(
    matching_port: u16,
    relay_port: u16,
    preferred_adapter: Option<&str>,
) -> Result<String, String> {
    #[cfg(windows)]
    {
        let metric_cmd = if let Some(alias) = preferred_adapter.filter(|s| !s.trim().is_empty()) {
            let safe = alias.replace('\'', "''");
            // Use `-eq` inside `Where-Object` (NOT `-InterfaceAlias` directly!) because ZeroTier
            // adapter names contain `[networkId]` brackets which PowerShell treats as wildcards.
            format!(
                "Get-NetIPInterface -AddressFamily IPv4 | Where-Object {{ $_.InterfaceAlias -match 'ZeroTier|Radmin|Tailscale|Hamachi' }} | Set-NetIPInterface -InterfaceMetric 50 -ErrorAction SilentlyContinue; \
                 Get-NetIPInterface -AddressFamily IPv4 | Where-Object {{ $_.InterfaceAlias -eq '{safe}' }} | Set-NetIPInterface -InterfaceMetric 5 -ErrorAction SilentlyContinue"
            )
        } else {
            "Get-NetIPInterface -AddressFamily IPv4 | Where-Object { $_.InterfaceAlias -match 'ZeroTier|Radmin' } | Set-NetIPInterface -InterfaceMetric 5 -ErrorAction SilentlyContinue".into()
        };
        let ps_cmd = format!(
            "New-NetFirewallRule -DisplayName 'IDACS5 PC Multiplayer TCP' -Direction Inbound -Protocol TCP -LocalPort {matching_port} -Action Allow -ErrorAction SilentlyContinue; \
             New-NetFirewallRule -DisplayName 'IDACS5 PC Multiplayer UDP' -Direction Inbound -Protocol UDP -LocalPort {relay_port},32410,32411,32420 -Action Allow -ErrorAction SilentlyContinue; \
             {metric_cmd}"
        );
        let wrapper = format!(
            "Start-Process powershell -Verb RunAs -ArgumentList '-NoProfile -Command \"{ps_cmd}\"'"
        );
        Command::new("powershell")
            .args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", &wrapper])
            .spawn()
            .map_err(|e| format!("Failed to open Firewall UAC prompt: {e}"))?;
        Ok("Firewall & Adapter Metric (5) UAC prompt launched — accept to apply.".into())
    }
    #[cfg(not(windows))]
    {
        // Escape single quotes for sh -c '...'
        let metric_sh = if let Some(iface) = preferred_adapter.filter(|s| !s.trim().is_empty()) {
            let safe: String = iface
                .chars()
                .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.'))
                .collect();
            if !safe.is_empty() {
                format!(
                    "if command -v nmcli >/dev/null 2>&1; then \
                       CON=$(nmcli -t -f NAME,DEVICE con show --active 2>/dev/null | awk -F: '$2==\"{safe}\"{{print $1; exit}}'); \
                       if [ -n \"$CON\" ]; then nmcli con mod \"$CON\" ipv4.route-metric 5 && nmcli con up \"$CON\" >/dev/null 2>&1 || true; fi; \
                     fi; \
                     if command -v ifmetric >/dev/null 2>&1; then ifmetric {safe} 5 || true; fi; "
                )
            } else {
                String::new()
            }
        } else {
            String::new()
        };

        let fw_sh = format!(
            "if command -v ufw >/dev/null 2>&1; then \
               ufw allow {matching_port}/tcp >/dev/null 2>&1 || true; \
               ufw allow {relay_port}/udp >/dev/null 2>&1 || true; \
               ufw allow 32410:32411/udp >/dev/null 2>&1 || true; \
               ufw allow 32420/udp >/dev/null 2>&1 || true; \
             elif command -v firewall-cmd >/dev/null 2>&1; then \
               firewall-cmd --add-port={matching_port}/tcp --add-port={relay_port}/udp --add-port=32410-32411/udp --add-port=32420/udp >/dev/null 2>&1 || true; \
             fi; \
             {metric_sh}true"
        );

        match Command::new("pkexec").args(["sh", "-c", &fw_sh]).spawn() {
            Ok(_) => Ok("Linux Firewall & Adapter Metric (5) pkexec prompt launched — enter password to apply.".into()),
            Err(_) => Ok(format!(
                "Run as root: sudo ufw allow {matching_port}/tcp && sudo ufw allow {relay_port}/udp && sudo ufw allow 32410:32411/udp && sudo ufw allow 32420/udp"
            )),
        }
    }
}

/// Lists detected IPv4 addresses (Radmin `26.x.x.x` prioritized first).
pub fn detect_radmin_or_lan_ip() -> String {
    crate::matching::detect_local_lan_ip().unwrap_or_default()
}

/// Season 5 `EEventCollaboType` entries that have verified menu/title/tips UI assets
/// present in `GameProject-WindowsNoEditor.pak`.
pub const COLLABO_OPTIONS: &[(u32, &str)] = &[
    (0, "0 - None (Off)"),
    (6, "6 - Touhou Project 2"),
    (7, "7 - Hatsune Miku Project DIVA"),
    (8, "8 - Hot Version"),
    (9, "9 - Touhou Project 3"),
    (12, "12 - MF Ghost (Anime)"),
    (13, "13 - Kaiji"),
];

pub const EXPANSION_OPTIONS: &[(u32, &str)] = &[
    (99, "Both (Kaiji + Touhou/Taiken) [Recommended]"),
    (3, "Kaiji Only (03_SOZO)"),
    (4, "Touhou / Taiken Only (04_TAIKEN)"),
    (0, "Disabled"),
];

pub const SPECIAL_STORY_OPTIONS: &[(u32, &str)] = &[
    (0, "Disabled (Story_02..06 already in Single Story)"),
    (2, "2 - MF Ghost (Story_02)"),
    (3, "3 - Bunta Challenge (Story_03)"),
    (4, "4 - Touhou Project (Story_04)"),
    (5, "5 - Hatsune Miku Project DIVA (Story_05)"),
    (6, "6 - Hot Version (Story_06)"),
    (7, "7 - Touhou Project 3 (Story_07)"),
];

/// Convenience helper: applies a multiplayer preset cleanly to `ServerConfig`.
pub fn set_multiplayer_preset(srv: &mut ServerConfig, mode: MultiplayerMode, detected_ip: &str) {
    srv.multiplayer_mode = mode;
    match mode {
        MultiplayerMode::Offline => {
            srv.cabinet_seat = 0;
        }
        MultiplayerMode::Host => {
            if srv.cabinet_seat == 0 {
                srv.cabinet_seat = 1;
            }
            if srv.host_ip.trim().is_empty() && !detected_ip.is_empty() {
                srv.host_ip = detected_ip.to_owned();
            }
        }
        MultiplayerMode::Client => {
            if srv.cabinet_seat < 2 {
                srv.cabinet_seat = 2;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn graphics_toml_roundtrip() {
        let mut g = GraphicsConfig::default();
        g.width = 2560;
        g.height = 1440;
        g.window_mode = WindowMode::Fullscreen;
        g.resolution_scale = 125;
        g.aa_method = AaMethod::Msaa;
        g.fps_limit = 144;
        let parsed = GraphicsConfig::parse_toml(&g.to_toml());
        assert_eq!(parsed.width, 2560);
        assert_eq!(parsed.height, 1440);
        assert_eq!(parsed.window_mode, WindowMode::Fullscreen);
        assert_eq!(parsed.resolution_scale, 125);
        assert_eq!(parsed.aa_method, AaMethod::Msaa);
        assert_eq!(parsed.fps_limit, 144);
    }

    #[test]
    fn engine_ini_preserves_core_system_and_updates_system_settings() {
        let existing = "[Core.System]\r\nPaths=../../../Engine/Content\r\n\r\n[SystemSettings]\r\nr.VSync=1\r\n\r\n[WindowsApplication.Accessibility]\r\nStickyKeysHotkey=False\r\n";
        let mut g = GraphicsConfig::default();
        g.resolution_scale = 150;
        g.vsync = false;
        let merged = g.merge_engine_ini(existing);
        assert!(merged.contains("[Core.System]"));
        assert!(merged.contains("Paths=../../../Engine/Content"));
        assert!(merged.contains("[WindowsApplication.Accessibility]"));
        assert!(merged.contains("r.ScreenPercentage=150"));
        assert!(merged.contains("r.VSync=0"));
        assert_eq!(merged.matches("[SystemSettings]").count(), 1);
    }

    #[test]
    fn wal_yaml_and_xelan_match_seat_config() {
        let gfx = GraphicsConfig::default();
        let mut srv = ServerConfig::default();
        srv.multiplayer_mode = MultiplayerMode::Client;
        srv.host_ip = "26.15.92.155".into();
        srv.cabinet_seat = 2;

        let yaml = build_wal_userprofile_yaml(&gfx, &srv);
        assert!(yaml.contains("WAL_ALLS_DIPSW: \"0A\""));
        assert!(yaml.contains("WAL_ALLS_HOST: \""));
        assert!(yaml.contains("-ResX=1920, -ResY=1080"));

        let xelan = build_xelan_ta_ini(&srv).unwrap();
        assert!(xelan.contains("TENTATIVE_CABINET_NO,2,"));
        assert!(xelan.contains("TENTATIVE_LAN_SERVER_ON,0,"));
        assert!(xelan.contains("TENTATIVE_LAN_SERVER_FIND_TYPE,1,"));
        assert!(xelan.contains("TENTATIVE_LAN_SERVER_IP,26.15.92.155,"));
    }

    #[test]
    fn semver_comparison_handles_v_prefix_and_prerelease() {
        assert!(is_newer_version("v0.3.5", "v0.3.6"));
        assert!(is_newer_version("v0.3.6", "v0.4.0"));
        assert!(is_newer_version("0.3.6", "v1.0.0"));
        assert!(!is_newer_version("v0.3.6", "v0.3.6"));
        assert!(!is_newer_version("v0.3.6", "v0.3.5"));
        assert!(!is_newer_version("v0.3.6", "v0.3.6-rc1"));
    }

    #[test]
    fn controls_cfg_roundtrips_and_preserves_other_lines() {
        let existing = "# custom comment\nwheel_steer = 0\npad_accel = rt\n";
        let mut ctrl = ControlsConfig::default();
        ctrl.bindings[0] = ("a".into(), "rt".into());
        ctrl.bindings[2] = ("x".into(), "none".into());
        ctrl.deadzone = 0.12;

        let merged_c = ctrl.merge_controls_cfg(existing);
        assert!(merged_c.contains("wheel_steer = 0"));
        assert!(merged_c.contains("pad_accel = a,rt"));
        assert!(merged_c.contains("pad_gear_up = x"));
        assert!(merged_c.contains("pad_test = none"));

        let merged_t = ctrl.merge_ta5_deadzone("render = 1920x1080\ndeadzone = 0.05\n");
        assert!(merged_t.contains("render = 1920x1080"));
        assert!(merged_t.contains("deadzone = 0.12"));

        let parsed = ControlsConfig::parse_cfg(&merged_c, &merged_t);
        assert_eq!(parsed.bindings[0], ("a".into(), "rt".into()));
        assert_eq!(parsed.bindings[2], ("x".into(), "none".into()));
        assert!((parsed.deadzone - 0.12).abs() < 0.001);
    }
}
