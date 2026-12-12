<script lang="ts">
  import { onMount } from "svelte";
  import AddDevice from "#lib/components/AddDevice.svelte";
  import DeviceList from "#lib/components/DeviceList.svelte";
  import { devices } from "#lib/stores/devices.svelte.ts";
  import { osIcon } from "#lib/os.ts";

  onMount(() => {
    let unlisten: (() => void) | undefined;
    devices.init().then((u) => (unlisten = u));
    return () => unlisten?.();
  });

  // If the selected device disappears from the network, clear the selection.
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
      Devices · {devices.peers.length}
    </p>
    <DeviceList />
    <AddDevice />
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
          · {p.online ? "online" : "offline"}
        </p>
        <p class="text-sm text-zinc-400">
          {p.online ? "Chat & file transfer are coming next." : "Can't reach Oper on this device right now."}
        </p>
      </div>
    {:else}
      <div class="space-y-2 text-center">
        <div class="text-5xl">📡</div>
        <p class="text-lg font-semibold">{devices.me?.name ?? "…"}</p>
        <p class="text-sm text-zinc-500">{devices.me?.os} · v{devices.me?.version} · port {devices.me?.port}</p>
        <p class="text-sm text-zinc-400">Pick a device on the left to start sending.</p>
      </div>
    {/if}
  </main>
</div>
