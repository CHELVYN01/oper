# Progress

> Diperbarui oleh agent setiap akhir sesi. Paling atas = paling baru.

## Status saat ini

**Tahap 1 — MVP Desktop (Fedora)** · sedang berjalan

## Berikutnya

- [ ] **Pairing kode 6 digit + TLS** ← berikutnya
- [ ] Chat real-time
- [ ] Kirim file + kartu Accept/Decline + progress — streaming tanpa batas ukuran
- [ ] Verifikasi BLAKE3 per file, Cancel, cek ruang disk
- [ ] Terapkan desain FigCraft "OPER 2026" ke UI (teks bahasa Inggris)
- [ ] Tahap 1b (lihat PLAN.md §7): folder, resume, clipboard, kode, galeri, menu "+", overlay drop
- [ ] Script buka port `firewalld`

## Selesai

- [x] Listener TCP 53317 + framing `[len][kind][payload]` (maks 4 MiB) + handshake `hello` (proto, timeout 5 dtk, maks 64 koneksi)
- [x] Tambah perangkat manual (IP, `host:port`, `[v6]:port`, MagicDNS) + cek status online tiap 10 dtk
- [x] Discovery mDNS: advertise + browse `_oper._tcp.local.`, event `devices://updated`, sidebar perangkat
- [x] Setup project Tauri 2 + SvelteKit + Tailwind v4
- [x] Kerangka modul Rust (`device`, `error`, `net::{discovery, protocol}`)
- [x] Plugin dialog & notifikasi terpasang
- [x] UI awal: sidebar perangkat + info perangkat lokal

## Log sesi

### 2026-12-12 — listener + handshake `hello` (branch `feat/listener-hello`, di atas #6)
- `net/frame.rs`: framing biner, panjang dicek sebelum alokasi, `kind` divalidasi.
- `net/session.rs`: `serve()` (Semaphore 64, timeout 5 dtk), `accept_handshake`/`connect_handshake`,
  `validate_hello` (proto, self-connection, sanitasi), `hello()` untuk klien.
- `net/sanitize.rs`: `clean()` dipindah dari discovery, dipakai mDNS & `hello`.
- `Message::Hello` + field `proto`; `PROTOCOL_VERSION = 1`.
- Perangkat manual: online = handshake berhasil; nama/OS/versi diisi dari `hello`.
- App membuka port 53317 saat start (`spawn_listener`); gagal bind hanya dicatat.
- `fake_peer` kini menjalankan listener Oper sungguhan di 53399.
- Pentest +8 tes socket asli (total 19), dijalankan 8× tanpa flaky. Uji manual ke app asli:
  klien Python dapat `hello`, prefix 4 GB ditolak & tercatat di log.

### 2026-12-12 — tambah perangkat manual (branch `feat/manual-devices`)
- `net/manual.rs`: `Target::parse` (validasi ketat), `via()` deteksi Tailscale (100.64.0.0/10,
  fd7a:115c:a1e0::/48, `*.ts.net`), `probe()` resolve + TCP connect (timeout 3 dtk),
  `ManualPeers` disimpan di `<app_data_dir>/manual_peers.json` (maks 64, entri tak valid dibuang).
- `Peer` kini punya `via: Via` (lan/manual/tailscale) dan `online: bool`.
- `lib.rs`: command `add_device`, `remove_device`; loop cek status paralel tiap 10 dtk;
  event `devices://updated` berisi LAN + manual.
- UI: `AddDevice.svelte` (form + error), status online/offline, tombol hapus; teks UI → Inggris.
- Pentest: 3 tes input manual (URL/injeksi/path, host kepanjangan, spoofing unicode).
- `fake_peer` membuka TCP 53399 → uji manual `127.0.0.1:53399`.
- Migrasi SvelteKit 3 dirapikan: `#lib` subpath imports (dengan ekstensi `.ts`), `tsconfig` extends
  `$app/tsconfig`. Ini memperbaiki CI di `main` yang gagal karena `.svelte-kit/tsconfig.json` tidak ada lagi.
- Catatan: status "online" = port bisa dijangkau. Selama listener belum ada, perangkat Oper asli tampil offline.

### 2026-12-12 — GitHub publik + pentest
- Repo publik `CHELVYN01/oper`; `main` dilindungi ruleset (hanya lewat PR, hanya pemilik yang bisa merge).
- Hardening mDNS: `id` wajib UUID, nama ≤ 64 karakter, karakter kontrol/bidi dibuang.
- `tests/pentest.rs` (8 tes), `docs/security/pentest-plan.md`, `SECURITY.md`.
- Workflow `CI` + `Security` (pentest, cargo audit, npm audit, gitleaks, CodeQL), Dependabot, CODEOWNERS.
- Upgrade SvelteKit 3 + adapter-static 4 (menutup advisory high di Kit 2): config pindah ke
  `vite.config.js` (`svelte.config.js` dihapus), alias `$lib` dideklarasikan eksplisit.

### 2026-12-12 — desain & "kirim apa aja"
- Desain dibuat langsung di FigCraft (`~/Proyek/OPER.figcraft`, halaman "OPER 2026"): Home, Chat,
  Chat — Anything, Chat — Attach, Chat — Drop. Akses agent: `figcraft --control 47800` + `figcraft-cli mcp --attach 47800`.
- PLAN.md: §5 Kirim Apa Aja (tanpa batas), §6 Rancangan UI → FigCraft, Tahap 1b baru.
- Protokol diperluas (`protocol.md` + `protocol.rs`): `format` chat, `kind`/`entries`/`total`, `resume_from`,
  `reason`, pause/resume/cancel, `CHUNK_SIZE` 1 MiB. Tes serde ditambah.

### 2026-12-12 — discovery mDNS
- `device.rs`: ID perangkat tetap (UUID di `<app_data_dir>/device_id`); override `OPER_NAME`, `OPER_PORT`.
- `net/discovery.rs`: `Discovery::start(local, on_change)` tanpa ketergantungan Tauri; pamit (unregister) saat drop/exit.
  Peer tanpa `id` di TXT atau tanpa IP yang bisa dipakai diabaikan (mDNS kadang resolve sebelum alamat ada).
- `lib.rs`: `AppState`, command `list_devices`, event `devices://updated`.
- UI: `lib/types.ts`, `lib/stores/devices.svelte.ts`, `DeviceList.svelte`, detail perangkat terpilih.
- Uji: `cargo run --example fake_peer -- "Nama"` (tekan Enter untuk pamit) — terverifikasi app ↔ fake_peer
  dan fake_peer ↔ fake_peer saling terlihat & hilang saat pamit di satu mesin.
- Belum diuji di dua laptop fisik (perlu firewall: port 53317/tcp + service mdns).

### 2026-12-12 — setup awal
- Scaffold project, konfigurasi Tailwind & jendela, dependensi Rust (`tokio`, `mdns-sd`, `blake3`, `uuid`, …).
- File konteks agent dibuat (`AGENTS.md`, `CLAUDE.md`, `.agents/`).
- Catatan: warning "unused dependency" untuk `mdns-sd` & `blake3` wajar sampai dipakai.
