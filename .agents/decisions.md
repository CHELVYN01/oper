# Keputusan (ADR ringkas)

Format: tanggal · keputusan · alasan. Jangan dibuka ulang tanpa persetujuan user.

| Tanggal | Keputusan | Alasan |
|---|---|---|
| 2026-12-12 | Peer-to-peer tanpa server pusat & tanpa database | App hanya penghubung; tidak perlu menyimpan apa pun |
| 2026-12-12 | Tauri 2 (Rust) + SvelteKit + Tailwind v4 | Satu codebase untuk Fedora/Windows/macOS/Android, ringan |
| 2026-12-12 | File masuk selalu konfirmasi Terima/Tolak | Pilihan user, keamanan |
| 2026-12-12 | Discovery: mDNS di LAN; peer manual/MagicDNS untuk Tailscale | mDNS tidak menyeberang tailnet |
| 2026-12-12 | Port default 53317/tcp | Bisa diubah; dicatat di sini bila berganti |
| 2026-12-12 | Pairing kode 6 digit, lalu TLS | Cegah perangkat asing di WiFi yang sama |
| 2026-12-12 | iOS di luar cakupan | Butuh Mac + Apple Developer |
| 2026-12-12 | Nama sementara "Oper" | Belum final |
| 2026-12-12 | ID perangkat = UUID v4 tetap di `app_data_dir/device_id` | Nama host bisa sama; ID dipakai untuk instance mDNS & pairing |
| 2026-12-12 | `net::discovery` tidak bergantung pada Tauri (callback) | Bisa dites/dipakai dari example & nanti CLI |
| 2026-12-12 | **Kirim apa aja, tanpa batas ukuran**: streaming chunk 1 MiB ke `.part`, resume, folder, clipboard, kode | Permintaan user; P2P tanpa server memungkinkan |
| 2026-12-12 | Desain final di FigCraft `~/Proyek/OPER.figcraft` halaman "OPER 2026"; UI berbahasa Inggris | Dipilih user |
| 2026-12-12 | Gaya: editorial/Swiss + bento, tanpa animasi; merah `#FF3030`, URW Gothic → Jost di app | Dipilih user |
| 2026-12-12 | Repo publik `CHELVYN01/oper`, `main` hanya via PR & hanya pemilik yang merge | Permintaan user |
| 2026-12-12 | Pentest otomatis di CI (`tests/pentest.rs` + audit + gitleaks + CodeQL) | Permintaan user |
| 2026-12-12 | SvelteKit 3 (config di `vite.config.js`, `#lib` subpath imports, tsconfig extends `$app/tsconfig`) | Advisory high di Kit 2 |
| 2026-12-12 | Frame `[u32 len][u8 kind][payload]`, maks 4 MiB; kompatibilitas lewat `hello.proto` | Batas sebelum alokasi (anti-DoS); data file tanpa base64 |
| 2026-12-12 | Handshake timeout 5 dtk, maks 64 koneksi, `hello` wajib pertama | Anti-slowloris / flood / lompat handshake |
| 2026-12-12 | TLS: `rustls` + `tokio-rustls` + `rcgen`, backend **aws-lc-rs**, hanya TLS 1.3 | `ring` deprecated di rustls 0.23.48 (tanpa post-quantum); aws-lc-rs memberi X25519MLKEM768 |
| 2026-12-12 | Sertifikat self-signed per perangkat, kepercayaan = sidik jari yang dipin saat pairing (bukan CA) | Tanpa server pusat; seperti SSH known_hosts tapi dengan kode verifikasi |
| 2026-12-12 | Pairing = perbandingan kode 6 digit dari kedua sidik jari, **kedua user wajib konfirmasi**; kode tidak dikirim | Melawan MITM saat pairing pertama |
| 2026-12-12 | Sesi = koneksi TLS persisten per perangkat, dua arah; sambung ulang otomatis saat kirim | Pesan masuk seketika tanpa polling; tidak perlu dua listener |
| 2026-12-12 | Waktu pesan = waktu terima lokal; chat maks 64K karakter, 30 pesan/dtk | Jam pengirim tidak dipercaya; teks lebih panjang jadi file (Tahap 1b) |
| 2026-12-12 | Satu koneksi TLS per transfer file, terpisah dari sesi chat | File besar tidak menahan chat; batal = tutup koneksi |
| 2026-12-12 | `.part` tersembunyi di Downloads, rename setelah BLAKE3 cocok; `transfer_complete` sebagai konfirmasi akhir | Tidak ada file setengah jadi bernama asli; pengirim tahu pasti berhasil |
| 2026-12-12 | `fs4` untuk cek ruang disk (lintas OS), sisa minimal 64 MiB | Kecil, tanpa libc khusus |
| 2026-12-12 | UI hanya "Show in folder", tidak bisa membuka file kiriman | Cegah file berbahaya terjalankan satu klik |
| 2026-12-12 | Perangkat manual disimpan di `manual_peers.json` (alamat saja) | Tidak perlu ketik ulang; bukan data chat, jadi tidak melanggar "tanpa penyimpanan" |
| 2026-12-12 | UI tema terang "OPER 2026": Jost (display), Inter (teks), JetBrains Mono (label); font dibundel via `@fontsource` | Cocok dengan desain FigCraft; tanpa CDN, jalan offline |
| 2026-12-12 | UI hanya menampilkan fitur yang sudah ada (menu "+" = File & Code snippet; tanpa Pause) | Tombol palsu membingungkan; item lain muncul saat Tahap 1b selesai |
| 2026-12-12 | Installer dibuat di GitHub Actions (`build.yml`, macOS universal/Windows/Linux), tanpa notarisasi | Tidak perlu Mac/Windows untuk build; notarisasi butuh akun Apple berbayar |
| 2026-12-12 | macOS: ad-hoc signing (`signingIdentity: "-"`) + `Info.plist` dengan `NSLocalNetworkUsageDescription` & `NSBonjourServices` | Apple Silicon wajib bertanda tangan; macOS 15+ memblokir LAN/mDNS tanpa izin Local Network |
| 2026-12-12 | Discovery tetap mDNS di LAN, tanpa mode Hidden/kode perangkat/Tailscale wajib | Oper untuk orang awam: buka app → langsung ketemu. Keamanan dari pairing + TLS, bukan dari menyembunyikan IP |
| 2026-12-12 | Nama perangkat = hostname tanpa domain (`.local`, `.lan`), cadangan "Device" | Nama macOS jadi rapi; tanpa teks bahasa Indonesia di UI |
| 2026-12-12 | Logo = "Swoosh" (bentuk `Brand/Swoosh` dari FigCraft) putih di kotak merah #FF3030; sumber di `design/logo/` | Dipilih user dari 3 konsep; makna: barang "dioper" melesat langsung, tiga ujung = chat/file/folder |
| 2026-12-12 | Ikon app dibuat dari `design/logo/oper-app-icon.svg` (margin ala grid macOS) via `npx tauri icon` | Satu sumber untuk Linux/macOS/Windows/Android/iOS |
| 2026-12-12 | Lisensi **PolyForm Noncommercial 1.0.0** (`LICENSE.md`), pemegang hak cipta CHELVYN01 | User ingin bebas untuk pribadi tapi tidak boleh dikomersialkan; MIT mengizinkan komersial. Bukan lisensi "open source" versi OSI |
