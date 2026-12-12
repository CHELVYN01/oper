# Architecture

```
┌───────────── Device A ──────────────┐        ┌───────────── Device B ──────────────┐
│ UI (Svelte)                         │        │ UI (Svelte)                         │
│   invoke("cmd") ▲ listen("event")   │        │                                     │
│ ────────────────┼────────────────── │        │                                     │
│ Core (Rust/Tauri)                   │  TCP   │ Core (Rust/Tauri)                   │
│   discovery ─ mDNS                  │ ◄────► │   listener :53317                   │
│   peers     ─ list & status         │  TLS   │   transfer engine                   │
│   transfer  ─ send/receive files    │        │                                     │
└─────────────────────────────────────┘        └─────────────────────────────────────┘
```

## Layers

| Layer | Location | Responsibility |
|---|---|---|
| UI | `src/routes`, `src/lib/components` | Screens, user input, Accept/Decline cards |
| UI state | `src/lib/stores` | Device list, conversations (memory only) |
| Bridge | `src-tauri/src/lib.rs` | `#[tauri::command]` (UI → Rust) & `emit` events (Rust → UI) |
| Device | `src-tauri/src/device.rs` | Local identity, default port, friendly name |
| Discovery | `src-tauri/src/net/discovery.rs` | mDNS advertise/browse |
| Manual devices | `src-tauri/src/net/manual.rs` | IP / host / MagicDNS targets + status checks |
| Protocol | `src-tauri/src/net/protocol.rs` | `Message` enum (serde, tag `type`) |
| Frame | `src-tauri/src/net/frame.rs` | `[len][kind][payload]`, max 4 MiB |
| Session | `src-tauri/src/net/session.rs` | `Node`: TLS listener on 53317, `hello` handshake, trust check, pairing, chat sessions |
| Identity | `src-tauri/src/net/identity.rs` | Device certificate + fingerprint |
| TLS | `src-tauri/src/net/tls.rs` | rustls config (mutual TLS 1.3) |
| Trust | `src-tauri/src/net/trust.rs` | `trusted_peers.json` + pairing code |
| Sanitize | `src-tauri/src/net/sanitize.rs` | Cleans text from the network |
| Transfer | `src-tauri/src/net/transfer.rs` | Offer/Accept, chunked streaming (no size limit), BLAKE3, cancel, pause/resume, reconnect & resume after a dropped connection (10 min window) |

## UI ↔ Rust communication

- **Commands** (called by the UI) — *add every new command here*:
  - `local_device() -> DeviceInfo`, `local_ip() -> string | null`
  - `list_devices() -> Peer[]` (LAN + manual)
  - `add_device(input) -> Peer` (error = display-ready English message), `remove_device(id) -> bool`
  - `pair_device(id) -> name`, `pair_respond(peerId, accept)`, `forget_device(deviceId)`
  - `send_chat(deviceId, text, code) -> ts`
  - `send_files(deviceId, paths) -> transferId`, `respond_offer(transfer, accept)`, `cancel_transfer(transfer)`
- **Events** (sent by Rust):
  - `devices://updated` — payload `Peer[]` (sorted by name), sent whenever the list changes
  - `pair://event` — `pair_prompt {peer_id, name, code, incoming}`, `pair_done {peer_id, ok, reason}`
  - `chat://message` — `NodeEvent::Chat`
  - `transfer://event` — `file_offer`, `transfer_outgoing`, `transfer_progress` (max 5×/s), `transfer_done {ok, reason, saved}`
- TS mirrors of Rust structs: `src/lib/types.ts`. Stores: `devices`, `pairing`, `chat` in `src/lib/stores/`.

## Discovery (mDNS)

- Service `_oper._tcp.local.`, instance = device ID, host = `oper-<id>.local.`
- TXT record: `id`, `name`, `os`, `ver`. Port = listener port.
- The device's own entry is filtered out by `id`.

## Manual devices

- `net/manual.rs`. Stored in `<app_data_dir>/manual_peers.json` (addresses only).
- id `manual:<host>:<port>`; `via` = `tailscale` for 100.64.0.0/10, fd7a:115c:a1e0::/48, or `*.ts.net`.
- Status: loop every 10 s, resolve + `hello` handshake (3 s timeout). Online = the peer is the Oper app;
  name/OS/version come from its `hello`.

## Pairing & trust

- Files in `app_data_dir`: `identity.crt.der`, `identity.key.der` (0600), `trusted_peers.json`.
- `Peer.paired` is computed in `AppState::all_peers()` from `trust.contains(device_id)`.
- UI: `stores/pairing.svelte.ts`, `components/PairDialog.svelte`, `components/PeerPanel.svelte`.

## Chat

- `AppState::addrs_of(device_id)` collects addresses from every entry (LAN + manual) of that device.
- `dedup_peers`: the same device (device_id) is shown once, preferring the online entry, then the manual one.
- UI: the chat opens when the selected device is `paired`. History per device_id, memory only.

## File transfer

- Destination: `app.path().download_dir()` (`Node::set_download_dir`).
- UI: `chat.transfers` + thread items with `kind: "transfer"`; `components/TransferCard.svelte`.
- Flow details: `.agents/protocol.md` → *File transfer*.

## Screens

- `Home.svelte` (no device selected): hero, nearby devices, device grid, add-remote bar. Always fits one window.
- `Sidebar.svelte` + `ChatView.svelte` (paired device) or `PeerPanel.svelte` (unpaired/offline).
- `PairDialog.svelte` on top of everything.
