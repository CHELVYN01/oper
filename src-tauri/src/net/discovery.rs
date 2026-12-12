//! Discovery perangkat di LAN via mDNS (`_oper._tcp.local.`).
//!
//! Tidak bergantung pada Tauri: perubahan daftar perangkat dikirim lewat callback.

use std::collections::HashMap;
use std::net::IpAddr;
use std::sync::{Arc, Mutex};

use mdns_sd::{ServiceDaemon, ServiceEvent, ServiceInfo};
use serde::{Deserialize, Serialize};

use crate::device::DeviceInfo;
use crate::error::OperError;

pub const SERVICE_TYPE: &str = "_oper._tcp.local.";

/// Batas panjang field dari TXT record. Data mDNS datang dari siapa pun di jaringan,
/// jadi diperlakukan sebagai input tak tepercaya.
pub const MAX_NAME_CHARS: usize = 64;
pub const MAX_META_CHARS: usize = 16;

/// Cara perangkat ditemukan.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Via {
    /// Ditemukan otomatis lewat mDNS.
    Lan,
    /// Ditambahkan manual (IP / nama host).
    Manual,
    /// Ditambahkan manual, alamatnya milik Tailscale (100.64.0.0/10, `*.ts.net`).
    Tailscale,
}

/// Perangkat lain yang terlihat.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Peer {
    pub id: String,
    pub name: String,
    pub os: String,
    pub version: String,
    pub addrs: Vec<String>,
    pub port: u16,
    pub via: Via,
    /// Untuk `lan`: selalu `true` (masih mengumumkan diri).
    /// Untuk manual: port Oper bisa dijangkau saat terakhir dicek.
    pub online: bool,
}

impl Peer {
    /// Ubah hasil resolve mDNS menjadi `Peer`.
    /// `None` bila `id` bukan UUID atau belum ada alamat IP yang bisa dipakai.
    /// Field teks dibersihkan dari karakter kontrol dan dipotong panjangnya.
    pub fn from_service(info: &ServiceInfo) -> Option<Self> {
        let id = uuid::Uuid::parse_str(info.get_property_val_str("id")?)
            .ok()?
            .to_string();
        let mut addrs: Vec<IpAddr> = info.get_addresses().iter().copied().collect();
        // IPv4 dulu, lalu IPv6; abaikan link-local IPv6 (butuh scope id).
        addrs.retain(|a| match a {
            IpAddr::V4(_) => true,
            IpAddr::V6(v6) => (v6.segments()[0] & 0xffc0) != 0xfe80,
        });
        if addrs.is_empty() {
            return None;
        }
        addrs.sort_by_key(|a| (a.is_ipv6(), *a));
        Some(Self {
            name: clean(info.get_property_val_str("name"), MAX_NAME_CHARS)
                .unwrap_or_else(|| id.clone()),
            os: clean(info.get_property_val_str("os"), MAX_META_CHARS)
                .unwrap_or_else(|| "unknown".into()),
            version: clean(info.get_property_val_str("ver"), MAX_META_CHARS)
                .unwrap_or_else(|| "0".into()),
            addrs: addrs.iter().map(ToString::to_string).collect(),
            port: info.get_port(),
            via: Via::Lan,
            online: true,
            id,
        })
    }
}

/// Buang karakter kontrol & format (mis. bidi override), rapikan spasi, potong ke `max`
/// karakter. `None` bila hasilnya kosong.
fn clean(value: Option<&str>, max: usize) -> Option<String> {
    let s: String = value?
        .chars()
        .filter(|c| !c.is_control() && !is_bidi_control(*c))
        .take(max)
        .collect::<String>()
        .trim()
        .to_string();
    (!s.is_empty()).then_some(s)
}

fn is_bidi_control(c: char) -> bool {
    matches!(c, '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
}

type PeerMap = Arc<Mutex<HashMap<String, Peer>>>;

/// Handle discovery yang sedang berjalan. Saat di-drop, perangkat ini
/// mengumumkan "pamit" sehingga hilang dari daftar perangkat lain.
pub struct Discovery {
    daemon: ServiceDaemon,
    fullname: String,
    peers: PeerMap,
}

impl Discovery {
    /// Mulai advertise perangkat ini dan cari perangkat lain.
    /// `on_change` dipanggil (dari thread latar) setiap daftar berubah.
    pub fn start<F>(local: &DeviceInfo, on_change: F) -> Result<Self, OperError>
    where
        F: Fn(Vec<Peer>) + Send + 'static,
    {
        let daemon = ServiceDaemon::new()?;

        let props = [
            ("id", local.id.as_str()),
            ("name", local.name.as_str()),
            ("os", local.os.as_str()),
            ("ver", local.version.as_str()),
        ];
        // Instance & host name memakai ID agar unik walau nama perangkat sama.
        let host = format!("oper-{}.local.", local.id);
        let service = ServiceInfo::new(SERVICE_TYPE, &local.id, &host, "", local.port, &props[..])?
            .enable_addr_auto();
        let fullname = service.get_fullname().to_string();
        daemon.register(service)?;

        let peers: PeerMap = Arc::default();
        let rx = daemon.browse(SERVICE_TYPE)?;
        let own_id = local.id.clone();
        let map = peers.clone();

        std::thread::Builder::new()
            .name("oper-discovery".into())
            .spawn(move || {
                while let Ok(event) = rx.recv() {
                    let changed = match event {
                        ServiceEvent::ServiceResolved(info) => match Peer::from_service(&info) {
                            Some(peer) if peer.id != own_id => {
                                let mut m = lock(&map);
                                let old = m.insert(info.get_fullname().to_string(), peer.clone());
                                old.as_ref() != Some(&peer)
                            }
                            _ => false,
                        },
                        ServiceEvent::ServiceRemoved(_, fullname) => {
                            lock(&map).remove(&fullname).is_some()
                        }
                        _ => false,
                    };
                    if changed {
                        on_change(snapshot(&map));
                    }
                }
            })?;

        Ok(Self {
            daemon,
            fullname,
            peers,
        })
    }

    /// Daftar perangkat saat ini, urut nama.
    pub fn peers(&self) -> Vec<Peer> {
        snapshot(&self.peers)
    }
}

impl Drop for Discovery {
    fn drop(&mut self) {
        if let Ok(rx) = self.daemon.unregister(&self.fullname) {
            let _ = rx.recv_timeout(std::time::Duration::from_millis(500));
        }
        let _ = self.daemon.shutdown();
    }
}

fn lock(map: &PeerMap) -> std::sync::MutexGuard<'_, HashMap<String, Peer>> {
    map.lock().unwrap_or_else(|e| e.into_inner())
}

fn snapshot(map: &PeerMap) -> Vec<Peer> {
    let mut list: Vec<Peer> = lock(map).values().cloned().collect();
    list.sort_by(|a, b| {
        a.name
            .to_lowercase()
            .cmp(&b.name.to_lowercase())
            .then(a.id.cmp(&b.id))
    });
    list
}

#[cfg(test)]
mod tests {
    use super::*;

    const ID: &str = "16a0f209-34cc-40a9-b992-0a47f6acc6e8";

    fn service(props: &[(&str, &str)], ip: &str) -> ServiceInfo {
        ServiceInfo::new(SERVICE_TYPE, "x", "x.local.", ip, 53317, props).unwrap()
    }

    #[test]
    fn peer_from_complete_txt() {
        let info = service(
            &[
                ("id", ID),
                ("name", "Laptop-B"),
                ("os", "linux"),
                ("ver", "0.1.0"),
            ],
            "fe80::1,192.168.1.20,10.0.0.5",
        );
        let p = Peer::from_service(&info).unwrap();
        assert_eq!(p.id, ID);
        assert_eq!(p.name, "Laptop-B");
        assert_eq!(p.addrs, vec!["10.0.0.5", "192.168.1.20"]);
        assert_eq!(p.port, 53317);
        assert_eq!(p.via, Via::Lan);
    }

    #[test]
    fn peer_without_id_is_ignored() {
        let info = service(&[("name", "Asing")], "192.168.1.9");
        assert!(Peer::from_service(&info).is_none());
    }

    #[test]
    fn peer_without_usable_addr_is_ignored() {
        let info = service(&[("id", ID)], "fe80::1");
        assert!(Peer::from_service(&info).is_none());
    }

    #[test]
    fn peer_name_falls_back_to_id() {
        let info = service(&[("id", ID)], "192.168.1.9");
        assert_eq!(Peer::from_service(&info).unwrap().name, ID);
    }
}
