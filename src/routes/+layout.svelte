<script lang="ts">
  import "@fontsource/jost/300.css";
  import "@fontsource/jost/400.css";
  import "@fontsource-variable/inter";
  import "@fontsource/jetbrains-mono/400.css";
  import "../app.css";
  import { invoke } from "@tauri-apps/api/core";
  let { children } = $props();

  /** Our own small menu for selected text (the webview's adds "Copy link with highlight" etc.). */
  let copyMenu = $state<{ x: number; y: number; text: string } | null>(null);

  /** The webview's own right-click menu (Back / Reload / …) doesn't belong in an app — and Reload
   *  would wipe the chat, which lives in memory only. Text fields keep it (Cut / Copy / Paste);
   *  selected text gets a plain Copy menu. In dev, Shift+right-click still opens it for Inspect. */
  function guardMenu(e: MouseEvent) {
    if (import.meta.env.DEV && e.shiftKey) return;
    if ((e.target as Element | null)?.closest("input, textarea, [contenteditable='true']")) return;
    e.preventDefault();
    const text = window.getSelection()?.toString() ?? "";
    copyMenu = text ? { x: Math.min(e.clientX, innerWidth - 180), y: Math.min(e.clientY, innerHeight - 60), text } : null;
  }

  /** Ctrl+Q quits (the window's ✕ only hides Oper). macOS has ⌘Q in its own app menu. */
  function onKey(e: KeyboardEvent) {
    if (e.key === "Escape") copyMenu = null;
    const mac = navigator.userAgent.includes("Mac");
    if (!mac && e.ctrlKey && !e.shiftKey && !e.altKey && e.key.toLowerCase() === "q") {
      e.preventDefault();
      void invoke("quit_app");
    }
  }

  async function copySelection() {
    if (copyMenu) await navigator.clipboard.writeText(copyMenu.text);
    copyMenu = null;
  }
</script>

<svelte:window
  oncontextmenu={guardMenu}
  onpointerdown={(e) => copyMenu && !(e.target as Element).closest("[data-copy-menu]") && (copyMenu = null)}
  onkeydown={onKey}
  onscroll={() => (copyMenu = null)}
  onblur={() => (copyMenu = null)}
/>

{@render children()}

{#if copyMenu}
  <div
    data-copy-menu
    role="menu"
    class="fixed z-[100] w-40 rounded-xl border border-line bg-white p-1 shadow-xl"
    style="left: {copyMenu.x}px; top: {copyMenu.y}px"
  >
    <button role="menuitem" class="flex w-full justify-between rounded-lg px-3 py-2 text-left text-[15px] hover:bg-surface" onclick={copySelection}>
      Copy <span class="label text-muted">Ctrl+C</span>
    </button>
  </div>
{/if}
