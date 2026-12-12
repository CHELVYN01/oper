<script lang="ts">
  import { onMount } from "svelte";
  import DeviceList from "$lib/components/DeviceList.svelte";
  import { devices } from "$lib/stores/devices.svelte";
  import { osIcon } from "$lib/os";

  onMount(() => {
    let unlisten: (() => void) | undefined;
    devices.init().then((u) => (unlisten = u));
    return () => unlisten?.();
  });

  // Bila perangkat terpilih hilang dari jaringan, kosongkan pilihan.
  $effect(() => {
    if (devices.selectedId && !devices.selected) devices.selectedId = null;
  });
</script>

<div class="flex h-screen">
  <aside class="flex w-72 flex-col gap-3 border-r border-zinc-800 bg-zinc-900 p-4">
    <div>
      <h1 class="text-xl font-bold tracking-tight">Oper</h1>
      <p class="truncate text-xs text-zinc-500">
        {devices.me ? `${osIcon(devices.me.os)} ${devices.me.name}` : "…"}
      </p>
    </div>
    <p class="text-xs uppercase tracking-wide text-zinc-500">
      Perangkat · {devices.peers.length}
    </p>
    <DeviceList />
    <button class="rounded-lg border border-zinc-700 py-2 text-sm hover:bg-zinc-800">
      + Tambah (IP / Tailnet)
    </button>
  </aside>

  <main class="grid flex-1 place-items-center">
    {#if devices.selected}
      {@const p = devices.selected}
      <div class="space-y-2 text-center">
        <div class="text-5xl">{osIcon(p.os)}</div>
        <p class="text-lg font-semibold">{p.name}</p>
        <p class="text-sm text-zinc-500">
          {p.addrs.join(", ")} · port {p.port} ·
          <span class="rounded bg-emerald-900/50 px-1.5 py-0.5 text-xs text-emerald-300 uppercase">{p.via}</span>
        </p>
        <p class="text-sm text-zinc-400">Chat & kirim file menyusul di tugas berikutnya.</p>
      </div>
    {:else}
      <div class="space-y-2 text-center">
        <div class="text-5xl">📡</div>
        <p class="text-lg font-semibold">{devices.me?.name ?? "…"}</p>
        <p class="text-sm text-zinc-500">{devices.me?.os} · v{devices.me?.version} · port {devices.me?.port}</p>
        <p class="text-sm text-zinc-400">Pilih perangkat di kiri untuk mulai kirim.</p>
      </div>
    {/if}
  </main>
</div>
