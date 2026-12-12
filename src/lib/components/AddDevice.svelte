<script lang="ts">
  import { devices } from "#lib/stores/devices.svelte.ts";

  let open = $state(false);
  let input = $state("");
  let error = $state<string | null>(null);
  let busy = $state(false);

  async function submit(e: SubmitEvent) {
    e.preventDefault();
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

{#if open}
  <form class="flex flex-col gap-2 rounded-lg border border-zinc-700 p-3" onsubmit={submit}>
    <label for="add-device" class="text-xs uppercase tracking-wide text-zinc-500">Add a remote device</label>
    <!-- svelte-ignore a11y_autofocus -->
    <input
      id="add-device"
      class="rounded-md border border-zinc-700 bg-zinc-950 px-3 py-2 text-sm outline-none focus:border-zinc-400"
      placeholder="192.168.1.20 or laptop-b.tailnet.ts.net"
      bind:value={input}
      disabled={busy}
      autocomplete="off"
      spellcheck="false"
      autofocus
      onkeydown={(e) => e.key === "Escape" && cancel()}
    />
    {#if error}
      <p class="text-xs text-red-400" role="alert">{error}</p>
    {/if}
    <div class="flex gap-2">
      <button type="button" class="flex-1 rounded-md border border-zinc-700 py-1.5 text-sm hover:bg-zinc-800" onclick={cancel} disabled={busy}>
        Cancel
      </button>
      <button type="submit" class="flex-1 rounded-md bg-red-500 py-1.5 text-sm font-medium text-white hover:bg-red-600 disabled:opacity-50" disabled={busy || !input.trim()}>
        {busy ? "Checking…" : "Connect"}
      </button>
    </div>
  </form>
{:else}
  <button class="rounded-lg border border-zinc-700 py-2 text-sm hover:bg-zinc-800" onclick={() => (open = true)}>
    + Add device (IP / Tailnet)
  </button>
{/if}
