//! Koneksi antar perangkat: listener TLS + handshake `hello` + pairing.
//!
//! Alur setiap koneksi:
//! 1. TCP → **TLS 1.3 mutual** (kedua sisi menunjukkan sertifikat perangkat).
//! 2. Klien kirim `hello`, server validasi lalu balas `hello`.
//! 3. Cek daftar tepercaya: `id` + sidik jari sertifikat lawan bicara.
//!    - cocok → tepercaya (sesi chat/file menyusul; sementara koneksi ditutup);
//!    - `id` dikenal tapi sertifikat beda → tolak (kemungkinan peniru);
//!    - belum dikenal → hanya `pair_request` yang diterima.
//! 4. Pairing: kedua layar menampilkan kode 6 digit (dari sidik jari kedua sertifikat,
//!    tidak pernah dikirim). Masing-masing user menekan konfirmasi → kirim `pair_confirm`.
//!    Hanya bila **keduanya** setuju, perangkat disimpan sebagai tepercaya.
//!
//! Pertahanan: timeout handshake (anti-slowloris), batas koneksi (anti-flood), batas
//! ukuran frame, validasi `hello`, satu prompt pairing masuk sekaligus (anti-spam),
//! timeout pairing.

use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use rustls::pki_types::ServerName;
use serde::Serialize;
use tokio::io::{AsyncRead, AsyncWrite};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{Semaphore, oneshot};
use tokio_rustls::{TlsAcceptor, TlsConnector};
use uuid::Uuid;

use crate::device::DeviceInfo;
use crate::error::OperError;
use crate::net::discovery::{MAX_META_CHARS, MAX_NAME_CHARS};
use crate::net::frame::{Frame, FrameError, read_frame, write_message};
use crate::net::identity::Identity;
use crate::net::protocol::{Message, PROTOCOL_VERSION};
use crate::net::sanitize::clean;
use crate::net::tls::{self, SERVER_NAME, peer_fingerprint};
use crate::net::trust::{TrustStatus, TrustStore, Trusted, pairing_code};

#[derive(Debug, Clone)]
pub struct ListenerConfig {
    /// Waktu maksimum dari koneksi masuk sampai TLS + `hello` selesai.
    pub handshake_timeout: Duration,
    /// Koneksi bersamaan maksimum; kelebihannya langsung ditutup.
    pub max_connections: usize,
    /// Waktu maksimum user untuk membandingkan & mengonfirmasi kode pairing.
    pub pair_timeout: Duration,
}

impl Default for ListenerConfig {
    fn default() -> Self {
        Self {
            handshake_timeout: Duration::from_secs(5),
            max_connections: 64,
            pair_timeout: Duration::from_secs(60),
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

/// Hasil koneksi + `hello`: siapa lawannya dan apakah ia tepercaya.
#[derive(Debug, Clone)]
pub struct Verified {
    pub remote: Remote,
    pub fingerprint: String,
    pub trust: TrustStatus,
}

/// Pesan error juga tampil di UI → bahasa Inggris.
#[derive(Debug, thiserror::Error)]
pub enum HandshakeError {
    #[error("Timed out")]
    Timeout,
    #[error("Device is unreachable")]
    Unreachable,
    #[error("Secure connection failed: {0}")]
    Tls(String),
    #[error("Device sent no certificate")]
    NoCertificate,
    #[error("Incompatible Oper version (ours {ours}, theirs {theirs})")]
    VersionMismatch { ours: u32, theirs: u32 },
    #[error("Device did not say hello")]
    NotHello,
    #[error("That is this device")]
    SelfConnection,
    #[error("Device identity changed. Forget it and pair again")]
    CertificateChanged,
    #[error("Device is not paired")]
    NotPaired,
    #[error("Another pairing is in progress")]
    Busy,
    #[error("Pairing cancelled")]
    Declined,
    #[error("The other device declined")]
    DeclinedByPeer,
    #[error("Unexpected message")]
    Unexpected,
    #[error(transparent)]
    Frame(#[from] FrameError),
}

/// Event untuk UI.
#[derive(Debug, Clone, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum NodeEvent {
    /// Tampilkan kode; user menjawab lewat `Node::respond(peer_id, ..)`.
    PairPrompt {
        peer_id: String,
        name: String,
        code: String,
        incoming: bool,
    },
    PairDone {
        peer_id: String,
        ok: bool,
        reason: Option<String>,
    },
    /// Daftar tepercaya berubah.
    TrustChanged,
}

type Events = Box<dyn Fn(NodeEvent) + Send + Sync>;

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

fn tls_err(e: std::io::Error) -> HandshakeError {
    HandshakeError::Tls(e.to_string())
}

async fn within<T>(
    limit: Duration,
    f: impl Future<Output = Result<T, HandshakeError>>,
) -> Result<T, HandshakeError> {
    tokio::time::timeout(limit, f)
        .await
        .map_err(|_| HandshakeError::Timeout)?
}

/// Perangkat ini di jaringan: identitas, daftar tepercaya, pairing yang menunggu user.
pub struct Node {
    pub local: DeviceInfo,
    pub identity: Identity,
    pub trust: TrustStore,
    pub cfg: ListenerConfig,
    acceptor: TlsAcceptor,
    connector: TlsConnector,
    /// Pairing yang menunggu jawaban user, per id perangkat lain.
    pending: Mutex<HashMap<String, oneshot::Sender<bool>>>,
    events: Events,
}

impl Node {
    pub fn new(
        local: DeviceInfo,
        identity: Identity,
        trust: TrustStore,
        cfg: ListenerConfig,
        events: impl Fn(NodeEvent) + Send + Sync + 'static,
    ) -> Result<Arc<Self>, OperError> {
        Ok(Arc::new(Self {
            acceptor: TlsAcceptor::from(tls::server_config(&identity)?),
            connector: TlsConnector::from(tls::client_config(&identity)?),
            local,
            identity,
            trust,
            cfg,
            pending: Mutex::new(HashMap::new()),
            events: Box::new(events),
        }))
    }

    /// Jawaban user atas `PairPrompt`. `false` bila tidak ada pairing yang menunggu.
    pub fn respond(&self, peer_id: &str, accept: bool) -> bool {
        match self.lock_pending().remove(peer_id) {
            Some(tx) => tx.send(accept).is_ok(),
            None => false,
        }
    }

    /// Lupakan perangkat tepercaya.
    pub fn forget(&self, device_id: &str) -> bool {
        let removed = self.trust.remove(device_id);
        if removed {
            (self.events)(NodeEvent::TrustChanged);
        }
        removed
    }

    /// Sambung, TLS, `hello`, lalu tutup. Dipakai cek status perangkat.
    pub async fn probe(&self, addr: SocketAddr) -> Result<Verified, HandshakeError> {
        self.connect(addr).await.map(|(_, v)| v)
    }

    /// Pairing dengan perangkat di `addr` (sisi yang memulai). Sudah tepercaya → langsung ok.
    pub async fn pair(&self, addr: SocketAddr) -> Result<Remote, HandshakeError> {
        let (mut tls, v) = self.connect(addr).await?;
        match v.trust {
            TrustStatus::Trusted => return Ok(v.remote),
            TrustStatus::Mismatch => return Err(HandshakeError::CertificateChanged),
            TrustStatus::Unknown => {}
        }
        write_message(&mut tls, &Message::PairRequest).await?;
        self.run_pairing(tls, &v, false).await?;
        Ok(v.remote)
    }

    async fn connect(
        &self,
        addr: SocketAddr,
    ) -> Result<(tokio_rustls::client::TlsStream<TcpStream>, Verified), HandshakeError> {
        let limit = self.cfg.handshake_timeout;
        let tcp = tokio::time::timeout(limit, TcpStream::connect(addr))
            .await
            .map_err(|_| HandshakeError::Unreachable)?
            .map_err(|_| HandshakeError::Unreachable)?;
        within(limit, async {
            let name = ServerName::try_from(SERVER_NAME)
                .map_err(|e| HandshakeError::Tls(e.to_string()))?;
            let mut tls = self.connector.connect(name, tcp).await.map_err(tls_err)?;
            let fingerprint =
                peer_fingerprint(tls.get_ref().1).ok_or(HandshakeError::NoCertificate)?;
            write_message(&mut tls, &local_hello(&self.local)).await?;
            let remote = read_hello(&mut tls, &self.local.id).await?;
            let trust = self.trust.check(&remote.id, &fingerprint);
            Ok((
                tls,
                Verified {
                    remote,
                    fingerprint,
                    trust,
                },
            ))
        })
        .await
    }

    /// Terima koneksi selamanya. Tiap koneksi di task sendiri, dibatasi `max_connections`.
    pub async fn serve(self: Arc<Self>, listener: TcpListener) {
        let slots = Arc::new(Semaphore::new(self.cfg.max_connections));
        loop {
            let Ok((stream, peer_addr)) = listener.accept().await else {
                continue;
            };
            let Ok(permit) = slots.clone().try_acquire_owned() else {
                drop(stream); // penuh → tolak
                continue;
            };
            let node = self.clone();
            tokio::spawn(async move {
                let _permit = permit;
                if let Err(e) = node.handle(stream).await
                    && !matches!(e, HandshakeError::Frame(FrameError::Closed))
                {
                    eprintln!("[oper] koneksi dari {peer_addr} ditolak: {e}");
                }
            });
        }
    }

    async fn handle(&self, tcp: TcpStream) -> Result<(), HandshakeError> {
        let limit = self.cfg.handshake_timeout;
        let (mut tls, v) = within(limit, async {
            let mut tls = self.acceptor.accept(tcp).await.map_err(tls_err)?;
            let fingerprint =
                peer_fingerprint(tls.get_ref().1).ok_or(HandshakeError::NoCertificate)?;
            let remote = read_hello(&mut tls, &self.local.id).await?;
            write_message(&mut tls, &local_hello(&self.local)).await?;
            let trust = self.trust.check(&remote.id, &fingerprint);
            Ok((
                tls,
                Verified {
                    remote,
                    fingerprint,
                    trust,
                },
            ))
        })
        .await?;

        match v.trust {
            TrustStatus::Mismatch => Err(HandshakeError::CertificateChanged),
            // Sesi chat/file menyusul; sementara cukup sampai sini.
            TrustStatus::Trusted => Ok(()),
            TrustStatus::Unknown => {
                match within(limit, async { Ok(read_frame(&mut tls).await?) }).await? {
                    Frame::Control(Message::PairRequest) => self.run_pairing(tls, &v, true).await,
                    _ => Err(HandshakeError::NotPaired),
                }
            }
        }
    }

    /// Tampilkan kode, tunggu konfirmasi kedua pihak, simpan sebagai tepercaya bila sah.
    async fn run_pairing<S: AsyncRead + AsyncWrite + Unpin>(
        &self,
        mut stream: S,
        v: &Verified,
        incoming: bool,
    ) -> Result<(), HandshakeError> {
        let peer_id = v.remote.id.clone();
        let rx = {
            let mut pending = self.lock_pending();
            // Masuk: hanya satu prompt sekaligus (anti-spam). Keluar: satu per perangkat.
            if (incoming && !pending.is_empty()) || pending.contains_key(&peer_id) {
                None
            } else {
                let (tx, rx) = oneshot::channel();
                pending.insert(peer_id.clone(), tx);
                Some(rx)
            }
        };
        let Some(rx) = rx else {
            let _ = write_message(&mut stream, &Message::PairConfirm { ok: false }).await;
            return Err(HandshakeError::Busy);
        };
        (self.events)(NodeEvent::PairPrompt {
            peer_id: peer_id.clone(),
            name: v.remote.name.clone(),
            code: pairing_code(&self.identity.fingerprint, &v.fingerprint),
            incoming,
        });

        let result = confirm(stream, rx, self.cfg.pair_timeout).await;
        self.lock_pending().remove(&peer_id);

        if result.is_ok() {
            self.trust.add(Trusted {
                id: peer_id.clone(),
                name: v.remote.name.clone(),
                fingerprint: v.fingerprint.clone(),
                paired_at: now_secs(),
            });
            (self.events)(NodeEvent::TrustChanged);
        }
        (self.events)(NodeEvent::PairDone {
            peer_id,
            ok: result.is_ok(),
            reason: result.as_ref().err().map(ToString::to_string),
        });
        result
    }

    fn lock_pending(&self) -> std::sync::MutexGuard<'_, HashMap<String, oneshot::Sender<bool>>> {
        self.pending.lock().unwrap_or_else(|e| e.into_inner())
    }
}

/// Tunggu jawaban user lokal dan `pair_confirm` lawan bicara (urutan bebas).
async fn confirm<S: AsyncRead + AsyncWrite + Unpin>(
    stream: S,
    mut local: oneshot::Receiver<bool>,
    limit: Duration,
) -> Result<(), HandshakeError> {
    let (mut rd, mut wr) = tokio::io::split(stream);
    let deadline = tokio::time::sleep(limit);
    let theirs = read_frame(&mut rd);
    tokio::pin!(deadline, theirs);
    let (mut mine_ok, mut theirs_ok) = (false, false);
    while !(mine_ok && theirs_ok) {
        tokio::select! {
            _ = &mut deadline => {
                let _ = write_message(&mut wr, &Message::PairConfirm { ok: false }).await;
                return Err(HandshakeError::Timeout);
            }
            answer = &mut local, if !mine_ok => {
                let ok = answer.unwrap_or(false);
                write_message(&mut wr, &Message::PairConfirm { ok }).await?;
                if !ok {
                    return Err(HandshakeError::Declined);
                }
                mine_ok = true;
            }
            frame = &mut theirs, if !theirs_ok => match frame? {
                Frame::Control(Message::PairConfirm { ok: true }) => theirs_ok = true,
                Frame::Control(Message::PairConfirm { ok: false }) => return Err(HandshakeError::DeclinedByPeer),
                _ => return Err(HandshakeError::Unexpected),
            },
        }
    }
    Ok(())
}

fn now_secs() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

/// Bind listener. Port 0 = port acak (untuk tes).
pub async fn bind(port: u16) -> std::io::Result<TcpListener> {
    TcpListener::bind(("0.0.0.0", port)).await
}

/// Node untuk tes & `fake_peer`: identitas + daftar tepercaya di folder sementara.
pub fn test_node(
    name: &str,
    cfg: ListenerConfig,
    events: impl Fn(NodeEvent) + Send + Sync + 'static,
) -> Arc<Node> {
    let dir = std::env::temp_dir().join(format!("oper-node-{}", Uuid::new_v4()));
    let local = DeviceInfo {
        id: Uuid::new_v4().to_string(),
        name: name.into(),
        os: "linux".into(),
        version: env!("CARGO_PKG_VERSION").into(),
        port: 0,
    };
    let identity = Identity::generate().expect("identitas");
    Node::new(local, identity, TrustStore::load(&dir), cfg, events).expect("node")
}

/// Jalankan `node` di port acak localhost. Mengembalikan alamatnya.
pub async fn spawn_test_server(node: Arc<Node>) -> SocketAddr {
    let listener = bind(0).await.expect("bind");
    let port = listener.local_addr().expect("addr").port();
    tokio::spawn(node.serve(listener));
    ([127, 0, 0, 1], port).into()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Node yang otomatis menjawab prompt pairing dengan `answer`.
    fn auto(name: &str, answer: bool) -> Arc<Node> {
        let slot: Arc<Mutex<Option<std::sync::Weak<Node>>>> = Arc::default();
        let s2 = slot.clone();
        let node = test_node(name, ListenerConfig::default(), move |ev| {
            if let NodeEvent::PairPrompt { peer_id, .. } = ev {
                let s3 = s2.clone();
                tokio::spawn(async move {
                    let node = s3.lock().unwrap().as_ref().and_then(|w| w.upgrade());
                    if let Some(n) = node {
                        n.respond(&peer_id, answer);
                    }
                });
            }
        });
        *slot.lock().unwrap() = Some(Arc::downgrade(&node));
        node
    }

    #[tokio::test]
    async fn tls_hello_then_unknown() {
        let server = auto("Server", true);
        let addr = spawn_test_server(server.clone()).await;
        let client = auto("Client", true);
        let v = client.probe(addr).await.unwrap();
        assert_eq!(v.remote.id, server.local.id);
        assert_eq!(v.remote.name, "Server");
        assert_eq!(v.fingerprint, server.identity.fingerprint);
        assert_eq!(v.trust, TrustStatus::Unknown);
    }

    #[tokio::test]
    async fn pairing_both_confirm_trusts_both_sides() {
        let server = auto("Server", true);
        let addr = spawn_test_server(server.clone()).await;
        let client = auto("Client", true);
        let remote = client.pair(addr).await.unwrap();
        assert_eq!(remote.id, server.local.id);
        assert_eq!(
            client.probe(addr).await.unwrap().trust,
            TrustStatus::Trusted
        );
        assert_eq!(
            server
                .trust
                .check(&client.local.id, &client.identity.fingerprint),
            TrustStatus::Trusted
        );
    }

    #[tokio::test]
    async fn pairing_declined_trusts_nobody() {
        let server = auto("Server", false);
        let addr = spawn_test_server(server.clone()).await;
        let client = auto("Client", true);
        assert!(matches!(
            client.pair(addr).await,
            Err(HandshakeError::DeclinedByPeer)
        ));
        assert!(server.trust.list().is_empty());
        assert!(client.trust.list().is_empty());
    }

    #[test]
    fn rejects_wrong_version_and_self() {
        let me = DeviceInfo {
            id: Uuid::new_v4().to_string(),
            name: "Me".into(),
            os: "linux".into(),
            version: "0.1.0".into(),
            port: 0,
        };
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
