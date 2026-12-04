//! Phase 3 in-memory latency tolerance patches for `GameProject-Win64-Shipping.exe`.
//!
//! Relaxes SEGA's arcade fiber-LAN ping threshold so Online PvP & Radmin VPN sessions
//! remain playable with real-world internet latency (e.g. 30–300ms+) instead of rejecting
//! connections as `Relay_Quality[NG]` at 200ms.

use std::ffi::c_void;
use std::thread;
use std::time::Duration;

use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Memory::{PAGE_EXECUTE_READWRITE, VirtualProtect};

use crate::server_config::{get_server_config, log_line};

/// `FLatencyCheckHandler` in `GameProject-Win64-Shipping.exe` (Season 5):
/// `0x7d08b6: 41 81 f8 c8 00 00 00   cmp r8d, 0xc8` (200ms total round-trip cap).
const LATENCY_CMP_RVA: usize = 0x07d08b6;
const LATENCY_CMP_EXPECTED: [u8; 7] = [0x41, 0x81, 0xF8, 0xC8, 0x00, 0x00, 0x00];

pub fn spawn_net_patch_thread() {
    let _ = thread::Builder::new()
        .name("idac-net-patch".into())
        .spawn(|| {
            thread::sleep(Duration::from_millis(800));
            let cfg = get_server_config();
            unsafe {
                let exe = GetModuleHandleW(std::ptr::null()) as usize;
                if exe == 0 {
                    return;
                }
                patch_latency_limit(exe, cfg.max_ping_ms);
            }
        });
}

unsafe fn patch_latency_limit(exe_base: usize, max_ping_ms: u32) {
    let target = (exe_base + LATENCY_CMP_RVA) as *mut u8;
    let current = std::slice::from_raw_parts(target, LATENCY_CMP_EXPECTED.len());
    if current != LATENCY_CMP_EXPECTED {
        log_line(&format!(
            "net_patch: skipped FLatencyCheckHandler patch (unexpected bytes at +{:#x}: {:02X?})",
            LATENCY_CMP_RVA, current
        ));
        return;
    }

    let imm_ptr = target.add(3);
    let mut old_prot = 0u32;
    if VirtualProtect(imm_ptr as *const c_void, 4, PAGE_EXECUTE_READWRITE, &mut old_prot) != 0 {
        let new_bytes = max_ping_ms.to_le_bytes();
        std::ptr::copy_nonoverlapping(new_bytes.as_ptr(), imm_ptr, 4);
        VirtualProtect(imm_ptr as *const c_void, 4, old_prot, &mut old_prot);
        log_line(&format!(
            "net_patch: raised FLatencyCheckHandler limit at +{:#x} from 200ms to {}ms",
            LATENCY_CMP_RVA, max_ping_ms
        ));
    } else {
        log_line("net_patch: VirtualProtect failed for FLatencyCheckHandler");
    }
}
