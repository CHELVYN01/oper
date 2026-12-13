# Decisions (short ADRs)

Format: date · decision · reason. Don't reopen these without the maintainer's approval.

| Date | Decision | Reason |
|---|---|---|
| 2026-12-12 | Peer-to-peer with no central server & no database | The app is only a link; nothing needs to be stored |
| 2026-12-12 | Tauri 2 (Rust) + SvelteKit + Tailwind v4 | One lightweight codebase for Linux/Windows/macOS/Android |
| 2026-12-12 | Incoming files always ask Accept/Decline | User choice, security |
| 2026-12-12 | Discovery: mDNS on the LAN; manual/MagicDNS devices for Tailscale | mDNS doesn't cross a tailnet |
| 2026-12-12 | Default port 53317/tcp | Can change; record it here if it does |
| 2026-12-12 | 6-digit pairing code, then TLS | Keeps strangers on the same Wi-Fi out |
| 2026-12-12 | iOS out of scope | Needs a Mac + Apple Developer account |
| 2026-12-12 | Working name "Oper" | Not final |
| 2026-12-12 | Device ID = stable UUID v4 in `app_data_dir/device_id` | Host names can collide; the ID is used for the mDNS instance & pairing |
| 2026-12-12 | `net::discovery` does not depend on Tauri (callback) | Testable and usable from examples / a future CLI |
| 2026-12-12 | **Send anything, no size limit**: 1 MiB chunk streaming to `.part`, resume, folders, clipboard, code | Maintainer's request; P2P without a server makes it possible |
| 2026-12-12 | Final design in FigCraft `~/Proyek/OPER.figcraft`, page "OPER 2026"; English UI | Chosen by the maintainer |
| 2026-12-12 | Style: editorial/Swiss + bento, no animation; red `#FF3030`, URW Gothic → Jost in the app | Chosen by the maintainer |
| 2026-12-12 | Public repo `CHELVYN01/oper`; `main` only via PRs, merged only by the owner | Maintainer's request |
| 2026-12-12 | Automated pentest in CI (`tests/pentest.rs` + audits + gitleaks + CodeQL) | Maintainer's request |
| 2026-12-12 | SvelteKit 3 (config in `vite.config.js`, `#lib` subpath imports, tsconfig extends `$app/tsconfig`) | High-severity advisory in Kit 2 |
| 2026-12-12 | Frame `[u32 len][u8 kind][payload]`, max 4 MiB; compatibility via `hello.proto` | Limit before allocation (anti-DoS); file data without base64 |
| 2026-12-12 | Handshake timeout 5 s, max 64 connections, `hello` must come first | Anti-slowloris / flood / handshake skipping |
| 2026-12-12 | TLS: `rustls` + `tokio-rustls` + `rcgen`, **aws-lc-rs** backend, TLS 1.3 only | `ring` is deprecated in rustls 0.23.48 (no post-quantum); aws-lc-rs provides X25519MLKEM768 |
| 2026-12-12 | Self-signed certificate per device; trust = fingerprint pinned at pairing (no CA) | No central server; like SSH known_hosts but with a verification code |
| 2026-12-12 | Pairing = comparing a 6-digit code derived from both fingerprints, **both users must confirm**; the code is never sent | Defeats MITM during the first pairing |
| 2026-12-12 | Session = one persistent two-way TLS connection per device; reconnect automatically when sending | Messages arrive instantly without polling; no second listener needed |
| 2026-12-12 | Message time = local receive time; chat max 64K characters, 30 messages/s | The sender's clock isn't trusted; longer text becomes a file (Stage 1b) |
| 2026-12-12 | One TLS connection per file transfer, separate from the chat session | Large files never hold up chat; cancel = close the connection |
| 2026-12-12 | Hidden `.part` in Downloads, renamed after BLAKE3 matches; `transfer_complete` as the final confirmation | No half-written files under real names; the sender knows for sure it worked |
| 2026-12-12 | `fs4` for disk-space checks (cross-platform), keep at least 64 MiB free | Small, no platform-specific libc code |
| 2026-12-12 | The UI only offers "Show in folder", never opens received files | Prevents one-click execution of malicious files |
| 2026-12-12 | Manual devices stored in `manual_peers.json` (addresses only) | No retyping; not chat data, so it doesn't break "nothing stored" |
| 2026-12-12 | Light "OPER 2026" UI theme: Jost (display), Inter (text), JetBrains Mono (labels); fonts bundled via `@fontsource` | Matches the FigCraft design; no CDN, works offline |
| 2026-12-12 | The UI only shows features that exist ("+" menu = File & Code snippet; no Pause) | Fake buttons confuse; more items appear when Stage 1b lands |
| 2026-12-12 | Installers built in GitHub Actions (`build.yml`, macOS universal/Windows/Linux), not notarized | No Mac/Windows needed to build; notarization needs a paid Apple account |
| 2026-12-12 | macOS: ad-hoc signing (`signingIdentity: "-"`) + `Info.plist` with `NSLocalNetworkUsageDescription` & `NSBonjourServices` | Apple Silicon requires a signature; macOS 15+ blocks LAN/mDNS without Local Network permission |
| 2026-12-12 | Discovery stays mDNS on the LAN — no Hidden mode, device codes, or mandatory Tailscale | Oper is for non-technical users: open the app → devices appear. Security comes from pairing + TLS, not from hiding the IP |
| 2026-12-12 | Device name = host name without the domain (`.local`, `.lan`), fallback "Device" | Tidy macOS names |
| 2026-12-12 | Logo = "Swoosh" (the FigCraft `Brand/Swoosh` shape) in white on a red #FF3030 square; sources in `design/logo/` | Chosen by the maintainer from 3 concepts; meaning: things being "passed" (*oper*) shoot straight across, three tips = chat/files/folders |
| 2026-12-12 | App icons generated from `design/logo/oper-app-icon.svg` (macOS-style grid margin) via `npx tauri icon` | One source for Linux/macOS/Windows/Android/iOS |
| 2026-12-12 | License **PolyForm Noncommercial 1.0.0** (`LICENSE.md`), copyright holder CHELVYN01 | Free for personal use but no commercial use; MIT would allow commercial use. Not an OSI "open source" license |
| 2026-12-12 | License changed to **MIT** (`LICENSE`), replacing PolyForm Noncommercial | Maintainer wants Oper truly open source, usable by companies too; sole copyright holder, so relicensing is clean |
| 2026-12-12 | **Everything in the repository is English** (docs, comments, messages, commits, PRs) | Oper is built for an international audience |
| 2026-12-12 | Folders: links are never followed, empty sub-folders aren't sent, a received folder never merges into an existing one (`Name (1)`) | Links can leak files outside the folder or loop; entries are files only; merging could plant files next to the user's own |
| 2026-12-12 | The offer's `kind` is a UI hint only, re-checked by the receiver | A sender could label loose files as "a folder" |
| 2026-12-12 | Clipboard read in Rust via `tauri-plugin-clipboard-manager` (official, also covers Android later); images encoded with `png`; previews as base64 (`base64`) | The webview can't reliably read clipboard images on Linux; `png`/`base64` are small and already common in the Tauri tree |
| 2026-12-12 | Pasted images / long text are written to `<cache>/clipboard` and sent as files (`kind: clipboard`); the folder is emptied at startup; `send_clipboard` only accepts files from that folder | Reuses the whole file pipeline (Accept, BLAKE3, no limits); nothing piles up; the UI can't be used to send arbitrary paths as "clipboard" |
| 2026-12-12 | Resume is driven by the **sender** (it reconnects); the receiver only waits, keeps its `.part` files open, and accepts a `transfer_resume` connection from the same device for a transfer already accepted. 10-minute window, memory only | One side dialing avoids two connections racing; the receiver never trusts anything but the device that was accepted; nothing is stored on disk besides the `.part` files |
| 2026-12-12 | Dropped connection = closed / I/O error / 30 s silence; a paused side sends `transfer_pause` heartbeats so a long pause isn't mistaken for a dead link | TCP alone can take minutes to notice pulled cables or Wi-Fi changes |
| 2026-12-12 | Speed & time left are computed in the UI from progress events (smoothed) | No protocol or core change needed |
| 2026-12-13 | System notifications come from the UI (`notify.ts`), only when the window isn't focused, only for incoming offers and saved incoming transfers; clicking one does nothing special | The UI already has names and summaries; notifying while the user looks at the app is noise; the desktop notification plugin can't route clicks reliably on Linux |
| 2026-12-13 | Notification text from the network: max 80 characters per name, `& < >` escaped on Linux | Paired devices are still untrusted input; Linux servers render markup (links, bold) in the body |
| 2026-12-13 | Desktop: ✕ hides Oper to the tray, Quit lives in the tray menu, the Home menu and Ctrl+Q / ⌘Q | Oper only receives while it runs; like other chat apps |
| 2026-12-13 | Start at login is **off** by default (switch in the Home menu), starts hidden (`--hidden`) | Starting at login without asking annoys users |
| 2026-12-13 | `tauri-plugin-single-instance` + `tauri-plugin-autostart` (official, desktop only) | GNOME has no tray without an extension, so reopening the app must bring the hidden window back; autostart differs per OS |
| 2026-12-13 | Dark theme = the same tokens flipped under `data-theme="dark"`; default follows the OS, user can pick System / Light / Dark (saved in `localStorage`) | No second design to maintain; a UI preference isn't chat data, so "nothing stored" still holds |
| 2026-12-13 | In dark mode `ink` pills/buttons turn light (inverted), the code card stays dark, red stays `#FF3030` | Keeps the Swiss high-contrast look; code reads best on dark in both themes |
| 2026-12-13 | Android (Stage 3) on hold; desktop shipped as v0.2.0, a normal (not pre-) release | Maintainer wants a ready-to-use desktop version first and time to study Rust on Android |
| 2026-12-13 | Release notes live in `CHANGELOG.md` (one `## [x.y.z]` section per version); tags with a `-` suffix are pre-releases | Readable notes for non-technical users instead of only a PR list |
| 2026-12-12 | Gallery thumbnails = the webview loading the photo itself through Tauri's asset protocol, scope empty by default and opened per photo; no thumbnail files, no `image` crate; videos get an icon | The webview already decodes JPEG/PNG/WebP/AVIF/GIF; a decoder crate would be big; nothing extra is stored or sent. HEIC has no thumbnail on most webviews (shown as a tile) |
