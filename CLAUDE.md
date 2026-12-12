@AGENTS.md

## Khusus Claude Code

- User OS: Fedora (pakai `dnf`, `firewalld`). Firewall perlu port 53317/tcp + service mdns.
- Uji discovery di satu mesin: jalankan app, lalu `cd src-tauri && cargo run --example fake_peer -- "Nama"`.
  Uji tambah manual: masukkan `127.0.0.1:53399` (fake_peer membuka port itu).
  Peer palsu muncul di sidebar; tekan Enter untuk pamit. Saat pipe stdin, jangan dari `/dev/null` (langsung keluar).
