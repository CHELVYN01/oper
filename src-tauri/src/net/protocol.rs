//! Pesan antar perangkat. Dokumentasi: `.agents/protocol.md` (update bersamaan).
#![allow(dead_code)] // dipakai mulai tugas listener/handshake

use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Versi protokol. Naikkan bila format pesan berubah tidak kompatibel;
/// perangkat dengan `proto` berbeda ditolak saat handshake.
pub const PROTOCOL_VERSION: u32 = 1;

/// Ukuran chunk data file. File dialirkan per chunk → tanpa batas ukuran.
pub const CHUNK_SIZE: usize = 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Message {
    Hello {
        proto: u32,
        id: Uuid,
        name: String,
        os: String,
        version: String,
    },
    /// Minta pairing. Kode TIDAK dikirim: masing-masing sisi menghitungnya sendiri.
    PairRequest,
    PairConfirm {
        ok: bool,
    },
    Chat {
        text: String,
        #[serde(default)]
        format: ChatFormat,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        lang: Option<String>,
        ts: i64,
    },
    FileOffer {
        transfer: Uuid,
        kind: OfferKind,
        entries: Vec<Entry>,
        total: u64,
    },
    FileAccept {
        transfer: Uuid,
        resume_from: Vec<u64>,
    },
    FileReject {
        transfer: Uuid,
        reason: RejectReason,
    },
    FileChunk {
        transfer: Uuid,
        index: u32,
        offset: u64,
    },
    FileDone {
        transfer: Uuid,
        index: u32,
        blake3: String,
    },
    TransferPause {
        transfer: Uuid,
    },
    TransferResume {
        transfer: Uuid,
        resume_from: Vec<u64>,
    },
    TransferCancel {
        transfer: Uuid,
    },
    /// Penerima → pengirim: semua file tersimpan & hash cocok.
    TransferComplete {
        transfer: Uuid,
    },
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChatFormat {
    #[default]
    Text,
    Code,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OfferKind {
    Files,
    Folder,
    Media,
    Clipboard,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RejectReason {
    Declined,
    NoSpace,
}

/// Satu file dalam tawaran. `path` relatif, pemisah `/`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Entry {
    pub path: String,
    pub size: u64,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chat_defaults_to_text_format() {
        let m: Message = serde_json::from_str(r#"{"type":"chat","text":"halo","ts":1}"#).unwrap();
        assert_eq!(
            m,
            Message::Chat {
                text: "halo".into(),
                format: ChatFormat::Text,
                lang: None,
                ts: 1
            }
        );
    }

    #[test]
    fn file_offer_round_trip() {
        let m = Message::FileOffer {
            transfer: Uuid::nil(),
            kind: OfferKind::Folder,
            entries: vec![Entry {
                path: "a/b.txt".into(),
                size: 3,
            }],
            total: 3,
        };
        let json = serde_json::to_string(&m).unwrap();
        assert!(json.contains(r#""type":"file_offer""#));
        assert!(json.contains(r#""kind":"folder""#));
        assert_eq!(serde_json::from_str::<Message>(&json).unwrap(), m);
    }

    #[test]
    fn reject_reason_is_snake_case() {
        let m = Message::FileReject {
            transfer: Uuid::nil(),
            reason: RejectReason::NoSpace,
        };
        assert!(
            serde_json::to_string(&m)
                .unwrap()
                .contains(r#""reason":"no_space""#)
        );
    }
}
