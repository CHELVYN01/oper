<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { disable, enable, isEnabled } from "@tauri-apps/plugin-autostart";
  import { devices } from "#lib/stores/devices.svelte.ts";
  import { osLabel } from "#lib/os.ts";

  /** The device-name pill opens a small menu: start at login, quit. Desktop only. */
  const desktop = $derived(devices.me ? !["android", "ios"].includes(devices.me.os) : false);
  const mac = $derived(devices.me?.os === "macos");
  let open = $state(false);
  /** null = unknown (not read yet, or the OS refused). */
  let atLogin = $state<boolean | null>(null);
  let error = $state<string | null>(null);

  async function toggleMenu() {
    open = !open;
    error = null;
    if (open && desktop) atLogin = await isEnabled().catch(() => null);
  }

  async function toggleLogin() {
    error = null;
    try {
      if (atLogin) await disable();
      else await enable();
      atLogin = await isEnabled();
    } catch (e) {
      error = `Couldn't change it: ${e}`;
    }
  }
</script>

<svelte:window
  onpointerdown={(e) => open && !(e.target as Element).closest("[data-app-menu]") && (open = false)}
  onkeydown={(e) => e.key === "Escape" && (open = false)}
/>

<span class="relative hidden sm:inline" data-app-menu>
  <button
    class="label rounded-full bg-ink px-6 py-3 whitespace-nowrap text-white md:px-8"
    aria-haspopup="menu"
    aria-expanded={open}
    onclick={toggleMenu}
  >
    {devices.me ? `${devices.me.name} · ${osLabel(devices.me.os)}` : "…"} ▾
  </button>
  {#if open && desktop}
    <div role="menu" class="absolute right-0 z-50 mt-2 w-72 rounded-2xl border border-line bg-white p-2 shadow-xl">
      <button
        role="menuitemcheckbox"
        aria-checked={atLogin === true}
        class="flex w-full items-center justify-between gap-3 rounded-xl px-4 py-3 text-left text-[15px] hover:bg-surface"
        onclick={toggleLogin}
      >
        <span>
          Start at login
          <span class="block text-[13px] text-muted">Opens in the background so files can arrive</span>
        </span>
        <span
          class="flex h-6 w-10 shrink-0 items-center rounded-full p-0.5 transition-colors {atLogin ? 'bg-brand' : 'bg-line'}"
        >
          <span class="size-5 rounded-full bg-white shadow transition-transform {atLogin ? 'translate-x-4' : ''}"></span>
        </span>
      </button>
      {#if error}<p class="px-4 pb-2 text-[13px] text-brand">{error}</p>{/if}
      <div class="my-1 border-t border-line"></div>
      <button
        role="menuitem"
        class="flex w-full justify-between rounded-xl px-4 py-3 text-left text-[15px] hover:bg-surface"
        onclick={() => invoke("quit_app")}
      >
        Quit Oper <span class="label text-muted">{mac ? "⌘Q" : "Ctrl+Q"}</span>
      </button>
    </div>
  {/if}
</span>
