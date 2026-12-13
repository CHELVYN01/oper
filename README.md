<div align="center">

<img src="design/logo/oper-app-icon.svg" width="120" alt="Oper app icon" />

# OPER

### Send anything, *instantly.*

Peer-to-peer chat & file transfer between your own devices —<br/>
**no server, no account, no shared folders.** Works on your LAN and anywhere over Tailscale.

[![CI](https://github.com/CHELVYN01/oper/actions/workflows/ci.yml/badge.svg)](https://github.com/CHELVYN01/oper/actions)
![Platforms](https://img.shields.io/badge/platforms-Linux%20·%20Windows%20·%20macOS-FF3030)
[![Release](https://img.shields.io/github/v/release/CHELVYN01/oper?color=FF3030)](https://github.com/CHELVYN01/oper/releases/latest)
![Tauri](https://img.shields.io/badge/Tauri-2-24C8DB?logo=tauri&logoColor=white)
![Rust](https://img.shields.io/badge/Rust-tokio-000000?logo=rust&logoColor=white)
![Svelte](https://img.shields.io/badge/SvelteKit-Tailwind%20v4-FF3E00?logo=svelte&logoColor=white)
[![License: MIT](https://img.shields.io/badge/license-MIT-green)](LICENSE)

[Features](#features) · [Screens](#screens) · [Install](#install) · [Development](#development) · [Security](#security)

<br/>

<img src="docs/screenshots/home.png" alt="Oper home screen: nearby devices, send file and start chat" width="100%" />

</div>

> [!NOTE]
> **Status: v0.2.0 — ready for daily use on Linux, Windows and macOS.**
> Android is planned but on hold. The screens below are mockups from the OPER 2026 design.
> What's new: [CHANGELOG.md](CHANGELOG.md).

## Features

| | |
|---|---|
| 📡 **Finds your devices** | Automatic discovery on the local network (mDNS), plus remote devices over Tailscale (IP / MagicDNS) |
| 💬 **Chat** | Text, links and code snippets, device to device |
| 📦 **Send anything, any size** | Files, whole folders, photos & videos, clipboard |
| ⏯️ **Resumable transfers** | Streaming with resume, progress and BLAKE3 integrity checks |
| 🔒 **You stay in control** | Every incoming transfer needs **Accept / Decline**; only paired devices can send; TLS 1.3 |
| 🔔 **Runs in the background** | Lives in the tray, can start at login, notifies you when something arrives |
| 🌗 **Light & dark** | Follows your system theme, or pick one |
| 🖥️ **One codebase** | Linux, Windows and macOS today; Android planned (Tauri 2) |

## Screens

<table>
  <tr>
    <td width="50%"><img src="docs/screenshots/chat.png" alt="Chat with a device" /></td>
    <td width="50%"><img src="docs/screenshots/chat-anything.png" alt="Send anything menu" /></td>
  </tr>
  <tr>
    <td align="center"><b>Chat</b><br/><sub>Talk to any paired device on your LAN or tailnet</sub></td>
    <td align="center"><b>Send anything</b><br/><sub>File, folder, photo & video, clipboard or code snippet</sub></td>
  </tr>
  <tr>
    <td width="50%"><img src="docs/screenshots/chat-attach.png" alt="Attach from clipboard with resumed transfer" /></td>
    <td width="50%"><img src="docs/screenshots/chat-drop.png" alt="Drag and drop files onto the window" /></td>
  </tr>
  <tr>
    <td align="center"><b>Attach & resume</b><br/><sub>Paste from clipboard; transfers resume after Wi-Fi drops</sub></td>
    <td align="center"><b>Drop anywhere</b><br/><sub>Drag files onto the window to send them</sub></td>
  </tr>
</table>

## Tech

| Layer | Stack |
|---|---|
| App shell | [Tauri 2](https://tauri.app) |
| Core | Rust · `tokio` · `mdns-sd` · TLS 1.3 (X25519MLKEM768) · BLAKE3 |
| UI | SvelteKit · Svelte 5 · Tailwind v4 |

## Install

Download the latest installer from **[Releases](https://github.com/CHELVYN01/oper/releases)**:

| Platform | File |
|---|---|
| Windows | `Oper_<version>_x64-setup.exe` or `.msi` |
| macOS (Apple Silicon + Intel) | `Oper_<version>_universal.dmg` |
| Fedora / RHEL | `Oper-<version>-1.x86_64.rpm` |
| Ubuntu / Debian | `Oper_<version>_amd64.deb` |
| Any Linux | `Oper_<version>_amd64.AppImage` |

Each release includes `SHA256SUMS.txt` (`sha256sum -c SHA256SUMS.txt --ignore-missing`).

Releases are published by GitHub Actions when a `v*` tag is pushed (**Build apps** workflow).
Untagged builds (**Actions → Build apps → Run workflow**) are under the run's **Artifacts**.

### Running in the background

Closing the window keeps Oper running so files can still arrive — it lives in the tray
(menu: **Open Oper** / **Quit Oper**). Quit with **Ctrl+Q** (⌘Q on macOS) or from the device-name menu
on the home screen, where you can also turn on **Start at login** and pick a theme.

On **GNOME** (Fedora, Ubuntu) the tray icon needs the AppIndicator extension
(`sudo dnf install gnome-shell-extension-appindicator`, then log out and in). Without it, open Oper
again from the app grid to bring the window back.

### macOS

The app is not notarized by Apple (no paid developer account), so macOS blocks it the first time:

1. Open the `.dmg` and drag **Oper** into **Applications**.
2. In Terminal, run once: `xattr -dr com.apple.quarantine /Applications/Oper.app`
   (or: try to open it, then **System Settings → Privacy & Security → Open Anyway**).
3. On first launch allow **Local Network** access, and allow incoming connections if the firewall asks.
   Without Local Network access other devices can't see this Mac.

## Development

```bash
npm install
npm run tauri dev
```

Requirements on Fedora:

```bash
sudo dnf install webkit2gtk4.1-devel openssl-devel libappindicator-gtk3-devel librsvg2-devel
```

Firewall (Linux): other devices need TCP 53317 and mDNS (UDP 5353). Fedora Workstation's
default zone already allows them; stricter zones and Ubuntu's `ufw` don't.

```bash
scripts/firewall-linux.sh           # check only, changes nothing
scripts/firewall-linux.sh --apply   # open (sudo) — firewalld or ufw
scripts/firewall-linux.sh --remove  # close again
```

Windows and macOS ask for firewall permission the first time Oper opens.

Checks:

```bash
npm run check
cd src-tauri && cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test
cd src-tauri && cargo test --test pentest   # security tests
```

Try discovery without a second machine:

```bash
cd src-tauri && cargo run --example fake_peer -- "Test-Device"
```

## Security

See [SECURITY.md](SECURITY.md) and the [pentest plan](docs/security/pentest-plan.md).
Every PR runs CI plus a security pipeline (pentest suite, cargo/npm audit, secret scan, CodeQL).

## Project docs

- [PLAN.md](PLAN.md) — roadmap
- [CHANGELOG.md](CHANGELOG.md) — what changed in each release
- [AGENTS.md](AGENTS.md) — instructions for AI coding agents (Claude Code, Codex)

## License

[MIT](LICENSE) — Copyright (c) 2026 CHELVYN01.

Free to use, modify and share — for personal **and** commercial use. Just keep the copyright notice and the license text.
