//! IDAC Season 5 Reimagined — `dxgi.dll` proxy + native `IndRun.dll` patches + embedded offline server.

pub mod events;
pub mod indrun;
pub mod menu_patch;
pub mod net_hook;
pub mod proxy;
pub mod server;
pub mod server_config;
pub mod teams;

use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;

use windows_sys::Win32::Foundation::{BOOL, HINSTANCE, TRUE};
use windows_sys::Win32::System::SystemServices::DLL_PROCESS_ATTACH;

static INITIALIZED: AtomicBool = AtomicBool::new(false);

#[no_mangle]
pub unsafe extern "system" fn DllMain(
    _hinst: HINSTANCE,
    reason: u32,
    _reserved: *mut c_void,
) -> BOOL {
    if reason == DLL_PROCESS_ATTACH && !INITIALIZED.swap(true, Ordering::SeqCst) {
        proxy::init_real_dxgi();
        let _ = thread::Builder::new()
            .name("idac-reimagined-init".into())
            .spawn(|| {
                indrun::spawn_indrun_patch_thread();
                menu_patch::spawn_menu_patch_thread();
                let port = server_config::get_server_config().port;
                server::spawn_offline_server();
                net_hook::spawn_connect_hook_thread(port);
            });
    }
    TRUE
}
