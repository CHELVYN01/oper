---
title: Background & notifications
description: Keep Oper running in the tray, get notified, start at login, pick a theme.
order: 4
---

## Closing the window

Closing the window does **not** quit Oper. It keeps running in the system tray so other
devices can still find you and send you files. The first time you close it after starting
Oper, a notification reminds you that it's still running.

Click the tray icon to bring the window back.

## Quitting

- Press **Ctrl+Q** (**⌘Q** on macOS), or
- choose **Quit Oper** from the tray menu, or
- open the menu under your device name at the top of the home screen and choose
  **Quit Oper**.

## Notifications

When Oper's window isn't in front, you get a notification when a device wants to send you
something and when a transfer has arrived. Open Oper to **Accept** or **Decline** — nothing
is saved from the notification alone.

The first time, your system may ask whether Oper may show notifications.

## Start at login

Open the menu under your device name on the home screen and turn on **Start at login**. Oper
then starts in the tray, without opening a window. It is off by default.

## Light or dark

The same menu has **Theme**: **System** (follows your OS), **Light** or **Dark**.

## Linux: no tray icon on GNOME

Plain GNOME (for example on Fedora) doesn't show tray icons on its own. Install the
AppIndicator extension, log out and back in, then enable it:

```bash
sudo dnf install gnome-shell-extension-appindicator
gnome-extensions enable appindicatorsupport@rgcjonas.gmail.com
```

Ubuntu ships this extension already. Most other desktops (KDE Plasma, Cinnamon, XFCE) show the icon without extra steps. Without
a tray icon, Oper still runs; reopen it from your app launcher.
