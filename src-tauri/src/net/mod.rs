//! Lapisan jaringan:
//! - discovery: mDNS di LAN
//! - manual:    perangkat manual (IP / MagicDNS Tailscale) + cek status
//! - frame:     framing biner `[len][kind][payload]` dengan batas ukuran
//! - identity:  sertifikat perangkat (self-signed) + sidik jari
//! - tls:       TLS 1.3 mutual, verifikasi tanda tangan; kepercayaan via `trust`
//! - trust:     daftar perangkat tepercaya + kode pairing 6 digit
//! - session:   listener TLS + handshake `hello` + pairing
//! - protocol:  format pesan (hello, chat, file_offer, ...)
//! - sanitize:  pembersih teks dari jaringan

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
