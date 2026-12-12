# Oper — Kirim Apa Aja Antar Perangkat

> Nama sementara. "ShareIt versi sendiri": chat + kirim file langsung antar perangkat,
> tanpa server pusat, tanpa share folder, dengan UI yang enak.

## 1. Masalah

- Kirim file antar laptop ribet: harus bikin share folder, set permission, buka dari laptop lain.
- Belum ada satu tempat untuk chat singkat, kirim file, dan tempel teks antar perangkat sendiri.

## 2. Tujuan

- Buka aplikasi → pilih perangkat → ketik chat / drag-drop file → langsung sampai.
- Jalan di jaringan yang sama (LAN/WiFi) **dan** dari jauh lewat **Tailscale**.
- Satu kode untuk **Fedora, Windows, macOS, Android**.

## 3. Prinsip

| Prinsip | Artinya |
|---|---|
| **Tanpa server pusat** | Perangkat bicara langsung satu sama lain (peer-to-peer). |
| **Tanpa penyimpanan** | Chat hanya ada selama aplikasi terbuka. Tidak ada database. |
| **Penghubung saja** | File langsung ditulis ke folder Downloads penerima, tidak disimpan di tengah. |
| **Konfirmasi dulu** | File masuk selalu memunculkan popup **Terima / Tolak**. |
| **Aman** | Hanya perangkat yang sudah dipasangkan yang bisa mengirim. Koneksi terenkripsi. |
| **Kirim apa aja, tanpa batas** | Jenis apa pun, ukuran berapa pun, folder utuh. Detail di §5. |

## 4. Arsitektur

```
Perangkat A                                 Perangkat B
┌────────────────────┐   langsung (P2P)    ┌────────────────────┐
│ UI (Svelte)        │                     │ UI (Svelte)        │
│ ─────────────────  │ ◄─────────────────► │ ─────────────────  │
│ Core (Rust/Tauri)  │   LAN / Tailscale   │ Core (Rust/Tauri)  │
│ - discovery (mDNS) │                     │ - discovery (mDNS) │
│ - listener port    │                     │ - listener port    │
│ - transfer engine  │                     │ - transfer engine  │
└────────────────────┘                     └────────────────────┘
```

### Stack

- **Framework**: Tauri 2 (desktop + Android)
- **Core**: Rust + `tokio` (async networking)
- **UI**: Svelte + TailwindCSS
- **Discovery**: mDNS (`mdns-sd` crate) untuk LAN; input manual / MagicDNS untuk Tailscale
- **Transport**: TCP + TLS (`rustls`), pesan berupa frame JSON + stream biner untuk file
- **Pairing**: kode 6 digit sekali di awal, lalu sertifikat/kunci perangkat disimpan sebagai "trusted"

> Catatan: aplikasi tetap membuka satu port selama berjalan agar bisa **menerima**.
> Itu bukan server penyimpanan, hanya pintu masuk yang aktif saat aplikasi dibuka.

### Protokol (draf)

| Tipe pesan | Isi | Keterangan |
|---|---|---|
| `hello` | id, nama perangkat, OS, versi | Saat terhubung |
| `pair_request` / `pair_confirm` | — / `ok` (kode 6 digit dihitung sendiri, tidak dikirim) | Sekali per perangkat baru |
| `chat` | teks, `format` (`text` / `code` + bahasa), timestamp | Teks, link, potongan kode |
| `file_offer` | id transfer, `kind`, daftar entri (path relatif, ukuran), total | File / folder / media / clipboard → kartu Accept/Decline |
| `file_accept` | id transfer, `resume_from` per file (offset) | Penerima memberi tahu bagian yang sudah ada |
| `file_reject` | id transfer, alasan (`declined` / `no_space`) | |
| `file_chunk` | id, index file, offset, data | Stream biner, chunk 1 MiB |
| `file_done` | id, index file, BLAKE3 | Verifikasi per file |
| `transfer_pause` / `transfer_resume` / `transfer_cancel` | id transfer | Kontrol dari kedua sisi |
| `transfer_complete` | id transfer | Penerima → pengirim: semua file tersimpan & hash cocok |
| `clipboard` | — | Dikirim sebagai `file_offer` (`kind: clipboard`) atau `chat` untuk teks |

Detail lengkap & contoh JSON: `.agents/protocol.md`.

## 5. Kirim Apa Aja — Tanpa Batas

Chat bisa membawa **apa pun**: tidak ada batas jenis maupun ukuran (beda dengan WhatsApp/Telegram
yang dibatasi 2–4 GB), karena tidak ada server di tengah.

### Yang bisa dikirim

| Jenis | Tampilan di chat | Catatan |
|---|---|---|
| Teks & link | Gelembung biasa, link bisa diklik | |
| Potongan kode | Kartu gelap, font monospace, tombol **Copy** | `chat` dengan `format: code` |
| File apa pun | Kartu file + progress | `.exe`, `.iso`, `.zip`, apa saja |
| Banyak file | Satu kartu: daftar + total ukuran | Satu `file_offer` |
| **Folder utuh** | Kartu folder: jumlah file, total, "struktur tetap" | Path relatif dipertahankan |
| Foto & video | Kartu galeri dengan thumbnail | Thumbnail dibuat di penerima setelah file masuk |
| Clipboard | Ctrl+V → chip di kolom ketik | Teks → `chat`; gambar → `file_offer` |

### Cara supaya tanpa batas ukuran

- **Streaming ke disk**: data dikirim per chunk 1 MiB dan langsung ditulis ke file `.part`.
  Memori tetap kecil walau file 100 GB.
- **Resume**: kalau koneksi putus, penerima memberi tahu offset terakhir (`resume_from`), pengirim
  melanjutkan dari situ. Tidak mulai dari nol. File `.part` disimpan sampai selesai atau dibatalkan.
- **Cek ruang disk** sebelum Accept: tampilkan "✓ 212 GB free" atau tolak otomatis dengan
  `no_space` bila tidak cukup.
- **Folder**: path relatif setiap file dikirim di `file_offer`; penerima membuat ulang strukturnya.
  Path disanitasi (tidak boleh `..`, path absolut, atau nama terlarang di Windows).
- **Integritas**: hash BLAKE3 per file, diverifikasi sebelum `.part` di-rename.
- **Kontrol**: Pause / Resume / Cancel dari kedua sisi. Kecepatan + sisa waktu ditampilkan.
- **Tetap aman**: semua kiriman tetap butuh **Accept** dan hanya dari perangkat yang sudah dipairing.

### Batasan yang tidak bisa dihilangkan

- Ruang disk penerima.
- Kecepatan jaringan (Tailscale via relay DERP bisa lebih lambat dari LAN).
- Android hanya menerima selama app terbuka.

## 6. Rancangan UI

Desain final ada di **FigCraft**: `~/Proyek/OPER.figcraft`, halaman **"OPER 2026"**
(Page 1 = wireframe awal). Bahasa UI: **Inggris**.

| Frame | Isi |
|---|---|
| `OPER/Home` | Hero "Send anything, instantly.", bento grid perangkat, drop zone, tambah perangkat jauh |
| `OPER/Chat` | Sidebar perangkat, percakapan, kartu file, kartu file masuk (Accept/Decline), composer |
| `OPER/Chat — Anything` | Semua jenis kiriman: link, kode, galeri, folder 3.7 GB + progress, ISO 6 GB + cek disk |
| `OPER/Chat — Attach` | Menu "+" (File, Folder, Photo & video, Paste clipboard, Code snippet), chip clipboard, notifikasi resume |
| `OPER/Chat — Drop` | Overlay saat file/folder diseret: "Drop to send to CHELVYN" |

**Gaya**: editorial/Swiss + bento grid, tanpa animasi. Merah `#FF3030`, pink `#FFEBEB`,
tinta `#0E0E0E`, permukaan `#F5F4F1`, garis `#E6E3DE`. Font: URW Gothic (display),
Inter (UI), monospace huruf kapital untuk label teknis. Di app, URW Gothic diganti font mirip
yang dibundel (mis. Jost) agar sama di Windows/Android.

## 7. Tahapan

### Tahap 1 — MVP Desktop (Fedora)
- [x] Setup project Tauri 2 + Svelte + Tailwind
- [x] Discovery mDNS di LAN, daftar perangkat online
- [x] Tambah perangkat manual (IP / nama MagicDNS Tailscale)
- [x] Listener TCP + framing berbatas + handshake `hello` (anti-slowloris, anti-flood)
- [x] Pairing kode 6 digit + koneksi TLS 1.3 (sertifikat per perangkat, konfirmasi dua sisi)
- [x] Chat real-time (sesi TLS tetap terbuka, dua arah, mode kode, hanya di memori)
- [x] Kirim file (drag-drop + tombol 📎) dengan kartu Accept/Decline
- [x] Streaming per chunk ke `.part` — **tanpa batas ukuran**, banyak file sekaligus
- [x] Progress bar, Cancel, verifikasi BLAKE3 per file (kecepatan & sisa waktu → menyusul)
- [x] Cek ruang disk sebelum Accept (`no_space`)
- [x] Script firewall Linux (`scripts/firewall-linux.sh`: firewalld + ufw, cek/buka/tutup)
- [x] Terapkan desain FigCraft "OPER 2026" ke UI (Home + Chat), teks UI bahasa Inggris

### Tahap 1b — Kirim Apa Aja
- [ ] Kirim folder utuh (path relatif + sanitasi)
- [ ] Resume transfer yang terputus (`resume_from`) + Pause/Resume
- [ ] Paste clipboard (teks → chat, gambar → file)
- [x] Potongan kode (`format: code`) dengan tombol Copy
- [ ] Kartu galeri foto/video dengan thumbnail
- [x] Menu lampiran "+" dan overlay drag-and-drop (item menu lain menyusul bersama fiturnya)

### Tahap 2 — Windows & macOS
- [x] Build `.msi` / `.exe` Windows (GitHub Actions `build.yml`)
- [x] Build `.dmg` macOS universal (GitHub Actions `build.yml`)
- [ ] Uji lintas OS (Fedora ↔ Windows ↔ macOS) — checklist: `docs/testing/cross-os.md`

### Tahap 3 — Android
- [ ] Setup Android SDK/NDK, target Tauri Android
- [ ] Izin jaringan, penyimpanan, notifikasi
- [ ] Layout UI mobile (daftar perangkat → layar chat)
- [ ] Share dari aplikasi lain ke Oper (Android share sheet)

### Tahap 4 — Tambahan
- [ ] Notifikasi sistem saat ada kiriman
- [ ] Autostart / jalan di tray (desktop)
- [ ] Tema gelap

## 8. Batasan & Catatan

- **Android**: kalau aplikasi ditutup atau HP tidur, HP tidak bisa menerima (sama seperti ShareIt).
- **iOS**: tidak termasuk (butuh Mac + Apple Developer account).
- **Firewall Fedora**: port aplikasi perlu dibuka sekali, contoh:
  ```bash
  sudo firewall-cmd --permanent --add-port=53317/tcp
  sudo firewall-cmd --permanent --add-service=mdns
  sudo firewall-cmd --reload
  ```
  (nomor port final ditentukan saat implementasi)
- **Tailscale**: mDNS tidak menyeberang tailnet, jadi perangkat jauh ditambahkan via nama MagicDNS
  atau IP `100.x.x.x` (bisa dibuat otomatis nanti lewat `tailscale status --json`).

## 9. Prasyarat Development (Fedora)

```bash
# Rust
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh

# Library sistem untuk Tauri
sudo dnf install webkit2gtk4.1-devel openssl-devel curl wget file \
  libappindicator-gtk3-devel librsvg2-devel
sudo dnf group install "c-development"

# Node.js
sudo dnf install nodejs

# Tauri CLI
cargo install tauri-cli --version "^2"
```

Android (Tahap 3): Android Studio / SDK + NDK, `rustup target add aarch64-linux-android armv7-linux-androideabi`.

## 10. Pertanyaan Terbuka

- Nama final aplikasi?
- ~~Port default~~ → 53317 (lihat `.agents/decisions.md`)
- Perlu auto-deteksi perangkat Tailscale di Tahap 1, atau cukup input manual dulu?
