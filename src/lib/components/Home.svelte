<script lang="ts">
  import { getCurrentWebview } from "@tauri-apps/api/webview";
  import { open as openDialog } from "@tauri-apps/plugin-dialog";
  import AddDevice from "#lib/components/AddDevice.svelte";
  import Swoosh from "#lib/components/Swoosh.svelte";
  import logo from "#lib/oper-icon.svg";
  import { chat } from "#lib/stores/chat.svelte.ts";
  import { devices } from "#lib/stores/devices.svelte.ts";
  import { osLabel } from "#lib/os.ts";
  import type { Peer } from "#lib/types.ts";

  const online = $derived(devices.peers.filter((p) => p.online));
  /** Perangkat tersimpan yang sedang tidak terjangkau — tetap ditampilkan agar tidak "hilang". */
  const offline = $derived(devices.peers.filter((p) => !p.online));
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
  /** Perangkat tepercaya yang online — tujuan langsung tombol "Send file" / "Start chat". */
  const ready = $derived(online.filter((p) => p.paired && p.device_id));
  let dragging = $state(false);
  /** Pesan yang terlihat jelas di bawah tombol (bukan label kecil). */
  let notice = $state<{ text: string; error?: boolean } | null>(null);

  /** Tidak ada perangkat sama sekali → arahkan ke "Add a remote device". */
  function noDevices() {
    notice = {
      text:
        offline.length > 0
          ? "Your saved devices are offline. Open Oper on them (or start fake_peer), or add another one below."
          : "No devices found yet. Open Oper on another device on the same network, or add one by IP / tailnet name below.",
    };
    const input = document.getElementById("add-remote");
    input?.scrollIntoView({ block: "center" });
    input?.focus();
  }

  // File yang tertunda dikirim oleh ChatView begitu chat perangkat itu terbuka (juga setelah pairing).
  function open(peer: Peer) {
    devices.selectedId = peer.id;
  }

  // Send file: selalu buka pemilih file dulu. Satu tujuan siap → langsung kirim;
  // selain itu file disimpan dan user memilih perangkat dari daftar.
  async function sendFile() {
    notice = null;
    let picked: string | string[] | null;
    try {
      picked = await openDialog({ multiple: true, directory: false, title: "Choose files to send" });
    } catch (err) {
      notice = { text: `Couldn't open the file picker: ${err}`, error: true };
      return;
    }
    if (!picked) return;
    const paths = Array.isArray(picked) ? picked : [picked];
    if (ready.length === 1) {
      chat.sendFiles(ready[0].device_id!, paths);
      devices.selectedId = ready[0].id;
      return;
    }
    chat.pending = paths;
    if (online.length === 0) noDevices();
    else if (ready.length === 0)
      notice = { text: "Files are ready. Open a device below and pair it first — it takes one 6-digit code." };
  }

  // Start chat: perangkat paired pertama → chat; belum ada yang paired → layar pairing perangkat pertama.
  function startChat() {
    notice = null;
    if (ready.length > 0) devices.selectedId = ready[0].id;
    else if (online.length > 0) devices.selectedId = online[0].id;
    else noDevices();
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

<div class="h-screen overflow-x-hidden overflow-y-auto bg-white">
  <header class="mx-6 flex items-center gap-3 border-b border-line py-5 md:mx-12 md:gap-6 md:py-7">
    <span class="flex items-center gap-3">
      <img src={logo} alt="" class="size-9 md:size-10" />
      <span class="font-display text-[28px] leading-none md:text-[32px]">OPER</span>
    </span>
    <span class="flex-1"></span>
    <span class="label flex items-center gap-2 rounded-full border border-line px-4 py-2.5 whitespace-nowrap">
      <span class="size-1.5 rounded-full bg-ok"></span>
      Online<span class="hidden sm:inline">{devices.ip ? ` · LAN ${devices.ip}${devices.me ? `:${devices.me.port}` : ""}` : ""}</span>
    </span>
    <span class="label hidden rounded-full bg-ink px-6 py-3 whitespace-nowrap text-white sm:inline md:px-8">
      {devices.me ? `${devices.me.name} · ${osLabel(devices.me.os)}` : "…"}
    </span>
  </header>

  <main class="grid gap-10 px-6 py-8 md:px-12 md:py-12 wide:grid-cols-[minmax(0,1fr)_minmax(0,656px)] wide:gap-12 wide:py-14">
    <section class="flex flex-col">
      <p class="label text-brand">[01] Peer-to-peer · chat &amp; files</p>
      <h1 class="mt-4 font-display text-[clamp(44px,6.6vw,96px)] leading-[0.95] font-light tracking-tight">
        Send anything,<br /><span class="text-brand">instantly.</span>
      </h1>
      <p class="mt-6 max-w-[520px] text-[17px] leading-relaxed text-muted md:text-[19px] wide:mt-14">
        Chats and files move straight between your devices — no server, no account, no shared folders.
      </p>
      <div class="mt-8 flex flex-wrap gap-4 wide:mt-9">
        <button class="rounded-xl bg-brand px-10 py-4 whitespace-nowrap font-medium text-white transition hover:bg-brand-dark" onclick={sendFile}
          >Send file ↗</button
        >
        <button class="rounded-xl border border-ink px-10 py-4 whitespace-nowrap font-medium transition hover:bg-ink hover:text-white" onclick={startChat}
          >Start chat</button
        >
      </div>
      {#if notice}
        <p
          class="mt-6 max-w-[520px] rounded-2xl px-5 py-4 text-[15px] leading-relaxed {notice.error ? 'bg-brand text-white' : 'bg-brand-soft'}"
          role="status"
        >
          {notice.text}
        </p>
      {:else}
        <p class="label mt-6 text-muted wide:mt-8">Drop files on this window anytime</p>
      {/if}
      <!-- Swoosh mengalir di bawah teks (tidak pernah menimpa), keluar dari tepi kiri. Hanya di layout lebar. -->
      <Swoosh class="pointer-events-none mt-auto hidden w-[min(560px,115%)] shrink-0 -translate-x-32 pt-12 wide:block" />
    </section>

    <section class="space-y-6">
      <div class="rounded-[24px] bg-brand p-6 text-white md:p-7">
        <p class="label">Nearby devices</p>
        <div class="flex items-end gap-6 md:gap-10">
          <span class="font-display text-[clamp(80px,10vw,128px)] leading-none font-light">{String(online.length).padStart(2, "0")}</span>
          <div class="min-w-0 pb-4 md:pb-6">
            <p class="text-[22px] md:text-[26px]">{online.length > 0 ? "ready to receive" : "looking around…"}</p>
            {#if breakdown}<p class="label mt-1 text-white/90">{breakdown}</p>{/if}
          </div>
        </div>
      </div>

      {#if chat.pending.length > 0}
        <div class="flex items-center gap-4 rounded-[20px] bg-brand-soft px-6 py-4">
          <p class="flex-1 text-sm">
            <span class="font-medium">{chat.pending.length} file{chat.pending.length > 1 ? "s" : ""} ready.</span>
            {ready.length > 0 ? "Pick a paired device below to send." : "Pair a device below, then pick it to send."}
          </p>
          <button class="label text-brand hover:underline" onclick={() => (chat.pending = [])}>Clear</button>
        </div>
      {/if}

      <div class="grid grid-cols-1 gap-4 sm:grid-cols-2 md:gap-6">
        {#each online as peer (peer.id)}
          <button
            class="group flex h-48 min-w-0 flex-col rounded-[20px] bg-surface p-6 md:h-52 text-left transition hover:bg-[#eeece7]
              {chat.pending.length > 0 && peer.paired ? 'ring-2 ring-brand' : ''}"
            onclick={() => open(peer)}
          >
            <span class="label flex items-center justify-between text-muted">
              {osLabel(peer.os)}{peer.paired ? " · paired" : ""}
              <span class="size-2 rounded-full bg-ok"></span>
            </span>
            <span class="mt-4 truncate font-display text-[clamp(32px,3.4vw,44px)] leading-tight uppercase">{peer.name}</span>
            <span class="mt-auto flex items-center justify-between gap-3">
              <span class="label truncate text-muted">{peer.addrs[0] ?? "?"} · {peer.via}</span>
              <span class="grid size-11 shrink-0 place-items-center rounded-full bg-ink text-white transition group-hover:bg-brand">→</span>
            </span>
          </button>
        {/each}
        {#each offline as peer (peer.id)}
          <div class="relative flex h-48 min-w-0 flex-col rounded-[20px] border border-line p-6 md:h-52">
            <span class="label flex items-center justify-between text-muted">
              Offline{peer.paired ? " · paired" : ""}
              <span class="size-2 rounded-full bg-line"></span>
            </span>
            <span class="mt-4 truncate font-display text-[clamp(32px,3.4vw,44px)] leading-tight text-muted uppercase">{peer.name}</span>
            <span class="mt-auto flex items-center justify-between gap-3">
              <span class="label truncate text-muted">{peer.addrs[0] ?? peer.id.replace(/^manual:/, "")} · {peer.via}</span>
              {#if peer.via !== "lan"}
                <button
                  class="label shrink-0 rounded-full border border-line px-3 py-1.5 text-muted hover:border-brand hover:text-brand"
                  aria-label="Remove {peer.name}"
                  onclick={() => devices.remove(peer.id)}>Remove</button
                >
              {/if}
            </span>
          </div>
        {/each}
        <div
          class="flex h-48 flex-col justify-center rounded-[20px] border border-dashed p-6 md:h-52
            {dragging ? 'border-brand bg-brand-soft' : 'border-muted/50'}"
        >
          <span class="grid size-11 place-items-center rounded-xl bg-brand-soft text-brand">↓</span>
          <p class="mt-5 text-[22px] font-medium">Drop files here</p>
          <p class="mt-1 text-muted">Pick a destination device next.</p>
        </div>
      </div>

      <AddDevice variant="bar" />

      <footer class="label flex flex-wrap justify-between gap-2 pt-2 text-muted">
        <span>v{devices.me?.version ?? "…"} · Encrypted · Serverless</span>
        <span>Made on {devices.me ? osLabel(devices.me.os) : "…"}</span>
      </footer>
    </section>
  </main>
</div>
