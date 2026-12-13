# Oper — Send Anything Between Your Devices

> Working name. Chat + file transfer straight between your own devices —
> no central server, no shared folders, with a pleasant UI. Built for non-technical users.

## 1. Problem

- Moving files between computers is a hassle: create a shared folder, set permissions, open it from the other machine.
- There's no single place to send a quick message, a file, or a snippet of text between your own devices.

## 2. Goals

- Open the app → pick a device → type a message / drag-drop a file → it arrives.
- Works on the same network (LAN/Wi-Fi) **and** remotely via **Tailscale** (optional, manual address).
- One codebase for **Linux, Windows, macOS, Android**.
- Zero setup: no account, no configuration.

## 3. Principles

| Principle | Meaning |
|---|---|
| **No central server** | Devices talk to each other directly (peer-to-peer). |
| **Nothing stored** | Chat only exists while the app is open. No database. |
| **Just a link** | Files are written straight into the receiver's Downloads folder, never stored in between. |
| **Ask first** | Incoming files always show an **Accept / Decline** card. |
| **Secure** | Only paired devices can send. Connections are encrypted. |
| **Send anything, no limit** | Any type, any size, whole folders. Details in §5. |

## 4. Architecture

```
Device A                                    Device B
┌────────────────────┐    direct (P2P)     ┌────────────────────┐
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
- **Discovery**: mDNS (`mdns-sd` crate) on the LAN; manual input / MagicDNS for Tailscale
- **Transport**: TCP + TLS 1.3 (`rustls`), JSON message frames + binary frames for file data
- **Pairing**: a 6-digit code once per new device, then the device certificate is stored as "trusted"

> Note: the app keeps one port open while it runs so it can **receive**.
> That isn't a storage server, just a door that's open while the app is open.

### Protocol (summary)

| Message type | Contents | Notes |
|---|---|---|
| `hello` | id, device name, OS, version | On connect |
| `pair_request` / `pair_confirm` | — / `ok` (the 6-digit code is computed locally, never sent) | Once per new device |
| `chat` | text, `format` (`text` / `code` + language), timestamp | Text, links, code snippets |
| `file_offer` | transfer id, `kind`, entries (relative path, size), total | Files / folder / media / clipboard → Accept/Decline card |
| `file_accept` | transfer id, `resume_from` per file (offset) | The receiver says what it already has |
| `file_reject` | transfer id, reason (`declined` / `no_space`) | |
| `file_chunk` | id, file index, offset, data | Binary stream, 1 MiB chunks |
| `file_done` | id, file index, BLAKE3 | Per-file verification |
| `transfer_pause` / `transfer_resume` / `transfer_cancel` | transfer id | Control from either side |
| `transfer_complete` | transfer id | Receiver → sender: all files saved & hashes match |
| `clipboard` | — | Sent as `file_offer` (`kind: clipboard`) or as `chat` for text |

Full details & JSON examples: `.agents/protocol.md`.

## 5. Send Anything — No Limits

A chat can carry **anything**: no limit on type or size (unlike messengers capped at 2–4 GB),
because there's no server in the middle.

### What can be sent

| Kind | Shown in chat as | Notes |
|---|---|---|
| Text & links | Regular bubble, clickable links | |
| Code snippets | Dark card, monospace font, **Copy** button | `chat` with `format: code` |
| Any file | File card + progress | `.exe`, `.iso`, `.zip`, anything |
| Many files | One card: list + total size | One `file_offer` |
| **Whole folders** | Folder card: file count, total, "structure kept" | Relative paths preserved |
| Photos & videos | Gallery card with thumbnails | Thumbnails are made on the receiver after arrival |
| Clipboard | Ctrl+V → chip in the composer | Text → `chat`; image → `file_offer` |

### How "no size limit" works

- **Streaming to disk**: data is sent in 1 MiB chunks and written straight to a `.part` file.
  Memory stays small even for a 100 GB file.
- **Resume**: if the connection drops, the receiver reports its last offset (`resume_from`) and the sender
  continues from there instead of starting over. The `.part` file is kept until done or cancelled.
- **Disk-space check** before Accept: show "✓ 212 GB free", or reject automatically with
  `no_space` if there isn't enough.
- **Folders**: each file's relative path is sent in `file_offer`; the receiver recreates the structure.
  Paths are sanitized (no `..`, absolute paths, or names forbidden on Windows).
- **Integrity**: BLAKE3 hash per file, verified before the `.part` is renamed.
- **Control**: Pause / Resume / Cancel from either side. Speed + time left are shown.
- **Still safe**: every transfer needs **Accept** and only comes from paired devices.

### Limits that can't be removed

- The receiver's disk space.
- Network speed (Tailscale through a DERP relay can be slower than LAN).
- Android only receives while the app is open.

## 6. UI design

The final design lives in **FigCraft**: `~/Proyek/OPER.figcraft`, page **"OPER 2026"**
(Page 1 = early wireframe). UI language: **English**.

| Frame | Contents |
|---|---|
| `OPER/Home` | "Send anything, instantly." hero, bento device grid, drop zone, add a remote device |
| `OPER/Chat` | Device sidebar, conversation, file card, incoming file card (Accept/Decline), composer |
| `OPER/Chat — Anything` | Every kind of item: link, code, gallery, 3.7 GB folder + progress, 6 GB ISO + disk check |
| `OPER/Chat — Attach` | "+" menu (File, Folder, Photo & video, Paste clipboard, Code snippet), clipboard chip, resume notice |
| `OPER/Chat — Drop` | Overlay while files/folders are dragged in: "Drop to send to CHELVYN" |

**Style**: editorial/Swiss + bento grid, no animation. Red `#FF3030`, pink `#FFEBEB`,
ink `#0E0E0E`, surface `#F5F4F1`, line `#E6E3DE`. Fonts: URW Gothic (display),
Inter (UI), uppercase monospace for technical labels. In the app URW Gothic is replaced by a similar
bundled font (Jost) so it looks the same on Windows/Android. Logo: the "Swoosh" (`design/logo/`).

## 7. Stages

### Stage 1 — Desktop MVP (Fedora)
- [x] Tauri 2 + Svelte + Tailwind project setup
- [x] mDNS discovery on the LAN, list of online devices
- [x] Add manual devices (IP / Tailscale MagicDNS name)
- [x] TCP listener + bounded framing + `hello` handshake (anti-slowloris, anti-flood)
- [x] 6-digit pairing code + TLS 1.3 connection (per-device certificate, confirmed on both sides)
- [x] Real-time chat (persistent two-way TLS session, code mode, memory only)
- [x] Send files (drag-drop + Send file button) with an Accept/Decline card
- [x] Chunked streaming to `.part` — **no size limit**, many files at once
- [x] Progress bar, Cancel, per-file BLAKE3 verification (speed & time left → later)
- [x] Disk-space check before Accept (`no_space`)
- [x] Linux firewall script (`scripts/firewall-linux.sh`: firewalld + ufw, check/open/close)
- [x] Apply the FigCraft "OPER 2026" design to the UI (Home + Chat), English UI text

### Stage 1b — Send Anything
- [x] Send whole folders (relative paths + sanitizing)
- [x] Resume interrupted transfers (`resume_from`) + Pause/Resume, speed & time left
- [x] Paste clipboard (text → chat, image → file)
- [x] Code snippets (`format: code`) with a Copy button
- [x] Photo/video gallery card with thumbnails
- [x] "+" attach menu and drag-and-drop overlay (more menu items arrive with their features)

### Stage 2 — Windows & macOS
- [x] Windows `.msi` / `.exe` build (GitHub Actions `build.yml`)
- [x] Universal macOS `.dmg` build (GitHub Actions `build.yml`)
- [x] Cross-OS testing on real devices — checklist: `docs/testing/cross-os.md`

### Stage 3 — Android · **on hold**

> Paused after the desktop release (v0.2.0) while the maintainer studies how the Rust core
> (networking, mDNS, TLS, files) behaves on Android. Resumes once that plan is settled.

- [ ] Android SDK/NDK setup, Tauri Android target
- [ ] Network, storage, notification permissions
- [ ] Mobile UI layout (device list → chat screen)
- [ ] Share from other apps into Oper (Android share sheet)

### Stage 4 — Extras · done (v0.2.0)
- [x] System notifications for incoming transfers
- [x] Autostart / run in the tray (desktop)
- [x] Dark theme

## 8. Limits & notes

- **Android**: when the app is closed or the phone sleeps, it can't receive.
- **iOS**: out of scope (needs a Mac + Apple Developer account).
- **Linux firewall**: Oper's port must be open once. Check/open with `scripts/firewall-linux.sh`, or:
  ```bash
  sudo firewall-cmd --permanent --add-port=53317/tcp
  sudo firewall-cmd --permanent --add-service=mdns
  sudo firewall-cmd --reload
  ```
- **Tailscale**: mDNS doesn't cross a tailnet, so remote devices are added by MagicDNS name
  or `100.x.x.x` IP (could be automated later via `tailscale status --json`).

## 9. Development prerequisites (Fedora)

```bash
# Rust
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh

# System libraries for Tauri
sudo dnf install webkit2gtk4.1-devel openssl-devel curl wget file \
  libappindicator-gtk3-devel librsvg2-devel
sudo dnf group install "c-development"

# Node.js
sudo dnf install nodejs

# Tauri CLI
cargo install tauri-cli --version "^2"
```

Android (Stage 3): Android Studio / SDK + NDK, `rustup target add aarch64-linux-android armv7-linux-androideabi`.

## 10. Open questions

- Final app name?
- ~~Default port~~ → 53317 (see `.agents/decisions.md`)
- Auto-detect Tailscale devices, or keep manual input?
