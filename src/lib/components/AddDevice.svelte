<script lang="ts">
  import { devices } from "#lib/stores/devices.svelte.ts";

  /** bar = wide row on Home; sidebar = "+ Add device" button that opens the form. */
  let { variant = "sidebar" }: { variant?: "bar" | "sidebar" } = $props();

  let open = $state(false);
  let input = $state("");
  let error = $state<string | null>(null);
  let busy = $state(false);
  let copied = $state(false);

  /** This device's address to type on another device (port always included, may not be the default). */
  const ownAddress = $derived(devices.ip && devices.me ? `${devices.ip}:${devices.me.port}` : null);

  async function copyOwn() {
    if (!ownAddress) return;
    await navigator.clipboard.writeText(ownAddress);
    copied = true;
    setTimeout(() => (copied = false), 1500);
  }

  async function submit(e: SubmitEvent) {
    e.preventDefault();
    if (!input.trim()) return;
    busy = true;
    error = null;
    try {
      await devices.add(input);
      input = "";
      open = false;
    } catch (err) {
      error = String(err);
    } finally {
      busy = false;
    }
  }

  function cancel() {
    open = false;
    input = "";
    error = null;
  }
</script>

{#if variant === "bar"}
  <form class="rounded-[20px] border border-line bg-paper px-5 py-[clamp(10px,1.8vh,16px)] md:px-6" onsubmit={submit}>
    <div class="flex items-center gap-3 md:gap-5">
      <span class="text-2xl leading-none font-light">+</span>
      <label class="min-w-0 flex-1">
        <span class="block font-medium">Add a remote device</span>
        <input
          id="add-remote"
          class="label mt-1 w-full bg-transparent text-ink outline-none placeholder:text-muted"
          placeholder="IP or tailnet name, e.g. laptop-b.tailnet.ts.net"
          bind:value={input}
          disabled={busy}
          autocomplete="off"
          spellcheck="false"
        />
      </label>
      <button
        type="submit"
        class="shrink-0 rounded-full border border-ink px-5 py-2 font-medium whitespace-nowrap md:px-7 transition hover:bg-ink hover:text-on-ink disabled:opacity-40"
        disabled={busy || !input.trim()}>{busy ? "Checking…" : "Connect"}</button
      >
    </div>
    {#if error}<p class="mt-2 pl-10 text-sm text-brand" role="alert">{error}</p>{/if}
    {#if ownAddress}
      <p class="label mt-[clamp(8px,1.5vh,12px)] flex flex-wrap items-center gap-x-3 gap-y-1 border-t border-line pt-[clamp(8px,1.5vh,12px)] pl-10 text-muted">
        This device: <span class="text-ink select-all">{ownAddress}</span>
        <button type="button" class="text-brand hover:underline" onclick={copyOwn}>{copied ? "Copied" : "Copy"}</button>
        <span class="[@media(max-height:720px)]:hidden">— enter it on the other device</span>
      </p>
    {/if}
  </form>
{:else if open}
  <form class="space-y-3 rounded-[16px] border border-line bg-paper p-4" onsubmit={submit}>
    <label class="label block text-muted" for="add-device">Add a remote device</label>
    <!-- svelte-ignore a11y_autofocus -->
    <input
      id="add-device"
      class="w-full rounded-xl border border-line px-3 py-2 text-sm bg-transparent outline-none focus:border-ink"
      placeholder="192.168.1.20 or laptop-b.ts.net"
      bind:value={input}
      disabled={busy}
      autocomplete="off"
      spellcheck="false"
      autofocus
      onkeydown={(e) => e.key === "Escape" && cancel()}
    />
    {#if error}<p class="text-xs text-brand" role="alert">{error}</p>{/if}
    {#if ownAddress}
      <p class="label text-muted">
        This device: <span class="text-ink select-all">{ownAddress}</span>
        <button type="button" class="ml-1 text-brand hover:underline" onclick={copyOwn}>{copied ? "Copied" : "Copy"}</button>
      </p>
    {/if}
    <div class="flex gap-2">
      <button type="button" class="flex-1 rounded-full border border-line py-2 text-sm hover:bg-surface" onclick={cancel} disabled={busy}
        >Cancel</button
      >
      <button
        type="submit"
        class="flex-1 rounded-full bg-brand py-2 text-sm font-medium text-white hover:bg-brand-dark disabled:opacity-40"
        disabled={busy || !input.trim()}>{busy ? "Checking…" : "Connect"}</button
      >
    </div>
  </form>
{:else}
  <button class="w-full rounded-full border border-ink py-3 font-medium transition hover:bg-ink hover:text-on-ink" onclick={() => (open = true)}>
    + Add device
  </button>
{/if}
