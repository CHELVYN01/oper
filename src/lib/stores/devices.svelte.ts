import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { EVT_DEVICES_UPDATED, type DeviceInfo, type Peer } from "#lib/types.ts";

class DevicesStore {
  me = $state<DeviceInfo | null>(null);
  /** IP LAN perangkat ini (null bila tidak terdeteksi). */
  ip = $state<string | null>(null);
  peers = $state<Peer[]>([]);
  selectedId = $state<string | null>(null);
  selected = $derived(this.peers.find((p) => p.id === this.selectedId) ?? null);

  /** Muat data awal + dengarkan perubahan. Kembalikan fungsi unsubscribe. */
  async init(): Promise<() => void> {
    const unlisten = await listen<Peer[]>(EVT_DEVICES_UPDATED, (e) => {
      this.peers = e.payload;
    });
    [this.me, this.peers, this.ip] = await Promise.all([
      invoke<DeviceInfo>("local_device"),
      invoke<Peer[]>("list_devices"),
      invoke<string | null>("local_ip"),
    ]);
    return unlisten;
  }

  /** Tambah perangkat manual. Melempar pesan error siap tampil. */
  async add(input: string): Promise<Peer> {
    const peer = await invoke<Peer>("add_device", { input });
    this.selectedId = peer.id;
    return peer;
  }

  async remove(id: string): Promise<void> {
    await invoke<boolean>("remove_device", { id });
    if (this.selectedId === id) this.selectedId = null;
  }
}

export const devices = new DevicesStore();
