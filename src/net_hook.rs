//! Hooks `WS2_32.dll!connect` (ordinal 4 / name) in `GameProject-Win64-Shipping.exe`'s IAT
//! so HTTP traffic to `192.168.158.254:80` routes to our embedded server (`127.0.0.1:18310`)
//! while keeping standard port-80 URLs intact (no port-parsing failures in UE4).
//!
//! Because `dxgi.dll` has its own separate IAT, our server's upstream `TcpStream` connections
//! to `wal_alls` bypass this hook completely with zero recursion.

use std::ffi::c_void;
use std::sync::atomic::{AtomicU16, AtomicUsize, Ordering};
use std::thread;
use std::time::Duration;

use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Memory::{PAGE_READWRITE, VirtualProtect};

use crate::server_config::log_line;

static ORIG_CONNECT: AtomicUsize = AtomicUsize::new(0);
static ORIG_WSA_CONNECT: AtomicUsize = AtomicUsize::new(0);
static TARGET_PORT: AtomicU16 = AtomicU16::new(18310);

const ROUTER_IP: [u8; 4] = [192, 168, 158, 254];

type ConnectFn = unsafe extern "system" fn(usize, *const u8, i32) -> i32;
type WsaConnectFn = unsafe extern "system" fn(
    usize,
    *const u8,
    i32,
    *mut c_void,
    *mut c_void,
    *mut c_void,
    *mut c_void,
) -> i32;

unsafe fn maybe_rewrite_addr(addr: *const u8, len: i32) -> Option<[u8; 16]> {
    if !addr.is_null() && len >= 16 {
        let a = std::slice::from_raw_parts(addr, 16);
        let family = u16::from_ne_bytes([a[0], a[1]]);
        let port = u16::from_be_bytes([a[2], a[3]]);
        // AF_INET (2), router 192.168.158.254:80 -> 127.0.0.1:<server_port>
        if family == 2 && port == 80 && a[4..8] == ROUTER_IP {
            let mut m = [0u8; 16];
            m.copy_from_slice(a);
            m[2..4].copy_from_slice(&TARGET_PORT.load(Ordering::Acquire).to_be_bytes());
            m[4..8].copy_from_slice(&[127, 0, 0, 1]);
            return Some(m);
        }
    }
    None
}

unsafe extern "system" fn hooked_connect(socket: usize, addr: *const u8, len: i32) -> i32 {
    let orig: ConnectFn = std::mem::transmute(ORIG_CONNECT.load(Ordering::Acquire));
    if let Some(m) = maybe_rewrite_addr(addr, len) {
        return orig(socket, m.as_ptr(), len);
    }
    orig(socket, addr, len)
}

unsafe extern "system" fn hooked_wsa_connect(
    socket: usize,
    addr: *const u8,
    len: i32,
    caller_data: *mut c_void,
    callee_data: *mut c_void,
    sqos: *mut c_void,
    gqos: *mut c_void,
) -> i32 {
    let orig: WsaConnectFn = std::mem::transmute(ORIG_WSA_CONNECT.load(Ordering::Acquire));
    if let Some(m) = maybe_rewrite_addr(addr, len) {
        return orig(socket, m.as_ptr(), len, caller_data, callee_data, sqos, gqos);
    }
    orig(socket, addr, len, caller_data, callee_data, sqos, gqos)
}

pub fn spawn_connect_hook_thread(server_port: u16) {
    TARGET_PORT.store(server_port, Ordering::Release);
    let _ = thread::Builder::new()
        .name("idac-ws2-hook".into())
        .spawn(|| {
            // Wait briefly so wal_alls finishes its own IAT hook first; we then chain in front of it.
            thread::sleep(Duration::from_millis(600));
            unsafe {
                let exe = GetModuleHandleW(std::ptr::null()) as usize;
                if exe == 0 {
                    return;
                }
                let (orig_connect, orig_wsa) = hook_iat_ws2(
                    exe,
                    hooked_connect as *const () as usize,
                    hooked_wsa_connect as *const () as usize,
                );
                if let Some(orig) = orig_connect {
                    ORIG_CONNECT.store(orig, Ordering::Release);
                    log_line(&format!(
                        "net_hook: hooked GameProject WS2_32!connect (192.168.158.254:80 -> 127.0.0.1:{})",
                        TARGET_PORT.load(Ordering::Acquire)
                    ));
                } else {
                    log_line("net_hook: WS2_32!connect not found in GameProject IAT");
                }
                if let Some(orig) = orig_wsa {
                    ORIG_WSA_CONNECT.store(orig, Ordering::Release);
                    log_line(&format!(
                        "net_hook: hooked GameProject WS2_32!WSAConnect (192.168.158.254:80 -> 127.0.0.1:{})",
                        TARGET_PORT.load(Ordering::Acquire)
                    ));
                }
            }
        });
}

/// Walks the PE import directory of `module_base` (including Scylla `.SCY` import sections)
/// and hooks `WS2_32.dll` `connect` (ordinal 4 / name) and `WSAConnect`.
unsafe fn hook_iat_ws2(
    base: usize,
    connect_repl: usize,
    wsa_connect_repl: usize,
) -> (Option<usize>, Option<usize>) {
    let dos_magic = *(base as *const u16);
    if dos_magic != 0x5A4D {
        return (None, None);
    }
    let e_lfanew = *((base + 0x3c) as *const u32) as usize;
    let nt = base + e_lfanew;
    if *(nt as *const u32) != 0x0000_4550 {
        return (None, None);
    }
    // PE32+ Optional Header: DataDirectory[1] (Import Table) is at nt + 24 + 112 + 8 = nt + 144
    let imp_rva = *((nt + 144) as *const u32) as usize;
    if imp_rva == 0 {
        return (None, None);
    }

    let mut orig_connect = None;
    let mut orig_wsa = None;
    let mut desc = base + imp_rva;
    loop {
        let orig_first_thunk = *(desc as *const u32) as usize;
        let name_rva = *((desc + 12) as *const u32) as usize;
        let first_thunk = *((desc + 16) as *const u32) as usize;
        if orig_first_thunk == 0 && name_rva == 0 && first_thunk == 0 {
            break;
        }

        let dll_name = read_cstr(base + name_rva);
        if dll_name.eq_ignore_ascii_case("ws2_32.dll") {
            let lookup_base = base + if orig_first_thunk != 0 { orig_first_thunk } else { first_thunk };
            let iat_base = base + first_thunk;
            let mut idx = 0usize;
            loop {
                let thunk = *((lookup_base + idx * 8) as *const u64);
                if thunk == 0 {
                    break;
                }
                let (is_connect, is_wsa) = if (thunk & (1u64 << 63)) != 0 {
                    let ord = thunk & 0xFFFF;
                    (ord == 4, false) // WS2_32 ordinal 4 = connect
                } else {
                    let name_ptr = base + ((thunk & 0x7FFF_FFFF) as usize) + 2;
                    let name = read_cstr(name_ptr);
                    (name == "connect", name == "WSAConnect")
                };

                if is_connect && orig_connect.is_none() {
                    let slot = (iat_base + idx * 8) as *mut usize;
                    let mut old = 0u32;
                    if VirtualProtect(slot as *const c_void, 8, PAGE_READWRITE, &mut old) != 0 {
                        orig_connect = Some(*slot);
                        *slot = connect_repl;
                        VirtualProtect(slot as *const c_void, 8, old, &mut old);
                    }
                } else if is_wsa && orig_wsa.is_none() {
                    let slot = (iat_base + idx * 8) as *mut usize;
                    let mut old = 0u32;
                    if VirtualProtect(slot as *const c_void, 8, PAGE_READWRITE, &mut old) != 0 {
                        orig_wsa = Some(*slot);
                        *slot = wsa_connect_repl;
                        VirtualProtect(slot as *const c_void, 8, old, &mut old);
                    }
                }
                idx += 1;
            }
        }
        desc += 20;
    }
    (orig_connect, orig_wsa)
}

unsafe fn read_cstr(ptr: usize) -> String {
    let mut bytes = Vec::new();
    let mut p = ptr as *const u8;
    for _ in 0..128 {
        let b = *p;
        if b == 0 {
            break;
        }
        bytes.push(b);
        p = p.add(1);
    }
    String::from_utf8_lossy(&bytes).into_owned()
}
