---
title: Pair devices
description: Find your devices and make them trust each other.
order: 2
---

## Finding devices

Open Oper on both devices. When they're on the same network, each one appears in the
other's device list within a few seconds — no addresses to type.

For devices on another network, see [Remote devices](../remote/).

## Pairing

Devices must be paired before they can chat or send files. You only do this once per
pair of devices.

1. Select the other device and press **Pair**.
2. Both screens show the same **6-digit code**.
3. Check that the codes are identical, then press **Codes match** on both devices.

The code is never sent over the network: each device calculates it from both devices'
certificates. If someone tried to sit in the middle, the codes would differ — so if they
don't match, press cancel.

You have 60 seconds to answer, and a device shows only one pairing request at a time.

## After pairing

The devices now recognise each other by their certificates. If a device ever shows up
with the same name but a different identity, Oper refuses to connect. If you reinstalled
Oper on that device, **Forget** it and pair again.
