<script lang="ts">
  import { devices } from "#lib/stores/devices.svelte.ts";
  import { osIcon } from "#lib/os.ts";
  import { chat } from "#lib/stores/chat.svelte.ts";
</script>

{#if devices.peers.length === 0}
  <div class="flex flex-1 flex-col items-center justify-center gap-2 text-center text-sm text-zinc-500">
    <span class="relative flex size-3">
      <span class="absolute inline-flex size-full animate-ping rounded-full bg-emerald-400 opacity-60"></span>
      <span class="relative inline-flex size-3 rounded-full bg-emerald-500"></span>
    </span>
    Looking for devices on your network…
  </div>
{:else}
  <ul class="flex flex-1 flex-col gap-1 overflow-y-auto">
    {#each devices.peers as peer (peer.id)}
      <li class="group relative">
        <button
          class="flex w-full items-center gap-3 rounded-lg px-3 py-2 text-left transition hover:bg-zinc-800
            {devices.selectedId === peer.id ? 'bg-zinc-800 ring-1 ring-zinc-700' : ''}
            {peer.online ? '' : 'opacity-60'}"
          onclick={() => (devices.selectedId = peer.id)}
        >
          <span class="text-xl">{osIcon(peer.os)}</span>
          <span class="min-w-0 flex-1">
            <span class="block truncate text-sm font-medium">{peer.name}</span>
            <span class="block truncate text-xs text-zinc-500">
              {peer.paired ? "🔒 paired · " : ""}{peer.addrs[0] ?? "?"}{peer.via !== "lan" ? ` · ${peer.via}` : ""}
            </span>
          </span>
          {#if peer.device_id && chat.unread[peer.device_id]}
            <span class="rounded-full bg-emerald-600 px-1.5 text-[10px] font-semibold text-white"
              >{chat.unread[peer.device_id]}</span
            >
          {/if}
          <span
            class="size-2 rounded-full {peer.online ? 'bg-emerald-500' : 'bg-zinc-600'}"
            title={peer.online ? "online" : "offline"}
          ></span>
        </button>
        {#if peer.via !== "lan"}
          <button
            class="absolute right-8 top-1/2 hidden -translate-y-1/2 rounded px-1.5 text-zinc-500 hover:bg-zinc-700 hover:text-zinc-200 group-hover:block"
            title="Remove device"
            aria-label="Remove {peer.name}"
            onclick={() => devices.remove(peer.id)}>×</button
          >
        {/if}
      </li>
    {/each}
  </ul>
{/if}
