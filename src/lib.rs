//! IDAC Season 5 Reimagined — `dxgi.dll` proxy + native `IndRun.dll` patches + embedded offline server.

pub mod events;
#[cfg(windows)]
pub mod indrun;
pub mod launcher_cfg;
pub mod matching;
#[cfg(windows)]
pub mod menu_patch;
#[cfg(windows)]
pub mod net_hook;
#[cfg(windows)]
pub mod net_patch;
pub mod proton;
#[cfg(windows)]
pub mod proxy;
pub mod relay;
pub mod server;
pub mod server_config;
pub mod teams;

#[cfg(windows)]
use std::ffi::c_void;
#[cfg(windows)]
use std::sync::atomic::{AtomicBool, Ordering};
#[cfg(windows)]
use std::thread;

#[cfg(windows)]
use windows_sys::Win32::Foundation::{BOOL, HINSTANCE, TRUE};
#[cfg(windows)]
use windows_sys::Win32::System::SystemServices::DLL_PROCESS_ATTACH;

#[cfg(windows)]
static INITIALIZED: AtomicBool = AtomicBool::new(false);

#[cfg(windows)]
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
                net_patch::spawn_net_patch_thread();
                let cfg = server_config::get_server_config();
                relay::spawn_echo_responders();
                if cfg.multiplayer_mode == server_config::MultiplayerMode::Host {
                    relay::spawn_udp_relay_server(cfg.relay_port);
                }
                server::spawn_offline_server();
                net_hook::spawn_connect_hook_thread(cfg.port);
            });
    }
    TRUE
}
