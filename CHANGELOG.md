# Changelog

What changed in each Oper release. The newest is at the top.
Each `## [x.y.z]` section is also used as the GitHub release notes for tag `vx.y.z`.

## [0.2.0] — 2026-12-13

First version ready for daily use on **Linux, Windows and macOS**.

### New
- **Send whole folders.** The folder structure is kept on the other device.
- **Photos & videos** show up as a gallery with thumbnails.
- **Paste from the clipboard** (Ctrl+V): images are sent as files, text as a message.
  Very long text can be sent as a `.txt` file.
- **Transfers survive a dropped connection.** They pick up where they stopped instead of starting over.
  You can **pause and resume** them from either device, and see the speed and the time left.
- **Notifications** when a device wants to send you something, and when it has arrived
  (only while Oper's window isn't in front).
- **Runs in the background.** Closing the window keeps Oper in the tray so files can still arrive.
  Quit with Ctrl+Q / ⌘Q or from the tray. Optional **Start at login**.
- **Dark theme.** Follows your system, or pick Light / Dark in the menu on the home screen.

### Notes
- GNOME needs the AppIndicator extension to show the tray icon (see the README).
- macOS builds are not notarized; see the README for the one-time steps.
- Android is planned but on hold.

## [0.1.0] — 2026-12-12

Preview of the desktop app: automatic discovery on the local network and manual / Tailscale devices,
pairing with a 6-digit code, encrypted chat (TLS 1.3) with code snippets, and file transfer of any size
with Accept / Decline, progress, disk-space check and integrity check.
