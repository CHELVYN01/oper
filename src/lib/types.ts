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
  via: "lan" | "manual";
};

/** Event Tauri (lihat konstanta EVT_* di src-tauri/src/lib.rs). */
export const EVT_DEVICES_UPDATED = "devices://updated";
