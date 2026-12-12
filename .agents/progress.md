# Progress

> Diperbarui oleh agent setiap akhir sesi. Paling atas = paling baru.

## Status saat ini

**Tahap 1 — MVP Desktop (Fedora)** · sedang berjalan

## Berikutnya

- [ ] **Tambah perangkat manual** (IP / MagicDNS Tailscale)
- [ ] Listener TCP di port 53317 + handshake `hello`
- [ ] Pairing kode 6 digit + TLS
- [ ] Chat real-time
- [ ] Kirim file + kartu Accept/Decline + progress — streaming tanpa batas ukuran
- [ ] Verifikasi BLAKE3 per file, Cancel, cek ruang disk
- [ ] Terapkan desain FigCraft "OPER 2026" ke UI (teks bahasa Inggris)
- [ ] Tahap 1b (lihat PLAN.md §7): folder, resume, clipboard, kode, galeri, menu "+", overlay drop
- [ ] Script buka port `firewalld`

## Selesai

- [x] Discovery mDNS: advertise + browse `_oper._tcp.local.`, event `devices://updated`, sidebar perangkat
- [x] Setup project Tauri 2 + SvelteKit + Tailwind v4
- [x] Kerangka modul Rust (`device`, `error`, `net::{discovery, protocol}`)
- [x] Plugin dialog & notifikasi terpasang
- [x] UI awal: sidebar perangkat + info perangkat lokal

## Log sesi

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
