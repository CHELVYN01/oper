# Uji lintas OS (Tahap 2)

Tujuan: memastikan Fedora ↔ Windows ↔ macOS bisa saling menemukan, pairing, chat, dan kirim file
di **satu Wi-Fi**, tanpa konfigurasi apa pun.

## Persiapan

| Perangkat | Installer | Catatan pertama kali dibuka |
|---|---|---|
| Fedora | `oper-linux` → `.rpm` (`sudo dnf install ./Oper-*.rpm`) | Tidak ada; zona `FedoraWorkstation` sudah membuka port (cek: `scripts/firewall-linux.sh`) |
| Windows | `oper-windows` → `Oper_*_x64-setup.exe` | SmartScreen: **More info → Run anyway**. Firewall: centang **Private networks → Allow** |
| macOS | `oper-macos` → `.dmg` | `xattr -dr com.apple.quarantine /Applications/Oper.app`, lalu **Allow** untuk *Local Network* |

Installer: GitHub → Actions → **Build apps** → run terbaru → Artifacts.
Semua perangkat harus di **Wi-Fi yang sama** (bukan Wi-Fi tamu yang mengisolasi perangkat).

## Checklist

Isi ✅ / ❌ untuk setiap pasangan. F = Fedora, W = Windows, M = macOS.

| # | Uji | F↔W | F↔M | W↔M |
|---|---|---|---|---|
| 1 | Perangkat lain muncul otomatis di Home dalam ±5 detik | | | |
| 2 | Nama & OS benar (mis. `CJs-MacBook-Air · macOS`, tanpa `.local`) | | | |
| 3 | Pairing: kode 6 digit sama di dua layar → Codes match di keduanya → 🔒 paired | | | |
| 4 | Tolak pairing di satu sisi → sisi lain melihat "cancelled", tidak ada yang tersimpan | | | |
| 5 | Chat dua arah, termasuk emoji & teks panjang | | | |
| 6 | Code snippet (menu **+**) tampil monospace + Copy berfungsi | | | |
| 7 | Kirim 1 file kecil (foto) → Accept → masuk folder Downloads, "verified ✓" | | | |
| 8 | Kirim file besar (≥ 1 GB) → progres jalan → selesai | | | |
| 9 | Kirim beberapa file sekaligus (drag & drop) | | | |
| 10 | Nama file sama dua kali → yang kedua jadi `nama (1).ext` | | | |
| 11 | Decline tawaran file → pengirim melihat ditolak | | | |
| 12 | Cancel di tengah transfer → tidak ada file setengah jadi di Downloads | | | |
| 13 | Tutup app di satu sisi → sisi lain menampilkan Offline; buka lagi → online & masih paired | | | |
| 14 | Forget device → harus pairing ulang | | | |

## Kalau perangkat tidak muncul

1. Pastikan app terbuka di kedua perangkat dan di Wi-Fi yang sama.
2. macOS: **System Settings → Privacy & Security → Local Network → Oper** harus aktif.
3. Windows: **Windows Security → Firewall → Allow an app** → Oper dicentang untuk *Private*.
   Pastikan jaringan Wi-Fi diset **Private**, bukan *Public*.
4. Cadangan: tambah manual lewat **Add a remote device** dengan IP perangkat lain
   (IP terlihat di pil status kanan atas Home).

Catat hasil (dan screenshot bila ❌) lalu laporkan; bug masuk ke issue/PR berikutnya.
