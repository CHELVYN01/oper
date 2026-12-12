import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { EVT_PAIR, type PairEvent } from "#lib/types.ts";

type Prompt = Extract<PairEvent, { type: "pair_prompt" }>;

/** Status dialog pairing. Satu pairing sekaligus (backend menolak sisanya). */
class PairingStore {
  /** Kode yang sedang ditampilkan. */
  prompt = $state<Prompt | null>(null);
  /** User lokal sudah menekan "Codes match" → menunggu perangkat lain. */
  confirmed = $state(false);
  /** Sedang menghubungi perangkat (sebelum kode muncul). */
  connecting = $state<string | null>(null);
  /** Hasil terakhir untuk ditampilkan sebentar. */
  result = $state<{ ok: boolean; text: string } | null>(null);

  async init(): Promise<() => void> {
    return listen<PairEvent>(EVT_PAIR, (e) => {
      const ev = e.payload;
      if (ev.type === "pair_prompt") {
        this.prompt = ev;
        this.confirmed = false;
        this.connecting = null;
        this.result = null;
      } else if (ev.type === "pair_done") {
        const name = this.prompt?.peer_id === ev.peer_id ? this.prompt.name : "device";
        this.prompt = null;
        this.confirmed = false;
        this.result = ev.ok
          ? { ok: true, text: `Paired with ${name}` }
          : { ok: false, text: ev.reason ?? "Pairing failed" };
      }
    });
  }

  /** Mulai pairing dari sisi ini. */
  async start(peerId: string, name: string): Promise<void> {
    this.result = null;
    this.connecting = name;
    try {
      await invoke<string>("pair_device", { id: peerId });
    } catch (err) {
      // pair_done sudah mengisi `result` bila kode sempat tampil.
      if (!this.result) this.result = { ok: false, text: String(err) };
    } finally {
      this.connecting = null;
    }
  }

  async respond(accept: boolean): Promise<void> {
    if (!this.prompt) return;
    this.confirmed = accept;
    await invoke<boolean>("pair_respond", { peerId: this.prompt.peer_id, accept });
  }

  async forget(deviceId: string): Promise<void> {
    await invoke<boolean>("forget_device", { deviceId });
  }
}

export const pairing = new PairingStore();
