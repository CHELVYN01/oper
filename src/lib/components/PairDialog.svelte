<script lang="ts">
  import { pairing } from "#lib/stores/pairing.svelte.ts";
</script>

{#if pairing.prompt}
  {@const p = pairing.prompt}
  <div class="fixed inset-0 z-50 grid place-items-center bg-black/60 p-6">
    <div
      class="w-full max-w-sm space-y-5 rounded-2xl border border-zinc-700 bg-zinc-900 p-6 text-center shadow-2xl"
      role="dialog"
      aria-modal="true"
      aria-labelledby="pair-title"
    >
      <div class="space-y-1">
        <p class="text-xs tracking-widest text-zinc-500 uppercase">
          {p.incoming ? "Pairing request" : "Pairing"}
        </p>
        <h2 id="pair-title" class="text-lg font-semibold">{p.name}</h2>
      </div>
      <p class="font-mono text-4xl font-bold tracking-[0.3em] text-zinc-50">
        {p.code.slice(0, 3)}&thinsp;{p.code.slice(3)}
      </p>
      <p class="text-sm text-zinc-400">
        Check that <span class="text-zinc-200">{p.name}</span> shows the same code.
        If it doesn't, cancel: someone may be in the middle.
      </p>
      {#if pairing.confirmed}
        <p class="text-sm text-emerald-400">Waiting for the other device…</p>
        <button class="w-full rounded-lg px-4 py-2 text-sm text-zinc-400 hover:bg-zinc-800" onclick={() => pairing.respond(false)}
          >Cancel</button
        >
      {:else}
        <div class="flex gap-2">
          <button
            class="flex-1 rounded-lg border border-zinc-700 px-4 py-2 text-sm hover:bg-zinc-800"
            onclick={() => pairing.respond(false)}>Cancel</button
          >
          <button
            class="flex-1 rounded-lg bg-emerald-600 px-4 py-2 text-sm font-medium text-white hover:bg-emerald-500"
            onclick={() => pairing.respond(true)}>Codes match</button
          >
        </div>
      {/if}
    </div>
  </div>
{/if}
