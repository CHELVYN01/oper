---
title: Introduction
description: What Oper is and how these docs are organised.
order: 0
---

**Oper** sends chats and files directly between your own devices — laptop to laptop,
laptop to phone — without a server, an account or a shared folder in between.

Devices on the same network find each other automatically. Devices elsewhere (another
house, a phone on mobile data) can join over [Tailscale](https://tailscale.com) or any
address you can reach.

## Where to start

1. **[Install Oper](install/)** on two devices.
2. **[Pair them](pairing/)** — once, with a 6-digit code.
3. **[Chat & send files](sending/)**.
4. Optional: let it **[run in the background](background/)**.

Something not showing up? See **[Troubleshooting](troubleshooting/)**.

## Status

Oper **v0.2** is ready for daily use on **Linux, Windows and macOS**, tested on real
devices. It sends chats, files, whole folders, photos and videos and the clipboard, and
picks up a transfer where it stopped if the connection drops. The Android app is planned
but on hold for now.

## Principles

- **No server, no database.** Chat lives in memory only; files go straight into the
  receiver's Downloads folder.
- **Nothing arrives uninvited.** Only paired devices can send, and every transfer needs
  **Accept**.
- **Encrypted.** Every connection is mutual TLS 1.3.
- **No setup.** No accounts, no configuration.
