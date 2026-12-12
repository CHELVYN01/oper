//! Network layer:
//! - discovery: mDNS on the LAN
//! - manual:    manual devices (IP / Tailscale MagicDNS) + status checks
//! - frame:     binary framing `[len][kind][payload]` with size limits
//! - identity:  device certificate (self-signed) + fingerprint
//! - tls:       mutual TLS 1.3, signature verification; trust via `trust`
//! - trust:     trusted device list + 6-digit pairing code
//! - session:   TLS listener + `hello` handshake + pairing
//! - protocol:  message format (hello, chat, file_offer, ...)
//! - sanitize:  cleans text received from the network

pub mod discovery;
pub mod frame;
pub mod identity;
pub mod manual;
pub mod protocol;
pub mod sanitize;
pub mod session;
pub mod tls;
pub mod transfer;
pub mod trust;
