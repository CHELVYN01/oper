//! Koneksi antar perangkat: listener TLS + handshake `hello` + pairing.
//!
//! Alur setiap koneksi:
//! 1. TCP → **TLS 1.3 mutual** (kedua sisi menunjukkan sertifikat perangkat).
//! 2. Klien kirim `hello`, server validasi lalu balas `hello`.
//! 3. Cek daftar tepercaya: `id` + sidik jari sertifikat lawan bicara.
//!    - cocok → tepercaya → **sesi**: koneksi tetap terbuka, dua arah (chat, nanti file);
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
use tokio::io::{AsyncRead, AsyncWrite, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{Semaphore, mpsc, oneshot};
use tokio_rustls::{TlsAcceptor, TlsConnector};
use uuid::Uuid;

use crate::device::DeviceInfo;
use crate::error::OperError;
use crate::net::discovery::{MAX_META_CHARS, MAX_NAME_CHARS};
use crate::net::frame::{Frame, FrameError, read_frame, write_message};
use crate::net::identity::Identity;
use crate::net::protocol::{ChatFormat, Message, PROTOCOL_VERSION};
use crate::net::sanitize::clean;
use crate::net::tls::{self, SERVER_NAME, peer_fingerprint};
use crate::net::transfer::{OfferFile, TransferCtl};
use crate::net::trust::{TrustStatus, TrustStore, Trusted, pairing_code};

/// Panjang maksimum satu pesan chat (karakter). Lebih panjang → kirim sebagai file.
pub const MAX_CHAT_CHARS: usize = 64 * 1024;
/// Batas pesan masuk per detik per sesi; lewat batas → sesi diputus (anti-spam).
pub const MAX_MESSAGES_PER_SEC: u32 = 30;
const MAX_LANG_CHARS: usize = 32;

#[derive(Debug, Clone)]
pub struct ListenerConfig {
    /// Waktu maksimum dari koneksi masuk sampai TLS + `hello` selesai.
    pub handshake_timeout: Duration,
    /// Koneksi bersamaan maksimum; kelebihannya langsung ditutup.
    pub max_connections: usize,
    /// Waktu maksimum user untuk membandingkan & mengonfirmasi kode pairing.
    pub pair_timeout: Duration,
    /// Waktu maksimum user untuk Accept/Decline kiriman file.
    pub offer_timeout: Duration,
}

impl Default for ListenerConfig {
    fn default() -> Self {
        Self {
            handshake_timeout: Duration::from_secs(5),
            max_connections: 64,
            pair_timeout: Duration::from_secs(60),
            offer_timeout: Duration::from_secs(300),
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
    #[error("Message is too long. Send it as a file")]
    TooLong,
    #[error("Connection closed")]
    SessionClosed,
    #[error("{0}")]
    BadOffer(String),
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
    /// Kiriman file masuk; user menjawab lewat `Node::respond_offer`.
    FileOffer {
        transfer: String,
        peer_id: String,
        name: String,
        files: Vec<OfferFile>,
        total: u64,
    },
    /// Kiriman keluar dimulai (sebelum perangkat lain menjawab).
    TransferOutgoing {
        transfer: String,
        peer_id: String,
        files: Vec<OfferFile>,
        total: u64,
    },
    TransferProgress {
        transfer: String,
        done: u64,
        total: u64,
    },
    /// Selesai: berhasil, ditolak, dibatalkan, atau gagal. `saved` = path file di penerima.
    TransferDone {
        transfer: String,
        ok: bool,
        reason: Option<String>,
        saved: Vec<String>,
    },
    /// Pesan chat masuk dari perangkat tepercaya `peer_id`. `ts` = waktu terima (ms).
    Chat {
        peer_id: String,
        text: String,
        format: ChatFormat,
        lang: Option<String>,
        ts: i64,
    },
}

/// Bersihkan chat masuk: buang karakter kontrol kecuali baris baru & tab.
/// (Bidi dibiarkan: teks RTL sah. UI menampilkan sebagai teks, bukan HTML.)
pub fn clean_chat(text: &str) -> Option<String> {
    if text.chars().count() > MAX_CHAT_CHARS {
        return None;
    }
    let t: String = text
        .chars()
        .filter(|c| !c.is_control() || *c == '\n' || *c == '\t')
        .collect();
    (!t.trim().is_empty()).then_some(t)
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
    /// Sesi terbuka per id perangkat tepercaya: (token sesi, antrean kirim).
    sessions: Mutex<HashMap<String, (Uuid, mpsc::Sender<Message>)>>,
    /// Transfer berjalan / menunggu jawaban.
    pub(crate) transfers: Mutex<HashMap<Uuid, TransferCtl>>,
    /// Folder tujuan file masuk.
    download_dir: Mutex<std::path::PathBuf>,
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
            sessions: Mutex::new(HashMap::new()),
            transfers: Mutex::new(HashMap::new()),
            download_dir: Mutex::new(std::env::temp_dir().join("oper-downloads")),
            events: Box::new(events),
        }))
    }

    pub(crate) fn emit(&self, ev: NodeEvent) {
        (self.events)(ev);
    }

    pub fn set_download_dir(&self, dir: std::path::PathBuf) {
        *self.download_dir.lock().unwrap_or_else(|e| e.into_inner()) = dir;
    }

    pub fn download_dir(&self) -> std::path::PathBuf {
        self.download_dir
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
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

    /// Kirim chat ke perangkat tepercaya `device_id`. Pakai sesi yang ada, atau sambung
    /// ke salah satu `addrs`. Mengembalikan waktu kirim (ms).
    pub async fn send_chat(
        self: &Arc<Self>,
        device_id: &str,
        addrs: &[SocketAddr],
        text: String,
        format: ChatFormat,
    ) -> Result<i64, HandshakeError> {
        if text.chars().count() > MAX_CHAT_CHARS {
            return Err(HandshakeError::TooLong);
        }
        if text.trim().is_empty() {
            return Err(HandshakeError::Unexpected);
        }
        let ts = now_ms();
        let msg = Message::Chat {
            text,
            format,
            lang: None,
            ts,
        };
        if let Some(tx) = self.session(device_id)
            && tx.send(msg.clone()).await.is_ok()
        {
            return Ok(ts);
        }
        // Belum ada sesi / sesi lama putus → sambung baru.
        let mut last = HandshakeError::Unreachable;
        for addr in addrs {
            match self.open_to(*addr, device_id).await {
                Ok(tx) => {
                    return tx
                        .send(msg)
                        .await
                        .map(|_| ts)
                        .map_err(|_| HandshakeError::SessionClosed);
                }
                Err(
                    e @ (HandshakeError::Unreachable
                    | HandshakeError::Timeout
                    | HandshakeError::Tls(_)),
                ) => last = e,
                Err(e) => return Err(e),
            }
        }
        Err(last)
    }

    /// Ada sesi terbuka dengan `device_id`?
    pub fn is_connected(&self, device_id: &str) -> bool {
        self.session(device_id).is_some_and(|tx| !tx.is_closed())
    }

    fn session(&self, device_id: &str) -> Option<mpsc::Sender<Message>> {
        self.lock_sessions()
            .get(device_id)
            .map(|(_, tx)| tx.clone())
    }

    async fn open_to(
        self: &Arc<Self>,
        addr: SocketAddr,
        device_id: &str,
    ) -> Result<mpsc::Sender<Message>, HandshakeError> {
        let (tls, remote) = self.connect_trusted(addr, device_id).await?;
        let (tx, task) = self.start_session(tls, remote, None);
        tokio::spawn(task);
        Ok(tx)
    }

    /// Sambung ke `addr` dan pastikan lawannya perangkat tepercaya `device_id`.
    pub(crate) async fn connect_trusted(
        &self,
        addr: SocketAddr,
        device_id: &str,
    ) -> Result<(tokio_rustls::client::TlsStream<TcpStream>, Remote), HandshakeError> {
        let (tls, v) = self.connect(addr).await?;
        if v.remote.id != device_id {
            return Err(HandshakeError::Unexpected);
        }
        match v.trust {
            TrustStatus::Trusted => Ok((tls, v.remote)),
            TrustStatus::Mismatch => Err(HandshakeError::CertificateChanged),
            TrustStatus::Unknown => Err(HandshakeError::NotPaired),
        }
    }

    /// Coba alamat satu per satu; berhenti pada jawaban final (mis. belum dipairing).
    pub(crate) async fn connect_trusted_any(
        &self,
        addrs: &[SocketAddr],
        device_id: &str,
    ) -> Result<(tokio_rustls::client::TlsStream<TcpStream>, Remote), HandshakeError> {
        let mut last = HandshakeError::Unreachable;
        for addr in addrs {
            match self.connect_trusted(*addr, device_id).await {
                Ok(c) => return Ok(c),
                Err(
                    e @ (HandshakeError::Unreachable
                    | HandshakeError::Timeout
                    | HandshakeError::Tls(_)),
                ) => last = e,
                Err(e) => return Err(e),
            }
        }
        Err(last)
    }

    /// Daftarkan sesi lalu kembalikan antrean kirim + task yang menjalankannya.
    fn start_session<S: AsyncRead + AsyncWrite + Unpin + Send + 'static>(
        self: &Arc<Self>,
        stream: S,
        remote: Remote,
        first: Option<Frame>,
    ) -> (
        mpsc::Sender<Message>,
        impl Future<Output = ()> + Send + 'static,
    ) {
        let (tx, rx) = mpsc::channel::<Message>(64);
        let token = Uuid::new_v4();
        self.lock_sessions()
            .insert(remote.id.clone(), (token, tx.clone()));
        let node = self.clone();
        let task = async move {
            if let Err(e) = node.run_session(stream, rx, &remote.id, first).await
                && !matches!(e, HandshakeError::Frame(FrameError::Closed))
            {
                eprintln!("[oper] sesi dengan {} berakhir: {e}", remote.name);
            }
            let mut sessions = node.lock_sessions();
            if sessions.get(&remote.id).is_some_and(|(t, _)| *t == token) {
                sessions.remove(&remote.id);
            }
        };
        (tx, task)
    }

    async fn run_session<S: AsyncRead + AsyncWrite + Unpin>(
        &self,
        stream: S,
        mut outbox: mpsc::Receiver<Message>,
        peer_id: &str,
        first: Option<Frame>,
    ) -> Result<(), HandshakeError> {
        let (mut rd, mut wr) = tokio::io::split(stream);
        let writer = async {
            while let Some(m) = outbox.recv().await {
                write_message(&mut wr, &m).await?;
            }
            Ok::<_, HandshakeError>(())
        };
        let reader = async {
            let (mut window, mut count) = (tokio::time::Instant::now(), 0u32);
            let mut first = first;
            loop {
                let frame = match first.take() {
                    Some(f) => f,
                    None => read_frame(&mut rd).await?,
                };
                if window.elapsed() >= Duration::from_secs(1) {
                    (window, count) = (tokio::time::Instant::now(), 0);
                }
                count += 1;
                if count > MAX_MESSAGES_PER_SEC {
                    return Err::<(), _>(HandshakeError::Busy);
                }
                // Pesan lain (file, dst.) menyusul; diabaikan untuk kompatibilitas.
                if let Frame::Control(Message::Chat {
                    text, format, lang, ..
                }) = frame
                    && let Some(text) = clean_chat(&text)
                {
                    (self.events)(NodeEvent::Chat {
                        peer_id: peer_id.to_string(),
                        text,
                        format,
                        lang: lang.and_then(|l| clean(Some(&l), MAX_LANG_CHARS)),
                        // Waktu terima lokal: jam pengirim tidak dipercaya.
                        ts: now_ms(),
                    });
                }
            }
        };
        tokio::select! {
            r = writer => r,
            r = reader => r,
        }
    }

    fn lock_sessions(
        &self,
    ) -> std::sync::MutexGuard<'_, HashMap<String, (Uuid, mpsc::Sender<Message>)>> {
        self.sessions.lock().unwrap_or_else(|e| e.into_inner())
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
                let _permit = permit; // dipegang selama sesi → ikut batas koneksi
                if let Err(e) = node.handle(stream).await
                    && !matches!(e, HandshakeError::Frame(FrameError::Closed))
                {
                    eprintln!("[oper] koneksi dari {peer_addr} ditolak: {e}");
                }
            });
        }
    }

    async fn handle(self: &Arc<Self>, tcp: TcpStream) -> Result<(), HandshakeError> {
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
            TrustStatus::Trusted => {
                // Pesan pertama menentukan jenis koneksi: kiriman file atau sesi chat.
                match within(limit, async { Ok(read_frame(&mut tls).await?) }).await? {
                    Frame::Control(Message::FileOffer {
                        transfer,
                        entries,
                        total,
                        ..
                    }) => {
                        self.receive_offer(tls, &v.remote, transfer, entries, total)
                            .await
                    }
                    first => {
                        let (_tx, task) = self.start_session(tls, v.remote, Some(first));
                        task.await;
                        Ok(())
                    }
                }
            }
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

/// Berapa lama menunggu sisa data lawan bicara sebelum menutup koneksi pairing yang gagal.
const PAIR_LINGER: Duration = Duration::from_secs(1);

/// Tunggu jawaban user lokal dan `pair_confirm` lawan bicara (urutan bebas).
///
/// Saat gagal, koneksi ditutup dengan rapi (close_notify, lalu tunggu sebentar jawaban lawan)
/// supaya `pair_confirm { ok: false }` kita sampai. Bila socket ditutup selagi data lawan
/// belum dibaca, OS (terutama macOS) mengirim RST dan lawan kehilangan pesan penolakan.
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
                let _ = wr.shutdown().await;
                if !theirs_ok {
                    let _ = tokio::time::timeout(PAIR_LINGER, &mut theirs).await;
                }
                return Err(HandshakeError::Timeout);
            }
            answer = &mut local, if !mine_ok => {
                let ok = answer.unwrap_or(false);
                if let Err(e) = write_message(&mut wr, &Message::PairConfirm { ok }).await {
                    // Lawan mungkin sudah menolak lalu menutup; utamakan jawabannya bila masih terbaca.
                    if !theirs_ok
                        && let Ok(Ok(Frame::Control(Message::PairConfirm { ok: false }))) =
                            tokio::time::timeout(PAIR_LINGER, &mut theirs).await
                    {
                        return Err(HandshakeError::DeclinedByPeer);
                    }
                    return Err(e.into());
                }
                if !ok {
                    let _ = wr.shutdown().await;
                    if !theirs_ok {
                        let _ = tokio::time::timeout(PAIR_LINGER, &mut theirs).await;
                    }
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

fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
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
    let node = Node::new(local, identity, TrustStore::load(&dir), cfg, events).expect("node");
    node.set_download_dir(dir.join("downloads"));
    node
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

    type Log = Arc<Mutex<Vec<NodeEvent>>>;

    /// Node yang otomatis menjawab prompt pairing dengan `answer` dan mencatat event.
    fn auto_log(name: &str, answer: bool) -> (Arc<Node>, Log) {
        let slot: Arc<Mutex<Option<std::sync::Weak<Node>>>> = Arc::default();
        let log: Log = Arc::default();
        let (s2, log2) = (slot.clone(), log.clone());
        let node = test_node(name, ListenerConfig::default(), move |ev| {
            if let NodeEvent::PairPrompt { peer_id, .. } = &ev {
                let (s3, peer_id) = (s2.clone(), peer_id.clone());
                tokio::spawn(async move {
                    let node = s3.lock().unwrap().as_ref().and_then(|w| w.upgrade());
                    if let Some(n) = node {
                        n.respond(&peer_id, answer);
                    }
                });
            }
            log2.lock().unwrap().push(ev);
        });
        *slot.lock().unwrap() = Some(Arc::downgrade(&node));
        (node, log)
    }

    fn auto(name: &str, answer: bool) -> Arc<Node> {
        auto_log(name, answer).0
    }

    fn chats(log: &Log) -> Vec<(String, String)> {
        log.lock()
            .unwrap()
            .iter()
            .filter_map(|e| match e {
                NodeEvent::Chat { peer_id, text, .. } => Some((peer_id.clone(), text.clone())),
                _ => None,
            })
            .collect()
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
    async fn chat_both_directions_after_pairing() {
        let (server, server_log) = auto_log("Server", true);
        let addr = spawn_test_server(server.clone()).await;
        let (client, client_log) = auto_log("Client", true);
        client.pair(addr).await.unwrap();

        client
            .send_chat(
                &server.local.id,
                &[addr],
                "halo\u{7}".into(),
                ChatFormat::Text,
            )
            .await
            .unwrap();
        tokio::time::sleep(Duration::from_millis(150)).await;
        assert_eq!(
            chats(&server_log),
            vec![(client.local.id.clone(), "halo".to_string())]
        );
        assert!(client.is_connected(&server.local.id));
        assert!(server.is_connected(&client.local.id));

        // Server membalas lewat sesi yang sama (tanpa alamat).
        server
            .send_chat(&client.local.id, &[], "balik".into(), ChatFormat::Code)
            .await
            .unwrap();
        tokio::time::sleep(Duration::from_millis(150)).await;
        assert_eq!(
            chats(&client_log),
            vec![(server.local.id.clone(), "balik".to_string())]
        );
    }

    #[tokio::test]
    async fn chat_to_unpaired_device_is_refused() {
        let server = auto("Server", true);
        let addr = spawn_test_server(server.clone()).await;
        let client = auto("Client", true);
        let err = client
            .send_chat(&server.local.id, &[addr], "hi".into(), ChatFormat::Text)
            .await
            .unwrap_err();
        assert!(matches!(err, HandshakeError::NotPaired), "{err}");
    }

    #[test]
    fn chat_cleaning() {
        assert_eq!(
            clean_chat("a\u{1b}[2Jb\nc\td").as_deref(),
            Some("a[2Jb\nc\td")
        );
        assert_eq!(clean_chat(" \n "), None);
        assert!(clean_chat(&"x".repeat(MAX_CHAT_CHARS + 1)).is_none());
        assert_eq!(clean_chat("مرحبا").as_deref(), Some("مرحبا"));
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
