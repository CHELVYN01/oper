//! Perangkat palsu untuk menguji discovery di satu mesin.
//!
//!   cargo run --example fake_peer -- "Laptop-Palsu"
//!
//! Muncul di sidebar Oper; tekan Enter untuk pamit. Juga mencetak perangkat yang ia lihat.
//! Juga menjalankan listener Oper sungguhan (TLS) di port 53399:
//! - tambah manual `127.0.0.1:53399` → tampil online dengan nama perangkat palsu ini;
//! - tekan **Pair** di app → kode tercetak di sini dan **disetujui otomatis**
//!   (hanya untuk uji; app asli selalu menunggu user);
//! - kirim chat setelah paired → dicetak di sini dan dibalas `echo: …`;
//! - kirim file → diterima otomatis ke `<tmp>/oper-fake-<nama>/downloads`.

use std::sync::{Arc, Mutex, Weak};

use oper_lib::device::{DeviceInfo, load_or_create_id};
use oper_lib::net::discovery::Discovery;
use oper_lib::net::identity::Identity;
use oper_lib::net::session::{self, Node, NodeEvent};
use oper_lib::net::trust::TrustStore;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let name = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "Laptop-Palsu".into());
    let dir = std::env::temp_dir().join(format!("oper-fake-{name}"));
    let local = DeviceInfo {
        id: load_or_create_id(&dir),
        name,
        os: "linux".into(),
        version: env!("CARGO_PKG_VERSION").into(),
        port: 53399,
    };
    println!(
        "Mengumumkan \"{}\" ({})… tekan Enter untuk berhenti.",
        local.name, local.id
    );

    let _discovery = Discovery::start(&local, |peers| {
        println!("— perangkat terlihat: {}", peers.len());
        for p in peers {
            println!(
                "  • {} [{}] {}:{} ",
                p.name,
                p.os,
                p.addrs.join(", "),
                p.port
            );
        }
    })?;

    // Listener Oper sungguhan (TLS + hello + pairing) di runtime tokio terpisah.
    let rt = tokio::runtime::Runtime::new()?;
    let me: Arc<Mutex<Weak<Node>>> = Arc::default();
    let me2 = me.clone();
    let node = Node::new(
        local.clone(),
        Identity::load_or_create(&dir)?,
        TrustStore::load(&dir),
        Default::default(),
        move |ev| match ev {
            NodeEvent::PairPrompt {
                peer_id,
                name,
                code,
                ..
            } => {
                println!(">> Pairing dari \"{name}\" — kode {code} (disetujui otomatis)");
                if let Some(n) = me2.lock().ok().and_then(|w| w.upgrade()) {
                    n.respond(&peer_id, true);
                }
            }
            NodeEvent::PairDone { ok, reason, .. } => {
                println!(
                    ">> Pairing selesai: {}",
                    if ok {
                        "BERHASIL".into()
                    } else {
                        reason.unwrap_or_default()
                    }
                );
            }
            NodeEvent::TrustChanged => {}
            // Kiriman file: terima otomatis ke folder fake_peer.
            NodeEvent::FileOffer {
                transfer,
                files,
                total,
                ..
            } => {
                println!(
                    ">> Kiriman {} file ({total} byte) — diterima otomatis",
                    files.len()
                );
                if let Some(n) = me2.lock().ok().and_then(|w| w.upgrade()) {
                    n.respond_offer(&transfer, true);
                }
            }
            NodeEvent::TransferDone {
                ok, reason, saved, ..
            } => {
                if ok {
                    for path in saved {
                        println!(">> Tersimpan: {path}");
                    }
                } else {
                    println!(">> Transfer gagal: {}", reason.unwrap_or_default());
                }
            }
            NodeEvent::TransferOutgoing { .. } | NodeEvent::TransferProgress { .. } => {}
            // Bot echo: balas setiap chat lewat sesi yang sama.
            NodeEvent::Chat {
                peer_id,
                text,
                format,
                ..
            } => {
                println!(">> Chat: {text}");
                if let Some(n) = me2.lock().ok().and_then(|w| w.upgrade()) {
                    tokio::spawn(async move {
                        let reply = format!("echo: {text}");
                        if let Err(e) = n.send_chat(&peer_id, &[], reply, format).await {
                            println!(">> Gagal membalas: {e}");
                        }
                    });
                }
            }
        },
    )?;
    *me.lock().map_err(|_| "lock")? = Arc::downgrade(&node);
    node.set_download_dir(dir.join("downloads"));
    println!("File masuk disimpan di {}", node.download_dir().display());
    let listener = rt.block_on(session::bind(local.port))?;
    rt.spawn(node.clone().serve(listener));
    println!(
        "Listener Oper (TLS) di port {} — uji tambah manual: 127.0.0.1:{}",
        local.port, local.port
    );

    let (tx, rx) = std::sync::mpsc::channel();
    ctrlc_like(tx);
    let _ = rx.recv();
    println!("Pamit.");
    Ok(())
}

/// Tunggu Enter (tanpa dependensi tambahan untuk sinyal).
fn ctrlc_like(tx: std::sync::mpsc::Sender<()>) {
    std::thread::spawn(move || {
        let mut s = String::new();
        let _ = std::io::stdin().read_line(&mut s);
        let _ = tx.send(());
    });
}
