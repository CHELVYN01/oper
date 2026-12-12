//! Framing di atas TCP/TLS.
//!
//! ```text
//! [u32 BE: len][u8: kind][payload: len - 1 byte]
//! kind 0 = pesan kontrol (JSON `Message`), kind 1 = data biner (isi file)
//! ```
//!
//! Panjang divalidasi **sebelum** memori dialokasikan, jadi prefix palsu "4 GB"
//! tidak bisa menghabiskan RAM.

use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};

use crate::net::protocol::{CHUNK_SIZE, Message};

/// Batas isi satu frame. Cukup untuk chunk data (1 MiB) dan `file_offer` besar.
pub const MAX_FRAME_LEN: usize = 4 * 1024 * 1024;

const KIND_CONTROL: u8 = 0;
const KIND_DATA: u8 = 1;

const _: () = assert!(CHUNK_SIZE <= MAX_FRAME_LEN);

#[derive(Debug, Clone, PartialEq)]
pub enum Frame {
    Control(Message),
    Data(Vec<u8>),
}

#[derive(Debug, thiserror::Error)]
pub enum FrameError {
    #[error("koneksi ditutup")]
    Closed,
    #[error("frame terlalu besar: {0} byte (maks {MAX_FRAME_LEN})")]
    TooLarge(usize),
    #[error("frame kosong")]
    Empty,
    #[error("jenis frame tidak dikenal: {0}")]
    UnknownKind(u8),
    #[error("pesan tidak valid: {0}")]
    BadMessage(#[from] serde_json::Error),
    #[error("jaringan: {0}")]
    Io(#[from] std::io::Error),
}

pub async fn read_frame<R: AsyncRead + Unpin>(r: &mut R) -> Result<Frame, FrameError> {
    let mut len = [0u8; 4];
    match r.read_exact(&mut len).await {
        Ok(_) => {}
        Err(e) if e.kind() == std::io::ErrorKind::UnexpectedEof => return Err(FrameError::Closed),
        Err(e) => return Err(e.into()),
    }
    let len = u32::from_be_bytes(len) as usize;
    if len == 0 {
        return Err(FrameError::Empty);
    }
    let payload_len = len - 1;
    if payload_len > MAX_FRAME_LEN {
        return Err(FrameError::TooLarge(payload_len));
    }
    let kind = r.read_u8().await?;
    if kind != KIND_CONTROL && kind != KIND_DATA {
        return Err(FrameError::UnknownKind(kind));
    }
    let mut payload = vec![0u8; payload_len];
    r.read_exact(&mut payload).await?;
    Ok(match kind {
        KIND_CONTROL => Frame::Control(serde_json::from_slice(&payload)?),
        _ => Frame::Data(payload),
    })
}

pub async fn write_message<W: AsyncWrite + Unpin>(
    w: &mut W,
    msg: &Message,
) -> Result<(), FrameError> {
    let json = serde_json::to_vec(msg)?;
    write_raw(w, KIND_CONTROL, &json).await
}

pub async fn write_data<W: AsyncWrite + Unpin>(w: &mut W, data: &[u8]) -> Result<(), FrameError> {
    write_raw(w, KIND_DATA, data).await
}

async fn write_raw<W: AsyncWrite + Unpin>(
    w: &mut W,
    kind: u8,
    payload: &[u8],
) -> Result<(), FrameError> {
    if payload.len() > MAX_FRAME_LEN {
        return Err(FrameError::TooLarge(payload.len()));
    }
    let len = (payload.len() + 1) as u32;
    w.write_all(&len.to_be_bytes()).await?;
    w.write_u8(kind).await?;
    w.write_all(payload).await?;
    w.flush().await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::net::protocol::{ChatFormat, Message};

    #[tokio::test]
    async fn round_trip_control_and_data() {
        let (mut a, mut b) = tokio::io::duplex(64 * 1024);
        let msg = Message::Chat {
            text: "halo".into(),
            format: ChatFormat::Text,
            lang: None,
            ts: 1,
        };
        write_message(&mut a, &msg).await.unwrap();
        write_data(&mut a, b"\x00\x01\x02").await.unwrap();
        assert_eq!(read_frame(&mut b).await.unwrap(), Frame::Control(msg));
        assert_eq!(
            read_frame(&mut b).await.unwrap(),
            Frame::Data(vec![0, 1, 2])
        );
        drop(a);
        assert!(matches!(read_frame(&mut b).await, Err(FrameError::Closed)));
    }

    #[tokio::test]
    async fn rejects_oversized_prefix_without_reading_body() {
        let mut input: &[u8] = &[0xFF, 0xFF, 0xFF, 0xFF, 0];
        assert!(matches!(
            read_frame(&mut input).await,
            Err(FrameError::TooLarge(_))
        ));
    }

    #[tokio::test]
    async fn rejects_zero_and_unknown_kind() {
        let mut zero: &[u8] = &[0, 0, 0, 0];
        assert!(matches!(
            read_frame(&mut zero).await,
            Err(FrameError::Empty)
        ));
        let mut unknown: &[u8] = &[0, 0, 0, 1, 9];
        assert!(matches!(
            read_frame(&mut unknown).await,
            Err(FrameError::UnknownKind(9))
        ));
    }
}
