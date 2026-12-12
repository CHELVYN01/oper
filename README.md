# OPER

**Send anything, instantly.** Peer-to-peer chat & file transfer between your own devices —
no server, no account, no shared folders. Works on your LAN and anywhere over Tailscale.

> Status: **Phase 1 in progress** (desktop MVP on Fedora). Not ready for daily use yet.

## Features

- Automatic device discovery on the local network (mDNS)
- Remote devices over Tailscale (IP / MagicDNS)
- Chat with text, links and code snippets
- Send **anything, any size** — files, whole folders, photos & videos, clipboard
- Streaming transfers with resume, progress and BLAKE3 integrity checks
- Every incoming transfer needs **Accept / Decline**; only paired devices can send
- One codebase for Linux, Windows, macOS and Android (Tauri 2)

## Tech

Tauri 2 · Rust (`tokio`, `mdns-sd`) · SvelteKit + Tailwind v4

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

- [PLAN.md](PLAN.md) — roadmap (in Indonesian)
- [AGENTS.md](AGENTS.md) — instructions for AI coding agents (Claude Code, Codex)

## License

[PolyForm Noncommercial 1.0.0](LICENSE.md) — Copyright (c) 2026 CHELVYN01.

- ✅ Free for **personal use**, study, research, hobby projects, schools and non-profits.
- ✅ You may read, modify and share the code for those purposes (keep the license and the `Required Notice` line).
- ❌ **No commercial use**: don't sell Oper, bundle it in a paid product, or use it to run a business.

For commercial use, contact the author.
