export function osIcon(os: string): string {
  switch (os) {
    case "android": return "📱";
    case "ios": return "📱";
    case "macos": return "🍎";
    case "windows": return "🪟";
    case "linux": return "🐧";
    default: return "💻";
  }
}
