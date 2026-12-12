//! Messages between devices. Docs: `.agents/protocol.md` (update both together).
#![allow(dead_code)] // used from the listener/handshake task on

use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Protocol version. Bump it when the message format changes incompatibly;
/// devices with a different `proto` are rejected during the handshake.
pub const PROTOCOL_VERSION: u32 = 1;

/// Size of a file data chunk. Files stream chunk by chunk → no size limit.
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
    /// Request pairing. The code is NOT sent: each side computes it on its own.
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
    /// Sender → receiver (in-band): "I'm going on". As the first message of a new connection:
    /// "continue this transfer". Receiver → sender: where to continue (`resume_from` per entry,
    /// `finished` = indexes already saved). Empty lists when only lifting a pause.
    TransferResume {
        transfer: Uuid,
        resume_from: Vec<u64>,
        #[serde(default)]
        finished: Vec<u32>,
    },
    TransferCancel {
        transfer: Uuid,
    },
    /// Receiver → sender: all files saved & hashes match.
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

/// One file in an offer. `path` is relative, separator `/`.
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
        let m: Message = serde_json::from_str(r#"{"type":"chat","text":"hello","ts":1}"#).unwrap();
        assert_eq!(
            m,
            Message::Chat {
                text: "hello".into(),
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
