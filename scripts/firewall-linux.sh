#!/usr/bin/env bash
# Buka firewall Linux untuk Oper: TCP 53317 (koneksi) + mDNS UDP 5353 (penemuan perangkat).
#
#   scripts/firewall-linux.sh           cek status saja (tidak mengubah apa pun)
#   scripts/firewall-linux.sh --apply   buka (butuh sudo)
#   scripts/firewall-linux.sh --remove  tutup lagi (butuh sudo)
#
# Port lain: OPER_PORT=53320 scripts/firewall-linux.sh --apply
# Mendukung firewalld (Fedora, RHEL, openSUSE) dan ufw (Ubuntu, Debian).
# Windows & macOS menampilkan dialog izin firewall sendiri saat Oper pertama dibuka.
set -euo pipefail

PORT="${OPER_PORT:-53317}"
MODE="${1:---check}"

case "$PORT" in
  '' | *[!0-9]*) echo "OPER_PORT harus angka: $PORT" >&2; exit 2 ;;
esac
if (( PORT < 1 || PORT > 65535 )); then
  echo "OPER_PORT di luar 1-65535: $PORT" >&2
  exit 2
fi
case "$MODE" in
  --check | --apply | --remove) ;;
  -h | --help) sed -n '2,11p' "$0" | sed 's/^# \{0,1\}//'; exit 0 ;;
  *) echo "Opsi tidak dikenal: $MODE (pakai --check, --apply, --remove)" >&2; exit 2 ;;
esac

SUDO=""
if [[ "$MODE" != "--check" && $EUID -ne 0 ]]; then SUDO="sudo"; fi

ok()   { printf '  \e[32m✔\e[0m %s\n' "$1"; }
bad()  { printf '  \e[31m✘\e[0m %s\n' "$1"; }

# ---------------------------------------------------------------- firewalld
firewalld_main() {
  local zone
  zone="$(firewall-cmd --get-default-zone)"
  echo "firewalld · zona: $zone · port Oper: $PORT/tcp"

  case "$MODE" in
    --apply)
      if ! firewall-cmd --permanent --get-services | tr ' ' '\n' | grep -qx oper; then
        $SUDO firewall-cmd --quiet --permanent --new-service=oper
      fi
      $SUDO firewall-cmd --quiet --permanent --service=oper --set-short="Oper"
      $SUDO firewall-cmd --quiet --permanent --service=oper \
        --set-description="Oper peer-to-peer chat & file transfer"
      # Ganti port lama (bila OPER_PORT berubah) dengan port sekarang.
      for p in $(firewall-cmd --permanent --service=oper --get-ports); do
        [[ "$p" == "$PORT/tcp" ]] || $SUDO firewall-cmd --quiet --permanent --service=oper --remove-port="$p"
      done
      $SUDO firewall-cmd --quiet --permanent --service=oper --add-port="$PORT/tcp"
      $SUDO firewall-cmd --quiet --permanent --zone="$zone" --add-service=oper
      $SUDO firewall-cmd --quiet --permanent --zone="$zone" --add-service=mdns
      $SUDO firewall-cmd --quiet --reload
      echo "Dibuka."
      ;;
    --remove)
      $SUDO firewall-cmd --quiet --permanent --zone="$zone" --remove-service=oper 2>/dev/null || true
      if firewall-cmd --permanent --get-services | tr ' ' '\n' | grep -qx oper; then
        $SUDO firewall-cmd --quiet --permanent --delete-service=oper
      fi
      $SUDO firewall-cmd --quiet --reload
      echo "Aturan Oper dihapus (mDNS dibiarkan; dipakai aplikasi lain juga)."
      ;;
  esac
  firewalld_status "$zone"
}

# Apakah port terbuka di zona (lewat service, port, atau rentang port)?
firewalld_allows() {
  local zone="$1" port="$2" proto="$3" service="$4"
  local services ports
  services="$(firewall-cmd --zone="$zone" --list-services)"
  ports="$(firewall-cmd --zone="$zone" --list-ports)"
  if [[ -n "$service" ]] && tr ' ' '\n' <<<"$services" | grep -qx "$service"; then return 0; fi
  local p
  for p in $ports; do
    [[ "${p#*/}" == "$proto" ]] || continue
    local range="${p%/*}" lo hi
    lo="${range%-*}"; hi="${range#*-}"
    if (( port >= lo && port <= hi )); then return 0; fi
  done
  return 1
}

firewalld_status() {
  local zone="$1" svc=""
  if firewall-cmd --get-services | tr ' ' '\n' | grep -qx oper; then svc="oper"; fi
  if firewalld_allows "$zone" "$PORT" tcp "$svc"; then ok "TCP $PORT (Oper) terbuka"; else bad "TCP $PORT (Oper) tertutup"; fi
  if firewalld_allows "$zone" 5353 udp mdns; then ok "UDP 5353 (mDNS) terbuka"; else bad "UDP 5353 (mDNS) tertutup"; fi
}

# ---------------------------------------------------------------- ufw
ufw_main() {
  echo "ufw · port Oper: $PORT/tcp"
  case "$MODE" in
    --apply)
      $SUDO ufw allow "$PORT/tcp" comment "Oper"
      $SUDO ufw allow 5353/udp comment "mDNS (Oper)"
      ;;
    --remove)
      $SUDO ufw delete allow "$PORT/tcp" || true
      echo "Aturan Oper dihapus (mDNS dibiarkan)."
      ;;
    --check)
      if ! ufw status >/dev/null 2>&1; then
        echo "Status ufw butuh root: jalankan 'sudo $0' untuk cek."
        return
      fi
      ;;
  esac
  local status
  status="$($SUDO ufw status 2>/dev/null || true)"
  if grep -q "Status: inactive" <<<"$status"; then ok "ufw tidak aktif — tidak ada yang diblokir"; return; fi
  if grep -qE "^$PORT/tcp +ALLOW" <<<"$status"; then ok "TCP $PORT (Oper) terbuka"; else bad "TCP $PORT (Oper) tertutup"; fi
  if grep -qE "^5353/udp +ALLOW" <<<"$status"; then ok "UDP 5353 (mDNS) terbuka"; else bad "UDP 5353 (mDNS) tertutup"; fi
}

# ---------------------------------------------------------------- main
if command -v firewall-cmd >/dev/null && firewall-cmd --state >/dev/null 2>&1; then
  firewalld_main
elif command -v ufw >/dev/null; then
  ufw_main
else
  echo "Tidak ada firewalld/ufw aktif — tidak ada yang perlu dibuka."
fi

if [[ "$MODE" == "--check" ]]; then
  echo "Cek saja. Untuk membuka: $0 --apply"
fi
