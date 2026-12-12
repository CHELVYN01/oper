@AGENTS.md

## Khusus Claude Code

- User OS: Fedora (pakai `dnf`, `firewalld`). Firewall perlu port 53317/tcp + service mdns.
- Uji discovery di satu mesin: jalankan app, lalu `cd src-tauri && cargo run --example fake_peer -- "Nama"`.
  Uji tambah manual: masukkan `127.0.0.1:53399` (fake_peer menjalankan listener Oper di port itu → online + nama asli).
- Uji handshake ke app asli tanpa UI: kirim frame `[len][0][{"type":"hello","proto":1,...}]` ke 127.0.0.1:53317.
  Peer palsu muncul di sidebar; tekan Enter untuk pamit. Saat pipe stdin, jangan dari `/dev/null` (langsung keluar).
