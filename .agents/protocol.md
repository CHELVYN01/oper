# Protocol

Source of truth in code: `src-tauri/src/net/protocol.rs`. **Update both together.**

- Transport: TCP (default port **53317**), **always mutual TLS 1.3** (both sides hold a device certificate).
- Framing (`net/frame.rs`): `[u32 BE len][u8 kind][payload]`, `len` = 1 + payload length.
  `kind 0` = JSON `Message`, `kind 1` = binary data (file contents after `file_chunk`).
  Max payload **4 MiB** (`MAX_FRAME_LEN`); the length is checked before allocating.
- Protocol version: `PROTOCOL_VERSION = 1` in `hello.proto`. Mismatch → connection rejected.
- JSON uses a `type` tag with snake_case names.
- **No size limit**: 1 MiB chunks, written straight to `<name>.part`, never loaded whole into memory.

| `type` | Fields | Direction | Notes |
|---|---|---|---|
| `hello` | `proto`, `id`, `name`, `os`, `version` | both | Must be the first message |
| `pair_request` | — | A → B | Request pairing. The code is **not** sent |
| `pair_confirm` | `ok` | both | Each side's user answer |
| `chat` | `text`, `format`, `lang?`, `ts` | both | `format`: `text` \| `code`; `ts` = epoch ms |
| `file_offer` | `transfer`, `kind`, `entries[{path,size}]`, `total` | sender → receiver | Triggers the Accept/Decline card |
| `file_accept` | `transfer`, `resume_from[]` | receiver → sender | Offset per entry (0 = new) |
| `file_reject` | `transfer`, `reason` | receiver → sender | `declined` \| `no_space` |
| `file_chunk` | `transfer`, `index`, `offset` + binary data | sender → receiver | |
| `file_done` | `transfer`, `index`, `blake3` | sender → receiver | Hex hash per entry |
| `transfer_pause` | `transfer` | both | Repeated every 15 s while paused (heartbeat) |
| `transfer_resume` | `transfer`, `resume_from[]`, `finished[]` | both | In-band: lifts a pause (empty lists). First message of a new connection: "continue this transfer"; the receiver answers with its offsets & saved indexes |
| `transfer_cancel` | `transfer` | both | The receiver deletes its `.part` files |
| `transfer_complete` | `transfer` | receiver → sender | All files saved & BLAKE3 matches |

`kind`: `files` \| `folder` \| `media` \| `clipboard`.

`kind` is only a hint for the UI. The receiver shows `folder` only if every entry sits inside one
top-level folder (`a/…`), `clipboard` only for a single loose file, and `media` only for loose
photos/videos; otherwise it treats the
offer as `files`.

### Clipboard

- Text that fits in a message (≤ 64K characters) is sent as a normal `chat`.
- An image, or text too long for a message, is saved by the sender as `Pasted image <time>.png` /
  `Pasted text <time>.txt` and sent as one entry with `kind: clipboard`. The transfer is otherwise
  identical to a file (Accept/Decline, BLAKE3).

### Folders

- The sender walks the folder recursively, sorted by name. **Links are never followed** (a link could
  point outside the folder or loop), sockets/pipes/devices are skipped. A folder with no files is refused.
- Every file is an entry with its path relative to the folder's parent: `Photos/2026/a.jpg`.
- Empty sub-folders are not sent (entries are files only).
- One folder picked alone → `kind: folder`; files and folders mixed → `kind: files` (paths still kept).
- The receiver puts the folder at `Downloads/<name>/`, or `Downloads/<name> (1)/` if that name exists —
  it never merges into an existing folder.

## Entry & path rules

- `path` is relative with `/` separators, e.g. `project-oper/src/main.rs`.
- The receiver **must** reject absolute paths, `..`, empty components, and names forbidden on Windows
  (`CON`, `NUL`, …, characters `<>:"|?*`). On a name clash → append ` (1)`, ` (2)`, …
- Before `file_accept`: check free disk space ≥ `total` − what's already in `.part`; if short → `file_reject{no_space}`.
- A `.part` file is renamed to its final name only after BLAKE3 matches.

## File transfer flow (`net/transfer.rs`)

1. The sender opens a **new TLS connection** to the trusted device (not the chat session → chat is never
   held up by large files). The first message after `hello` is `file_offer` (the server decides the
   connection type from the first message; max 5 s).
2. The receiver validates it (`validate_offer`): 1–10,000 entries, paths follow the rules above, no
   duplicates (case-insensitive), a file is never also the folder of another entry, sizes sum to
   `total` (no overflow). Failure → `file_reject{declined}`, nothing shown in the UI.
3. At most **8 offers** wait for an answer at once; more → immediate `file_reject`.
4. The UI shows an **Accept / Decline** card (5-minute limit). Before Accept, any message from the
   sender other than cancel is a violation → the transfer fails.
5. Accept → check disk space (`total` + 64 MiB left over) → `file_accept{resume_from: [0,…]}` or `file_reject{no_space}`.
6. The sender streams each file: `file_chunk{index, offset}` + **one** data frame (≤ 1 MiB), then
   `file_done{index, blake3}`. Chunks must be in order (`offset` = bytes received so far) and may not
   exceed the offered size.
7. The receiver writes to `Downloads/.oper-<transfer>-<i>.part` (`create_new`, never overwrites),
   hashing BLAKE3 on the fly. Size & hash match → rename to the final name (clash → ` (1)`).
8. All done → `transfer_complete`. Failure / cancel → `transfer_cancel`, `.part` files deleted.
   The sender reports success only after `transfer_complete` (max 60 s).

## Photos & videos (`kind: media`)

- The sender uses `media` when every picked item is a loose photo/video file (by extension:
  jpg jpeg png gif webp avif bmp heic heif tif tiff / mp4 m4v mov webm mkv avi 3gp). A folder of photos stays `folder`.
- The receiver keeps `media` only if every entry is one path component with such an extension;
  otherwise it shows `files`. SVG never counts (it's a document).
- Thumbnails are made on each device from its own files (the sender's picks, the receiver's saved
  files): nothing extra goes over the wire. Videos get an icon.

## Pause & resume

- Either side can pause: it sends `transfer_pause`, the sender stops between chunks (at most a few
  chunks already in flight still arrive). Resume = `transfer_resume` with empty lists. The UI shows
  who paused (`TransferPaused{by: me|peer|network}` / `TransferResumed`).
- While paused, the pausing side repeats `transfer_pause` every `idle_timeout / 2` (heartbeat).
  A side that hears nothing — no data, no heartbeat — for `idle_timeout` (30 s) treats the connection
  as dropped. Writes also give up after 30 s.

## Resume after a dropped connection

1. Connection drops (closed, I/O error, or 30 s of silence) → both sides emit
   `TransferPaused{by: network}`. The receiver keeps its open `.part` files and hashers in memory.
2. The **sender** reconnects (1 s, 2 s, 4 s … up to every 10 s) to any known address and sends
   `transfer_resume{transfer}` as the first message after `hello`.
3. The listener hands the connection to the waiting transfer only if it is **incoming, already
   accepted, and from the same device** that offered it. Otherwise → `transfer_cancel` + close.
4. The receiver answers `transfer_resume{resume_from: bytes per entry, finished: saved indexes}`.
   The sender checks it (one offset per entry, none past the size, indexes valid and unique) and
   continues from there, re-reading the file's first `offset` bytes so BLAKE3 still covers the whole file.
5. Nobody back within `resume_window` (10 min) → the transfer fails, `.part` files are deleted.
   Resume works only while both apps keep running (state is memory only).

## Examples

```json
{"type":"chat","text":"sudo firewall-cmd --add-port=53317/tcp","format":"code","lang":"bash","ts":1797050099164}
{"type":"file_offer","transfer":"5f0c…","kind":"folder","entries":[{"path":"project-oper/README.md","size":2048}],"total":2048}
{"type":"file_accept","transfer":"5f0c…","resume_from":[0]}
{"type":"file_reject","transfer":"5f0c…","reason":"no_space"}
```

## Handshake (`net/session.rs`)

0. TCP → **TLS 1.3** (aws-lc-rs, X25519MLKEM768 key exchange). Both sides must present their
   device certificate (self-signed, `identity.crt.der`). The handshake signature is verified;
   there is no CA — trust comes from the fingerprint (SHA-256 of the certificate).
1. The client sends `hello`.
2. The server waits at most **5 s** (TLS + `hello`). The first message must be `hello` with the same
   `proto` and an `id` that isn't its own. `name`/`os`/`version` are sanitized.
3. The server replies with `hello`; the client validates it with the same rules.
4. Both sides check `trusted_peers.json` with `(id, peer fingerprint)`:
   - match → **trusted** → **session** (see below);
   - known `id`, different fingerprint → **reject** (impostor / identity changed → "Forget" and pair again);
   - unknown → the server only accepts `pair_request` (max 5 s), otherwise it closes.

The server allows **64 concurrent connections**; extra ones are closed immediately.

## Pairing

1. A sends `pair_request`. Each side computes the 6-digit code on its own:
   `SHA-256("oper-pairing-v1\0" ‖ fp_low ‖ "\0" ‖ fp_high)[0..4] mod 1_000_000`,
   fp = the certificate fingerprints **seen in this TLS session**. A man in the middle (MITM) has
   its own certificate → the codes on the two screens differ.
2. Both screens show the code + name. The users compare, then press **Codes match** / **Cancel**.
3. Each side sends `pair_confirm {ok}` according to its local user's answer.
4. Only if **its own answer and the peer's answer are both `ok`** does a side store `(id, name, fingerprint)`.
5. Limits: 60 s to answer; only **one incoming pairing prompt** at a time — other requests get an
   immediate `pair_confirm {ok:false}`.
   On failure the connection is closed cleanly (close_notify + wait up to 1 s for the peer's answer).

`version` = app version, informational only; compatibility is decided by `proto`.

## Session (trusted devices)

- The TLS connection stays open; **both directions** may send. One session per device (the newest wins).
- The sender uses the existing session; if there is none / it dropped → reconnect to a known address.
- `chat`: `text` max **65,536 characters** (longer → send as a file, Stage 1b), must not be empty.
  The receiver strips control characters except `\n`/`\t`; bidi is kept (RTL text is legitimate; the UI renders text, not HTML).
  The sender's `ts` is **ignored** — the UI uses the local receive time. `lang` is sanitized, max 32 characters.
- At most **30 messages/second** per session; over the limit → the session is dropped.
- Data frames & unknown messages inside a session are ignored (forward compatibility).
