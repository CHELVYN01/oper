# AGENTS.md — Oper

Instruksi untuk semua AI agent (Codex, Claude Code, dll.) yang bekerja di repo ini.
Claude Code membaca file ini lewat `CLAUDE.md`.

## Tentang project

**Oper** = "ShareIt versi sendiri": aplikasi chat + kirim file **langsung antar perangkat**
(peer-to-peer), di LAN maupun lewat Tailscale. Target: Fedora, Windows, macOS, Android.
Visi & roadmap lengkap: [`PLAN.md`](PLAN.md).

## Wajib dibaca sebelum mulai

1. [`.agents/progress.md`](.agents/progress.md) — status terkini & tugas berikutnya
2. [`.agents/architecture.md`](.agents/architecture.md) — struktur kode & alur data
3. [`.agents/protocol.md`](.agents/protocol.md) — format pesan antar perangkat
4. [`.agents/conventions.md`](.agents/conventions.md) — gaya kode & aturan
5. [`.agents/decisions.md`](.agents/decisions.md) — keputusan yang sudah final (jangan dibuka ulang)

## Prinsip yang tidak boleh dilanggar

- **Tanpa server pusat, tanpa database.** Chat hanya di memori; file langsung ke folder Downloads penerima.
- **File masuk selalu minta konfirmasi** (popup Terima/Tolak).
- **Hanya perangkat yang sudah dipairing** yang boleh mengirim. Koneksi terenkripsi.
- Satu codebase untuk semua platform — hindari kode khusus OS kecuali di balik `#[cfg(...)]`.

## Perintah

```bash
npm install                 # dependensi frontend
npm run tauri dev           # jalankan app (desktop)
npm run check               # cek tipe Svelte/TS
npm run build               # build frontend
cd src-tauri && cargo build # build core Rust
cd src-tauri && cargo test  # test Rust
cd src-tauri && cargo clippy -- -D warnings
```

Sebelum menyatakan tugas selesai: `cargo build`, `cargo test`, dan `npm run check` harus lolos.

## Git & GitHub

- Repo publik: `github.com/CHELVYN01/oper`. Branch `main` **terlindungi**: tidak bisa push langsung,
  semua perubahan lewat pull request yang hanya bisa di-merge oleh pemilik (@CHELVYN01).
- Kerja di branch baru (`feat/…`, `fix/…`, `docs/…`), lalu buka PR ke `main`. Jangan pernah merge sendiri.
- Setiap PR menjalankan **CI** (build, fmt, clippy, test) dan **Security** (pentest suite, cargo/npm audit,
  gitleaks, CodeQL). Keduanya harus hijau.

## Keamanan

- Data dari jaringan = **tak tepercaya**. Validasi, batasi panjang, jangan `unwrap()`.
- Fitur jaringan baru → tambahkan kasus ke `src-tauri/tests/pentest.rs` dan perbarui
  [`docs/security/pentest-plan.md`](docs/security/pentest-plan.md).

## Struktur singkat

```
src/            UI — SvelteKit (SPA) + Tailwind v4
src-tauri/src/  Core — Rust + Tauri 2 + tokio
  lib.rs        entry, daftar command Tauri
  device.rs     info perangkat lokal, port default 53317
  net/          discovery (mDNS), protocol, listener, transfer
src-tauri/tests/pentest.rs   tes keamanan
docs/security/  rencana pentest & model ancaman
.github/        CI, Security, Dependabot, CODEOWNERS
.agents/        konteks bersama untuk AI agent
```

## Cara kerja agent

- Kerjakan **satu item checklist** dari `.agents/progress.md` per sesi kecuali diminta lain.
- Setelah selesai: centang item di `PLAN.md` & `.agents/progress.md`, lalu tambah entri di **Log sesi**.
- Keputusan desain baru → catat di `.agents/decisions.md`.
- Ubah format pesan → update `.agents/protocol.md` **dan** `src-tauri/src/net/protocol.rs` bersamaan.
- Jangan commit/push kecuali diminta. Jangan tambah dependensi besar tanpa alasan di `decisions.md`.
- Bahasa: komunikasi & dokumentasi **Bahasa Indonesia**; identifier kode **bahasa Inggris**.
