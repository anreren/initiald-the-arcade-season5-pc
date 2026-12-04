//! Removes arcade countdown timers across all menus by hooking `UObject::ProcessEvent`
//! in `GameProject-Win64-Shipping.exe` and blocking `BP_CountDownTimer_C::ReceiveTick`
//! (and timeup events).
//!
//! Because `BP_CountDownTimer_C` is exclusively the arcade menu timer, race countdowns
//! (`WBP_CountDown`) and `IndRun.dll` race timers remain 100% untouched.

use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::thread;
use std::time::Duration;

use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Memory::{
    MEM_COMMIT, MEM_RESERVE, PAGE_EXECUTE_READWRITE, VirtualAlloc, VirtualProtect,
};

use crate::server_config::log_line;

const RVA_PROCESS_EVENT: usize = 0x0c05340;
const RVA_FNAME_POOL: usize = 0x3e3e140;

const EXPECTED_PROLOGUE: [u8; 19] = [
    0x40, 0x55, // push rbp
    0x56, // push rsi
    0x57, // push rdi
    0x41, 0x54, // push r12
    0x41, 0x55, // push r13
    0x41, 0x56, // push r14
    0x41, 0x57, // push r15
    0x48, 0x81, 0xEC, 0xF0, 0x00, 0x00, 0x00, // sub rsp, 0xf0
];

type ProcessEventFn = unsafe extern "C" fn(*mut c_void, *mut c_void, *mut c_void);

static EXE_BASE: AtomicUsize = AtomicUsize::new(0);
static ORIG_PROCESS_EVENT: AtomicUsize = AtomicUsize::new(0);
static LOGGED_TIMER_BLOCK: AtomicBool = AtomicBool::new(false);
/// Allow ~2.5s (150 ticks at 60fps) after each timer/screen start before freezing
/// so input-unlock delays on screens like `Bp_SeqMenuObtainReward_C` ("START Next") complete cleanly.
static TIMER_GRACE_TICKS: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(150);

/// Reads an ASCII FName from UE4.25+ `FNamePool` without allocating.
unsafe fn read_fname<'a>(base: usize, comparison_index: u32, buf: &'a mut [u8; 64]) -> Option<&'a str> {
    let block_idx = (comparison_index >> 16) as usize;
    let offset = ((comparison_index & 0xFFFF) as usize) * 2;
    if block_idx >= 8192 {
        return None;
    }
    let pool = base + RVA_FNAME_POOL;
    let current_block = *((pool + 0x08) as *const u32) as usize;
    if block_idx > current_block {
        return None;
    }
    let block_ptr = *((pool + 0x10 + block_idx * 8) as *const *const u8);
    if block_ptr.is_null() {
        return None;
    }
    let entry = block_ptr.add(offset);
    let header = *(entry as *const u16);
    let is_wide = (header & 1) != 0;
    let len = (header >> 6) as usize;
    if is_wide || len == 0 || len > buf.len() {
        return None;
    }
    std::ptr::copy_nonoverlapping(entry.add(2), buf.as_mut_ptr(), len);
    std::str::from_utf8(&buf[..len]).ok()
}

#[inline(always)]
unsafe fn uobject_fname_index(obj: *mut c_void) -> u32 {
    *((obj as usize + 0x18) as *const u32)
}

#[inline(always)]
unsafe fn uobject_class(obj: *mut c_void) -> *mut c_void {
    *((obj as usize + 0x10) as *const *mut c_void)
}

unsafe extern "C" fn hooked_process_event(
    obj: *mut c_void,
    func: *mut c_void,
    parms: *mut c_void,
) {
    let orig: ProcessEventFn = std::mem::transmute(ORIG_PROCESS_EVENT.load(Ordering::Acquire));
    let base = EXE_BASE.load(Ordering::Relaxed);

    if !obj.is_null() && !func.is_null() && base != 0 {
        let cls = uobject_class(obj);
        if !cls.is_null() {
            let mut cbuf = [0u8; 64];
            if let Some(cname) = read_fname(base, uobject_fname_index(cls), &mut cbuf) {
                if cname == "BP_CountDownTimer_C" {
                    let mut fbuf = [0u8; 64];
                    if let Some(fname) = read_fname(base, uobject_fname_index(func), &mut fbuf) {
                        if matches!(fname, "ReceiveBeginPlay" | "SetTimer" | "UnPause" | "UnLock") {
                            TIMER_GRACE_TICKS.store(150, Ordering::Release);
                        } else if matches!(fname, "TimeupEvent" | "OnFinishEvent") {
                            return;
                        } else if matches!(
                            fname,
                            "ReceiveTick"
                                | "UpdateTimer"
                                | "DecrementTime"
                                | "DecementTime"
                                | "UpdateDateTime"
                        ) {
                            let rem = TIMER_GRACE_TICKS.load(Ordering::Acquire);
                            if rem > 0 {
                                TIMER_GRACE_TICKS.store(rem - 1, Ordering::Release);
                            } else {
                                if !LOGGED_TIMER_BLOCK.swap(true, Ordering::Relaxed) {
                                    log_line(&format!(
                                        "menu_patch: menu timer frozen after grace period (blocked {cname}::{fname})"
                                    ));
                                }
                                return;
                            }
                        }
                    }
                } else if cname.starts_with("BP_Seq") || cname.starts_with("Bp_Seq") {
                    let mut fbuf = [0u8; 64];
                    if let Some(fname) = read_fname(base, uobject_fname_index(func), &mut fbuf) {
                        if fname == "OnCreate" {
                            TIMER_GRACE_TICKS.store(150, Ordering::Release);
                        }
                    }
                }
            }
        }
    }

    orig(obj, func, parms);
}

pub fn spawn_menu_patch_thread() {
    let _ = thread::Builder::new()
        .name("idac-menu-patch".into())
        .spawn(|| {
            thread::sleep(Duration::from_millis(800));
            unsafe {
                let exe = GetModuleHandleW(std::ptr::null()) as usize;
                if exe == 0 {
                    return;
                }
                if install_process_event_hook(exe) {
                    log_line("menu_patch: hooked UObject::ProcessEvent (infinite menu timer active)");
                } else {
                    log_line("menu_patch: prologue mismatch at ProcessEvent; menu timer patch skipped");
                }
            }
        });
}

unsafe fn install_process_event_hook(exe_base: usize) -> bool {
    let target = (exe_base + RVA_PROCESS_EVENT) as *mut u8;
    let existing = std::slice::from_raw_parts(target, EXPECTED_PROLOGUE.len());
    if existing != EXPECTED_PROLOGUE {
        return false;
    }

    let tramp = VirtualAlloc(
        std::ptr::null(),
        64,
        MEM_COMMIT | MEM_RESERVE,
        PAGE_EXECUTE_READWRITE,
    ) as *mut u8;
    if tramp.is_null() {
        return false;
    }

    std::ptr::copy_nonoverlapping(EXPECTED_PROLOGUE.as_ptr(), tramp, EXPECTED_PROLOGUE.len());
    let ret_addr = (exe_base + RVA_PROCESS_EVENT + EXPECTED_PROLOGUE.len()) as u64;
    let jmp_back = tramp.add(EXPECTED_PROLOGUE.len());
    *jmp_back.add(0) = 0xFF;
    *jmp_back.add(1) = 0x25;
    *(jmp_back.add(2) as *mut u32) = 0;
    *(jmp_back.add(6) as *mut u64) = ret_addr;

    EXE_BASE.store(exe_base, Ordering::Release);
    ORIG_PROCESS_EVENT.store(tramp as usize, Ordering::Release);

    let mut old_prot = 0u32;
    if VirtualProtect(
        target as *const c_void,
        EXPECTED_PROLOGUE.len(),
        PAGE_EXECUTE_READWRITE,
        &mut old_prot,
    ) == 0
    {
        return false;
    }

    *target.add(0) = 0xFF;
    *target.add(1) = 0x25;
    *(target.add(2) as *mut u32) = 0;
    *(target.add(6) as *mut u64) = hooked_process_event as *const () as u64;
    for i in 14..EXPECTED_PROLOGUE.len() {
        *target.add(i) = 0x90;
    }

    VirtualProtect(
        target as *const c_void,
        EXPECTED_PROLOGUE.len(),
        old_prot,
        &mut old_prot,
    );
    true
}
