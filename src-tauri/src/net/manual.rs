//! Perangkat yang ditambahkan manual: IP, `host:port`, atau nama MagicDNS Tailscale.
//!
//! mDNS tidak menyeberang tailnet, jadi perangkat jauh ditambahkan lewat sini.
//! Yang disimpan hanya alamat target (`manual_peers.json`), bukan isi chat.

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::device::{DEFAULT_PORT, DeviceInfo};
use crate::net::discovery::{Peer, Via};
use crate::net::session::{self, Remote};

/// Panjang maksimum nama host (RFC 1035).
pub const MAX_HOST_LEN: usize = 253;
/// Batas jumlah perangkat manual.
pub const MAX_MANUAL_PEERS: usize = 64;
/// Batas waktu resolve DNS, koneksi TCP, dan handshake saat mengecek status.
pub const PROBE_TIMEOUT: Duration = Duration::from_secs(3);
/// Jeda antar pengecekan status.
pub const PROBE_INTERVAL: Duration = Duration::from_secs(10);

const FILE_NAME: &str = "manual_peers.json";

/// Alamat perangkat manual yang sudah divalidasi.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Target {
    pub host: String,
    pub port: u16,
}

/// Pesan error ditampilkan langsung di UI (bahasa Inggris).
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum TargetError {
    #[error("Enter an IP address or host name")]
    Empty,
    #[error("That address is too long")]
    TooLong,
    #[error("Use an IP address or host name, optionally with :port (no http://, paths or spaces)")]
    Invalid,
    #[error("Port must be a number from 1 to 65535")]
    BadPort,
    #[error("This device is already in your list")]
    Duplicate,
    #[error("You can add up to {MAX_MANUAL_PEERS} devices")]
    TooMany,
}

impl Target {
    /// Validasi input user. Menerima `1.2.3.4`, `1.2.3.4:5`, `::1`, `[::1]:5`,
    /// `host`, `host:5`. Nama host diubah ke huruf kecil, titik di akhir dibuang.
    pub fn parse(input: &str) -> Result<Self, TargetError> {
        let input = input.trim();
        if input.is_empty() {
            return Err(TargetError::Empty);
        }
        if input.len() > MAX_HOST_LEN + 8 {
            return Err(TargetError::TooLong);
        }
        if input.contains("://")
            || input.chars().any(|c| c.is_whitespace() || c.is_control())
            || input.contains(['/', '\\', '@', '?', '#'])
        {
            return Err(TargetError::Invalid);
        }

        // IP tanpa port: "1.2.3.4" atau "fd7a::1".
        if let Ok(ip) = input.parse::<IpAddr>() {
            return Ok(Self {
                host: ip.to_string(),
                port: DEFAULT_PORT,
            });
        }
        // IPv6 dengan port: "[::1]:5" atau "[::1]".
        if let Some(rest) = input.strip_prefix('[') {
            let (ip, after) = rest.split_once(']').ok_or(TargetError::Invalid)?;
            let ip: Ipv6Addr = ip.parse().map_err(|_| TargetError::Invalid)?;
            let port = match after {
                "" => DEFAULT_PORT,
                p => parse_port(p.strip_prefix(':').ok_or(TargetError::Invalid)?)?,
            };
            return Ok(Self {
                host: ip.to_string(),
                port,
            });
        }
        // "host" atau "host:port" (IPv4 juga lewat sini).
        let (host, port) = match input.split_once(':') {
            None => (input, DEFAULT_PORT),
            Some((h, p)) if !p.contains(':') => (h, parse_port(p)?),
            Some(_) => return Err(TargetError::Invalid),
        };
        if let Ok(ip) = host.parse::<Ipv4Addr>() {
            return Ok(Self {
                host: ip.to_string(),
                port,
            });
        }
        Ok(Self {
            host: valid_hostname(host)?,
            port,
        })
    }

    /// ID stabil untuk UI & penyimpanan.
    pub fn id(&self) -> String {
        format!("manual:{}:{}", self.host, self.port)
    }

    /// Nama tampilan: IP apa adanya, nama host → label pertama (`laptop-b.x.ts.net` → `laptop-b`).
    pub fn display_name(&self) -> String {
        if self.host.parse::<IpAddr>().is_ok() {
            return self.host.clone();
        }
        self.host
            .split('.')
            .next()
            .unwrap_or(&self.host)
            .to_string()
    }

    /// `Tailscale` bila alamatnya milik Tailscale, selain itu `Manual`.
    pub fn via(&self) -> Via {
        let ts = match self.host.parse::<IpAddr>() {
            Ok(ip) => is_tailscale_ip(ip),
            Err(_) => self.host.ends_with(".ts.net"),
        };
        if ts { Via::Tailscale } else { Via::Manual }
    }
}

fn parse_port(p: &str) -> Result<u16, TargetError> {
    match p.parse::<u16>() {
        Ok(0) | Err(_) => Err(TargetError::BadPort),
        Ok(port) => Ok(port),
    }
}

fn valid_hostname(host: &str) -> Result<String, TargetError> {
    let host = host.strip_suffix('.').unwrap_or(host).to_ascii_lowercase();
    if host.is_empty() {
        return Err(TargetError::Invalid);
    }
    if host.len() > MAX_HOST_LEN {
        return Err(TargetError::TooLong);
    }
    let ok = host.split('.').all(|label| {
        !label.is_empty()
            && label.len() <= 63
            && !label.starts_with('-')
            && !label.ends_with('-')
            && label
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-')
    });
    if ok {
        Ok(host)
    } else {
        Err(TargetError::Invalid)
    }
}

/// 100.64.0.0/10 (CGNAT, dipakai Tailscale) atau fd7a:115c:a1e0::/48.
pub fn is_tailscale_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => {
            let o = v4.octets();
            o[0] == 100 && (o[1] & 0xc0) == 64
        }
        IpAddr::V6(v6) => {
            let s = v6.segments();
            s[0] == 0xfd7a && s[1] == 0x115c && s[2] == 0xa1e0
        }
    }
}

/// Hasil cek status satu perangkat manual.
#[derive(Debug, Clone, Default)]
pub struct ProbeResult {
    /// Alamat IP hasil resolve.
    pub addrs: Vec<String>,
    /// Identitas dari `hello` bila lawannya app Oper; `None` = offline / bukan Oper.
    pub remote: Option<Remote>,
}

/// Resolve alamat lalu lakukan handshake `hello`. "Online" hanya bila lawannya
/// benar-benar app Oper dengan versi protokol yang sama.
pub async fn probe(target: &Target, local: &DeviceInfo) -> ProbeResult {
    let addrs: Vec<std::net::SocketAddr> = match tokio::time::timeout(
        PROBE_TIMEOUT,
        tokio::net::lookup_host((target.host.as_str(), target.port)),
    )
    .await
    {
        Ok(Ok(it)) => it.take(8).collect(),
        _ => return ProbeResult::default(),
    };
    let ips = addrs.iter().map(|a| a.ip().to_string()).collect();
    for addr in &addrs {
        if let Ok(remote) = session::hello(*addr, local, PROBE_TIMEOUT).await {
            return ProbeResult {
                addrs: ips,
                remote: Some(remote),
            };
        }
    }
    ProbeResult {
        addrs: ips,
        remote: None,
    }
}

#[derive(Debug, Clone)]
struct Entry {
    target: Target,
    addrs: Vec<String>,
    remote: Option<Remote>,
}

#[derive(Default, Serialize, Deserialize)]
struct Saved {
    targets: Vec<Target>,
}

/// Daftar perangkat manual (thread-safe), disimpan ke `<data_dir>/manual_peers.json`.
pub struct ManualPeers {
    path: PathBuf,
    entries: Mutex<Vec<Entry>>,
}

impl ManualPeers {
    /// Muat daftar tersimpan. Entri yang tidak valid (file diubah tangan) dibuang.
    pub fn load(data_dir: &Path) -> Self {
        let path = data_dir.join(FILE_NAME);
        let saved: Saved = std::fs::read(&path)
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
        let mut entries: Vec<Entry> = Vec::new();
        for t in saved.targets.into_iter().take(MAX_MANUAL_PEERS) {
            let Ok(t) = Target::parse(&format!("{}:{}", bracket(&t.host), t.port)) else {
                continue;
            };
            if !entries.iter().any(|e| e.target == t) {
                entries.push(Entry {
                    target: t,
                    addrs: Vec::new(),
                    remote: None,
                });
            }
        }
        Self {
            path,
            entries: Mutex::new(entries),
        }
    }

    pub fn add(&self, target: Target) -> Result<(), TargetError> {
        let mut entries = self.lock();
        if entries.iter().any(|e| e.target == target) {
            return Err(TargetError::Duplicate);
        }
        if entries.len() >= MAX_MANUAL_PEERS {
            return Err(TargetError::TooMany);
        }
        entries.push(Entry {
            target,
            addrs: Vec::new(),
            remote: None,
        });
        self.save(&entries);
        Ok(())
    }

    /// Hapus berdasarkan `Target::id()`. `true` bila ada yang dihapus.
    pub fn remove(&self, id: &str) -> bool {
        let mut entries = self.lock();
        let before = entries.len();
        entries.retain(|e| e.target.id() != id);
        let removed = entries.len() != before;
        if removed {
            self.save(&entries);
        }
        removed
    }

    pub fn targets(&self) -> Vec<Target> {
        self.lock().iter().map(|e| e.target.clone()).collect()
    }

    /// Perbarui hasil probe. `true` bila ada perubahan yang perlu dikirim ke UI.
    pub fn set_status(&self, target: &Target, result: ProbeResult) -> bool {
        let mut entries = self.lock();
        match entries.iter_mut().find(|e| &e.target == target) {
            Some(e) if e.remote != result.remote || e.addrs != result.addrs => {
                e.remote = result.remote;
                e.addrs = result.addrs;
                true
            }
            _ => false,
        }
    }

    pub fn peers(&self) -> Vec<Peer> {
        self.lock()
            .iter()
            .map(|e| Peer {
                id: e.target.id(),
                // Nama & OS asli dari `hello` bila pernah tersambung.
                name: e
                    .remote
                    .as_ref()
                    .map_or_else(|| e.target.display_name(), |r| r.name.clone()),
                os: e
                    .remote
                    .as_ref()
                    .map_or_else(|| "unknown".into(), |r| r.os.clone()),
                version: e
                    .remote
                    .as_ref()
                    .map(|r| r.version.clone())
                    .unwrap_or_default(),
                addrs: if e.addrs.is_empty() {
                    vec![e.target.host.clone()]
                } else {
                    e.addrs.clone()
                },
                port: e.target.port,
                via: e.target.via(),
                online: e.remote.is_some(),
            })
            .collect()
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Vec<Entry>> {
        self.entries.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn save(&self, entries: &[Entry]) {
        let saved = Saved {
            targets: entries.iter().map(|e| e.target.clone()).collect(),
        };
        if let Ok(json) = serde_json::to_vec_pretty(&saved) {
            let _ = std::fs::create_dir_all(self.path.parent().unwrap_or(Path::new(".")))
                .and_then(|_| std::fs::write(&self.path, json));
        }
    }
}

fn bracket(host: &str) -> String {
    if host.contains(':') {
        format!("[{host}]")
    } else {
        host.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn t(host: &str, port: u16) -> Target {
        Target {
            host: host.into(),
            port,
        }
    }

    #[test]
    fn parses_common_inputs() {
        assert_eq!(
            Target::parse("192.168.1.20"),
            Ok(t("192.168.1.20", DEFAULT_PORT))
        );
        assert_eq!(
            Target::parse(" 192.168.1.20:5000 "),
            Ok(t("192.168.1.20", 5000))
        );
        assert_eq!(
            Target::parse("fd7a:115c:a1e0::1"),
            Ok(t("fd7a:115c:a1e0::1", DEFAULT_PORT))
        );
        assert_eq!(Target::parse("[::1]:9"), Ok(t("::1", 9)));
        assert_eq!(
            Target::parse("Laptop-B.tail1234.ts.net."),
            Ok(t("laptop-b.tail1234.ts.net", DEFAULT_PORT))
        );
        assert_eq!(Target::parse("laptop-b:7000"), Ok(t("laptop-b", 7000)));
    }

    #[test]
    fn rejects_bad_ports() {
        for bad in ["host:0", "host:65536", "host:", "host:abc", "[::1]:x"] {
            assert!(Target::parse(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn classifies_tailscale() {
        assert_eq!(
            Target::parse("100.101.102.103").unwrap().via(),
            Via::Tailscale
        );
        assert_eq!(Target::parse("100.128.0.1").unwrap().via(), Via::Manual);
        assert_eq!(
            Target::parse("laptop.tail1.ts.net").unwrap().via(),
            Via::Tailscale
        );
        assert_eq!(Target::parse("192.168.0.5").unwrap().via(), Via::Manual);
    }

    #[test]
    fn display_name() {
        assert_eq!(
            Target::parse("laptop-b.tail1.ts.net")
                .unwrap()
                .display_name(),
            "laptop-b"
        );
        assert_eq!(
            Target::parse("10.0.0.2").unwrap().display_name(),
            "10.0.0.2"
        );
    }

    #[test]
    fn store_add_remove_persist() {
        let dir = std::env::temp_dir().join(format!("oper-manual-{}", uuid::Uuid::new_v4()));
        let store = ManualPeers::load(&dir);
        let a = Target::parse("10.0.0.2").unwrap();
        store.add(a.clone()).unwrap();
        assert_eq!(store.add(a.clone()), Err(TargetError::Duplicate));
        store
            .add(Target::parse("[fd7a:115c:a1e0::9]:7").unwrap())
            .unwrap();

        let reloaded = ManualPeers::load(&dir);
        assert_eq!(reloaded.targets().len(), 2);
        assert!(reloaded.remove(&a.id()));
        assert!(!reloaded.remove(&a.id()));
        assert_eq!(ManualPeers::load(&dir).targets().len(), 1);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn store_drops_tampered_entries() {
        let dir = std::env::temp_dir().join(format!("oper-manual-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join(FILE_NAME),
            r#"{"targets":[{"host":"ok.lan","port":1},{"host":"evil host/../x","port":1},{"host":"a","port":0}]}"#,
        )
        .unwrap();
        let store = ManualPeers::load(&dir);
        assert_eq!(store.targets(), vec![t("ok.lan", 1)]);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn status_change_detection() {
        let dir = std::env::temp_dir().join(format!("oper-manual-{}", uuid::Uuid::new_v4()));
        let store = ManualPeers::load(&dir);
        let a = Target::parse("10.0.0.2").unwrap();
        store.add(a.clone()).unwrap();
        let online = || ProbeResult {
            addrs: vec!["10.0.0.2".into()],
            remote: Some(Remote {
                id: uuid::Uuid::new_v4().to_string(),
                name: "Laptop-B".into(),
                os: "windows".into(),
                version: "0.1.0".into(),
            }),
        };
        let first = online();
        assert!(store.set_status(&a, first.clone()));
        assert!(!store.set_status(&a, first));
        let p = &store.peers()[0];
        assert!(p.online);
        assert_eq!((p.name.as_str(), p.os.as_str()), ("Laptop-B", "windows"));
        assert!(store.set_status(&a, ProbeResult::default()));
        assert!(!store.peers()[0].online);
        assert_eq!(store.peers()[0].name, "10.0.0.2");
        let _ = std::fs::remove_dir_all(dir);
    }

    fn device(name: &str) -> DeviceInfo {
        DeviceInfo {
            id: uuid::Uuid::new_v4().to_string(),
            name: name.into(),
            os: "linux".into(),
            version: "0.1.0".into(),
            port: 0,
        }
    }

    #[tokio::test]
    async fn probe_online_only_for_real_oper() {
        let me = device("Me");

        // App Oper sungguhan → online + identitas asli.
        let listener = session::bind(0).await.unwrap();
        let port = listener.local_addr().unwrap().port();
        tokio::spawn(session::serve(
            listener,
            device("Laptop-B"),
            Default::default(),
        ));
        let r = probe(&t("127.0.0.1", port), &me).await;
        assert_eq!(r.addrs, vec!["127.0.0.1"]);
        assert_eq!(r.remote.map(|r| r.name).as_deref(), Some("Laptop-B"));

        // Port terbuka tapi bukan Oper (diam saja) → offline.
        let other = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = other.local_addr().unwrap().port();
        assert!(probe(&t("127.0.0.1", port), &me).await.remote.is_none());

        // Port tertutup → offline.
        drop(other);
        assert!(probe(&t("127.0.0.1", port), &me).await.remote.is_none());
    }
}
