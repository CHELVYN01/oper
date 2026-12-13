---
title: Install
description: Download Oper for Windows, macOS or Linux.
order: 1
---

Download the latest version from the **[download page](../../download/)**, or from
**[GitHub Releases](https://github.com/CHELVYN01/oper/releases)**.

| Platform | File |
|---|---|
| Windows | `Oper_<version>_x64-setup.exe` (or `.msi`) |
| macOS — Apple Silicon & Intel | `Oper_<version>_universal.dmg` |
| Fedora / RHEL | `Oper-<version>-1.x86_64.rpm` |
| Ubuntu / Debian | `Oper_<version>_amd64.deb` |
| Any Linux | `Oper_<version>_amd64.AppImage` |

Each release has a `SHA256SUMS.txt`. To check your download:

```bash
sha256sum -c SHA256SUMS.txt --ignore-missing
```

## Windows

Run the `.exe` installer. The first time Oper opens, Windows asks whether to allow it on
the network — choose **Allow** (private networks are enough).

## macOS

Oper isn't notarized by Apple yet, so macOS blocks it the first time.

1. Open the `.dmg` and drag **Oper** into **Applications**.
2. In Terminal, run once:

   ```bash
   xattr -dr com.apple.quarantine /Applications/Oper.app
   ```

   or try to open it, then go to **System Settings → Privacy & Security → Open Anyway**.
3. On first launch, allow **Local Network** access. Without it, other devices can't see
   your Mac.

## Linux

```bash
sudo dnf install ./Oper-*.x86_64.rpm      # Fedora / RHEL
sudo apt install ./Oper_*_amd64.deb       # Ubuntu / Debian
chmod +x Oper_*.AppImage && ./Oper_*.AppImage   # anything else
```

Other devices need to reach **TCP 53317** and **mDNS (UDP 5353)**. Fedora Workstation
allows them by default; Ubuntu's `ufw` and stricter firewalld zones don't — see
[Troubleshooting](../troubleshooting/#linux-firewall).
