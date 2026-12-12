---
title: Remote devices & Tailscale
description: Reach devices that aren't on your local network.
order: 4
---

Automatic discovery only works on the same local network. For anything else, add the
device by address.

## Add a device by address

Press **Add device** and enter one of:

| Form | Example |
|---|---|
| IP address | `192.168.0.34` |
| Host and port | `192.168.0.34:53317` |
| IPv6 with port | `[fd7a:115c::1]:53317` |
| Tailscale MagicDNS name | `laptop-b.tailnet-name.ts.net` |

Without a port, Oper uses **53317**. Oper checks every 10 seconds whether the device is
online. Pair it as usual — see [Pair devices](../pairing/).

## Using Tailscale

[Tailscale](https://tailscale.com) puts your devices on one private network wherever they
are. Install it on both devices, sign in to the same tailnet, then add the other device
by its Tailscale IP (`100.x.y.z`) or MagicDNS name.

Traffic between your devices is still Oper's own TLS 1.3 connection, inside Tailscale's
encrypted tunnel.
