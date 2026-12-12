# Protokol

Sumber kebenaran kode: `src-tauri/src/net/protocol.rs`. **Update keduanya bersamaan.**

- Transport: TCP (port default **53317**), **selalu TLS 1.3 mutual** (kedua sisi punya sertifikat perangkat).
- Framing (`net/frame.rs`): `[u32 BE len][u8 kind][payload]`, `len` = 1 + panjang payload.
  `kind 0` = JSON `Message`, `kind 1` = data biner (isi file setelah `file_chunk`).
  Payload maks **4 MiB** (`MAX_FRAME_LEN`); panjang dicek sebelum alokasi.
- Versi protokol: `PROTOCOL_VERSION = 1` di `hello.proto`. Beda → koneksi ditolak.
- JSON memakai tag `type` dengan nama snake_case.
- **Tanpa batas ukuran**: chunk 1 MiB, ditulis langsung ke `<nama>.part`, tidak pernah dimuat utuh ke memori.

| `type` | Field | Arah | Keterangan |
|---|---|---|---|
| `hello` | `proto`, `id`, `name`, `os`, `version` | dua arah | Wajib jadi pesan pertama |
| `pair_request` | — | A → B | Minta pairing. Kode **tidak** dikirim |
| `pair_confirm` | `ok` | dua arah | Jawaban user masing-masing sisi |
| `chat` | `text`, `format`, `lang?`, `ts` | dua arah | `format`: `text` \| `code`; `ts` = epoch ms |
| `file_offer` | `transfer`, `kind`, `entries[{path,size}]`, `total` | pengirim → penerima | Memicu kartu Accept/Decline |
| `file_accept` | `transfer`, `resume_from[]` | penerima → pengirim | Offset per entri (0 = baru) |
| `file_reject` | `transfer`, `reason` | penerima → pengirim | `declined` \| `no_space` |
| `file_chunk` | `transfer`, `index`, `offset` + data biner | pengirim → penerima | |
| `file_done` | `transfer`, `index`, `blake3` | pengirim → penerima | Hash hex per entri |
| `transfer_pause` | `transfer` | dua arah | |
| `transfer_resume` | `transfer`, `resume_from[]` | dua arah | Juga dipakai setelah koneksi pulih |
| `transfer_cancel` | `transfer` | dua arah | Penerima menghapus `.part` |
| `transfer_complete` | `transfer` | penerima → pengirim | Semua file tersimpan & BLAKE3 cocok |

`kind`: `files` \| `folder` \| `media` \| `clipboard`.

## Aturan entri & path

- `path` relatif, pemisah `/`, contoh `project-oper/src/main.rs`.
- Penerima **wajib** menolak path absolut, `..`, komponen kosong, dan nama terlarang Windows
  (`CON`, `NUL`, …, karakter `<>:"|?*`). Bila nama bentrok → tambahkan ` (1)`, ` (2)`, …
- Sebelum `file_accept`: cek ruang disk ≥ `total` − yang sudah ada di `.part`; kalau kurang → `file_reject{no_space}`.
- `.part` di-rename ke nama final hanya setelah BLAKE3 cocok.

## Alur kirim file (`net/transfer.rs`)

1. Pengirim membuka **koneksi TLS baru** ke perangkat tepercaya (bukan sesi chat → chat tidak
   tertahan file besar). Pesan pertama setelah `hello` = `file_offer` (server memutuskan jenis
   koneksi dari pesan pertama; maks 5 dtk).
2. Penerima memvalidasi (`validate_offer`): 1–10 000 entri, path sesuai aturan di atas, tidak ada
   duplikat (tanpa beda huruf besar/kecil), file tidak sekaligus folder entri lain, jumlah ukuran
   == `total` (tanpa overflow). Gagal → `file_reject{declined}`, tidak tampil di UI.
3. Maks **8 tawaran** menunggu jawaban sekaligus; lebih → `file_reject` langsung.
4. UI menampilkan kartu **Accept / Decline** (batas 5 menit). Sebelum Accept, pesan apa pun dari
   pengirim selain batal = pelanggaran → transfer gagal.
5. Accept → cek ruang disk (`total` + 64 MiB sisa) → `file_accept{resume_from: [0,…]}` atau `file_reject{no_space}`.
6. Pengirim stream tiap file: `file_chunk{index, offset}` + **satu** frame data (≤ 1 MiB), lalu
   `file_done{index, blake3}`. Chunk harus berurutan (`offset` = byte yang sudah diterima) dan tidak
   boleh melebihi ukuran yang ditawarkan.
7. Penerima menulis ke `Downloads/.oper-<transfer>-<i>.part` (`create_new`, tidak pernah menimpa),
   menghitung BLAKE3 sambil jalan. Ukuran & hash cocok → rename ke nama final (bentrok → ` (1)`).
8. Semua selesai → `transfer_complete`. Gagal / batal → `transfer_cancel`, `.part` dihapus.
   Pengirim baru menyatakan sukses setelah `transfer_complete` (maks 60 dtk).

Belum ada: resume (Tahap 1b) — koneksi putus = gagal, kirim ulang dari awal.

## Resume (Tahap 1b, belum diimplementasi)

1. Koneksi putus → kedua sisi menandai transfer `paused` (bukan gagal). `.part` disimpan.
2. Saat tersambung lagi, penerima mengirim `transfer_resume` dengan ukuran `.part` tiap entri.
3. Pengirim lanjut dari offset itu. Hash BLAKE3 dihitung ulang atas seluruh file saat selesai.

## Contoh

```json
{"type":"chat","text":"sudo firewall-cmd --add-port=53317/tcp","format":"code","lang":"bash","ts":1797050099164}
{"type":"file_offer","transfer":"5f0c…","kind":"folder","entries":[{"path":"project-oper/README.md","size":2048}],"total":2048}
{"type":"file_accept","transfer":"5f0c…","resume_from":[0]}
{"type":"file_reject","transfer":"5f0c…","reason":"no_space"}
```

## Handshake (`net/session.rs`)

0. TCP → **TLS 1.3** (aws-lc-rs, pertukaran kunci X25519MLKEM768). Kedua sisi wajib menunjukkan
   sertifikat perangkat (self-signed, `identity.crt.der`). Tanda tangan handshake diverifikasi;
   tidak ada CA — kepercayaan lewat sidik jari (SHA-256 sertifikat).
1. Klien kirim `hello`.
2. Server menunggu maks **5 dtk** (TLS + `hello`). Pesan pertama harus `hello`, `proto` sama,
   `id` bukan milik sendiri. `name`/`os`/`version` dibersihkan.
3. Server balas `hello`; klien memvalidasi dengan aturan yang sama.
4. Kedua sisi cek `trusted_peers.json` dengan `(id, sidik jari lawan)`:
   - cocok → **tepercaya** → **sesi** (lihat bawah);
   - `id` dikenal, sidik jari beda → **tolak** (peniru / identitas berubah → "Forget" lalu pairing ulang);
   - belum dikenal → server hanya menerima `pair_request` (maks 5 dtk), selain itu tutup.

Server membatasi **64 koneksi bersamaan**; kelebihan langsung ditutup.

## Pairing

1. A kirim `pair_request`. Kedua sisi menghitung sendiri kode 6 digit:
   `SHA-256("oper-pairing-v1\0" ‖ fp_kecil ‖ "\0" ‖ fp_besar)[0..4] mod 1_000_000`,
   fp = sidik jari sertifikat yang **terlihat di sesi TLS ini**. Penyusup di tengah (MITM) punya
   sertifikat sendiri → kode di kedua layar berbeda.
2. Kedua layar menampilkan kode + nama. User membandingkan, lalu **Codes match** / **Cancel**.
3. Masing-masing sisi kirim `pair_confirm {ok}` sesuai jawaban user lokalnya.
4. Hanya bila **jawaban sendiri dan lawan sama-sama `ok`**, sisi itu menyimpan `(id, nama, sidik jari)`.
5. Batas: 60 dtk untuk menjawab; hanya **satu prompt pairing masuk** sekaligus — permintaan lain
   langsung dibalas `pair_confirm {ok:false}`.
`version` = versi app, hanya informasi; kompatibilitas ditentukan `proto`.

## Sesi (perangkat tepercaya)

- Koneksi TLS tetap terbuka; **kedua arah** boleh mengirim. Satu sesi per perangkat (yang terbaru dipakai).
- Pengirim memakai sesi yang ada; bila belum ada / putus → sambung ulang ke alamat yang dikenal.
- `chat`: `text` maks **65 536 karakter** (lebih panjang → kirim sebagai file, Tahap 1b), harus ada isi.
  Penerima membuang karakter kontrol kecuali `\n`/`\t`; bidi dibiarkan (teks RTL sah; UI merender teks, bukan HTML).
  `ts` dari pengirim **diabaikan** — UI memakai waktu terima lokal. `lang` dibersihkan, maks 32 karakter.
- Maks **30 pesan/detik** per sesi; lewat batas → sesi diputus.
- Frame data & pesan yang belum dikenal di dalam sesi diabaikan (kompatibilitas ke depan).
