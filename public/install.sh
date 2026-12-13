#!/bin/sh
# Oper installer for Linux and macOS.
#
#   curl -fsSL https://raw.githubusercontent.com/CHELVYN01/oper/website/public/install.sh | sh
#
# Downloads the latest Oper release from GitHub, checks it against the release's
# SHA256SUMS.txt and installs it:
#   Fedora / RHEL   .rpm with dnf
#   Ubuntu / Debian .deb with apt
#   other Linux     AppImage into ~/.local/bin/oper
#   macOS           Oper.app into /Applications
set -eu

REPO="CHELVYN01/oper"

say() { printf '\033[1m==>\033[0m %s\n' "$*"; }
die() { printf 'Oper installer: %s\n' "$*" >&2; exit 1; }
has() { command -v "$1" >/dev/null 2>&1; }
as_root() {
  if [ "$(id -u)" -eq 0 ]; then "$@"
  elif has sudo; then sudo "$@"
  else die "needs root to run: $*"
  fi
}

has curl || die "curl is required"

# /releases/latest redirects to /releases/tag/vX.Y.Z (pre-releases are skipped).
url=$(curl -fsSLI -o /dev/null -w '%{url_effective}' "https://github.com/$REPO/releases/latest") \
  || die "could not reach GitHub"
tag=${url##*/}
case $tag in
  v[0-9]*) ;;
  *) die "no release found" ;;
esac
ver=${tag#v}
base="https://github.com/$REPO/releases/download/$tag"

tmp=$(mktemp -d)
chmod 755 "$tmp" # apt reads the .deb as its own user
mnt=""
cleanup() {
  if [ -n "$mnt" ]; then hdiutil detach -quiet "$mnt" 2>/dev/null || true; fi
  rm -rf "$tmp"
}
trap cleanup EXIT
trap 'exit 1' INT TERM

# fetch FILE: download FILE from the release and verify its SHA-256.
fetch() {
  say "Downloading $1 ($tag)"
  curl -fL --progress-bar -o "$tmp/$1" "$base/$1" || die "download failed: $1"
  curl -fsSL -o "$tmp/SHA256SUMS.txt" "$base/SHA256SUMS.txt" || die "download failed: SHA256SUMS.txt"
  expected=$(awk -v f="$1" '$2 == f { print $1 }' "$tmp/SHA256SUMS.txt")
  if has sha256sum; then
    actual=$(sha256sum "$tmp/$1" | cut -d' ' -f1)
  else
    actual=$(shasum -a 256 "$tmp/$1" | cut -d' ' -f1)
  fi
  [ -n "$expected" ] && [ "$expected" = "$actual" ] || die "checksum mismatch for $1"
  say "Checksum OK"
}

case $(uname -s) in
  Linux)
    arch=$(uname -m)
    [ "$arch" = x86_64 ] || die "Linux builds are x86_64 only for now (this machine is $arch)"
    if has dnf; then
      f="Oper-$ver-1.x86_64.rpm"
      fetch "$f"
      say "Installing with dnf"
      as_root dnf install -y "$tmp/$f"
    elif has apt-get; then
      f="Oper_${ver}_amd64.deb"
      fetch "$f"
      say "Installing with apt"
      as_root apt-get install -y "$tmp/$f"
    else
      f="Oper_${ver}_amd64.AppImage"
      fetch "$f"
      mkdir -p "$HOME/.local/bin"
      install -m 755 "$tmp/$f" "$HOME/.local/bin/oper"
      say "Installed to ~/.local/bin/oper"
    fi
    ;;
  Darwin)
    f="Oper_${ver}_universal.dmg"
    fetch "$f"
    mnt="$tmp/mnt"
    mkdir "$mnt"
    hdiutil attach -nobrowse -quiet -mountpoint "$mnt" "$tmp/$f"
    say "Copying Oper.app to /Applications"
    if [ -w /Applications ]; then
      rm -rf /Applications/Oper.app
      ditto "$mnt/Oper.app" /Applications/Oper.app
    else
      as_root rm -rf /Applications/Oper.app
      as_root ditto "$mnt/Oper.app" /Applications/Oper.app
    fi
    # Oper isn't notarized yet; let it open without the Gatekeeper prompt.
    xattr -dr com.apple.quarantine /Applications/Oper.app 2>/dev/null || true
    ;;
  *)
    die "unsupported system: $(uname -s). On Windows, use install.ps1"
    ;;
esac

say "Oper $ver is installed. Open it from your app launcher."
