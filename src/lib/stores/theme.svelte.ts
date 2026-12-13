import { getCurrentWindow } from "@tauri-apps/api/window";

/** `system` follows the OS light/dark setting. */
export type ThemePick = "system" | "light" | "dark";

/** Same key as the early script in `src/app.html`. A UI preference only — no chat data. */
const KEY = "oper.theme";
const media = matchMedia("(prefers-color-scheme: dark)");

class Theme {
  pick = $state<ThemePick>(read());

  /** Apply now and follow OS changes while on `system`. */
  init(): () => void {
    this.apply();
    const onChange = () => this.pick === "system" && this.apply();
    media.addEventListener("change", onChange);
    return () => media.removeEventListener("change", onChange);
  }

  set(pick: ThemePick): void {
    this.pick = pick;
    try {
      if (pick === "system") localStorage.removeItem(KEY);
      else localStorage.setItem(KEY, pick);
    } catch {
      // Storage off: the pick still holds until the app closes.
    }
    this.apply();
  }

  private apply(): void {
    const dark = this.pick === "dark" || (this.pick === "system" && media.matches);
    document.documentElement.dataset.theme = dark ? "dark" : "light";
    // Window frame / title bar follows too (null = the OS setting).
    void getCurrentWindow()
      .setTheme(this.pick === "system" ? null : this.pick)
      .catch(() => {});
  }
}

function read(): ThemePick {
  try {
    const v = localStorage.getItem(KEY);
    return v === "light" || v === "dark" ? v : "system";
  } catch {
    return "system";
  }
}

export const theme = new Theme();
