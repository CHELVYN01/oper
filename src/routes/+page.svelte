<script lang="ts">
  import { onMount } from "svelte";
  import ChatView from "#lib/components/ChatView.svelte";
  import Home from "#lib/components/Home.svelte";
  import PairDialog from "#lib/components/PairDialog.svelte";
  import PeerPanel from "#lib/components/PeerPanel.svelte";
  import Sidebar from "#lib/components/Sidebar.svelte";
  import { chat } from "#lib/stores/chat.svelte.ts";
  import { devices } from "#lib/stores/devices.svelte.ts";
  import { pairing } from "#lib/stores/pairing.svelte.ts";
  import { theme } from "#lib/stores/theme.svelte.ts";

  onMount(() => {
    const unlisten: (() => void)[] = [theme.init()];
    devices.init().then((u) => unlisten.push(u));
    pairing.init().then((u) => unlisten.push(u));
    chat.init().then((u) => unlisten.push(u));
    return () => unlisten.forEach((u) => u());
  });

  // The selected device left the network → back to Home.
  $effect(() => {
    if (devices.selectedId && !devices.selected) devices.selectedId = null;
  });
</script>

{#if devices.selected}
  {@const p = devices.selected}
  <div class="flex h-screen">
    <Sidebar />
    {#if p.paired && p.device_id}
      {#key p.device_id}
        <ChatView peer={p} />
      {/key}
    {:else}
      <PeerPanel peer={p} />
    {/if}
  </div>
{:else}
  <Home />
{/if}

<PairDialog />
