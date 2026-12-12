# Konvensi

## Umum
- Dokumentasi, komentar penjelas, dan pesan error ke user: **Bahasa Indonesia**.
- Nama variabel, fungsi, tipe, file: **bahasa Inggris**.
- Perubahan kecil & fokus; jangan refactor di luar tugas.

## Rust (`src-tauri`)
- Edition 2024, async pakai `tokio`.
- Error: `thiserror` di modul (`OperError`), `anyhow` hanya di batas command/tes.
- Command Tauri mengembalikan `Result<T, String>` bila bisa gagal.
- Tidak boleh `unwrap()`/`expect()` di jalur jaringan; boleh di tes & startup.
- Wajib lolos `cargo clippy -- -D warnings` dan `cargo fmt`.
- Tes unit di modul yang sama (`#[cfg(test)]`), terutama untuk encode/decode protokol.

## Frontend (`src`)
- Svelte 5 runes (`$state`, `$derived`, `$props`), TypeScript. SvelteKit 3.
- Import internal pakai `#lib/...` **dengan ekstensi** (`#lib/os.ts`, `#lib/stores/devices.svelte.ts`).
- Teks UI dalam **bahasa Inggris** (keputusan desain); komentar & docs tetap Indonesia.
- Styling hanya Tailwind; tema gelap default (`zinc`).
- Komponen di `src/lib/components/`, state bersama di `src/lib/stores/`.
- Tipe yang mencerminkan struct Rust disimpan di `src/lib/types.ts` dan diselaraskan manual.

## Commit (bila diminta)
- Format: `feat: …`, `fix: …`, `docs: …`, `chore: …` (Conventional Commits).
