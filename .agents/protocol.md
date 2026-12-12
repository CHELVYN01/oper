# Protokol

Sumber kebenaran kode: `src-tauri/src/net/protocol.rs`. **Update keduanya bersamaan.**

- Transport: TCP (port default **53317**), dibungkus TLS setelah pairing.
- Framing (`net/frame.rs`): `[u32 BE len][u8 kind][payload]`, `len` = 1 + panjang payload.
  `kind 0` = JSON `Message`, `kind 1` = data biner (isi file setelah `file_chunk`).
  Payload maks **4 MiB** (`MAX_FRAME_LEN`); panjang dicek sebelum alokasi.
- Versi protokol: `PROTOCOL_VERSION = 1` di `hello.proto`. Beda → koneksi ditolak.
- JSON memakai tag `type` dengan nama snake_case.
- **Tanpa batas ukuran**: chunk 1 MiB, ditulis langsung ke `<nama>.part`, tidak pernah dimuat utuh ke memori.

| `type` | Field | Arah | Keterangan |
|---|---|---|---|
| `hello` | `proto`, `id`, `name`, `os`, `version` | dua arah | Wajib jadi pesan pertama |
| `pair_request` | `code` | A → B | Kode 6 digit tampil di kedua layar |
| `pair_confirm` | `ok` | B → A | Hasil pairing |
| `chat` | `text`, `format`, `lang?`, `ts` | dua arah | `format`: `text` \| `code`; `ts` = epoch ms |
| `file_offer` | `transfer`, `kind`, `entries[{path,size}]`, `total` | pengirim → penerima | Memicu kartu Accept/Decline |
| `file_accept` | `transfer`, `resume_from[]` | penerima → pengirim | Offset per entri (0 = baru) |
| `file_reject` | `transfer`, `reason` | penerima → pengirim | `declined` \| `no_space` |
| `file_chunk` | `transfer`, `index`, `offset` + data biner | pengirim → penerima | |
| `file_done` | `transfer`, `index`, `blake3` | pengirim → penerima | Hash hex per entri |
| `transfer_pause` | `transfer` | dua arah | |
| `transfer_resume` | `transfer`, `resume_from[]` | dua arah | Juga dipakai setelah koneksi pulih |
| `transfer_cancel` | `transfer` | dua arah | Penerima menghapus `.part` |

`kind`: `files` \| `folder` \| `media` \| `clipboard`.

## Aturan entri & path

- `path` relatif, pemisah `/`, contoh `project-oper/src/main.rs`.
- Penerima **wajib** menolak path absolut, `..`, komponen kosong, dan nama terlarang Windows
  (`CON`, `NUL`, …, karakter `<>:"|?*`). Bila nama bentrok → tambahkan ` (1)`, ` (2)`, …
- Sebelum `file_accept`: cek ruang disk ≥ `total` − yang sudah ada di `.part`; kalau kurang → `file_reject{no_space}`.
- `.part` di-rename ke nama final hanya setelah BLAKE3 cocok.

## Resume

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

1. Klien sambung → kirim `hello`.
2. Server menunggu maks **5 dtk**. Pesan pertama harus `hello`, `proto` sama, `id` bukan milik sendiri.
   `name`/`os`/`version` dibersihkan (karakter kontrol & bidi dibuang, panjang dibatasi).
3. Server balas `hello`; klien memvalidasi dengan aturan yang sama.
4. Belum ada pairing/TLS → koneksi ditutup setelah handshake (sesi menyusul).

Server membatasi **64 koneksi bersamaan**; kelebihan langsung ditutup.
`version` = versi app, hanya informasi; kompatibilitas ditentukan `proto`.
