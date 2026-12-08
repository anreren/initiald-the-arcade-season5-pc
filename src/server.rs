//! Embedded HTTP server for IDAC Season 5 Reimagined (Phase 2).
//!
//! Runs on `127.0.0.1:<port>` (default 18310) inside `dxgi.dll`, proxying standard
//! endpoints to `wal_alls`'s built-in `idac` server while unlocking Season 5 Time
//! Releases, Offline Events (Stamp, Battle Gift, Round, Collabo, League), and
//! persistent Local Teams (`Y:\idac\teams.json`).

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde_json::{Value, json};

use crate::events::{
    EventStore, build_boot_battle_gift_event, build_boot_expansion_mode_data,
    build_boot_gacha_data, build_boot_number_lottery, build_boot_round_event,
    build_boot_stamp_info, build_boot_timerelease_data, build_boot_timetrial_event,
};
use crate::matching::MatchingHub;
use crate::server_config::{
    DEFAULT_ECHO1_PORT, DEFAULT_ECHO2_PORT, MultiplayerMode, ServerConfig, get_server_config,
    log_line,
};
use crate::teams::TeamStore;

fn unix_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(1_796_000_000)
}

/// Discovers `wal_alls`'s internal `idac` HTTP server port (`WAL_PORT + 104`, with log fallback).
fn discover_wal_idac_port() -> u16 {
    let base = std::env::var("WAL_PORT")
        .ok()
        .and_then(|s| s.parse::<u16>().ok())
        .unwrap_or(33700);
    let candidate = base.saturating_add(104);
    let addr: SocketAddr = ([127, 0, 0, 1], candidate).into();
    if TcpStream::connect_timeout(&addr, Duration::from_millis(80)).is_ok() {
        return candidate;
    }

    // Fallback: check wal-alls.log if wal_alls used an ephemeral port
    if let Ok(local) = std::env::var("LOCALAPPDATA") {
        let log_path = std::path::PathBuf::from(local)
            .join(r"rea-initiald\wal\run\alls\initial-d-the-arcade-season-5\wal-alls.log");
        if let Ok(text) = std::fs::read_to_string(log_path) {
            for line in text.lines().rev() {
                if let Some(rest) = line.split("idac: server on 127.0.0.1:").nth(1) {
                    if let Ok(p) = rest.trim().parse::<u16>() {
                        return p;
                    }
                }
            }
        }
    }
    candidate
}

pub fn spawn_offline_server() {
    let cfg = get_server_config();
    let team_store = TeamStore::new(TeamStore::default_path());
    let event_store = EventStore::new(EventStore::default_path());
    let matching_hub = MatchingHub::new(
        cfg.host_ip.clone(),
        cfg.relay_port,
        cfg.matching_players,
    );
    let _ = thread::Builder::new()
        .name("idac-offline-server".into())
        .spawn(move || {
            let bind_host = if cfg.multiplayer_mode == MultiplayerMode::Host {
                "0.0.0.0"
            } else {
                "127.0.0.1"
            };
            let addr = format!("{bind_host}:{}", cfg.port);
            match TcpListener::bind(&addr) {
                Ok(listener) => {
                    log_line(&format!(
                        "server: IDACS5 PC server listening on http://{addr}/310/ (mode={}, host_ip='{}', seat={})",
                        cfg.multiplayer_mode.as_str(),
                        cfg.host_ip,
                        cfg.cabinet_seat
                    ));
                    let state = Arc::new(ServerState {
                        cfg,
                        teams: Mutex::new(team_store),
                        events: Mutex::new(event_store),
                        matching: Mutex::new(matching_hub),
                        upstream_port: None,
                    });
                    for stream in listener.incoming().flatten() {
                        let st = Arc::clone(&state);
                        thread::spawn(move || {
                            let _ = handle_client(stream, &st);
                        });
                    }
                }
                Err(e) => {
                    log_line(&format!("server: failed to bind {addr}: {e}"));
                }
            }
        });
}

pub struct ServerState {
    pub cfg: ServerConfig,
    pub teams: Mutex<TeamStore>,
    pub events: Mutex<EventStore>,
    pub matching: Mutex<MatchingHub>,
    /// Explicit upstream port for tests; `None` auto-discovers `wal_alls`.
    pub upstream_port: Option<u16>,
}

fn header_value<'a>(header: &'a str, key: &str) -> &'a str {
    header
        .split(", ")
        .filter_map(|kv| kv.split_once('='))
        .find(|(k, _)| k.trim() == key)
        .map_or("", |(_, v)| v.trim().trim_matches('"'))
}

fn parse_route(path: &str) -> (String, String) {
    let clean = path.split('?').next().unwrap_or(path);
    let parts: Vec<&str> = clean.split('/').filter(|p| !p.is_empty()).collect();
    match parts.iter().position(|p| p.starts_with("initiald")) {
        Some(i) if parts[i] == "initiald-matching" => (
            "matching".to_string(),
            parts.get(i + 1).unwrap_or(&"").to_ascii_lowercase(),
        ),
        Some(i) => (
            parts.get(i + 1).unwrap_or(&"").to_ascii_lowercase(),
            parts.get(i + 2).unwrap_or(&"").to_ascii_lowercase(),
        ),
        None => {
            let last = parts.last().unwrap_or(&"").to_ascii_lowercase();
            if last == "regist" || last == "status" {
                ("matching".to_string(), last)
            } else {
                (String::new(), last)
            }
        }
    }
}

pub fn handle_client(stream: TcpStream, state: &ServerState) -> std::io::Result<()> {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(5)));

    let mut reader = BufReader::new(stream.try_clone()?);
    let mut req_line = String::new();
    if reader.read_line(&mut req_line)? == 0 {
        return Ok(());
    }
    let path = req_line.split_whitespace().nth(1).unwrap_or("/").to_owned();

    let mut content_len: usize = 0;
    let mut app_header = String::new();
    let mut raw_headers = Vec::new();
    loop {
        let mut line = String::new();
        if reader.read_line(&mut line)? == 0 || line == "\r\n" || line == "\n" {
            break;
        }
        if let Some((k, v)) = line.split_once(':') {
            if k.trim().eq_ignore_ascii_case("content-length") {
                content_len = v.trim().parse().unwrap_or(0);
            } else if k.trim().eq_ignore_ascii_case("application") {
                app_header = v.trim().to_owned();
            }
            if !k.trim().eq_ignore_ascii_case("host")
                && !k.trim().eq_ignore_ascii_case("connection")
            {
                raw_headers.push(line);
            }
        }
    }

    let mut body = vec![0u8; content_len];
    if content_len > 0 {
        reader.read_exact(&mut body)?;
    }

    let req_json: Value = serde_json::from_slice(&body).unwrap_or_else(|_| json!({}));
    let (mut category, mut endpoint) = parse_route(&path);
    // Some wal_alls setups resolve `0.0.0.0regist` / `0.0.0.0status` as `POST /` with the
    // matching JSON payload directly in the body; detect those unambiguously by payload keys.
    if category != "matching" {
        if req_json.get("matching_zone").is_some() {
            category = "matching".to_string();
            endpoint = "regist".to_string();
        } else if req_json.get("cancel_flag").is_some() {
            category = "matching".to_string();
            endpoint = "status".to_string();
        }
    }
    let user_id: u64 = header_value(&app_header, "session").parse().unwrap_or(0);
    let country: u64 = header_value(&app_header, "a_country").parse().unwrap_or(19);
    let path_version = path
        .split('/')
        .find(|s| s.len() == 3 && s.chars().all(|c| c.is_ascii_digit()))
        .unwrap_or("310")
        .to_owned();
    let version = path_version;

    let is_loopback = stream
        .peer_addr()
        .map(|a| a.ip().is_loopback())
        .unwrap_or(true);
    let local_advertised_ip = stream
        .local_addr()
        .ok()
        .map(|a| a.ip().to_string())
        .filter(|ip| ip != "0.0.0.0" && ip != "127.0.0.1");

    let peer_ip_tag: u64 = match stream.peer_addr().map(|a| a.ip()) {
        Ok(std::net::IpAddr::V4(v4)) if !v4.is_loopback() => u32::from(v4) as u64,
        _ => 0,
    };
    let matching_player_id: u64 = if peer_ip_tag == 0 {
        user_id
    } else {
        (peer_ip_tag << 32) ^ user_id
    };

    let response_json = if path == "/health" || endpoint == "health" {
        json!({
            "status": "ok",
            "mode": state.cfg.multiplayer_mode.as_str(),
            "host_ip": state.cfg.host_ip,
            "version": concat!("v", env!("CARGO_PKG_VERSION")),
        })
    } else if category == "matching" {
        if state.cfg.multiplayer_mode == MultiplayerMode::Client && !state.cfg.host_ip.is_empty() {
            forward_to_host(
                &state.cfg.host_ip,
                state.cfg.matching_port,
                &path,
                &raw_headers,
                &body,
            )
            .unwrap_or_else(|| {
                json!({
                    "status_code": "0",
                    "host": "",
                    "port": 0,
                    "room_name": "",
                    "state": 1,
                })
            })
        } else {
            let mut hub = state.matching.lock().unwrap_or_else(|e| e.into_inner());
            hub.handle_endpoint(
                &endpoint,
                matching_player_id,
                &req_json,
                local_advertised_ip.as_deref(),
            )
        }
    } else if category == "team" {
        if state.cfg.multiplayer_mode == MultiplayerMode::Client && !state.cfg.host_ip.is_empty() {
            // Hybrid mode: share Teams on the Host server while keeping saves local
            forward_to_host(
                &state.cfg.host_ip,
                state.cfg.matching_port,
                &path,
                &raw_headers,
                &body,
            )
            .unwrap_or_else(|| json!({ "status_code": "0" }))
        } else {
            let store = state.teams.lock().unwrap_or_else(|e| e.into_inner());
            store
                .handle_endpoint(
                    &endpoint,
                    user_id,
                    "PLAYER",
                    country,
                    &state.cfg.store_name,
                    &req_json,
                )
                .unwrap_or_else(|| json!({ "status_code": "0" }))
        }
    } else if !is_loopback {
        // Hybrid Host: allow remote peers to sync Boot/GetConfigData events, never local saves.
        if (category == "boot" && endpoint == "getconfigdata") || endpoint == "getconfigdata" {
            let mut resp = json!({ "status_code": "0" });
            enrich_config_data(&mut resp, &state.cfg, &version);
            resp
        } else {
            json!({ "status_code": "1" })
        }
    } else {
        let upstream_port = state.upstream_port.unwrap_or_else(discover_wal_idac_port);
        let mut resp = forward_to_upstream(upstream_port, &path, &raw_headers, &body)
            .unwrap_or_else(|| json!({ "status_code": "0" }));

        if (category == "boot" && endpoint == "getconfigdata") || endpoint == "getconfigdata" {
            enrich_config_data(&mut resp, &state.cfg, &version);
            // Hybrid Client: overlay active event settings from Host if reachable, keeping local routing.
            let mut synced_from_host = false;
            if state.cfg.multiplayer_mode == MultiplayerMode::Client && !state.cfg.host_ip.is_empty()
            {
                if let Some(host_cfg) = forward_to_host(
                    &state.cfg.host_ip,
                    state.cfg.matching_port,
                    &path,
                    &raw_headers,
                    &body,
                ) {
                    if let (Some(dst), Some(src)) = (resp.as_object_mut(), host_cfg.as_object()) {
                        for k in [
                            "collabo_id",
                            "stamp_info",
                            "expansion_mode_data",
                            "timetrial_event_data",
                            "battle_gift_event_master",
                            "round_event",
                            "number_lottery_data",
                            "league_flag",
                            "play_stamp_enable",
                            "play_stamp_bonus_coin",
                        ] {
                            if let Some(v) = src.get(k) {
                                dst.insert(k.into(), v.clone());
                            }
                        }
                        synced_from_host = true;
                    }
                }
            }
            if synced_from_host {
                log_line(&format!(
                    "server: synced Boot/GetConfigData events from Host {}",
                    state.cfg.host_ip
                ));
            } else {
                log_line(&format!(
                    "server: served enriched {path} (theory_open=1.00.00, collabo={}, expansion={})",
                    state.cfg.collabo_id, state.cfg.expansion_content_id
                ));
            }
        } else if (category == "boot" && endpoint == "getgachadata") || endpoint == "getgachadata" {
            let start_dt: u64 = 1_577_836_800;
            let end_dt: u64 = 2_147_483_647;
            resp = build_boot_gacha_data(start_dt, end_dt);
            log_line(&format!("server: served Season 5 avatar gacha pool for {path}"));
        } else if (category == "boot" && endpoint == "gettimereleasedata")
            || endpoint == "gettimereleasedata"
        {
            resp = build_boot_timerelease_data(resp);
            log_line(&format!(
                "server: served enriched TimeReleaseData (Story_01..07 unlocked) for {path}"
            ));
        } else if (category == "user" && endpoint == "getdata") || endpoint == "getdata" {
            let team_store = state.teams.lock().unwrap_or_else(|e| e.into_inner());
            let event_store = state.events.lock().unwrap_or_else(|e| e.into_inner());
            enrich_user_data(&mut resp, user_id, &state.cfg, &team_store, &event_store);
            log_line(&format!("server: served enriched {path} for user={user_id}"));
        } else if endpoint == "updatestampinfo" {
            let event_store = state.events.lock().unwrap_or_else(|e| e.into_inner());
            event_store.update_stamp_info(user_id, &req_json);
            log_line(&format!("server: saved stamp progress for user={user_id}"));
        } else if endpoint == "updateexpansionmoderesult" {
            let event_store = state.events.lock().unwrap_or_else(|e| e.into_inner());
            event_store.update_expansion_result(user_id, &req_json, unix_now());
            log_line(&format!("server: saved expansion progress for user={user_id}"));
        }
        resp
    };

    let out_bytes = serde_json::to_vec(&response_json).unwrap_or_else(|_| b"{\"status_code\":\"0\"}".to_vec());
    let mut out = stream;
    let resp_head = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        out_bytes.len()
    );
    out.write_all(resp_head.as_bytes())?;
    out.write_all(&out_bytes)?;
    out.flush()
}

fn forward_to_upstream(
    port: u16,
    path: &str,
    headers: &[String],
    body: &[u8],
) -> Option<Value> {
    forward_to_host("127.0.0.1", port, path, headers, body)
}

fn forward_to_host(
    host: &str,
    port: u16,
    path: &str,
    headers: &[String],
    body: &[u8],
) -> Option<Value> {
    let addr: SocketAddr = format!("{host}:{port}").parse().ok()?;
    let mut up = TcpStream::connect_timeout(&addr, Duration::from_secs(3)).ok()?;
    let _ = up.set_read_timeout(Some(Duration::from_secs(5)));
    let _ = up.set_write_timeout(Some(Duration::from_secs(5)));

    let mut req = format!("POST {path} HTTP/1.1\r\nHost: {host}:{port}\r\nConnection: close\r\n");
    for h in headers {
        req.push_str(h);
    }
    req.push_str("\r\n");
    up.write_all(req.as_bytes()).ok()?;
    if !body.is_empty() {
        up.write_all(body).ok()?;
    }
    up.flush().ok()?;

    let mut raw_resp = Vec::new();
    let _ = up.read_to_end(&mut raw_resp);
    let split = raw_resp
        .windows(4)
        .position(|w| w == b"\r\n\r\n")
        .map(|i| i + 4)?;
    serde_json::from_slice::<Value>(&raw_resp[split..]).ok()
}

/// Enriches `Boot/GetConfigData` with Season 5 time releases, offline events, and local routing.
pub fn enrich_config_data(resp: &mut Value, cfg: &ServerConfig, version: &str) {
    let Some(obj) = resp.as_object_mut() else {
        return;
    };
    // Wide event window (2020-01-01 .. 2038-01-19) so WAL_ALLS_TIMEWARP or timezone offsets
    // never cause start_dt <= FDateTime::Now() <= end_dt to fail.
    let start_dt: u64 = 1_577_836_800;
    let end_dt: u64 = 2_147_483_647;
    let api = format!("http://192.168.158.254/{version}/");

    obj.insert("status_code".into(), json!("0"));
    obj.insert("domain_api_game".into(), json!(api.clone()));
    obj.insert("domain_matching".into(), json!(format!("{api}initiald-matching/")));
    // Phase 3: Point NAT/Echo/Ping checks to our embedded local UDP responders so
    // cNetworkTestTool always reports "GOOD" (never NAT-NG) and Online PvP unlocks cleanly.
    obj.insert("domain_echo1".into(), json!(format!("127.0.0.1:{DEFAULT_ECHO1_PORT}")));
    obj.insert("domain_echo2".into(), json!(format!("127.0.0.1:{DEFAULT_ECHO2_PORT}")));
    obj.insert("domain_ping".into(), json!("127.0.0.1"));
    obj.insert("disconnect_offset".into(), json!(10000));
    obj.insert("free_continue_enable".into(), json!(1));
    obj.insert("free_continue_new".into(), json!(1));
    obj.insert("free_continue_play".into(), json!(1));
    obj.insert("time_extension_limit".into(), json!(99));

    // Fix PvE (Theory / 公道最速理論) "Unable to select because it is not the latest version."
    // Season 5 reports device_version "1.00.00" (from amdaemon PowerOn ver=1.00), while
    // wal_alls defaulted theory_open_version to "2.00.00". Keep asset_version / optional_version
    // / timetrial_disp_date from wal_alls untouched so all courses remain available.
    obj.insert("theory_open_version".into(), json!("1.00.00"));
    obj.insert("theory_close_version".into(), json!("9.99.99"));

    // Unlock Season 5 time releases & avatar gachas.
    // Default wal_alls caches timerelease_avatar_gacha_no = 99 with an empty list in
    // AvatarGachaMasterData.bin, which locks the Avatar Shop. Sending >= 102 forces the game
    // to call Boot/getGachaData and populate verified non-dummy Standard + Premium Avatar Gachas.
    let gacha_ver = if cfg.timerelease_avatar_gacha_no <= 101 {
        102
    } else {
        cfg.timerelease_avatar_gacha_no
    };
    let tr_ver = if cfg.timerelease_no == 0 {
        103
    } else {
        cfg.timerelease_no
    };
    obj.insert("time_release_number".into(), json!(tr_ver.to_string()));
    obj.insert("timerelease_no".into(), json!(tr_ver));
    obj.insert("timerelease_avatar_gacha_no".into(), json!(gacha_ver));
    if obj
        .get("gacha_chara_needs")
        .and_then(|v| v.as_i64())
        .unwrap_or(0)
        <= 0
    {
        obj.insert("gacha_chara_needs".into(), json!(100));
    }
    obj.insert("collabo_id".into(), json!(cfg.collabo_id));
    obj.insert("driver_debut_end_date".into(), json!(end_dt));
    obj.insert(
        "league_flag".into(),
        json!(if cfg.enable_league_rewards { 1 } else { 0 }),
    );

    if cfg.enable_stamp_event {
        obj.insert("play_stamp_enable".into(), json!(1));
        obj.insert("play_stamp_bonus_coin".into(), json!(1));
        obj.insert(
            "stamp_info".into(),
            build_boot_stamp_info(cfg, start_dt, end_dt),
        );
    } else {
        obj.insert("play_stamp_enable".into(), json!(0));
        obj.insert("stamp_info".into(), json!([]));
    }

    if cfg.expansion_content_id > 0 {
        obj.insert(
            "expansion_mode_data".into(),
            build_boot_expansion_mode_data(cfg, start_dt, end_dt),
        );
    }

    // Note: Legacy Season 2/3 SpecialMode menus (special_mode_data) were removed from Season 5's
    // PAK and cause a black screen (`RequestAsyncLoad called with empty or only null assets!`).
    // Story_02..06 remain playable cleanly in Single Story via GameProject-WindowsNoEditor_99_P.pak.

    // License Plate Number Lottery (Jackpot -> Full-Tune Ticket Fragments)
    obj.insert("number_lottery_data".into(), build_boot_number_lottery());

    if cfg.enable_timetrial_event {
        obj.insert(
            "timetrial_event_data".into(),
            build_boot_timetrial_event(start_dt, end_dt),
        );
    }

    if cfg.enable_battle_gift_event {
        obj.insert(
            "battle_gift_event_master".into(),
            build_boot_battle_gift_event(start_dt, end_dt),
        );
    } else {
        obj.insert("battle_gift_event_master".into(), json!([]));
    }

    if cfg.enable_round_event {
        obj.insert("round_event".into(), build_boot_round_event(start_dt, end_dt));
    } else {
        obj.insert("round_event".into(), json!([]));
    }
}

/// Enriches `User/GetData` with persisted local team, stamp/expansion progress, and optional sandbox tickets.
pub fn enrich_user_data(
    resp: &mut Value,
    user_id: u64,
    cfg: &ServerConfig,
    team_store: &TeamStore,
    event_store: &EventStore,
) {
    let Some(obj) = resp.as_object_mut() else {
        return;
    };

    if let Some(team) = team_store.find_user_team(user_id) {
        let info = team_store.build_team_info_json(&team, &cfg.store_name);
        obj.insert("team_info".into(), info);
    }

    if cfg.enable_stamp_event && user_id > 0 {
        obj.insert(
            "stamp_event_data".into(),
            event_store.get_user_stamp_data(user_id, cfg),
        );
    }

    if cfg.expansion_content_id > 0 && user_id > 0 {
        let (nodes, contents) = event_store.get_user_expansion_data(user_id, cfg);
        obj.insert("expansion_mode_data".into(), nodes);
        obj.insert("expansion_mode_content_data".into(), contents);
        obj.entry("expansion_mode_ranking_data".to_string())
            .or_insert_with(|| json!([]));
    }

    if cfg.sandbox_free_tickets {
        if let Some(base) = obj.get_mut("user_base_data").and_then(|v| v.as_object_mut()) {
            base.insert("cash".into(), json!(999_999));
            base.insert("dressup_point".into(), json!(9_999));
            base.insert("avatar_point".into(), json!(9_999));
        }
        if let Some(tickets) = obj.get_mut("ticket_data").and_then(|v| v.as_array_mut()) {
            for t in tickets.iter_mut() {
                if let Some(to) = t.as_object_mut() {
                    to.insert("ticket_cnt".into(), json!(99));
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enrich_config_enables_events_and_routes_locally() {
        let cfg = ServerConfig::default();
        let mut resp = json!({
            "status_code": "0",
            "timerelease_no": 0,
            "stamp_info": [],
            "battle_gift_event_master": [],
            "round_event": []
        });
        enrich_config_data(&mut resp, &cfg, "310");
        assert_eq!(resp["domain_api_game"], "http://192.168.158.254/310/");
        assert_eq!(resp["theory_open_version"], "1.00.00");
        assert_eq!(
            resp["domain_matching"],
            "http://192.168.158.254/310/initiald-matching/"
        );
        assert_eq!(resp["timerelease_no"], 103);
        assert_eq!(resp["timerelease_avatar_gacha_no"], 102);
        assert_eq!(resp["gacha_chara_needs"], 100);
        assert_eq!(resp["collabo_id"], 12);
        assert_eq!(resp["stamp_info"][0]["m_stamp_event_id"], 112);
        assert_eq!(resp["stamp_info"][0]["sheet_set"][0]["sheet_no"], 1);
        assert_eq!(resp["timetrial_event_data"]["timetrial_event_id"], 5);
        assert_eq!(resp["timetrial_event_data"]["point"].as_array().unwrap().len(), 26);
        assert_eq!(resp["timetrial_event_data"]["reward"].as_array().unwrap().len(), 3);
        assert_eq!(resp["number_lottery_data"].as_array().unwrap().len(), 10);
        assert_eq!(resp["stamp_info"].as_array().unwrap().len(), 1);
        assert_eq!(resp["battle_gift_event_master"].as_array().unwrap().len(), 0);
        assert_eq!(resp["round_event"][0]["vscount"].as_array().unwrap().len(), 5);
        assert_eq!(resp["league_flag"], 0);

        // Opt-in login banner events still populate full reward tables when enabled
        let mut opt_in = cfg.clone();
        opt_in.enable_battle_gift_event = true;
        opt_in.enable_league_rewards = true;
        enrich_config_data(&mut resp, &opt_in, "310");
        assert_eq!(resp["battle_gift_event_master"][0]["gift_data"].as_array().unwrap().len(), 6);
        assert_eq!(resp["league_flag"], 1);
    }

    #[test]
    fn end_to_end_proxy_enriches_upstream_and_persists_team() {
        // 1. Start mock upstream wal_alls server
        let up_listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let up_port = up_listener.local_addr().unwrap().port();
        thread::spawn(move || {
            for stream in up_listener.incoming().flatten() {
                let mut reader = BufReader::new(stream.try_clone().unwrap());
                let mut line = String::new();
                let _ = reader.read_line(&mut line);
                let mut cl = 0usize;
                loop {
                    let mut h = String::new();
                    if reader.read_line(&mut h).unwrap_or(0) == 0 || h == "\r\n" {
                        break;
                    }
                    if let Some((k, v)) = h.split_once(':') {
                        if k.trim().eq_ignore_ascii_case("content-length") {
                            cl = v.trim().parse().unwrap_or(0);
                        }
                    }
                }
                let mut body = vec![0u8; cl];
                if cl > 0 {
                    let _ = reader.read_exact(&mut body);
                }
                let reply = if line.contains("GetConfigData") {
                    r#"{"status_code":"0","timerelease_no":0}"#
                } else {
                    r#"{"status_code":"0","user_base_data":{"cash":500}}"#
                };
                let mut out = stream;
                let _ = write!(
                    out,
                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    reply.len(),
                    reply
                );
            }
        });

        // 2. Start our Phase 2 server pointing at mock upstream
        let srv_listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let srv_port = srv_listener.local_addr().unwrap().port();
        let uniq = unix_now();
        let teams_file = std::env::temp_dir().join(format!("idac_srv_teams_{uniq}_{srv_port}.json"));
        let events_file = std::env::temp_dir().join(format!("idac_srv_events_{uniq}_{srv_port}.json"));
        let mut cfg = ServerConfig::default();
        cfg.port = srv_port;
        let state = Arc::new(ServerState {
            cfg,
            teams: Mutex::new(TeamStore::new(teams_file.clone())),
            events: Mutex::new(EventStore::new(events_file.clone())),
            matching: Mutex::new(MatchingHub::new("26.1.2.3".into(), 18311, 2)),
            upstream_port: Some(up_port),
        });
        let st_clone = Arc::clone(&state);
        thread::spawn(move || {
            for stream in srv_listener.incoming().flatten() {
                let st = Arc::clone(&st_clone);
                thread::spawn(move || {
                    let _ = handle_client(stream, &st);
                });
            }
        });

        // 3. Call Boot/GetConfigData -> enriched
        let resp = forward_to_upstream(
            srv_port,
            "/310/initiald/Boot/GetConfigData",
            &["application: device_version=\"3.10.00\", session=\"1000000001\"\r\n".into(), "Content-Length: 2\r\n".into()],
            b"{}",
        )
        .unwrap();
        assert_eq!(resp["timerelease_no"], 103);
        assert_eq!(resp["timerelease_avatar_gacha_no"], 102);
        assert_eq!(resp["gacha_chara_needs"], 100);
        assert_eq!(resp["collabo_id"], 12);
        assert_eq!(resp["stamp_info"][0]["m_stamp_event_id"], 112);
        assert_eq!(resp["round_event"].as_array().unwrap().len(), 1);

        // 4. Create team -> persisted -> injected into User/GetData
        let team_body = br#"{"team_name":"RED SUNS"}"#;
        let team_resp = forward_to_upstream(
            srv_port,
            "/310/initiald/Team/CreateTeam",
            &[
                "application: device_version=\"3.10.00\", session=\"1000000001\"\r\n".into(),
                format!("Content-Length: {}\r\n", team_body.len()),
            ],
            team_body,
        )
        .unwrap();
        assert_eq!(team_resp["team_info"]["team_name"], "RED SUNS");

        let user_resp = forward_to_upstream(
            srv_port,
            "/310/initiald/User/GetData",
            &["application: device_version=\"3.10.00\", session=\"1000000001\"\r\n".into(), "Content-Length: 2\r\n".into()],
            b"{}",
        )
        .unwrap();
        assert_eq!(user_resp["team_info"]["team_name"], "RED SUNS");
        assert_eq!(user_resp["user_base_data"]["cash"], 500);
        assert_eq!(user_resp["stamp_event_data"][0]["m_stamp_event_id"], 112);

        let _ = std::fs::remove_file(teams_file);
        let _ = std::fs::remove_file(events_file);
    }

    #[test]
    fn host_and_client_matchmaking_end_to_end() {
        let uniq = unix_now();
        // Start Host server
        let host_listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let host_port = host_listener.local_addr().unwrap().port();
        let mut host_cfg = ServerConfig::default();
        host_cfg.port = host_port;
        host_cfg.multiplayer_mode = MultiplayerMode::Host;
        host_cfg.host_ip = "26.55.66.77".into();
        host_cfg.relay_port = 18311;
        let host_state = Arc::new(ServerState {
            cfg: host_cfg,
            teams: Mutex::new(TeamStore::new(
                std::env::temp_dir().join(format!("idac_host_teams_{uniq}_{host_port}.json")),
            )),
            events: Mutex::new(EventStore::new(
                std::env::temp_dir().join(format!("idac_host_events_{uniq}_{host_port}.json")),
            )),
            matching: Mutex::new(MatchingHub::new("26.55.66.77".into(), 18311, 2)),
            upstream_port: None,
        });
        let hs = Arc::clone(&host_state);
        thread::spawn(move || {
            for stream in host_listener.incoming().flatten() {
                let st = Arc::clone(&hs);
                thread::spawn(move || {
                    let _ = handle_client(stream, &st);
                });
            }
        });

        // Start Client server pointing at Host
        let cli_listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let cli_port = cli_listener.local_addr().unwrap().port();
        let mut cli_cfg = ServerConfig::default();
        cli_cfg.port = cli_port;
        cli_cfg.multiplayer_mode = MultiplayerMode::Client;
        cli_cfg.host_ip = "127.0.0.1".into();
        cli_cfg.matching_port = host_port;
        let cli_state = Arc::new(ServerState {
            cfg: cli_cfg,
            teams: Mutex::new(TeamStore::new(
                std::env::temp_dir().join(format!("idac_cli_teams_{uniq}_{cli_port}.json")),
            )),
            events: Mutex::new(EventStore::new(
                std::env::temp_dir().join(format!("idac_cli_events_{uniq}_{cli_port}.json")),
            )),
            matching: Mutex::new(MatchingHub::new(String::new(), 18311, 2)),
            upstream_port: None,
        });
        let cs = Arc::clone(&cli_state);
        thread::spawn(move || {
            for stream in cli_listener.incoming().flatten() {
                let st = Arc::clone(&cs);
                thread::spawn(move || {
                    let _ = handle_client(stream, &st);
                });
            }
        });

        // Player 1 registers on Host
        let r1 = forward_to_upstream(
            host_port,
            "/310/initiald-matching/regist",
            &["application: session=\"1111\"\r\n".into(), "Content-Length: 2\r\n".into()],
            b"{}",
        )
        .unwrap();
        assert_eq!(r1["status_code"], "0");

        // Player 2 registers via Client -> proxied to Host!
        let r2 = forward_to_upstream(
            cli_port,
            "/310/initiald-matching/regist",
            &["application: session=\"2222\"\r\n".into(), "Content-Length: 2\r\n".into()],
            b"{}",
        )
        .unwrap();
        assert_eq!(r2["status_code"], "0");

        // Both poll status -> both get state=0 (MatchingOK) with same room_name and Host's relay IP!
        let s1 = forward_to_upstream(
            host_port,
            "/310/initiald-matching/status",
            &["application: session=\"1111\"\r\n".into(), "Content-Length: 2\r\n".into()],
            b"{}",
        )
        .unwrap();
        let s2 = forward_to_upstream(
            cli_port,
            "/310/initiald-matching/status",
            &["application: session=\"2222\"\r\n".into(), "Content-Length: 2\r\n".into()],
            b"{}",
        )
        .unwrap();

        assert_eq!(s1["state"], 0);
        assert_eq!(s2["state"], 0);
        assert_eq!(s1["host"], "26.55.66.77");
        assert_eq!(s2["host"], "26.55.66.77");
        assert_eq!(s1["port"], 18311);
        assert_eq!(s1["room_name"], s2["room_name"]);
    }
}
