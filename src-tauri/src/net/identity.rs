//! Cryptographic device identity: self-signed certificate + private key.
//!
//! Created once, stored at `<app_data_dir>/identity.{crt,key}.der`.
//! The fingerprint (SHA-256 of the certificate) is used for pairing & pinning.

use std::path::Path;

use rustls::pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer};
use sha2::{Digest, Sha256};

use crate::error::OperError;

const CERT_FILE: &str = "identity.crt.der";
const KEY_FILE: &str = "identity.key.der";

pub struct Identity {
    pub cert: CertificateDer<'static>,
    key: PrivatePkcs8KeyDer<'static>,
    /// SHA-256 of the certificate, lowercase hex (64 characters).
    pub fingerprint: String,
}

impl std::fmt::Debug for Identity {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // Never print the private key.
        f.debug_struct("Identity")
            .field("fingerprint", &self.fingerprint)
            .finish_non_exhaustive()
    }
}

impl Identity {
    /// Create a new identity (ECDSA P-256).
    pub fn generate() -> Result<Self, OperError> {
        let ck = rcgen::generate_simple_self_signed(vec!["oper.local".to_string()])
            .map_err(|e| OperError::Identity(e.to_string()))?;
        let cert = ck.cert.der().clone();
        let key = PrivatePkcs8KeyDer::from(ck.signing_key.serialize_der());
        Ok(Self {
            fingerprint: fingerprint(&cert),
            cert,
            key,
        })
    }

    /// Load the stored identity, or create & store one if missing / corrupt.
    pub fn load_or_create(dir: &Path) -> Result<Self, OperError> {
        let (cert_path, key_path) = (dir.join(CERT_FILE), dir.join(KEY_FILE));
        if let (Ok(cert), Ok(key)) = (std::fs::read(&cert_path), std::fs::read(&key_path)) {
            let id = Self {
                fingerprint: fingerprint(&cert),
                cert: CertificateDer::from(cert),
                key: PrivatePkcs8KeyDer::from(key),
            };
            if id.is_usable() {
                return Ok(id);
            }
            eprintln!("[oper] stored identity is corrupt, creating a new one");
        }
        let id = Self::generate()?;
        std::fs::create_dir_all(dir)?;
        std::fs::write(&cert_path, id.cert.as_ref())?;
        write_private(&key_path, id.key.secret_pkcs8_der())?;
        Ok(id)
    }

    pub fn key(&self) -> PrivateKeyDer<'static> {
        PrivateKeyDer::Pkcs8(self.key.clone_key())
    }

    fn is_usable(&self) -> bool {
        crate::net::tls::server_config(self).is_ok()
    }
}

/// SHA-256 of the certificate DER, lowercase hex.
pub fn fingerprint(cert_der: &[u8]) -> String {
    Sha256::digest(cert_der)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// Write the key file with mode 0600 (Unix) — readable by the owner only.
fn write_private(path: &Path, data: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    let mut opts = std::fs::OpenOptions::new();
    opts.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o600);
    }
    opts.open(path)?.write_all(data)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identity_is_stable_and_private() {
        let dir = std::env::temp_dir().join(format!("oper-id-{}", uuid::Uuid::new_v4()));
        let a = Identity::load_or_create(&dir).unwrap();
        let b = Identity::load_or_create(&dir).unwrap();
        assert_eq!(a.fingerprint, b.fingerprint);
        assert_eq!(a.fingerprint.len(), 64);
        assert!(!format!("{a:?}").contains("key:"));
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(dir.join(KEY_FILE))
                .unwrap()
                .permissions()
                .mode();
            assert_eq!(mode & 0o777, 0o600);
        }
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn corrupt_identity_is_replaced() {
        let dir = std::env::temp_dir().join(format!("oper-id-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join(CERT_FILE), b"junk").unwrap();
        std::fs::write(dir.join(KEY_FILE), b"junk").unwrap();
        assert!(Identity::load_or_create(&dir).unwrap().is_usable());
        let _ = std::fs::remove_dir_all(dir);
    }
}
