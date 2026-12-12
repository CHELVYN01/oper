//! Oper core — penghubung peer-to-peer untuk chat & file.

pub mod device;
pub mod error;
pub mod net;

use std::sync::{Arc, Mutex};

use device::DeviceInfo;
use net::discovery::{Discovery, Peer};
use net::manual::{self, ManualPeers, Target};
use net::session::{self, ListenerConfig};
use tauri::{AppHandle, Emitter, Manager};

/// Event ke UI saat daftar perangkat berubah. Payload: `Vec<Peer>` (LAN + manual).
pub const EVT_DEVICES_UPDATED: &str = "devices://updated";

struct AppState {
    local: DeviceInfo,
    discovery: Mutex<Option<Discovery>>,
    manual: Arc<ManualPeers>,
}

impl AppState {
    /// Perangkat LAN (urut nama) lalu perangkat manual (urut ditambahkan).
    fn all_peers(&self) -> Vec<Peer> {
        let mut peers = self
            .discovery
            .lock()
            .ok()
            .and_then(|d| d.as_ref().map(Discovery::peers))
            .unwrap_or_default();
        peers.extend(self.manual.peers());
        peers
    }
}

fn emit_devices(app: &AppHandle) {
    if let Some(state) = app.try_state::<AppState>() {
        let _ = app.emit(EVT_DEVICES_UPDATED, state.all_peers());
    }
}

/// Cek status satu perangkat manual, kirim event bila berubah.
async fn probe_and_emit(app: &AppHandle, manual: &ManualPeers, target: &Target) {
    let Some(local) = app.try_state::<AppState>().map(|s| s.local.clone()) else {
        return;
    };
    let result = manual::probe(target, &local).await;
    if manual.set_status(target, result) {
        emit_devices(app);
    }
}

/// Buka port Oper dan layani handshake `hello`. Gagal bind (mis. port dipakai) hanya
/// dicatat: discovery & perangkat manual tetap jalan, tapi perangkat lain tidak bisa
/// menyambung ke sini.
fn spawn_listener(local: DeviceInfo) {
    tauri::async_runtime::spawn(async move {
        match session::bind(local.port).await {
            Ok(listener) => {
                eprintln!("[oper] mendengarkan di port {}", local.port);
                session::serve(listener, local, ListenerConfig::default()).await;
            }
            Err(e) => eprintln!("[oper] gagal membuka port {}: {e}", local.port),
        }
    });
}

/// Loop latar: cek semua perangkat manual secara paralel setiap `PROBE_INTERVAL`.
fn spawn_probe_loop(app: AppHandle, manual: Arc<ManualPeers>) {
    tauri::async_runtime::spawn(async move {
        loop {
            let mut set = tokio::task::JoinSet::new();
            for target in manual.targets() {
                let (app, manual) = (app.clone(), manual.clone());
                set.spawn(async move { probe_and_emit(&app, &manual, &target).await });
            }
            while set.join_next().await.is_some() {}
            tokio::time::sleep(manual::PROBE_INTERVAL).await;
        }
    });
}

/// Info perangkat ini (header & pairing).
#[tauri::command]
fn local_device(state: tauri::State<'_, AppState>) -> DeviceInfo {
    state.local.clone()
}

/// Daftar perangkat yang terlihat saat ini (LAN + manual).
#[tauri::command]
fn list_devices(state: tauri::State<'_, AppState>) -> Vec<Peer> {
    state.all_peers()
}

/// Tambah perangkat manual dari input user (IP, `host:port`, nama MagicDNS).
/// Langsung dicek statusnya. Error berupa pesan siap tampil (bahasa Inggris).
#[tauri::command]
async fn add_device(app: AppHandle, input: String) -> Result<Peer, String> {
    let manual = app.state::<AppState>().manual.clone();
    let target = Target::parse(&input).map_err(|e| e.to_string())?;
    manual.add(target.clone()).map_err(|e| e.to_string())?;
    emit_devices(&app);
    probe_and_emit(&app, &manual, &target).await;
    manual
        .peers()
        .into_iter()
        .find(|p| p.id == target.id())
        .ok_or_else(|| "Device was removed".to_string())
}

/// Hapus perangkat manual berdasarkan id. `true` bila ada yang dihapus.
#[tauri::command]
fn remove_device(app: AppHandle, id: String) -> bool {
    let removed = app.state::<AppState>().manual.remove(&id);
    if removed {
        emit_devices(&app);
    }
    removed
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
            let manual = Arc::new(ManualPeers::load(&data_dir));

            let handle = app.handle().clone();
            let discovery = match Discovery::start(&local, move |_| emit_devices(&handle)) {
                Ok(d) => Some(d),
                Err(e) => {
                    eprintln!("[oper] discovery gagal dimulai: {e}");
                    None
                }
            };

            spawn_listener(local.clone());
            app.manage(AppState {
                local,
                discovery: Mutex::new(discovery),
                manual: manual.clone(),
            });
            spawn_probe_loop(app.handle().clone(), manual);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            local_device,
            list_devices,
            add_device,
            remove_device
        ])
        .build(tauri::generate_context!())
        .expect("gagal membangun Oper")
        .run(|app, event| {
            // Pamit dari jaringan saat app ditutup. Ambil handle dulu, lepas lock,
            // baru drop — agar callback discovery tidak menunggu lock ini.
            if let tauri::RunEvent::Exit = event
                && let Some(state) = app.try_state::<AppState>()
            {
                let taken = state.discovery.lock().ok().and_then(|mut d| d.take());
                drop(taken);
            }
        });
}
