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

## Development

```bash
npm install
npm run tauri dev
```

Requirements on Fedora:

```bash
sudo dnf install webkit2gtk4.1-devel openssl-devel libappindicator-gtk3-devel librsvg2-devel
sudo firewall-cmd --permanent --add-service=mdns --add-port=53317/tcp && sudo firewall-cmd --reload
```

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
