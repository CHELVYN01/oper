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

<div class="flex h-screen flex-col overflow-hidden bg-white">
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

  <!-- Home selalu pas satu layar: halaman tidak pernah scroll; hanya daftar perangkat yang bisa scroll. -->
  <main
    class="grid min-h-0 flex-1 grid-cols-[minmax(0,0.85fr)_minmax(0,1.15fr)] gap-6 px-6 py-[clamp(14px,3vh,48px)] md:gap-10 md:px-12 wide:grid-cols-[minmax(0,1fr)_minmax(0,656px)] wide:gap-12"
  >
    <section class="flex min-h-0 flex-col">
      <p class="label text-brand">[01] Peer-to-peer · chat &amp; files</p>
      <h1 class="mt-3 font-display text-[clamp(34px,min(6.4vw,9.5vh),96px)] leading-[0.95] font-light tracking-tight">
        Send anything,<br /><span class="text-brand">instantly.</span>
      </h1>
      <p
        class="mt-[clamp(12px,3.5vh,56px)] hidden max-w-[520px] text-[clamp(15px,2.4vh,19px)] leading-relaxed text-muted md:block [@media(max-height:540px)]:hidden"
      >
        Chats and files move straight between your devices — no server, no account, no shared folders.
      </p>
      <div class="mt-[clamp(14px,3.5vh,36px)] flex flex-wrap gap-3 md:gap-4">
        <button
          class="rounded-xl bg-brand px-8 py-[clamp(10px,1.8vh,16px)] font-medium whitespace-nowrap text-white transition hover:bg-brand-dark md:px-10"
          onclick={sendFile}>Send file ↗</button
        >
        <button
          class="rounded-xl border border-ink px-8 py-[clamp(10px,1.8vh,16px)] font-medium whitespace-nowrap transition hover:bg-ink hover:text-white md:px-10"
          onclick={startChat}>Start chat</button
        >
      </div>
      {#if notice}
        <p
          class="mt-4 max-w-[520px] rounded-2xl px-5 py-3 text-[15px] leading-relaxed {notice.error ? 'bg-brand text-white' : 'bg-brand-soft'}"
          role="status"
        >
          {notice.text}
        </p>
      {:else}
        <p class="label mt-[clamp(12px,2.5vh,32px)] text-muted">Drop files on this window anytime</p>
      {/if}
      <!-- Swoosh mengisi sisa ruang kolom kiri sampai tepi bawah; mengecil sendiri, tidak pernah menimpa teks. -->
      <div class="relative -mb-[clamp(14px,3vh,48px)] min-h-0 flex-1">
        <Swoosh class="pointer-events-none absolute bottom-0 -left-32 h-[min(100%,440px)] w-auto" />
      </div>
    </section>

    <section class="flex min-h-0 flex-col gap-[clamp(10px,2.2vh,20px)]">
      <div class="shrink-0 rounded-[24px] bg-brand px-6 py-[clamp(10px,2.2vh,28px)] text-white md:px-7">
        <p class="label">Nearby devices</p>
        <div class="flex items-end gap-6 md:gap-10">
          <span class="font-display text-[clamp(44px,min(9vw,10.5vh),128px)] leading-none font-light"
            >{String(online.length).padStart(2, "0")}</span
          >
          <div class="min-w-0 pb-[clamp(6px,1.6vh,24px)]">
            <p class="text-[clamp(18px,2.8vh,26px)]">{online.length > 0 ? "ready to receive" : "looking around…"}</p>
            {#if breakdown}<p class="label mt-1 text-white/90">{breakdown}</p>{/if}
          </div>
        </div>
      </div>

      {#if chat.pending.length > 0}
        <div class="flex shrink-0 items-center gap-4 rounded-[20px] bg-brand-soft px-6 py-3">
          <p class="flex-1 text-sm">
            <span class="font-medium">{chat.pending.length} file{chat.pending.length > 1 ? "s" : ""} ready.</span>
            {ready.length > 0 ? "Pick a paired device below to send." : "Pair a device below, then pick it to send."}
          </p>
          <button class="label text-brand hover:underline" onclick={() => (chat.pending = [])}>Clear</button>
        </div>
      {/if}

      <div class="-mx-1 min-h-0 flex-1 overflow-y-auto px-1">
        <div class="grid grid-cols-1 gap-4 min-[860px]:grid-cols-2">
        {#each online as peer (peer.id)}
          <button
            class="group flex h-[clamp(124px,18.5vh,208px)] min-w-0 flex-col rounded-[20px] bg-surface p-[clamp(14px,2.4vh,24px)] md:px-6 text-left transition hover:bg-[#eeece7]
              {chat.pending.length > 0 && peer.paired ? 'ring-2 ring-brand' : ''}"
            onclick={() => open(peer)}
          >
            <span class="label flex items-center justify-between text-muted">
              {osLabel(peer.os)}{peer.paired ? " · paired" : ""}
              <span class="size-2 rounded-full bg-ok"></span>
            </span>
            <span class="mt-1 truncate py-0.5 font-display text-[clamp(22px,min(3vw,4.2vh),44px)] leading-tight uppercase">{peer.name}</span>
            <span class="mt-auto flex items-center justify-between gap-3">
              <span class="label truncate text-muted">{peer.addrs[0] ?? "?"} · {peer.via}</span>
              <span class="grid size-[clamp(32px,5.5vh,44px)] shrink-0 place-items-center rounded-full bg-ink text-white transition group-hover:bg-brand">→</span>
            </span>
          </button>
        {/each}
        {#each offline as peer (peer.id)}
          <div class="relative flex h-[clamp(124px,18.5vh,208px)] min-w-0 flex-col rounded-[20px] border border-line p-[clamp(14px,2.4vh,24px)] md:px-6">
            <span class="label flex items-center justify-between text-muted">
              Offline{peer.paired ? " · paired" : ""}
              <span class="size-2 rounded-full bg-line"></span>
            </span>
            <span class="mt-1 truncate py-0.5 font-display text-[clamp(22px,min(3vw,4.2vh),44px)] leading-tight text-muted uppercase">{peer.name}</span>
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
          class="flex h-[clamp(124px,18.5vh,208px)] flex-col justify-center rounded-[20px] border border-dashed [@media(max-height:760px)]:hidden p-5 md:p-6
            {dragging ? 'border-brand bg-brand-soft' : 'border-muted/50'}"
        >
          <span class="grid size-10 place-items-center rounded-xl bg-brand-soft text-brand">↓</span>
          <p class="mt-[clamp(8px,2vh,20px)] text-[clamp(18px,2.6vh,22px)] font-medium">Drop files here</p>
          <p class="mt-1 text-muted">Pick a destination device next.</p>
        </div>
        </div>
      </div>

      <div class="shrink-0"><AddDevice variant="bar" /></div>

      <footer class="label flex shrink-0 flex-wrap justify-between gap-2 text-muted [@media(max-height:780px)]:hidden">
        <span>v{devices.me?.version ?? "…"} · Encrypted · Serverless</span>
        <span>Made on {devices.me ? osLabel(devices.me.os) : "…"}</span>
      </footer>
    </section>
  </main>
</div>
