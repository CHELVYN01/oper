//! Send files with no size limit.
//!
//! Flow (a **separate** TLS connection per transfer, so chat is never held up):
//! 1. Sender: `file_offer` (file list + sizes) as the first message after `hello`.
//! 2. The receiver validates names & sizes, then shows an **Accept / Decline** card.
//! 3. Accept → check disk space → `file_accept`; not enough → `file_reject{no_space}`.
//! 4. The sender streams chunk by chunk (`file_chunk` + data frame ≤ 1 MiB), then `file_done` + BLAKE3.
//! 5. The receiver writes to a hidden `.part`, hashes BLAKE3 on the fly, and only
//!    renames to the final name if size & hash match. Then `transfer_complete`.
//!
//! Folders: the sender walks them (symlinks are never followed, special files skipped) and sends
//! every file with its relative path (`Photos/2026/a.jpg`); the receiver recreates the structure.
//! Empty sub-folders are not sent — only files.
//!
//! Cancel from either side → `transfer_cancel` + the connection closes; `.part` is deleted.
//! Network data is untrusted: file names are strictly filtered, byte counts are capped by
//! the offered sizes, chunks must arrive in order, data before Accept → connection dropped.

use std::collections::{HashMap, HashSet};
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use serde::Serialize;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use tokio::sync::{mpsc, oneshot, watch};
use tokio::time::Instant;
use uuid::Uuid;

use crate::net::frame::{Frame, FrameError, read_frame, write_data, write_message};
use crate::net::protocol::{CHUNK_SIZE, Entry, Message, OfferKind, RejectReason};
use crate::net::sanitize::is_bidi_control;
use crate::net::session::{HandshakeError, Node, NodeEvent, Remote};

/// Files per transfer (guards against giant lists; file size itself is unlimited).
pub const MAX_ENTRIES: usize = 10_000;
pub const MAX_PATH_BYTES: usize = 1024;
const MAX_COMPONENT_BYTES: usize = 255;
const MAX_DEPTH: usize = 64;
/// Incoming offers waiting for Accept/Decline at once (anti-spam).
pub const MAX_PENDING_OFFERS: usize = 8;
/// Minimum free disk space left after receiving, so the system never fills up completely.
pub const DISK_MARGIN: u64 = 64 * 1024 * 1024;
const PROGRESS_EVERY: Duration = Duration::from_millis(200);
/// Wait for the receiver's final confirmation (large hashes are computed on the fly).
const COMPLETE_TIMEOUT: Duration = Duration::from_secs(60);
/// Reconnect back-off after a dropped connection: 1 s, 2 s, 4 s, … up to 10 s.
const RETRY_FIRST: Duration = Duration::from_secs(1);
const RETRY_MAX: Duration = Duration::from_secs(10);

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct OfferFile {
    pub name: String,
    pub size: u64,
}

/// Control for one transfer: the user's answer (incoming only), cancel & pause signals, and
/// (incoming only) where a reconnecting sender's new connection is handed over.
pub struct TransferCtl {
    decision: Option<oneshot::Sender<bool>>,
    cancel: watch::Sender<bool>,
    pause: watch::Sender<bool>,
    incoming: bool,
    peer_id: String,
    reconnect: Option<mpsc::Sender<Conn>>,
}

/// Who paused a transfer: this side, the other device, or the network (connection lost).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PausedBy {
    Me,
    Peer,
    Network,
}

/// Any transfer connection (client or server TLS), boxed so a new one can replace the old.
pub(crate) trait Io: AsyncRead + AsyncWrite + Unpin + Send + 'static {}
impl<T: AsyncRead + AsyncWrite + Unpin + Send + 'static> Io for T {}
pub(crate) type Conn = Box<dyn Io>;

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum OfferError {
    #[error("Nothing to send")]
    Empty,
    #[error("Too many files (max {MAX_ENTRIES})")]
    TooMany,
    #[error("Unsupported file name: {0}")]
    BadPath(String),
    #[error("Two files have the same name: {0}")]
    Duplicate(String),
    #[error("Sizes don't add up")]
    TotalMismatch,
}

/// Safe relative path (`a/b/c.txt`) → components. `None` if dangerous / not portable:
/// absolute, `..`, `\`, empty component, control/bidi characters, characters forbidden on Windows,
/// Windows device names (`CON`, `NUL.txt`, …), trailing dot/space, too long.
pub fn sanitize_path(p: &str) -> Option<Vec<String>> {
    if p.is_empty() || p.len() > MAX_PATH_BYTES || p.starts_with('/') || p.contains('\\') {
        return None;
    }
    let parts: Vec<&str> = p.split('/').collect();
    if parts.len() > MAX_DEPTH {
        return None;
    }
    parts
        .into_iter()
        .map(|c| valid_component(c).then(|| c.to_string()))
        .collect()
}

fn valid_component(c: &str) -> bool {
    if c.is_empty() || c == "." || c == ".." || c.len() > MAX_COMPONENT_BYTES {
        return false;
    }
    if c.ends_with('.') || c.ends_with(' ') {
        return false;
    }
    if c.chars()
        .any(|ch| ch.is_control() || is_bidi_control(ch) || "<>:\"|?*".contains(ch))
    {
        return false;
    }
    let stem = c
        .split('.')
        .next()
        .unwrap_or("")
        .trim_end()
        .to_ascii_uppercase();
    let reserved = matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || (stem.len() == 4
            && (stem.starts_with("COM") || stem.starts_with("LPT"))
            && stem.as_bytes()[3].is_ascii_digit());
    !reserved
}

/// Validate a whole offer. Returns the path components of each entry.
pub fn validate_offer(entries: &[Entry], total: u64) -> Result<Vec<Vec<String>>, OfferError> {
    if entries.is_empty() {
        return Err(OfferError::Empty);
    }
    if entries.len() > MAX_ENTRIES {
        return Err(OfferError::TooMany);
    }
    let mut sum: u64 = 0;
    let mut seen = HashSet::new();
    let mut out = Vec::with_capacity(entries.len());
    for e in entries {
        let comps = sanitize_path(&e.path).ok_or_else(|| OfferError::BadPath(short(&e.path)))?;
        sum = sum.checked_add(e.size).ok_or(OfferError::TotalMismatch)?;
        // Case-insensitive (Windows, macOS).
        if !seen.insert(comps.join("/").to_lowercase()) {
            return Err(OfferError::Duplicate(short(&e.path)));
        }
        out.push(comps);
    }
    if sum != total {
        return Err(OfferError::TotalMismatch);
    }
    // A file must not also be the folder of another entry (`a` and `a/b`).
    for comps in &out {
        for depth in 1..comps.len() {
            if seen.contains(&comps[..depth].join("/").to_lowercase()) {
                return Err(OfferError::Duplicate(comps[..depth].join("/")));
            }
        }
    }
    Ok(out)
}

fn short(s: &str) -> String {
    let t: String = s
        .chars()
        .filter(|c| !c.is_control() && !is_bidi_control(*c))
        .take(80)
        .collect();
    if t.is_empty() { "(empty)".into() } else { t }
}

/// `dir/name`, or `dir/name (1).ext`, `(2)`, … if it already exists.
fn unique(dir: &Path, name: &str) -> PathBuf {
    let first = dir.join(name);
    if std::fs::symlink_metadata(&first).is_err() {
        return first;
    }
    let (stem, ext) = match name.rsplit_once('.') {
        Some((s, e)) if !s.is_empty() => (s, format!(".{e}")),
        _ => (name, String::new()),
    };
    (1u32..)
        .map(|i| dir.join(format!("{stem} ({i}){ext}")))
        .find(|p| std::fs::symlink_metadata(p).is_err())
        .unwrap_or(first)
}

/// What the user picked (files and/or folders) → offer entries + the local file behind each.
/// Folders are walked recursively; links inside them are skipped so nothing outside the folder
/// is ever sent. One folder alone → `OfferKind::Folder`, anything else → `Files`.
fn collect(picked: &[PathBuf]) -> Result<(Vec<Entry>, Vec<PathBuf>, OfferKind), String> {
    let mut entries = Vec::new();
    let mut files = Vec::new();
    let mut folders = 0;
    for p in picked {
        let name = p
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .ok_or_else(|| format!("Can't send {}", p.display()))?;
        // The user's own pick may be a link (follow it); links *inside* folders are not followed.
        let meta = std::fs::metadata(p).map_err(|_| format!("Can't read {}", p.display()))?;
        if meta.is_dir() {
            folders += 1;
            let before = entries.len();
            walk(p, &name, 1, &mut entries, &mut files)?;
            if entries.len() == before {
                return Err(format!("{name} has no files to send"));
            }
        } else if meta.is_file() {
            push_entry(&mut entries, &mut files, name, meta.len(), p.clone())?;
        } else {
            return Err(format!("{name} is not a file or folder"));
        }
    }
    let kind = if folders == 1 && picked.len() == 1 {
        OfferKind::Folder
    } else if folders == 0 && entries.iter().all(|e| media_type(&e.path).is_some()) {
        OfferKind::Media
    } else {
        OfferKind::Files
    };
    Ok((entries, files, kind))
}

fn walk(
    dir: &Path,
    rel: &str,
    depth: usize,
    entries: &mut Vec<Entry>,
    files: &mut Vec<PathBuf>,
) -> Result<(), String> {
    let mut items = std::fs::read_dir(dir)
        .and_then(|it| it.collect::<std::io::Result<Vec<_>>>())
        .map_err(|e| format!("Can't read {rel}: {e}"))?;
    items.sort_by_key(|e| e.file_name());
    for item in items {
        let path = format!("{rel}/{}", item.file_name().to_string_lossy());
        // `file_type` does not follow links.
        let ft = item
            .file_type()
            .map_err(|e| format!("Can't read {path}: {e}"))?;
        if ft.is_dir() {
            if depth + 1 >= MAX_DEPTH {
                return Err(format!("{rel} is nested too deeply"));
            }
            walk(&item.path(), &path, depth + 1, entries, files)?;
        } else if ft.is_file() {
            let size = item
                .metadata()
                .map_err(|e| format!("Can't read {path}: {e}"))?
                .len();
            push_entry(entries, files, path, size, item.path())?;
        }
        // Links, sockets, pipes, devices: skipped.
    }
    Ok(())
}

fn push_entry(
    entries: &mut Vec<Entry>,
    files: &mut Vec<PathBuf>,
    path: String,
    size: u64,
    local: PathBuf,
) -> Result<(), String> {
    if entries.len() >= MAX_ENTRIES {
        return Err(OfferError::TooMany.to_string());
    }
    entries.push(Entry { path, size });
    files.push(local);
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MediaType {
    /// A photo the webview can show as a thumbnail.
    Image,
    /// A photo format webviews can't show everywhere (HEIC, …): counted as a photo, no thumbnail.
    OtherImage,
    Video,
}

/// Photo / video by file extension (case-insensitive). SVG is left out on purpose: it's a document.
pub fn media_type(name: &str) -> Option<MediaType> {
    let ext = name.rsplit_once('.')?.1.to_ascii_lowercase();
    match ext.as_str() {
        "jpg" | "jpeg" | "png" | "gif" | "webp" | "avif" | "bmp" => Some(MediaType::Image),
        "heic" | "heif" | "tif" | "tiff" => Some(MediaType::OtherImage),
        "mp4" | "m4v" | "mov" | "webm" | "mkv" | "avi" | "3gp" => Some(MediaType::Video),
        _ => None,
    }
}

/// The peer's `kind` is only a hint for the UI: `folder` is kept only if every entry really
/// sits inside one top-level folder, `clipboard` only for a single loose file.
fn checked_kind(kind: OfferKind, paths: &[Vec<String>]) -> OfferKind {
    match kind {
        OfferKind::Folder => {
            let top = paths.first().map(|c| c[0].to_lowercase());
            let one_folder = paths
                .iter()
                .all(|c| c.len() > 1 && Some(c[0].to_lowercase()) == top);
            if one_folder {
                OfferKind::Folder
            } else {
                OfferKind::Files
            }
        }
        OfferKind::Clipboard if paths.len() == 1 && paths[0].len() == 1 => OfferKind::Clipboard,
        OfferKind::Clipboard => OfferKind::Files,
        OfferKind::Media
            if paths
                .iter()
                .all(|c| c.len() == 1 && media_type(&c[0]).is_some()) =>
        {
            OfferKind::Media
        }
        OfferKind::Media => OfferKind::Files,
        k => k,
    }
}

fn offer_files(entries: &[Entry]) -> Vec<OfferFile> {
    entries
        .iter()
        .map(|e| OfferFile {
            name: e.path.clone(),
            size: e.size,
        })
        .collect()
}

/// Emit progress events at most every `PROGRESS_EVERY`.
struct Progress<'a> {
    node: &'a Node,
    transfer: String,
    total: u64,
    done: u64,
    last: Instant,
}

impl Progress<'_> {
    fn add(&mut self, n: u64) {
        self.done += n;
        if self.last.elapsed() >= PROGRESS_EVERY || self.done == self.total {
            self.last = Instant::now();
            self.emit();
        }
    }

    /// Jump to `done` (after a resume) and tell the UI right away.
    fn set(&mut self, done: u64) {
        self.done = done;
        self.last = Instant::now();
        self.emit();
    }

    fn emit(&self) {
        self.node.emit(NodeEvent::TransferProgress {
            transfer: self.transfer.clone(),
            done: self.done,
            total: self.total,
        });
    }
}

/// Remove the transfer from the list when it ends (whatever the outcome).
struct Registered {
    node: Arc<Node>,
    transfer: Uuid,
}

impl Drop for Registered {
    fn drop(&mut self) {
        self.node.lock_transfers().remove(&self.transfer);
    }
}

/// What `Node::register` hands to the task running a transfer.
struct Registration {
    reg: Registered,
    decision: Option<oneshot::Receiver<bool>>,
    cancel: watch::Receiver<bool>,
    pause: watch::Receiver<bool>,
    reconnect: Option<mpsc::Receiver<Conn>>,
}

/// A file being received.
struct Incoming {
    file: tokio::fs::File,
    hasher: blake3::Hasher,
    written: u64,
}

/// Why a transfer connection stopped.
enum Stop {
    /// The connection is gone (dropped, timed out): reconnect / wait, then resume.
    Lost,
    /// The sender reconnected while this connection still looked alive: switch to the new one.
    Switch(Conn),
    /// Give up; the reason is shown to the user.
    Fatal(String),
}

fn frame_stop(e: FrameError) -> Stop {
    match e {
        FrameError::Closed | FrameError::Io(_) => Stop::Lost,
        e => Stop::Fatal(e.to_string()),
    }
}

fn fatal(reason: &str) -> Stop {
    Stop::Fatal(reason.to_string())
}

/// Reads frames on its own task, so the main loop can wait on several things at once without
/// ever cutting a frame in half. Aborted with the connection.
struct Reader {
    rx: mpsc::Receiver<Result<Frame, FrameError>>,
    task: tokio::task::AbortHandle,
}

impl Reader {
    fn spawn<R: AsyncRead + Unpin + Send + 'static>(mut rd: R) -> Self {
        let (tx, rx) = mpsc::channel(4);
        let task = tokio::spawn(async move {
            loop {
                let f = read_frame(&mut rd).await;
                let end = f.is_err();
                if tx.send(f).await.is_err() || end {
                    break;
                }
            }
        })
        .abort_handle();
        Self { rx, task }
    }

    /// Next frame; a finished connection reads as `FrameError::Closed`.
    async fn next(&mut self) -> Result<Frame, FrameError> {
        self.rx.recv().await.unwrap_or(Err(FrameError::Closed))
    }
}

impl Drop for Reader {
    fn drop(&mut self) {
        self.task.abort();
    }
}

/// Write one message, giving up (as a lost connection) instead of hanging on a dead one.
async fn send_msg<W: AsyncWrite + Unpin>(
    w: &mut W,
    msg: &Message,
    limit: Duration,
) -> Result<(), Stop> {
    match tokio::time::timeout(limit, write_message(w, msg)).await {
        Ok(Ok(())) => Ok(()),
        _ => Err(Stop::Lost),
    }
}

fn part_path(dir: &Path, transfer: Uuid, i: usize) -> PathBuf {
    dir.join(format!(".oper-{transfer}-{i}.part"))
}

/// Where a transfer (re)starts: bytes the receiver has per entry, and which entries it saved.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ResumePoint {
    offsets: Vec<u64>,
    finished: Vec<bool>,
}

impl ResumePoint {
    fn done(&self, entries: &[Entry]) -> u64 {
        entries
            .iter()
            .zip(self.offsets.iter().zip(&self.finished))
            .map(|(e, (o, f))| if *f { e.size } else { *o })
            .sum()
    }
}

/// Validate the receiver's resume point against the offer — it comes from the network.
pub(crate) fn check_resume(
    entries: &[Entry],
    resume_from: &[u64],
    finished: &[u32],
) -> Result<ResumePoint, String> {
    let bad = || "The other device sent an invalid resume point".to_string();
    if resume_from.len() != entries.len() || finished.len() > entries.len() {
        return Err(bad());
    }
    if resume_from.iter().zip(entries).any(|(o, e)| *o > e.size) {
        return Err(bad());
    }
    let mut done = vec![false; entries.len()];
    for &i in finished {
        match done.get_mut(i as usize) {
            Some(d) if !*d => *d = true,
            _ => return Err(bad()),
        }
    }
    Ok(ResumePoint {
        offsets: resume_from.to_vec(),
        finished: done,
    })
}

/// Receiving side's state. It outlives a connection, so the transfer can resume on the next one.
struct RecvState {
    open: Vec<Option<Incoming>>,
    finished: Vec<bool>,
    saved: Vec<String>,
    tops: HashMap<String, PathBuf>,
    done: u64,
    paused_by_peer: bool,
}

impl RecvState {
    fn new(n: usize) -> Self {
        Self {
            open: (0..n).map(|_| None).collect(),
            finished: vec![false; n],
            saved: Vec::new(),
            tops: HashMap::new(),
            done: 0,
            paused_by_peer: false,
        }
    }

    /// `transfer_resume` for the sender: what we already have.
    fn resume_message(&self, transfer: Uuid, entries: &[Entry]) -> Message {
        Message::TransferResume {
            transfer,
            resume_from: (0..entries.len())
                .map(|i| match (&self.open[i], self.finished[i]) {
                    (_, true) => entries[i].size,
                    (Some(f), false) => f.written,
                    (None, false) => 0,
                })
                .collect(),
            finished: (0..entries.len())
                .filter(|i| self.finished[*i])
                .map(|i| i as u32)
                .collect(),
        }
    }
}

/// Sender's view of pausing on the current connection.
#[derive(Default)]
struct Gate {
    /// The receiver asked us to wait.
    paused_by_peer: bool,
    /// What we last told the receiver about our own pause.
    told_paused: bool,
    /// How long the receiver has been quiet while we wait.
    silent: Duration,
}

impl Node {
    pub(crate) fn lock_transfers(&self) -> std::sync::MutexGuard<'_, HashMap<Uuid, TransferCtl>> {
        self.transfers.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn register(
        self: &Arc<Self>,
        transfer: Uuid,
        incoming: bool,
        peer_id: &str,
    ) -> Option<Registration> {
        let mut map = self.lock_transfers();
        if map.contains_key(&transfer) {
            return None;
        }
        let waiting = map.values().filter(|c| c.decision.is_some()).count();
        if incoming && waiting >= MAX_PENDING_OFFERS {
            return None;
        }
        let (dtx, drx) = if incoming {
            let (t, r) = oneshot::channel();
            (Some(t), Some(r))
        } else {
            (None, None)
        };
        let (rtx, rrx) = if incoming {
            let (t, r) = mpsc::channel(1);
            (Some(t), Some(r))
        } else {
            (None, None)
        };
        let (ctx, crx) = watch::channel(false);
        let (ptx, prx) = watch::channel(false);
        map.insert(
            transfer,
            TransferCtl {
                decision: dtx,
                cancel: ctx,
                pause: ptx,
                incoming,
                peer_id: peer_id.to_string(),
                reconnect: rtx,
            },
        );
        Some(Registration {
            reg: Registered {
                node: self.clone(),
                transfer,
            },
            decision: drx,
            cancel: crx,
            pause: prx,
            reconnect: rrx,
        })
    }

    /// The user's answer to a `FileOffer`. `false` if nothing is waiting.
    pub fn respond_offer(&self, transfer: &str, accept: bool) -> bool {
        let Ok(id) = Uuid::parse_str(transfer) else {
            return false;
        };
        let tx = self
            .lock_transfers()
            .get_mut(&id)
            .filter(|c| c.incoming)
            .and_then(|c| c.decision.take());
        tx.is_some_and(|tx| tx.send(accept).is_ok())
    }

    /// Cancel a transfer (incoming or outgoing).
    pub fn cancel_transfer(&self, transfer: &str) -> bool {
        let Ok(id) = Uuid::parse_str(transfer) else {
            return false;
        };
        let map = self.lock_transfers();
        match map.get(&id) {
            Some(c) => {
                // Still waiting for an answer → same as Decline.
                c.cancel.send(true).is_ok()
            }
            None => false,
        }
    }

    /// Pause or resume a transfer from this side. `false` if there is no such transfer.
    pub fn set_paused(&self, transfer: &str, paused: bool) -> bool {
        let Ok(id) = Uuid::parse_str(transfer) else {
            return false;
        };
        let changed = self
            .lock_transfers()
            .get(&id)
            .map(|c| c.pause.send_replace(paused) != paused);
        let Some(changed) = changed else {
            return false;
        };
        if changed {
            let transfer = transfer.to_string();
            self.emit(if paused {
                NodeEvent::TransferPaused {
                    transfer,
                    by: PausedBy::Me,
                }
            } else {
                NodeEvent::TransferResumed {
                    transfer,
                    by: PausedBy::Me,
                }
            });
        }
        true
    }

    fn finish(&self, transfer: Uuid, result: Result<Vec<String>, String>) {
        let (ok, reason, saved) = match result {
            Ok(saved) => (true, None, saved),
            Err(r) => (false, Some(r), Vec::new()),
        };
        self.emit(NodeEvent::TransferDone {
            transfer: transfer.to_string(),
            ok,
            reason,
            saved,
        });
    }

    fn emit_paused(&self, transfer: Uuid, by: PausedBy) {
        self.emit(NodeEvent::TransferPaused {
            transfer: transfer.to_string(),
            by,
        });
    }

    fn emit_resumed(&self, transfer: Uuid, by: PausedBy) {
        self.emit(NodeEvent::TransferResumed {
            transfer: transfer.to_string(),
            by,
        });
    }

    // ------------------------------------------------------------------ receiving

    /// Receiving side. Called after a trusted connection sent `file_offer`.
    pub(crate) async fn receive_offer<S: Io>(
        self: &Arc<Self>,
        stream: S,
        remote: &Remote,
        transfer: Uuid,
        kind: OfferKind,
        entries: Vec<Entry>,
        total: u64,
    ) -> Result<(), HandshakeError> {
        let (mut rd, mut wr) = tokio::io::split(stream);
        let reject = |reason| Message::FileReject { transfer, reason };

        let paths = match validate_offer(&entries, total) {
            Ok(p) => p,
            Err(e) => {
                let _ = write_message(&mut wr, &reject(RejectReason::Declined)).await;
                return Err(HandshakeError::BadOffer(e.to_string()));
            }
        };
        let Some(Registration {
            reg: _reg,
            decision: Some(decision),
            mut cancel,
            mut pause,
            reconnect: Some(mut reconnect),
        }) = self.register(transfer, true, &remote.id)
        else {
            let _ = write_message(&mut wr, &reject(RejectReason::Declined)).await;
            return Err(HandshakeError::Busy);
        };
        self.emit(NodeEvent::FileOffer {
            transfer: transfer.to_string(),
            peer_id: remote.id.clone(),
            name: remote.name.clone(),
            kind: checked_kind(kind, &paths),
            files: offer_files(&entries),
            total,
        });

        // Wait for the user. The sender may send nothing but cancel before Accept.
        let accepted = tokio::select! {
            d = decision => d.unwrap_or(false),
            _ = cancel.changed() => false,
            _ = tokio::time::sleep(self.cfg.offer_timeout) => false,
            f = read_frame(&mut rd) => {
                let reason = match f {
                    Ok(Frame::Control(Message::TransferCancel { .. })) => "Cancelled by sender",
                    Ok(_) => "Device sent data before you accepted",
                    Err(_) => "Connection lost",
                };
                self.finish(transfer, Err(reason.into()));
                return Ok(());
            }
        };
        if !accepted {
            let _ = write_message(&mut wr, &reject(RejectReason::Declined)).await;
            self.finish(transfer, Err("Declined".into()));
            return Ok(());
        }

        let dir = self.download_dir();
        let free = match tokio::fs::create_dir_all(&dir).await {
            Ok(()) => fs4::available_space(&dir).unwrap_or(u64::MAX),
            Err(_) => 0,
        };
        if total.saturating_add(DISK_MARGIN) > free {
            let _ = write_message(&mut wr, &reject(RejectReason::NoSpace)).await;
            self.finish(transfer, Err("Not enough disk space".into()));
            return Ok(());
        }
        write_message(
            &mut wr,
            &Message::FileAccept {
                transfer,
                resume_from: vec![0; entries.len()],
            },
        )
        .await?;

        // From here on the transfer may move to a new connection if this one drops.
        let conn: Conn = Box::new(rd.unsplit(wr));
        let job = RecvJob {
            transfer,
            entries: &entries,
            paths: &paths,
            dir: &dir,
            total,
        };
        let mut st = RecvState::new(entries.len());
        let result = self
            .receive_loop(conn, &job, &mut st, &mut cancel, &mut pause, &mut reconnect)
            .await;
        if result.is_err() {
            for f in st.open.iter_mut() {
                drop(f.take());
            }
            for (i, done) in st.finished.iter().enumerate() {
                if !done {
                    let _ = tokio::fs::remove_file(part_path(&dir, transfer, i)).await;
                }
            }
        }
        self.finish(transfer, result);
        Ok(())
    }

    /// A sender reconnected to continue `transfer` (its first message was `transfer_resume`).
    /// Hand the connection to the receiving task — only if the same device started the transfer.
    /// Otherwise answer `transfer_cancel` and close.
    pub(crate) async fn resume_incoming<S: Io>(
        &self,
        stream: S,
        remote: &Remote,
        transfer: Uuid,
    ) -> Result<(), HandshakeError> {
        let tx = self
            .lock_transfers()
            .get(&transfer)
            .filter(|c| c.incoming && c.decision.is_none() && c.peer_id == remote.id)
            .and_then(|c| c.reconnect.clone());
        let conn: Conn = Box::new(stream);
        let mut conn = match tx {
            Some(tx) => match tx.try_send(conn) {
                Ok(()) => return Ok(()),
                Err(e) => e.into_inner(),
            },
            None => conn,
        };
        let _ = write_message(&mut conn, &Message::TransferCancel { transfer }).await;
        let _ = conn.shutdown().await;
        Ok(())
    }

    /// Receive over one connection after another until done, failed, or the sender stays away.
    async fn receive_loop(
        &self,
        mut conn: Conn,
        job: &RecvJob<'_>,
        st: &mut RecvState,
        cancel: &mut watch::Receiver<bool>,
        pause: &mut watch::Receiver<bool>,
        reconnect: &mut mpsc::Receiver<Conn>,
    ) -> Result<Vec<String>, String> {
        let limit = self.cfg.idle_timeout;
        let mut resumed = false;
        loop {
            if resumed {
                // Tell the sender where to continue (and that we're still paused, if we are).
                let mut hello = send_msg(
                    &mut conn,
                    &st.resume_message(job.transfer, job.entries),
                    limit,
                )
                .await;
                if hello.is_ok() && *pause.borrow() {
                    hello = send_msg(
                        &mut conn,
                        &Message::TransferPause {
                            transfer: job.transfer,
                        },
                        limit,
                    )
                    .await;
                }
                if hello.is_err() {
                    conn = self.wait_reconnect(cancel, reconnect).await?;
                    continue;
                }
                self.emit_resumed(job.transfer, PausedBy::Network);
            }
            let (rd, mut wr) = tokio::io::split(conn);
            let mut reader = Reader::spawn(rd);
            match self
                .receive_files(&mut reader, &mut wr, job, st, cancel, pause, reconnect)
                .await
            {
                Ok(()) => {
                    let _ = send_msg(
                        &mut wr,
                        &Message::TransferComplete {
                            transfer: job.transfer,
                        },
                        limit,
                    )
                    .await;
                    let _ = wr.shutdown().await;
                    return Ok(std::mem::take(&mut st.saved));
                }
                Err(Stop::Fatal(reason)) => {
                    let _ = send_msg(
                        &mut wr,
                        &Message::TransferCancel {
                            transfer: job.transfer,
                        },
                        limit,
                    )
                    .await;
                    let _ = wr.shutdown().await;
                    return Err(reason);
                }
                Err(Stop::Switch(c)) => conn = c,
                Err(Stop::Lost) => {
                    drop((reader, wr));
                    self.emit_paused(job.transfer, PausedBy::Network);
                    conn = self.wait_reconnect(cancel, reconnect).await?;
                }
            }
            resumed = true;
        }
    }

    /// Wait for the sender to come back (it does the reconnecting).
    async fn wait_reconnect(
        &self,
        cancel: &mut watch::Receiver<bool>,
        reconnect: &mut mpsc::Receiver<Conn>,
    ) -> Result<Conn, String> {
        if *cancel.borrow() {
            return Err("Cancelled".into());
        }
        tokio::select! {
            Some(c) = reconnect.recv() => Ok(c),
            _ = cancel.changed() => Err("Cancelled".into()),
            _ = tokio::time::sleep(self.cfg.resume_window) => Err("Connection lost".into()),
        }
    }

    #[allow(clippy::too_many_arguments)]
    async fn receive_files<W: AsyncWrite + Unpin>(
        &self,
        reader: &mut Reader,
        wr: &mut W,
        job: &RecvJob<'_>,
        st: &mut RecvState,
        cancel: &mut watch::Receiver<bool>,
        pause: &mut watch::Receiver<bool>,
        reconnect: &mut mpsc::Receiver<Conn>,
    ) -> Result<(), Stop> {
        let (transfer, entries, n) = (job.transfer, job.entries, job.entries.len());
        let limit = self.cfg.idle_timeout;
        let mut progress = Progress {
            node: self,
            transfer: transfer.to_string(),
            total: job.total,
            done: st.done,
            last: Instant::now(),
        };
        // While paused here, repeat `transfer_pause` as a heartbeat so the sender can tell a
        // paused transfer from a dead connection.
        let mut beat = tokio::time::interval(limit / 2);
        beat.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        let result = async {
            // Everything was saved, only the confirmation got lost.
            if st.finished.iter().all(|d| *d) {
                return Ok(());
            }
            loop {
                let paused_here = *pause.borrow();
                let frame = tokio::select! {
                    f = reader.next() => f.map_err(frame_stop)?,
                    _ = beat.tick(), if paused_here => {
                        send_msg(wr, &Message::TransferPause { transfer }, limit).await?;
                        continue;
                    }
                    _ = cancel.changed() => return Err(fatal("Cancelled")),
                    Ok(()) = pause.changed() => {
                        let msg = if *pause.borrow() {
                            Message::TransferPause { transfer }
                        } else {
                            Message::TransferResume { transfer, resume_from: Vec::new(), finished: Vec::new() }
                        };
                        send_msg(wr, &msg, limit).await?;
                        continue;
                    }
                    Some(c) = reconnect.recv() => return Err(Stop::Switch(c)),
                    // Nothing at all (not even a heartbeat) for too long: the connection is gone.
                    _ = tokio::time::sleep(limit), if !paused_here => return Err(Stop::Lost),
                };
                match frame {
                    Frame::Control(Message::FileChunk {
                        transfer: t,
                        index,
                        offset,
                    }) if t == transfer => {
                        let i = index as usize;
                        if i >= n || st.finished[i] {
                            return Err(fatal("Unexpected file data"));
                        }
                        let bytes = match tokio::time::timeout(limit, reader.next()).await {
                            Err(_) => return Err(Stop::Lost),
                            Ok(f) => match f.map_err(frame_stop)? {
                                Frame::Data(b) => b,
                                _ => return Err(fatal("Unexpected message")),
                            },
                        };
                        if st.open[i].is_none() {
                            st.open[i] = Some(
                                create_part(&part_path(job.dir, transfer, i))
                                    .await
                                    .map_err(Stop::Fatal)?,
                            );
                        }
                        let f = st.open[i].as_mut().ok_or_else(|| fatal("internal"))?;
                        if offset != f.written {
                            return Err(fatal("File data out of order"));
                        }
                        let len = bytes.len() as u64;
                        if f.written + len > entries[i].size {
                            return Err(fatal("Device sent more data than it offered"));
                        }
                        f.file
                            .write_all(&bytes)
                            .await
                            .map_err(|e| Stop::Fatal(format!("Can't write file: {e}")))?;
                        f.hasher.update(&bytes);
                        f.written += len;
                        progress.add(len);
                    }
                    Frame::Control(Message::FileDone {
                        transfer: t,
                        index,
                        blake3,
                    }) if t == transfer => {
                        let i = index as usize;
                        if i >= n || st.finished[i] {
                            return Err(fatal("Unexpected message"));
                        }
                        let mut f = match st.open[i].take() {
                            Some(f) => f,
                            // empty file
                            None => create_part(&part_path(job.dir, transfer, i))
                                .await
                                .map_err(Stop::Fatal)?,
                        };
                        if f.written != entries[i].size {
                            return Err(Stop::Fatal(format!("{} is incomplete", entries[i].path)));
                        }
                        if !f
                            .hasher
                            .finalize()
                            .to_hex()
                            .as_str()
                            .eq_ignore_ascii_case(&blake3)
                        {
                            return Err(Stop::Fatal(format!(
                                "{} is corrupted (checksum mismatch)",
                                entries[i].path
                            )));
                        }
                        let saved = async {
                            f.file.flush().await?;
                            f.file.sync_all().await?;
                            drop(f);
                            let dest = final_path(job.dir, &job.paths[i], &mut st.tops)?;
                            tokio::fs::rename(part_path(job.dir, transfer, i), &dest).await?;
                            Ok::<_, std::io::Error>(dest)
                        }
                        .await
                        .map_err(|e| Stop::Fatal(format!("Can't save file: {e}")))?;
                        st.finished[i] = true;
                        // One entry per top-level item: the file, or the folder it was put in.
                        let top = match st.tops.get(&job.paths[i][0].to_lowercase()) {
                            Some(dir) if job.paths[i].len() > 1 => dir.clone(),
                            _ => saved,
                        };
                        let top = top.to_string_lossy().into_owned();
                        if !st.saved.contains(&top) {
                            st.saved.push(top);
                        }
                        if st.finished.iter().all(|d| *d) {
                            return Ok(());
                        }
                    }
                    Frame::Control(Message::TransferPause { transfer: t }) if t == transfer => {
                        if !st.paused_by_peer {
                            st.paused_by_peer = true;
                            self.emit_paused(transfer, PausedBy::Peer);
                        }
                    }
                    Frame::Control(Message::TransferResume { transfer: t, .. }) if t == transfer => {
                        if st.paused_by_peer {
                            st.paused_by_peer = false;
                            self.emit_resumed(transfer, PausedBy::Peer);
                        }
                    }
                    Frame::Control(Message::TransferCancel { transfer: t }) if t == transfer => {
                        return Err(fatal("Cancelled by sender"));
                    }
                    _ => return Err(fatal("Unexpected message")),
                }
            }
        }
        .await;
        st.done = progress.done;
        result
    }

    // ------------------------------------------------------------------ sending

    /// Start sending `paths` (files and/or folders) to a trusted device. Returns right away with the
    /// transfer id; the result arrives via `TransferProgress` / `TransferDone` events.
    pub async fn send_files(
        self: &Arc<Self>,
        device_id: &str,
        addrs: Vec<SocketAddr>,
        paths: Vec<PathBuf>,
    ) -> Result<String, HandshakeError> {
        self.send_paths(device_id, addrs, paths, None).await
    }

    /// Send one pasted file (image / long text) as `OfferKind::Clipboard`.
    pub async fn send_clipboard(
        self: &Arc<Self>,
        device_id: &str,
        addrs: Vec<SocketAddr>,
        path: PathBuf,
    ) -> Result<String, HandshakeError> {
        self.send_paths(device_id, addrs, vec![path], Some(OfferKind::Clipboard))
            .await
    }

    async fn send_paths(
        self: &Arc<Self>,
        device_id: &str,
        addrs: Vec<SocketAddr>,
        paths: Vec<PathBuf>,
        kind_override: Option<OfferKind>,
    ) -> Result<String, HandshakeError> {
        let bad = |e: OfferError| HandshakeError::BadOffer(e.to_string());
        if paths.len() > MAX_ENTRIES {
            return Err(bad(OfferError::TooMany));
        }
        // Walking a big folder touches the disk a lot: keep it off the async workers.
        let (entries, paths, kind) = tokio::task::spawn_blocking(move || collect(&paths))
            .await
            .map_err(|_| HandshakeError::BadOffer("internal".into()))?
            .map_err(HandshakeError::BadOffer)?;
        let kind = kind_override.unwrap_or(kind);
        let total = entries
            .iter()
            .try_fold(0u64, |acc, e| acc.checked_add(e.size))
            .ok_or_else(|| bad(OfferError::TotalMismatch))?;
        validate_offer(&entries, total).map_err(bad)?;

        let transfer = Uuid::new_v4();
        let Registration {
            reg, cancel, pause, ..
        } = self
            .register(transfer, false, device_id)
            .ok_or(HandshakeError::Busy)?;
        let local = match kind {
            OfferKind::Media => paths
                .iter()
                .map(|p| p.to_string_lossy().into_owned())
                .collect(),
            _ => Vec::new(),
        };
        self.emit(NodeEvent::TransferOutgoing {
            transfer: transfer.to_string(),
            peer_id: device_id.to_string(),
            kind,
            files: offer_files(&entries),
            total,
            local,
        });
        let node = self.clone();
        let device_id = device_id.to_string();
        tokio::spawn(async move {
            let _reg = reg;
            let job = SendJob {
                device_id: &device_id,
                addrs: &addrs,
                transfer,
                kind,
                entries: &entries,
                paths: &paths,
                total,
            };
            let r = node.send_task(&job, cancel, pause).await;
            node.finish(transfer, r.map(|_| Vec::new()));
        });
        Ok(transfer.to_string())
    }

    async fn send_task(
        &self,
        job: &SendJob<'_>,
        mut cancel: watch::Receiver<bool>,
        mut pause: watch::Receiver<bool>,
    ) -> Result<(), String> {
        let transfer = job.transfer;
        let (tls, _) = self
            .connect_trusted_any(job.addrs, job.device_id)
            .await
            .map_err(|e| e.to_string())?;
        let mut conn: Conn = Box::new(tls);
        write_message(
            &mut conn,
            &Message::FileOffer {
                transfer,
                kind: job.kind,
                entries: job.entries.to_vec(),
                total: job.total,
            },
        )
        .await
        .map_err(|e| e.to_string())?;

        // Wait for Accept / Decline.
        let answer = tokio::select! {
            f = read_frame(&mut conn) => f,
            _ = cancel.changed() => {
                let _ = write_message(&mut conn, &Message::TransferCancel { transfer }).await;
                return Err("Cancelled".into());
            }
            _ = tokio::time::sleep(self.cfg.offer_timeout + Duration::from_secs(30)) => {
                return Err("No answer".into());
            }
        };
        let mut start = match answer {
            Ok(Frame::Control(Message::FileAccept {
                transfer: t,
                resume_from,
            })) if t == transfer => check_resume(job.entries, &resume_from, &[])?,
            Ok(Frame::Control(Message::FileReject {
                reason: RejectReason::NoSpace,
                ..
            })) => return Err("Not enough space on the other device".into()),
            Ok(Frame::Control(Message::FileReject { .. })) => return Err("Declined".into()),
            Ok(_) => return Err("Unexpected reply".into()),
            Err(_) => return Err("Connection lost".into()),
        };

        let mut progress = Progress {
            node: self,
            transfer: transfer.to_string(),
            total: job.total,
            done: 0,
            last: Instant::now(),
        };
        let mut first = true;
        loop {
            if !first {
                progress.set(start.done(job.entries));
            }
            first = false;
            let (rd, mut wr) = tokio::io::split(conn);
            let mut reader = Reader::spawn(rd);
            let mut gate = Gate::default();
            let mut streamed = self
                .stream_files(
                    &mut reader,
                    &mut wr,
                    job,
                    &start,
                    &mut progress,
                    &mut cancel,
                    &mut pause,
                    &mut gate,
                )
                .await;
            if streamed.is_ok() {
                // Data written isn't data received: the link can still drop before the receiver
                // confirms, and then we resume like any other drop.
                streamed = self.await_complete(&mut reader, &mut wr, transfer).await;
            }
            match streamed {
                Ok(()) => return Ok(()),
                Err(Stop::Fatal(reason)) => {
                    let _ = send_msg(
                        &mut wr,
                        &Message::TransferCancel { transfer },
                        Duration::from_secs(2),
                    )
                    .await;
                    return Err(reason);
                }
                Err(Stop::Lost | Stop::Switch(_)) => {
                    drop((reader, wr));
                    self.emit_paused(transfer, PausedBy::Network);
                    (conn, start) = self.reconnect(job, &mut cancel).await?;
                    self.emit_resumed(transfer, PausedBy::Network);
                }
            }
        }
    }

    /// Final confirmation: all files saved & hashes match on the receiver.
    async fn await_complete<W: AsyncWrite + Unpin>(
        &self,
        reader: &mut Reader,
        wr: &mut W,
        transfer: Uuid,
    ) -> Result<(), Stop> {
        let deadline = Instant::now() + COMPLETE_TIMEOUT;
        loop {
            match tokio::time::timeout_at(deadline, reader.next()).await {
                Ok(Ok(Frame::Control(Message::TransferComplete { transfer: t })))
                    if t == transfer =>
                {
                    let _ = wr.shutdown().await;
                    return Ok(());
                }
                // A late pause / resume from the receiver doesn't matter any more.
                Ok(Ok(Frame::Control(
                    Message::TransferPause { .. } | Message::TransferResume { .. },
                ))) => {}
                Ok(Ok(Frame::Control(Message::TransferCancel { .. }))) => {
                    return Err(fatal("The other device couldn't save the files"));
                }
                Ok(Err(e)) => return Err(frame_stop(e)),
                Ok(Ok(_)) => return Err(fatal("Unexpected reply")),
                Err(_) => return Err(fatal("No confirmation from the other device")),
            }
        }
    }

    /// The connection dropped: try again (backing off) until the receiver takes us back, the user
    /// cancels, or `resume_window` runs out.
    async fn reconnect(
        &self,
        job: &SendJob<'_>,
        cancel: &mut watch::Receiver<bool>,
    ) -> Result<(Conn, ResumePoint), String> {
        let give_up = Instant::now() + self.cfg.resume_window;
        let limit = self.cfg.idle_timeout;
        let mut wait = RETRY_FIRST;
        loop {
            if *cancel.borrow() {
                return Err("Cancelled".into());
            }
            tokio::select! {
                _ = cancel.changed() => return Err("Cancelled".into()),
                _ = tokio::time::sleep(wait) => {}
            }
            if Instant::now() >= give_up {
                return Err("Connection lost".into());
            }
            wait = (wait * 2).min(RETRY_MAX);
            let mut conn: Conn = match self.connect_trusted_any(job.addrs, job.device_id).await {
                Ok((tls, _)) => Box::new(tls),
                Err(e @ (HandshakeError::NotPaired | HandshakeError::CertificateChanged)) => {
                    return Err(e.to_string());
                }
                Err(_) => continue,
            };
            let ask = Message::TransferResume {
                transfer: job.transfer,
                resume_from: Vec::new(),
                finished: Vec::new(),
            };
            if send_msg(&mut conn, &ask, limit).await.is_err() {
                continue;
            }
            match tokio::time::timeout(limit, read_frame(&mut conn)).await {
                Ok(Ok(Frame::Control(Message::TransferResume {
                    transfer: t,
                    resume_from,
                    finished,
                }))) if t == job.transfer => {
                    return Ok((conn, check_resume(job.entries, &resume_from, &finished)?));
                }
                Ok(Ok(Frame::Control(Message::TransferCancel { .. }))) => {
                    return Err("The other device dropped the transfer".into());
                }
                _ => continue,
            }
        }
    }

    /// Before each chunk: handle messages from the receiver and wait while either side paused.
    async fn gate<W: AsyncWrite + Unpin>(
        &self,
        reader: &mut Reader,
        wr: &mut W,
        transfer: Uuid,
        cancel: &mut watch::Receiver<bool>,
        pause: &mut watch::Receiver<bool>,
        gate: &mut Gate,
    ) -> Result<(), Stop> {
        loop {
            while let Ok(f) = reader.rx.try_recv() {
                self.on_receiver_frame(f, transfer, gate)?;
            }
            if *cancel.borrow() {
                return Err(fatal("Cancelled"));
            }
            let mine = *pause.borrow();
            if mine != gate.told_paused {
                let msg = if mine {
                    Message::TransferPause { transfer }
                } else {
                    Message::TransferResume {
                        transfer,
                        resume_from: Vec::new(),
                        finished: Vec::new(),
                    }
                };
                send_msg(wr, &msg, self.cfg.idle_timeout).await?;
                gate.told_paused = mine;
            }
            if !mine && !gate.paused_by_peer {
                return Ok(());
            }
            let heard = Instant::now();
            tokio::select! {
                f = reader.next() => self.on_receiver_frame(f, transfer, gate)?,
                Ok(()) = pause.changed() => {}
                _ = cancel.changed() => return Err(fatal("Cancelled")),
                // Paused here: heartbeat. Paused there: the receiver's heartbeats stopped → gone.
                _ = tokio::time::sleep(self.cfg.idle_timeout / 2) => {
                    if mine {
                        send_msg(wr, &Message::TransferPause { transfer }, self.cfg.idle_timeout).await?;
                    }
                    gate.silent += heard.elapsed();
                    if gate.paused_by_peer && gate.silent >= self.cfg.idle_timeout {
                        return Err(Stop::Lost);
                    }
                    continue;
                }
            }
            gate.silent = Duration::ZERO;
        }
    }

    fn on_receiver_frame(
        &self,
        f: Result<Frame, FrameError>,
        transfer: Uuid,
        gate: &mut Gate,
    ) -> Result<(), Stop> {
        match f.map_err(frame_stop)? {
            Frame::Control(Message::TransferPause { transfer: t }) if t == transfer => {
                if !gate.paused_by_peer {
                    gate.paused_by_peer = true;
                    self.emit_paused(transfer, PausedBy::Peer);
                }
                Ok(())
            }
            Frame::Control(Message::TransferResume { transfer: t, .. }) if t == transfer => {
                if gate.paused_by_peer {
                    gate.paused_by_peer = false;
                    self.emit_resumed(transfer, PausedBy::Peer);
                }
                Ok(())
            }
            Frame::Control(Message::TransferCancel { .. }) => {
                Err(fatal("Cancelled by the other device"))
            }
            _ => Err(fatal("Unexpected reply")),
        }
    }

    #[allow(clippy::too_many_arguments)]
    async fn stream_files<W: AsyncWrite + Unpin>(
        &self,
        reader: &mut Reader,
        wr: &mut W,
        job: &SendJob<'_>,
        start: &ResumePoint,
        progress: &mut Progress<'_>,
        cancel: &mut watch::Receiver<bool>,
        pause: &mut watch::Receiver<bool>,
        gate: &mut Gate,
    ) -> Result<(), Stop> {
        let transfer = job.transfer;
        let limit = self.cfg.idle_timeout;
        let mut buf = vec![0u8; CHUNK_SIZE];
        for (i, (entry, path)) in job.entries.iter().zip(job.paths).enumerate() {
            if start.finished[i] {
                continue;
            }
            let read_err =
                |e: std::io::Error| Stop::Fatal(format!("Can't read {}: {e}", entry.path));
            let mut file = tokio::fs::File::open(path)
                .await
                .map_err(|e| Stop::Fatal(format!("Can't open {}: {e}", entry.path)))?;
            let mut hasher = blake3::Hasher::new();
            // Resuming inside this file: the hash still has to cover it from the start.
            let from = start.offsets[i];
            let mut offset = 0u64;
            while offset < from {
                let want = (from - offset).min(CHUNK_SIZE as u64) as usize;
                let n = file.read(&mut buf[..want]).await.map_err(read_err)?;
                if n == 0 {
                    return Err(Stop::Fatal(format!("{} changed while sending", entry.path)));
                }
                hasher.update(&buf[..n]);
                offset += n as u64;
                if *cancel.borrow() {
                    return Err(fatal("Cancelled"));
                }
            }
            while offset < entry.size {
                self.gate(reader, wr, transfer, cancel, pause, gate).await?;
                let want = (entry.size - offset).min(CHUNK_SIZE as u64) as usize;
                let n = file.read(&mut buf[..want]).await.map_err(read_err)?;
                if n == 0 {
                    return Err(Stop::Fatal(format!("{} changed while sending", entry.path)));
                }
                hasher.update(&buf[..n]);
                let chunk = Message::FileChunk {
                    transfer,
                    index: i as u32,
                    offset,
                };
                let sent = tokio::time::timeout(limit, async {
                    write_message(wr, &chunk).await?;
                    write_data(wr, &buf[..n]).await
                })
                .await;
                if !matches!(sent, Ok(Ok(()))) {
                    return Err(Stop::Lost);
                }
                offset += n as u64;
                progress.add(n as u64);
            }
            let done = Message::FileDone {
                transfer,
                index: i as u32,
                blake3: hasher.finalize().to_hex().to_string(),
            };
            send_msg(wr, &done, limit).await?;
        }
        match tokio::time::timeout(limit, wr.flush()).await {
            Ok(Ok(())) => Ok(()),
            _ => Err(Stop::Lost),
        }
    }
}

/// What the receiving task needs to know about the transfer.
struct RecvJob<'a> {
    transfer: Uuid,
    entries: &'a [Entry],
    paths: &'a [Vec<String>],
    dir: &'a Path,
    total: u64,
}

/// What the sending task needs to know about the transfer.
struct SendJob<'a> {
    device_id: &'a str,
    addrs: &'a [SocketAddr],
    transfer: Uuid,
    kind: OfferKind,
    entries: &'a [Entry],
    paths: &'a [PathBuf],
    total: u64,
}

async fn create_part(path: &Path) -> Result<Incoming, String> {
    // `create_new`: never overwrite / follow an existing file.
    let file = tokio::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .await
        .map_err(|e| format!("Can't create file: {e}"))?;
    Ok(Incoming {
        file,
        hasher: blake3::Hasher::new(),
        written: 0,
    })
}

/// Final location in `dir`. Top-level names are made unique (` (1)`, …); folders created as needed.
fn final_path(
    dir: &Path,
    comps: &[String],
    tops: &mut HashMap<String, PathBuf>,
) -> std::io::Result<PathBuf> {
    if comps.len() == 1 {
        return Ok(unique(dir, &comps[0]));
    }
    let top = tops
        .entry(comps[0].to_lowercase())
        .or_insert_with(|| unique(dir, &comps[0]))
        .clone();
    let mut p = top;
    for c in &comps[1..] {
        p.push(c);
    }
    if let Some(parent) = p.parent() {
        std::fs::create_dir_all(parent)?;
    }
    Ok(p)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn e(path: &str, size: u64) -> Entry {
        Entry {
            path: path.into(),
            size,
        }
    }

    #[test]
    fn path_rules() {
        for ok in [
            "a.txt",
            "Folder/sub/b.rs",
            "photo 1.jpg",
            "日本語.txt",
            ".bashrc",
            "CONSOLE.md",
        ] {
            assert!(sanitize_path(ok).is_some(), "{ok}");
        }
        for bad in [
            "",
            "/etc/passwd",
            "../x",
            "a/../../x",
            "a//b",
            "./a",
            "a\\b",
            "C:\\Windows\\x",
            "C:x",
            "CON",
            "con.txt",
            "NUL",
            "com1.log",
            "LPT9",
            "a.",
            "a ",
            "a\u{0}b",
            "evil\u{202e}txt.exe",
            "a<b",
            "a|b",
            "a?b",
            "a*b",
            "a\"b",
            "a\nb",
        ] {
            assert!(sanitize_path(bad).is_none(), "{bad:?}");
        }
        assert!(sanitize_path(&"a".repeat(256)).is_none());
        assert!(sanitize_path(&vec!["a"; 65].join("/")).is_none());
    }

    #[test]
    fn offer_rules() {
        assert_eq!(validate_offer(&[], 0), Err(OfferError::Empty));
        assert!(validate_offer(&[e("a", 1), e("b", 2)], 3).is_ok());
        assert_eq!(
            validate_offer(&[e("a", 1)], 2),
            Err(OfferError::TotalMismatch)
        );
        assert_eq!(
            validate_offer(&[e("a", u64::MAX), e("b", 2)], 1),
            Err(OfferError::TotalMismatch)
        );
        assert!(matches!(
            validate_offer(&[e("A.txt", 1), e("a.TXT", 1)], 2),
            Err(OfferError::Duplicate(_))
        ));
        assert!(matches!(
            validate_offer(&[e("a", 1), e("a/b", 1)], 2),
            Err(OfferError::Duplicate(_))
        ));
        assert!(matches!(
            validate_offer(&[e("../x", 1)], 1),
            Err(OfferError::BadPath(_))
        ));
    }

    use crate::net::session::{ListenerConfig, spawn_test_server, test_node};
    use std::sync::{Mutex, Weak};

    type Log = Arc<Mutex<Vec<NodeEvent>>>;

    /// Node that agrees to pairing and answers file offers with `accept` (None = stays silent).
    fn node(name: &str, accept: Option<bool>) -> (Arc<Node>, Log) {
        node_cfg(name, accept, ListenerConfig::default())
    }

    fn node_cfg(name: &str, accept: Option<bool>, cfg: ListenerConfig) -> (Arc<Node>, Log) {
        let me: Arc<Mutex<Weak<Node>>> = Arc::default();
        let log: Log = Arc::default();
        let (me2, log2) = (me.clone(), log.clone());
        let n = test_node(name, cfg, move |ev| {
            let node = me2.lock().unwrap().upgrade();
            match (&ev, node) {
                (NodeEvent::PairPrompt { peer_id, .. }, Some(n)) => {
                    let peer_id = peer_id.clone();
                    tokio::spawn(async move { n.respond(&peer_id, true) });
                }
                (NodeEvent::FileOffer { transfer, .. }, Some(n)) => {
                    if let Some(a) = accept {
                        let t = transfer.clone();
                        tokio::spawn(async move { n.respond_offer(&t, a) });
                    }
                }
                _ => {}
            }
            log2.lock().unwrap().push(ev);
        });
        *me.lock().unwrap() = Arc::downgrade(&n);
        (n, log)
    }

    async fn done(log: &Log, transfer: &str) -> (bool, Option<String>, Vec<String>) {
        for _ in 0..200 {
            let found = log.lock().unwrap().iter().find_map(|e| match e {
                NodeEvent::TransferDone {
                    transfer: t,
                    ok,
                    reason,
                    saved,
                } if t == transfer => Some((*ok, reason.clone(), saved.clone())),
                _ => None,
            });
            if let Some(f) = found {
                return f;
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
        panic!("transfer {transfer} did not finish");
    }

    fn random_bytes(len: usize, seed: u64) -> Vec<u8> {
        let mut x = seed | 1;
        (0..len)
            .map(|_| {
                x ^= x << 13;
                x ^= x >> 7;
                x ^= x << 17;
                x as u8
            })
            .collect()
    }

    async fn paired_pair(accept: Option<bool>) -> (Arc<Node>, Log, Arc<Node>, Log, SocketAddr) {
        paired_pair_cfg(accept, ListenerConfig::default()).await
    }

    async fn paired_pair_cfg(
        accept: Option<bool>,
        cfg: ListenerConfig,
    ) -> (Arc<Node>, Log, Arc<Node>, Log, SocketAddr) {
        let (rx, rx_log) = node_cfg("Receiver", accept, cfg.clone());
        let addr = spawn_test_server(rx.clone()).await;
        let (tx, tx_log) = node_cfg("Sender", Some(true), cfg);
        tx.pair(addr).await.unwrap();
        (rx, rx_log, tx, tx_log, addr)
    }

    #[tokio::test]
    async fn sends_files_with_verification() {
        let (rx, rx_log, tx, tx_log, addr) = paired_pair(Some(true)).await;
        let src = std::env::temp_dir().join(format!("oper-src-{}", Uuid::new_v4()));
        std::fs::create_dir_all(&src).unwrap();
        let big = random_bytes(3 * CHUNK_SIZE + 12345, 7);
        std::fs::write(src.join("video.bin"), &big).unwrap();
        std::fs::write(src.join("empty.txt"), b"").unwrap();
        // Name clashes with a file already in the receiver's Downloads.
        let dl = rx.download_dir();
        std::fs::create_dir_all(&dl).unwrap();
        std::fs::write(dl.join("empty.txt"), b"old").unwrap();

        let id = tx
            .send_files(
                &rx.local.id,
                vec![addr],
                vec![src.join("video.bin"), src.join("empty.txt")],
            )
            .await
            .unwrap();
        let (ok, reason, _) = done(&tx_log, &id).await;
        assert!(ok, "{reason:?}");
        let (ok, _, saved) = done(&rx_log, &id).await;
        assert!(ok);
        assert_eq!(saved.len(), 2);
        assert_eq!(std::fs::read(dl.join("video.bin")).unwrap(), big);
        assert_eq!(std::fs::read(dl.join("empty.txt")).unwrap(), b"old");
        assert_eq!(std::fs::read(dl.join("empty (1).txt")).unwrap(), b"");
        // No leftover .part
        assert!(
            std::fs::read_dir(&dl).unwrap().all(|e| !e
                .unwrap()
                .file_name()
                .to_string_lossy()
                .ends_with(".part"))
        );
        let progress = tx_log
            .lock()
            .unwrap()
            .iter()
            .filter(|e| matches!(e, NodeEvent::TransferProgress { .. }))
            .count();
        assert!(progress >= 1);
        let _ = std::fs::remove_dir_all(src);
    }

    #[tokio::test]
    async fn declined_offer_writes_nothing() {
        let (rx, rx_log, tx, tx_log, addr) = paired_pair(Some(false)).await;
        let src = std::env::temp_dir().join(format!("oper-src-{}", Uuid::new_v4()));
        std::fs::create_dir_all(&src).unwrap();
        std::fs::write(src.join("secret.txt"), b"hi").unwrap();
        let id = tx
            .send_files(&rx.local.id, vec![addr], vec![src.join("secret.txt")])
            .await
            .unwrap();
        assert_eq!(done(&tx_log, &id).await.1.as_deref(), Some("Declined"));
        assert_eq!(done(&rx_log, &id).await.1.as_deref(), Some("Declined"));
        assert!(!rx.download_dir().join("secret.txt").exists());
        let _ = std::fs::remove_dir_all(src);
    }

    #[tokio::test]
    async fn sender_cancel_while_waiting_and_unpaired_refused() {
        let (rx, rx_log, tx, tx_log, addr) = paired_pair(None).await;
        let src = std::env::temp_dir().join(format!("oper-src-{}", Uuid::new_v4()));
        std::fs::create_dir_all(&src).unwrap();
        std::fs::write(src.join("a.txt"), b"hi").unwrap();
        let id = tx
            .send_files(&rx.local.id, vec![addr], vec![src.join("a.txt")])
            .await
            .unwrap();
        tokio::time::sleep(Duration::from_millis(200)).await;
        assert!(tx.cancel_transfer(&id));
        assert_eq!(done(&tx_log, &id).await.1.as_deref(), Some("Cancelled"));
        assert_eq!(
            done(&rx_log, &id).await.1.as_deref(),
            Some("Cancelled by sender")
        );

        // An unpaired device cannot send.
        let (stranger, s_log) = node("Stranger", Some(true));
        let id = stranger
            .send_files(&rx.local.id, vec![addr], vec![src.join("a.txt")])
            .await
            .unwrap();
        assert_eq!(
            done(&s_log, &id).await.1.as_deref(),
            Some("Device is not paired")
        );
        let _ = std::fs::remove_dir_all(src);
    }

    /// Proj/a.txt, Proj/sub/b.txt, Proj/sub/deeper/c.bin, an empty folder and (unix) a link
    /// pointing outside the folder.
    fn sample_tree(root: &Path) -> PathBuf {
        let proj = root.join("Proj");
        std::fs::create_dir_all(proj.join("sub/deeper")).unwrap();
        std::fs::create_dir_all(proj.join("empty")).unwrap();
        std::fs::write(proj.join("a.txt"), b"alpha").unwrap();
        std::fs::write(proj.join("sub/b.txt"), b"bravo").unwrap();
        std::fs::write(
            proj.join("sub/deeper/c.bin"),
            random_bytes(CHUNK_SIZE + 7, 3),
        )
        .unwrap();
        std::fs::write(root.join("outside.txt"), b"secret").unwrap();
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(root.join("outside.txt"), proj.join("link.txt")).unwrap();
            std::os::unix::fs::symlink(root, proj.join("loop")).unwrap();
        }
        proj
    }

    #[test]
    fn collect_walks_folders_without_following_links() {
        let root = std::env::temp_dir().join(format!("oper-walk-{}", Uuid::new_v4()));
        let proj = sample_tree(&root);

        let (entries, files, kind) = collect(std::slice::from_ref(&proj)).unwrap();
        assert_eq!(kind, OfferKind::Folder);
        let paths: Vec<&str> = entries.iter().map(|e| e.path.as_str()).collect();
        assert_eq!(
            paths,
            ["Proj/a.txt", "Proj/sub/b.txt", "Proj/sub/deeper/c.bin"]
        );
        assert_eq!(entries[2].size, CHUNK_SIZE as u64 + 7);
        assert_eq!(files[1], proj.join("sub/b.txt"));
        validate_offer(&entries, entries.iter().map(|e| e.size).sum()).unwrap();

        // Folder + file → plain files offer, folder paths kept.
        let (entries, _, kind) = collect(&[proj.clone(), root.join("outside.txt")]).unwrap();
        assert_eq!(kind, OfferKind::Files);
        assert_eq!(entries.last().unwrap().path, "outside.txt");

        // A folder with no files at all.
        assert!(
            collect(&[proj.join("empty")])
                .unwrap_err()
                .contains("no files")
        );
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn media_types() {
        assert_eq!(media_type("IMG_0001.JPG"), Some(MediaType::Image));
        assert_eq!(media_type("a.b.webp"), Some(MediaType::Image));
        assert_eq!(media_type("phone.HEIC"), Some(MediaType::OtherImage));
        assert_eq!(media_type("clip.mov"), Some(MediaType::Video));
        for name in ["logo.svg", "jpg", "photo.jpg.exe", "notes.txt"] {
            assert!(media_type(name).is_none(), "{name} is not media");
        }
    }

    #[test]
    fn photos_are_sent_as_media() {
        let root = std::env::temp_dir().join(format!("oper-media-{}", Uuid::new_v4()));
        std::fs::create_dir_all(&root).unwrap();
        for n in ["a.jpg", "b.MP4", "c.txt"] {
            std::fs::write(root.join(n), b"x").unwrap();
        }
        let kind = |names: &[&str]| {
            let picked: Vec<PathBuf> = names.iter().map(|n| root.join(n)).collect();
            collect(&picked).unwrap().2
        };
        assert_eq!(kind(&["a.jpg", "b.MP4"]), OfferKind::Media);
        assert_eq!(kind(&["a.jpg", "c.txt"]), OfferKind::Files);
        // A folder of photos is still a folder (structure matters more).
        let folder = root.join("Trip");
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("d.jpg"), b"x").unwrap();
        assert_eq!(collect(&[folder]).unwrap().2, OfferKind::Folder);

        let p = |v: &[&str]| -> Vec<Vec<String>> {
            v.iter()
                .map(|s| s.split('/').map(String::from).collect())
                .collect()
        };
        assert_eq!(
            checked_kind(OfferKind::Media, &p(&["x.png", "y.webm"])),
            OfferKind::Media
        );
        assert_eq!(
            checked_kind(OfferKind::Media, &p(&["x.png", "y.exe"])),
            OfferKind::Files
        );
        assert_eq!(
            checked_kind(OfferKind::Media, &p(&["T/x.png"])),
            OfferKind::Files
        );
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn peer_kind_is_only_a_hint() {
        let p = |v: &[&str]| {
            v.iter()
                .map(|s| s.split('/').map(String::from).collect())
                .collect::<Vec<Vec<String>>>()
        };
        assert_eq!(
            checked_kind(OfferKind::Folder, &p(&["A/x", "a/y/z"])),
            OfferKind::Folder
        );
        assert_eq!(
            checked_kind(OfferKind::Folder, &p(&["A/x", "B/y"])),
            OfferKind::Files
        );
        assert_eq!(
            checked_kind(OfferKind::Folder, &p(&["A/x", "loose.txt"])),
            OfferKind::Files
        );
        assert_eq!(
            checked_kind(OfferKind::Folder, &p(&["only.txt"])),
            OfferKind::Files
        );
        assert_eq!(
            checked_kind(OfferKind::Files, &p(&["A/x"])),
            OfferKind::Files
        );
        assert_eq!(
            checked_kind(OfferKind::Clipboard, &p(&["Pasted.png"])),
            OfferKind::Clipboard
        );
        assert_eq!(
            checked_kind(OfferKind::Clipboard, &p(&["a.png", "b.exe"])),
            OfferKind::Files
        );
        assert_eq!(
            checked_kind(OfferKind::Clipboard, &p(&["A/x.png"])),
            OfferKind::Files
        );
    }

    #[tokio::test]
    async fn sends_folder_with_structure() {
        let (rx, rx_log, tx, tx_log, addr) = paired_pair(Some(true)).await;
        let root = std::env::temp_dir().join(format!("oper-src-{}", Uuid::new_v4()));
        let proj = sample_tree(&root);
        // A folder with the same name already exists on the receiver → "Proj (1)".
        let dl = rx.download_dir();
        std::fs::create_dir_all(dl.join("Proj")).unwrap();

        let id = tx
            .send_files(&rx.local.id, vec![addr], vec![proj.clone()])
            .await
            .unwrap();
        let (ok, reason, _) = done(&tx_log, &id).await;
        assert!(ok, "{reason:?}");
        let (ok, _, saved) = done(&rx_log, &id).await;
        assert!(ok);
        let out = dl.join("Proj (1)");
        assert_eq!(saved, [out.to_string_lossy().into_owned()]);
        assert_eq!(std::fs::read(out.join("a.txt")).unwrap(), b"alpha");
        assert_eq!(std::fs::read(out.join("sub/b.txt")).unwrap(), b"bravo");
        assert_eq!(
            std::fs::read(out.join("sub/deeper/c.bin")).unwrap(),
            std::fs::read(proj.join("sub/deeper/c.bin")).unwrap()
        );
        // Links were not followed, empty folders are not sent.
        assert!(!out.join("link.txt").exists());
        assert!(!out.join("loop").exists());
        assert!(!out.join("empty").exists());
        let kind = rx_log.lock().unwrap().iter().find_map(|e| match e {
            NodeEvent::FileOffer { kind, .. } => Some(*kind),
            _ => None,
        });
        assert_eq!(kind, Some(OfferKind::Folder));
        let _ = std::fs::remove_dir_all(root);
    }

    #[tokio::test]
    async fn sends_clipboard_kind() {
        let (rx, rx_log, tx, tx_log, addr) = paired_pair(Some(true)).await;
        let src = std::env::temp_dir().join(format!("oper-src-{}", Uuid::new_v4()));
        std::fs::create_dir_all(&src).unwrap();
        std::fs::write(src.join("Pasted image.png"), b"png").unwrap();
        let id = tx
            .send_clipboard(&rx.local.id, vec![addr], src.join("Pasted image.png"))
            .await
            .unwrap();
        assert!(done(&tx_log, &id).await.0);
        assert!(done(&rx_log, &id).await.0);
        let kind = rx_log.lock().unwrap().iter().find_map(|e| match e {
            NodeEvent::FileOffer { kind, .. } => Some(*kind),
            _ => None,
        });
        assert_eq!(kind, Some(OfferKind::Clipboard));
        assert_eq!(
            std::fs::read(rx.download_dir().join("Pasted image.png")).unwrap(),
            b"png"
        );
        let _ = std::fs::remove_dir_all(src);
    }

    /// TCP proxy to `target`, like a flaky Wi-Fi: the first connection is cut after `cut` bytes
    /// from client to server. Later connections pass through — or, with `back = false`, are
    /// refused (the network never comes back).
    async fn flaky_proxy(target: SocketAddr, cut: usize, back: bool) -> SocketAddr {
        use tokio::net::{TcpListener, TcpStream};
        let l = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = l.local_addr().unwrap();
        tokio::spawn(async move {
            let mut first = true;
            while let Ok((client, _)) = l.accept().await {
                let limit = first.then_some(cut);
                if !first && !back {
                    continue; // dropped: connection refused/reset
                }
                first = false;
                tokio::spawn(async move {
                    let Ok(server) = TcpStream::connect(target).await else {
                        return;
                    };
                    let (mut cr, mut cw) = client.into_split();
                    let (mut sr, mut sw) = server.into_split();
                    let up = async {
                        let mut buf = vec![0u8; 16 * 1024];
                        let mut sent = 0usize;
                        loop {
                            let n = match cr.read(&mut buf).await {
                                Ok(0) | Err(_) => break,
                                Ok(n) => n,
                            };
                            let n = limit.map_or(n, |l| n.min(l - sent));
                            if sw.write_all(&buf[..n]).await.is_err() {
                                break;
                            }
                            sent += n;
                            if limit == Some(sent) {
                                break; // cut
                            }
                        }
                    };
                    let down = tokio::io::copy(&mut sr, &mut cw);
                    tokio::select! {
                        _ = up => {}
                        _ = down => {}
                    }
                });
            }
        });
        addr
    }

    fn count(log: &Log, f: impl Fn(&NodeEvent) -> bool) -> usize {
        log.lock().unwrap().iter().filter(|e| f(e)).count()
    }

    fn last_done(log: &Log) -> u64 {
        log.lock()
            .unwrap()
            .iter()
            .rev()
            .find_map(|e| match e {
                NodeEvent::TransferProgress { done, .. } => Some(*done),
                _ => None,
            })
            .unwrap_or(0)
    }

    fn no_parts(dir: &Path) -> bool {
        std::fs::read_dir(dir).map_or(true, |rd| {
            rd.flatten()
                .all(|e| !e.file_name().to_string_lossy().ends_with(".part"))
        })
    }

    #[test]
    fn resume_point_is_validated() {
        let entries = [e("a", 10), e("b", 0), e("c", 5)];
        let p = check_resume(&entries, &[10, 0, 3], &[0, 1]).unwrap();
        assert_eq!(p.finished, [true, true, false]);
        assert_eq!(p.done(&entries), 13);
        // Wrong length, offset past the end, bad / duplicate index.
        assert!(check_resume(&entries, &[0, 0], &[]).is_err());
        assert!(check_resume(&entries, &[11, 0, 0], &[]).is_err());
        assert!(check_resume(&entries, &[0, 0, 0], &[3]).is_err());
        assert!(check_resume(&entries, &[0, 0, 0], &[1, 1]).is_err());
        assert!(check_resume(&entries, &[0, 0, 0], &[0, 1, 2, 0]).is_err());
    }

    #[tokio::test]
    async fn resumes_after_connection_drop() {
        let (rx, rx_log, tx, tx_log, addr) = paired_pair(Some(true)).await;
        let src = std::env::temp_dir().join(format!("oper-src-{}", Uuid::new_v4()));
        std::fs::create_dir_all(&src).unwrap();
        let a = random_bytes(CHUNK_SIZE / 2, 5);
        let b = random_bytes(5 * CHUNK_SIZE + 999, 9);
        std::fs::write(src.join("a.bin"), &a).unwrap();
        std::fs::write(src.join("b.bin"), &b).unwrap();
        // Cut in the middle of b.bin (a.bin already saved).
        let flaky = flaky_proxy(addr, 3 * CHUNK_SIZE, true).await;

        let id = tx
            .send_files(
                &rx.local.id,
                vec![flaky],
                vec![src.join("a.bin"), src.join("b.bin")],
            )
            .await
            .unwrap();
        let (ok, reason, _) = done(&tx_log, &id).await;
        assert!(ok, "{reason:?}");
        assert!(done(&rx_log, &id).await.0);
        let dl = rx.download_dir();
        assert_eq!(std::fs::read(dl.join("a.bin")).unwrap(), a);
        assert_eq!(std::fs::read(dl.join("b.bin")).unwrap(), b);
        assert!(no_parts(&dl));
        for log in [&tx_log, &rx_log] {
            assert!(
                count(log, |e| matches!(
                    e,
                    NodeEvent::TransferPaused {
                        by: PausedBy::Network,
                        ..
                    }
                )) >= 1
            );
            assert!(
                count(log, |e| matches!(
                    e,
                    NodeEvent::TransferResumed {
                        by: PausedBy::Network,
                        ..
                    }
                )) >= 1
            );
        }
        let _ = std::fs::remove_dir_all(src);
    }

    #[tokio::test]
    async fn gives_up_when_the_network_stays_down() {
        let cfg = ListenerConfig {
            resume_window: Duration::from_millis(2500),
            ..ListenerConfig::default()
        };
        let (rx, rx_log, tx, tx_log, addr) = paired_pair_cfg(Some(true), cfg).await;
        let src = std::env::temp_dir().join(format!("oper-src-{}", Uuid::new_v4()));
        std::fs::create_dir_all(&src).unwrap();
        std::fs::write(src.join("big.bin"), random_bytes(4 * CHUNK_SIZE, 1)).unwrap();
        let flaky = flaky_proxy(addr, 2 * CHUNK_SIZE, false).await;

        let id = tx
            .send_files(&rx.local.id, vec![flaky], vec![src.join("big.bin")])
            .await
            .unwrap();
        assert_eq!(
            done(&tx_log, &id).await.1.as_deref(),
            Some("Connection lost")
        );
        assert_eq!(
            done(&rx_log, &id).await.1.as_deref(),
            Some("Connection lost")
        );
        assert!(no_parts(&rx.download_dir()));
        assert!(!rx.download_dir().join("big.bin").exists());
        let _ = std::fs::remove_dir_all(src);
    }

    /// Wait until `log` has a `TransferPaused { by }`.
    async fn paused_by(log: &Log, by: PausedBy) {
        for _ in 0..200 {
            if count(
                log,
                |e| matches!(e, NodeEvent::TransferPaused { by: b, .. } if *b == by),
            ) > 0
            {
                return;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        panic!("no TransferPaused({by:?})");
    }

    #[tokio::test]
    async fn sender_pause_holds_until_resume() {
        let (rx, rx_log, tx, tx_log, addr) = paired_pair(None).await;
        let src = std::env::temp_dir().join(format!("oper-src-{}", Uuid::new_v4()));
        std::fs::create_dir_all(&src).unwrap();
        let data = random_bytes(3 * CHUNK_SIZE, 4);
        std::fs::write(src.join("p.bin"), &data).unwrap();
        let id = tx
            .send_files(&rx.local.id, vec![addr], vec![src.join("p.bin")])
            .await
            .unwrap();
        // Paused before the other side even accepts: nothing may flow.
        assert!(tx.set_paused(&id, true));
        for _ in 0..200 {
            if count(&rx_log, |e| matches!(e, NodeEvent::FileOffer { .. })) > 0 {
                break;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        assert!(rx.respond_offer(&id, true));
        paused_by(&rx_log, PausedBy::Peer).await;
        tokio::time::sleep(Duration::from_millis(300)).await;
        assert_eq!(last_done(&rx_log), 0);
        assert_eq!(
            count(&rx_log, |e| matches!(e, NodeEvent::TransferDone { .. })),
            0
        );

        assert!(tx.set_paused(&id, false));
        assert!(done(&tx_log, &id).await.0);
        assert!(done(&rx_log, &id).await.0);
        assert_eq!(
            std::fs::read(rx.download_dir().join("p.bin")).unwrap(),
            data
        );
        let _ = std::fs::remove_dir_all(src);
    }

    #[tokio::test]
    async fn long_pause_is_not_a_lost_connection() {
        // Heartbeats keep a paused transfer alive past `idle_timeout`, on both sides.
        let cfg = ListenerConfig {
            idle_timeout: Duration::from_millis(400),
            resume_window: Duration::from_millis(500),
            ..ListenerConfig::default()
        };
        let (rx, rx_log, tx, tx_log, addr) = paired_pair_cfg(None, cfg).await;
        let src = std::env::temp_dir().join(format!("oper-src-{}", Uuid::new_v4()));
        std::fs::create_dir_all(&src).unwrap();
        std::fs::write(src.join("h.bin"), random_bytes(2 * CHUNK_SIZE, 2)).unwrap();
        let id = tx
            .send_files(&rx.local.id, vec![addr], vec![src.join("h.bin")])
            .await
            .unwrap();
        for _ in 0..200 {
            if count(&rx_log, |e| matches!(e, NodeEvent::FileOffer { .. })) > 0 {
                break;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        assert!(rx.set_paused(&id, true));
        assert!(rx.respond_offer(&id, true));
        paused_by(&tx_log, PausedBy::Peer).await;
        tokio::time::sleep(Duration::from_millis(1500)).await;
        assert!(rx.set_paused(&id, false));
        assert!(tx.set_paused(&id, true));
        paused_by(&rx_log, PausedBy::Peer).await;
        tokio::time::sleep(Duration::from_millis(1500)).await;
        assert!(tx.set_paused(&id, false));
        assert!(done(&tx_log, &id).await.0);
        assert!(done(&rx_log, &id).await.0);
        for log in [&tx_log, &rx_log] {
            let lost = count(log, |e| {
                matches!(
                    e,
                    NodeEvent::TransferPaused {
                        by: PausedBy::Network,
                        ..
                    }
                )
            });
            assert_eq!(lost, 0);
        }
        let _ = std::fs::remove_dir_all(src);
    }

    #[tokio::test]
    async fn receiver_pause_stops_the_sender() {
        let (rx, rx_log, tx, tx_log, addr) = paired_pair(None).await;
        let src = std::env::temp_dir().join(format!("oper-src-{}", Uuid::new_v4()));
        std::fs::create_dir_all(&src).unwrap();
        let data = vec![7u8; 48 * CHUNK_SIZE];
        std::fs::write(src.join("r.bin"), &data).unwrap();
        let id = tx
            .send_files(&rx.local.id, vec![addr], vec![src.join("r.bin")])
            .await
            .unwrap();
        for _ in 0..200 {
            if count(&rx_log, |e| matches!(e, NodeEvent::FileOffer { .. })) > 0 {
                break;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        // The receiver pauses as it accepts; at most a few chunks already in flight arrive.
        assert!(rx.set_paused(&id, true));
        assert!(rx.respond_offer(&id, true));
        paused_by(&tx_log, PausedBy::Peer).await;
        tokio::time::sleep(Duration::from_millis(300)).await;
        let held = last_done(&rx_log);
        assert!(held < data.len() as u64, "sender didn't stop");
        tokio::time::sleep(Duration::from_millis(300)).await;
        assert_eq!(last_done(&rx_log), held);

        assert!(rx.set_paused(&id, false));
        assert!(done(&tx_log, &id).await.0);
        assert!(done(&rx_log, &id).await.0);
        assert_eq!(
            std::fs::read(rx.download_dir().join("r.bin"))
                .unwrap()
                .len(),
            data.len()
        );
        assert!(
            !tx.set_paused(&id, true),
            "finished transfers can't be paused"
        );
        let _ = std::fs::remove_dir_all(src);
    }

    #[test]
    fn unique_names() {
        let dir = std::env::temp_dir().join(format!("oper-uniq-{}", Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        assert_eq!(unique(&dir, "a.txt"), dir.join("a.txt"));
        std::fs::write(dir.join("a.txt"), b"x").unwrap();
        assert_eq!(unique(&dir, "a.txt"), dir.join("a (1).txt"));
        std::fs::write(dir.join("a (1).txt"), b"x").unwrap();
        assert_eq!(unique(&dir, "a.txt"), dir.join("a (2).txt"));
        std::fs::write(dir.join(".env"), b"x").unwrap();
        assert_eq!(unique(&dir, ".env"), dir.join(".env (1)"));
        let _ = std::fs::remove_dir_all(dir);
    }
}
