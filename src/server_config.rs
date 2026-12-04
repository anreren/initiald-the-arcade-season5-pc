//! Configuration for the embedded IDACS5 PC offline server (`idac-server.toml`).

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

pub const DEFAULT_SERVER_PORT: u16 = 18310;

pub const DEFAULT_SERVER_TOML: &str = r#"# IDACS5 PC — Offline Server Settings
# Reinicie o jogo apos alterar configuracoes de eventos/collab.

# Porta local do servidor embutido (usada em WAL_ALLS_TITLE_HOST / WAL_ALLS_TITLE_URI)
port = 18310

# Nome da loja exibido no jogo e nos times
store_name = "IDACS5 PC"

# Time Release: mantenha 0 para o jogo usar todas as pistas/carros internos do Season 5
# (valores != 0 fazem o jogo pedir getTimereleaseData e sobrescrever a lista de pistas!)
timerelease_no = 0
timerelease_avatar_gacha_no = 0

# Eventos Offline Ativos
enable_stamp_event = true
enable_battle_gift_event = true
enable_round_event = true
enable_timetrial_event = true
enable_league_rewards = true

# Special Mode no Mode Select (0 = desativado por padrao; Story_02..06 ja aparecem no Single Story via _99_P.pak):
#   0 = Desativado (recomendado)
#   2 = MF Ghost (Story_02)
#   3 = Bunta Challenge (Story_03)
#   4 = Touhou Project (Story_04)
#   5 = Hatsune Miku Project DIVA (Story_05)
#   6 = Hot Version (Story_06)
#   7 = Touhou Project 3 (Story_07)
special_story_type = 0

# Expansion Mode Collab (restaurado via GameProject-WindowsNoEditor_99_P.pak):
#   0  = Desativado
#   3  = Kaiji Collab (03_SOZO — Chinchirorin + Mapa, map_id = 0)
#   4  = Touhou / Taiken Collab (04_TAIKEN — todos os 6 Mapas, map_id = 0..5)
#   99 = Todos ativos simultaneamente (Kaiji + Touhou/Taiken)
expansion_content_id = 99
expansion_map_id = 0

# Evento Collabo ativo (EEventCollaboType extraido do Season 5):
#   0  = Nenhum (Off)
#   1  = WMN              (Wangan Midnight)
#   2  = TOHO             (Touhou Project 1)
#   3  = LIFEGUARD        (Lifeguard)
#   4  = MFG              (MF Ghost Manga)
#   5  = ANNIVERSARY_20TH (Initial D 20th Anniversary)
#   6  = TOHO_2           (Touhou Project 2)
#   7  = DIVA             (Hatsune Miku Project DIVA)
#   8  = HOTVERSION       (Hot Version)
#   9  = TOHO_3           (Touhou Project 3)
#   10 = PPTP             (Pop Team Epic)
#   11 = GOTOUBUN         (Quintessential Quintuplets)
#   12 = MFG_ANIME        (MF Ghost Anime)
#   13 = KAIJI            (Kaiji)
#   14 = MAIMAI           (maimai)
#   15 = DRAGON           (Like a Dragon / Yakuza)
collabo_id = 12

# Modo Sandbox (false = progressao normal; true = recarrega tickets FT/Dressup/Avatar e Cash)
sandbox_free_tickets = false
"#;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServerConfig {
    pub port: u16,
    pub store_name: String,
    pub timerelease_no: u32,
    pub timerelease_avatar_gacha_no: u32,
    pub enable_stamp_event: bool,
    pub enable_battle_gift_event: bool,
    pub enable_round_event: bool,
    pub enable_timetrial_event: bool,
    pub enable_league_rewards: bool,
    pub special_story_type: u32,
    pub expansion_content_id: u32,
    pub expansion_map_id: u32,
    pub collabo_id: u32,
    pub sandbox_free_tickets: bool,
}

impl Default for ServerConfig {
    fn default() -> Self {
        Self {
            port: DEFAULT_SERVER_PORT,
            store_name: "IDACS5 PC".into(),
            timerelease_no: 0,
            timerelease_avatar_gacha_no: 0,
            enable_stamp_event: true,
            enable_battle_gift_event: true,
            enable_round_event: true,
            enable_timetrial_event: true,
            enable_league_rewards: true,
            special_story_type: 0, // Story_02..06 unhidden in Single Story via _99_P.pak
            expansion_content_id: 99, // Both 03_SOZO (Kaiji) + 04_TAIKEN (Touhou/Taiken)
            expansion_map_id: 0,
            collabo_id: 12, // MFG_ANIME
            sandbox_free_tickets: false,
        }
    }
}

impl ServerConfig {
    pub fn parse_toml(text: &str) -> Self {
        let mut cfg = Self::default();
        for raw in text.lines() {
            let line = raw.split('#').next().unwrap_or("").trim();
            if line.is_empty() || line.starts_with('[') {
                continue;
            }
            let Some((k, v)) = line.split_once('=') else {
                continue;
            };
            let key = k.trim().to_ascii_lowercase();
            let val = v.trim().trim_matches('"').trim_matches('\'');
            match key.as_str() {
                "port" => {
                    if let Ok(p) = val.parse::<u16>() {
                        if p >= 1024 {
                            cfg.port = p;
                        }
                    }
                }
                "store_name" => {
                    if !val.is_empty() {
                        cfg.store_name = val.to_owned();
                    }
                }
                "timerelease_no" => {
                    if let Ok(n) = val.parse::<u32>() {
                        cfg.timerelease_no = n;
                    }
                }
                "timerelease_avatar_gacha_no" => {
                    if let Ok(n) = val.parse::<u32>() {
                        cfg.timerelease_avatar_gacha_no = n;
                    }
                }
                "enable_stamp_event" => {
                    if let Some(b) = parse_bool(val) {
                        cfg.enable_stamp_event = b;
                    }
                }
                "enable_battle_gift_event" => {
                    if let Some(b) = parse_bool(val) {
                        cfg.enable_battle_gift_event = b;
                    }
                }
                "enable_round_event" => {
                    if let Some(b) = parse_bool(val) {
                        cfg.enable_round_event = b;
                    }
                }
                "enable_timetrial_event" => {
                    if let Some(b) = parse_bool(val) {
                        cfg.enable_timetrial_event = b;
                    }
                }
                "enable_league_rewards" => {
                    if let Some(b) = parse_bool(val) {
                        cfg.enable_league_rewards = b;
                    }
                }
                "special_story_type" => {
                    if let Ok(n) = val.parse::<u32>() {
                        cfg.special_story_type = if n == 0 || (2..=7).contains(&n) { n } else { 7 };
                    }
                }
                "expansion_content_id" => {
                    if let Ok(n) = val.parse::<u32>() {
                        cfg.expansion_content_id = if matches!(n, 0 | 3 | 4 | 99) { n } else { 99 };
                    }
                }
                "expansion_map_id" => {
                    if let Ok(n) = val.parse::<u32>() {
                        cfg.expansion_map_id = n.min(5);
                    }
                }
                "collabo_id" => {
                    if let Ok(n) = val.parse::<u32>() {
                        cfg.collabo_id = n.min(15);
                    }
                }
                "sandbox_free_tickets" => {
                    if let Some(b) = parse_bool(val) {
                        cfg.sandbox_free_tickets = b;
                    }
                }
                _ => {}
            }
        }
        cfg
    }

    pub fn load_or_create(path: &Path) -> Self {
        if !path.exists() {
            if let Some(parent) = path.parent() {
                let _ = fs::create_dir_all(parent);
            }
            let _ = fs::write(path, DEFAULT_SERVER_TOML);
            return Self::default();
        }
        match fs::read_to_string(path) {
            Ok(s) => Self::parse_toml(&s),
            Err(_) => Self::default(),
        }
    }
}

fn parse_bool(s: &str) -> Option<bool> {
    match s.trim().to_ascii_lowercase().as_str() {
        "true" | "1" | "on" => Some(true),
        "false" | "0" | "off" => Some(false),
        _ => None,
    }
}

static SERVER_CFG: OnceLock<Mutex<ServerConfig>> = OnceLock::new();
static SERVER_CFG_PATH: OnceLock<PathBuf> = OnceLock::new();

pub fn config_path() -> &'static Path {
    SERVER_CFG_PATH
        .get_or_init(|| {
            if let Ok(local_app_data) = std::env::var("LOCALAPPDATA") {
                let dir = PathBuf::from(local_app_data).join("rea-initiald");
                if dir.exists() {
                    return dir.join("idac-server.toml");
                }
            }
            PathBuf::from("idac-server.toml")
        })
        .as_path()
}

pub fn get_server_config() -> ServerConfig {
    SERVER_CFG
        .get_or_init(|| Mutex::new(ServerConfig::load_or_create(config_path())))
        .lock()
        .map(|g| g.clone())
        .unwrap_or_default()
}

pub fn log_line(msg: &str) {
    let log_path = config_path().with_file_name("idacs5-pc.log");
    if let Ok(mut f) = fs::OpenOptions::new().create(true).append(true).open(log_path) {
        use std::io::Write;
        let _ = writeln!(f, "{msg}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_default_server_toml() {
        let cfg = ServerConfig::parse_toml(DEFAULT_SERVER_TOML);
        assert_eq!(cfg.port, 18310);
        assert_eq!(cfg.timerelease_no, 0);
        assert_eq!(cfg.collabo_id, 12);
        assert!(cfg.enable_stamp_event);
        assert!(cfg.enable_battle_gift_event);
        assert!(cfg.enable_round_event);
        assert!(cfg.enable_league_rewards);
        assert!(!cfg.sandbox_free_tickets);
    }

    #[test]
    fn parses_overrides_safely() {
        let cfg = ServerConfig::parse_toml(
            "port = 19000\ncollabo_id = 5\nsandbox_free_tickets = true\nenable_round_event = false\n",
        );
        assert_eq!(cfg.port, 19000);
        assert_eq!(cfg.collabo_id, 5);
        assert!(cfg.sandbox_free_tickets);
        assert!(!cfg.enable_round_event);
    }
}
