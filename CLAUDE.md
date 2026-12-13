@AGENTS.md

## Claude Code specifics

- The maintainer's OS is Fedora (`dnf`, `firewalld`). The firewall needs port 53317/tcp + the mdns service.
  Check with `scripts/firewall-linux.sh` (no argument = check only). Never run `--apply` without the user's permission.
- Test discovery on one machine: run the app, then `cd src-tauri && cargo run --example fake_peer -- "Name"`.
  Test manual add: enter `127.0.0.1:53399` (fake_peer runs an Oper listener on that port → online + real name).
  The fake peer shows up in the device list; press Enter to say goodbye. When piping stdin, don't use `/dev/null` (it exits right away).
- Test pairing: run fake_peer, add `127.0.0.1:53399`, press **Pair** in the app → the code appears in the app
  and in fake_peer's terminal (fake_peer agrees automatically), then press "Codes match" in the app.
  Once paired, send a chat → fake_peer replies `echo: …`. Send files (Send file / drag & drop) →
  fake_peer accepts them automatically into `/tmp/oper-fake-<name>/downloads`.
  Chat `/send <path>` to fake_peer → 5 s later it sends that file/folder to the app (test Accept/Decline and notifications;
  click another window first, notifications only show when Oper isn't focused).
- A second app on the same machine: `OPER_PORT=53320 npm run tauri dev` (different port; `OPER_PORT` also
  turns off single-instance, otherwise the second launch just shows the first window).
- Closing the window only hides Oper (tray). Quit with Ctrl+Q, the tray menu, or the device-name menu on Home.
  GNOME needs the AppIndicator extension to show the tray icon (`gnome-shell-extension-appindicator`).
- Check the real app's TLS: `echo | openssl s_client -connect 127.0.0.1:53317 -tls1_3` (must be X25519MLKEM768;
  `-tls1_2` must be rejected).
