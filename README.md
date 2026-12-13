<div align="center">

<img src="design/logo/oper-app-icon.svg" width="112" alt="Oper logo" />

# Oper

**Peer-to-peer chat and file transfer between your own devices.**<br/>
No server, no account, no shared folders. Works on your local network and over Tailscale.

[![CI](https://github.com/CHELVYN01/oper/actions/workflows/ci.yml/badge.svg)](https://github.com/CHELVYN01/oper/actions/workflows/ci.yml)
[![Security](https://github.com/CHELVYN01/oper/actions/workflows/security.yml/badge.svg)](https://github.com/CHELVYN01/oper/actions/workflows/security.yml)
[![Release](https://img.shields.io/github/v/release/CHELVYN01/oper?color=FF3030)](https://github.com/CHELVYN01/oper/releases/latest)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue)](LICENSE)
![Platforms](https://img.shields.io/badge/platforms-Linux%20%7C%20Windows%20%7C%20macOS-lightgrey)

[Features](#features) ·
[Installation](#installation) ·
[Usage](#usage) ·
[How it works](#how-it-works) ·
[Security](#security) ·
[Building from source](#building-from-source) ·
[Contributing](#contributing)

<br/>

<img src="docs/screenshots/home.png" alt="Oper home screen with nearby devices" width="100%" />

</div>

## Overview

Oper moves messages and files directly from one of your devices to another. Open the app on two
machines, pair them once with a six-digit code, and send anything: text, code, single files, whole
folders, photos or the contents of your clipboard. Data never passes through a third-party server, and
nothing is stored except the files you choose to accept.

Oper is designed for people who are not technical. There is nothing to configure: devices on the same
network find each other automatically.

> [!NOTE]
> **Current release: v0.2.0.** Ready for daily use on Linux, Windows and macOS.
> Android support is planned but on hold. See the [changelog](CHANGELOG.md) for what is new.

## Features

**Discovery and connection**

- Automatic discovery on the local network (mDNS).
- Remote devices by IP address or Tailscale MagicDNS name.
- One-time pairing with a six-digit code confirmed on both devices.

**Messaging and transfer**

- Real-time chat with links and code snippets.
- Files of any type and size, including whole folders with their structure preserved.
- Photo and video gallery with thumbnails.
- Paste images or text straight from the clipboard.
- Transfers resume after a dropped connection, can be paused from either side, and show speed and time left.

**Safety**

- Every incoming transfer must be accepted before anything is written to disk.
- Only paired devices can connect. All traffic is encrypted with TLS 1.3.
- Every file is verified with a BLAKE3 hash before it is saved under its real name.

**Desktop integration**

- Keeps running in the system tray so files can still arrive, with optional start at login.
- System notifications for incoming transfers.
- Light and dark themes that follow the operating system.

## Screenshots

<table>
  <tr>
    <td width="50%"><img src="docs/screenshots/chat.png" alt="Chat with a paired device" /></td>
    <td width="50%"><img src="docs/screenshots/chat-anything.png" alt="Different kinds of items in a chat" /></td>
  </tr>
  <tr>
    <td align="center"><sub>Chat with a paired device</sub></td>
    <td align="center"><sub>Links, code, folders and large files in one conversation</sub></td>
  </tr>
  <tr>
    <td width="50%"><img src="docs/screenshots/chat-attach.png" alt="Attach menu and clipboard" /></td>
    <td width="50%"><img src="docs/screenshots/chat-drop.png" alt="Dragging files onto the window" /></td>
  </tr>
  <tr>
    <td align="center"><sub>Attach menu, clipboard and resumed transfer</sub></td>
    <td align="center"><sub>Drag and drop onto the window</sub></td>
  </tr>
</table>

<sub>Screenshots are design mockups and may differ slightly from the current release.</sub>

## Installation

Download the installer for your platform from the
[latest release](https://github.com/CHELVYN01/oper/releases/latest).

| Platform | Package |
|---|---|
| Windows 10 and later | `Oper_<version>_x64-setup.exe` or `Oper_<version>_x64_en-US.msi` |
| macOS 11 and later (Apple Silicon and Intel) | `Oper_<version>_universal.dmg` |
| Fedora, RHEL | `Oper-<version>-1.x86_64.rpm` |
| Ubuntu, Debian | `Oper_<version>_amd64.deb` |
| Other Linux distributions | `Oper_<version>_amd64.AppImage` |

Each release includes `SHA256SUMS.txt`. To verify a download:

```bash
sha256sum -c SHA256SUMS.txt --ignore-missing
```

### macOS

Release builds are not notarized by Apple, so macOS blocks them on first launch.

1. Open the `.dmg` and drag Oper into Applications.
2. Run once in Terminal: `xattr -dr com.apple.quarantine /Applications/Oper.app`
   (or open the app, then choose **System Settings → Privacy & Security → Open Anyway**).
3. Allow **Local Network** access when asked. Without it, other devices cannot see this Mac.

### Linux

Oper listens on TCP port 53317 and uses mDNS (UDP 5353). Fedora Workstation allows both by default;
stricter firewall zones and Ubuntu's `ufw` do not. The repository includes a helper script:

```bash
scripts/firewall-linux.sh            # check only
scripts/firewall-linux.sh --apply    # open the port and mDNS (requires sudo)
scripts/firewall-linux.sh --remove   # close them again
```

On GNOME, the tray icon requires the AppIndicator extension:

```bash
sudo dnf install gnome-shell-extension-appindicator    # Fedora
sudo apt install gnome-shell-extension-appindicator    # Ubuntu, Debian
```

Log out and back in after installing it. Without the extension, Oper still runs in the background;
open it again from the application grid to bring the window back.

### Windows

Windows Defender Firewall asks for permission the first time Oper starts. Allow access on private networks.

## Usage

1. **Start Oper on both devices.** Devices on the same network appear on the home screen within a few seconds.
   For a device on another network, choose **Add a remote device** and enter its IP address or Tailscale name.
2. **Pair.** Select the device and choose **Pair**. Both screens show the same six-digit code; confirm on
   both devices. Pairing is needed only once.
3. **Send.** Type a message, drag files or folders onto the window, use the **+** menu, or paste with Ctrl+V.
   The other device sees an **Accept / Decline** card; accepted files are saved to its Downloads folder.

Closing the window keeps Oper running in the tray. To quit, press **Ctrl+Q** (**⌘Q** on macOS), or choose
**Quit Oper** from the tray menu or from the device menu at the top right of the home screen. The same
menu has **Start at login** and the theme setting.

## How it works

```mermaid
flowchart LR
    subgraph A["Device A"]
        direction TB
        uiA["Interface<br/>SvelteKit"]
        coreA["Core<br/>Rust · Tauri 2"]
        uiA <--> coreA
    end
    subgraph B["Device B"]
        direction TB
        uiB["Interface<br/>SvelteKit"]
        coreB["Core<br/>Rust · Tauri 2"]
        uiB <--> coreB
    end
    A <-->|"TLS 1.3, peer to peer<br/>LAN or Tailscale"| B
```

Each device runs the same application: a web interface on top of a Rust core that handles discovery,
pairing, encryption and transfers. The two cores talk to each other directly; there is no server in between.

- **Discovery.** Each device advertises `_oper._tcp` over mDNS. Remote devices are added by address,
  because mDNS does not cross a tailnet.
- **Identity and pairing.** Each device has its own self-signed certificate. Pairing compares a six-digit
  code derived from both certificate fingerprints; the code itself is never sent over the network.
  After pairing, each device pins the other's certificate.
- **Transport.** Mutually authenticated TLS 1.3 with the X25519MLKEM768 key exchange. Messages use a
  length-prefixed binary framing with a 4 MiB frame limit.
- **Transfers.** Files are streamed in 1 MiB chunks to a hidden `.part` file, verified with BLAKE3, then
  renamed. Each transfer uses its own connection, so large files never block the chat.
- **No storage.** Chat history lives in memory only and disappears when the app quits.

Sending a file between two paired devices:

```mermaid
sequenceDiagram
    autonumber
    participant S as Sender
    participant R as Receiver
    S->>R: Offer (file names and sizes)
    Note over R: The user chooses Accept or Decline
    R->>S: Accept (with resume offsets, if any)
    loop Every 1 MiB chunk
        S->>R: File data
    end
    S->>R: Done (BLAKE3 hash)
    Note over R: Verify the hash, then rename the .part file
    R->>S: Transfer complete
```

The message format is documented in [`.agents/protocol.md`](.agents/protocol.md).

| Layer | Technology |
|---|---|
| Application shell | [Tauri 2](https://tauri.app) |
| Core | Rust, `tokio`, `rustls` (aws-lc-rs), `mdns-sd`, BLAKE3 |
| Interface | SvelteKit, Svelte 5, Tailwind CSS 4 |

## Security

Network input is treated as untrusted. Every pull request runs an automated security pipeline: a
penetration test suite against the real listener, `cargo audit`, `npm audit`, secret scanning and CodeQL.

- Vulnerability reports: see [SECURITY.md](SECURITY.md). Please do not open public issues for security problems.
- Threat model and test cases: [docs/security/pentest-plan.md](docs/security/pentest-plan.md).

## Building from source

**Requirements:** Rust (stable), Node.js 22 and the Tauri system libraries for your platform
([Tauri prerequisites](https://tauri.app/start/prerequisites/)). On Fedora:

```bash
sudo dnf install webkit2gtk4.1-devel openssl-devel libappindicator-gtk3-devel librsvg2-devel
```

**Run in development:**

```bash
npm install
npm run tauri dev
```

**Build installers for the current platform:**

```bash
npm run tauri build
```

**Checks** (the same as CI):

```bash
npm run check
cd src-tauri
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

To test without a second machine, run a simulated device next to the app:

```bash
cd src-tauri && cargo run --example fake_peer -- "Test-Device"
```

Add `127.0.0.1:53399` in the app to connect to it. See [CLAUDE.md](CLAUDE.md) for more testing tips.

## Project structure

```
src/                 User interface (SvelteKit, Tailwind)
src-tauri/src/       Core: device identity, discovery, TLS, pairing, sessions, transfers
src-tauri/tests/     Security test suite
docs/                Security and cross-platform testing documents
design/logo/         Logo sources (SVG)
.github/workflows/   CI, security pipeline and release builds
```

## Roadmap

| Stage | Scope | Status |
|---|---|---|
| 1 | Desktop MVP: discovery, pairing, encrypted chat, file transfer | Done |
| 1b | Folders, clipboard, resumable transfers, gallery | Done |
| 2 | Windows and macOS builds, cross-platform testing | Done |
| 4 | Notifications, tray and start at login, dark theme | Done |
| 3 | Android | On hold |

Details are in [PLAN.md](PLAN.md).

## Contributing

Contributions are welcome.

1. Open an issue to discuss larger changes before starting.
2. Create a branch from `main` (`feat/…`, `fix/…`, `docs/…`).
3. Make sure the [checks](#building-from-source) pass, and add tests for new behaviour.
   Changes to network code also need cases in `src-tauri/tests/pentest.rs`.
4. Open a pull request. Commit messages follow [Conventional Commits](https://www.conventionalcommits.org).

Code style and project conventions are described in [AGENTS.md](AGENTS.md) and
[`.agents/conventions.md`](.agents/conventions.md). All code, comments and documentation are in English.

## License

Oper is released under the [MIT License](LICENSE).
Copyright (c) 2026 CHELVYN01.
