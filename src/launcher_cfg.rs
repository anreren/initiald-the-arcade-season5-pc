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
            Self::Off => "Desligado (Off)",
            Self::Fxaa => "FXAA (Leve)",
            Self::Taa => "TAA (Padrao UE4)",
            Self::Msaa => "MSAA (Nitido)",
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
}

impl Default for GraphicsConfig {
    fn default() -> Self {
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
            launcher_root: r"E:\InitialDLauncher".into(),
            game_root: r"E:\IDACS5".into(),
        }
    }
}

impl GraphicsConfig {
    pub fn apply_preset(&mut self, level: u8) {
        match level {
            0 => {
                // Baixo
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
                // Medio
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
                // Alto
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
                // Epico (Padrao Arcade+)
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
             game_root = \"{}\"\n",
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

/// Generates WAL `userprofiles/alls/initial-d-the-arcade-season-5.yaml` override content.
pub fn build_wal_userprofile_yaml(gfx: &GraphicsConfig, srv: &ServerConfig) -> String {
    let (dipsw, host_octet) = match srv.cabinet_seat {
        1 => ("03", "6"),
        2 => ("0B", "7"),
        3 => ("13", "8"),
        4 => ("1B", "9"),
        _ => ("07", "5"),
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
         \x20\x20WAL_ALLS_HOST: \"{host_octet}\"\n\
         \x20\x20WAL_WINDOW_POPUP: \"{popup}\"\n\
         \x20\x20WAL_KEEP_ASPECT_RATIO: \"{keep_aspect}\"\n\
         \x20\x20WAL_ALLS_AUTO_CARD: \"{auto_card}\"\n\
         \x20\x20WAL_ALLS_TIMEWARP: \"{timewarp}\"\n"
    )
}

/// Generates `XeLanConfigTA.ini` content for In-Store PvP (`cabinet_seat` 1..4), or `None` for Solo (`0`).
pub fn build_xelan_ta_ini(srv: &ServerConfig) -> Option<String> {
    if srv.cabinet_seat == 0 {
        return None;
    }
    let seat = srv.cabinet_seat.min(4);
    let is_lan_server = if seat == 1 { 1 } else { 0 };
    let find_type = if seat == 1 { 0 } else { 1 };
    let server_ip = if seat == 1 || srv.host_ip.trim().is_empty() {
        "255.255.255.255"
    } else {
        srv.host_ip.trim()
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
    pub initiald_launcher_exe: PathBuf,
    pub arcade_launcher_exe: PathBuf,
    pub idacs5_log: PathBuf,
    pub game_log: PathBuf,
    pub saves_dir: PathBuf,
}

impl LauncherPaths {
    pub fn discover(gfx: &GraphicsConfig) -> Self {
        let local = std::env::var("LOCALAPPDATA").unwrap_or_else(|_| ".".into());
        let app_dir = PathBuf::from(&local).join("rea-initiald");
        let wal_root = app_dir.join("wal");
        let run_dir = wal_root.join(r"run\alls\initial-d-the-arcade-season-5");
        let runtime_dir = app_dir.join(r"runtimes\ta5");
        let ue4_config_dir = run_dir.join(r"App\DAC\WindowsNoEditor\GameProject\Saved\Config\WindowsNoEditor");

        Self {
            server_toml: app_dir.join("idac-server.toml"),
            launcher_toml: app_dir.join("idacs5-launcher.toml"),
            wal_userprofile_yaml: wal_root.join(r"userprofiles\alls\initial-d-the-arcade-season-5.yaml"),
            dxgi_dll: run_dir.join(r"App\DAC\WindowsNoEditor\GameProject\Binaries\Win64\dxgi.dll"),
            collab_pak: runtime_dir.join(r"App\DAC\WindowsNoEditor\GameProject\Content\Paks\GameProject-WindowsNoEditor_99_P.pak"),
            xelan_ta_ini: PathBuf::from(&gfx.game_root)
                .join(r"App\DAC\WindowsNoEditor\GameProject\Plugins\XeLan\Content\XeLanConfigTA.ini"),
            initiald_launcher_exe: PathBuf::from(&gfx.launcher_root).join("initiald-launcher.exe"),
            arcade_launcher_exe: PathBuf::from(&gfx.launcher_root)
                .join(r"components\wal\arcade-launcher.exe"),
            idacs5_log: app_dir.join("idacs5-pc.log"),
            game_log: run_dir.join(r"App\DAC\WindowsNoEditor\GameProject\Saved\Logs\GameProject.log"),
            saves_dir: app_dir.join("saves"),
            ue4_config_dir,
            runtime_dir,
            wal_root,
            app_dir,
        }
    }
}

/// Persists all launcher, server, graphics, WAL profile, and In-Store PvP files cleanly.
pub fn save_all_configs(
    gfx: &GraphicsConfig,
    srv: &ServerConfig,
    paths: &LauncherPaths,
) -> Result<(), String> {
    gfx.save_to(&paths.launcher_toml)
        .map_err(|e| format!("Falha ao salvar idacs5-launcher.toml: {e}"))?;
    srv.save_to(&paths.server_toml)
        .map_err(|e| format!("Falha ao salvar idac-server.toml: {e}"))?;

    // UE4 GameUserSettings.ini & Engine.ini
    fs::create_dir_all(&paths.ue4_config_dir)
        .map_err(|e| format!("Falha ao criar pasta Config UE4: {e}"))?;
    let gus_path = paths.ue4_config_dir.join("GameUserSettings.ini");
    fs::write(&gus_path, gfx.build_game_user_settings_ini())
        .map_err(|e| format!("Falha ao salvar GameUserSettings.ini: {e}"))?;

    let eng_path = paths.ue4_config_dir.join("Engine.ini");
    let existing_eng = fs::read_to_string(&eng_path).unwrap_or_default();
    fs::write(&eng_path, gfx.merge_engine_ini(&existing_eng))
        .map_err(|e| format!("Falha ao salvar Engine.ini: {e}"))?;

    // WAL userprofile YAML
    if let Some(parent) = paths.wal_userprofile_yaml.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("Falha ao criar pasta userprofiles: {e}"))?;
    }
    fs::write(&paths.wal_userprofile_yaml, build_wal_userprofile_yaml(gfx, srv))
        .map_err(|e| format!("Falha ao salvar userprofile YAML: {e}"))?;

    // XeLanConfigTA.ini (non-destructive InStore PvP override)
    if let Some(ini) = build_xelan_ta_ini(srv) {
        if let Some(parent) = paths.xelan_ta_ini.parent() {
            if parent.exists() {
                fs::write(&paths.xelan_ta_ini, ini)
                    .map_err(|e| format!("Falha ao salvar XeLanConfigTA.ini: {e}"))?;
            }
        }
    } else if paths.xelan_ta_ini.exists() {
        let _ = fs::remove_file(&paths.xelan_ta_ini);
    }

    Ok(())
}

/// Launches Initial D THE ARCADE Season 5 directly via `initiald-launcher.exe --play ta5`
/// so SDL2 controller/wheel/keyboard `--input-pipe` works 100% seamlessly while honoring our
/// saved `userprofiles\alls\initial-d-the-arcade-season-5.yaml`, `GameUserSettings.ini`,
/// `Engine.ini`, `idac-server.toml`, and `XeLanConfigTA.ini`.
pub fn launch_game(gfx: &GraphicsConfig, paths: &LauncherPaths) -> Result<(), String> {
    if paths.initiald_launcher_exe.exists() {
        let render = format!("{}x{}", gfx.width, gfx.height);
        Command::new(&paths.initiald_launcher_exe)
            .arg("--play")
            .arg("ta5")
            .arg("--render")
            .arg(&render)
            .spawn()
            .map_err(|e| format!("Falha ao iniciar o jogo via initiald-launcher.exe: {e}"))?;
        return Ok(());
    }
    if !paths.arcade_launcher_exe.exists() {
        return Err(format!(
            "initiald-launcher.exe / arcade-launcher.exe nao encontrado em {}",
            paths.initiald_launcher_exe.display()
        ));
    }
    if !paths.runtime_dir.exists() {
        return Err(format!(
            "Pasta runtime nao encontrada em {}",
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
        .map_err(|e| format!("Falha ao iniciar o jogo: {e}"))?;
    Ok(())
}

/// Triggers an elevated PowerShell UAC prompt to open TCP 18310 and UDP 18311, 32410, 32411, 32420.
pub fn open_firewall_ports(matching_port: u16, relay_port: u16) -> Result<(), String> {
    let ps_cmd = format!(
        "New-NetFirewallRule -DisplayName 'IDACS5 PC Multiplayer TCP' -Direction Inbound -Protocol TCP -LocalPort {matching_port} -Action Allow -ErrorAction SilentlyContinue; \
         New-NetFirewallRule -DisplayName 'IDACS5 PC Multiplayer UDP' -Direction Inbound -Protocol UDP -LocalPort {relay_port},32410,32411,32420 -Action Allow -ErrorAction SilentlyContinue"
    );
    let wrapper = format!(
        "Start-Process powershell -Verb RunAs -ArgumentList '-NoProfile -Command \"{ps_cmd}\"'"
    );
    Command::new("powershell")
        .args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", &wrapper])
        .spawn()
        .map_err(|e| format!("Falha ao abrir UAC do Firewall: {e}"))?;
    Ok(())
}

/// Lists detected IPv4 addresses (Radmin `26.x.x.x` prioritized first).
pub fn detect_radmin_or_lan_ip() -> String {
    crate::matching::detect_local_lan_ip().unwrap_or_default()
}

/// Friendly names for all 16 Season 5 `EEventCollaboType` entries (`collabo_id = 0..15`).
pub const COLLABO_OPTIONS: &[(u32, &str)] = &[
    (0, "0 - Nenhum (Off)"),
    (1, "1 - Wangan Midnight (WMN)"),
    (2, "2 - Touhou Project 1"),
    (3, "3 - Lifeguard"),
    (4, "4 - MF Ghost (Manga)"),
    (5, "5 - Initial D 20th Anniversary"),
    (6, "6 - Touhou Project 2"),
    (7, "7 - Hatsune Miku Project DIVA"),
    (8, "8 - Hot Version"),
    (9, "9 - Touhou Project 3"),
    (10, "10 - Pop Team Epic"),
    (11, "11 - Quintessential Quintuplets"),
    (12, "12 - MF Ghost (Anime)"),
    (13, "13 - Kaiji"),
    (14, "14 - maimai"),
    (15, "15 - Like a Dragon (Yakuza)"),
];

pub const EXPANSION_OPTIONS: &[(u32, &str)] = &[
    (99, "Ambos (Kaiji + Touhou/Taiken) [Recomendado]"),
    (3, "Somente Kaiji (03_SOZO)"),
    (4, "Somente Touhou / Taiken (04_TAIKEN)"),
    (0, "Desativado"),
];

pub const SPECIAL_STORY_OPTIONS: &[(u32, &str)] = &[
    (0, "Desativado (Story_02..06 ja no Single Story)"),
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
        assert!(yaml.contains("WAL_ALLS_DIPSW: \"0B\""));
        assert!(yaml.contains("WAL_ALLS_HOST: \"7\""));
        assert!(yaml.contains("-ResX=1920, -ResY=1080"));

        let xelan = build_xelan_ta_ini(&srv).unwrap();
        assert!(xelan.contains("TENTATIVE_CABINET_NO,2,"));
        assert!(xelan.contains("TENTATIVE_LAN_SERVER_ON,0,"));
        assert!(xelan.contains("TENTATIVE_LAN_SERVER_FIND_TYPE,1,"));
        assert!(xelan.contains("TENTATIVE_LAN_SERVER_IP,26.15.92.155,"));
    }
}
