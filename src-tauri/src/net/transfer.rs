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
use tokio::sync::{oneshot, watch};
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

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct OfferFile {
    pub name: String,
    pub size: u64,
}

/// Control for one transfer: the user's answer (incoming only) + a cancel signal.
pub struct TransferCtl {
    decision: Option<oneshot::Sender<bool>>,
    cancel: watch::Sender<bool>,
    incoming: bool,
}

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
            self.node.emit(NodeEvent::TransferProgress {
                transfer: self.transfer.clone(),
                done: self.done,
                total: self.total,
            });
        }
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

/// A file being received.
struct Incoming {
    file: tokio::fs::File,
    hasher: blake3::Hasher,
    written: u64,
}

impl Node {
    pub(crate) fn lock_transfers(&self) -> std::sync::MutexGuard<'_, HashMap<Uuid, TransferCtl>> {
        self.transfers.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn register(
        self: &Arc<Self>,
        transfer: Uuid,
        incoming: bool,
    ) -> Option<(
        Registered,
        Option<oneshot::Receiver<bool>>,
        watch::Receiver<bool>,
    )> {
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
        let (ctx, crx) = watch::channel(false);
        map.insert(
            transfer,
            TransferCtl {
                decision: dtx,
                cancel: ctx,
                incoming,
            },
        );
        Some((
            Registered {
                node: self.clone(),
                transfer,
            },
            drx,
            crx,
        ))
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

    // ------------------------------------------------------------------ receiving

    /// Receiving side. Called after a trusted connection sent `file_offer`.
    pub(crate) async fn receive_offer<S: AsyncRead + AsyncWrite + Unpin>(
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
        let Some((_reg, Some(decision), mut cancel)) = self.register(transfer, true) else {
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

        let result = self
            .receive_files(
                &mut rd,
                transfer,
                &entries,
                &paths,
                &dir,
                total,
                &mut cancel,
            )
            .await;
        match &result {
            Ok(_) => {
                let _ = write_message(&mut wr, &Message::TransferComplete { transfer }).await;
            }
            Err(_) => {
                let _ = write_message(&mut wr, &Message::TransferCancel { transfer }).await;
            }
        }
        let _ = wr.shutdown().await;
        self.finish(transfer, result);
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    async fn receive_files<R: AsyncRead + Unpin>(
        &self,
        rd: &mut R,
        transfer: Uuid,
        entries: &[Entry],
        paths: &[Vec<String>],
        dir: &Path,
        total: u64,
        cancel: &mut watch::Receiver<bool>,
    ) -> Result<Vec<String>, String> {
        let n = entries.len();
        let part_of = |i: usize| dir.join(format!(".oper-{transfer}-{i}.part"));
        let mut open: Vec<Option<Incoming>> = (0..n).map(|_| None).collect();
        let mut finished = vec![false; n];
        let mut saved = Vec::new();
        let mut tops: HashMap<String, PathBuf> = HashMap::new();
        let mut progress = Progress {
            node: self,
            transfer: transfer.to_string(),
            total,
            done: 0,
            last: Instant::now(),
        };

        let outcome: Result<(), String> = async {
            loop {
                let frame = tokio::select! {
                    f = read_frame(rd) => f.map_err(|e| match e {
                        FrameError::Closed => "Connection lost".to_string(),
                        e => e.to_string(),
                    })?,
                    _ = cancel.changed() => return Err("Cancelled".into()),
                };
                match frame {
                    Frame::Control(Message::FileChunk {
                        transfer: t,
                        index,
                        offset,
                    }) if t == transfer => {
                        let i = index as usize;
                        if i >= n || finished[i] {
                            return Err("Unexpected file data".into());
                        }
                        let Frame::Data(bytes) = read_frame(rd).await.map_err(|e| e.to_string())?
                        else {
                            return Err("Unexpected message".into());
                        };
                        if open[i].is_none() {
                            open[i] = Some(create_part(&part_of(i)).await?);
                        }
                        let f = open[i].as_mut().ok_or("internal")?;
                        if offset != f.written {
                            return Err("File data out of order".into());
                        }
                        let len = bytes.len() as u64;
                        if f.written + len > entries[i].size {
                            return Err("Device sent more data than it offered".into());
                        }
                        f.file
                            .write_all(&bytes)
                            .await
                            .map_err(|e| format!("Can't write file: {e}"))?;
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
                        if i >= n || finished[i] {
                            return Err("Unexpected message".into());
                        }
                        let mut f = match open[i].take() {
                            Some(f) => f,
                            None => create_part(&part_of(i)).await?, // empty file
                        };
                        if f.written != entries[i].size {
                            return Err(format!("{} is incomplete", entries[i].path));
                        }
                        if !f
                            .hasher
                            .finalize()
                            .to_hex()
                            .as_str()
                            .eq_ignore_ascii_case(&blake3)
                        {
                            return Err(format!(
                                "{} is corrupted (checksum mismatch)",
                                entries[i].path
                            ));
                        }
                        f.file.flush().await.map_err(|e| e.to_string())?;
                        f.file.sync_all().await.map_err(|e| e.to_string())?;
                        drop(f);
                        let dest =
                            final_path(dir, &paths[i], &mut tops).map_err(|e| e.to_string())?;
                        tokio::fs::rename(part_of(i), &dest)
                            .await
                            .map_err(|e| format!("Can't save file: {e}"))?;
                        finished[i] = true;
                        // One entry per top-level item: the file, or the folder it was put in.
                        let top = match tops.get(&paths[i][0].to_lowercase()) {
                            Some(dir) if paths[i].len() > 1 => dir.clone(),
                            _ => dest,
                        };
                        let top = top.to_string_lossy().into_owned();
                        if !saved.contains(&top) {
                            saved.push(top);
                        }
                        if finished.iter().all(|d| *d) {
                            return Ok(());
                        }
                    }
                    Frame::Control(Message::TransferCancel { transfer: t }) if t == transfer => {
                        return Err("Cancelled by sender".into());
                    }
                    _ => return Err("Unexpected message".into()),
                }
            }
        }
        .await;

        if let Err(reason) = outcome {
            drop(open);
            for (i, done) in finished.iter().enumerate() {
                if !done {
                    let _ = tokio::fs::remove_file(part_of(i)).await;
                }
            }
            return Err(reason);
        }
        Ok(saved)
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
        let (reg, _, cancel) = self.register(transfer, false).ok_or(HandshakeError::Busy)?;
        self.emit(NodeEvent::TransferOutgoing {
            transfer: transfer.to_string(),
            peer_id: device_id.to_string(),
            kind,
            files: offer_files(&entries),
            total,
        });
        let node = self.clone();
        let device_id = device_id.to_string();
        tokio::spawn(async move {
            let _reg = reg;
            let r = node
                .send_task(
                    &device_id, &addrs, transfer, kind, entries, paths, total, cancel,
                )
                .await;
            node.finish(transfer, r.map(|_| Vec::new()));
        });
        Ok(transfer.to_string())
    }

    #[allow(clippy::too_many_arguments)]
    async fn send_task(
        &self,
        device_id: &str,
        addrs: &[SocketAddr],
        transfer: Uuid,
        kind: OfferKind,
        entries: Vec<Entry>,
        paths: Vec<PathBuf>,
        total: u64,
        mut cancel: watch::Receiver<bool>,
    ) -> Result<(), String> {
        let (tls, _) = self
            .connect_trusted_any(addrs, device_id)
            .await
            .map_err(|e| e.to_string())?;
        let (mut rd, mut wr) = tokio::io::split(tls);
        write_message(
            &mut wr,
            &Message::FileOffer {
                transfer,
                kind,
                entries: entries.clone(),
                total,
            },
        )
        .await
        .map_err(|e| e.to_string())?;

        // Wait for Accept / Decline.
        let answer = tokio::select! {
            f = read_frame(&mut rd) => f,
            _ = cancel.changed() => {
                let _ = write_message(&mut wr, &Message::TransferCancel { transfer }).await;
                return Err("Cancelled".into());
            }
            _ = tokio::time::sleep(self.cfg.offer_timeout + Duration::from_secs(30)) => {
                return Err("No answer".into());
            }
        };
        match answer {
            Ok(Frame::Control(Message::FileAccept { transfer: t, .. })) if t == transfer => {}
            Ok(Frame::Control(Message::FileReject {
                reason: RejectReason::NoSpace,
                ..
            })) => return Err("Not enough space on the other device".into()),
            Ok(Frame::Control(Message::FileReject { .. })) => return Err("Declined".into()),
            Ok(_) => return Err("Unexpected reply".into()),
            Err(_) => return Err("Connection lost".into()),
        }

        // Stream. Meanwhile listen to the receiver (cancel / disconnect).
        let mut progress = Progress {
            node: self,
            transfer: transfer.to_string(),
            total,
            done: 0,
            last: Instant::now(),
        };
        let reader = read_frame(&mut rd);
        tokio::pin!(reader);
        let streamed = {
            let writer = stream_files(&mut wr, transfer, &entries, &paths, &mut progress);
            tokio::select! {
                r = writer => r,
                f = &mut reader => Err(match f {
                    Ok(Frame::Control(Message::TransferCancel { .. })) => "Cancelled by the other device",
                    _ => "Connection lost",
                }.to_string()),
                _ = cancel.changed() => Err("Cancelled".into()),
            }
        };
        if let Err(reason) = streamed {
            let _ = write_message(&mut wr, &Message::TransferCancel { transfer }).await;
            return Err(reason);
        }

        // Final confirmation: all files saved & hashes match on the receiver.
        match tokio::time::timeout(COMPLETE_TIMEOUT, &mut reader).await {
            Ok(Ok(Frame::Control(Message::TransferComplete { transfer: t }))) if t == transfer => {
                let _ = wr.shutdown().await;
                Ok(())
            }
            Ok(Ok(Frame::Control(Message::TransferCancel { .. }))) => {
                Err("The other device couldn't save the files".into())
            }
            Ok(_) => Err("Connection lost".into()),
            Err(_) => Err("No confirmation from the other device".into()),
        }
    }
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

async fn stream_files<W: AsyncWrite + Unpin>(
    wr: &mut W,
    transfer: Uuid,
    entries: &[Entry],
    paths: &[PathBuf],
    progress: &mut Progress<'_>,
) -> Result<(), String> {
    let mut buf = vec![0u8; CHUNK_SIZE];
    for (i, (entry, path)) in entries.iter().zip(paths).enumerate() {
        let mut file = tokio::fs::File::open(path)
            .await
            .map_err(|e| format!("Can't open {}: {e}", entry.path))?;
        let mut hasher = blake3::Hasher::new();
        let mut offset = 0u64;
        while offset < entry.size {
            let want = (entry.size - offset).min(CHUNK_SIZE as u64) as usize;
            let n = file
                .read(&mut buf[..want])
                .await
                .map_err(|e| format!("Can't read {}: {e}", entry.path))?;
            if n == 0 {
                return Err(format!("{} changed while sending", entry.path));
            }
            hasher.update(&buf[..n]);
            write_message(
                wr,
                &Message::FileChunk {
                    transfer,
                    index: i as u32,
                    offset,
                },
            )
            .await
            .map_err(|_| "Connection lost".to_string())?;
            write_data(wr, &buf[..n])
                .await
                .map_err(|_| "Connection lost".to_string())?;
            offset += n as u64;
            progress.add(n as u64);
        }
        write_message(
            wr,
            &Message::FileDone {
                transfer,
                index: i as u32,
                blake3: hasher.finalize().to_hex().to_string(),
            },
        )
        .await
        .map_err(|_| "Connection lost".to_string())?;
    }
    wr.flush().await.map_err(|_| "Connection lost".to_string())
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
        let me: Arc<Mutex<Weak<Node>>> = Arc::default();
        let log: Log = Arc::default();
        let (me2, log2) = (me.clone(), log.clone());
        let n = test_node(name, ListenerConfig::default(), move |ev| {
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
        let (rx, rx_log) = node("Receiver", accept);
        let addr = spawn_test_server(rx.clone()).await;
        let (tx, tx_log) = node("Sender", Some(true));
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
