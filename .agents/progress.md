# Progress

> Diperbarui oleh agent setiap akhir sesi. Paling atas = paling baru.

## Status saat ini

**Tahap 1 — MVP Desktop (Fedora)** · sedang berjalan

## Berikutnya

- [x] Terapkan desain FigCraft "OPER 2026" ke UI (teks bahasa Inggris)
- [x] Script firewall Linux
- [ ] **Tahap 2: uji lintas OS** ← berikutnya (user, pakai `docs/testing/cross-os.md`)
- [ ] Tahap 1b (lihat PLAN.md §7): folder, resume, clipboard, galeri; kecepatan/ETA di progres

## Selesai

- [x] Script firewall Linux (firewalld + ufw), dicek shellcheck di CI
- [x] Kirim file tanpa batas ukuran: Accept/Decline, progress, Cancel, cek ruang disk, BLAKE3, drag & drop + 📎
- [x] Chat real-time: sesi TLS persisten dua arah, mode kode, unread badge, riwayat di memori; perangkat ganda (LAN + manual) tampil sekali
- [x] Pairing kode 6 digit + TLS 1.3 mutual (aws-lc-rs, X25519MLKEM768), sertifikat dipin, konfirmasi kedua user
- [x] Listener TCP 53317 + framing `[len][kind][payload]` (maks 4 MiB) + handshake `hello` (proto, timeout 5 dtk, maks 64 koneksi)
- [x] Tambah perangkat manual (IP, `host:port`, `[v6]:port`, MagicDNS) + cek status online tiap 10 dtk
- [x] Discovery mDNS: advertise + browse `_oper._tcp.local.`, event `devices://updated`, sidebar perangkat
- [x] Setup project Tauri 2 + SvelteKit + Tailwind v4
- [x] Kerangka modul Rust (`device`, `error`, `net::{discovery, protocol}`)
- [x] Plugin dialog & notifikasi terpasang
- [x] UI awal: sidebar perangkat + info perangkat lokal

## Log sesi

### 2026-12-12 — persiapan uji lintas OS (branch `feat/cross-os`)
- Dibahas: mode Hidden / kode perangkat / Tailscale-only → **ditolak user** (terlalu rumit untuk orang awam).
- `device.rs`: `friendly_name` (buang domain dari hostname; `CJs-MacBook-Air.local` → `CJs-MacBook-Air`).
- `docs/testing/cross-os.md`: persiapan per OS + 14 uji per pasangan perangkat.
- PLAN: build Windows/macOS dicentang (PR #13); potongan kode & menu "+"/overlay dicentang.

### 2026-12-12 — logo Swoosh (branch `feat/logo-swoosh`)
- 3 konsep (Pass, Swoosh, Peer) → user memilih **Swoosh**. Sumber: `design/logo/oper-icon.svg` (penuh),
  `oper-app-icon.svg` (dengan margin, untuk ikon app), `oper-mark.svg` (bentuk saja).
- Semua ikon di `src-tauri/icons/` dibuat ulang (`npx tauri icon design/logo/oper-app-icon.svg`), termasuk Android/iOS.
- UI: logo di samping "OPER" (Home & sidebar); favicon SVG; file template (svelte/tauri/vite.svg) dihapus.

### 2026-12-12 — tampilkan alamat perangkat ini (branch `feat/show-own-address`)
- `AddDevice.svelte`: baris "This device: `<ip>:<port>`" + tombol Copy (Home & sidebar), supaya user tahu
  apa yang diketik di perangkat lain tanpa Tailscale. Port selalu ikut karena bisa bukan 53317 (`OPER_PORT`).
- Header Home: `LAN <ip>` → `LAN <ip>:<port>`.
- Catatan uji: peer di port 53399 = `fake_peer`, bukan app asli.

### 2026-12-12 — desain "OPER 2026" diterapkan (branch `feat/ui-oper-2026`)
- Tema terang dari FigCraft: token warna di `app.css` (`brand`, `surface`, `line`, `ink`, …) + utilitas `label`
  (mono kapital). Font Jost/Inter/JetBrains Mono dari `@fontsource` (offline).
- Layar baru: `Home.svelte` (hero, kartu "Nearby devices", grid perangkat, drop zone, tambah remote),
  `Sidebar.svelte` (pengganti `DeviceList`), `PeerPanel.svelte` (belum dipairing/offline), `Swoosh.svelte`.
- `ChatView`: header besar + Info/Forget, bubble merah/abu, kartu kode hitam + Copy, menu "+" (File, Code snippet),
  overlay drop pink. `TransferCard`: tile ekstensi, kartu tawaran ber-border hitam. `PairDialog` versi terang.
- Drop file di Home → disimpan, lalu klik perangkat paired untuk mengirim.
- Responsif 720 px → layar lebar: Home dua kolom mulai 1180 px (breakpoint `wide`), di bawahnya bertumpuk;
  sidebar chat 240 px di bawah `lg`. Dicek screenshot 720×480, 1000×680, 1180×760, 1440×1024.
- Command baru `local_ip` (IP LAN untuk status; UDP connect tanpa kirim paket).
- Diverifikasi dengan screenshot Firefox headless + mock Tauri (Home, Chat, menu, drop, pairing).
  Belum diklik langsung di app asli.

### 2026-12-12 — script firewall (branch `feat/firewall-script`)
- `scripts/firewall-linux.sh`: default cek saja; `--apply` membuat service firewalld `oper`
  (port dari `OPER_PORT`, ganti port lama) + `mdns` di zona default; `--remove` menghapus service `oper`.
  Dukung `ufw`. Validasi `OPER_PORT` (angka 1–65535).
- Laptop user: zona `FedoraWorkstation` sudah membuka 1025–65535 → Oper & mDNS sudah terbuka.
- Diuji: mode cek di laptop asli; apply/ulang/ganti port/remove dengan `firewall-cmd` tiruan (zona `public`).
- CI: langkah `shellcheck scripts/*.sh`.

### 2026-12-12 — kirim file (branch `feat/file-transfer`)
- `net/transfer.rs`: `sanitize_path`, `validate_offer`, `receive_offer`/`receive_files` (penerima),
  `send_files`/`send_task`/`stream_files` (pengirim), `respond_offer`, `cancel_transfer`.
- Koneksi TLS terpisah per transfer; server memilih sesi chat vs transfer dari pesan pertama.
- Pesan baru `transfer_complete`. `ListenerConfig.offer_timeout` (5 mnt). Downloads = folder unduhan OS.
- Dep: `blake3` (lagi), `fs4` (ruang disk).
- UI: `TransferCard.svelte`, 📎 (dialog), drag & drop + overlay, "Show in folder" (tanpa izin buka file).
- `fake_peer` menerima file otomatis ke `<tmp>/oper-fake-<nama>/downloads`.
- Tes: unit 40 (termasuk kirim 3 MB + file kosong + nama bentrok), pentest 36 (8× tanpa flaky).

### 2026-12-12 — chat real-time (branch `feat/chat`)
- `Node`: `sessions` (per device_id), `send_chat` (pakai sesi atau sambung ulang), `is_connected`,
  `start_session`/`run_session` (writer dari antrean mpsc + reader). Server masuk sesi setelah trust cocok.
- Batas: 64K karakter, 30 pesan/dtk, karakter kontrol dibuang (`clean_chat`), ts pengirim diabaikan.
- `send_chat` command + event `chat://message`. `dedup_peers`: satu entri per device_id.
- UI: `stores/chat.svelte.ts` (memori, maks 1000/perangkat), `components/ChatView.svelte`
  (Enter kirim, Shift+Enter baris baru, mode kode `</>` dengan Ctrl+Enter), badge unread.
- `fake_peer` = bot echo.
- Tes: unit 34, pentest 27 (6× tanpa flaky).

### 2026-12-12 — pairing + TLS (branch `feat/pairing-tls`)
- `net/identity.rs`: sertifikat ECDSA P-256 self-signed per perangkat (`identity.{crt,key}.der`, kunci 0600),
  sidik jari SHA-256; file rusak → dibuat ulang.
- `net/tls.rs`: hanya TLS 1.3, sertifikat wajib kedua sisi; verifier memeriksa tanda tangan, kepercayaan di `trust`.
- `net/trust.rs`: `trusted_peers.json` (id, nama, sidik jari), `pairing_code()` dari kedua sidik jari.
- `net/session.rs`: `Node` (identitas + trust + pairing yang menunggu user), `probe`, `pair`, `serve`, `respond`, `forget`.
- `pair_request` tanpa field `code` (kode tidak pernah lewat jaringan).
- `Peer` + `device_id`, `paired`. Command `pair_device`, `pair_respond`, `forget_device`; event `pair://event`.
- UI: tombol **Pair**, dialog kode 6 digit (Codes match / Cancel), 🔒 paired, "Forget this device".
- `fake_peer`: node TLS sungguhan, prompt pairing disetujui otomatis (kode dicetak di terminal).
- `blake3` dihapus sementara (belum dipakai); dipasang lagi saat transfer file.
- Pentest 19 → 23 tes (10× tanpa flaky). Uji ke app asli dengan openssl: TLS 1.3 + X25519MLKEM768, TLS 1.2 & tanpa sertifikat ditolak.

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
