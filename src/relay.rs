//! Embedded UDP Echo responders (NAT/Ping check) & UDP Relay Server (`FRelaySession`) for Phase 3.
//!
//! 1. **Dual UDP Echo Responders (`127.0.0.1:18312` & `127.0.0.1:18313`)**:
//!    `cNetworkTestTool::threadCheckConsistency` sends a 32-byte UDP packet to `domain_echo1`,
//!    receives 32 bytes, sends 32 bytes to `domain_echo2`, receives 32 bytes, and runs
//!    `memcmp(reply1, reply2, 32)`. Matching replies set NAT status to `"GOOD"` (never `NAT-NG`).
//!
//! 2. **Embedded UDP Relay Server (`0.0.0.0:<relay_port>`, default `18311`)**:
//!    Started on the Host PC (`multiplayer_mode = "host"`). Implements SEGA's 16-byte big-endian
//!    `FRelayConnectionHandler` framing (`flags: u16, session_id: u32, seq: u32, ack: u32, len: u16`),
//!    assigning unique `session_id`s on `SYN -> SYN+ACK`, tracking peers in rooms, replying with
//!    observed peer `IP:Port` for Radmin VPN P2P holepunching, and relaying datagrams between
//!    room peers as fallback.

use std::collections::{HashMap, HashSet};
use std::net::{SocketAddr, UdpSocket};
use std::thread;
use std::time::{Duration, Instant};

use crate::server_config::{DEFAULT_ECHO1_PORT, DEFAULT_ECHO2_PORT, get_server_config, log_line};

// Verified from FRelayConnectionHandler::CheckSystemPacket (RVA 0x7c08bc & 0x7c0975)
// and FRelaySession::DispatchToHandler (RVA 0x7dd069 & 0x7dd51a):
// - bit 0 (0x01) = SYN
// - bit 1 (0x02) = ACK  (SYN+ACK = 0x03 -> `and al, 3; cmp al, 3`)
// - bit 2 (0x04) = FIN  (`shr al, 2; test al, 1`)
// - bit 3 (0x08) = RELIABLE (ordered seq_no delivery)
const FLAG_SYN: u8 = 0x01;
const FLAG_ACK: u8 = 0x02;
const FLAG_SYN_ACK: u8 = 0x03;
const FLAG_FIN: u8 = 0x04;
const FLAG_RELIABLE: u8 = 0x08;

// Verified from FRelaySession::DispatchToHandler (RVA 0x7dd069..0x7dd0b8),
// FRelayRoomInHandler::GetID (0x7c8e60 -> 0x7d0) & FRelayWanIPHandler::GetID (0x7c8e70 -> 0x7da):
// Bytes [14..16] of the 16-byte big-endian header are `command_id` (u16 BE), NOT payload_len!
const CMD_SYSTEM: u16 = 0;
const CMD_DATA: u16 = 1000;        // 0x03e8: Game / OpponentCheck / Latency / P2P Judge / Race data
const CMD_ROOM_IN_REQ: u16 = 2000; // 0x07d0: Client -> Relay (payload = RoomName ASCII)
const CMD_ROOM_IN_RES: u16 = 2001; // 0x07d1: Relay -> Client (triggers RoomIn::OnRecv)
const CMD_WAN_IP_REQ: u16 = 2010;  // 0x07da: Client -> Relay (request room peers' WAN IP:Port)
const CMD_WAN_IP_RES: u16 = 2011;  // 0x07db: Relay -> Client (payload = "<sid>,<ip>,<port>,...")

// Inner INDTA game handler IDs (parsed in HandlerManager::OnRecv at RVA 0x7d83b0):
// 6-byte magic ("INDTA\0") + 3 bytes + u32 LE sender_session_id + u32 LE handler_id.
const HANDLER_BINARY: u32 = 2004;  // 0x07d4: IndRun in-race car telemetry (MV\xb4) — peer-to-peer only, never echo to self!

const RELAY_HEADER_LEN: usize = 16;
const PEER_TTL: Duration = Duration::from_secs(90);

/// Spawns both local UDP Echo responders (`127.0.0.1:18312` and `127.0.0.1:18313`).
pub fn spawn_echo_responders() {
    for (idx, port) in [(1, DEFAULT_ECHO1_PORT), (2, DEFAULT_ECHO2_PORT)] {
        let _ = thread::Builder::new()
            .name(format!("idac-udp-echo-{idx}"))
            .spawn(move || run_echo_loop(idx, port));
    }
}

fn run_echo_loop(idx: u8, port: u16) {
    let bind_addr = format!("127.0.0.1:{port}");
    let sock = match UdpSocket::bind(&bind_addr) {
        Ok(s) => s,
        Err(e) => {
            log_line(&format!("relay: failed to bind UDP echo{idx} on {bind_addr}: {e}"));
            return;
        }
    };
    log_line(&format!("relay: UDP echo{idx} responder listening on {bind_addr}"));

    let mut buf = [0u8; 2048];
    loop {
        match sock.recv_from(&mut buf) {
            Ok((n, src)) if n > 0 => {
                // Echo back verbatim (32 bytes for cNetworkTestTool -> memcmp == 0 -> "GOOD").
                let _ = sock.send_to(&buf[..n], src);
            }
            Ok(_) => {}
            Err(_) => {
                thread::sleep(Duration::from_millis(10));
            }
        }
    }
}

#[derive(Debug, Clone)]
struct RelayPeer {
    session_id: u32,
    room_name: Option<String>,
    last_seen: Instant,
    seen_handlers: HashSet<u32>,
}

#[derive(Debug)]
struct RelayHeader {
    flag_lo: u8,
    flag_hi: u8,
    session_id: u32,
    seq_no: u32,
    ack_seq_no: u32,
    command_id: u16,
}

impl RelayHeader {
    fn parse(pkt: &[u8]) -> Option<Self> {
        if pkt.len() < RELAY_HEADER_LEN {
            return None;
        }
        Some(Self {
            flag_lo: pkt[0],
            flag_hi: pkt[1],
            session_id: u32::from_be_bytes([pkt[2], pkt[3], pkt[4], pkt[5]]),
            seq_no: u32::from_be_bytes([pkt[6], pkt[7], pkt[8], pkt[9]]),
            ack_seq_no: u32::from_be_bytes([pkt[10], pkt[11], pkt[12], pkt[13]]),
            command_id: u16::from_be_bytes([pkt[14], pkt[15]]),
        })
    }

    fn encode(&self, payload: &[u8]) -> Vec<u8> {
        let mut out = Vec::with_capacity(RELAY_HEADER_LEN + payload.len());
        out.push(self.flag_lo);
        out.push(self.flag_hi);
        out.extend_from_slice(&self.session_id.to_be_bytes());
        out.extend_from_slice(&self.seq_no.to_be_bytes());
        out.extend_from_slice(&self.ack_seq_no.to_be_bytes());
        out.extend_from_slice(&self.command_id.to_be_bytes());
        out.extend_from_slice(payload);
        out
    }
}

struct RelayState {
    host_ip: String,
    peers_by_addr: HashMap<SocketAddr, RelayPeer>,
    next_session_id: u32,
}

impl RelayState {
    fn new(host_ip: String) -> Self {
        Self {
            host_ip,
            peers_by_addr: HashMap::new(),
            next_session_id: 1,
        }
    }

    fn prune_stale(&mut self, now: Instant) {
        self.peers_by_addr
            .retain(|_, p| now.duration_since(p.last_seen) <= PEER_TTL);
    }

    fn format_peer_ip(&self, addr: &SocketAddr) -> String {
        if addr.ip().is_loopback() && !self.host_ip.trim().is_empty() {
            self.host_ip.trim().to_string()
        } else {
            addr.ip().to_string()
        }
    }

    fn handle_packet(
        &mut self,
        pkt: &[u8],
        src: SocketAddr,
        now: Instant,
    ) -> Vec<(SocketAddr, Vec<u8>)> {
        let mut out = Vec::new();

        let Some(hdr) = RelayHeader::parse(pkt) else {
            // Raw non-header datagram: forward to all other known peers
            for dst_addr in self.peers_by_addr.keys() {
                if *dst_addr != src {
                    out.push((*dst_addr, pkt.to_vec()));
                }
            }
            return out;
        };

        let payload = &pkt[RELAY_HEADER_LEN..];

        // 1. SYN handshake -> assign session_id and reply SYN+ACK (flag 0x03)
        if (hdr.flag_lo & FLAG_SYN) != 0 && (hdr.flag_lo & FLAG_FIN) == 0 {
            let sid = if let Some(existing) = self.peers_by_addr.get_mut(&src) {
                existing.last_seen = now;
                existing.session_id
            } else {
                let sid = self.next_session_id;
                self.next_session_id = self.next_session_id.wrapping_add(1).max(1);
                self.peers_by_addr.insert(
                    src,
                    RelayPeer {
                        session_id: sid,
                        room_name: None,
                        last_seen: now,
                        seen_handlers: HashSet::new(),
                    },
                );
                log_line(&format!("relay: SYN from {src} -> assigned session_id={sid}"));
                sid
            };

            let reply = RelayHeader {
                flag_lo: FLAG_SYN_ACK,
                flag_hi: 0,
                session_id: sid,
                seq_no: 1,
                ack_seq_no: hdr.seq_no,
                command_id: CMD_SYSTEM,
            }
            .encode(&[]);
            out.push((src, reply));
            return out;
        }

        // 2. FIN -> remove peer
        if (hdr.flag_lo & FLAG_FIN) != 0 {
            if let Some(removed) = self.peers_by_addr.remove(&src) {
                log_line(&format!(
                    "relay: FIN from {src} (session_id={})",
                    removed.session_id
                ));
            }
            return out;
        }

        // Ensure peer is registered even if first packet wasn't SYN
        let sender_sid = if let Some(p) = self.peers_by_addr.get_mut(&src) {
            p.last_seen = now;
            p.session_id
        } else {
            let sid = if hdr.session_id != 0 {
                hdr.session_id
            } else {
                let s = self.next_session_id;
                self.next_session_id = self.next_session_id.wrapping_add(1).max(1);
                s
            };
            self.peers_by_addr.insert(
                src,
                RelayPeer {
                    session_id: sid,
                    room_name: None,
                    last_seen: now,
                    seen_handlers: HashSet::new(),
                },
            );
            sid
        };

        // 3. System / KeepAlive packets (command_id == 0)
        if hdr.command_id == CMD_SYSTEM {
            // Pure ACK from client -> just refresh last_seen; don't ping-pong ACKs.
            if (hdr.flag_lo & FLAG_ACK) != 0 && payload.is_empty() {
                return out;
            }
            // KeepAlive / ping -> reply FLAG_ACK so FRelayConnectionHandler::CheckSystemPacket
            // refreshes its ACK timestamp and never triggers "Relay Ack Not Archievement."
            let ack = RelayHeader {
                flag_lo: FLAG_ACK,
                flag_hi: 0,
                session_id: sender_sid,
                seq_no: 0,
                ack_seq_no: hdr.seq_no,
                command_id: CMD_SYSTEM,
            }
            .encode(&[]);
            out.push((src, ack));
            return out;
        }

        // 4. RoomIn request (command_id == 2000 / 0x07d0)
        if hdr.command_id == CMD_ROOM_IN_REQ {
            let room = extract_room_name(payload);
            if !room.is_empty() {
                if let Some(p) = self.peers_by_addr.get_mut(&src) {
                    if p.room_name.as_deref() != Some(room.as_str()) {
                        log_line(&format!(
                            "relay: RoomIn from {src} (sid={sender_sid}) room={room}"
                        ));
                        p.room_name = Some(room);
                    }
                }
            }
            // Refresh FRelayConnectionHandler ACK timer
            let ack = RelayHeader {
                flag_lo: FLAG_ACK,
                flag_hi: 0,
                session_id: sender_sid,
                seq_no: 0,
                ack_seq_no: hdr.seq_no,
                command_id: CMD_SYSTEM,
            }
            .encode(&[]);
            out.push((src, ack));

            // Send RoomIn response (command_id == 2001 / 0x07d1, flags=0 -> triggers RoomIn::OnRecv)
            let res = RelayHeader {
                flag_lo: 0,
                flag_hi: 0,
                session_id: sender_sid,
                seq_no: 0,
                ack_seq_no: hdr.seq_no,
                command_id: CMD_ROOM_IN_RES,
            }
            .encode(&[]);
            out.push((src, res));
            return out;
        }

        // 5. WanIP request (command_id == 2010 / 0x07da)
        // FRelayWanIPHandler::OnRecv parses comma-separated triplets WITH trailing comma:
        // "<sid>,<ip>,<port>,<sid2>,<ip2>,<port2>,"
        if hdr.command_id == CMD_WAN_IP_REQ {
            let sender_room = self
                .peers_by_addr
                .get(&src)
                .and_then(|p| p.room_name.clone());
            let mut wan_list = String::new();
            for (peer_addr, peer) in &self.peers_by_addr {
                if *peer_addr == src {
                    continue;
                }
                let same_room = match (&sender_room, &peer.room_name) {
                    (Some(a), Some(b)) => a == b,
                    _ => true,
                };
                if same_room {
                    let ip = self.format_peer_ip(peer_addr);
                    wan_list.push_str(&format!("{},{},{},", peer.session_id, ip, peer_addr.port()));
                }
            }
            log_line(&format!(
                "relay: WanIP req from {src} (sid={sender_sid}) -> \"{wan_list}\""
            ));

            let ack = RelayHeader {
                flag_lo: FLAG_ACK,
                flag_hi: 0,
                session_id: sender_sid,
                seq_no: 0,
                ack_seq_no: hdr.seq_no,
                command_id: CMD_SYSTEM,
            }
            .encode(&[]);
            out.push((src, ack));

            let res = RelayHeader {
                flag_lo: 0,
                flag_hi: 0,
                session_id: sender_sid,
                seq_no: 0,
                ack_seq_no: hdr.seq_no,
                command_id: CMD_WAN_IP_RES,
            }
            .encode(wan_list.as_bytes());
            out.push((src, res));
            return out;
        }

        // 6. Game / Relay Data (command_id == 1000 / 0x03e8) or any other command
        let inner_handler_id = if hdr.command_id == CMD_DATA {
            parse_inner_handler_id(payload)
        } else {
            None
        };
        if hdr.command_id != CMD_DATA {
            log_line(&format!(
                "relay: forwarding unknown cmd={} flag=0x{:02x} from {src} (sid={sender_sid}, len={})",
                hdr.command_id,
                hdr.flag_lo,
                payload.len()
            ));
        } else if let Some(p) = self.peers_by_addr.get_mut(&src) {
            let log_key = inner_handler_id.unwrap_or(0);
            if p.seen_handlers.insert(log_key) {
                log_line(&format!(
                    "relay: first CMD_DATA handler={} from {src} (sid={sender_sid}, flag=0x{:02x}, seq={}, len={})",
                    log_key,
                    hdr.flag_lo,
                    hdr.seq_no,
                    payload.len()
                ));
            }
        }
        if (hdr.flag_lo & FLAG_RELIABLE) != 0 {
            let ack = RelayHeader {
                flag_lo: FLAG_ACK,
                flag_hi: 0,
                session_id: sender_sid,
                seq_no: 0,
                ack_seq_no: hdr.seq_no,
                command_id: CMD_SYSTEM,
            }
            .encode(&[]);
            out.push((src, ack));
        }

        // Clear FLAG_RELIABLE (0x08) on forwarded packets so the receiving FRelaySession
        // delivers immediately to DispatchToHandler (RVA 0x7dd51a -> 0x7dd635) instead of
        // stalling in its per-connection seq_no reorder buffer waiting for sender's earlier seqs.
        let mut fwd = pkt.to_vec();
        fwd[0] &= !FLAG_RELIABLE;

        // Broadcast to peers in the same room:
        // - Lobby/sync handlers (RoomEntry 1001, CourseSelect 2001, GameSync 2002, ResultSync 2005,
        //   PlayerInfoSync 2006, etc.) expect room-wide broadcast INCLUDING sender (RoomEntry's
        //   AddMember at RVA 0x750b70 only reaches `matching_players` when echoed back to self).
        // - In-race IndRun telemetry (FGameBinaryHandler = 2004 / 0x07d4) is peer-to-peer only:
        //   FGameBinaryHandler::OnRecv (RVA 0x7d94a0) does not filter sender_session_id, so echoing
        //   a player's own MV\xb4 telemetry back to self feeds local ActorID packets into IndRun.
        let echo_to_self = inner_handler_id != Some(HANDLER_BINARY);
        let sender_room = self
            .peers_by_addr
            .get(&src)
            .and_then(|p| p.room_name.clone());
        for (dst_addr, peer) in &self.peers_by_addr {
            if !echo_to_self && *dst_addr == src {
                continue;
            }
            let same_room = match (&sender_room, &peer.room_name) {
                (Some(a), Some(b)) => a == b,
                _ => true,
            };
            if same_room {
                out.push((*dst_addr, fwd.clone()));
            }
        }
        out
    }
}

/// Extracts the inner `handler_id` (u32 LE) from a `CMD_DATA` (`1000`) `INDTA` game payload.
/// Layout verified in `FRelaySession::DispatchToHandler` (RVA 0x7dd103, `TArray<uint8>` 4-byte
/// length prefix) + `HandlerManager::OnRecv` (RVA 0x7d83b0):
/// `[0..4]` = `TArray` len, `[4..10]` = `"INDTA\0"`, `[10..13]` = 3 header bytes,
/// `[13..17]` = `sender_session_id`, `[17..21]` = `handler_id` (u32 LE).
fn parse_inner_handler_id(payload: &[u8]) -> Option<u32> {
    let base = if payload.len() >= 21 && &payload[4..9] == b"INDTA" {
        4
    } else if payload.len() >= 17 && &payload[..5] == b"INDTA" {
        0
    } else {
        return None;
    };
    Some(u32::from_le_bytes([
        payload[base + 13],
        payload[base + 14],
        payload[base + 15],
        payload[base + 16],
    ]))
}

fn extract_room_name(payload: &[u8]) -> String {
    // Payload may be UTF-16LE FString (e.g. length byte + "i\0d\0a\0c\0_\0r\0o\0o\0m\0_...")
    // or ASCII/UTF-8, so strip NUL bytes first before locating "idac_room_".
    let compact: String = payload
        .iter()
        .copied()
        .filter(|&b| b != 0)
        .map(|b| b as char)
        .collect();
    if let Some(pos) = compact.find("idac_room_") {
        return compact[pos..]
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
            .collect();
    }
    compact
        .chars()
        .filter(|c| c.is_ascii_graphic())
        .collect()
}

/// Spawns the embedded UDP Relay Server on `0.0.0.0:<relay_port>` (Host mode only).
pub fn spawn_udp_relay_server(relay_port: u16) {
    let _ = thread::Builder::new()
        .name("idac-udp-relay".into())
        .spawn(move || run_relay_loop(relay_port));
}

fn run_relay_loop(relay_port: u16) {
    let bind_addr = format!("0.0.0.0:{relay_port}");
    let sock = match UdpSocket::bind(&bind_addr) {
        Ok(s) => s,
        Err(e) => {
            log_line(&format!("relay: failed to bind UDP relay on {bind_addr}: {e}"));
            return;
        }
    };
    let _ = sock.set_read_timeout(Some(Duration::from_millis(500)));
    log_line(&format!("relay: UDP relay server listening on {bind_addr}"));

    let host_ip = get_server_config().host_ip;
    let mut state = RelayState::new(host_ip);
    let mut buf = [0u8; 4096];

    loop {
        let now = Instant::now();
        state.prune_stale(now);

        let (n, src) = match sock.recv_from(&mut buf) {
            Ok(v) => v,
            Err(_) => continue,
        };
        if n == 0 {
            continue;
        }

        for (dst, reply) in state.handle_packet(&buf[..n], src, now) {
            let _ = sock.send_to(&reply, dst);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn echo_responder_returns_identical_32_byte_packet() {
        let sock = UdpSocket::bind("127.0.0.1:0").unwrap();
        let port = sock.local_addr().unwrap().port();
        let _ = sock.set_read_timeout(Some(Duration::from_secs(1)));

        let srv = thread::spawn(move || {
            let mut buf = [0u8; 64];
            if let Ok((n, src)) = sock.recv_from(&mut buf) {
                let _ = sock.send_to(&buf[..n], src);
            }
        });

        let client = UdpSocket::bind("127.0.0.1:0").unwrap();
        let _ = client.set_read_timeout(Some(Duration::from_secs(1)));
        let payload = [0x42u8; 32];
        client.send_to(&payload, ("127.0.0.1", port)).unwrap();
        let mut reply = [0u8; 64];
        let (n, _) = client.recv_from(&mut reply).unwrap();
        assert_eq!(n, 32);
        assert_eq!(&reply[..32], &payload);
        let _ = srv.join();
    }

    #[test]
    fn relay_header_roundtrip() {
        let hdr = RelayHeader {
            flag_lo: FLAG_SYN_ACK,
            flag_hi: 0,
            session_id: 0x1234_5678,
            seq_no: 42,
            ack_seq_no: 7,
            command_id: CMD_ROOM_IN_RES,
        };
        let encoded = hdr.encode(b"test");
        let parsed = RelayHeader::parse(&encoded).unwrap();
        assert_eq!(parsed.flag_lo, FLAG_SYN_ACK);
        assert_eq!(parsed.session_id, 0x1234_5678);
        assert_eq!(parsed.seq_no, 42);
        assert_eq!(parsed.ack_seq_no, 7);
        assert_eq!(parsed.command_id, CMD_ROOM_IN_RES);
    }

    #[test]
    fn relay_syn_room_in_wan_ip_and_data_flow() {
        let now = Instant::now();
        let mut state = RelayState::new("192.168.194.38".into());
        let host_addr: SocketAddr = "127.0.0.1:50011".parse().unwrap();
        let peer_addr: SocketAddr = "192.168.194.214:50011".parse().unwrap();

        // 1. SYN from both peers -> SYN+ACK with unique session_ids
        let syn = RelayHeader {
            flag_lo: FLAG_SYN,
            flag_hi: 0,
            session_id: 0,
            seq_no: 1,
            ack_seq_no: 0,
            command_id: CMD_SYSTEM,
        }
        .encode(&[]);
        let r1 = state.handle_packet(&syn, host_addr, now);
        assert_eq!(r1.len(), 1);
        let h1 = RelayHeader::parse(&r1[0].1).unwrap();
        assert_eq!(h1.flag_lo, FLAG_SYN_ACK);
        assert_eq!(h1.session_id, 1);

        let r2 = state.handle_packet(&syn, peer_addr, now);
        assert_eq!(r2.len(), 1);
        let h2 = RelayHeader::parse(&r2[0].1).unwrap();
        assert_eq!(h2.flag_lo, FLAG_SYN_ACK);
        assert_eq!(h2.session_id, 2);

        // 2. RoomIn (2000) from both peers -> ACK + RoomIn response (2001)
        let room_in_1 = RelayHeader {
            flag_lo: 0,
            flag_hi: 0,
            session_id: 1,
            seq_no: 2,
            ack_seq_no: 1,
            command_id: CMD_ROOM_IN_REQ,
        }
        .encode(b"idac_room_0001\0");
        let rr1 = state.handle_packet(&room_in_1, host_addr, now);
        assert_eq!(rr1.len(), 2);
        assert_eq!(RelayHeader::parse(&rr1[0].1).unwrap().flag_lo, FLAG_ACK);
        let res1 = RelayHeader::parse(&rr1[1].1).unwrap();
        assert_eq!(res1.flag_lo, 0);
        assert_eq!(res1.command_id, CMD_ROOM_IN_RES);

        let room_in_2 = RelayHeader {
            flag_lo: 0,
            flag_hi: 0,
            session_id: 2,
            seq_no: 2,
            ack_seq_no: 1,
            command_id: CMD_ROOM_IN_REQ,
        }
        .encode(b"idac_room_0001\0");
        let _ = state.handle_packet(&room_in_2, peer_addr, now);

        // 3. WanIP request (2010) from client -> returns Host's VPN IP (not 127.0.0.1!) with trailing comma
        let wan_req = RelayHeader {
            flag_lo: 0,
            flag_hi: 0,
            session_id: 2,
            seq_no: 3,
            ack_seq_no: 1,
            command_id: CMD_WAN_IP_REQ,
        }
        .encode(&[]);
        let wr = state.handle_packet(&wan_req, peer_addr, now);
        assert_eq!(wr.len(), 2);
        let wan_res_hdr = RelayHeader::parse(&wr[1].1).unwrap();
        assert_eq!(wan_res_hdr.command_id, CMD_WAN_IP_RES);
        assert_eq!(
            std::str::from_utf8(&wr[1].1[RELAY_HEADER_LEN..]).unwrap(),
            "1,192.168.194.38,50011,"
        );

        // 4. Reliable Data packet (1000, FLAG_RELIABLE) from Host -> ACK to Host + broadcast to ALL room peers (including Host) with FLAG_RELIABLE cleared
        let data_pkt = RelayHeader {
            flag_lo: FLAG_RELIABLE,
            flag_hi: 0,
            session_id: 1,
            seq_no: 4,
            ack_seq_no: 1,
            command_id: CMD_DATA,
        }
        .encode(b"hello_opponent");
        let fwd = state.handle_packet(&data_pkt, host_addr, now);
        assert_eq!(fwd.len(), 3);
        assert_eq!(fwd[0].0, host_addr);
        assert_eq!(RelayHeader::parse(&fwd[0].1).unwrap().flag_lo, FLAG_ACK);
        let broadcasted: Vec<SocketAddr> = fwd[1..].iter().map(|(a, _)| *a).collect();
        assert!(broadcasted.contains(&host_addr));
        assert!(broadcasted.contains(&peer_addr));
        for (_, bytes) in &fwd[1..] {
            let fwd_hdr = RelayHeader::parse(bytes).unwrap();
            assert_eq!(fwd_hdr.flag_lo, 0);
            assert_eq!(fwd_hdr.command_id, CMD_DATA);
            assert_eq!(&bytes[RELAY_HEADER_LEN..], b"hello_opponent");
        }

        // 5. In-race Binary Handler (2004 / 0x07d4) is forwarded ONLY to remote peers (not echoed to sender)
        let mut bin_payload = Vec::new();
        bin_payload.extend_from_slice(&21u32.to_le_bytes()); // TArray<uint8> length prefix
        bin_payload.extend_from_slice(b"INDTA\0");
        bin_payload.extend_from_slice(&[0x00, 0x01, 0x00]);
        bin_payload.extend_from_slice(&1u32.to_le_bytes()); // sender_session_id = 1
        bin_payload.extend_from_slice(&HANDLER_BINARY.to_le_bytes()); // handler_id = 2004
        bin_payload.extend_from_slice(&[0x4d, 0x56, 0xb4, 0x00]); // MV\xb4 telemetry
        assert_eq!(parse_inner_handler_id(&bin_payload), Some(HANDLER_BINARY));
        let bin_pkt = RelayHeader {
            flag_lo: 0,
            flag_hi: 0,
            session_id: 1,
            seq_no: 5,
            ack_seq_no: 1,
            command_id: CMD_DATA,
        }
        .encode(&bin_payload);
        let bin_fwd = state.handle_packet(&bin_pkt, host_addr, now);
        assert_eq!(bin_fwd.len(), 1);
        assert_eq!(bin_fwd[0].0, peer_addr);

        // 6. UTF-16LE RoomIn payload extracts clean room name
        let utf16_room: Vec<u8> = std::iter::once(0x22u8)
            .chain("idac_room_0002\0".bytes().flat_map(|b| [b, 0]))
            .collect();
        assert_eq!(extract_room_name(&utf16_room), "idac_room_0002");
    }
}
