// Mirrors the Rust structs — keep in sync by hand with src-tauri/src.

/** `device::DeviceInfo` */
export type DeviceInfo = {
  id: string;
  name: string;
  os: string;
  version: string;
  port: number;
};

/** `net::discovery::Peer` */
export type Peer = {
  id: string;
  name: string;
  os: string;
  version: string;
  addrs: string[];
  port: number;
  /** lan = mDNS, manual = IP/host, tailscale = manual with a Tailscale address */
  via: "lan" | "manual" | "tailscale";
  /** lan is always true; manual = Oper's port was reachable at the last check */
  online: boolean;
  /** device UUID (mDNS / hello); null = never connected */
  device_id: string | null;
  /** paired (certificate stored as trusted) */
  paired: boolean;
};

/** `net::session::NodeEvent` (without `trust_changed`, which is sent as devices://updated) */
export type PairEvent =
  | { type: "pair_prompt"; peer_id: string; name: string; code: string; incoming: boolean }
  | { type: "pair_done"; peer_id: string; ok: boolean; reason: string | null };

/** Tauri events (see the EVT_* constants in src-tauri/src/lib.rs). */
export const EVT_DEVICES_UPDATED = "devices://updated";
export const EVT_PAIR = "pair://event";
export const EVT_CHAT = "chat://message";
export const EVT_TRANSFER = "transfer://event";

export type OfferFile = { name: string; size: number };

/** `files` = loose files; `folder` = one folder (structure kept). */
export type OfferKind = "files" | "folder" | "media" | "clipboard";

/** `NodeEvent` for file transfers. */
export type TransferEvent =
  | { type: "file_offer"; transfer: string; peer_id: string; name: string; kind: OfferKind; files: OfferFile[]; total: number }
  | { type: "transfer_outgoing"; transfer: string; peer_id: string; kind: OfferKind; files: OfferFile[]; total: number; local: string[] }
  | { type: "transfer_progress"; transfer: string; done: number; total: number }
  | { type: "transfer_paused"; transfer: string; by: PausedBy }
  | { type: "transfer_resumed"; transfer: string; by: PausedBy }
  | { type: "transfer_done"; transfer: string; ok: boolean; reason: string | null; saved: string[] };

/** Who paused a transfer; `network` = the connection dropped and it's reconnecting. */
export type PausedBy = "me" | "peer" | "network";

/** State of one transfer in the UI (memory only). */
export type Transfer = {
  id: string;
  peerId: string;
  incoming: boolean;
  kind: OfferKind;
  files: OfferFile[];
  total: number;
  done: number;
  /** offered = waiting for your answer; waiting = waiting for the other device's answer */
  status: "offered" | "waiting" | "running" | "done" | "failed";
  reason: string | null;
  /** Receiver: top-level items saved (files, or the folder they were put in). */
  saved: string[];
  /** Sender, `media` only: the local file of each entry (thumbnails). */
  local: string[];
  /** Who is holding the transfer right now (empty = moving). */
  paused: PausedBy[];
  /** Smoothed speed in bytes/s (0 = unknown). */
  speed: number;
  /** Last progress sample for the speed (`at` 0 = start fresh). */
  sample: { at: number; done: number };
};

/** `net::session::NodeEvent::Chat` */
export type ChatEvent = {
  type: "chat";
  peer_id: string;
  text: string;
  format: "text" | "code";
  lang: string | null;
  /** local receive time (ms) */
  ts: number;
};

/** One message in the UI. Memory only — gone when the app closes. */
export type ChatMessage = {
  key: number;
  /** text = chat message; transfer = file transfer card (`transfer` = id) */
  kind: "text" | "transfer";
  transfer?: string;
  text: string;
  format: "text" | "code";
  incoming: boolean;
  ts: number;
  status: "sending" | "sent" | "failed";
  error?: string;
};

/** A pasted image / long text saved by Oper, ready to send (`clipboard::Pasted`). */
export type Pasted = { path: string; name: string; size: number; preview: string | null };

/** What the clipboard holds (`clipboard::Clip`). */
export type Clip = { type: "text"; text: string } | ({ type: "image" } & Pasted) | { type: "empty" };
