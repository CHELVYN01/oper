//! Lapisan jaringan:
//! - discovery: mDNS di LAN
//! - manual:    perangkat manual (IP / MagicDNS Tailscale) + cek status
//! - protocol:  format pesan (hello, chat, file_offer, ...)
//! - listener / transfer: menyusul

pub mod discovery;
pub mod manual;
pub mod protocol;
