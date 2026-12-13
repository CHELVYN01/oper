//! Fake device for testing on a single machine.
//!
//!   cargo run --example fake_peer -- "Fake-Laptop"
//!
//! Shows up in Oper's device list; press Enter to say goodbye. Also prints the devices it sees.
//! Also runs a real Oper listener (TLS) on port 53399:
//! - add `127.0.0.1:53399` manually → shown online with this fake device's name;
//! - press **Pair** in the app → the code is printed here and **approved automatically**
//!   (testing only; the real app always waits for the user);
//! - send a chat once paired → printed here and answered with `echo: …`;
//! - send files → accepted automatically into `<tmp>/oper-fake-<name>/downloads`;
//! - chat `/send <path>` → this fake device sends that file/folder back to the app
//!   (at `127.0.0.1:$OPER_APP_PORT`, default 53317), after 5 s, e.g. to test the incoming-file notification.

use std::sync::{Arc, Mutex, Weak};

use oper_lib::device::{DeviceInfo, load_or_create_id};
use oper_lib::net::discovery::Discovery;
use oper_lib::net::identity::Identity;
use oper_lib::net::session::{self, Node, NodeEvent};
use oper_lib::net::trust::TrustStore;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let name = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "Fake-Laptop".into());
    let dir = std::env::temp_dir().join(format!("oper-fake-{name}"));
    let local = DeviceInfo {
        id: load_or_create_id(&dir),
        name,
        os: "linux".into(),
        version: env!("CARGO_PKG_VERSION").into(),
        port: 53399,
    };
    println!(
        "Announcing \"{}\" ({})… press Enter to stop.",
        local.name, local.id
    );

    let _discovery = Discovery::start(&local, |peers| {
        println!("— devices seen: {}", peers.len());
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

    // Real Oper listener (TLS + hello + pairing) on a separate tokio runtime.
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
                println!(">> Pairing from \"{name}\" — code {code} (approved automatically)");
                if let Some(n) = me2.lock().ok().and_then(|w| w.upgrade()) {
                    n.respond(&peer_id, true);
                }
            }
            NodeEvent::PairDone { ok, reason, .. } => {
                println!(
                    ">> Pairing finished: {}",
                    if ok {
                        "OK".into()
                    } else {
                        reason.unwrap_or_default()
                    }
                );
            }
            NodeEvent::TrustChanged => {}
            // File offer: accept automatically into fake_peer's folder.
            NodeEvent::FileOffer {
                transfer,
                files,
                total,
                ..
            } => {
                println!(
                    ">> Offer of {} file(s) ({total} bytes) — accepted automatically",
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
                        println!(">> Saved: {path}");
                    }
                } else {
                    println!(">> Transfer failed: {}", reason.unwrap_or_default());
                }
            }
            NodeEvent::TransferPaused { by, .. } => println!(">> Transfer paused ({by:?})"),
            NodeEvent::TransferResumed { by, .. } => println!(">> Transfer resumed ({by:?})"),
            NodeEvent::TransferOutgoing { .. } | NodeEvent::TransferProgress { .. } => {}
            // Echo bot: answer every chat over the same session.
            NodeEvent::Chat {
                peer_id,
                text,
                format,
                ..
            } => {
                println!(">> Chat: {text}");
                if let Some(path) = text.strip_prefix("/send ").map(str::trim) {
                    let path = std::path::PathBuf::from(path);
                    if let Some(n) = me2.lock().ok().and_then(|w| w.upgrade()) {
                        tokio::spawn(async move {
                            let port = std::env::var("OPER_APP_PORT")
                                .ok()
                                .and_then(|p| p.parse::<u16>().ok())
                                .unwrap_or(53317);
                            let addr = std::net::SocketAddr::from(([127, 0, 0, 1], port));
                            // Time to click another window: notifications only show when Oper isn't focused.
                            println!(">> Sending in 5 s…");
                            tokio::time::sleep(std::time::Duration::from_secs(5)).await;
                            match n.send_files(&peer_id, vec![addr], vec![path]).await {
                                Ok(id) => println!(">> Sending {id} to 127.0.0.1:{port}"),
                                Err(e) => println!(">> Send failed: {e}"),
                            }
                        });
                    }
                } else if let Some(n) = me2.lock().ok().and_then(|w| w.upgrade()) {
                    tokio::spawn(async move {
                        let reply = format!("echo: {text}");
                        if let Err(e) = n.send_chat(&peer_id, &[], reply, format).await {
                            println!(">> Reply failed: {e}");
                        }
                    });
                }
            }
        },
    )?;
    *me.lock().map_err(|_| "lock")? = Arc::downgrade(&node);
    node.set_download_dir(dir.join("downloads"));
    println!(
        "Incoming files are saved to {}",
        node.download_dir().display()
    );
    let listener = rt.block_on(session::bind(local.port))?;
    rt.spawn(node.clone().serve(listener));
    println!(
        "Oper listener (TLS) on port {} — to test manual add: 127.0.0.1:{}",
        local.port, local.port
    );

    let (tx, rx) = std::sync::mpsc::channel();
    ctrlc_like(tx);
    let _ = rx.recv();
    println!("Goodbye.");
    Ok(())
}

/// Wait for Enter (no extra dependency for signals).
fn ctrlc_like(tx: std::sync::mpsc::Sender<()>) {
    std::thread::spawn(move || {
        let mut s = String::new();
        let _ = std::io::stdin().read_line(&mut s);
        let _ = tx.send(());
    });
}
