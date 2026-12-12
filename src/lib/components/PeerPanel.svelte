<script lang="ts">
  import { pairing } from "#lib/stores/pairing.svelte.ts";
  import { osLabel } from "#lib/os.ts";
  import type { Peer } from "#lib/types.ts";

  /** Perangkat terpilih yang belum bisa diajak chat: belum dipairing atau offline. */
  let { peer }: { peer: Peer } = $props();
</script>

<section class="flex min-w-0 flex-1 flex-col bg-white">
  <header class="border-b border-line px-6 py-5 lg:px-16 lg:py-6">
    <h2 class="truncate font-display text-[30px] lg:text-[40px] leading-tight uppercase">{peer.name}</h2>
    <p class="label mt-1 flex items-center gap-2 text-muted">
      <span class="size-2 rounded-full {peer.online ? 'bg-ok' : 'bg-line'}"></span>
      {peer.online ? "Online" : "Offline"} · {osLabel(peer.os)} · {peer.addrs[0] ?? "?"} · {peer.via}
    </p>
  </header>
  <div class="grid flex-1 place-items-center overflow-y-auto px-6 py-8 lg:px-16">
    <div class="max-w-lg text-center">
      {#if peer.paired}
        <p class="label text-muted">Paired · offline</p>
        <p class="mt-4 font-display text-[clamp(30px,3.4vw,40px)] leading-tight font-light">{peer.name} is out of reach.</p>
        <p class="mt-3 text-muted">Open Oper on it, or check that both devices are on the same network or tailnet.</p>
      {:else if peer.online}
        <p class="label text-brand">Not paired yet</p>
        <p class="mt-4 font-display text-[clamp(30px,3.4vw,40px)] leading-tight font-light">Pair once, then send anything.</p>
        <p class="mt-3 text-muted">Both screens will show the same 6-digit code. Confirm it on both devices.</p>
        <button
          class="mt-8 rounded-full bg-brand px-12 py-4 font-medium text-white hover:bg-brand-dark disabled:opacity-50"
          disabled={pairing.connecting !== null}
          onclick={() => pairing.start(peer.id, peer.name)}
        >
          {pairing.connecting ? "Connecting…" : `Pair with ${peer.name}`}
        </button>
      {:else}
        <p class="label text-muted">Offline</p>
        <p class="mt-4 font-display text-[clamp(30px,3.4vw,40px)] leading-tight font-light">Can't reach Oper there.</p>
        <p class="mt-3 text-muted">We'll keep checking every few seconds.</p>
      {/if}
      {#if pairing.result}
        <p class="label mt-6 {pairing.result.ok ? 'text-ok' : 'text-brand'}">{pairing.result.text}</p>
      {/if}
    </div>
  </div>
</section>
