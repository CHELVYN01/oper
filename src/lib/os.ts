/** Label OS untuk UI ("MACOS", "WINDOWS", …). */
export function osLabel(os: string): string {
  switch (os) {
    case "macos":
      return "macOS";
    case "ios":
      return "iOS";
    case "windows":
      return "Windows";
    case "android":
      return "Android";
    case "linux":
      return "Linux";
    default:
      return os || "Unknown";
  }
}
