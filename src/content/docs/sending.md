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

Press **Send file** or drag files onto the Oper window.

1. The other device gets a prompt with the file names and total size.
2. It presses **Accept** or **Decline**. Nothing is written before Accept.
3. Oper checks there is enough free space, then streams the files with a progress bar.
   Either side can **Cancel**.

There is no size limit. Files land in the receiver's **Downloads** folder; an existing
file is never overwritten. Every file is checked with a BLAKE3 hash before it's marked
complete.

## Coming soon

- Whole folders, keeping their structure
- Photos & videos with previews
- Clipboard (text or image)
- Resuming a transfer after the connection drops — today a dropped connection means
  sending again from the start
