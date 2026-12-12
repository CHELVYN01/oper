import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { EVT_DEVICES_UPDATED, type DeviceInfo, type Peer } from "$lib/types";

class DevicesStore {
  me = $state<DeviceInfo | null>(null);
  peers = $state<Peer[]>([]);
  selectedId = $state<string | null>(null);
  selected = $derived(this.peers.find((p) => p.id === this.selectedId) ?? null);

  /** Muat data awal + dengarkan perubahan. Kembalikan fungsi unsubscribe. */
  async init(): Promise<() => void> {
    const unlisten = await listen<Peer[]>(EVT_DEVICES_UPDATED, (e) => {
      this.peers = e.payload;
    });
    [this.me, this.peers] = await Promise.all([
      invoke<DeviceInfo>("local_device"),
      invoke<Peer[]>("list_devices"),
    ]);
    return unlisten;
  }
}

export const devices = new DevicesStore();
