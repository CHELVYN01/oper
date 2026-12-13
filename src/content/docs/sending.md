---
title: Chat & send files
description: Send messages, code snippets and files between paired devices.
order: 3
---

## Chat

Pick a paired device and start typing. Messages go straight to the other device.

- Switch to **code mode** to send a snippet in monospace, ready to copy.
- A badge shows unread messages from other devices.
- Chat history lives **in memory only** — it's gone when you close Oper. Nothing is
  stored on disk or on a server.

## Sending files

Drag files or folders onto the Oper window, or use the **+** menu next to the message box
(**File**, **Folder**, **Photo & video**, **Paste clipboard**, **Code snippet**).

1. The other device gets a card with the names and the total size.
2. It presses **Accept** or **Decline**. Nothing is written before Accept.
3. Oper checks there is enough free space, then streams the files with a progress bar,
   the speed and the time left.

There is no size limit. Files land in the receiver's **Downloads** folder; an existing
file is never overwritten. Every file is checked with a BLAKE3 hash before it's marked
complete.

## Folders

Send a whole folder and it arrives with the same structure inside Downloads. The card shows
how many files it holds and the total size.

## Photos & videos

Photos and videos show up as a gallery with thumbnails, so you can see what arrived at a
glance. The thumbnails are made on the receiving device after the files arrive.

## Clipboard

Press **Ctrl+V** (**⌘V** on macOS) in a chat:

- **Text** is sent as a message. Text too long for one message (over 64 KB) is sent as a `.txt` file instead.
- **An image** is sent as a file.

## Pause, resume, cancel

Either device can **Pause**, **Resume** or **Cancel** a transfer. If the connection drops
— Wi-Fi switches, a laptop goes to sleep — Oper picks up where it stopped instead of
starting over.
