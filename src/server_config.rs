//! Configuration for the embedded IDACS5 PC offline server (`idac-server.toml`).

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

pub const DEFAULT_SERVER_PORT: u16 = 18310;
pub const DEFAULT_RELAY_PORT: u16 = 18311;
pub const DEFAULT_ECHO1_PORT: u16 = 18312;
pub const DEFAULT_ECHO2_PORT: u16 = 18313;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MultiplayerMode {
    Offline,
    Host,
    Client,
}

impl MultiplayerMode {
    pub fn parse(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "host" | "server" => Self::Host,
            "client" | "join" => Self::Client,
            _ => Self::Offline,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Offline => "offline",
            Self::Host => "host",
            Self::Client => "client",
        }
    }
}

pub const DEFAULT_SERVER_TOML: &str = r#"# IDACS5 PC — Offline & Multiplayer Server Settings
# Reinicie o jogo apos alterar configuracoes.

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

# === Fase 3: Multiplayer (Radmin VPN / LAN) ===
# Use scripts\multiplayer-setup.ps1 para configurar facilmente Solo / Host / Client!
#
# Modo de Matchmaking Online PvP:
#   "offline" = Solo (padrao)
#   "host"    = Este PC hospeda o Matchmaking HTTP (porta 18310) + Relay UDP (porta 18311)
#   "client"  = Conecta ao Host via Radmin VPN / LAN mantendo seu save 100% local
multiplayer_mode = "offline"

# IP do Host na rede Radmin VPN / LAN (ex: "26.12.34.56")
# No Host: coloque seu IP do Radmin VPN (ou deixe vazio para auto-detectar)
# No Client: coloque o IP do Radmin VPN do Host
host_ip = ""

# Porta HTTP do Matchmaking no Host (padrao: 18310)
matching_port = 18310

# Porta UDP do Relay P2P/Fallback no Host (padrao: 18311)
relay_port = 18311

# Jogadores necessarios para formar sala no Matchmaking (2 = 1v1, 4 = 4P)
matching_players = 2

# Tolerancia maxima de ping em ms no Online PvP (original do arcade: 200ms; padrao PC: 2000ms)
max_ping_ms = 2000

# VS na mesma "cabine" (InStore PvP / 店内バトル — 2 a 4 PCs na mesma rede/Radmin):
#   0 = Desativado (Single Seat)
#   1 = Cabine 1 (Host da cabine)
#   2 = Cabine 2 (Client)
#   3 = Cabine 3 (Client)
#   4 = Cabine 4 (Client)
cabinet_seat = 0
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
    // Phase 3: Multiplayer (Radmin VPN / LAN)
    pub multiplayer_mode: MultiplayerMode,
    pub host_ip: String,
    pub matching_port: u16,
    pub relay_port: u16,
    pub matching_players: usize,
    pub max_ping_ms: u32,
    pub cabinet_seat: u8,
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
            multiplayer_mode: MultiplayerMode::Offline,
            host_ip: String::new(),
            matching_port: DEFAULT_SERVER_PORT,
            relay_port: DEFAULT_RELAY_PORT,
            matching_players: 2,
            max_ping_ms: 2000,
            cabinet_seat: 0,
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
                "multiplayer_mode" => {
                    cfg.multiplayer_mode = MultiplayerMode::parse(val);
                }
                "host_ip" => {
                    cfg.host_ip = val.trim().to_owned();
                }
                "matching_port" => {
                    if let Ok(p) = val.parse::<u16>() {
                        if p >= 1024 {
                            cfg.matching_port = p;
                        }
                    }
                }
                "relay_port" => {
                    if let Ok(p) = val.parse::<u16>() {
                        if p >= 1024 {
                            cfg.relay_port = p;
                        }
                    }
                }
                "matching_players" => {
                    if let Ok(n) = val.parse::<usize>() {
                        cfg.matching_players = n.clamp(2, 4);
                    }
                }
                "max_ping_ms" => {
                    if let Ok(ms) = val.parse::<u32>() {
                        cfg.max_ping_ms = ms.clamp(200, 10_000);
                    }
                }
                "cabinet_seat" => {
                    if let Ok(seat) = val.parse::<u8>() {
                        cfg.cabinet_seat = seat.min(4);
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

    pub fn to_toml(&self) -> String {
        let store_escaped = self.store_name.replace('"', "");
        let host_escaped = self.host_ip.replace('"', "");
        format!(
            "# IDACS5 PC — Offline & Multiplayer Server Settings\n\
             # Gerenciado pelo IDACS5 PC Launcher (ou edicao manual).\n\n\
             port = {}\n\
             store_name = \"{}\"\n\
             timerelease_no = {}\n\
             timerelease_avatar_gacha_no = {}\n\n\
             # Eventos Offline Ativos\n\
             enable_stamp_event = {}\n\
             enable_battle_gift_event = {}\n\
             enable_round_event = {}\n\
             enable_timetrial_event = {}\n\
             enable_league_rewards = {}\n\
             special_story_type = {}\n\
             expansion_content_id = {}\n\
             expansion_map_id = {}\n\
             collabo_id = {}\n\
             sandbox_free_tickets = {}\n\n\
             # Fase 3: Multiplayer (Radmin VPN / LAN)\n\
             multiplayer_mode = \"{}\"\n\
             host_ip = \"{}\"\n\
             matching_port = {}\n\
             relay_port = {}\n\
             matching_players = {}\n\
             max_ping_ms = {}\n\
             cabinet_seat = {}\n",
            self.port,
            store_escaped,
            self.timerelease_no,
            self.timerelease_avatar_gacha_no,
            self.enable_stamp_event,
            self.enable_battle_gift_event,
            self.enable_round_event,
            self.enable_timetrial_event,
            self.enable_league_rewards,
            self.special_story_type,
            self.expansion_content_id,
            self.expansion_map_id,
            self.collabo_id,
            self.sandbox_free_tickets,
            self.multiplayer_mode.as_str(),
            host_escaped,
            self.matching_port,
            self.relay_port,
            self.matching_players,
            self.max_ping_ms,
            self.cabinet_seat,
        )
    }

    pub fn save_to(&self, path: &Path) -> std::io::Result<()> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(path, self.to_toml())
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
            "port = 19000\ncollabo_id = 5\nsandbox_free_tickets = true\nenable_round_event = false\nmultiplayer_mode = \"host\"\nhost_ip = \"26.1.2.3\"\nmatching_players = 4\nmax_ping_ms = 1500\ncabinet_seat = 1\n",
        );
        assert_eq!(cfg.port, 19000);
        assert_eq!(cfg.collabo_id, 5);
        assert!(cfg.sandbox_free_tickets);
        assert!(!cfg.enable_round_event);
        assert_eq!(cfg.multiplayer_mode, MultiplayerMode::Host);
        assert_eq!(cfg.host_ip, "26.1.2.3");
        assert_eq!(cfg.matching_players, 4);
        assert_eq!(cfg.max_ping_ms, 1500);
        assert_eq!(cfg.cabinet_seat, 1);
    }
}
