//! Menu quality-of-life patches via `UObject::ProcessEvent` hook in `GameProject-Win64-Shipping.exe`:
//!
//! 1. **Infinite menu timers:** blocks `BP_CountDownTimer_C::ReceiveTick` (and timeup events)
//!    so all arcade menu countdowns stay frozen without touching race countdowns or `IndRun.dll`.
//! 2. **Free menu navigation (Back to Mode Select):** pressing **B** on an Xbox/XInput gamepad
//!    (unused by the launcher) or **Backspace** on the keyboard while in any selection screen
//!    triggers `BP_SeqGameMenu_C::ToSeqGameModeSelect` safely on the UE4 game thread.

use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::thread;
use std::time::Duration;

use windows_sys::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress, LoadLibraryA};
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

// Captured UE4 pointers for safe Back-to-Mode-Select on the game thread
static ACTIVE_GAME_MENU: AtomicUsize = AtomicUsize::new(0);
static FN_TO_MODE_SELECT: AtomicUsize = AtomicUsize::new(0);
static IN_SELECTION_SUBMENU: AtomicBool = AtomicBool::new(false);
static REQUEST_BACK_TO_MODE_SELECT: AtomicBool = AtomicBool::new(false);
static DISPATCHING_BACK: AtomicBool = AtomicBool::new(false);
static LAST_SEQ_CLASS_IDX: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

#[repr(C)]
#[derive(Default)]
struct XInputGamepad {
    buttons: u16,
    left_trigger: u8,
    right_trigger: u8,
    thumb_lx: i16,
    thumb_ly: i16,
    thumb_rx: i16,
    thumb_ry: i16,
}

#[repr(C)]
#[derive(Default)]
struct XInputState {
    packet_number: u32,
    gamepad: XInputGamepad,
}

type XInputGetStateFn = unsafe extern "system" fn(u32, *mut XInputState) -> u32;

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

fn is_selection_submenu(cname: &str) -> bool {
    cname.starts_with("BP_Seq")
        && cname != "BP_SeqGameMenu_C"
        && cname != "BP_SeqGameModeSelect_C"
        && cname != "BP_SeqAime_C"
        && !cname.contains("Race")
        && !cname.contains("Result")
        && (cname.contains("Select")
            || cname.contains("TimeAttack")
            || cname.contains("Theory")
            || cname.contains("Story")
            || cname.contains("Special")
            || cname.contains("Expansion")
            || cname.contains("Factory")
            || cname.contains("LanBattle")
            || cname.contains("WanBattle")
            || cname.contains("Config"))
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
                        if matches!(
                            fname,
                            "ReceiveTick"
                                | "UpdateTimer"
                                | "DecrementTime"
                                | "DecementTime"
                                | "TimeupEvent"
                                | "OnFinishEvent"
                                | "UpdateDateTime"
                        ) {
                            if !LOGGED_TIMER_BLOCK.swap(true, Ordering::Relaxed) {
                                log_line(&format!(
                                    "menu_patch: menu timer frozen (blocked {cname}::{fname})"
                                ));
                            }
                            return;
                        }
                    }
                } else if cname == "BP_SeqGameMenu_C" {
                    let mut fbuf = [0u8; 64];
                    if let Some(fname) = read_fname(base, uobject_fname_index(func), &mut fbuf) {
                        ACTIVE_GAME_MENU.store(obj as usize, Ordering::Release);
                        if fname == "ToSeqGameModeSelect" {
                            FN_TO_MODE_SELECT.store(func as usize, Ordering::Release);
                            IN_SELECTION_SUBMENU.store(false, Ordering::Release);
                            log_line("menu_patch: captured BP_SeqGameMenu_C::ToSeqGameModeSelect");
                        } else if fname == "ReceiveEndPlay" {
                            ACTIVE_GAME_MENU.store(0, Ordering::Release);
                            IN_SELECTION_SUBMENU.store(false, Ordering::Release);
                        } else if !fname.contains("Tick") && !fname.contains("Ubergraph") {
                            log_line(&format!("menu_patch: GameMenu::{fname}"));
                        }
                    }
                } else if cname.starts_with("BP_Seq") {
                    let cls_idx = uobject_fname_index(cls);
                    let mut fbuf = [0u8; 64];
                    if let Some(fname) = read_fname(base, uobject_fname_index(func), &mut fbuf) {
                        if LAST_SEQ_CLASS_IDX.swap(cls_idx, Ordering::Relaxed) != cls_idx {
                            log_line(&format!("menu_patch: seq -> {cname}::{fname}"));
                            if cname == "BP_SeqGameModeSelect_C" {
                                IN_SELECTION_SUBMENU.store(false, Ordering::Release);
                            } else if is_selection_submenu(cname) {
                                IN_SELECTION_SUBMENU.store(true, Ordering::Release);
                            }
                        }
                        if REQUEST_BACK_TO_MODE_SELECT.load(Ordering::Relaxed)
                            && !DISPATCHING_BACK.swap(true, Ordering::AcqRel)
                        {
                            REQUEST_BACK_TO_MODE_SELECT.store(false, Ordering::Relaxed);
                            let menu = ACTIVE_GAME_MENU.load(Ordering::Acquire);
                            let to_ms = FN_TO_MODE_SELECT.load(Ordering::Acquire);
                            if menu != 0 && to_ms != 0 && IN_SELECTION_SUBMENU.load(Ordering::Acquire) {
                                IN_SELECTION_SUBMENU.store(false, Ordering::Release);
                                log_line(&format!(
                                    "menu_patch: Back pressed on {cname} -> returning to Mode Select"
                                ));
                                orig(menu as *mut c_void, to_ms as *mut c_void, std::ptr::null_mut());
                            }
                            DISPATCHING_BACK.store(false, Ordering::Release);
                            return;
                        }
                    }
                }
            }
        }
    }

    orig(obj, func, parms);
}

fn spawn_back_button_watcher() {
    let _ = thread::Builder::new()
        .name("idac-menu-back".into())
        .spawn(|| unsafe {
            let xinput = LoadLibraryA(b"xinput1_4.dll\0".as_ptr());
            let xinput_get_state: Option<XInputGetStateFn> = if !xinput.is_null() {
                GetProcAddress(xinput, b"XInputGetState\0".as_ptr())
                    .map(|f| std::mem::transmute(f))
            } else {
                None
            };

            let mut prev_b = false;
            loop {
                thread::sleep(Duration::from_millis(25));
                if !IN_SELECTION_SUBMENU.load(Ordering::Relaxed) {
                    prev_b = false;
                    continue;
                }
                let mut pressed_b = false;
                if let Some(get_state) = xinput_get_state {
                    let mut st = XInputState::default();
                    if get_state(0, &mut st) == 0 && (st.gamepad.buttons & 0x2000) != 0 {
                        pressed_b = true;
                    }
                }
                if pressed_b && !prev_b {
                    REQUEST_BACK_TO_MODE_SELECT.store(true, Ordering::Release);
                }
                prev_b = pressed_b;
            }
        });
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
                    log_line("menu_patch: hooked UObject::ProcessEvent (infinite menu timer + Back=B active)");
                    spawn_back_button_watcher();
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
