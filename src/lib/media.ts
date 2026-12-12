/** Mirrors `net::transfer::media_type` (Rust). `photo` = a photo the webview can't preview (HEIC…). */
export type MediaType = "image" | "photo" | "video";

export function mediaType(name: string): MediaType | null {
  const dot = name.lastIndexOf(".");
  const ext = dot >= 0 ? name.slice(dot + 1).toLowerCase() : "";
  if (["jpg", "jpeg", "png", "gif", "webp", "avif", "bmp"].includes(ext)) return "image";
  if (["heic", "heif", "tif", "tiff"].includes(ext)) return "photo";
  if (["mp4", "m4v", "mov", "webm", "mkv", "avi", "3gp"].includes(ext)) return "video";
  return null;
}

/** "16 photos · 1 video" */
export function mediaCount(names: string[]): string {
  const videos = names.filter((n) => mediaType(n) === "video").length;
  const photos = names.length - videos;
  const part = (n: number, w: string) => `${n} ${w}${n === 1 ? "" : "s"}`;
  return [photos ? part(photos, "photo") : "", videos ? part(videos, "video") : ""].filter(Boolean).join(" · ");
}

/** Extensions for the "Photo & video" picker. */
export const MEDIA_EXTENSIONS = ["jpg", "jpeg", "png", "gif", "webp", "avif", "bmp", "heic", "heif", "tif", "tiff", "mp4", "m4v", "mov", "webm", "mkv", "avi", "3gp"];
