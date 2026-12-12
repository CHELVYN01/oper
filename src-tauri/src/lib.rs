//! Oper core — penghubung peer-to-peer untuk chat & file.

pub mod device;
pub mod error;
pub mod net;

use std::sync::{Arc, Mutex};

use device::DeviceInfo;
use net::discovery::{Discovery, Peer};
use net::identity::Identity;
use net::manual::{self, ManualPeers, Target};
use net::protocol::ChatFormat;
use net::session::{self, HandshakeError, ListenerConfig, Node, NodeEvent};
use net::trust::TrustStore;
use tauri::{AppHandle, Emitter, Manager};

/// Event ke UI saat daftar perangkat berubah. Payload: `Vec<Peer>` (LAN + manual).
pub const EVT_DEVICES_UPDATED: &str = "devices://updated";
/// Event pairing. Payload: `NodeEvent` (`pair_prompt` / `pair_done`).
pub const EVT_PAIR: &str = "pair://event";
/// Chat masuk. Payload: `NodeEvent::Chat`.
pub const EVT_CHAT: &str = "chat://message";
/// Kiriman file. Payload: `NodeEvent::{FileOffer, TransferOutgoing, TransferProgress, TransferDone}`.
pub const EVT_TRANSFER: &str = "transfer://event";

struct AppState {
    node: Arc<Node>,
    discovery: Mutex<Option<Discovery>>,
    manual: Arc<ManualPeers>,
}

impl AppState {
    /// Perangkat LAN (urut nama) lalu perangkat manual, satu entri per perangkat.
    fn all_peers(&self) -> Vec<Peer> {
        let mut peers = self.discovery_and_manual();
        for p in &mut peers {
            p.paired = p
                .device_id
                .as_deref()
                .is_some_and(|id| self.node.trust.contains(id));
        }
        dedup_peers(peers)
    }

    /// Tanpa dedup (untuk mencari semua alamat).
    fn discovery_and_manual(&self) -> Vec<Peer> {
        let mut peers = self
            .discovery
            .lock()
            .ok()
            .and_then(|d| d.as_ref().map(Discovery::peers))
            .unwrap_or_default();
        peers.extend(self.manual.peers());
        peers
    }

    /// Semua alamat yang dikenal untuk perangkat `device_id` (LAN + manual).
    async fn addrs_of(&self, device_id: &str) -> Vec<std::net::SocketAddr> {
        let mut candidates = self.discovery_and_manual();
        candidates.retain(|p| p.device_id.as_deref() == Some(device_id));
        let mut out: Vec<std::net::SocketAddr> = Vec::new();
        for p in candidates {
            for host in p.addrs.iter().take(8) {
                if let Ok(it) = tokio::net::lookup_host((host.as_str(), p.port)).await {
                    for a in it.take(4) {
                        if !out.contains(&a) {
                            out.push(a);
                        }
                    }
                }
            }
        }
        out
    }
}

/// Satu perangkat bisa terlihat lewat LAN dan sebagai perangkat manual. Tampilkan sekali:
/// pilih yang online; bila sama-sama online, entri yang datang belakangan (manual —
/// dipilih user dan bisa dihapus).
fn dedup_peers(peers: Vec<Peer>) -> Vec<Peer> {
    let mut out: Vec<Peer> = Vec::with_capacity(peers.len());
    for p in peers {
        let dup = p
            .device_id
            .as_ref()
            .and_then(|id| out.iter().position(|q| q.device_id.as_ref() == Some(id)));
        match dup {
            Some(i) if p.online || !out[i].online => out[i] = p,
            Some(_) => {}
            None => out.push(p),
        }
    }
    out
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

/// IP LAN utama perangkat ini (untuk ditampilkan di UI). Memakai `connect` UDP yang hanya
/// memilih rute di OS — tidak ada paket yang dikirim.
#[tauri::command]
fn local_ip() -> Option<String> {
    let s = std::net::UdpSocket::bind(("0.0.0.0", 0)).ok()?;
    s.connect(("192.0.2.1", 9)).ok()?; // TEST-NET-1, tidak pernah dihubungi
    let ip = s.local_addr().ok()?.ip();
    (!ip.is_unspecified() && !ip.is_loopback()).then(|| ip.to_string())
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

/// Kirim chat ke perangkat tepercaya. Mengembalikan waktu kirim (ms).
#[tauri::command]
async fn send_chat(
    app: AppHandle,
    device_id: String,
    text: String,
    code: bool,
) -> Result<i64, String> {
    let state = app.state::<AppState>();
    let node = state.node.clone();
    let addrs = state.addrs_of(&device_id).await;
    let format = if code {
        ChatFormat::Code
    } else {
        ChatFormat::Text
    };
    node.send_chat(&device_id, &addrs, text, format)
        .await
        .map_err(|e| e.to_string())
}

/// Kirim file (path lokal dari dialog / drag & drop) ke perangkat tepercaya.
/// Kembali segera dengan id transfer; progres lewat `transfer://event`.
#[tauri::command]
async fn send_files(
    app: AppHandle,
    device_id: String,
    paths: Vec<String>,
) -> Result<String, String> {
    let state = app.state::<AppState>();
    let node = state.node.clone();
    let addrs = state.addrs_of(&device_id).await;
    let paths = paths.into_iter().map(std::path::PathBuf::from).collect();
    node.send_files(&device_id, addrs, paths)
        .await
        .map_err(|e| e.to_string())
}

/// Accept / Decline kiriman masuk.
#[tauri::command]
fn respond_offer(state: tauri::State<'_, AppState>, transfer: String, accept: bool) -> bool {
    state.node.respond_offer(&transfer, accept)
}

/// Batalkan transfer (masuk atau keluar).
#[tauri::command]
fn cancel_transfer(state: tauri::State<'_, AppState>, transfer: String) -> bool {
    state.node.cancel_transfer(&transfer)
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
                    chat @ NodeEvent::Chat { .. } => {
                        let _ = handle.emit(EVT_CHAT, chat);
                    }
                    t @ (NodeEvent::FileOffer { .. }
                    | NodeEvent::TransferOutgoing { .. }
                    | NodeEvent::TransferProgress { .. }
                    | NodeEvent::TransferDone { .. }) => {
                        let _ = handle.emit(EVT_TRANSFER, t);
                    }
                    other => {
                        let _ = handle.emit(EVT_PAIR, other);
                    }
                },
            )?;
            // File masuk langsung ke folder Downloads (cadangan: folder data app).
            let downloads = app
                .path()
                .download_dir()
                .unwrap_or_else(|_| data_dir.join("downloads"));
            node.set_download_dir(downloads);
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
            local_ip,
            list_devices,
            add_device,
            remove_device,
            pair_device,
            pair_respond,
            forget_device,
            send_chat,
            send_files,
            respond_offer,
            cancel_transfer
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

#[cfg(test)]
mod tests {
    use super::*;
    use net::discovery::Via;

    fn peer(id: &str, dev: &str, via: Via, online: bool) -> Peer {
        Peer {
            id: id.into(),
            name: "B".into(),
            os: "linux".into(),
            version: "0".into(),
            addrs: vec![],
            port: 1,
            via,
            online,
            device_id: Some(dev.into()),
            paired: false,
        }
    }

    #[test]
    fn same_device_shown_once() {
        let lan = peer("d1", "d1", Via::Lan, true);
        let manual_on = peer("manual:a:1", "d1", Via::Manual, true);
        let manual_off = peer("manual:a:1", "d1", Via::Manual, false);
        let other = peer("d2", "d2", Via::Lan, true);

        let out = dedup_peers(vec![lan.clone(), other, manual_on]);
        let ids: Vec<_> = out.iter().map(|p| p.id.as_str()).collect();
        assert_eq!(ids, ["manual:a:1", "d2"]);

        let out = dedup_peers(vec![lan, manual_off]);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].id, "d1");
    }
}
