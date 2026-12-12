import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { EVT_CHAT, type ChatEvent, type ChatMessage } from "#lib/types.ts";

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
  /** device_id yang sedang dibuka. */
  open: string | null = null;

  async init(): Promise<() => void> {
    return listen<ChatEvent>(EVT_CHAT, (e) => {
      const m = e.payload;
      this.push(m.peer_id, {
        key: nextKey++,
        text: m.text,
        format: m.format,
        incoming: true,
        ts: m.ts,
        status: "sent",
      });
      if (this.open !== m.peer_id) this.unread[m.peer_id] = (this.unread[m.peer_id] ?? 0) + 1;
    });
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
