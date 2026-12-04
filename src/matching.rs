//! Embedded Online PvP Matchmaking Server (`initiald-matching/regist` & `status`) for Phase 3.
//!
//! Runs inside `dxgi.dll` on the Host PC (`multiplayer_mode = "host"`), pairing 2–4 players
//! over Radmin VPN / ZeroTier / LAN without any external cloud server.
//!
//! Protocol verified from `GameProject-Win64-Shipping.exe` (`FMatchingInterfaceWan::Impl`):
//! - `POST /310/initiald-matching/regist`
//!   Request JSON: `{ matching_zone, matching_pattern, matching_filter, matching_group, ... }`
//!   Response JSON: `{ "status_code": "0" }`
//! - `POST /310/initiald-matching/status`
//!   Request JSON: `{ cancel_flag: 0|1, ... }`
//!   Response JSON: `{ "status_code": "0", "host": "<relay_ip>", "port": 18311, "room_name": "<room>", "state": 0|1|2 }`
//!   where `state`: `0 = MatchingOK`, `1 = NotReady`, `2 = CancelOK`.

use std::collections::HashMap;
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use crate::server_config::log_line;

pub const STATE_MATCHING_OK: i32 = 0;
pub const STATE_NOT_READY: i32 = 1;
pub const STATE_CANCEL_OK: i32 = 2;

/// Entries older than this without a `/status` poll are expired automatically.
const ENTRY_TTL: Duration = Duration::from_secs(60);
/// Completed rooms are retained briefly so all matched peers can receive `MatchingOK`.
const ROOM_TTL: Duration = Duration::from_secs(120);

#[derive(Debug, Clone)]
struct QueueEntry {
    user_id: u64,
    group_key: String,
    last_seen: Instant,
}

#[derive(Debug, Clone)]
struct MatchedRoom {
    room_name: String,
    members: Vec<u64>,
    created_at: Instant,
}

#[derive(Debug)]
pub struct MatchingHub {
    relay_host: String,
    relay_port: u16,
    default_players: usize,
    next_room_seq: u64,
    queue: Vec<QueueEntry>,
    /// `user_id -> MatchedRoom` for players who have already been paired.
    assigned: HashMap<u64, MatchedRoom>,
}

impl MatchingHub {
    pub fn new(relay_host: String, relay_port: u16, default_players: usize) -> Self {
        Self {
            relay_host,
            relay_port,
            default_players: default_players.clamp(2, 4),
            next_room_seq: 1,
            queue: Vec::new(),
            assigned: HashMap::new(),
        }
    }

    /// Resolves the advertised relay host IP: uses explicit `host_ip` if configured,
    /// otherwise falls back to the caller's connected server IP or local IPv4.
    fn effective_relay_host(&self, fallback_ip: Option<&str>) -> String {
        if !self.relay_host.is_empty() {
            return self.relay_host.clone();
        }
        if let Some(ip) = fallback_ip {
            if !ip.is_empty() && ip != "127.0.0.1" {
                return ip.to_owned();
            }
        }
        detect_local_lan_ip().unwrap_or_else(|| "127.0.0.1".to_owned())
    }

    fn prune_stale(&mut self, now: Instant) {
        self.queue
            .retain(|e| now.duration_since(e.last_seen) <= ENTRY_TTL);
        self.assigned
            .retain(|_, r| now.duration_since(r.created_at) <= ROOM_TTL);
    }

    /// Handles `POST /310/initiald-matching/regist` or `POST /310/initiald-matching/status`.
    pub fn handle_endpoint(
        &mut self,
        endpoint: &str,
        user_id: u64,
        req: &Value,
        advertised_host: Option<&str>,
    ) -> Value {
        let now = Instant::now();
        self.prune_stale(now);

        match endpoint {
            "regist" => self.handle_regist(user_id, req, now),
            "status" => self.handle_status(user_id, req, advertised_host, now),
            _ => json!({ "status_code": "0" }),
        }
    }

    fn handle_regist(&mut self, user_id: u64, req: &Value, now: Instant) -> Value {
        // Remove any previous room assignment or stale queue entry for this user.
        self.assigned.remove(&user_id);
        self.queue.retain(|e| e.user_id != user_id);

        let zone = req.get("matching_zone").and_then(Value::as_i64).unwrap_or(0);
        let pattern = req
            .get("matching_pattern")
            .and_then(Value::as_i64)
            .unwrap_or(0);
        let group = req
            .get("matching_group")
            .and_then(Value::as_i64)
            .unwrap_or(0);

        let group_key = format!("z{zone}_p{pattern}_g{group}");

        self.queue.push(QueueEntry {
            user_id,
            group_key: group_key.clone(),
            last_seen: now,
        });

        log_line(&format!(
            "matching: regist user={user_id} key={group_key} queue_len={}",
            self.queue.len()
        ));

        self.try_form_rooms(now);
        json!({ "status_code": "0" })
    }

    fn handle_status(
        &mut self,
        user_id: u64,
        req: &Value,
        advertised_host: Option<&str>,
        now: Instant,
    ) -> Value {
        let cancel_flag = req
            .get("cancel_flag")
            .and_then(|v| v.as_i64().or_else(|| v.as_bool().map(i64::from)))
            .unwrap_or(0);

        if cancel_flag != 0 {
            self.queue.retain(|e| e.user_id != user_id);
            self.assigned.remove(&user_id);
            log_line(&format!("matching: cancel user={user_id}"));
            return json!({
                "status_code": "0",
                "host": "",
                "port": 0,
                "room_name": "",
                "state": STATE_CANCEL_OK,
            });
        }

        // Refresh heartbeat if still queued
        if let Some(entry) = self.queue.iter_mut().find(|e| e.user_id == user_id) {
            entry.last_seen = now;
        }

        self.try_form_rooms(now);

        if let Some(room) = self.assigned.get(&user_id) {
            let host = self.effective_relay_host(advertised_host);
            log_line(&format!(
                "matching: status user={user_id} -> MatchingOK room={} relay={}:{} members={:?}",
                room.room_name, host, self.relay_port, room.members
            ));
            return json!({
                "status_code": "0",
                "host": host,
                "port": self.relay_port,
                "room_name": room.room_name,
                "state": STATE_MATCHING_OK,
            });
        }

        json!({
            "status_code": "0",
            "host": "",
            "port": 0,
            "room_name": "",
            "state": STATE_NOT_READY,
        })
    }

    fn try_form_rooms(&mut self, now: Instant) {
        // First try exact group_key matching; if players picked slightly different filters on the
        // same Radmin VPN, fall back to pairing any queued players once needed_players are ready.
        let mut by_key: HashMap<String, Vec<u64>> = HashMap::new();
        for e in &self.queue {
            by_key.entry(e.group_key.clone()).or_default().push(e.user_id);
        }

        let mut matched_groups: Vec<Vec<u64>> = Vec::new();
        for (_, users) in by_key {
            let needed = self.default_players;
            if users.len() >= needed {
                matched_groups.push(users.into_iter().take(needed).collect());
            }
        }

        // Permissive Radmin fallback: if nobody matched by exact key, pair any waiting players.
        if matched_groups.is_empty() && self.queue.len() >= self.default_players {
            let users: Vec<u64> = self
                .queue
                .iter()
                .take(self.default_players)
                .map(|e| e.user_id)
                .collect();
            matched_groups.push(users);
        }

        for members in matched_groups {
            let room_name = format!("idac_room_{:04}", self.next_room_seq);
            self.next_room_seq += 1;
            let room = MatchedRoom {
                room_name: room_name.clone(),
                members: members.clone(),
                created_at: now,
            };
            self.queue.retain(|e| !members.contains(&e.user_id));
            for uid in &members {
                self.assigned.insert(*uid, room.clone());
            }
            log_line(&format!(
                "matching: formed room {room_name} for users {members:?}"
            ));
        }
    }
}

/// Best-effort detection of this PC's non-loopback IPv4 (prefers Radmin VPN `26.x.x.x` or LAN).
pub fn detect_local_lan_ip() -> Option<String> {
    // UDP connect trick doesn't send packets; asks OS routing table for preferred outbound IPv4.
    let sock = std::net::UdpSocket::bind("0.0.0.0:0").ok()?;
    // Try Radmin VPN subnet first (26.0.0.1), then general route (8.8.8.8)
    for probe in ["26.0.0.1:80", "192.168.1.1:80", "8.8.8.8:80"] {
        if sock.connect(probe).is_ok() {
            if let Ok(local) = sock.local_addr() {
                let ip = local.ip().to_string();
                if ip != "0.0.0.0" && ip != "127.0.0.1" {
                    return Some(ip);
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
    fn pairs_two_players_and_returns_relay_info() {
        let mut hub = MatchingHub::new("26.10.20.30".into(), 18311, 2);

        let r1 = hub.handle_endpoint(
            "regist",
            1001,
            &json!({ "matching_zone": 1, "matching_pattern": 1, "matching_group": 0 }),
            None,
        );
        assert_eq!(r1["status_code"], "0");

        // Player 1 alone -> NotReady (state = 1)
        let s1 = hub.handle_endpoint("status", 1001, &json!({ "cancel_flag": 0 }), None);
        assert_eq!(s1["state"], STATE_NOT_READY);

        // Player 2 joins -> room formed!
        let r2 = hub.handle_endpoint(
            "regist",
            1002,
            &json!({ "matching_zone": 1, "matching_pattern": 1, "matching_group": 0 }),
            None,
        );
        assert_eq!(r2["status_code"], "0");

        let s1_ok = hub.handle_endpoint("status", 1001, &json!({ "cancel_flag": 0 }), None);
        let s2_ok = hub.handle_endpoint("status", 1002, &json!({ "cancel_flag": 0 }), None);
        assert_eq!(s1_ok["state"], STATE_MATCHING_OK);
        assert_eq!(s2_ok["state"], STATE_MATCHING_OK);
        assert_eq!(s1_ok["host"], "26.10.20.30");
        assert_eq!(s1_ok["port"], 18311);
        assert_eq!(s1_ok["room_name"], s2_ok["room_name"]);
        assert!(s1_ok["room_name"].as_str().unwrap().starts_with("idac_room_"));
    }

    #[test]
    fn cancel_removes_player_from_queue() {
        let mut hub = MatchingHub::new("26.10.20.30".into(), 18311, 2);
        hub.handle_endpoint("regist", 2001, &json!({}), None);
        let c = hub.handle_endpoint("status", 2001, &json!({ "cancel_flag": 1 }), None);
        assert_eq!(c["state"], STATE_CANCEL_OK);

        // Player 2 joins after player 1 cancelled -> should still be NotReady
        hub.handle_endpoint("regist", 2002, &json!({}), None);
        let s2 = hub.handle_endpoint("status", 2002, &json!({ "cancel_flag": 0 }), None);
        assert_eq!(s2["state"], STATE_NOT_READY);
    }
}
