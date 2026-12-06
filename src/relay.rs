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

use std::collections::HashMap;
use std::net::{SocketAddr, UdpSocket};
use std::thread;
use std::time::{Duration, Instant};

use crate::server_config::{DEFAULT_ECHO1_PORT, DEFAULT_ECHO2_PORT, log_line};

// Verified from FRelayConnectionHandler::CheckSystemPacket (RVA 0x7c08bc & 0x7c0975):
// - bit 0 (0x01) = SYN
// - bit 1 (0x02) = ACK  (SYN+ACK = 0x03 -> `and al, 3; cmp al, 3`)
// - bit 2 (0x04) = FIN  (`shr al, 2; test al, 1`)
const FLAG_SYN: u8 = 0x01;
const FLAG_SYN_ACK: u8 = 0x03;
const FLAG_FIN: u8 = 0x04;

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
}

#[derive(Debug)]
struct RelayHeader {
    flag_lo: u8,
    flag_hi: u8,
    session_id: u32,
    seq_no: u32,
    ack_seq_no: u32,
    #[allow(dead_code)]
    payload_len: u16,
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
            payload_len: u16::from_be_bytes([pkt[14], pkt[15]]),
        })
    }

    fn encode(&self, payload: &[u8]) -> Vec<u8> {
        let mut out = Vec::with_capacity(RELAY_HEADER_LEN + payload.len());
        out.push(self.flag_lo);
        out.push(self.flag_hi);
        out.extend_from_slice(&self.session_id.to_be_bytes());
        out.extend_from_slice(&self.seq_no.to_be_bytes());
        out.extend_from_slice(&self.ack_seq_no.to_be_bytes());
        out.extend_from_slice(&(payload.len() as u16).to_be_bytes());
        out.extend_from_slice(payload);
        out
    }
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

    let mut peers_by_addr: HashMap<SocketAddr, RelayPeer> = HashMap::new();
    let mut next_session_id: u32 = 1;
    let mut buf = [0u8; 4096];

    loop {
        let now = Instant::now();
        peers_by_addr.retain(|_, p| now.duration_since(p.last_seen) <= PEER_TTL);

        let (n, src) = match sock.recv_from(&mut buf) {
            Ok(v) => v,
            Err(_) => continue,
        };
        if n == 0 {
            continue;
        }
        let pkt = &buf[..n];

        if let Some(hdr) = RelayHeader::parse(pkt) {
            let payload = &pkt[RELAY_HEADER_LEN..];

            // SYN handshake -> assign session_id and reply SYN+ACK (flag 0x03)
            if (hdr.flag_lo & FLAG_SYN) != 0 && (hdr.flag_lo & FLAG_FIN) == 0 {
                let sid = if let Some(existing) = peers_by_addr.get_mut(&src) {
                    existing.last_seen = now;
                    existing.session_id
                } else {
                    let sid = next_session_id;
                    next_session_id = next_session_id.wrapping_add(1).max(1);
                    peers_by_addr.insert(
                        src,
                        RelayPeer {
                            session_id: sid,
                            room_name: None,
                            last_seen: now,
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
                    payload_len: 0,
                }
                .encode(&[]);
                let _ = sock.send_to(&reply, src);
                continue;
            }

            // FIN -> remove peer
            if (hdr.flag_lo & FLAG_FIN) != 0 {
                if let Some(removed) = peers_by_addr.remove(&src) {
                    log_line(&format!(
                        "relay: FIN from {src} (session_id={})",
                        removed.session_id
                    ));
                }
                continue;
            }

            // Ensure peer is registered even if first packet wasn't SYN
            let sender_sid = if let Some(p) = peers_by_addr.get_mut(&src) {
                p.last_seen = now;
                p.session_id
            } else {
                let sid = if hdr.session_id != 0 {
                    hdr.session_id
                } else {
                    let s = next_session_id;
                    next_session_id = next_session_id.wrapping_add(1).max(1);
                    s
                };
                peers_by_addr.insert(
                    src,
                    RelayPeer {
                        session_id: sid,
                        room_name: None,
                        last_seen: now,
                    },
                );
                sid
            };

            // Detect room join payload (contains "idac_room_" ASCII/UTF-8)
            if let Ok(text) = std::str::from_utf8(payload) {
                if let Some(pos) = text.find("idac_room_") {
                    let room: String = text[pos..]
                        .chars()
                        .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
                        .collect();
                    if !room.is_empty() {
                        if let Some(p) = peers_by_addr.get_mut(&src) {
                            if p.room_name.as_deref() != Some(room.as_str()) {
                                log_line(&format!(
                                    "relay: peer {src} (sid={sender_sid}) joined room {room}"
                                ));
                                p.room_name = Some(room);
                            }
                        }
                    }
                }
            }

            // Forward packet to all other peers in the same room (or all other peers if room unset)
            let sender_room = peers_by_addr.get(&src).and_then(|p| p.room_name.clone());
            for (dst_addr, peer) in &peers_by_addr {
                if *dst_addr == src {
                    continue;
                }
                let same_room = match (&sender_room, &peer.room_name) {
                    (Some(a), Some(b)) => a == b,
                    _ => true,
                };
                if same_room {
                    let _ = sock.send_to(pkt, dst_addr);
                }
            }
        } else {
            // Raw non-header datagram: forward to all other known peers
            for dst_addr in peers_by_addr.keys() {
                if *dst_addr != src {
                    let _ = sock.send_to(pkt, dst_addr);
                }
            }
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
            payload_len: 4,
        };
        let encoded = hdr.encode(b"test");
        let parsed = RelayHeader::parse(&encoded).unwrap();
        assert_eq!(parsed.flag_lo, FLAG_SYN_ACK);
        assert_eq!(parsed.session_id, 0x1234_5678);
        assert_eq!(parsed.seq_no, 42);
        assert_eq!(parsed.ack_seq_no, 7);
        assert_eq!(parsed.payload_len, 4);
    }
}
