# AGENTS.md — Oper

Instructions for every AI agent (Codex, Claude Code, etc.) working in this repository.
Claude Code reads this file through `CLAUDE.md`.

## About the project

**Oper** is a simple way to send anything between your own devices: chat and file transfer
**directly device to device** (peer-to-peer) on the local network, with optional manual/Tailscale addresses.
Targets: Linux (Fedora), Windows, macOS, Android. Built for non-technical users: open the app and
your devices find each other.
Vision & roadmap: [`PLAN.md`](PLAN.md).

## Read before you start

1. [`.agents/progress.md`](.agents/progress.md) — current status & next task
2. [`.agents/architecture.md`](.agents/architecture.md) — code structure & data flow
3. [`.agents/protocol.md`](.agents/protocol.md) — message format between devices
4. [`.agents/conventions.md`](.agents/conventions.md) — code style & rules
5. [`.agents/decisions.md`](.agents/decisions.md) — final decisions (don't reopen them)

## Principles that must never be broken

- **No central server, no database.** Chat lives in memory only; files go straight to the receiver's Downloads folder.
- **Incoming files always ask for confirmation** (Accept/Decline).
- **Only paired devices** may send anything. Connections are encrypted (TLS 1.3).
- One codebase for every platform — avoid OS-specific code unless behind `#[cfg(...)]`.
- Keep it simple for non-technical users: no setup, no accounts, no configuration.

## Commands

```bash
npm install                 # frontend dependencies
npm run tauri dev           # run the app (desktop)
npm run check               # Svelte/TS type check
npm run build               # build the frontend
cd src-tauri && cargo build # build the Rust core
cd src-tauri && cargo test  # Rust tests (unit + pentest)
cd src-tauri && cargo clippy --all-targets -- -D warnings
```

Before calling a task done: `cargo build`, `cargo test`, and `npm run check` must pass.

## Git & GitHub

- Public repo: `github.com/CHELVYN01/oper`. `main` is **protected**: no direct pushes;
  every change goes through a pull request that only the owner (@CHELVYN01) can merge.
- Work on a new branch (`feat/…`, `fix/…`, `docs/…`), then open a PR to `main`. Never merge it yourself.
- Every PR runs **CI** (build, fmt, clippy, test) and **Security** (pentest suite, cargo/npm audit,
  gitleaks, CodeQL). Both must be green.
- Installers are built by **Build apps** (`.github/workflows/build.yml`): manually, on `v*` tags,
  or on PRs that change the bundle config.

## Security

- Network data is **untrusted**. Validate it, cap lengths, never `unwrap()`.
- New network feature → add cases to `src-tauri/tests/pentest.rs` and update
  [`docs/security/pentest-plan.md`](docs/security/pentest-plan.md).

## Layout

```
src/            UI — SvelteKit (SPA) + Tailwind v4
src-tauri/src/  Core — Rust + Tauri 2 + tokio
  lib.rs        entry point, Tauri commands
  device.rs     local device info, default port 53317
  net/          discovery (mDNS), manual devices, TLS, pairing, sessions, file transfer
src-tauri/tests/pentest.rs   security tests
docs/security/  pentest plan & threat model
docs/testing/   manual test checklists (cross-OS)
design/logo/    logo sources (SVG)
.github/        CI, Security, Build apps, Dependabot, CODEOWNERS
.agents/        shared context for AI agents
```

## How agents work here

- Do **one checklist item** from `.agents/progress.md` per session unless asked otherwise.
- When done: tick the item in `PLAN.md` & `.agents/progress.md`, then add an entry to the **Session log**.
- New design decisions → record them in `.agents/decisions.md`.
- Changing the message format → update `.agents/protocol.md` **and** `src-tauri/src/net/protocol.rs` together.
- Don't commit/push unless asked. Don't add big dependencies without a reason in `decisions.md`.
- Language: **everything in the repository is English** (docs, comments, messages, commits, PRs).
  Chatting with the maintainer may happen in any language.
