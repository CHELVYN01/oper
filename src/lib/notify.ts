import { isPermissionGranted, requestPermission, sendNotification } from "@tauri-apps/plugin-notification";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { mediaCount } from "#lib/media.ts";
import type { OfferFile, OfferKind } from "#lib/types.ts";

/** Longest name shown in a notification (names come from the other device). */
const MAX_NAME = 80;

let allowed: Promise<boolean> | null = null;

/** Ask for permission once (desktop is always allowed; Android/macOS may ask). */
function permission(): Promise<boolean> {
  allowed ??= (async () => {
    try {
      if (await isPermissionGranted()) return true;
      return (await requestPermission()) === "granted";
    } catch {
      return false;
    }
  })();
  return allowed;
}

/** Shorten and neutralise text from the network. Linux notification servers read `<b>`, `<a>`…
 * as markup in the body, so `&`, `<`, `>` become entities there. */
export function safe(text: string, linux: boolean): string {
  const short = text.length > MAX_NAME ? `${text.slice(0, MAX_NAME - 1)}…` : text;
  return linux ? short.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;") : short;
}

/** What an offer contains, in a few words: "report.pdf", "Photos (12 files)", "16 photos · 1 video". */
export function offerSummary(kind: OfferKind, files: OfferFile[]): string {
  if (files.length === 0) return "Nothing";
  if (kind === "folder") return `${files[0].name.split("/")[0]} (${files.length} file${files.length === 1 ? "" : "s"})`;
  if (kind === "media") return mediaCount(files.map((f) => f.name));
  if (files.length === 1) return files[0].name;
  return `${files.length} files`;
}

/** Show a system notification, only when Oper's window isn't the one in front:
 * inside the app the chat already shows the card and the unread badge. */
export async function notify(title: string, body: string): Promise<void> {
  try {
    if (await getCurrentWindow().isFocused()) return;
    if (!(await permission())) return;
    sendNotification({ title, body });
  } catch {
    // A missing notification server must never break the chat.
  }
}
