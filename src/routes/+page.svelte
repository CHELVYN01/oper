<script lang="ts">
  import { onMount } from "svelte";
  import AddDevice from "#lib/components/AddDevice.svelte";
  import DeviceList from "#lib/components/DeviceList.svelte";
  import ChatView from "#lib/components/ChatView.svelte";
  import PairDialog from "#lib/components/PairDialog.svelte";
  import { chat } from "#lib/stores/chat.svelte.ts";
  import { devices } from "#lib/stores/devices.svelte.ts";
  import { pairing } from "#lib/stores/pairing.svelte.ts";
  import { osIcon } from "#lib/os.ts";

  onMount(() => {
    const unlisten: (() => void)[] = [];
    devices.init().then((u) => unlisten.push(u));
    pairing.init().then((u) => unlisten.push(u));
    chat.init().then((u) => unlisten.push(u));
    return () => unlisten.forEach((u) => u());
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

  <main class="grid min-w-0 flex-1 place-items-center">
    {#if devices.selected?.paired && devices.selected.device_id}
      {#key devices.selected.device_id}
        <ChatView peer={devices.selected} />
      {/key}
    {:else if devices.selected}
      {@const p = devices.selected}
      <div class="space-y-2 text-center">
        <div class="text-5xl">{osIcon(p.os)}</div>
        <p class="text-lg font-semibold">{p.name}</p>
        <p class="text-sm text-zinc-500">
          {p.addrs.join(", ")} · port {p.port} ·
          <span class="rounded bg-emerald-900/50 px-1.5 py-0.5 text-xs text-emerald-300 uppercase">{p.via}</span>
          · {p.online ? "online" : "offline"}
        </p>
        {#if p.paired}
          <p class="text-sm text-emerald-400">🔒 Paired. Connections are encrypted and verified.</p>
          <p class="text-sm text-zinc-400">Chat & file transfer are coming next.</p>
          {#if p.device_id}
            <button class="text-xs text-zinc-500 underline hover:text-zinc-300" onclick={() => pairing.forget(p.device_id!)}
              >Forget this device</button
            >
          {/if}
        {:else if p.online}
          <p class="text-sm text-zinc-400">Pair once to send securely. Both screens will show the same 6-digit code.</p>
          <button
            class="rounded-lg bg-emerald-600 px-5 py-2 text-sm font-medium text-white hover:bg-emerald-500 disabled:opacity-50"
            disabled={pairing.connecting !== null}
            onclick={() => pairing.start(p.id, p.name)}
          >
            {pairing.connecting ? "Connecting…" : "Pair"}
          </button>
        {:else}
          <p class="text-sm text-zinc-400">Can't reach Oper on this device right now.</p>
        {/if}
        {#if pairing.result}
          <p class="text-sm {pairing.result.ok ? 'text-emerald-400' : 'text-red-400'}">{pairing.result.text}</p>
        {/if}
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

<PairDialog />
