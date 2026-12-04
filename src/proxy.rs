//! Transparent `dxgi.dll` proxy forwarding all standard DXGI exports to System32\dxgi.dll.

use std::ffi::c_void;
use std::sync::atomic::{AtomicUsize, Ordering};

use windows_sys::Win32::Foundation::{HMODULE, MAX_PATH};
use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};

static REAL_DXGI: AtomicUsize = AtomicUsize::new(0);

pub fn init_real_dxgi() -> HMODULE {
    let cached = REAL_DXGI.load(Ordering::Acquire);
    if cached != 0 {
        return cached as HMODULE;
    }

    let mut sys_dir = [0u16; MAX_PATH as usize];
    let len = unsafe { GetSystemDirectoryW(sys_dir.as_mut_ptr(), sys_dir.len() as u32) } as usize;
    let suffix: Vec<u16> = "\\dxgi.dll\0".encode_utf16().collect();
    let mut full = Vec::with_capacity(len + suffix.len());
    full.extend_from_slice(&sys_dir[..len]);
    full.extend_from_slice(&suffix);

    let handle = unsafe { LoadLibraryW(full.as_ptr()) };
    if !handle.is_null() {
        REAL_DXGI.store(handle as usize, Ordering::Release);
    }
    handle
}

#[link(name = "kernel32")]
extern "system" {
    fn GetSystemDirectoryW(lpBuffer: *mut u16, uSize: u32) -> u32;
}

unsafe fn get_proc(name: &[u8]) -> Option<*const c_void> {
    let h = init_real_dxgi();
    if h.is_null() {
        return None;
    }
    GetProcAddress(h, name.as_ptr()).map(|p| p as *const c_void)
}

#[no_mangle]
pub unsafe extern "system" fn CreateDXGIFactory(
    riid: *const c_void,
    pp_factory: *mut *mut c_void,
) -> i32 {
    if let Some(p) = get_proc(b"CreateDXGIFactory\0") {
        let f: unsafe extern "system" fn(*const c_void, *mut *mut c_void) -> i32 =
            std::mem::transmute(p);
        return f(riid, pp_factory);
    }
    -2147467259
}

#[no_mangle]
pub unsafe extern "system" fn CreateDXGIFactory1(
    riid: *const c_void,
    pp_factory: *mut *mut c_void,
) -> i32 {
    if let Some(p) = get_proc(b"CreateDXGIFactory1\0") {
        let f: unsafe extern "system" fn(*const c_void, *mut *mut c_void) -> i32 =
            std::mem::transmute(p);
        return f(riid, pp_factory);
    }
    -2147467259
}

#[no_mangle]
pub unsafe extern "system" fn CreateDXGIFactory2(
    flags: u32,
    riid: *const c_void,
    pp_factory: *mut *mut c_void,
) -> i32 {
    if let Some(p) = get_proc(b"CreateDXGIFactory2\0") {
        let f: unsafe extern "system" fn(u32, *const c_void, *mut *mut c_void) -> i32 =
            std::mem::transmute(p);
        return f(flags, riid, pp_factory);
    }
    -2147467259
}

#[no_mangle]
pub unsafe extern "system" fn DXGIGetDebugInterface1(
    flags: u32,
    riid: *const c_void,
    pp_debug: *mut *mut c_void,
) -> i32 {
    if let Some(p) = get_proc(b"DXGIGetDebugInterface1\0") {
        let f: unsafe extern "system" fn(u32, *const c_void, *mut *mut c_void) -> i32 =
            std::mem::transmute(p);
        return f(flags, riid, pp_debug);
    }
    -2147467259
}

#[no_mangle]
pub unsafe extern "system" fn DXGIDeclareAdapterRemovalSupport() -> i32 {
    if let Some(p) = get_proc(b"DXGIDeclareAdapterRemovalSupport\0") {
        let f: unsafe extern "system" fn() -> i32 = std::mem::transmute(p);
        return f();
    }
    0
}
