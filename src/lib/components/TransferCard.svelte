<script lang="ts">
  import { revealItemInDir } from "@tauri-apps/plugin-opener";
  import { chat } from "#lib/stores/chat.svelte.ts";
  import { fileTag, formatBytes, formatEta } from "#lib/format.ts";
  import type { Transfer } from "#lib/types.ts";
  import Gallery from "#lib/components/Gallery.svelte";
  import { mediaCount } from "#lib/media.ts";

  let { t, peerName }: { t: Transfer; peerName: string } = $props();

  const pct = $derived(t.total > 0 ? Math.min(100, Math.floor((t.done / t.total) * 100)) : 100);
  const folder = $derived(t.kind === "folder" && t.files.length > 0);
  const root = $derived(folder ? t.files[0].name.split("/")[0] : "");
  const single = $derived(!folder && t.files.length === 1);
  const pasted = $derived(t.kind === "clipboard" && single);
  const media = $derived(t.kind === "media" && t.files.length > 0);
  const counted = $derived(media ? mediaCount(t.files.map((f) => f.name)) : "");
  const count = $derived(`${t.files.length} file${t.files.length === 1 ? "" : "s"}`);
  const title = $derived(folder ? root : single ? t.files[0].name : count);
  const tag = $derived(folder ? "DIR" : single ? fileTag(t.files[0].name) : `×${t.files.length}`);
  /** Inside a folder offer, list paths without the folder's own name. */
  const shown = (name: string) => (folder ? name.slice(root.length + 1) : name);
  const pausedHere = $derived(t.paused.includes("me"));
  const live = $derived(t.status === "waiting" || t.status === "running");
  const hold = $derived.by(() => {
    if (t.paused.includes("network")) return "Connection lost · reconnecting…";
    if (pausedHere) return "Paused";
    if (t.paused.includes("peer")) return `Paused by ${peerName}`;
    return null;
  });
  const status = $derived.by(() => {
    if (live && hold) return t.status === "running" ? `${hold} · ${pct}%` : hold;
    switch (t.status) {
      case "offered":
        return "Incoming · awaiting approval";
      case "waiting":
        return `Waiting for ${peerName} to accept`;
      case "running": {
        const base = `${pct}% · ${formatBytes(t.done)} of ${formatBytes(t.total)}`;
        if (t.speed < 1) return base;
        return `${base} · ${formatBytes(t.speed)}/s · ${formatEta((t.total - t.done) / t.speed)} left`;
      }
      case "done":
        if (folder) return t.incoming ? "Saved to Downloads · structure kept ✓" : "Sent · structure kept ✓";
        return t.incoming ? "Saved to Downloads · verified ✓" : "Sent · verified ✓";
      case "failed":
        return t.reason ?? "Failed";
    }
  });
</script>

{#if t.status === "offered"}
  <div class="w-[480px] max-w-[95%] rounded-[18px] border border-ink bg-paper p-6">
    <p class="label text-brand">{status}</p>
    <p class="mt-3 text-[20px] font-semibold">
      {peerName} wants to send {folder
        ? "a folder"
        : pasted
          ? "something from the clipboard"
          : media
            ? counted
            : single
              ? "a file"
              : `${t.files.length} items`}
    </p>
    {#if folder}
      <p class="mt-2 flex items-center gap-3">
        <span class="label grid size-10 shrink-0 place-items-center rounded-lg bg-brand-soft text-brand">Dir</span>
        <span class="min-w-0"
          ><span class="block truncate font-medium" title={root}>{root}</span><span class="label text-muted"
            >{count} · structure kept</span
          ></span
        >
      </p>
    {/if}
    <ul class="mt-3 max-h-32 space-y-1 overflow-y-auto">
      {#each t.files.slice(0, 50) as f, i (i)}
        <li class="label flex justify-between gap-3 text-muted">
          <span class="truncate" title={f.name}>{shown(f.name)}</span><span class="shrink-0">{formatBytes(f.size)}</span>
        </li>
      {/each}
      {#if t.files.length > 50}<li class="label text-muted">+{t.files.length - 50} more</li>{/if}
    </ul>
    <p class="label mt-2 text-ink">Total {formatBytes(t.total)}</p>
    <div class="mt-5 flex gap-3">
      <button class="rounded-full border border-ink px-7 py-2.5 font-medium hover:bg-surface" onclick={() => chat.respondOffer(t.id, false)}
        >Decline</button
      >
      <button class="rounded-full bg-brand px-8 py-2.5 font-medium text-white hover:bg-brand-dark" onclick={() => chat.respondOffer(t.id, true)}
        >Accept</button
      >
    </div>
  </div>
{:else if media}
  <div class="w-[480px] max-w-[95%] rounded-[18px] bg-surface p-3">
    <Gallery {t} />
    <div class="px-2 pt-3 pb-1">
      <p class="flex flex-wrap items-baseline gap-x-4 gap-y-1">
        <span class="max-w-full truncate font-medium" title={title}>{single ? title : counted}</span>
        <span class="label truncate {t.status === 'failed' ? 'text-brand' : t.status === 'done' ? 'text-ok' : 'text-muted'}"
          >{formatBytes(t.total)} · {t.status === "done" ? (t.incoming ? "Saved ✓" : "Sent ✓") : status}</span
        >
      </p>
      {#if t.status === "running" || t.status === "waiting"}
        <div class="mt-3 h-1 overflow-hidden rounded-full bg-line">
          <div
            class="h-full rounded-full transition-colors {live && hold ? 'bg-muted' : 'bg-brand'}"
            style="width: {t.status === 'waiting' ? 0 : pct}%"
          ></div>
        </div>
      {/if}
      {#if live}
        <div class="mt-3 flex justify-end gap-5">
          <button class="label text-ink hover:underline" onclick={() => chat.pauseTransfer(t.id, !pausedHere)}
            >{pausedHere ? "Resume" : "Pause"}</button
          >
          <button class="label text-brand hover:underline" onclick={() => chat.cancelTransfer(t.id)}>Cancel</button>
        </div>
      {:else if t.status === "done" && t.incoming && t.saved.length > 0}
        <div class="mt-2 flex justify-end">
          <button class="label text-ink hover:underline" onclick={() => revealItemInDir(t.saved)}>Show in folder</button>
        </div>
      {/if}
    </div>
  </div>
{:else}
  <div class="w-[440px] max-w-[95%] rounded-[18px] border border-line bg-paper p-5">
    <div class="flex items-center gap-4">
      <span class="label grid size-12 shrink-0 place-items-center rounded-xl bg-brand-soft text-brand">{tag}</span>
      <div class="min-w-0 flex-1">
        <p class="truncate font-medium" title={title}>{title}</p>
        <p class="label mt-1 truncate {t.status === 'failed' ? 'text-brand' : t.status === 'done' ? 'text-ok' : 'text-muted'}">
          {folder ? `${count} · ` : pasted ? "Clipboard · " : ""}{formatBytes(t.total)} · {status}
        </p>
      </div>
    </div>
    {#if t.status === "running" || t.status === "done" || t.status === "waiting"}
      <div class="mt-4 h-1 overflow-hidden rounded-full bg-line">
        <div
          class="h-full rounded-full transition-colors {live && hold ? 'bg-muted' : 'bg-brand'}"
          style="width: {t.status === 'waiting' ? 0 : pct}%"
        ></div>
      </div>
    {/if}
    {#if live}
      <div class="mt-3 flex justify-end gap-5">
        <button class="label text-ink hover:underline" onclick={() => chat.pauseTransfer(t.id, !pausedHere)}
          >{pausedHere ? "Resume" : "Pause"}</button
        >
        <button class="label text-brand hover:underline" onclick={() => chat.cancelTransfer(t.id)}>Cancel</button>
      </div>
    {:else if t.status === "done" && t.incoming && t.saved.length > 0}
      <div class="mt-3 flex justify-end">
        <button class="label text-ink hover:underline" onclick={() => revealItemInDir(t.saved)}>Show in folder</button>
      </div>
    {/if}
  </div>
{/if}
