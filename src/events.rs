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

    json!([{
        "m_stamp_event_id": stamp_id,
        "stamp_event_nm": event_nm,
        "start_dt": start_dt,
        "end_dt": end_dt,
        "play_bonus": 1,
        "daily_bonus": 1,
        "weekly_bonus": 1,
        "add_bonus": [
            {
                "bonus_category": 1,
                "bonus_play_num": 1,
                "bonus_stamp_num": 1,
                "bonus_daily_flag": 0
            }
        ],
        "sheet_design": sheet_design,
        "sheet_stamp": sheet_stamp,
        "sheet_set": [
            {
                "sheet_no": 1,
                "loop_flag": 1,
                "stamp_sheet": [
                    {
                        "reward_setting_masu": 1,
                        "reward_category_a": 1,
                        "reward_type_a": 5000,
                        "reward_category_b": 0,
                        "reward_type_b": 0,
                        "reward_is_pickup": 0,
                        "reward_pickup_display_name": ""
                    },
                    {
                        "reward_setting_masu": 3,
                        "reward_category_a": 2,
                        "reward_type_a": 200,
                        "reward_category_b": 0,
                        "reward_type_b": 0,
                        "reward_is_pickup": 0,
                        "reward_pickup_display_name": ""
                    },
                    {
                        "reward_setting_masu": 5,
                        "reward_category_a": 3,
                        "reward_type_a": 200,
                        "reward_category_b": 0,
                        "reward_type_b": 0,
                        "reward_is_pickup": 1,
                        "reward_pickup_display_name": "COLLAB BONUS"
                    },
                    {
                        "reward_setting_masu": 10,
                        "reward_category_a": 1,
                        "reward_type_a": 20000,
                        "reward_category_b": 0,
                        "reward_type_b": 0,
                        "reward_is_pickup": 1,
                        "reward_pickup_display_name": "SHEET COMPLETE"
                    }
                ]
            }
        ],
        "weekday_bonus": 1,
        "weekend_bonus": 2,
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

/// Builds Season 5 `round_event` for `Boot/GetConfigData` (parser at RVA `0x77ada2`).
pub fn build_boot_round_event(start_dt: u64, end_dt: u64) -> Value {
    json!([{
        "round_event_id": 1,
        "round_event_nm": "IDACS5 PC ROUND 1",
        "start_dt": start_dt,
        "end_dt": end_dt,
        "round_start_rank": 1,
        "random_hidden_flag": 0,
        "save_filename": ""
    }])
}

/// Builds Season 5 `timetrial_event_data` for `Boot/GetConfigData` (parser at RVA `0x797eef`:
/// `GetObjectField`, NOT an array).
pub fn build_boot_timetrial_event(start_dt: u64, end_dt: u64) -> Value {
    json!({
        "timetrial_event_id": 1,
        "name": "IDACS5 PC TIME ATTACK EVENT",
        "start_dt": start_dt,
        "end_dt": end_dt,
        "course_id": 0,
        "point": []
    })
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
}
