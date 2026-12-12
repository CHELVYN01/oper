//! Oper core — penghubung peer-to-peer untuk chat & file.

pub mod device;
pub mod error;
pub mod net;

use std::sync::Mutex;

use device::DeviceInfo;
use net::discovery::{Discovery, Peer};
use tauri::{Emitter, Manager};

/// Event ke UI saat daftar perangkat berubah. Payload: `Vec<Peer>`.
pub const EVT_DEVICES_UPDATED: &str = "devices://updated";

struct AppState {
    local: DeviceInfo,
    discovery: Mutex<Option<Discovery>>,
}

/// Info perangkat ini (header & pairing).
#[tauri::command]
fn local_device(state: tauri::State<'_, AppState>) -> DeviceInfo {
    state.local.clone()
}

/// Daftar perangkat yang terlihat saat ini.
#[tauri::command]
fn list_devices(state: tauri::State<'_, AppState>) -> Vec<Peer> {
    state
        .discovery
        .lock()
        .ok()
        .and_then(|d| d.as_ref().map(Discovery::peers))
        .unwrap_or_default()
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_notification::init())
        .setup(|app| {
            let data_dir = app.path().app_data_dir()?;
            let local = DeviceInfo::local(&data_dir);

            let handle = app.handle().clone();
            let discovery = match Discovery::start(&local, move |peers| {
                let _ = handle.emit(EVT_DEVICES_UPDATED, peers);
            }) {
                Ok(d) => Some(d),
                Err(e) => {
                    eprintln!("[oper] discovery gagal dimulai: {e}");
                    None
                }
            };

            app.manage(AppState {
                local,
                discovery: Mutex::new(discovery),
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![local_device, list_devices])
        .build(tauri::generate_context!())
        .expect("gagal membangun Oper")
        .run(|app, event| {
            // Pamit dari jaringan saat app ditutup.
            if let tauri::RunEvent::Exit = event
                && let Some(state) = app.try_state::<AppState>()
                && let Ok(mut d) = state.discovery.lock()
            {
                d.take();
            }
        });
}
