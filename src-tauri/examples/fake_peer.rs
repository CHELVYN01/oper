//! Perangkat palsu untuk menguji discovery di satu mesin.
//!
//!   cargo run --example fake_peer -- "Laptop-Palsu"
//!
//! Muncul di sidebar Oper; tekan Enter untuk pamit. Juga mencetak perangkat yang ia lihat.
//! Juga menjalankan listener Oper sungguhan di port 53399, jadi bisa diuji sebagai
//! perangkat manual: `127.0.0.1:53399` → tampil online dengan nama perangkat palsu ini.

use oper_lib::device::{DeviceInfo, load_or_create_id};
use oper_lib::net::discovery::Discovery;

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

    // Terima koneksi TCP lalu tutup — cukup agar cek status "online" berhasil.
    let listener = std::net::TcpListener::bind(("0.0.0.0", local.port))?;
    std::thread::spawn(move || for _ in listener.incoming() {});
    println!(
        "Port TCP {} terbuka (uji tambah manual: 127.0.0.1:{}).",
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
