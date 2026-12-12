//! Daftar perangkat tepercaya (hasil pairing) + kode pairing.
//!
//! Disimpan di `<app_data_dir>/trusted_peers.json`: id, nama, sidik jari sertifikat.
//! Koneksi berikutnya dari id yang sama **wajib** memakai sertifikat yang sama.

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

const FILE_NAME: &str = "trusted_peers.json";
pub const MAX_TRUSTED: usize = 256;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Trusted {
    pub id: String,
    pub name: String,
    pub fingerprint: String,
    /// Epoch detik.
    pub paired_at: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrustStatus {
    /// Sudah dipairing, sertifikat cocok.
    Trusted,
    /// Belum pernah dipairing.
    Unknown,
    /// Id dikenal tapi sertifikat berbeda → kemungkinan peniru. Tolak.
    Mismatch,
}

/// Kode 6 digit untuk dibandingkan user di kedua layar. Dihitung dari sidik jari
/// **kedua** sertifikat yang terlihat di sesi TLS, jadi penyusup di tengah (MITM)
/// menghasilkan kode berbeda di masing-masing sisi. Tidak pernah dikirim lewat jaringan.
pub fn pairing_code(fp_a: &str, fp_b: &str) -> String {
    let (lo, hi) = if fp_a <= fp_b {
        (fp_a, fp_b)
    } else {
        (fp_b, fp_a)
    };
    let mut h = Sha256::new();
    h.update(b"oper-pairing-v1\0");
    h.update(lo.as_bytes());
    h.update(b"\0");
    h.update(hi.as_bytes());
    let d = h.finalize();
    let n = u32::from_be_bytes([d[0], d[1], d[2], d[3]]) % 1_000_000;
    format!("{n:06}")
}

#[derive(Default, Serialize, Deserialize)]
struct Saved {
    peers: Vec<Trusted>,
}

pub struct TrustStore {
    path: PathBuf,
    entries: Mutex<Vec<Trusted>>,
}

impl TrustStore {
    /// Muat daftar. Entri tidak valid (file diubah tangan) dibuang.
    pub fn load(dir: &Path) -> Self {
        let path = dir.join(FILE_NAME);
        let saved: Saved = std::fs::read(&path)
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
        let mut entries: Vec<Trusted> = Vec::new();
        for t in saved.peers.into_iter().take(MAX_TRUSTED) {
            let valid = uuid::Uuid::parse_str(&t.id).is_ok()
                && t.fingerprint.len() == 64
                && t.fingerprint
                    .bytes()
                    .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase());
            if valid && !entries.iter().any(|e| e.id == t.id) {
                entries.push(t);
            }
        }
        Self {
            path,
            entries: Mutex::new(entries),
        }
    }

    pub fn check(&self, id: &str, fingerprint: &str) -> TrustStatus {
        match self.lock().iter().find(|t| t.id == id) {
            None => TrustStatus::Unknown,
            Some(t) if t.fingerprint == fingerprint => TrustStatus::Trusted,
            Some(_) => TrustStatus::Mismatch,
        }
    }

    pub fn contains(&self, id: &str) -> bool {
        self.lock().iter().any(|t| t.id == id)
    }

    /// Tambah atau ganti (berdasarkan id).
    pub fn add(&self, t: Trusted) {
        let mut entries = self.lock();
        entries.retain(|e| e.id != t.id);
        if entries.len() >= MAX_TRUSTED {
            entries.remove(0);
        }
        entries.push(t);
        self.save(&entries);
    }

    pub fn remove(&self, id: &str) -> bool {
        let mut entries = self.lock();
        let before = entries.len();
        entries.retain(|e| e.id != id);
        let removed = entries.len() != before;
        if removed {
            self.save(&entries);
        }
        removed
    }

    pub fn list(&self) -> Vec<Trusted> {
        self.lock().clone()
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Vec<Trusted>> {
        self.entries.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn save(&self, entries: &[Trusted]) {
        let saved = Saved {
            peers: entries.to_vec(),
        };
        if let Ok(json) = serde_json::to_vec_pretty(&saved) {
            let _ = std::fs::create_dir_all(self.path.parent().unwrap_or(Path::new(".")))
                .and_then(|_| std::fs::write(&self.path, json));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fp(c: char) -> String {
        std::iter::repeat_n(c, 64).collect()
    }

    #[test]
    fn code_is_symmetric_six_digits() {
        let (a, b) = (fp('a'), fp('b'));
        let code = pairing_code(&a, &b);
        assert_eq!(code, pairing_code(&b, &a));
        assert_eq!(code.len(), 6);
        assert!(code.bytes().all(|c| c.is_ascii_digit()));
    }

    #[test]
    fn mitm_sees_different_codes() {
        let (a, b, m) = (fp('a'), fp('b'), fp('c'));
        // A berbicara dengan M, M berbicara dengan B.
        assert_ne!(pairing_code(&a, &m), pairing_code(&m, &b));
    }

    #[test]
    fn store_check_persist_remove() {
        let dir = std::env::temp_dir().join(format!("oper-trust-{}", uuid::Uuid::new_v4()));
        let s = TrustStore::load(&dir);
        let id = uuid::Uuid::new_v4().to_string();
        assert_eq!(s.check(&id, &fp('a')), TrustStatus::Unknown);
        s.add(Trusted {
            id: id.clone(),
            name: "B".into(),
            fingerprint: fp('a'),
            paired_at: 1,
        });
        let s = TrustStore::load(&dir);
        assert_eq!(s.check(&id, &fp('a')), TrustStatus::Trusted);
        assert_eq!(s.check(&id, &fp('b')), TrustStatus::Mismatch);
        assert!(s.remove(&id));
        assert_eq!(
            TrustStore::load(&dir).check(&id, &fp('a')),
            TrustStatus::Unknown
        );
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn store_drops_tampered_entries() {
        let dir = std::env::temp_dir().join(format!("oper-trust-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let good = uuid::Uuid::new_v4();
        std::fs::write(
            dir.join(FILE_NAME),
            format!(
                r#"{{"peers":[
                {{"id":"{good}","name":"ok","fingerprint":"{}","paired_at":1}},
                {{"id":"not-a-uuid","name":"x","fingerprint":"{}","paired_at":1}},
                {{"id":"{}","name":"short","fingerprint":"abc","paired_at":1}}]}}"#,
                fp('a'),
                fp('a'),
                uuid::Uuid::new_v4()
            ),
        )
        .unwrap();
        assert_eq!(TrustStore::load(&dir).list().len(), 1);
        let _ = std::fs::remove_dir_all(dir);
    }
}
