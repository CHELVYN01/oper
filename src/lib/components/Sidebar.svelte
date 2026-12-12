<script lang="ts">
  import AddDevice from "#lib/components/AddDevice.svelte";
  import { chat } from "#lib/stores/chat.svelte.ts";
  import { devices } from "#lib/stores/devices.svelte.ts";
  import { osLabel } from "#lib/os.ts";
  import logo from "#lib/oper-icon.svg";

  const online = $derived(devices.peers.filter((p) => p.online));
  const offline = $derived(devices.peers.filter((p) => !p.online));
</script>

<aside class="flex w-60 shrink-0 flex-col border-r border-line bg-surface px-4 pt-6 pb-5 lg:w-[320px] lg:px-6 lg:pt-7 lg:pb-6">
  <button class="flex items-center gap-3 text-left" onclick={() => (devices.selectedId = null)} title="Home">
    <img src={logo} alt="" class="size-8 lg:size-9" />
    <span class="font-display text-[28px] leading-none lg:text-[32px]">OPER</span>
  </button>
  <p class="label mt-3 truncate text-muted">
    {devices.me ? `${devices.me.name} · ${osLabel(devices.me.os)}` : "…"}
  </p>

  <p class="label mt-8 mb-3 lg:mt-10 text-muted">Devices — {String(online.length).padStart(2, "0")}</p>
  <div class="-mx-1 flex-1 space-y-2 overflow-y-auto px-1">
    {#if online.length === 0}
      <p class="py-2 text-sm text-muted">Looking for devices on your network…</p>
    {/if}
    {#each online as peer (peer.id)}
      {@const active = devices.selectedId === peer.id}
      {@const unread = peer.device_id ? (chat.unread[peer.device_id] ?? 0) : 0}
      <button
        class="flex w-full items-center gap-3 rounded-[14px] px-4 py-3 text-left transition lg:px-5 lg:py-3.5
          {active ? 'bg-brand text-white' : 'border border-line bg-white hover:border-ink'}"
        onclick={() => (devices.selectedId = peer.id)}
      >
        <span class="min-w-0 flex-1">
          <span class="block truncate font-display text-[19px] leading-tight uppercase lg:text-[21px]">{peer.name}</span>
          <span class="label mt-1 block truncate {active ? 'text-white/85' : 'text-muted'}">
            {osLabel(peer.os)} · {peer.via}{peer.paired ? " · paired" : ""}
          </span>
        </span>
        {#if unread > 0}
          <span class="label rounded-full px-2 py-0.5 {active ? 'bg-white text-brand' : 'bg-brand text-white'}">{unread}</span>
        {/if}
        <span class="size-2 shrink-0 rounded-full {active ? 'bg-white' : 'bg-ok'}"></span>
      </button>
    {/each}

    {#if offline.length > 0}
      <div class="my-5 border-t border-line"></div>
      <p class="label mb-3 text-muted">Offline</p>
      {#each offline as peer (peer.id)}
        <div class="group relative">
          <button
            class="flex w-full items-center gap-3 rounded-[14px] border border-line px-5 py-3.5 text-left
              {devices.selectedId === peer.id ? 'bg-white' : 'hover:bg-white'}"
            onclick={() => (devices.selectedId = peer.id)}
          >
            <span class="min-w-0 flex-1 truncate font-display text-[21px] text-muted uppercase">{peer.name}</span>
            <span class="size-2 shrink-0 rounded-full bg-line"></span>
          </button>
          {#if peer.via !== "lan"}
            <button
              class="label absolute top-1/2 right-10 hidden -translate-y-1/2 rounded-full bg-surface px-2 py-1 text-muted group-hover:block hover:text-brand"
              aria-label="Remove {peer.name}"
              onclick={() => devices.remove(peer.id)}>Remove</button
            >
          {/if}
        </div>
      {/each}
    {/if}
  </div>

  <div class="mt-4 space-y-4">
    <AddDevice />
    <p class="label flex items-center gap-2 text-muted">
      <span class="size-1.5 rounded-full bg-ok"></span> Online{devices.ip ? ` · ${devices.ip}` : ""}
    </p>
  </div>
</aside>
