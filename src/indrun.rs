//! Native `IndRun.dll` patches for Initial D THE ARCADE Season 5:
//! - Issue #23 mid-race anti-tamper fixes (`+0x0e8a1`, `+0x1c54c`, `+0x2876f`)
//! - `SteerBrake` = 0% (`+0x27345`: `xorps xmm0, xmm0; nop*5`), eliminating steering speed loss
//!   while keeping Turn Authority = 100% and Drift/Corner Grip = 100% (pure arcade feel).
//! - Missing `.CRT$XCU` static initializers (`+0x01060`, `+0x01180`): the Scylla-dumped
//!   `IndRun.dll` has its PE entry point set directly to user `DllMain` (`+0x01650`), skipping
//!   `_DllMainCRTStartup` / `_initterm`. As a result, the `.bss` state-machine tables at
//!   `+0x21c570` and `+0x21c630` (`OnlineBattleJudge`) stay zeroed, causing Online Battle races
//!   to hang forever after crossing the finish line.

use std::thread;
use std::time::Duration;

use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Memory::{
    MEM_COMMIT, MEMORY_BASIC_INFORMATION, PAGE_EXECUTE_READWRITE, PAGE_GUARD, PAGE_NOACCESS,
    VirtualProtect, VirtualQuery,
};

const SET_STEER_RVA: usize = 0x5efe0;
const INPUT_PTR_RVA: usize = 0x21c718;
const STEER_BRAKE_RVA: usize = 0x27345; // f3 0f 10 80 20 03 00 00 (movss xmm0, [rax+0x320])
const CRT_INIT_STATE_TABLE_1_RVA: usize = 0x01060; // populates .bss table at +0x21c570
const CRT_INIT_JUDGE_TABLE_RVA: usize = 0x01180; // populates OnlineBattleJudge table at +0x21c630
const JUDGE_STATE1_UPDATE_RVA: usize = 0x21c660; // non-zero once +0x01180 has run
// `GameProject-Win64-Shipping.exe` RVA for `ASeqMenuSeasonResult::IsSeasonFirstPlay()`:
// returns `byte ptr [rcx + 0x258]` which triggers `NewSeason_FirstPlayTips_01..03` on every card login.
const GAME_IS_SEASON_FIRST_PLAY_RVA: usize = 0x7d0f60;
const GAME_IS_SEASON_FIRST_PLAY_SIG: [u8; 8] = [0x0F, 0xB6, 0x81, 0x58, 0x02, 0x00, 0x00, 0xC3];

pub fn spawn_indrun_patch_thread() {
    let _ = thread::Builder::new()
        .name("idac-indrun-patch".into())
        .spawn(|| {
            // Skip the recurring Season 5 first-play announcement panels (`NewSeason_FirstPlayTips_01..03`)
            // shown after card login before the garage/start menu.
            unsafe {
                let exe_base = GetModuleHandleW(std::ptr::null()) as usize;
                if exe_base != 0 {
                    let target = exe_base + GAME_IS_SEASON_FIRST_PLAY_RVA;
                    if readable(target, GAME_IS_SEASON_FIRST_PLAY_SIG.len())
                        && std::slice::from_raw_parts(target as *const u8, GAME_IS_SEASON_FIRST_PLAY_SIG.len())
                            == GAME_IS_SEASON_FIRST_PLAY_SIG
                    {
                        patch_bytes(target, &[0x31, 0xC0, 0xC3, 0x90, 0x90, 0x90, 0x90, 0x90]);
                        crate::server_config::log_line(
                            "game: patched ASeqMenuSeasonResult::IsSeasonFirstPlay (+0x7d0f60) -> false",
                        );
                    }
                }
            }

            let wide: Vec<u16> = "IndRun.dll\0".encode_utf16().collect();
            loop {
                let h = unsafe { GetModuleHandleW(wide.as_ptr()) };
                if !h.is_null() {
                    let base = h as usize;
                    if unsafe { verify_season5(base) } {
                        unsafe {
                            // 1) Issue #23 mid-race anti-tamper fixes
                            patch_bytes(base + 0x0e8a1, &[0x41, 0xB9, 0x01, 0x00, 0x00, 0x00, 0x90]);
                            patch_bytes(base + 0x1c54c, &[0xE9, 0x8F, 0x00, 0x00, 0x00, 0x90]);
                            patch_bytes(base + 0x2876f, &[0xE9, 0xAC, 0x00, 0x00, 0x00, 0x90]);

                            // 2) Corner Speed Loss (SteerBrake) = 0%:
                            //    replace 8-byte `movss xmm0, [rax+0x320]` with `xorps xmm0, xmm0` + 5 nops
                            patch_bytes(
                                base + STEER_BRAKE_RVA,
                                &[0x0F, 0x57, 0xC0, 0x90, 0x90, 0x90, 0x90, 0x90],
                            );

                            // 3) Run skipped `.CRT$XCU` pure leaf static initializers if `.bss`
                            //    `OnlineBattleJudge` state table is still zeroed.
                            if readable(base + JUDGE_STATE1_UPDATE_RVA, 8)
                                && *(base as *const u64).byte_add(JUDGE_STATE1_UPDATE_RVA) == 0
                            {
                                let init1: extern "C" fn() =
                                    std::mem::transmute(base + CRT_INIT_STATE_TABLE_1_RVA);
                                let init_judge: extern "C" fn() =
                                    std::mem::transmute(base + CRT_INIT_JUDGE_TABLE_RVA);
                                init1();
                                init_judge();
                                crate::server_config::log_line(
                                    "indrun: initialized skipped .CRT$XCU state tables (+0x1060, +0x1180)",
                                );
                            }
                        }
                        break;
                    }
                }
                thread::sleep(Duration::from_millis(200));
            }
        });
}

unsafe fn readable(p: usize, size: usize) -> bool {
    if !(0x10000..0x8000_0000_0000).contains(&p) {
        return false;
    }
    let mut mbi: MEMORY_BASIC_INFORMATION = std::mem::zeroed();
    let n = VirtualQuery(
        p as *const _,
        &mut mbi,
        std::mem::size_of::<MEMORY_BASIC_INFORMATION>(),
    );
    if n == 0 || mbi.State != MEM_COMMIT || (mbi.Protect & (PAGE_NOACCESS | PAGE_GUARD)) != 0 {
        return false;
    }
    p + size <= mbi.BaseAddress as usize + mbi.RegionSize
}

unsafe fn verify_season5(base: usize) -> bool {
    let steer = base + SET_STEER_RVA;
    if !readable(steer, 7) {
        return false;
    }
    let sh = std::slice::from_raw_parts(steer as *const u8, 7);
    let sdisp = i32::from_le_bytes([sh[3], sh[4], sh[5], sh[6]]);
    sh[..3] == [0x48, 0x8B, 0x0D]
        && (steer + 7).wrapping_add_signed(sdisp as isize) == (base + INPUT_PTR_RVA)
}

unsafe fn patch_bytes(addr: usize, bytes: &[u8]) {
    let mut old = 0u32;
    if VirtualProtect(addr as *const _, bytes.len(), PAGE_EXECUTE_READWRITE, &mut old) != 0 {
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), addr as *mut u8, bytes.len());
        VirtualProtect(addr as *const _, bytes.len(), old, &mut old);
    }
}
