//! Lapisan jaringan:
//! - discovery: mDNS di LAN
//! - manual:    perangkat manual (IP / MagicDNS Tailscale) + cek status
//! - frame:     framing biner `[len][kind][payload]` dengan batas ukuran
//! - session:   listener TCP + handshake `hello`
//! - protocol:  format pesan (hello, chat, file_offer, ...)
//! - sanitize:  pembersih teks dari jaringan

pub mod discovery;
pub mod frame;
pub mod manual;
pub mod protocol;
pub mod sanitize;
pub mod session;
