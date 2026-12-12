//! Lapisan jaringan:
//! - discovery: mDNS di LAN (+ peer manual menyusul)
//! - protocol:  format pesan (hello, chat, file_offer, ...)
//! - listener / transfer: menyusul

pub mod discovery;
pub mod protocol;
