import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import {
  EVT_CHAT,
  EVT_TRANSFER,
  type ChatEvent,
  type ChatMessage,
  type Transfer,
  type TransferEvent,
} from "#lib/types.ts";
import { formatBytes } from "#lib/format.ts";
import { notify, offerSummary, safe } from "#lib/notify.ts";
import { devices } from "#lib/stores/devices.svelte.ts";

/** Max messages kept per device (memory only). */
const MAX_KEEP = 1000;
/** Same as `MAX_CHAT_CHARS` in Rust. */
export const MAX_CHAT_CHARS = 64 * 1024;

let nextKey = 1;

/** Chat history per device_id. Never written to disk. */
class ChatStore {
  threads = $state<Record<string, ChatMessage[]>>({});
  /** Unread message count per device_id. */
  unread = $state<Record<string, number>>({});
  /** Transfers by id. */
  transfers = $state<Record<string, Transfer>>({});
  /** device_id currently open. */
  open: string | null = null;
  /** Files dropped on Home, waiting for a destination device to be picked. */
  pending = $state<string[]>([]);
  /** Sender name of each incoming transfer, for the "received" notification. */
  private senders: Record<string, string> = {};

  async init(): Promise<() => void> {
    const offTransfer = await listen<TransferEvent>(EVT_TRANSFER, (e) => this.onTransfer(e.payload));
    const offChat = await listen<ChatEvent>(EVT_CHAT, (e) => {
      const m = e.payload;
      this.push(m.peer_id, {
        key: nextKey++,
        kind: "text",
        text: m.text,
        format: m.format,
        incoming: true,
        ts: m.ts,
        status: "sent",
      });
      this.bump(m.peer_id);
    });
    return () => {
      offTransfer();
      offChat();
    };
  }

  private bump(deviceId: string): void {
    if (this.open !== deviceId) this.unread[deviceId] = (this.unread[deviceId] ?? 0) + 1;
  }

  private onTransfer(ev: TransferEvent): void {
    if (ev.type === "file_offer" || ev.type === "transfer_outgoing") {
      const incoming = ev.type === "file_offer";
      this.transfers[ev.transfer] = {
        id: ev.transfer,
        peerId: ev.peer_id,
        incoming,
        kind: ev.kind,
        files: ev.files,
        total: ev.total,
        done: 0,
        status: incoming ? "offered" : "waiting",
        reason: null,
        saved: [],
        local: ev.type === "transfer_outgoing" ? ev.local : [],
        paused: [],
        speed: 0,
        sample: { at: 0, done: 0 },
      };
      this.push(ev.peer_id, {
        key: nextKey++,
        kind: "transfer",
        transfer: ev.transfer,
        text: "",
        format: "text",
        incoming,
        ts: Date.now(),
        status: "sent",
      });
      if (incoming) {
        this.bump(ev.peer_id);
        this.senders[ev.transfer] = ev.name;
        const linux = devices.me?.os === "linux";
        void notify(`${safe(ev.name, false)} wants to send you something`, `${safe(offerSummary(ev.kind, ev.files), linux)} · ${formatBytes(ev.total)} · Open Oper to accept`);
      }
      return;
    }
    const t = this.transfers[ev.transfer];
    if (!t) return;
    if (ev.type === "transfer_progress") {
      const now = performance.now();
      const dt = (now - t.sample.at) / 1000;
      if (t.sample.at > 0 && dt > 0 && ev.done >= t.sample.done) {
        const rate = (ev.done - t.sample.done) / dt;
        // Smooth it so the number doesn't jump around every 200 ms.
        t.speed = t.speed > 0 ? t.speed * 0.8 + rate * 0.2 : rate;
      }
      t.sample = { at: now, done: ev.done };
      t.done = ev.done;
      t.status = "running";
    } else if (ev.type === "transfer_paused" || ev.type === "transfer_resumed") {
      t.paused = t.paused.filter((b) => b !== ev.by);
      if (ev.type === "transfer_paused") t.paused.push(ev.by);
      // After a pause or a reconnect, measure the speed from scratch.
      t.speed = 0;
      t.sample = { at: 0, done: t.done };
    } else {
      t.status = ev.ok ? "done" : "failed";
      t.reason = ev.reason;
      t.saved = ev.saved;
      if (ev.ok) t.done = t.total;
      const from = this.senders[ev.transfer];
      delete this.senders[ev.transfer];
      if (t.incoming && ev.ok && from !== undefined) {
        const linux = devices.me?.os === "linux";
        void notify(`Received from ${safe(from, false)}`, `${safe(offerSummary(t.kind, t.files), linux)} · saved to Downloads`);
      }
    }
  }

  /** Send files (local paths). Validation errors show up as a failed message in the thread. */
  async sendFiles(deviceId: string, paths: string[]): Promise<void> {
    if (paths.length === 0) return;
    try {
      await invoke<string>("send_files", { deviceId, paths });
    } catch (err) {
      this.push(deviceId, {
        key: nextKey++,
        kind: "text",
        text: `${paths.length} item${paths.length > 1 ? "s" : ""}`,
        format: "text",
        incoming: false,
        ts: Date.now(),
        status: "failed",
        error: String(err),
      });
    }
  }

  /** Send a pasted image / text file (`kind: clipboard`). */
  async sendClipboard(deviceId: string, path: string, name: string): Promise<void> {
    try {
      await invoke<string>("send_clipboard", { deviceId, path });
    } catch (err) {
      this.push(deviceId, {
        key: nextKey++,
        kind: "text",
        text: name,
        format: "text",
        incoming: false,
        ts: Date.now(),
        status: "failed",
        error: String(err),
      });
    }
  }

  async respondOffer(id: string, accept: boolean): Promise<void> {
    const t = this.transfers[id];
    if (t && accept) t.status = "running";
    await invoke<boolean>("respond_offer", { transfer: id, accept });
  }

  async pauseTransfer(id: string, paused: boolean): Promise<void> {
    await invoke<boolean>("pause_transfer", { transfer: id, paused });
  }

  async cancelTransfer(id: string): Promise<void> {
    await invoke<boolean>("cancel_transfer", { transfer: id });
  }

  thread(deviceId: string): ChatMessage[] {
    return this.threads[deviceId] ?? [];
  }

  markRead(deviceId: string): void {
    this.open = deviceId;
    if (this.unread[deviceId]) this.unread[deviceId] = 0;
  }

  async send(deviceId: string, text: string, code: boolean): Promise<void> {
    const msg: ChatMessage = {
      key: nextKey++,
      kind: "text",
      text,
      format: code ? "code" : "text",
      incoming: false,
      ts: Date.now(),
      status: "sending",
    };
    this.push(deviceId, msg);
    const m = this.thread(deviceId).find((x) => x.key === msg.key)!;
    try {
      m.ts = await invoke<number>("send_chat", { deviceId, text, code });
      m.status = "sent";
    } catch (err) {
      m.status = "failed";
      m.error = String(err);
    }
  }

  private push(deviceId: string, msg: ChatMessage): void {
    const list = this.threads[deviceId] ?? [];
    list.push(msg);
    if (list.length > MAX_KEEP) list.splice(0, list.length - MAX_KEEP);
    this.threads[deviceId] = list;
  }
}

export const chat = new ChatStore();
