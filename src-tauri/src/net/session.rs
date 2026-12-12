//! Listener TCP + handshake `hello`.
//!
//! Alur: klien kirim `hello` → server validasi, balas `hello` → keduanya validasi.
//! Belum ada pairing/TLS (tugas berikutnya): setelah `hello` koneksi ditutup.
//!
//! Pertahanan: batas waktu handshake (anti-slowloris), batas koneksi bersamaan
//! (anti-flood), batas ukuran frame (lihat `frame`), validasi isi `hello`.

use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;

use serde::Serialize;
use tokio::io::{AsyncRead, AsyncWrite};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::Semaphore;
use uuid::Uuid;

use crate::device::DeviceInfo;
use crate::net::discovery::{MAX_META_CHARS, MAX_NAME_CHARS};
use crate::net::frame::{Frame, FrameError, read_frame, write_message};
use crate::net::protocol::{Message, PROTOCOL_VERSION};
use crate::net::sanitize::clean;

#[derive(Debug, Clone)]
pub struct ListenerConfig {
    /// Waktu maksimum dari koneksi masuk sampai `hello` diterima.
    pub handshake_timeout: Duration,
    /// Koneksi bersamaan maksimum; kelebihannya langsung ditutup.
    pub max_connections: usize,
}

impl Default for ListenerConfig {
    fn default() -> Self {
        Self {
            handshake_timeout: Duration::from_secs(5),
            max_connections: 64,
        }
    }
}

/// Identitas perangkat lain setelah `hello` tervalidasi.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Remote {
    pub id: String,
    pub name: String,
    pub os: String,
    pub version: String,
}

#[derive(Debug, thiserror::Error)]
pub enum HandshakeError {
    #[error("waktu handshake habis")]
    Timeout,
    #[error("versi protokol berbeda: kita {ours}, mereka {theirs}")]
    VersionMismatch { ours: u32, theirs: u32 },
    #[error("pesan pertama bukan hello")]
    NotHello,
    #[error("terhubung ke diri sendiri")]
    SelfConnection,
    #[error(transparent)]
    Frame(#[from] FrameError),
}

/// `hello` milik perangkat ini.
pub fn local_hello(local: &DeviceInfo) -> Message {
    Message::Hello {
        proto: PROTOCOL_VERSION,
        id: Uuid::parse_str(&local.id).unwrap_or_else(|_| Uuid::nil()),
        name: local.name.clone(),
        os: local.os.clone(),
        version: local.version.clone(),
    }
}

/// Validasi `hello` dari lawan bicara dan bersihkan isinya.
pub fn validate_hello(msg: Message, own_id: &str) -> Result<Remote, HandshakeError> {
    let Message::Hello {
        proto,
        id,
        name,
        os,
        version,
    } = msg
    else {
        return Err(HandshakeError::NotHello);
    };
    if proto != PROTOCOL_VERSION {
        return Err(HandshakeError::VersionMismatch {
            ours: PROTOCOL_VERSION,
            theirs: proto,
        });
    }
    let id = id.to_string();
    if id == own_id {
        return Err(HandshakeError::SelfConnection);
    }
    Ok(Remote {
        name: clean(Some(&name), MAX_NAME_CHARS).unwrap_or_else(|| id.clone()),
        os: clean(Some(&os), MAX_META_CHARS).unwrap_or_else(|| "unknown".into()),
        version: clean(Some(&version), MAX_META_CHARS).unwrap_or_else(|| "0".into()),
        id,
    })
}

async fn read_hello<S: AsyncRead + Unpin>(
    s: &mut S,
    own_id: &str,
) -> Result<Remote, HandshakeError> {
    match read_frame(s).await? {
        Frame::Control(msg) => validate_hello(msg, own_id),
        Frame::Data(_) => Err(HandshakeError::NotHello),
    }
}

/// Sisi server: tunggu `hello`, validasi, balas.
pub async fn accept_handshake<S: AsyncRead + AsyncWrite + Unpin>(
    s: &mut S,
    local: &DeviceInfo,
    timeout: Duration,
) -> Result<Remote, HandshakeError> {
    tokio::time::timeout(timeout, async {
        let remote = read_hello(s, &local.id).await?;
        write_message(s, &local_hello(local)).await?;
        Ok(remote)
    })
    .await
    .map_err(|_| HandshakeError::Timeout)?
}

/// Sisi klien: kirim `hello`, tunggu balasan, validasi.
pub async fn connect_handshake<S: AsyncRead + AsyncWrite + Unpin>(
    s: &mut S,
    local: &DeviceInfo,
    timeout: Duration,
) -> Result<Remote, HandshakeError> {
    tokio::time::timeout(timeout, async {
        write_message(s, &local_hello(local)).await?;
        read_hello(s, &local.id).await
    })
    .await
    .map_err(|_| HandshakeError::Timeout)?
}

/// Sambung ke `addr` dan lakukan handshake (dipakai cek status perangkat manual).
pub async fn hello(
    addr: SocketAddr,
    local: &DeviceInfo,
    timeout: Duration,
) -> Result<Remote, HandshakeError> {
    let mut stream = tokio::time::timeout(timeout, TcpStream::connect(addr))
        .await
        .map_err(|_| HandshakeError::Timeout)?
        .map_err(FrameError::from)?;
    connect_handshake(&mut stream, local, timeout).await
}

/// Bind listener. Port 0 = port acak (untuk tes).
pub async fn bind(port: u16) -> std::io::Result<TcpListener> {
    TcpListener::bind(("0.0.0.0", port)).await
}

/// Terima koneksi selamanya. Tiap koneksi ditangani di task sendiri, dibatasi
/// `max_connections`; koneksi berlebih langsung ditutup.
pub async fn serve(listener: TcpListener, local: DeviceInfo, cfg: ListenerConfig) {
    let local = Arc::new(local);
    let slots = Arc::new(Semaphore::new(cfg.max_connections));
    loop {
        let Ok((mut stream, peer_addr)) = listener.accept().await else {
            continue;
        };
        let Ok(permit) = slots.clone().try_acquire_owned() else {
            drop(stream); // penuh → tolak
            continue;
        };
        let (local, timeout) = (local.clone(), cfg.handshake_timeout);
        tokio::spawn(async move {
            let _permit = permit;
            if let Err(e) = accept_handshake(&mut stream, &local, timeout).await
                && !matches!(e, HandshakeError::Frame(FrameError::Closed))
            {
                eprintln!("[oper] handshake dari {peer_addr} ditolak: {e}");
            }
            // Belum ada sesi (pairing/TLS menyusul) → tutup.
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn device(name: &str) -> DeviceInfo {
        DeviceInfo {
            id: Uuid::new_v4().to_string(),
            name: name.into(),
            os: "linux".into(),
            version: "0.1.0".into(),
            port: 0,
        }
    }

    #[tokio::test]
    async fn handshake_over_real_socket() {
        let listener = bind(0).await.unwrap();
        let addr = listener.local_addr().unwrap();
        let server = device("Server");
        let server_id = server.id.clone();
        tokio::spawn(serve(listener, server, ListenerConfig::default()));

        let client = device("Client");
        let remote = hello(addr, &client, Duration::from_secs(2)).await.unwrap();
        assert_eq!(remote.id, server_id);
        assert_eq!(remote.name, "Server");
        assert_eq!(remote.os, "linux");
    }

    #[test]
    fn rejects_wrong_version_and_self() {
        let me = device("Me");
        let wrong = Message::Hello {
            proto: PROTOCOL_VERSION + 1,
            id: Uuid::new_v4(),
            name: "x".into(),
            os: "linux".into(),
            version: "9".into(),
        };
        assert!(matches!(
            validate_hello(wrong, &me.id),
            Err(HandshakeError::VersionMismatch { .. })
        ));
        assert!(matches!(
            validate_hello(local_hello(&me), &me.id),
            Err(HandshakeError::SelfConnection)
        ));
    }
}
