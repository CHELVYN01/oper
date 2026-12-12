<script lang="ts">
  import { revealItemInDir } from "@tauri-apps/plugin-opener";
  import { chat } from "#lib/stores/chat.svelte.ts";
  import { formatBytes } from "#lib/format.ts";
  import type { Transfer } from "#lib/types.ts";

  let { t, peerName }: { t: Transfer; peerName: string } = $props();

  const pct = $derived(t.total > 0 ? Math.min(100, Math.floor((t.done / t.total) * 100)) : 100);
  const title = $derived(
    t.files.length === 1 ? t.files[0].name : `${t.files.length} files`,
  );
  const status = $derived.by(() => {
    switch (t.status) {
      case "offered":
        return `${peerName} wants to send you this`;
      case "waiting":
        return `Waiting for ${peerName} to accept…`;
      case "running":
        return `${formatBytes(t.done)} of ${formatBytes(t.total)} · ${pct}%`;
      case "done":
        return t.incoming ? "Saved to Downloads · verified" : "Delivered · verified";
      case "failed":
        return t.reason ?? "Failed";
    }
  });
</script>

<div class="w-80 max-w-full space-y-2 rounded-2xl border border-zinc-700 bg-zinc-900 p-3 text-sm">
  <div class="flex items-start gap-3">
    <span class="text-2xl">{t.files.length === 1 ? "📄" : "🗂️"}</span>
    <div class="min-w-0 flex-1">
      <p class="truncate font-medium" title={title}>{title}</p>
      <p class="text-xs text-zinc-500">{formatBytes(t.total)}</p>
    </div>
  </div>

  {#if t.files.length > 1}
    <ul class="max-h-28 space-y-0.5 overflow-y-auto text-xs text-zinc-400">
      {#each t.files as f, i (i)}
        <li class="flex justify-between gap-2">
          <span class="truncate" title={f.name}>{f.name}</span>
          <span class="shrink-0 text-zinc-500">{formatBytes(f.size)}</span>
        </li>
      {/each}
    </ul>
  {/if}

  {#if t.status === "running" || t.status === "done"}
    <div class="h-1.5 overflow-hidden rounded-full bg-zinc-800">
      <div class="h-full rounded-full {t.status === 'done' ? 'bg-emerald-500' : 'bg-emerald-600'}" style="width: {pct}%"></div>
    </div>
  {/if}

  <p class="text-xs {t.status === 'failed' ? 'text-red-400' : t.status === 'done' ? 'text-emerald-400' : 'text-zinc-400'}">
    {status}
  </p>

  {#if t.status === "offered"}
    <div class="flex gap-2">
      <button class="flex-1 rounded-lg border border-zinc-700 px-3 py-1.5 hover:bg-zinc-800" onclick={() => chat.respondOffer(t.id, false)}
        >Decline</button
      >
      <button
        class="flex-1 rounded-lg bg-emerald-600 px-3 py-1.5 font-medium text-white hover:bg-emerald-500"
        onclick={() => chat.respondOffer(t.id, true)}>Accept</button
      >
    </div>
  {:else if t.status === "waiting" || t.status === "running"}
    <button class="text-xs text-zinc-500 underline hover:text-zinc-300" onclick={() => chat.cancelTransfer(t.id)}>Cancel</button>
  {:else if t.status === "done" && t.incoming && t.saved.length > 0}
    <button class="text-xs text-zinc-400 underline hover:text-zinc-200" onclick={() => revealItemInDir(t.saved)}
      >Show in folder</button
    >
  {/if}
</div>
