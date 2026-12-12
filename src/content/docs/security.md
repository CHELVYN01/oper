---
title: Security
description: How Oper protects your chats and files.
order: 6
---

- **Direct connections.** Data goes from your device to your other device. There is no
  Oper server that could store, read or lose it.
- **Mutual TLS 1.3** on every connection, with the hybrid post-quantum key exchange
  `X25519MLKEM768`. Older TLS versions are refused.
- **Pinned identities.** Each device has its own certificate. After pairing, a device
  only accepts the exact certificate it paired with.
- **Pairing codes** are derived from both certificates and never sent over the network,
  so a man in the middle shows up as mismatched codes.
- **Only paired devices** can send anything, and every file transfer needs **Accept**.
- **Untrusted input.** Everything from the network is validated with length limits; file
  names can't escape the Downloads folder, and existing files are never overwritten.

Every change runs a pentest suite, dependency audits, a secret scan and CodeQL.

## Reporting a vulnerability

Please don't open a public issue. See
[SECURITY.md](https://github.com/CHELVYN01/oper/blob/main/SECURITY.md) for how to report
privately.
