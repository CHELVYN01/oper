# Arsitektur

```
┌──────────── Perangkat A ────────────┐        ┌──────────── Perangkat B ────────────┐
│ UI (Svelte)                         │        │ UI (Svelte)                         │
│   invoke("cmd") ▲ listen("event")   │        │                                     │
│ ────────────────┼────────────────── │        │                                     │
│ Core (Rust/Tauri)                   │  TCP   │ Core (Rust/Tauri)                   │
│   discovery ─ mDNS                  │ ◄────► │   listener :53317                   │
│   peers     ─ daftar & status       │  TLS   │   transfer engine                   │
│   transfer  ─ kirim/terima file     │        │                                     │
└─────────────────────────────────────┘        └─────────────────────────────────────┘
```

## Lapisan

| Lapisan | Lokasi | Tanggung jawab |
|---|---|---|
| UI | `src/routes`, `src/lib/components` | Tampilan, input user, popup Terima/Tolak |
| State UI | `src/lib/stores` | Daftar perangkat, percakapan (memori saja) |
| Bridge | `src-tauri/src/lib.rs` | `#[tauri::command]` (UI → Rust) & `emit` event (Rust → UI) |
| Perangkat | `src-tauri/src/device.rs` | Identitas lokal, port default |
| Discovery | `src-tauri/src/net/discovery.rs` | mDNS advertise/browse; peer manual |
| Protokol | `src-tauri/src/net/protocol.rs` | Enum `Message` (serde, tag `type`) |
| Frame | `src-tauri/src/net/frame.rs` | `[len][kind][payload]`, maks 4 MiB |
| Sesi | `src-tauri/src/net/session.rs` | `Node`: listener TLS 53317, handshake `hello`, cek trust, pairing |
| Identitas | `src-tauri/src/net/identity.rs` | Sertifikat perangkat + sidik jari |
| TLS | `src-tauri/src/net/tls.rs` | Config rustls (TLS 1.3 mutual) |
| Trust | `src-tauri/src/net/trust.rs` | `trusted_peers.json` + kode pairing |
| Sanitasi | `src-tauri/src/net/sanitize.rs` | Bersihkan teks dari jaringan |
| Transfer | `src-tauri/src/net/transfer.rs` | Offer/Accept, stream per chunk (tanpa batas), BLAKE3, batal; resume menyusul |

## Komunikasi UI ↔ Rust

- **Command** (UI memanggil) — *tambahkan di sini setiap command baru*:
  - `local_device() -> DeviceInfo`
  - `list_devices() -> Peer[]` (LAN + manual)
  - `add_device(input: string) -> Peer` (error = pesan siap tampil, bahasa Inggris)
  - `remove_device(id: string) -> bool`
- **Event** (Rust mengirim):
  - `devices://updated` — payload `Peer[]` (urut nama), dikirim setiap daftar berubah
  - rencana: `chat://message`, `transfer://offer`, `transfer://progress`, `transfer://done`
- Tipe TS cerminan struct Rust: `src/lib/types.ts`. State UI: `src/lib/stores/devices.svelte.ts`.

## Discovery (mDNS)

- Service `_oper._tcp.local.`, instance = ID perangkat, host = `oper-<id>.local.`
- TXT record: `id`, `name`, `os`, `ver`. Port = port listener.
- Perangkat sendiri disaring berdasarkan `id`.

## Perangkat manual

- `net/manual.rs`. Disimpan di `<app_data_dir>/manual_peers.json` (hanya alamat).
- id `manual:<host>:<port>`; `via` = `tailscale` bila 100.64.0.0/10, fd7a:115c:a1e0::/48, atau `*.ts.net`.
- Status: loop tiap 10 dtk, resolve + handshake `hello` (timeout 3 dtk). Online = lawannya app Oper;
  nama/OS/versi diambil dari `hello`.

## Alur kirim file (rencana)

1. A → B: `file_offer` (daftar nama + ukuran)
2. B memunculkan popup → user Terima/Tolak → `file_accept` / `file_reject`
3. A stream data biner → B tulis langsung ke `~/Downloads` (file `.part` dulu)
4. A → B: `file_done` + hash BLAKE3 → B verifikasi → rename `.part` → selesai

## Pairing & kepercayaan

- File di `app_data_dir`: `identity.crt.der`, `identity.key.der` (0600), `trusted_peers.json`.
- Command: `pair_device(id)` (async, selesai setelah kedua pihak menjawab), `pair_respond(peerId, accept)`,
  `forget_device(deviceId)`. Event `pair://event`: `pair_prompt {peer_id,name,code,incoming}`, `pair_done {peer_id,ok,reason}`.
- `Peer.paired` dihitung di `AppState::all_peers()` dari `trust.contains(device_id)`.
- UI: `stores/pairing.svelte.ts`, `components/PairDialog.svelte`.

## Chat

- Command `send_chat(deviceId, text, code) -> ts`. Event `chat://message` = `NodeEvent::Chat`.
- `AppState::addrs_of(device_id)` mengumpulkan alamat dari semua entri (LAN + manual) perangkat itu.
- `dedup_peers`: perangkat yang sama (device_id) tampil sekali, utamakan yang online, lalu entri manual.
- UI: chat terbuka bila perangkat terpilih `paired`. Riwayat per device_id, hanya di memori.

## Kirim file

- Command: `send_files(deviceId, paths) -> transferId`, `respond_offer(transfer, accept)`, `cancel_transfer(transfer)`.
- Event `transfer://event`: `file_offer`, `transfer_outgoing`, `transfer_progress` (maks 5×/dtk), `transfer_done {ok, reason, saved}`.
- Tujuan: `app.path().download_dir()` (`Node::set_download_dir`).
- UI: `chat.transfers` + item thread `kind: "transfer"`; `components/TransferCard.svelte`.
