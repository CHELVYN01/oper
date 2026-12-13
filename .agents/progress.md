# Progress

> Updated by the agent at the end of every session. Newest at the top.

## Current status

**Desktop release v0.2.0** — Stages 1, 1b, 2 and 4 done; ready for daily use on Linux, Windows and macOS.
**Stage 3 — Android** · on hold (the maintainer is studying how the Rust core works on Android).

## Next

- [x] Release v0.2.0 (desktop) — see `CHANGELOG.md`
- [ ] Stage 3 — Android · **on hold** until the maintainer says go (don't start it unasked)
- Otherwise: bug fixes and small polish on the desktop app

## Done

- [x] Stage 4: system notifications, tray + start at login, dark theme
- [x] Stage 1b: folders, clipboard, resume + pause + speed/ETA, code snippets, photo & video gallery
- [x] Stage 2: Windows & macOS installers, cross-OS testing on real devices

- [x] Linux firewall script (firewalld + ufw), shellcheck in CI
- [x] File transfer with no size limit: Accept/Decline, progress, Cancel, disk-space check, BLAKE3, drag & drop
- [x] Real-time chat: persistent two-way TLS session, code mode, unread badge, in-memory history; a device seen via LAN + manual is shown once
- [x] 6-digit pairing code + mutual TLS 1.3 (aws-lc-rs, X25519MLKEM768), pinned certificates, both users confirm
- [x] TCP listener on 53317 + framing `[len][kind][payload]` (max 4 MiB) + `hello` handshake (proto, 5 s timeout, max 64 connections)
- [x] Add manual devices (IP, `host:port`, `[v6]:port`, MagicDNS) + online status check every 10 s
- [x] mDNS discovery: advertise + browse `_oper._tcp.local.`, `devices://updated` event, device list
- [x] Tauri 2 + SvelteKit + Tailwind v4 project setup
- [x] Rust module skeleton (`device`, `error`, `net::{discovery, protocol}`)
- [x] Dialog & notification plugins installed
- [x] First UI: device sidebar + local device info

## Session log

### 2026-12-13 — release v0.2.0 (branch `release/v0.2.0`)
- Docs tidied for a usable desktop release: README status/features/platforms, PLAN (Stage 3 on hold,
  Stage 4 done), progress "Next", new `CHANGELOG.md`.
- Version 0.1.0 → 0.2.0 (`package.json`, `package-lock.json`, `Cargo.toml`, `Cargo.lock`, `tauri.conf.json`).
- `build.yml`: a plain `vX.Y.Z` tag publishes a normal release, `vX.Y.Z-…` stays a pre-release;
  release notes come from the tag's `CHANGELOG.md` section (plus GitHub's generated PR list).

### 2026-12-13 — dark theme (branch `feat/dark-theme`)
- `app.css`: new tokens `paper` (page/card), `on-ink` (text on an `ink` fill), `code` (code card),
  `surface-hover`; `:root[data-theme="dark"]` flips them (+ `color-scheme`, dark scrollbar).
  Components use `bg-paper` instead of `bg-white` and `text-on-ink` on `bg-ink`; white stays white on red.
- `stores/theme.svelte.ts`: System / Light / Dark, saved in `localStorage` (`oper.theme`, UI preference only),
  follows OS changes on System, also sets the window frame theme (`core:window:allow-set-theme`).
  `app.html` sets `data-theme` before the first paint (no white flash).
- UI: Theme switch at the top of the Home device-name menu (`AppMenu.svelte`, now on every platform).
- Checked with headless Firefox screenshots + a Tauri IPC mock (Home, menu, chat; light & dark).

### 2026-12-13 — tray & start at login (branch `feat/tray`)
- `src-tauri/src/tray.rs` (desktop only): tray icon with **Open Oper** / **Quit Oper**; the window's ✕ hides
  Oper instead of quitting (notice "Oper is still running" once per run); `--hidden` start for the login item.
- `lib.rs`: `tauri-plugin-single-instance` (opening Oper again shows the hidden window; skipped when `OPER_PORT`
  is set), `tauri-plugin-autostart` (off by default), `quit_app` command, macOS Dock reopen.
  The main window starts invisible (`visible: false`) and is shown in `setup` unless `--hidden`.
- UI: the device-name pill on Home opens `AppMenu.svelte` (Start at login switch, Quit Oper); Ctrl+Q quits
  (macOS keeps ⌘Q). Capability `desktop.json` (autostart enable/disable/is-enabled, desktop platforms only).
- GNOME shows tray icons only with the AppIndicator extension; without it, reopen Oper from the app grid.

### 2026-12-13 — system notifications (branch `feat/notifications`)
- `src/lib/notify.ts`: `notify()` shows a system notification **only when Oper's window isn't focused**
  (in the app the card + unread badge already say it); permission asked once; failures are swallowed.
- Incoming offer → "<device> wants to send you something" + summary, size, "Open Oper to accept".
  Incoming transfer saved → "Received from <device>" + summary. Nothing for chat, outgoing or failed transfers.
- Names from the network are capped at 80 characters; on Linux `& < >` become entities (notification
  servers read markup in the body). No Rust/protocol change; uses the already-installed notification plugin.
- `fake_peer`: chat `/send <path>` makes it send that file/folder back to the app (`OPER_APP_PORT`, default 53317).

### 2026-12-12 — photo & video gallery (branch `feat/gallery`)
- `kind: media` detected when every pick is a loose photo/video (`transfer::media_type`); the receiver re-checks it.
- `TransferOutgoing` gained `local` (sender's files, media only). Thumbnails load via Tauri's asset
  protocol (`protocol-asset` feature) with an **empty scope**; `lib.rs::allow_thumbnails` opens it per photo
  (sent as media, or just saved). Videos: ▶ tile. Click a tile → show in folder.
- UI: `Gallery.svelte` (big tile + 4 small, "+N"), `media.ts`, "Photo & video" item in the "+" menu.
- Tests: `media_types`, `photos_are_sent_as_media`, pentest `spoofed_media_kind_is_shown_as_files` (45 total).

### 2026-12-12 — resume, pause & speed/ETA (branch `feat/resume`)
- `transfer.rs` reworked: connections are boxed (`Conn`), frames are read on their own task (`Reader`),
  the receiver's state (`RecvState`: open `.part` files + hashers, saved entries) outlives a connection.
- Dropped connection → `TransferPaused{by: network}`; the sender reconnects with back-off and sends
  `transfer_resume`; `session.rs` routes it to `Node::resume_incoming` (same device, accepted transfer only);
  the receiver answers with offsets + `finished` (new field, `#[serde(default)]`); the sender validates it
  (`check_resume`) and re-hashes the already-sent part of the file.
- Pause/Resume from either side (`Node::set_paused`, command `pause_transfer`), heartbeats while paused,
  `ListenerConfig::{resume_window, idle_timeout}` (10 min / 30 s).
- UI: Pause/Resume button, "Paused by …" / "Connection lost · reconnecting…", speed & time left (EMA).
- Tests: 6 new unit tests (drop + resume through a flaky proxy, give up when the network stays down,
  pause before/after Accept, long pause with heartbeats, resume-point validation); 5 new pentests (44 total).

### 2026-12-12 — paste clipboard (branch `feat/clipboard`)
- `clipboard.rs`: read image → PNG (`png` crate, size-checked), long text → `.txt`, in `<cache>/clipboard`
  (emptied at startup); safe names (`Pasted image <time>.png`, no leading dot, Windows device names → `Pasted`).
- Commands `read_clipboard`, `text_to_file`, `send_clipboard` (only files from Oper's clipboard folder).
  `Node::send_clipboard` → `kind: clipboard`; receiver keeps that kind only for one loose file.
- UI: Ctrl+V of an image (no text in the clipboard) → chip in the composer with preview, caption optional;
  "+" → **Paste clipboard**; text over 64K → "Send as .txt file". Incoming card says "from the clipboard".
- Tests: PNG round trip, bad images, hostile names, clipboard end to end, pentest for a spoofed `clipboard` kind.
- `+layout.svelte`: the webview's own right-click menu (Back/Reload/Inspect) is blocked — Reload would wipe the
  in-memory chat. Text fields keep it (Cut/Copy/Paste); selected text gets Oper's own "Copy" menu.
  Dev: Shift+right-click still opens the webview menu.


### 2026-12-12 — send folders (branch `feat/send-folders`)
- `transfer.rs`: `collect`/`walk` turn picked files + folders into entries (recursive, sorted, links never
  followed, special files skipped, empty folder refused, `MAX_ENTRIES`/`MAX_DEPTH`), run in `spawn_blocking`.
  One folder alone → `OfferKind::Folder`.
- Receiver: `checked_kind` keeps `folder` only if all entries share one top folder; `saved` now lists
  top-level items (the folder, not every file) so "Show in folder" reveals the folder.
- `NodeEvent::{FileOffer, TransferOutgoing}` carry `kind`. UI: "+" menu **Folder** (folder picker),
  folder card (name, file count, "structure kept"), drop texts mention folders.
- Tests: walk/links/empty (unit), folder end-to-end with name clash, 2 pentests (spoofed kind, no merge).


### 2026-12-12 — repository in English (branch `docs/english`)
- The maintainer asked for an international project: every doc, comment, log/error message and the
  agent files are now English (`AGENTS.md`, `CLAUDE.md`, `PLAN.md`, `.agents/*`, `docs/*`, `SECURITY.md`,
  code comments, `fake_peer` output, firewall script, workflows). Rule recorded in `conventions.md` & `decisions.md`.
- Stage 2 marked done: the maintainer tested Fedora ↔ macOS on real devices ("works great").

### 2026-12-12 — Home fits one screen (branch `fix/home-fit-screen`)
- `Home.svelte`: two columns at every size (min window 720 px), sizes follow the window height (`clamp` + `vh`),
  only the device list scrolls. Short windows hide the footer & the "Drop files here" card.
- `AddDevice` bar stays on one line. Checked at 720×480 … 1920×1080 (the page never scrolls).

### 2026-12-12 — MIT license (branch `chore/mit-license`)
- Relicensed to **MIT** (`LICENSE`; `LICENSE.md` removed), license fields in `package.json`, `Cargo.toml`,
  Tauri bundle; README badge + "License" section.

### 2026-12-12 — license (branch `chore/license`)
- **PolyForm Noncommercial 1.0.0** (`LICENSE.md`, official text + `Required Notice`), license fields in
  `package.json`, `Cargo.toml`, Tauri bundle; README "License" section.

### 2026-12-12 — cross-OS test prep (branch `feat/cross-os`)
- Discussed: Hidden mode / device codes / Tailscale-only → **rejected by the maintainer** (too complex for non-technical users).
- `device.rs`: `friendly_name` (drops the domain from the host name; `CJs-MacBook-Air.local` → `CJs-MacBook-Air`).
- `docs/testing/cross-os.md`: per-OS setup + 14 tests per device pair.
- PLAN: Windows/macOS builds ticked (PR #13); code snippets & "+" menu/overlay ticked.

### 2026-12-12 — Swoosh logo (branch `feat/logo-swoosh`)
- 3 concepts (Pass, Swoosh, Peer) → the maintainer picked **Swoosh**. Sources: `design/logo/oper-icon.svg` (full),
  `oper-app-icon.svg` (with margin, for app icons), `oper-mark.svg` (shape only).
- All icons in `src-tauri/icons/` regenerated (`npx tauri icon design/logo/oper-app-icon.svg`), Android/iOS included.
- UI: logo next to "OPER" (Home & sidebar); SVG favicon; unused template files (svelte/tauri/vite.svg) removed.

### 2026-12-12 — show this device's address (branch `feat/show-own-address`)
- `AddDevice.svelte`: "This device: `<ip>:<port>`" row + Copy button (Home & sidebar), so users know what
  to type on another device. The port is always included because it may not be 53317 (`OPER_PORT`).
- Home header: `LAN <ip>` → `LAN <ip>:<port>`.

### 2026-12-12 — installers & macOS (branch `feat/macos-build`)
- `.github/workflows/build.yml`: universal `.dmg`, `.exe`/`.msi`, `.rpm`/`.deb`/`.AppImage` as artifacts;
  `cargo test` also runs on macOS & Windows.
- `Info.plist` (Local Network + Bonjour `_oper._tcp`), ad-hoc signing, minimum macOS 11.
- macOS CI caught a pairing race: declining closed the socket while the peer's `pair_confirm` was unread →
  RST → the decline message was lost. Fixed with a clean close (close_notify + wait up to 1 s).

### 2026-12-12 — "OPER 2026" design applied (branch `feat/ui-oper-2026`)
- Light theme from FigCraft: color tokens in `app.css` (`brand`, `surface`, `line`, `ink`, …) + `label` utility
  (uppercase mono). Jost/Inter/JetBrains Mono fonts from `@fontsource` (offline).
- New screens: `Home.svelte`, `Sidebar.svelte` (replaces `DeviceList`), `PeerPanel.svelte` (unpaired/offline), `Swoosh.svelte`.
- `ChatView`: large header + Info/Forget, red/grey bubbles, black code card + Copy, "+" menu (File, Code snippet),
  pink drop overlay. `TransferCard`: extension tile, black-bordered offer card. Light `PairDialog`.
- Files dropped on Home are held until a paired device is picked.
- New command `local_ip` (LAN IP for the status pill; UDP connect without sending packets).
- Verified with headless Firefox screenshots + a Tauri mock.

### 2026-12-12 — firewall script (branch `feat/firewall-script`)
- `scripts/firewall-linux.sh`: check-only by default; `--apply` creates a firewalld service `oper`
  (port from `OPER_PORT`, replacing old ports) + `mdns` in the default zone; `--remove` deletes the `oper` service.
  Supports `ufw`. Validates `OPER_PORT` (number 1–65535).
- Tested: check mode on the maintainer's laptop; apply/re-apply/port change/remove with a stub `firewall-cmd`.
- CI: `shellcheck scripts/*.sh` step.

### 2026-12-12 — file transfer (branch `feat/file-transfer`)
- `net/transfer.rs`: `sanitize_path`, `validate_offer`, `receive_offer`/`receive_files` (receiver),
  `send_files`/`send_task`/`stream_files` (sender), `respond_offer`, `cancel_transfer`.
- Separate TLS connection per transfer; the server picks chat session vs transfer from the first message.
- New message `transfer_complete`. `ListenerConfig.offer_timeout` (5 min). Downloads = the OS download folder.
- Deps: `blake3` (again), `fs4` (disk space).
- UI: `TransferCard.svelte`, file dialog, drag & drop + overlay, "Show in folder" (no permission to open files).
- `fake_peer` accepts files automatically into `<tmp>/oper-fake-<name>/downloads`.
- Tests: 40 unit (incl. a 3 MB transfer, empty file, name clash), 36 pentest (8× without flakes).

### 2026-12-12 — real-time chat (branch `feat/chat`)
- `Node`: `sessions` (per device_id), `send_chat` (uses the session or reconnects), `is_connected`,
  `start_session`/`run_session` (writer from an mpsc queue + reader). The server enters a session once trust matches.
- Limits: 64K characters, 30 messages/s, control characters stripped (`clean_chat`), sender ts ignored.
- `send_chat` command + `chat://message` event. `dedup_peers`: one entry per device_id.
- UI: `stores/chat.svelte.ts` (memory, max 1000 per device), `components/ChatView.svelte`
  (Enter sends, Shift+Enter new line, code mode with Ctrl+Enter), unread badge.
- `fake_peer` = echo bot. Tests: 34 unit, 27 pentest (6× without flakes).

### 2026-12-12 — pairing + TLS (branch `feat/pairing-tls`)
- `net/identity.rs`: self-signed ECDSA P-256 certificate per device (`identity.{crt,key}.der`, key 0600),
  SHA-256 fingerprint; corrupt files are regenerated.
- `net/tls.rs`: TLS 1.3 only, certificates required on both sides; the verifier checks signatures, trust lives in `trust`.
- `net/trust.rs`: `trusted_peers.json` (id, name, fingerprint), `pairing_code()` from both fingerprints.
- `net/session.rs`: `Node` (identity + trust + pairings waiting for the user), `probe`, `pair`, `serve`, `respond`, `forget`.
- `pair_request` has no `code` field (the code never crosses the network).
- `Peer` + `device_id`, `paired`. Commands `pair_device`, `pair_respond`, `forget_device`; event `pair://event`.
- Pentest 19 → 23 tests (10× without flakes). Checked the real app with openssl: TLS 1.3 + X25519MLKEM768;
  TLS 1.2 and no-certificate clients rejected.

### 2026-12-12 — listener + `hello` handshake (branch `feat/listener-hello`)
- `net/frame.rs`: binary framing, length checked before allocation, `kind` validated.
- `net/session.rs`: `serve()` (Semaphore 64, 5 s timeout), handshake helpers, `validate_hello`
  (proto, self-connection, sanitizing).
- `net/sanitize.rs`: `clean()` moved out of discovery, used for mDNS & `hello`.
- `Message::Hello` + `proto` field; `PROTOCOL_VERSION = 1`.
- Manual devices: online = handshake succeeded; name/OS/version filled from `hello`.
- The app opens port 53317 on start (`spawn_listener`); a bind failure is only logged.
- Pentest +8 real-socket tests (19 total), run 8× without flakes.

### 2026-12-12 — add manual devices (branch `feat/manual-devices`)
- `net/manual.rs`: `Target::parse` (strict validation), `via()` detects Tailscale (100.64.0.0/10,
  fd7a:115c:a1e0::/48, `*.ts.net`), `probe()`, `ManualPeers` stored in `<app_data_dir>/manual_peers.json`
  (max 64, invalid entries dropped).
- `Peer` gained `via: Via` (lan/manual/tailscale) and `online: bool`.
- `lib.rs`: commands `add_device`, `remove_device`; parallel status loop every 10 s.
- UI: `AddDevice.svelte` (form + error), online/offline status, remove button; UI text → English.
- Pentest: 3 manual-input tests (URL/injection/path, overlong host, unicode spoofing).
- SvelteKit 3 migration tidied: `#lib` subpath imports (with `.ts` extension), `tsconfig` extends `$app/tsconfig`.

### 2026-12-12 — public GitHub + pentest
- Public repo `CHELVYN01/oper`; `main` protected by a ruleset (PRs only, merged only by the owner).
- mDNS hardening: `id` must be a UUID, name ≤ 64 characters, control/bidi characters stripped.
- `tests/pentest.rs` (8 tests), `docs/security/pentest-plan.md`, `SECURITY.md`.
- `CI` + `Security` workflows (pentest, cargo audit, npm audit, gitleaks, CodeQL), Dependabot, CODEOWNERS.
- Upgraded to SvelteKit 3 + adapter-static 4 (fixes a high advisory in Kit 2).

### 2026-12-12 — design & "send anything"
- Design made directly in FigCraft (`~/Proyek/OPER.figcraft`, page "OPER 2026"): Home, Chat,
  Chat — Anything, Chat — Attach, Chat — Drop. Agent access: `figcraft --control 47800` + `figcraft-cli mcp --attach 47800`.
- PLAN.md: §5 Send Anything (no limit), §6 UI design → FigCraft, new Stage 1b.
- Protocol extended (`protocol.md` + `protocol.rs`): chat `format`, `kind`/`entries`/`total`, `resume_from`,
  `reason`, pause/resume/cancel, 1 MiB `CHUNK_SIZE`.

### 2026-12-12 — mDNS discovery
- `device.rs`: stable device ID (UUID in `<app_data_dir>/device_id`); overrides `OPER_NAME`, `OPER_PORT`.
- `net/discovery.rs`: `Discovery::start(local, on_change)` without Tauri; unregisters on drop/exit.
- `lib.rs`: `AppState`, `list_devices` command, `devices://updated` event.
- Test: `cargo run --example fake_peer -- "Name"` — app ↔ fake_peer and fake_peer ↔ fake_peer see each other.

### 2026-12-12 — initial setup
- Project scaffold, Tailwind & window config, Rust dependencies (`tokio`, `mdns-sd`, `blake3`, `uuid`, …).
- Agent context files created (`AGENTS.md`, `CLAUDE.md`, `.agents/`).
