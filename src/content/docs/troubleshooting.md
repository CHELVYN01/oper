---
title: Troubleshooting
description: The other device doesn't show up, or connecting fails.
order: 6
---

## The other device doesn't appear

- **Same network?** Both devices must be on the same Wi-Fi/LAN. Guest networks and some
  office or hotel Wi-Fi isolate devices from each other ("client/AP isolation"). Use
  [Add device](../remote/) with the IP instead.
- **macOS:** allow **Local Network** for Oper in **System Settings → Privacy & Security →
  Local Network**.
- **Windows:** if you pressed *Cancel* on the firewall prompt, allow Oper in **Windows
  Security → Firewall → Allow an app through firewall**.
- **VPN:** some VPNs block local traffic. Try with the VPN off, or use Tailscale.

## Linux firewall

Oper needs **TCP 53317** and **mDNS (UDP 5353)** open.

Fedora (firewalld):

```bash
sudo firewall-cmd --permanent --add-port=53317/tcp
sudo firewall-cmd --permanent --add-service=mdns
sudo firewall-cmd --reload
```

Ubuntu (ufw):

```bash
sudo ufw allow 53317/tcp
sudo ufw allow 5353/udp
```

From a copy of the source code, `scripts/firewall-linux.sh` checks this for you
(`--apply` opens the ports, `--remove` closes them).

## No tray icon on Linux

On GNOME, install the AppIndicator extension — see
[Background & notifications](../background/#linux-no-tray-icon-on-gnome).

## Another app uses port 53317

Only one app can listen on a port. If another file-sharing app uses 53317, quit it
while Oper runs.

## "Codes don't match" when pairing

Cancel and try again. If it keeps happening, someone or something on the network may be
interfering — don't pair on that network.
