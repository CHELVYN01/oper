//! Oper core — peer-to-peer link for chat & files.

pub mod clipboard;
pub mod device;
pub mod error;
pub mod net;
#[cfg(desktop)]
pub mod tray;

use std::sync::{Arc, Mutex};

use device::DeviceInfo;
use net::discovery::{Discovery, Peer};
use net::identity::Identity;
use net::manual::{self, ManualPeers, Target};
use net::protocol::ChatFormat;
use net::session::{self, HandshakeError, ListenerConfig, Node, NodeEvent};
use net::trust::TrustStore;
use tauri::{AppHandle, Emitter, Manager};

/// Event to the UI when the device list changes. Payload: `Vec<Peer>` (LAN + manual).
pub const EVT_DEVICES_UPDATED: &str = "devices://updated";
/// Pairing event. Payload: `NodeEvent` (`pair_prompt` / `pair_done`).
pub const EVT_PAIR: &str = "pair://event";
/// Incoming chat. Payload: `NodeEvent::Chat`.
pub const EVT_CHAT: &str = "chat://message";
/// File transfers. Payload: `NodeEvent::{FileOffer, TransferOutgoing, TransferProgress,
/// TransferPaused, TransferResumed, TransferDone}`.
pub const EVT_TRANSFER: &str = "transfer://event";

struct AppState {
    node: Arc<Node>,
    discovery: Mutex<Option<Discovery>>,
    manual: Arc<ManualPeers>,
}

impl AppState {
    /// LAN devices (sorted by name), then manual devices, one entry per device.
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

    /// Without dedup (to find every address).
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

    /// Every known address for device `device_id` (LAN + manual).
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

/// One device can be seen over LAN and as a manual device. Show it once:
/// prefer the online one; if both are online, the later entry (manual — chosen
/// by the user and removable).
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

/// Check the status of one manual device; emit an event if it changed.
async fn probe_and_emit(app: &AppHandle, manual: &ManualPeers, target: &Target) {
    let Some(node) = app.try_state::<AppState>().map(|s| s.node.clone()) else {
        return;
    };
    let result = manual::probe(target, &node).await;
    if manual.set_status(target, result) {
        emit_devices(app);
    }
}

/// Open Oper's port (TLS). A bind failure (e.g. port in use) is only logged: discovery &
/// manual devices keep working, but other devices cannot connect to this one.
fn spawn_listener(node: Arc<Node>) {
    tauri::async_runtime::spawn(async move {
        let port = node.local.port;
        match session::bind(port).await {
            Ok(listener) => {
                eprintln!("[oper] listening (TLS) on port {port}");
                node.serve(listener).await;
            }
            Err(e) => eprintln!("[oper] failed to open port {port}: {e}"),
        }
    });
}

/// Background loop: probe all manual devices in parallel every `PROBE_INTERVAL`.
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

/// This device's info (header & pairing).
#[tauri::command]
fn local_device(state: tauri::State<'_, AppState>) -> DeviceInfo {
    state.node.local.clone()
}

/// This device's main LAN IP (shown in the UI). Uses a UDP `connect`, which only
/// asks the OS for a route — no packet is sent.
#[tauri::command]
fn local_ip() -> Option<String> {
    let s = std::net::UdpSocket::bind(("0.0.0.0", 0)).ok()?;
    s.connect(("192.0.2.1", 9)).ok()?; // TEST-NET-1, never contacted
    let ip = s.local_addr().ok()?.ip();
    (!ip.is_unspecified() && !ip.is_loopback()).then(|| ip.to_string())
}

/// Devices currently visible (LAN + manual).
#[tauri::command]
fn list_devices(state: tauri::State<'_, AppState>) -> Vec<Peer> {
    state.all_peers()
}

/// Add a manual device from user input (IP, `host:port`, MagicDNS name).
/// Its status is checked right away. Errors are display-ready messages (English).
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

/// Remove a manual device by id. `true` if something was removed.
#[tauri::command]
fn remove_device(app: AppHandle, id: String) -> bool {
    let removed = app.state::<AppState>().manual.remove(&id);
    if removed {
        emit_devices(&app);
    }
    removed
}

/// Start pairing with device `id` (from the list). Finishes when both sides
/// confirm the code, someone declines, or it times out. Returns the device name.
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
                // Not connected → try another address. Anything else is a final answer.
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

/// Send a chat to a trusted device. Returns the send time (ms).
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

/// Let the webview load (via the asset protocol, whose scope starts empty) exactly the photos it
/// shows as thumbnails: ones being sent as `media`, and ones just received. Nothing else.
fn allow_thumbnails(app: &AppHandle, ev: &NodeEvent) {
    let files: &[String] = match ev {
        NodeEvent::TransferOutgoing { local, .. } => local,
        NodeEvent::TransferDone {
            ok: true, saved, ..
        } => saved,
        _ => return,
    };
    let scope = app.asset_protocol_scope();
    for f in files {
        let path = std::path::Path::new(f);
        let image = path
            .file_name()
            .and_then(|n| n.to_str())
            .and_then(net::transfer::media_type)
            == Some(net::transfer::MediaType::Image);
        if image && path.is_file() {
            let _ = scope.allow_file(path);
        }
    }
}

/// Send files (local paths from the dialog / drag & drop) to a trusted device.
/// Returns immediately with the transfer id; progress via `transfer://event`.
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

/// Read the clipboard: text as-is, an image saved as a `.png` (named with `label`) ready to send.
#[tauri::command]
async fn read_clipboard(app: AppHandle, label: String) -> Result<clipboard::Clip, String> {
    use tauri_plugin_clipboard_manager::ClipboardExt;
    let cache = app.path().app_cache_dir().map_err(|e| e.to_string())?;
    tauri::async_runtime::spawn_blocking(move || {
        let cb = app.clipboard();
        if let Ok(img) = cb.read_image() {
            let dir = clipboard::dir(&cache).map_err(|e| e.to_string())?;
            return clipboard::save_png(&dir, &label, img.rgba(), img.width(), img.height())
                .map(clipboard::Clip::Image);
        }
        Ok(match cb.read_text() {
            Ok(text) if !text.is_empty() => clipboard::Clip::Text { text },
            _ => clipboard::Clip::Empty,
        })
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Save text that is too long for a chat message as a `.txt`, ready to send.
#[tauri::command]
async fn text_to_file(
    app: AppHandle,
    label: String,
    text: String,
) -> Result<clipboard::Pasted, String> {
    let cache = app.path().app_cache_dir().map_err(|e| e.to_string())?;
    tauri::async_runtime::spawn_blocking(move || {
        let dir = clipboard::dir(&cache).map_err(|e| e.to_string())?;
        clipboard::save_text(&dir, &label, &text)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Send a pasted file (from `read_clipboard` / `text_to_file`) as `kind: clipboard`.
/// Only files in Oper's own clipboard folder are accepted.
#[tauri::command]
async fn send_clipboard(app: AppHandle, device_id: String, path: String) -> Result<String, String> {
    let cache = app.path().app_cache_dir().map_err(|e| e.to_string())?;
    let path = std::path::PathBuf::from(path);
    if !clipboard::is_pasted(&cache, &path) {
        return Err("Not a pasted file".into());
    }
    let state = app.state::<AppState>();
    let node = state.node.clone();
    let addrs = state.addrs_of(&device_id).await;
    node.send_clipboard(&device_id, addrs, path)
        .await
        .map_err(|e| e.to_string())
}

/// Accept / Decline an incoming transfer.
#[tauri::command]
fn respond_offer(state: tauri::State<'_, AppState>, transfer: String, accept: bool) -> bool {
    state.node.respond_offer(&transfer, accept)
}

/// Cancel a transfer (incoming or outgoing).
#[tauri::command]
fn cancel_transfer(state: tauri::State<'_, AppState>, transfer: String) -> bool {
    state.node.cancel_transfer(&transfer)
}

/// Pause (`true`) or resume (`false`) a transfer from this side.
#[tauri::command]
fn pause_transfer(state: tauri::State<'_, AppState>, transfer: String, paused: bool) -> bool {
    state.node.set_paused(&transfer, paused)
}

/// The user's answer to a pairing prompt (codes match → `true`).
#[tauri::command]
fn pair_respond(state: tauri::State<'_, AppState>, peer_id: String, accept: bool) -> bool {
    state.node.respond(&peer_id, accept)
}

/// Quit Oper for real (the window's ✕ only hides it on desktop).
#[tauri::command]
fn quit_app(app: AppHandle) {
    app.exit(0);
}

/// Forget a trusted device (pairing required again).
#[tauri::command]
fn forget_device(state: tauri::State<'_, AppState>, device_id: String) -> bool {
    state.node.forget(&device_id)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let builder = tauri::Builder::default();
    // Opening Oper again shows the running copy. Skipped with `OPER_PORT`, which is how a second
    // copy is started on purpose for testing.
    #[cfg(desktop)]
    let builder = if std::env::var_os("OPER_PORT").is_none() {
        builder.plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            tray::show_main(app)
        }))
    } else {
        builder
    };
    #[cfg(desktop)]
    let builder = builder
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            Some(vec![tray::HIDDEN_ARG]),
        ))
        .on_window_event(tray::on_window_event);
    builder
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_clipboard_manager::init())
        .setup(|app| {
            if let Ok(cache) = app.path().app_cache_dir() {
                clipboard::clear(&cache);
            }
            let data_dir = app.path().app_data_dir()?;
            let local = DeviceInfo::local(&data_dir);
            let manual = Arc::new(ManualPeers::load(&data_dir));

            let handle = app.handle().clone();
            let discovery = match Discovery::start(&local, move |_| emit_devices(&handle)) {
                Ok(d) => Some(d),
                Err(e) => {
                    eprintln!("[oper] discovery failed to start: {e}");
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
                    t @ (NodeEvent::TransferOutgoing { .. } | NodeEvent::TransferDone { .. }) => {
                        allow_thumbnails(&handle, &t);
                        let _ = handle.emit(EVT_TRANSFER, t);
                    }
                    t @ (NodeEvent::FileOffer { .. }
                    | NodeEvent::TransferProgress { .. }
                    | NodeEvent::TransferPaused { .. }
                    | NodeEvent::TransferResumed { .. }) => {
                        let _ = handle.emit(EVT_TRANSFER, t);
                    }
                    other => {
                        let _ = handle.emit(EVT_PAIR, other);
                    }
                },
            )?;
            // Incoming files go straight to Downloads (fallback: the app data folder).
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

            // The window starts hidden (config) so a login start never flashes it.
            #[cfg(desktop)]
            {
                if let Err(e) = tray::setup(app) {
                    eprintln!("[oper] tray icon unavailable: {e}");
                }
                if !tray::start_hidden(std::env::args()) {
                    tray::show_main(app.handle());
                }
            }
            #[cfg(mobile)]
            if let Some(w) = app.get_webview_window("main") {
                let _ = w.show();
            }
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
            read_clipboard,
            text_to_file,
            send_clipboard,
            respond_offer,
            cancel_transfer,
            pause_transfer,
            quit_app
        ])
        .build(tauri::generate_context!())
        .expect("failed to build Oper")
        .run(|app, event| {
            // macOS: clicking the Dock icon brings the hidden window back.
            #[cfg(target_os = "macos")]
            if let tauri::RunEvent::Reopen { .. } = event {
                tray::show_main(app);
            }
            // Say goodbye on the network when the app closes. Take the handle first, release the lock,
            // then drop — so discovery callbacks don't wait on this lock.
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
