# Cross-OS testing (Stage 2)

Goal: make sure Fedora ↔ Windows ↔ macOS can find each other, pair, chat, and send files
on **one Wi-Fi network**, with no configuration at all.

## Setup

| Device | Installer | First launch |
|---|---|---|
| Fedora | `oper-linux` → `.rpm` (`sudo dnf install ./Oper-*.rpm`) | Nothing; the `FedoraWorkstation` zone already opens the port (check: `scripts/firewall-linux.sh`) |
| Windows | `oper-windows` → `Oper_*_x64-setup.exe` | SmartScreen: **More info → Run anyway**. Firewall: tick **Private networks → Allow** |
| macOS | `oper-macos` → `.dmg` | `xattr -dr com.apple.quarantine /Applications/Oper.app`, then **Allow** *Local Network* |

Installers: GitHub → Actions → **Build apps** → latest run → Artifacts.
All devices must be on the **same Wi-Fi** (not a guest network that isolates devices).

## Checklist

Mark ✅ / ❌ for each pair. F = Fedora, W = Windows, M = macOS.

| # | Test | F↔W | F↔M | W↔M |
|---|---|---|---|---|
| 1 | The other device appears on Home automatically within ~5 seconds | | | |
| 2 | Name & OS are correct (e.g. `CJs-MacBook-Air · macOS`, no `.local`) | | | |
| 3 | Pairing: same 6-digit code on both screens → Codes match on both → 🔒 paired | | | |
| 4 | Decline pairing on one side → the other side sees "cancelled", nothing is stored | | | |
| 5 | Two-way chat, including emoji & long text | | | |
| 6 | Code snippet ("+" menu) shows in monospace + Copy works | | | |
| 7 | Send 1 small file (photo) → Accept → lands in Downloads, "verified ✓" | | | |
| 8 | Send a large file (≥ 1 GB) → progress moves → finishes | | | |
| 9 | Send several files at once (drag & drop) | | | |
| 10 | Same file name twice → the second becomes `name (1).ext` | | | |
| 11 | Decline an offer → the sender sees it was declined | | | |
| 12 | Cancel mid-transfer → no half-written file in Downloads | | | |
| 13 | Close the app on one side → the other shows Offline; reopen → online & still paired | | | |
| 14 | Forget device → pairing is required again | | | |

## If a device doesn't show up

1. Make sure the app is open on both devices and they're on the same Wi-Fi.
2. macOS: **System Settings → Privacy & Security → Local Network → Oper** must be on.
3. Windows: **Windows Security → Firewall → Allow an app** → Oper ticked for *Private*.
   Make sure the Wi-Fi network is set to **Private**, not *Public*.
4. Fallback: add it manually via **Add a remote device** with the other device's IP
   (shown in the "This device" row and the status pill on Home).

Write down the results (plus a screenshot for any ❌) and report them; bugs go into the next issue/PR.
