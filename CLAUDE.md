@AGENTS.md

## Khusus Claude Code

- User OS: Fedora (pakai `dnf`, `firewalld`). Firewall perlu port 53317/tcp + service mdns.
  Cek: `scripts/firewall-linux.sh` (tanpa argumen = hanya cek). Jangan jalankan `--apply` tanpa izin user.
- Uji discovery di satu mesin: jalankan app, lalu `cd src-tauri && cargo run --example fake_peer -- "Nama"`.
  Uji tambah manual: masukkan `127.0.0.1:53399` (fake_peer menjalankan listener Oper di port itu → online + nama asli).
  Peer palsu muncul di sidebar; tekan Enter untuk pamit. Saat pipe stdin, jangan dari `/dev/null` (langsung keluar).
- Uji pairing: jalankan fake_peer, tambah `127.0.0.1:53399`, tekan **Pair** di app → kode muncul di app
  dan di terminal fake_peer (fake_peer setuju otomatis), lalu tekan "Codes match" di app.
  Setelah paired, kirim chat → fake_peer membalas `echo: …`. Kirim file (📎 / drag & drop) →
  fake_peer menerima otomatis ke `/tmp/oper-fake-<nama>/downloads`.
- App kedua di mesin yang sama: `OPER_PORT=53320 npm run tauri dev` (port beda).
- Cek TLS app asli: `echo | openssl s_client -connect 127.0.0.1:53317 -tls1_3` (harus X25519MLKEM768;
  `-tls1_2` harus ditolak).
