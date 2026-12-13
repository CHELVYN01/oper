<script lang="ts">
  import { pairing } from "#lib/stores/pairing.svelte.ts";
</script>

{#if pairing.prompt}
  {@const p = pairing.prompt}
  <div class="fixed inset-0 z-50 grid place-items-center bg-black/50 p-6">
    <div class="w-full max-w-md rounded-[24px] bg-paper p-8 text-center shadow-2xl" role="dialog" aria-modal="true" aria-labelledby="pair-title">
      <p class="label text-brand">{p.incoming ? "Pairing request" : "Pairing"}</p>
      <h2 id="pair-title" class="mt-3 font-display text-[32px] leading-tight uppercase">{p.name}</h2>
      <p class="mt-6 font-display text-[clamp(48px,8vw,64px)] leading-none tracking-[0.12em]">
        {p.code.slice(0, 3)}<span class="text-brand">·</span>{p.code.slice(3)}
      </p>
      <p class="mt-6 text-muted">
        Check that <span class="text-ink">{p.name}</span> shows the same code. If it doesn't, cancel — someone may be in the middle.
      </p>
      {#if pairing.confirmed}
        <p class="label mt-6 text-ok">Waiting for the other device…</p>
        <button class="label mt-4 text-muted hover:text-ink" onclick={() => pairing.respond(false)}>Cancel</button>
      {:else}
        <div class="mt-8 flex gap-3">
          <button class="flex-1 rounded-full border border-ink py-3 font-medium hover:bg-surface" onclick={() => pairing.respond(false)}
            >Cancel</button
          >
          <button class="flex-1 rounded-full bg-brand py-3 font-medium text-white hover:bg-brand-dark" onclick={() => pairing.respond(true)}
            >Codes match</button
          >
        </div>
      {/if}
    </div>
  </div>
{/if}
