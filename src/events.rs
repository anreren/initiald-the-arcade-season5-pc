//! Persistent local event progression store (`Y:\idac\events.json`) + Season 5 event builders.
//!
//! Handles:
//! - Play Stamp / Collab Stamp Rally (`stamp_info` in `Boot/GetConfigData`,
//!   `stamp_event_data` in `User/GetData`, `User/UpdateStampInfo`)
//! - Expansion Mode collabs (`03_SOZO` Kaiji & `04_TAIKEN` Touhou/Taiken —
//!   `expansion_mode_data` in `Boot/GetConfigData`, `User/GetData`,
//!   and `User/UpdateExpansionModeResult`)
//! - Time Trial Event (`timetrial_event_data` in `Boot/GetConfigData`)
//! - Round Event (`round_event` in `Boot/GetConfigData`)

use std::fs;
use std::path::PathBuf;

use serde_json::{Value, json};

use crate::server_config::ServerConfig;

pub struct EventStore {
    path: PathBuf,
}

impl EventStore {
    pub fn new(path: PathBuf) -> Self {
        Self { path }
    }

    pub fn default_path() -> PathBuf {
        let y_path = PathBuf::from(r"Y:\idac\events.json");
        if y_path.parent().map_or(false, |p| p.exists()) {
            return y_path;
        }
        if let Ok(local) = std::env::var("LOCALAPPDATA") {
            let p = PathBuf::from(local).join(r"rea-initiald\saves\ta5\idac\events.json");
            if let Some(parent) = p.parent() {
                let _ = fs::create_dir_all(parent);
            }
            return p;
        }
        PathBuf::from("events.json")
    }

    fn load(&self) -> Value {
        fs::read_to_string(&self.path)
            .ok()
            .and_then(|s| serde_json::from_str::<Value>(&s).ok())
            .filter(|v| v.is_object())
            .unwrap_or_else(|| json!({ "users": {} }))
    }

    fn save(&self, data: &Value) {
        if let Some(parent) = self.path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        if let Ok(text) = serde_json::to_string_pretty(data) {
            let _ = fs::write(&self.path, text);
        }
    }

    fn ensure_user_entry<'a>(root: &'a mut Value, user_id: u64) -> &'a mut Value {
        let users = root
            .as_object_mut()
            .unwrap()
            .entry("users".to_string())
            .or_insert_with(|| json!({}));
        users
            .as_object_mut()
            .unwrap()
            .entry(user_id.to_string())
            .or_insert_with(|| {
                json!({
                    "stamps": [],
                    "expansion_nodes": [],
                    "expansion_contents": []
                })
            })
    }

    /// Returns `stamp_event_data` array for `User/GetData`, ensuring active stamp event exists.
    pub fn get_user_stamp_data(&self, user_id: u64, cfg: &ServerConfig) -> Value {
        let mut root = self.load();
        let active_id = active_stamp_event_id(cfg);
        let mut changed = false;
        let result = {
            let entry = Self::ensure_user_entry(&mut root, user_id);
            let stamps = entry
                .as_object_mut()
                .unwrap()
                .entry("stamps".to_string())
                .or_insert_with(|| json!([]))
                .as_array_mut()
                .unwrap();

            if cfg.enable_stamp_event
                && !stamps
                    .iter()
                    .any(|s| s["m_stamp_event_id"].as_u64() == Some(active_id as u64))
            {
                stamps.push(default_stamp_progress(active_id));
                changed = true;
            }
            Value::Array(stamps.clone())
        };
        if changed {
            self.save(&root);
        }
        result
    }

    /// Persists `User/UpdateStampInfo` payload from the game.
    pub fn update_stamp_info(&self, user_id: u64, req: &Value) {
        let incoming: Vec<&Value> = if let Some(arr) = req.get("stamp_event_data").and_then(|v| v.as_array()) {
            arr.iter().collect()
        } else if req.get("m_stamp_event_id").is_some() {
            vec![req]
        } else {
            return;
        };

        let mut root = self.load();
        {
            let entry = Self::ensure_user_entry(&mut root, user_id);
            let stamps = entry
                .as_object_mut()
                .unwrap()
                .entry("stamps".to_string())
                .or_insert_with(|| json!([]))
                .as_array_mut()
                .unwrap();

            for item in incoming {
                let id = item["m_stamp_event_id"].as_u64().unwrap_or(0) as u32;
                if id == 0 {
                    continue;
                }
                let updated = json!({
                    "m_stamp_event_id": id,
                    "select_flag": item["select_flag"].as_i64().unwrap_or(1),
                    "stamp_masu": item["stamp_masu"].as_i64().unwrap_or(0),
                    "daily_bonus": item["daily_bonus"].as_i64().unwrap_or(0),
                    "weekly_bonus": item["weekly_bonus"].as_i64().unwrap_or(0),
                    "weekday_bonus": item["weekday_bonus"].as_i64().unwrap_or(0),
                    "weekend_bonus": item["weekend_bonus"].as_i64().unwrap_or(0),
                    "total_bonus": item["total_bonus"].as_i64().unwrap_or(0),
                    "day_total_bonus": item["day_total_bonus"].as_i64().unwrap_or(0),
                    "store_battle_bonus": item["store_battle_bonus"].as_i64().unwrap_or(0),
                    "story_bonus": item["story_bonus"].as_i64().unwrap_or(0),
                    "online_battle_bonus": item["online_battle_bonus"].as_i64().unwrap_or(0),
                    "timetrial_bonus": item["timetrial_bonus"].as_i64().unwrap_or(0),
                    "fasteststreetlegaltheory_bonus": item["fasteststreetlegaltheory_bonus"].as_i64().unwrap_or(0),
                    "collaboration_bonus": item["collaboration_bonus"].as_i64().unwrap_or(0),
                    "add_bonus_daily_flag_1": item["add_bonus_daily_flag_1"].as_i64().unwrap_or(0),
                    "add_bonus_daily_flag_2": item["add_bonus_daily_flag_2"].as_i64().unwrap_or(0),
                    "add_bonus_daily_flag_3": item["add_bonus_daily_flag_3"].as_i64().unwrap_or(0),
                    "new_flag": 0,
                    "convert_flag": item["convert_flag"].as_i64().unwrap_or(0)
                });
                if let Some(existing) = stamps
                    .iter_mut()
                    .find(|s| s["m_stamp_event_id"].as_u64() == Some(id as u64))
                {
                    *existing = updated;
                } else {
                    stamps.push(updated);
                }
            }
        }
        self.save(&root);
    }

    /// Returns `(expansion_mode_data, expansion_mode_content_data)` for `User/GetData`.
    pub fn get_user_expansion_data(&self, user_id: u64, cfg: &ServerConfig) -> (Value, Value) {
        let mut root = self.load();
        let mut changed = false;
        let result = {
            let entry = Self::ensure_user_entry(&mut root, user_id);
            let obj = entry.as_object_mut().unwrap();
            let nodes = obj
                .entry("expansion_nodes".to_string())
                .or_insert_with(|| json!([]))
                .clone();
            let contents = obj
                .entry("expansion_contents".to_string())
                .or_insert_with(|| json!([]))
                .as_array_mut()
                .unwrap();

            let required_ids: &[u32] = match cfg.expansion_content_id {
                3 => &[3],
                4 => &[4],
                99 => &[3, 4],
                _ => &[],
            };
            for &cid in required_ids {
                if !contents.iter().any(|c| c["content_id"].as_u64() == Some(cid as u64)) {
                    contents.push(json!({
                        "content_id": cid,
                        "general_flag": 0,
                        "param_1": 0,
                        "param_2": 0,
                        "param_3": 0
                    }));
                    changed = true;
                }
            }
            (nodes, Value::Array(contents.clone()))
        };
        if changed {
            self.save(&root);
        }
        result
    }

    /// Persists `User/UpdateExpansionModeResult` from the game.
    pub fn update_expansion_result(&self, user_id: u64, req: &Value, now: u64) {
        let content_id = req["content_id"].as_u64().unwrap_or(0) as u32;
        if content_id == 0 {
            return;
        }
        let map_id = req["map_id"].as_u64().unwrap_or(0) as u32;
        let position_id = req["position_id"].as_i64().unwrap_or(0);
        let clear_flag = req["clear_flag"].as_i64().unwrap_or(0);

        let mut root = self.load();
        {
            let entry = Self::ensure_user_entry(&mut root, user_id);
            let obj = entry.as_object_mut().unwrap();
            let nodes = obj
                .entry("expansion_nodes".to_string())
                .or_insert_with(|| json!([]))
                .as_array_mut()
                .unwrap();

            if let Some(node) = nodes.iter_mut().find(|n| {
                n["content_id"].as_u64() == Some(content_id as u64)
                    && n["map_id"].as_u64() == Some(map_id as u64)
                    && n["position_id"].as_i64() == Some(position_id)
            }) {
                let pc = node["play_count"].as_i64().unwrap_or(0) + 1;
                let cc = node["clear_count"].as_i64().unwrap_or(0) + if clear_flag != 0 { 1 } else { 0 };
                let cf = if clear_flag != 0 { 1 } else { node["clear_flag"].as_i64().unwrap_or(0) };
                node["play_count"] = json!(pc);
                node["clear_count"] = json!(cc);
                node["clear_flag"] = json!(cf);
                node["update_dt"] = json!(now);
            } else {
                nodes.push(json!({
                    "content_id": content_id,
                    "map_id": map_id,
                    "position_id": position_id,
                    "clear_flag": if clear_flag != 0 { 1 } else { 0 },
                    "play_count": 1,
                    "clear_count": if clear_flag != 0 { 1 } else { 0 },
                    "update_dt": now
                }));
            }

            if let Some(gf) = req.get("general_flag").and_then(|v| v.as_i64()) {
                let contents = obj
                    .entry("expansion_contents".to_string())
                    .or_insert_with(|| json!([]))
                    .as_array_mut()
                    .unwrap();
                let updated = json!({
                    "content_id": content_id,
                    "general_flag": gf,
                    "param_1": req["param_1"].as_i64().unwrap_or(0),
                    "param_2": req["param_2"].as_i64().unwrap_or(0),
                    "param_3": req["param_3"].as_i64().unwrap_or(0)
                });
                if let Some(c) = contents
                    .iter_mut()
                    .find(|c| c["content_id"].as_u64() == Some(content_id as u64))
                {
                    *c = updated;
                } else {
                    contents.push(updated);
                }
            }
        }
        self.save(&root);
    }
}

fn default_stamp_progress(m_stamp_event_id: u32) -> Value {
    json!({
        "m_stamp_event_id": m_stamp_event_id,
        "select_flag": 1,
        "stamp_masu": 0,
        "daily_bonus": 0,
        "weekly_bonus": 0,
        "weekday_bonus": 0,
        "weekend_bonus": 0,
        "total_bonus": 0,
        "day_total_bonus": 0,
        "store_battle_bonus": 0,
        "story_bonus": 0,
        "online_battle_bonus": 0,
        "timetrial_bonus": 0,
        "fasteststreetlegaltheory_bonus": 0,
        "collaboration_bonus": 0,
        "add_bonus_daily_flag_1": 0,
        "add_bonus_daily_flag_2": 0,
        "add_bonus_daily_flag_3": 0,
        "new_flag": 1,
        "convert_flag": 0
    })
}

pub fn active_stamp_event_id(cfg: &ServerConfig) -> u32 {
    if cfg.collabo_id > 0 {
        100 + cfg.collabo_id
    } else {
        1
    }
}

pub fn collabo_display_name(collabo_id: u32) -> &'static str {
    match collabo_id {
        1 => "WANGAN MIDNIGHT COLLAB",
        2 => "TOUHOU PROJECT COLLAB 1",
        3 => "LIFEGUARD COLLAB",
        4 => "MF GHOST MANGA COLLAB",
        5 => "INITIAL D 20TH ANNIVERSARY",
        6 => "TOUHOU PROJECT COLLAB 2",
        7 => "PROJECT DIVA COLLAB",
        8 => "HOT VERSION COLLAB",
        9 => "TOUHOU PROJECT COLLAB 3",
        10 => "POP TEAM EPIC COLLAB",
        11 => "QUINTESSENTIAL QUINTUPLETS",
        12 => "MF GHOST ANIME COLLAB",
        13 => "KAIJI COLLAB",
        14 => "MAIMAI COLLAB",
        15 => "LIKE A DRAGON COLLAB",
        _ => "IDACS5 PC PLAY STAMP",
    }
}

/// Builds a Season 5 compliant `stamp_info` array matching `GameProject-Win64-Shipping.exe`
/// parser at RVA `0x77c84e..0x77d359` and `DT_PlayStampDefaultSheet` (`sheet_design` 0..6,
/// `sheet_stamp` 1..8).
///
/// Every square (`1..=10`) across 82 sheets (820 rewards total) grants a unique reward,
/// alternating round-robin across all car cosmetics, BGMs, stickers, auras, start menu BGs,
/// and all rewards from disabled/legacy events (Battle Gift, Round Event, Time Trial, Lottery),
/// with boosted stamp gain per play.
pub fn build_boot_stamp_info(cfg: &ServerConfig, start_dt: u64, end_dt: u64) -> Value {
    let stamp_id = active_stamp_event_id(cfg);
    let event_nm = collabo_display_name(cfg.collabo_id);
    // Valid SheetDesignID values from DT_PlayStampDefaultSheet: 0, 1, 2, 3, 5, 6
    let sheet_design = match cfg.collabo_id % 6 {
        0 => 2,
        1 => 3,
        2 => 1,
        3 => 5,
        4 => 6,
        _ => 0,
    };
    let sheet_stamp = ((cfg.collabo_id % 8) + 1) as i32;

    // Verified Season 5 ERewardCategoryID values & PAK DataTable IDs:
    const CAT_CUSTOMIZE_TICKET: u32 = 3;
    const CAT_AVATAR_TICKET: u32 = 5;
    const CAT_TACHOMETER: u32 = 6;       // DT_WidgetSetting_Factory_CustomizeMeter (1..=112)
    const CAT_AURA_SHAPE: u32 = 7;       // DT_AuraShapeInfo (1..=29)
    const CAT_AURA_COLOR: u32 = 8;       // DT_AuraColorInfo (1..=11)
    const CAT_AVATAR_BG: u32 = 18;       // Event Avatar BG (117)
    const CAT_CHAT_STAMP: u32 = 21;      // Battle Gift + Round Event + Time Trial stamps
    const CAT_KEYCHAIN: u32 = 22;        // DT_MirrorAccessory (1..=150)
    const CAT_FULL_TUNE_TICKET: u32 = 25;
    const CAT_WATER_CUP: u32 = 26;       // DT_WidgetSetting_Factory_CustomizeCup (1..=65)
    const CAT_BGM: u32 = 27;             // Race BGMs (1..=120)
    const CAT_START_MENU_BG: u32 = 31;   // DT_StartMenuBG (1..=21)
    const CAT_DX_COLOR: u32 = 32;        // DT_CarShopColor_Deluxe (1..=77)
    const CAT_AURA_LINE: u32 = 33;       // DT_AuraWhiteLineTable (1..=11)
    const CAT_FULL_TUNE_FRAG: u32 = 34;  // Full-Tune Car Ticket Fragments
    const CAT_NEON: u32 = 35;            // DT_NeonTableInfo (1..=126)
    const CAT_TEAM_STICKER: u32 = 36;    // DT_TeamLogoList (81 verified IDs)

    const TEAM_STICKER_IDS: &[u32] = &[
        1, 2, 3, 4, 11, 12, 13, 14, 21, 22, 23, 24,
        230090, 230091, 230092, 230093, 230094, 230095, 230096, 230097,
        230098, 230099, 230100, 230101, 230102, 230103,
        240501, 240502, 240503, 240504, 240511, 240512, 240513, 240514,
        240521, 240522, 240523, 240524, 240531, 240532, 240533, 240534,
        240541, 240542, 240543, 240544, 240551,
        260501, 260502, 260503, 260504, 260511, 260512, 260513, 260514,
        260521, 260522, 260523, 260524, 260531, 260541, 260542, 260543,
        260544, 260551, 260552, 260553, 260554, 260901, 260902, 260903,
        309001, 309002, 309003, 309004, 309005, 309006, 309007, 309008,
        309009, 309010,
    ];

    // Build per-category queues so rewards alternate cleanly across every square
    let keychains: Vec<(u32, u32)> = (1..=150).map(|id| (CAT_KEYCHAIN, id)).collect();
    let tachometers: Vec<(u32, u32)> = (1..=112).map(|id| (CAT_TACHOMETER, id)).collect();
    let water_cups: Vec<(u32, u32)> = (1..=65).map(|id| (CAT_WATER_CUP, id)).collect();
    let neons: Vec<(u32, u32)> = (1..=126).map(|id| (CAT_NEON, id)).collect();
    let bgms: Vec<(u32, u32)> = (1..=120).map(|id| (CAT_BGM, id)).collect();
    let dx_colors: Vec<(u32, u32)> = (1..=77).map(|id| (CAT_DX_COLOR, id)).collect();
    let stickers: Vec<(u32, u32)> = TEAM_STICKER_IDS.iter().map(|&id| (CAT_TEAM_STICKER, id)).collect();
    let mut auras: Vec<(u32, u32)> = Vec::with_capacity(51);
    for id in 1..=29 {
        auras.push((CAT_AURA_SHAPE, id));
    }
    for id in 1..=11 {
        auras.push((CAT_AURA_COLOR, id));
    }
    for id in 1..=11 {
        auras.push((CAT_AURA_LINE, id));
    }
    let menu_bgs: Vec<(u32, u32)> = (1..=21).map(|id| (CAT_START_MENU_BG, id)).collect();
    // All rewards from disabled/legacy events (Battle Gift, Round Event, Time Trial, Lottery)
    let event_rewards: Vec<(u32, u32)> = vec![
        // Battle Gift drops
        (CAT_CHAT_STAMP, 418),
        (CAT_CHAT_STAMP, 419),
        (CAT_CHAT_STAMP, 422),
        (CAT_CHAT_STAMP, 423),
        (CAT_CHAT_STAMP, 426),
        (CAT_CHAT_STAMP, 427),
        // Round Event milestones
        (CAT_CHAT_STAMP, 34),
        (CAT_CHAT_STAMP, 35),
        (CAT_CHAT_STAMP, 317),
        (CAT_CHAT_STAMP, 370),
        // Time Trial Event milestones
        (CAT_CHAT_STAMP, 496),
        (CAT_CHAT_STAMP, 497),
        (CAT_AVATAR_BG, 117),
        // League / Lottery / Progression tickets
        (CAT_FULL_TUNE_FRAG, 1),
        (CAT_CUSTOMIZE_TICKET, 2),
        (CAT_AVATAR_TICKET, 2),
        (CAT_FULL_TUNE_TICKET, 1),
    ];

    let buckets: [Vec<(u32, u32)>; 10] = [
        keychains,
        tachometers,
        water_cups,
        neons,
        bgms,
        dx_colors,
        stickers,
        auras,
        menu_bgs,
        event_rewards,
    ];
    let mut cursors = [0usize; 10];
    let total_items: usize = buckets.iter().map(Vec::len).sum();
    const SQUARES_PER_SHEET: usize = 10;
    let total_sheets = (total_items + SQUARES_PER_SHEET - 1) / SQUARES_PER_SHEET;
    let target_len = total_sheets * SQUARES_PER_SHEET;

    let mut rewards: Vec<(u32, u32)> = Vec::with_capacity(target_len);
    while rewards.len() < total_items {
        for b in 0..buckets.len() {
            if cursors[b] < buckets[b].len() {
                rewards.push(buckets[b][cursors[b]]);
                cursors[b] += 1;
            }
        }
    }
    // Pad final sheet (if needed) with Full-Tune Fragments so every square 1..=10 has a reward
    while rewards.len() < target_len {
        rewards.push((CAT_FULL_TUNE_FRAG, 1));
    }

    let mut sheets = Vec::with_capacity(total_sheets);
    for sheet_idx in 0..total_sheets {
        let sheet_no = (sheet_idx + 1) as u32;
        let loop_flag = if sheet_idx + 1 == total_sheets { 1 } else { 0 };
        let mut stamp_sheet = Vec::with_capacity(SQUARES_PER_SHEET);
        for masu in 1..=SQUARES_PER_SHEET {
            let idx = sheet_idx * SQUARES_PER_SHEET + (masu - 1);
            let (cat_a, type_a) = rewards[idx];
            let is_end = masu == SQUARES_PER_SHEET;
            stamp_sheet.push(json!({
                "reward_setting_masu": masu as u32,
                "reward_category_a": cat_a,
                "reward_type_a": type_a,
                "reward_category_b": if is_end { 1 } else { 0 },
                "reward_type_b": if is_end { 10000 } else { 0 },
                "reward_is_pickup": if is_end { 1 } else { 0 },
                "reward_pickup_display_name": if is_end { "SHEET COMPLETE" } else { "" }
            }));
        }
        sheets.push(json!({
            "sheet_no": sheet_no,
            "loop_flag": loop_flag,
            "stamp_sheet": stamp_sheet
        }));
    }

    json!([{
        "m_stamp_event_id": stamp_id,
        "stamp_event_nm": event_nm,
        "start_dt": start_dt,
        "end_dt": end_dt,
        "play_bonus": 3,
        "daily_bonus": 3,
        "weekly_bonus": 3,
        "add_bonus": [
            {
                "bonus_category": 1,
                "bonus_play_num": 1,
                "bonus_stamp_num": 3,
                "bonus_daily_flag": 0
            }
        ],
        "sheet_design": sheet_design,
        "sheet_stamp": sheet_stamp,
        "sheet_prohibitfreeplaystampcount": 0,
        "sheet_set": sheets,
        "weekday_bonus": 2,
        "weekend_bonus": 3,
        "convert_from_stamp_event_nm": ""
    }])
}

/// Builds Season 5 `expansion_mode_data` for `Boot/GetConfigData` (parser at RVA `0x77abce`).
/// Season 5 `.pak` (restored via `_99_P.pak`) ships two complete Expansion Mode collabs:
/// - `content_id = 3`: `03_SOZO` (Kaiji Collab + Chinchirorin, `map_id = 0`)
/// - `content_id = 4`: `04_TAIKEN` (Touhou/Taiken Collab, `map_id = 0..5`)
/// Setting `expansion_content_id = 99` enables both simultaneously with all maps unlocked.
pub fn build_boot_expansion_mode_data(cfg: &ServerConfig, start_dt: u64, end_dt: u64) -> Value {
    let mut list = Vec::new();
    let mut ev_id = 1u32;

    if cfg.expansion_content_id == 3 || cfg.expansion_content_id == 99 {
        list.push(json!({
            "expansion_event_id": ev_id,
            "content_id": 3,
            "map_id": 0,
            "start_dt": start_dt,
            "end_dt": end_dt,
            "ranking_type": 0,
            "guest_open_flag": 1,
            "create_dt": start_dt
        }));
        ev_id += 1;
    }

    if cfg.expansion_content_id == 4 || cfg.expansion_content_id == 99 {
        for map_id in 0..=5u32 {
            list.push(json!({
                "expansion_event_id": ev_id,
                "content_id": 4,
                "map_id": map_id,
                "start_dt": start_dt,
                "end_dt": end_dt,
                "ranking_type": 0,
                "guest_open_flag": 1,
                "create_dt": start_dt
            }));
            ev_id += 1;
        }
    }

    Value::Array(list)
}

/// Builds Season 5 `round_event` for `Boot/GetConfigData` (parser at RVA `0x77ada2`)
/// with real VS-count milestone rewards ported from Artemis (`round_S3R1.json`).
pub fn build_boot_round_event(start_dt: u64, end_dt: u64) -> Value {
    json!([{
        "round_event_id": 1,
        "round_event_nm": "IDACS5 PC ROUND 1",
        "start_dt": start_dt,
        "end_dt": end_dt,
        "round_start_rank": 11,
        "random_hidden_flag": 0,
        "save_filename": "",
        "vscount": [
            {
                "reward_upper_limit": 10,
                "reward_lower_limit": 10,
                "reward": [{ "reward_category": 21, "reward_type": 34 }]
            },
            {
                "reward_upper_limit": 40,
                "reward_lower_limit": 40,
                "reward": [{ "reward_category": 21, "reward_type": 35 }]
            },
            {
                "reward_upper_limit": 60,
                "reward_lower_limit": 60,
                "reward": [{ "reward_category": 7, "reward_type": 9 }]
            },
            {
                "reward_upper_limit": 120,
                "reward_lower_limit": 120,
                "reward": [{ "reward_category": 21, "reward_type": 317 }]
            },
            {
                "reward_upper_limit": 160,
                "reward_lower_limit": 160,
                "reward": [{ "reward_category": 21, "reward_type": 370 }]
            }
        ]
    }])
}

/// Builds Season 5 `timetrial_event_data` for `Boot/GetConfigData` (parser at RVA `0x797eef`:
/// `GetObjectField`, NOT an array) with the full 26-tier point curve & milestone rewards
/// ported from Artemis (`timetrial/*.json`).
pub fn build_boot_timetrial_event(start_dt: u64, end_dt: u64) -> Value {
    json!({
        "timetrial_event_id": 5,
        "name": "IDACS5 PC TIME ATTACK EVENT",
        "start_dt": start_dt,
        "end_dt": end_dt,
        "course_id": 18,
        "point": [
            50, 80, 80, 80, 80,
            100, 100, 100, 100,
            120, 120, 120, 120,
            140, 140, 140, 140,
            160, 160, 160, 160,
            180, 180, 180, 180,
            200
        ],
        "reward": [
            {
                "point": 500,
                "reward_category_a": 21,
                "reward_type_a": 496,
                "reward_category_b": 5,
                "reward_type_b": 1
            },
            {
                "point": 1000,
                "reward_category_a": 21,
                "reward_type_a": 497,
                "reward_category_b": 3,
                "reward_type_b": 2
            },
            {
                "point": 1500,
                "reward_category_a": 18,
                "reward_type_a": 117,
                "reward_category_b": 34,
                "reward_type_b": 1
            }
        ]
    })
}

/// Builds Season 5 `battle_gift_event_master` for `Boot/GetConfigData` with full drop table
/// (`gift_data`) ported from Artemis (`battle_gift/touhou_1st.json`).
pub fn build_boot_battle_gift_event(start_dt: u64, end_dt: u64) -> Value {
    let drops: &[(u32, u32, u32, u32, u32)] = &[
        // (gift_id, reward_category, reward_type, rarity, first_distribution_rate)
        (0, 21, 418, 3, 60),
        (1, 21, 419, 2, 20),
        (2, 21, 423, 3, 60),
        (3, 21, 422, 2, 20),
        (4, 21, 427, 3, 60),
        (5, 21, 426, 2, 20),
    ];
    let gift_data: Vec<Value> = drops
        .iter()
        .map(|&(gid, cat, typ, rarity, rate)| {
            json!({
                "gift_id": gid,
                "battle_gift_event_id": 2,
                "reward_category": cat,
                "reward_type": typ,
                "rarity": rarity,
                "cash_rate": 0,
                "customize_point_rate": 0,
                "avatar_point_rate": 0,
                "first_distribution_rate": rate
            })
        })
        .collect();

    json!([{
        "battle_gift_event_id": 2,
        "event_nm": "IDACS5 PC BATTLE GIFT",
        "start_dt": start_dt,
        "end_dt": end_dt,
        "mode_id": 1,
        "delivery_type": 1,
        "gift_data": gift_data
    }])
}

/// Builds `number_lottery_data` (License Plate Jackpot) ported from Artemis (`boot_controller.py`),
/// awarding Full-Tune Ticket Fragments (`reward_category = 34`) for matching plate numbers.
pub fn build_boot_number_lottery() -> Value {
    let entries: Vec<Value> = (0..10u32)
        .map(|i| {
            json!({
                "m_number_lottery_win_number_no": 10 + i,
                "m_number_lottery_schedule_no": 1,
                "win_number": i * 1111,
                "reward_category": 34,
                "reward_type": 1,
                "end_dt": 0
            })
        })
        .collect();
    Value::Array(entries)
}

/// Builds Season 5 `special_mode_data` for `Boot/GetConfigData` (parser at RVA `0x797cd9`:
/// `GetObjectField`, NOT an array). Valid `story_type` values from `DT_StoryTypeData`:
/// 2=MFG, 3=Bunta, 4=Toho, 5=Diva, 6=HotVersion, 7=Toho3.
pub fn build_boot_special_mode_data(story_type: u32, start_dt: u64, end_dt: u64) -> Value {
    // Match exact highest ChapterID per Story_0X from DT_Story_0X_Chapter.uexp
    let latest_vs = match story_type {
        2 => 10,
        3 => 22,
        4 => 28,
        5 => 38,
        6 => 43,
        7 => 48,
        _ => 48,
    };
    json!({
        "start_dt": start_dt,
        "end_dt": end_dt,
        "story_type": story_type,
        "latest_vs_type": latest_vs
    })
}

/// Builds Season 5 `avatar_gacha_data` for `Boot/getGachaData` (parser at RVA `0x641cf2..0x6420ea`
/// and `0x643b76`). Unlocks the Factory Avatar Shop / Avatar Gacha (`gacha_type` 0 = Standard,
/// 1 = Premium) using 100% verified non-dummy base-game Season 5 `DT_AvatarSystemItem_*` IDs
/// whose `T_AvatarIcon_*` textures exist in `GameProject-WindowsNoEditor.pak`:
/// - `9` = Face, `10` = Eye, `11` = Mouth, `12` = Hair, `13` = Glasses,
/// - `14` = FaceAccessory, `15` = Body, `18` = BG.
pub fn build_boot_gacha_data(start_dt: u64, end_dt: u64) -> Value {
    // 50 verified non-dummy Season 5 items per banner, rate = 2 each (sum = 100).
    let standard_pool: &[(u32, u32, u32)] = &[
        // (reward_category, reward_type, pickup_flag)
        // Featured Pickups (BG, Body, Hair, Glasses)
        (18, 10, 1), (18, 11, 1), (15, 10, 1), (15, 11, 1), (12, 20, 1),
        // Bodies (verified M0xxx: 2..60)
        (15, 2, 0), (15, 3, 0), (15, 4, 0), (15, 5, 0), (15, 6, 0),
        (15, 7, 0), (15, 8, 0), (15, 9, 0), (15, 12, 0), (15, 13, 0),
        // Hair (verified M0xxx: 2..60)
        (12, 2, 0), (12, 3, 0), (12, 4, 0), (12, 5, 0), (12, 10, 0),
        (12, 15, 0), (12, 25, 0), (12, 30, 0), (12, 35, 0), (12, 40, 0),
        // Backgrounds (verified U0xxx unisex: 2..60)
        (18, 2, 0), (18, 3, 0), (18, 4, 0), (18, 5, 0), (18, 6, 0),
        (18, 7, 0), (18, 8, 0), (18, 9, 0), (18, 12, 0), (18, 13, 0),
        // Glasses (verified M0xxx: 1..12, 25..30, 37, 39)
        (13, 1, 0), (13, 2, 0), (13, 3, 0), (13, 4, 0), (13, 5, 0),
        // Face Accessories (verified M0xxx: 1..12, 24..36)
        (14, 1, 0), (14, 2, 0), (14, 3, 0), (14, 4, 0), (14, 5, 0),
        // Eyes / Mouth / Face (verified M0xxx)
        (10, 2, 0), (10, 3, 0), (11, 2, 0), (11, 3, 0), (9, 2, 0),
    ];

    let premium_pool: &[(u32, u32, u32)] = &[
        // Featured Pickups (verified BG, Body, Hair, Glasses)
        (18, 50, 1), (18, 55, 1), (15, 50, 1), (15, 55, 1), (12, 55, 1),
        // Backgrounds (verified U0xxx: 14..60)
        (18, 14, 0), (18, 18, 0), (18, 22, 0), (18, 26, 0), (18, 30, 0),
        (18, 34, 0), (18, 38, 0), (18, 42, 0), (18, 46, 0), (18, 60, 0),
        // Bodies (verified M0xxx: 14..60 — excludes M1xxx/M2xxx collab placeholders)
        (15, 14, 0), (15, 18, 0), (15, 22, 0), (15, 26, 0), (15, 30, 0),
        (15, 34, 0), (15, 38, 0), (15, 42, 0), (15, 46, 0), (15, 60, 0),
        // Hair (verified M0xxx: 45..140)
        (12, 45, 0), (12, 50, 0), (12, 60, 0), (12, 70, 0), (12, 80, 0),
        (12, 90, 0), (12, 100, 0), (12, 110, 0), (12, 120, 0), (12, 130, 0),
        // Glasses (verified M0xxx only: 6..12, 25..30, 37, 39)
        (13, 6, 0), (13, 8, 0), (13, 10, 0), (13, 25, 0), (13, 28, 0),
        // Face Accessories (verified M0xxx only: 6..12, 24..36)
        (14, 6, 0), (14, 8, 0), (14, 10, 0), (14, 24, 0), (14, 28, 0),
        // Eyes / Mouth / Face (verified M0xxx only)
        (10, 10, 0), (10, 20, 0), (11, 8, 0), (11, 10, 0), (9, 10, 0),
    ];

    let build_rewards = |pool: &[(u32, u32, u32)], base_id: u32| -> Vec<Value> {
        pool.iter()
            .enumerate()
            .map(|(idx, &(cat, typ, pickup))| {
                json!({
                    "reward_id": base_id + idx as u32,
                    "reward_category": cat,
                    "reward_type": typ,
                    "rate": 2,
                    "pickup_flag": pickup
                })
            })
            .collect()
    };

    json!({
        "status_code": "0",
        "avatar_gacha_data": [
            {
                "avatar_gacha_id": 1,
                "avatar_gacha_nm": "IDACS5 STANDARD GACHA",
                "gacha_type": 0,
                "save_filename": "",
                "use_ticket_cnt": 1,
                "start_dt": start_dt,
                "end_dt": end_dt,
                "gacha_reward": build_rewards(standard_pool, 1)
            },
            {
                "avatar_gacha_id": 2,
                "avatar_gacha_nm": "IDACS5 PREMIUM GACHA",
                "gacha_type": 1,
                "save_filename": "",
                "use_ticket_cnt": 1,
                "start_dt": start_dt,
                "end_dt": end_dt,
                "gacha_reward": build_rewards(premium_pool, 101)
            }
        ]
    })
}

/// Builds an enriched `Boot/getTimereleaseData` response by reading the game's own
/// `TimeReleaseDefault/TimeReleaseData.bin` (preserving 100% of Season 5 cars, courses,
/// parts, menus, and music lists untouched), appending the post-launch Season 5 courses
/// (`84`/`86` Manazuru / `coute103` and `88`/`90` Usui Snow / `coute104`, day & night),
/// and appending all `Story_01..07` chapters from `DT_Story_0X_Chapter` so `Story_02..07`
/// appear in Single Story immediately.
pub fn build_boot_timerelease_data(fallback_upstream: Value) -> Value {
    let mut base = load_default_timerelease_json().unwrap_or(fallback_upstream);
    let Some(obj) = base.as_object_mut() else {
        return base;
    };
    obj.insert("status_code".into(), json!("0"));

    // Unlock post-launch Season 5 courses present in DT_CourseInfo (`row 21..22`)
    // but omitted from the default TimeReleaseData.bin (which stops at course_id 82):
    // - 84, 86: Manazuru (Coute103, Forward / Backward)
    // - 88, 90: Usui Snow (Coute104, Clockwise / Counter-Clockwise)
    let course_list = obj
        .entry("course_list".to_string())
        .or_insert_with(|| Value::Array(Vec::new()));
    if let Some(arr) = course_list.as_array_mut() {
        for course_id in [84u64, 86, 88, 90] {
            for course_day in [0u64, 1] {
                let exists = arr.iter().any(|item| {
                    item.get("course_id").and_then(Value::as_u64) == Some(course_id)
                        && item.get("course_day").and_then(Value::as_u64) == Some(course_day)
                });
                if !exists {
                    arr.push(json!({
                        "course_id": course_id,
                        "course_day": course_day
                    }));
                }
            }
        }
    }

    // Exact (StoryTypeID, ChapterID) table from DT_Story_01..07_Chapter.uexp
    let all_story_chapters: &[(u32, &[u32])] = &[
        (1, &[1, 2, 3, 4, 5, 6, 7, 8, 9, 19, 29, 30, 31, 32, 33, 34, 35]),
        (2, &[10, 11, 12, 13, 14]),
        (3, &[15, 16, 17, 18, 20, 21, 22, 44, 45, 49, 50, 51]),
        (4, &[23, 24, 25, 26, 27, 28]),
        (5, &[36, 37, 38]),
        (6, &[39, 40, 41, 42, 43]),
        (7, &[46, 47, 48]),
    ];

    let mut chapter_list = Vec::new();
    for &(story, chapters) in all_story_chapters {
        for &ch in chapters {
            chapter_list.push(json!({
                "timerelease_story": story,
                "timerelease_chapter": ch
            }));
        }
    }
    obj.insert("chapter_list".into(), Value::Array(chapter_list));
    base
}

fn load_default_timerelease_json() -> Option<Value> {
    let mut candidates = Vec::new();
    if let Ok(exe) = std::env::current_exe() {
        // .../GameProject/Binaries/Win64/GameProject-Win64-Shipping.exe
        // -> .../GameProject/Content/IND/TimeReleaseDefault/TimeReleaseData.bin
        if let Some(gp) = exe.parent().and_then(|p| p.parent()).and_then(|p| p.parent()) {
            candidates.push(gp.join("Content/IND/TimeReleaseDefault/TimeReleaseData.bin"));
        }
    }
    if let Ok(local) = std::env::var("LOCALAPPDATA") {
        candidates.push(
            PathBuf::from(local)
                .join("rea-initiald/wal/run/alls/initial-d-the-arcade-season-5/App/DAC/WindowsNoEditor/GameProject/Content/IND/TimeReleaseDefault/TimeReleaseData.bin"),
        );
    }
    for path in candidates {
        if let Ok(bytes) = fs::read(&path) {
            if let Some(start) = bytes.iter().position(|&b| b == b'{') {
                let slice = &bytes[start..];
                let end = slice
                    .iter()
                    .rposition(|&b| b == b'}')
                    .map(|i| i + 1)
                    .unwrap_or(slice.len());
                if let Ok(val) = serde_json::from_slice::<Value>(&slice[..end]) {
                    if val.is_object() {
                        return Some(val);
                    }
                }
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stamp_and_expansion_progress_persists_to_disk() {
        let p = std::env::temp_dir().join(format!("idac_events_test_{}.json", std::process::id()));
        let _ = fs::remove_file(&p);
        let store = EventStore::new(p.clone());
        let cfg = ServerConfig::default();

        let stamps = store.get_user_stamp_data(1000000001, &cfg);
        assert_eq!(stamps.as_array().unwrap().len(), 1);
        assert_eq!(stamps[0]["m_stamp_event_id"], 112);

        store.update_stamp_info(
            1000000001,
            &json!({ "m_stamp_event_id": 112, "stamp_masu": 4, "select_flag": 1 }),
        );
        let stamps2 = store.get_user_stamp_data(1000000001, &cfg);
        assert_eq!(stamps2[0]["stamp_masu"], 4);

        store.update_expansion_result(
            1000000001,
            &json!({ "content_id": 3, "map_id": 0, "position_id": 1, "clear_flag": 1, "general_flag": 7 }),
            1796000000,
        );
        let (nodes, contents) = store.get_user_expansion_data(1000000001, &cfg);
        assert_eq!(nodes[0]["clear_count"], 1);
        assert_eq!(contents[0]["general_flag"], 7);

        let _ = fs::remove_file(&p);
    }

    #[test]
    fn boot_gacha_data_has_valid_banners_and_rates() {
        let gacha = build_boot_gacha_data(1_577_836_800, 2_147_483_647);
        assert_eq!(gacha["status_code"], "0");
        let banners = gacha["avatar_gacha_data"].as_array().unwrap();
        assert_eq!(banners.len(), 2);
        assert_eq!(banners[0]["gacha_type"], 0);
        assert_eq!(banners[1]["gacha_type"], 1);
        for b in banners {
            let rewards = b["gacha_reward"].as_array().unwrap();
            assert_eq!(rewards.len(), 50);
            let total_rate: u64 = rewards.iter().map(|r| r["rate"].as_u64().unwrap()).sum();
            assert_eq!(total_rate, 100);
        }
    }

    #[test]
    fn boot_timerelease_unlocks_manazuru_and_usui_snow() {
        let tr = build_boot_timerelease_data(json!({ "course_list": [] }));
        let courses = tr["course_list"].as_array().unwrap();
        for cid in [84u64, 86, 88, 90] {
            for day in [0u64, 1] {
                assert!(
                    courses.iter().any(|c| c["course_id"] == cid && c["course_day"] == day),
                    "missing course_id={cid} course_day={day}"
                );
            }
        }
    }
}
