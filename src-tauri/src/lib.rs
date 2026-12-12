//! Oper core — penghubung peer-to-peer untuk chat & file.

pub mod device;
pub mod error;
pub mod net;

use std::sync::{Arc, Mutex};

use device::DeviceInfo;
use net::discovery::{Discovery, Peer};
use net::identity::Identity;
use net::manual::{self, ManualPeers, Target};
use net::session::{self, HandshakeError, ListenerConfig, Node, NodeEvent};
use net::trust::TrustStore;
use tauri::{AppHandle, Emitter, Manager};

/// Event ke UI saat daftar perangkat berubah. Payload: `Vec<Peer>` (LAN + manual).
pub const EVT_DEVICES_UPDATED: &str = "devices://updated";
/// Event pairing. Payload: `NodeEvent` (`pair_prompt` / `pair_done`).
pub const EVT_PAIR: &str = "pair://event";

struct AppState {
    node: Arc<Node>,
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
        for p in &mut peers {
            p.paired = p
                .device_id
                .as_deref()
                .is_some_and(|id| self.node.trust.contains(id));
        }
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
    let Some(node) = app.try_state::<AppState>().map(|s| s.node.clone()) else {
        return;
    };
    let result = manual::probe(target, &node).await;
    if manual.set_status(target, result) {
        emit_devices(app);
    }
}

/// Buka port Oper (TLS). Gagal bind (mis. port dipakai) hanya dicatat: discovery &
/// perangkat manual tetap jalan, tapi perangkat lain tidak bisa menyambung ke sini.
fn spawn_listener(node: Arc<Node>) {
    tauri::async_runtime::spawn(async move {
        let port = node.local.port;
        match session::bind(port).await {
            Ok(listener) => {
                eprintln!("[oper] mendengarkan (TLS) di port {port}");
                node.serve(listener).await;
            }
            Err(e) => eprintln!("[oper] gagal membuka port {port}: {e}"),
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
    state.node.local.clone()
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

/// Mulai pairing dengan perangkat `id` (dari daftar). Selesai setelah kedua pihak
/// mengonfirmasi kode, menolak, atau waktu habis. Mengembalikan nama perangkat.
#[tauri::command]
async fn pair_device(app: AppHandle, id: String) -> Result<String, String> {
    let state = app.state::<AppState>();
    let node = state.node.clone();
    let peer = state
        .all_peers()
        .into_iter()
        .find(|p| p.id == id)
        .ok_or("Device not found")?;
    let mut last = HandshakeError::Unreachable;
    for host in peer.addrs.iter().take(8) {
        let Ok(addrs) = tokio::net::lookup_host((host.as_str(), peer.port)).await else {
            continue;
        };
        for addr in addrs.take(4) {
            match node.pair(addr).await {
                Ok(remote) => return Ok(remote.name),
                // Belum tersambung → coba alamat lain. Selain itu: jawaban final.
                Err(
                    e @ (HandshakeError::Unreachable
                    | HandshakeError::Timeout
                    | HandshakeError::Tls(_)),
                ) => last = e,
                Err(e) => return Err(e.to_string()),
            }
        }
    }
    Err(last.to_string())
}

/// Jawaban user atas prompt pairing (kode cocok → `true`).
#[tauri::command]
fn pair_respond(state: tauri::State<'_, AppState>, peer_id: String, accept: bool) -> bool {
    state.node.respond(&peer_id, accept)
}

/// Lupakan perangkat tepercaya (perlu pairing ulang).
#[tauri::command]
fn forget_device(state: tauri::State<'_, AppState>, device_id: String) -> bool {
    state.node.forget(&device_id)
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

            let identity = Identity::load_or_create(&data_dir)?;
            let trust = TrustStore::load(&data_dir);
            let handle = app.handle().clone();
            let node = Node::new(
                local,
                identity,
                trust,
                ListenerConfig::default(),
                move |ev| match ev {
                    NodeEvent::TrustChanged => emit_devices(&handle),
                    other => {
                        let _ = handle.emit(EVT_PAIR, other);
                    }
                },
            )?;
            spawn_listener(node.clone());
            app.manage(AppState {
                node,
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
            remove_device,
            pair_device,
            pair_respond,
            forget_device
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
