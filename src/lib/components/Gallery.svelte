<script lang="ts">
  import { convertFileSrc } from "@tauri-apps/api/core";
  import { revealItemInDir } from "@tauri-apps/plugin-opener";
  import { fileTag } from "#lib/format.ts";
  import { mediaType } from "#lib/media.ts";
  import type { Transfer } from "#lib/types.ts";

  /** Photo/video tiles: one big + up to four small, the last one "+N" when there are more. */
  let { t }: { t: Transfer } = $props();

  type Tile = { name: string; path: string | null };

  /** Local files we may show: what we're sending, or (receiver) what was saved. */
  const tiles = $derived.by<Tile[]>(() => {
    if (!t.incoming && t.local.length === t.files.length) {
      return t.files.map((f, i) => ({ name: f.name, path: t.local[i] }));
    }
    if (t.incoming && t.status === "done" && t.saved.length > 0) {
      return t.saved.map((p) => ({ name: p.split(/[\\/]/).pop() ?? p, path: p }));
    }
    return t.files.map((f) => ({ name: f.name, path: null }));
  });
  const shown = $derived(tiles.slice(0, 5));
  const more = $derived(tiles.length - shown.length);
  const cols = $derived(shown.length >= 4 ? "2fr 1fr 1fr" : shown.length === 3 ? "2fr 1fr" : shown.length === 2 ? "1fr 1fr" : "1fr");
  /** Thumbnails that failed to load (unsupported format, file moved…) fall back to a label. */
  let broken: Record<string, boolean> = $state({});

  function tileClass(i: number): string {
    if (shown.length >= 3 && i === 0) return "row-span-2";
    // 4 tiles: big + 3 small → the last small one fills the bottom row.
    if (shown.length === 4 && i === 3) return "col-span-2";
    return "";
  }
</script>

<div
  class="grid gap-2 {shown.length >= 3 ? 'h-[190px]' : 'h-[150px]'}"
  style="grid-template-columns: {cols}; grid-template-rows: {shown.length >= 3 ? '1fr 1fr' : '1fr'}"
>
  {#each shown as tile, i (i)}
    {@const kind = mediaType(tile.name)}
    {@const last = i === shown.length - 1 && more > 0}
    <button
      type="button"
      class="relative min-h-0 overflow-hidden rounded-xl {tileClass(i)} {kind === 'video'
        ? 'bg-ink text-on-ink'
        : 'bg-brand-soft text-brand'} {tile.path ? 'cursor-pointer' : 'cursor-default'}"
      title={tile.name}
      disabled={!tile.path}
      onclick={() => tile.path && revealItemInDir(tile.path)}
    >
      {#if tile.path && kind === "image" && !broken[tile.path]}
        <img
          src={convertFileSrc(tile.path)}
          alt={tile.name}
          loading="lazy"
          decoding="async"
          draggable="false"
          class="size-full object-cover"
          onerror={() => (broken[tile.path!] = true)}
        />
      {:else}
        <span class="label absolute inset-0 grid place-items-center">
          {#if kind === "video"}
            <span class="flex flex-col items-center gap-1"><span class="text-[22px] leading-none">▶</span>{fileTag(tile.name)}</span>
          {:else}
            {fileTag(tile.name)}
          {/if}
        </span>
      {/if}
      {#if last}
        <span class="absolute inset-0 grid place-items-center bg-black/70 text-[26px] font-medium text-white">+{more + 1}</span>
      {/if}
    </button>
  {/each}
</div>
