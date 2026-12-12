// Cerminan struct Rust — selaraskan manual dengan src-tauri/src.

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
  /** lan = mDNS, manual = IP/host, tailscale = manual dengan alamat Tailscale */
  via: "lan" | "manual" | "tailscale";
  /** lan selalu true; manual = port Oper bisa dijangkau saat terakhir dicek */
  online: boolean;
  /** UUID perangkat (mDNS / hello); null = belum pernah tersambung */
  device_id: string | null;
  /** sudah dipairing (sertifikat tersimpan sebagai tepercaya) */
  paired: boolean;
};

/** `net::session::NodeEvent` (tanpa `trust_changed`, yang dikirim sebagai devices://updated) */
export type PairEvent =
  | { type: "pair_prompt"; peer_id: string; name: string; code: string; incoming: boolean }
  | { type: "pair_done"; peer_id: string; ok: boolean; reason: string | null };

/** Event Tauri (lihat konstanta EVT_* di src-tauri/src/lib.rs). */
export const EVT_DEVICES_UPDATED = "devices://updated";
export const EVT_PAIR = "pair://event";
export const EVT_CHAT = "chat://message";

/** `net::session::NodeEvent::Chat` */
export type ChatEvent = {
  type: "chat";
  peer_id: string;
  text: string;
  format: "text" | "code";
  lang: string | null;
  /** waktu terima lokal (ms) */
  ts: number;
};

/** Satu pesan di UI. Hanya di memori — hilang saat app ditutup. */
export type ChatMessage = {
  key: number;
  text: string;
  format: "text" | "code";
  incoming: boolean;
  ts: number;
  status: "sending" | "sent" | "failed";
  error?: string;
};
