//! Persistent offline Teams store (`Y:\idac\teams.json`) and `Team/*` endpoint handlers.

use std::fs;
use std::path::{Path, PathBuf};

use serde_json::{Value, json};

#[derive(Debug, Clone)]
pub struct TeamStore {
    path: PathBuf,
}

impl TeamStore {
    pub fn new(path: PathBuf) -> Self {
        Self { path }
    }

    pub fn default_path() -> PathBuf {
        let y_path = PathBuf::from(r"Y:\idac");
        if y_path.exists() {
            return y_path.join("teams.json");
        }
        if let Ok(local) = std::env::var("LOCALAPPDATA") {
            let save_dir = PathBuf::from(local).join(r"rea-initiald\saves\ta5\idac");
            if save_dir.exists() {
                return save_dir.join("teams.json");
            }
        }
        PathBuf::from("teams.json")
    }

    fn load_doc(&self) -> Value {
        fs::read_to_string(&self.path)
            .ok()
            .and_then(|s| serde_json::from_str::<Value>(&s).ok())
            .filter(|v| v.is_object())
            .unwrap_or_else(|| json!({ "next_id": 1001, "teams": {} }))
    }

    fn save_doc(&self, doc: &Value) {
        if let Some(parent) = self.path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        if let Ok(text) = serde_json::to_string_pretty(doc) {
            let _ = fs::write(&self.path, text);
        }
    }

    /// Finds the team owned by or containing `user_id`.
    pub fn find_user_team(&self, user_id: u64) -> Option<Value> {
        let doc = self.load_doc();
        let teams = doc.get("teams")?.as_object()?;
        for team in teams.values() {
            if let Some(members) = team.get("members").and_then(|m| m.as_array()) {
                if members
                    .iter()
                    .any(|m| m.get("user_id").and_then(|u| u.as_u64()) == Some(user_id))
                {
                    return Some(team.clone());
                }
            }
        }
        None
    }

    pub fn build_team_info_json(&self, team: &Value, store_name: &str) -> Value {
        let members = team
            .get("members")
            .and_then(|m| m.as_array())
            .cloned()
            .unwrap_or_default();
        let info_list: Vec<Value> = members
            .iter()
            .map(|m| {
                json!({
                    "username": m.get("username").and_then(|v| v.as_str()).unwrap_or("PLAYER"),
                    "action_id": 2
                })
            })
            .collect();
        json!({
            "team_id": team.get("team_id").and_then(|v| v.as_u64()).unwrap_or(1001),
            "team_name": team.get("team_name").and_then(|v| v.as_str()).unwrap_or("REIMAGINED"),
            "role": 1,
            "league_rank_id": team.get("league_rank_id").and_then(|v| v.as_u64()).unwrap_or(1),
            "team_sticker_id": team.get("sticker_id").and_then(|v| v.as_u64()).unwrap_or(1),
            "daily_bonus": 1,
            "weekly_bonus": 1,
            "order": 1,
            "country": team.get("country").and_then(|v| v.as_u64()).unwrap_or(19),
            "store_name": store_name,
            "team_info_list": info_list,
        })
    }

    pub fn handle_endpoint(
        &self,
        endpoint: &str,
        user_id: u64,
        username: &str,
        country: u64,
        store_name: &str,
        body: &Value,
    ) -> Option<Value> {
        let league_obj = |pts: u64| {
            json!({
                "league_rank_id": 1,
                "rank": 1,
                "team_point": pts,
                "point": pts,
                "top_list": []
            })
        };

        Some(match endpoint {
            "createteam" => {
                let mut doc = self.load_doc();
                let next_id = doc.get("next_id").and_then(|v| v.as_u64()).unwrap_or(1001);
                let team_name = body
                    .get("team_name")
                    .and_then(|v| v.as_str())
                    .unwrap_or("REIMAGINED")
                    .to_owned();
                let auto_invite = body
                    .get("auto_invite_flag")
                    .and_then(|v| v.as_u64())
                    .unwrap_or(0);
                let password = body
                    .get("password")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_owned();

                let team = json!({
                    "team_id": next_id,
                    "team_name": team_name,
                    "sticker_id": 1,
                    "league_rank_id": 1,
                    "team_point": 100,
                    "country": country,
                    "password": password,
                    "auto_invite_flag": auto_invite,
                    "members": [{ "user_id": user_id, "username": username, "role": 1, "point": 100 }]
                });

                doc["next_id"] = json!(next_id + 1);
                if let Some(map) = doc.get_mut("teams").and_then(|t| t.as_object_mut()) {
                    map.insert(next_id.to_string(), team.clone());
                }
                self.save_doc(&doc);

                json!({
                    "status_code": "0",
                    "team_info": self.build_team_info_json(&team, store_name),
                    "league_info": league_obj(100),
                    "auto_invite_flag": auto_invite
                })
            }
            "leftteam" => {
                let mut doc = self.load_doc();
                if let Some(map) = doc.get_mut("teams").and_then(|t| t.as_object_mut()) {
                    let mut empty_keys = Vec::new();
                    for (k, team) in map.iter_mut() {
                        if let Some(members) = team.get_mut("members").and_then(|m| m.as_array_mut())
                        {
                            members.retain(|m| {
                                m.get("user_id").and_then(|u| u.as_u64()) != Some(user_id)
                            });
                            if members.is_empty() {
                                empty_keys.push(k.clone());
                            }
                        }
                    }
                    for k in empty_keys {
                        map.remove(&k);
                    }
                }
                self.save_doc(&doc);
                json!({ "status_code": "0", "left_status": 1 })
            }
            "updatestickerdata" => {
                let sticker_id = body
                    .get("sticker_id")
                    .and_then(|v| v.as_u64())
                    .unwrap_or(1);
                let mut doc = self.load_doc();
                if let Some(map) = doc.get_mut("teams").and_then(|t| t.as_object_mut()) {
                    for team in map.values_mut() {
                        let is_member = team
                            .get("members")
                            .and_then(|m| m.as_array())
                            .is_some_and(|arr| {
                                arr.iter().any(|m| {
                                    m.get("user_id").and_then(|u| u.as_u64()) == Some(user_id)
                                })
                            });
                        if is_member {
                            team["sticker_id"] = json!(sticker_id);
                        }
                    }
                }
                self.save_doc(&doc);
                json!({ "status_code": "0", "control_result": 1, "sticker_id": sticker_id })
            }
            "getteammanagedata" => {
                let team = self.find_user_team(user_id);
                let (members, password, auto_invite) = match team {
                    Some(t) => (
                        t.get("members").cloned().unwrap_or_else(|| json!([])),
                        t.get("password")
                            .and_then(|v| v.as_str())
                            .unwrap_or("")
                            .to_owned(),
                        t.get("auto_invite_flag")
                            .and_then(|v| v.as_u64())
                            .unwrap_or(0),
                    ),
                    None => (json!([]), String::new(), 0),
                };
                json!({
                    "status_code": "0",
                    "member_data": members,
                    "password": password,
                    "auto_invite_flag": auto_invite
                })
            }
            "getteaminfodata" => {
                let members = self
                    .find_user_team(user_id)
                    .and_then(|t| t.get("members").cloned())
                    .unwrap_or_else(|| json!([]));
                json!({
                    "status_code": "0",
                    "member_data": members,
                    "past_league_data": []
                })
            }
            "getteamhomedata" => json!({ "status_code": "0", "team_member_cars": [] }),
            "getstickerstock" => {
                // Unlock all standard team stickers offline
                json!({ "status_code": "0", "sticker_stock": "1".repeat(256) })
            }
            "changepassword" => {
                let pw = body.get("password").and_then(|v| v.as_str()).unwrap_or("");
                json!({ "status_code": "0", "control_result": 1, "password": pw })
            }
            "updateteamoption" => {
                let flag = body
                    .get("auto_invite_flag")
                    .and_then(|v| v.as_u64())
                    .unwrap_or(0);
                json!({ "status_code": "0", "control_result": 1, "auto_invite_flag": flag })
            }
            "prejointeam" => json!({ "status_code": "0", "join_status": 1 }),
            "jointeam" => json!({
                "status_code": "0",
                "join_status": 1,
                "league_info": league_obj(0),
                "team_member_cars": []
            }),
            "kickmember" => json!({ "status_code": "0", "control_result": 1, "team_point": 0 }),
            "changeleader" => json!({ "status_code": "0", "control_result": 1 }),
            "getrecommendteam" => {
                json!({ "status_code": "0", "join_status": 0, "recommend_team_list": [] })
            }
            _ => return None,
        })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn create_update_and_leave_team_persists_to_disk() {
        let uniq = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let p = std::env::temp_dir().join(format!("idac_teams_{uniq}.json"));
        let store = TeamStore::new(p.clone());

        let created = store
            .handle_endpoint(
                "createteam",
                1000000001,
                "REN",
                19,
                "PC",
                &json!({ "team_name": "AKINA STARS", "auto_invite_flag": 1 }),
            )
            .unwrap();
        assert_eq!(created["team_info"]["team_id"], 1001);
        assert_eq!(created["team_info"]["team_name"], "AKINA STARS");

        // Reload from disk and verify persistence
        let found = store.find_user_team(1000000001).expect("team should persist");
        assert_eq!(found["team_name"], "AKINA STARS");

        store
            .handle_endpoint(
                "updatestickerdata",
                1000000001,
                "REN",
                19,
                "PC",
                &json!({ "sticker_id": 7 }),
            )
            .unwrap();
        assert_eq!(store.find_user_team(1000000001).unwrap()["sticker_id"], 7);

        store
            .handle_endpoint("leftteam", 1000000001, "REN", 19, "PC", &json!({}))
            .unwrap();
        assert!(store.find_user_team(1000000001).is_none());

        let _ = fs::remove_file(p);
    }
}
