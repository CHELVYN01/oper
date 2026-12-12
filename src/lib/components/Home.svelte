<script lang="ts">
  import { getCurrentWebview } from "@tauri-apps/api/webview";
  import { open as openDialog } from "@tauri-apps/plugin-dialog";
  import AddDevice from "#lib/components/AddDevice.svelte";
  import Swoosh from "#lib/components/Swoosh.svelte";
  import { chat } from "#lib/stores/chat.svelte.ts";
  import { devices } from "#lib/stores/devices.svelte.ts";
  import { osLabel } from "#lib/os.ts";
  import type { Peer } from "#lib/types.ts";

  const online = $derived(devices.peers.filter((p) => p.online));
  const count = (via: Peer["via"]) => online.filter((p) => p.via === via).length;
  const breakdown = $derived(
    [
      [count("lan"), "via LAN"],
      [count("tailscale"), "via Tailscale"],
      [count("manual"), "manual"],
    ]
      .filter(([n]) => (n as number) > 0)
      .map(([n, l]) => `${n} ${l}`)
      .join(" · "),
  );
  /** Perangkat tepercaya pertama yang online — tujuan tombol "Send file" / "Start chat". */
  const firstReady = $derived(online.find((p) => p.paired && p.device_id) ?? null);
  let dragging = $state(false);
  let hint = $state<string | null>(null);

  function open(peer: Peer) {
    if (chat.pending.length > 0 && peer.paired && peer.online && peer.device_id) {
      chat.sendFiles(peer.device_id, chat.pending);
      chat.pending = [];
    }
    devices.selectedId = peer.id;
  }

  async function sendFile() {
    if (!firstReady?.device_id) {
      hint = "Pair a device first — open it from the list on the right.";
      return;
    }
    const picked = await openDialog({ multiple: true, directory: false, title: `Send to ${firstReady.name}` });
    if (!picked) return;
    chat.sendFiles(firstReady.device_id, Array.isArray(picked) ? picked : [picked]);
    devices.selectedId = firstReady.id;
  }

  function startChat() {
    if (firstReady) devices.selectedId = firstReady.id;
    else hint = "Pair a device first — open it from the list on the right.";
  }

  // Drop di Home → simpan dulu, lalu user memilih perangkat tujuan.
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
          chat.pending = p.paths;
        }
      })
      .then((u) => (alive ? (unlisten = u) : u()));
    return () => {
      alive = false;
      unlisten?.();
    };
  });
</script>

<div class="relative flex h-screen flex-col overflow-hidden bg-white">
  <header class="mx-12 flex items-center gap-6 border-b border-line py-7">
    <span class="font-display text-[32px] leading-none">OPER</span>
    <span class="flex-1"></span>
    <span class="label flex items-center gap-2 rounded-full border border-line px-4 py-2.5">
      <span class="size-1.5 rounded-full bg-ok"></span>
      Online{devices.ip ? ` · LAN ${devices.ip}` : ""}
    </span>
    <span class="label rounded-full bg-ink px-8 py-3 text-white">
      {devices.me ? `${devices.me.name} · ${osLabel(devices.me.os)}` : "…"}
    </span>
  </header>

  <Swoosh class="pointer-events-none absolute -bottom-36 -left-32 w-[600px] max-w-[42vw]" />

  <main class="relative grid min-h-0 flex-1 grid-cols-[minmax(0,1fr)_minmax(0,656px)] gap-12 overflow-y-auto px-12 py-14">
    <section>
      <p class="label text-brand">[01] Peer-to-peer · chat &amp; files</p>
      <h1 class="mt-4 font-display text-[clamp(56px,6.6vw,96px)] leading-[0.95] font-light tracking-tight">
        Send anything,<br /><span class="text-brand">instantly.</span>
      </h1>
      <p class="mt-14 max-w-[520px] text-[19px] leading-relaxed text-muted">
        Chats and files move straight between your devices — no server, no account, no shared folders.
      </p>
      <div class="mt-9 flex gap-4">
        <button class="rounded-xl bg-brand px-12 py-4 font-medium text-white transition hover:bg-brand-dark" onclick={sendFile}
          >Send file ↗</button
        >
        <button class="rounded-xl border border-ink px-10 py-4 font-medium transition hover:bg-ink hover:text-white" onclick={startChat}
          >Start chat</button
        >
      </div>
      <p class="label relative z-10 mt-8 text-muted">{hint ?? "Drop files on this window anytime"}</p>
    </section>

    <section class="space-y-6">
      <div class="rounded-[24px] bg-brand p-7 text-white">
        <p class="label">Nearby devices</p>
        <div class="flex items-end gap-10">
          <span class="font-display text-[128px] leading-none font-light">{String(online.length).padStart(2, "0")}</span>
          <div class="pb-6">
            <p class="text-[26px]">{online.length > 0 ? "ready to receive" : "looking around…"}</p>
            {#if breakdown}<p class="label mt-1 text-white/90">{breakdown}</p>{/if}
          </div>
        </div>
      </div>

      {#if chat.pending.length > 0}
        <div class="flex items-center gap-4 rounded-[20px] bg-brand-soft px-6 py-4">
          <p class="flex-1 text-sm">
            <span class="font-medium">{chat.pending.length} file{chat.pending.length > 1 ? "s" : ""} ready.</span>
            Pick a paired device below to send.
          </p>
          <button class="label text-brand hover:underline" onclick={() => (chat.pending = [])}>Clear</button>
        </div>
      {/if}

      <div class="grid grid-cols-2 gap-6">
        {#each online as peer (peer.id)}
          <button
            class="group flex h-52 flex-col rounded-[20px] bg-surface p-6 text-left transition hover:bg-[#eeece7]
              {chat.pending.length > 0 && peer.paired ? 'ring-2 ring-brand' : ''}"
            onclick={() => open(peer)}
          >
            <span class="label flex items-center justify-between text-muted">
              {osLabel(peer.os)}{peer.paired ? " · paired" : ""}
              <span class="size-2 rounded-full bg-ok"></span>
            </span>
            <span class="mt-5 truncate font-display text-[44px] leading-tight uppercase">{peer.name}</span>
            <span class="mt-auto flex items-center justify-between gap-3">
              <span class="label truncate text-muted">{peer.addrs[0] ?? "?"} · {peer.via}</span>
              <span class="grid size-11 shrink-0 place-items-center rounded-full bg-ink text-white transition group-hover:bg-brand">→</span>
            </span>
          </button>
        {/each}
        <div
          class="flex h-52 flex-col justify-center rounded-[20px] border border-dashed p-6
            {dragging ? 'border-brand bg-brand-soft' : 'border-muted/50'}"
        >
          <span class="grid size-11 place-items-center rounded-xl bg-brand-soft text-brand">↓</span>
          <p class="mt-5 text-[22px] font-medium">Drop files here</p>
          <p class="mt-1 text-muted">Pick a destination device next.</p>
        </div>
      </div>

      <AddDevice variant="bar" />

      <footer class="label flex justify-between pt-2 text-muted">
        <span>v{devices.me?.version ?? "…"} · Encrypted · Serverless</span>
        <span>Made on {devices.me ? osLabel(devices.me.os) : "…"}</span>
      </footer>
    </section>
  </main>
</div>
