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

Something not showing up? See **[Troubleshooting](troubleshooting/)**.

## Status

Oper is in an early preview (**v0.1**). Linux, Windows and macOS work and were tested on
real devices. Still coming: sending whole folders, the clipboard, resuming dropped
transfers, and the Android app.

## Principles

- **No server, no database.** Chat lives in memory only; files go straight into the
  receiver's Downloads folder.
- **Nothing arrives uninvited.** Only paired devices can send, and every transfer needs
  **Accept**.
- **Encrypted.** Every connection is mutual TLS 1.3.
- **No setup.** No accounts, no configuration.
