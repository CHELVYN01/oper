<script lang="ts">
  import { tick } from "svelte";
  import { getCurrentWebview } from "@tauri-apps/api/webview";
  import { open as openDialog } from "@tauri-apps/plugin-dialog";
  import { MEDIA_EXTENSIONS } from "#lib/media.ts";
  import TransferCard from "#lib/components/TransferCard.svelte";
  import { chat, MAX_CHAT_CHARS } from "#lib/stores/chat.svelte.ts";
  import { pairing } from "#lib/stores/pairing.svelte.ts";
  import { clock } from "#lib/format.ts";
  import { osLabel } from "#lib/os.ts";
  import { invoke } from "@tauri-apps/api/core";
  import { formatBytes } from "#lib/format.ts";
  import type { Clip, Pasted, Peer } from "#lib/types.ts";

  let { peer }: { peer: Peer } = $props();

  let draft = $state("");
  let code = $state(false);
  let menu = $state(false);
  let info = $state(false);
  let dragging = $state(false);
  let copied = $state<number | null>(null);
  /** Pasted image / long text waiting in the composer (sent with the next message). */
  let pending = $state<Pasted | null>(null);
  let notice = $state<string | null>(null);
  let list: HTMLElement | undefined = $state();
  let box: HTMLTextAreaElement | undefined = $state();
  const deviceId = $derived(peer.device_id!);
  const messages = $derived(chat.thread(deviceId));
  const tooLong = $derived(draft.length > MAX_CHAT_CHARS);

  async function attach() {
    menu = false;
    const picked = await openDialog({ multiple: true, directory: false, title: `Send to ${peer.name}` });
    if (picked) chat.sendFiles(deviceId, Array.isArray(picked) ? picked : [picked]);
  }

  async function attachMedia() {
    menu = false;
    const picked = await openDialog({
      multiple: true,
      directory: false,
      title: `Send photos & videos to ${peer.name}`,
      filters: [{ name: "Photos & videos", extensions: MEDIA_EXTENSIONS }],
    });
    if (picked) chat.sendFiles(deviceId, Array.isArray(picked) ? picked : [picked]);
  }

  async function attachFolder() {
    menu = false;
    const picked = await openDialog({ multiple: true, directory: true, title: `Send a folder to ${peer.name}` });
    if (picked) chat.sendFiles(deviceId, Array.isArray(picked) ? picked : [picked]);
  }

  /** "Pasted image 2026-12-12 20.41.07" — local time, safe in file names. */
  function label(what: string): string {
    const d = new Date();
    const p = (n: number) => String(n).padStart(2, "0");
    return `${what} ${d.getFullYear()}-${p(d.getMonth() + 1)}-${p(d.getDate())} ${p(d.getHours())}.${p(d.getMinutes())}.${p(d.getSeconds())}`;
  }

  function flash(text: string) {
    notice = text;
    setTimeout(() => notice === text && (notice = null), 3000);
  }

  /** Long text → a .txt chip instead of a chat message. */
  async function textAsFile(text: string) {
    try {
      pending = await invoke<Pasted>("text_to_file", { label: label("Pasted text"), text });
    } catch (err) {
      flash(String(err));
    }
  }

  /** "+" → Paste clipboard: text goes into the message box, an image becomes a chip. */
  async function pasteClipboard() {
    menu = false;
    try {
      const clip = await invoke<Clip>("read_clipboard", { label: label("Pasted image") });
      if (clip.type === "image") pending = clip;
      else if (clip.type === "text") {
        if (draft.length + clip.text.length > MAX_CHAT_CHARS) await textAsFile(clip.text);
        else draft += clip.text;
        tick().then(() => box?.focus());
      } else flash("The clipboard is empty");
    } catch (err) {
      flash(String(err));
    }
  }

  /** Ctrl+V: text pastes normally; with no text (e.g. a screenshot) look for an image. */
  async function onPaste(e: ClipboardEvent) {
    if (e.clipboardData?.getData("text/plain")) return;
    e.preventDefault();
    try {
      const clip = await invoke<Clip>("read_clipboard", { label: label("Pasted image") });
      if (clip.type === "image") pending = clip;
    } catch (err) {
      flash(String(err));
    }
  }

  function codeMode() {
    menu = false;
    code = true;
    tick().then(() => box?.focus());
  }

  async function copy(key: number, text: string) {
    await navigator.clipboard.writeText(text);
    copied = key;
    setTimeout(() => copied === key && (copied = null), 1500);
  }

  // Drag & drop from the file manager → send to this device.
  $effect(() => {
    let unlisten: (() => void) | undefined;
    let alive = true;
    getCurrentWebview()
      .onDragDropEvent((e) => {
        const p = e.payload;
        if (p.type === "enter" || p.type === "over") dragging = true;
        else if (p.type === "leave") dragging = false;
        else if (p.type === "drop") {
          dragging = false;
          chat.sendFiles(deviceId, p.paths);
        }
      })
      .then((u) => (alive ? (unlisten = u) : u()));
    return () => {
      alive = false;
      unlisten?.();
    };
  });

  // Files picked/dropped on Home before a destination was chosen → send to this device.
  $effect(() => {
    if (chat.pending.length > 0 && peer.online) {
      const paths = chat.pending;
      chat.pending = [];
      chat.sendFiles(deviceId, paths);
    }
  });

  $effect(() => {
    chat.markRead(deviceId);
    return () => {
      if (chat.open === deviceId) chat.open = null;
    };
  });

  // Scroll to the bottom when a new message arrives.
  $effect(() => {
    void messages.length;
    tick().then(() => list?.scrollTo({ top: list.scrollHeight }));
  });

  function send() {
    const text = draft;
    if (tooLong || (!text.trim() && !pending)) return;
    if (pending) {
      chat.sendClipboard(deviceId, pending.path, pending.name);
      pending = null;
    }
    draft = "";
    if (text.trim()) chat.send(deviceId, text, code);
  }

  async function sendLongAsFile() {
    const text = draft;
    await textAsFile(text);
    if (pending) draft = "";
  }

  function onKey(e: KeyboardEvent) {
    // Enter = send, Shift+Enter = new line. Code mode: Ctrl/Cmd+Enter.
    const submit = code ? e.key === "Enter" && (e.ctrlKey || e.metaKey) : e.key === "Enter" && !e.shiftKey;
    if (submit && !e.isComposing) {
      e.preventDefault();
      send();
    } else if (e.key === "Escape") {
      menu = false;
    }
  }
</script>

<section class="relative flex h-full min-w-0 flex-1 flex-col bg-white">
  <header class="flex items-center gap-3 border-b border-line px-6 py-5 lg:gap-4 lg:px-16 lg:py-6">
    <div class="min-w-0 flex-1">
      <h2 class="truncate font-display text-[30px] leading-tight uppercase lg:text-[40px]">{peer.name}</h2>
      <p class="label mt-1 flex items-center gap-2 truncate text-muted">
        <span class="size-2 rounded-full {peer.online ? 'bg-ok' : 'bg-line'}"></span>
        {peer.online ? "Online" : "Offline"} · {osLabel(peer.os)} · {peer.addrs[0] ?? "?"} · {peer.via} · 🔒 Encrypted
      </p>
    </div>
    <div class="relative">
      <button class="rounded-full border border-ink px-5 py-2.5 font-medium whitespace-nowrap hover:bg-surface lg:px-7 lg:py-3" onclick={() => (info = !info)}>Info</button>
      {#if info}
        <div class="absolute top-full right-0 z-30 mt-2 w-72 space-y-3 rounded-[18px] border border-line bg-white p-5 shadow-xl">
          <p class="label text-muted">Paired device</p>
          <p class="text-sm">
            Messages and files travel over TLS 1.3 straight to {peer.name}. Its identity was verified with a 6-digit code.
          </p>
          <p class="label text-muted">Version {peer.version || "?"} · port {peer.port}</p>
          <button
            class="label text-brand hover:underline"
            onclick={() => {
              info = false;
              pairing.forget(deviceId);
            }}>Forget this device</button
          >
        </div>
      {/if}
    </div>
    <button class="rounded-full bg-brand px-6 py-2.5 font-medium whitespace-nowrap text-white hover:bg-brand-dark lg:px-10 lg:py-3" onclick={attach}>Send file ↗</button>
  </header>

  <div bind:this={list} class="flex-1 space-y-5 overflow-y-auto px-6 py-6 lg:px-16 lg:py-8">
    {#if messages.length === 0}
      <div class="mx-auto max-w-md pt-16 text-center">
        <p class="label text-brand">Say hi</p>
        <p class="mt-3 font-display text-[32px] leading-tight font-light">Send {peer.name} anything.</p>
        <p class="mt-3 text-muted">
          Messages, code and files of any size. Messages live only in memory and disappear when Oper closes.
        </p>
      </div>
    {:else}
      <p class="label text-center text-muted">Today · {clock(messages[0].ts)}</p>
    {/if}

    {#each messages as m (m.key)}
      <div class="flex {m.incoming ? 'justify-start' : 'justify-end'}">
        {#if m.kind === "transfer" && m.transfer && chat.transfers[m.transfer]}
          <TransferCard t={chat.transfers[m.transfer]} peerName={peer.name} />
        {:else if m.format === "code"}
          <div class="w-[440px] max-w-[90%] rounded-[18px] bg-ink p-5 text-white {m.status === 'failed' ? 'opacity-60' : ''}">
            <div class="flex items-center justify-between">
              <span class="label text-white/60">Code{m.status === "sending" ? " · sending…" : ""}</span>
              <button class="label rounded-full bg-white/10 px-3 py-1 hover:bg-white/20" onclick={() => copy(m.key, m.text)}
                >{copied === m.key ? "Copied" : "Copy"}</button
              >
            </div>
            <pre class="mt-3 font-mono text-[13px] leading-relaxed whitespace-pre-wrap [overflow-wrap:anywhere]">{m.text}</pre>
            {#if m.error}<p class="mt-2 text-xs text-brand">{m.error}</p>{/if}
          </div>
        {:else}
          <div class="max-w-[85%] lg:max-w-[70%]">
            <div
              class="rounded-[18px] px-5 py-3.5 text-[16px] leading-relaxed
                {m.incoming ? 'bg-surface' : 'bg-brand text-white'}
                {m.status === 'failed' ? 'opacity-50' : ''}"
            >
              <p class="break-words whitespace-pre-wrap">{m.text}</p>
            </div>
            {#if m.status !== "sent" || m.error}
              <p class="label mt-1 text-right {m.status === 'failed' ? 'text-brand' : 'text-muted'}">
                {m.status === "sending" ? "Sending…" : (m.error ?? "Not sent")}
              </p>
            {/if}
          </div>
        {/if}
      </div>
    {/each}
  </div>

  <div class="relative px-6 pb-5 lg:px-16 lg:pb-6">
    {#if menu}
      <div class="absolute bottom-full left-6 z-30 lg:left-16 mb-3 w-80 rounded-[18px] border border-line bg-white p-2 shadow-xl">
        <button class="flex w-full items-center gap-3 rounded-xl px-3 py-2.5 text-left hover:bg-surface" onclick={attach}>
          <span class="label grid size-9 place-items-center rounded-lg bg-brand-soft text-brand">Any</span>
          <span class="flex-1"
            ><span class="block font-medium">File</span><span class="label text-muted">Any type, any size</span></span
          >
        </button>
        <button class="flex w-full items-center gap-3 rounded-xl px-3 py-2.5 text-left hover:bg-surface" onclick={attachFolder}>
          <span class="label grid size-9 place-items-center rounded-lg bg-brand-soft text-brand">Dir</span>
          <span class="flex-1"
            ><span class="block font-medium">Folder</span><span class="label text-muted">Keeps its structure</span></span
          >
        </button>
        <button class="flex w-full items-center gap-3 rounded-xl px-3 py-2.5 text-left hover:bg-surface" onclick={attachMedia}>
          <span class="label grid size-9 place-items-center rounded-lg bg-brand-soft text-brand">Img</span>
          <span class="flex-1"
            ><span class="block font-medium">Photo &amp; video</span><span class="label text-muted">Shown as a gallery</span></span
          >
        </button>
        <button class="flex w-full items-center gap-3 rounded-xl px-3 py-2.5 text-left hover:bg-surface" onclick={pasteClipboard}>
          <span class="label grid size-9 place-items-center rounded-lg bg-brand-soft text-brand">Clp</span>
          <span class="flex-1"
            ><span class="block font-medium">Paste clipboard</span><span class="label text-muted">Text or image</span></span
          >
          <span class="label text-muted">Ctrl+V</span>
        </button>
        <button class="flex w-full items-center gap-3 rounded-xl px-3 py-2.5 text-left hover:bg-surface" onclick={codeMode}>
          <span class="label grid size-9 place-items-center rounded-lg bg-brand-soft text-brand">&lt;/&gt;</span>
          <span class="flex-1"
            ><span class="block font-medium">Code snippet</span><span class="label text-muted">Monospace + copy</span></span
          >
        </button>
      </div>
    {/if}
    <form
      class="flex items-end gap-3 rounded-[20px] border border-line p-3 focus-within:border-ink"
      onsubmit={(e) => {
        e.preventDefault();
        send();
      }}
    >
      <button
        type="button"
        class="grid size-10 shrink-0 place-items-center rounded-full text-xl transition {menu ? 'bg-ink text-white' : 'bg-surface hover:bg-line'}"
        aria-label="Attach"
        aria-expanded={menu}
        onclick={() => (menu = !menu)}>{menu ? "×" : "+"}</button
      >
      <div class="min-w-0 flex-1">
        {#if pending}
          <div class="mb-2 inline-flex max-w-full items-center gap-3 rounded-xl bg-surface p-2 pr-3">
            {#if pending.preview}
              <img src={pending.preview} alt="" class="size-10 shrink-0 rounded-lg object-cover" />
            {:else}
              <span class="label grid size-10 shrink-0 place-items-center rounded-lg bg-brand-soft text-brand"
                >{pending.name.endsWith(".txt") ? "Txt" : "Img"}</span
              >
            {/if}
            <span class="min-w-0"
              ><span class="block truncate font-medium" title={pending.name}>{pending.name}</span><span class="label text-muted"
                >Clipboard · {formatBytes(pending.size)}</span
              ></span
            >
            <button type="button" class="ml-1 text-lg text-muted hover:text-ink" aria-label="Remove" onclick={() => (pending = null)}
              >×</button
            >
          </div>
        {/if}
        {#if code}
          <span class="label mb-1 inline-flex items-center gap-2 rounded-full bg-ink px-3 py-1 text-white">
            Code <button type="button" aria-label="Exit code mode" onclick={() => (code = false)}>×</button>
          </span>
        {/if}
        <textarea
          bind:this={box}
          bind:value={draft}
          onkeydown={onKey}
          onpaste={onPaste}
          rows={code ? 6 : 1}
          placeholder={code ? "Paste code…" : pending ? "Add a caption…" : `Message ${peer.name}…`}
          class="block max-h-60 min-h-10 w-full resize-none bg-transparent px-2 py-2 text-[16px] outline-none placeholder:text-muted
            {code ? 'font-mono text-[13px]' : ''}"
        ></textarea>
      </div>
      <button
        type="submit"
        class="grid size-10 shrink-0 place-items-center rounded-full bg-brand text-white hover:bg-brand-dark disabled:opacity-30"
        aria-label="Send"
        disabled={(!draft.trim() && !pending) || tooLong}>↑</button
      >
    </form>
    <p class="label mt-3 {tooLong ? 'text-brand' : 'text-muted'}">
      {#if tooLong}
        Too long for one message —
        <button type="button" class="label text-brand underline" onclick={sendLongAsFile}>Send as .txt file</button>
      {:else if notice}
        <span class="text-brand">{notice}</span>
      {:else}
        {code ? "Ctrl+Enter to send" : "Enter to send · Shift+Enter for a new line"} · Ctrl+V to paste · Drop files or folders anywhere
      {/if}
    </p>
  </div>

  {#if dragging}
    <div
      class="pointer-events-none absolute inset-x-4 top-24 bottom-4 lg:inset-x-8 lg:top-[118px] lg:bottom-8 z-40 grid place-items-center rounded-[24px] border-2 border-dashed border-brand bg-brand-soft/95"
    >
      <div class="text-center">
        <span class="mx-auto grid size-22 place-items-center rounded-full bg-brand text-4xl text-white">↓</span>
        <p class="mt-8 px-6 font-display text-[clamp(32px,4vw,52px)] leading-tight">Drop to send to {peer.name}</p>
        <p class="mt-2 text-lg text-muted">Files and folders of any type — no size limit.</p>
      </div>
    </div>
  {/if}
</section>
