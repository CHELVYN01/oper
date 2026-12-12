<script lang="ts">
  import { tick } from "svelte";
  import { getCurrentWebview } from "@tauri-apps/api/webview";
  import { open as openDialog } from "@tauri-apps/plugin-dialog";
  import TransferCard from "#lib/components/TransferCard.svelte";
  import { chat, MAX_CHAT_CHARS } from "#lib/stores/chat.svelte.ts";
  import { pairing } from "#lib/stores/pairing.svelte.ts";
  import { osIcon } from "#lib/os.ts";
  import type { Peer } from "#lib/types.ts";

  let { peer }: { peer: Peer } = $props();

  let draft = $state("");
  let code = $state(false);
  let list: HTMLElement | undefined = $state();
  const deviceId = $derived(peer.device_id!);
  const messages = $derived(chat.thread(deviceId));
  const tooLong = $derived(draft.length > MAX_CHAT_CHARS);
  let dragging = $state(false);

  async function attach() {
    const picked = await openDialog({ multiple: true, directory: false, title: `Send to ${peer.name}` });
    if (picked) chat.sendFiles(deviceId, Array.isArray(picked) ? picked : [picked]);
  }

  // Drag & drop file dari file manager ke jendela → kirim ke perangkat ini.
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

  $effect(() => {
    chat.markRead(deviceId);
    return () => {
      if (chat.open === deviceId) chat.open = null;
    };
  });

  // Gulir ke bawah saat ada pesan baru.
  $effect(() => {
    void messages.length;
    tick().then(() => list?.scrollTo({ top: list.scrollHeight }));
  });

  function send() {
    const text = draft;
    if (!text.trim() || tooLong) return;
    draft = "";
    chat.send(deviceId, text, code);
  }

  function onKey(e: KeyboardEvent) {
    // Enter = kirim, Shift+Enter = baris baru. Mode kode: Ctrl/Cmd+Enter.
    const submit = code ? e.key === "Enter" && (e.ctrlKey || e.metaKey) : e.key === "Enter" && !e.shiftKey;
    if (submit && !e.isComposing) {
      e.preventDefault();
      send();
    }
  }

  const time = (ts: number) => new Date(ts).toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" });
</script>

<section class="relative flex h-full w-full flex-col">
  {#if dragging}
    <div
      class="pointer-events-none absolute inset-3 z-40 grid place-items-center rounded-2xl border-2 border-dashed border-emerald-500 bg-zinc-950/85"
    >
      <div class="text-center">
        <p class="text-4xl">📥</p>
        <p class="mt-2 font-semibold">Drop to send to {peer.name}</p>
        <p class="text-sm text-zinc-400">Any file, any size. They'll be asked to accept.</p>
      </div>
    </div>
  {/if}
  <header class="flex items-center gap-3 border-b border-zinc-800 px-5 py-3">
    <span class="text-2xl">{osIcon(peer.os)}</span>
    <div class="min-w-0 flex-1">
      <p class="truncate font-semibold">{peer.name}</p>
      <p class="truncate text-xs text-zinc-500">
        🔒 encrypted · {peer.online ? "online" : "offline"} · {peer.addrs[0] ?? "?"}
      </p>
    </div>
    <button class="text-xs text-zinc-500 underline hover:text-zinc-300" onclick={() => pairing.forget(deviceId)}
      >Forget</button
    >
  </header>

  <div bind:this={list} class="flex-1 space-y-2 overflow-y-auto px-5 py-4">
    {#if messages.length === 0}
      <p class="pt-10 text-center text-sm text-zinc-500">
        Say hi to {peer.name}, or drop any file here. Messages live only in memory and disappear when Oper closes.
      </p>
    {/if}
    {#each messages as m (m.key)}
      {#if m.kind === "transfer" && m.transfer && chat.transfers[m.transfer]}
        <div class="flex {m.incoming ? 'justify-start' : 'justify-end'}">
          <TransferCard t={chat.transfers[m.transfer]} peerName={peer.name} />
        </div>
      {:else}
      <div class="flex {m.incoming ? 'justify-start' : 'justify-end'}">
        <div
          class="max-w-[75%] rounded-2xl px-3.5 py-2 text-sm
            {m.incoming ? 'rounded-bl-md bg-zinc-800 text-zinc-100' : 'rounded-br-md bg-emerald-700 text-white'}
            {m.status === 'failed' ? 'opacity-60 ring-1 ring-red-500' : ''}"
        >
          {#if m.format === "code"}
            <pre class="overflow-x-auto font-mono text-xs leading-relaxed whitespace-pre">{m.text}</pre>
          {:else}
            <p class="break-words whitespace-pre-wrap">{m.text}</p>
          {/if}
          <p class="mt-1 text-right text-[10px] {m.incoming ? 'text-zinc-500' : 'text-emerald-200/70'}">
            {time(m.ts)}{m.status === "sending" ? " · sending…" : ""}{m.status === "failed" ? " · not sent" : ""}
          </p>
          {#if m.error}<p class="text-[11px] text-red-300">{m.error}</p>{/if}
        </div>
      </div>
      {/if}
    {/each}
  </div>

  <form
    class="flex items-end gap-2 border-t border-zinc-800 p-3"
    onsubmit={(e) => {
      e.preventDefault();
      send();
    }}
  >
    <button
      type="button"
      class="rounded-lg px-2.5 py-2 text-base text-zinc-400 hover:bg-zinc-800"
      title="Send files (or drag them here)"
      aria-label="Send files"
      onclick={attach}>📎</button
    >
    <button
      type="button"
      class="rounded-lg px-2.5 py-2 font-mono text-xs {code ? 'bg-emerald-800 text-emerald-100' : 'text-zinc-400 hover:bg-zinc-800'}"
      title={code ? "Code mode on (Ctrl+Enter to send)" : "Code mode"}
      aria-pressed={code}
      onclick={() => (code = !code)}>&lt;/&gt;</button
    >
    <textarea
      bind:value={draft}
      onkeydown={onKey}
      rows={code ? 5 : 1}
      placeholder={code ? "Paste code… (Ctrl+Enter to send)" : `Message ${peer.name}`}
      class="max-h-48 min-h-10 flex-1 resize-none rounded-xl border border-zinc-700 bg-zinc-950 px-3 py-2 text-sm outline-none focus:border-emerald-600
        {code ? 'font-mono text-xs' : ''}"
    ></textarea>
    <button
      type="submit"
      class="rounded-xl bg-emerald-600 px-4 py-2 text-sm font-medium text-white hover:bg-emerald-500 disabled:opacity-40"
      disabled={!draft.trim() || tooLong}>Send</button
    >
  </form>
  {#if tooLong}
    <p class="px-4 pb-2 text-xs text-red-400">Too long for a chat message. Sending large text as a file is coming soon.</p>
  {/if}
</section>
