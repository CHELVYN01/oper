//! Identitas perangkat lokal.

use std::path::Path;

use serde::Serialize;
use uuid::Uuid;

/// Port default listener Oper.
pub const DEFAULT_PORT: u16 = 53317;

#[derive(Debug, Clone, Serialize)]
pub struct DeviceInfo {
    pub id: String,
    pub name: String,
    pub os: String,
    pub version: String,
    pub port: u16,
}

impl DeviceInfo {
    /// Info perangkat ini. `data_dir` dipakai untuk menyimpan ID tetap.
    ///
    /// Override untuk pengujian: `OPER_NAME`, `OPER_PORT`.
    pub fn local(data_dir: &Path) -> Self {
        let name = std::env::var("OPER_NAME").ok().unwrap_or_else(|| {
            hostname::get()
                .ok()
                .and_then(|h| h.into_string().ok())
                .unwrap_or_else(|| "Perangkat".into())
        });
        let port = std::env::var("OPER_PORT")
            .ok()
            .and_then(|p| p.parse().ok())
            .unwrap_or(DEFAULT_PORT);
        Self {
            id: load_or_create_id(data_dir),
            name,
            os: std::env::consts::OS.into(),
            version: env!("CARGO_PKG_VERSION").into(),
            port,
        }
    }
}

/// Baca ID perangkat dari `data_dir/device_id`, atau buat baru bila belum ada.
/// Bila gagal menulis, tetap kembalikan ID baru (hanya berlaku sesi ini).
pub fn load_or_create_id(data_dir: &Path) -> String {
    let path = data_dir.join("device_id");
    if let Ok(id) = std::fs::read_to_string(&path) {
        let id = id.trim();
        if Uuid::parse_str(id).is_ok() {
            return id.to_string();
        }
    }
    let id = Uuid::new_v4().to_string();
    let _ = std::fs::create_dir_all(data_dir).and_then(|_| std::fs::write(&path, &id));
    id
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn device_id_is_stable() {
        let dir = std::env::temp_dir().join(format!("oper-test-{}", Uuid::new_v4()));
        let a = load_or_create_id(&dir);
        let b = load_or_create_id(&dir);
        assert_eq!(a, b);
        assert!(Uuid::parse_str(&a).is_ok());
        let _ = std::fs::remove_dir_all(dir);
    }
}
