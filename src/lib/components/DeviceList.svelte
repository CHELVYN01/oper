<script lang="ts">
  import { devices } from "$lib/stores/devices.svelte";
  import { osIcon } from "$lib/os";
</script>

{#if devices.peers.length === 0}
  <div class="flex flex-1 flex-col items-center justify-center gap-2 text-center text-sm text-zinc-500">
    <span class="relative flex size-3">
      <span class="absolute inline-flex size-full animate-ping rounded-full bg-emerald-400 opacity-60"></span>
      <span class="relative inline-flex size-3 rounded-full bg-emerald-500"></span>
    </span>
    Mencari perangkat di jaringan…
  </div>
{:else}
  <ul class="flex flex-1 flex-col gap-1 overflow-y-auto">
    {#each devices.peers as peer (peer.id)}
      <li>
        <button
          class="flex w-full items-center gap-3 rounded-lg px-3 py-2 text-left transition hover:bg-zinc-800
            {devices.selectedId === peer.id ? 'bg-zinc-800 ring-1 ring-zinc-700' : ''}"
          onclick={() => (devices.selectedId = peer.id)}
        >
          <span class="text-xl">{osIcon(peer.os)}</span>
          <span class="min-w-0 flex-1">
            <span class="block truncate text-sm font-medium">{peer.name}</span>
            <span class="block truncate text-xs text-zinc-500">{peer.addrs[0] ?? "?"}</span>
          </span>
          <span class="size-2 rounded-full bg-emerald-500" title="online"></span>
        </button>
      </li>
    {/each}
  </ul>
{/if}
