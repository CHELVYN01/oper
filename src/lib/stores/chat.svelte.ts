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

/** Batas pesan yang disimpan per perangkat (memori saja). */
const MAX_KEEP = 1000;
/** Sama dengan `MAX_CHAT_CHARS` di Rust. */
export const MAX_CHAT_CHARS = 64 * 1024;

let nextKey = 1;

/** Riwayat chat per device_id. Tidak pernah ditulis ke disk. */
class ChatStore {
  threads = $state<Record<string, ChatMessage[]>>({});
  /** Jumlah pesan belum dibaca per device_id. */
  unread = $state<Record<string, number>>({});
  /** Transfer per id. */
  transfers = $state<Record<string, Transfer>>({});
  /** device_id yang sedang dibuka. */
  open: string | null = null;
  /** File yang di-drop di Home, menunggu dipilih perangkat tujuannya. */
  pending = $state<string[]>([]);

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
        files: ev.files,
        total: ev.total,
        done: 0,
        status: incoming ? "offered" : "waiting",
        reason: null,
        saved: [],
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
      if (incoming) this.bump(ev.peer_id);
      return;
    }
    const t = this.transfers[ev.transfer];
    if (!t) return;
    if (ev.type === "transfer_progress") {
      t.done = ev.done;
      t.status = "running";
    } else {
      t.status = ev.ok ? "done" : "failed";
      t.reason = ev.reason;
      t.saved = ev.saved;
      if (ev.ok) t.done = t.total;
    }
  }

  /** Kirim file (path lokal). Error validasi tampil sebagai pesan gagal di thread. */
  async sendFiles(deviceId: string, paths: string[]): Promise<void> {
    if (paths.length === 0) return;
    try {
      await invoke<string>("send_files", { deviceId, paths });
    } catch (err) {
      this.push(deviceId, {
        key: nextKey++,
        kind: "text",
        text: `${paths.length} file${paths.length > 1 ? "s" : ""}`,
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
