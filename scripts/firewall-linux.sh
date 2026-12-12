#!/usr/bin/env bash
# Open the Linux firewall for Oper: TCP 53317 (connections) + mDNS UDP 5353 (device discovery).
#
#   scripts/firewall-linux.sh           check status only (changes nothing)
#   scripts/firewall-linux.sh --apply   open (needs sudo)
#   scripts/firewall-linux.sh --remove  close again (needs sudo)
#
# Other port: OPER_PORT=53320 scripts/firewall-linux.sh --apply
# Supports firewalld (Fedora, RHEL, openSUSE) and ufw (Ubuntu, Debian).
# Windows & macOS show their own firewall permission dialog when Oper first opens.
set -euo pipefail

PORT="${OPER_PORT:-53317}"
MODE="${1:---check}"

case "$PORT" in
  '' | *[!0-9]*) echo "OPER_PORT must be a number: $PORT" >&2; exit 2 ;;
esac
if (( PORT < 1 || PORT > 65535 )); then
  echo "OPER_PORT outside 1-65535: $PORT" >&2
  exit 2
fi
case "$MODE" in
  --check | --apply | --remove) ;;
  -h | --help) sed -n '2,11p' "$0" | sed 's/^# \{0,1\}//'; exit 0 ;;
  *) echo "Unknown option: $MODE (use --check, --apply, --remove)" >&2; exit 2 ;;
esac

SUDO=""
if [[ "$MODE" != "--check" && $EUID -ne 0 ]]; then SUDO="sudo"; fi

ok()   { printf '  \e[32m✔\e[0m %s\n' "$1"; }
bad()  { printf '  \e[31m✘\e[0m %s\n' "$1"; }

# ---------------------------------------------------------------- firewalld
firewalld_main() {
  local zone
  zone="$(firewall-cmd --get-default-zone)"
  echo "firewalld · zone: $zone · Oper port: $PORT/tcp"

  case "$MODE" in
    --apply)
      if ! firewall-cmd --permanent --get-services | tr ' ' '\n' | grep -qx oper; then
        $SUDO firewall-cmd --quiet --permanent --new-service=oper
      fi
      $SUDO firewall-cmd --quiet --permanent --service=oper --set-short="Oper"
      $SUDO firewall-cmd --quiet --permanent --service=oper \
        --set-description="Oper peer-to-peer chat & file transfer"
      # Replace old ports (if OPER_PORT changed) with the current one.
      for p in $(firewall-cmd --permanent --service=oper --get-ports); do
        [[ "$p" == "$PORT/tcp" ]] || $SUDO firewall-cmd --quiet --permanent --service=oper --remove-port="$p"
      done
      $SUDO firewall-cmd --quiet --permanent --service=oper --add-port="$PORT/tcp"
      $SUDO firewall-cmd --quiet --permanent --zone="$zone" --add-service=oper
      $SUDO firewall-cmd --quiet --permanent --zone="$zone" --add-service=mdns
      $SUDO firewall-cmd --quiet --reload
      echo "Opened."
      ;;
    --remove)
      $SUDO firewall-cmd --quiet --permanent --zone="$zone" --remove-service=oper 2>/dev/null || true
      if firewall-cmd --permanent --get-services | tr ' ' '\n' | grep -qx oper; then
        $SUDO firewall-cmd --quiet --permanent --delete-service=oper
      fi
      $SUDO firewall-cmd --quiet --reload
      echo "Oper rules removed (mDNS left as is; other apps use it too)."
      ;;
  esac
  firewalld_status "$zone"
}

# Is the port open in the zone (via a service, a port, or a port range)?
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
  if firewalld_allows "$zone" "$PORT" tcp "$svc"; then ok "TCP $PORT (Oper) open"; else bad "TCP $PORT (Oper) closed"; fi
  if firewalld_allows "$zone" 5353 udp mdns; then ok "UDP 5353 (mDNS) open"; else bad "UDP 5353 (mDNS) closed"; fi
}

# ---------------------------------------------------------------- ufw
ufw_main() {
  echo "ufw · Oper port: $PORT/tcp"
  case "$MODE" in
    --apply)
      $SUDO ufw allow "$PORT/tcp" comment "Oper"
      $SUDO ufw allow 5353/udp comment "mDNS (Oper)"
      ;;
    --remove)
      $SUDO ufw delete allow "$PORT/tcp" || true
      echo "Oper rules removed (mDNS left as is)."
      ;;
    --check)
      if ! ufw status >/dev/null 2>&1; then
        echo "Reading ufw status needs root: run 'sudo $0' to check."
        return
      fi
      ;;
  esac
  local status
  status="$($SUDO ufw status 2>/dev/null || true)"
  if grep -q "Status: inactive" <<<"$status"; then ok "ufw inactive — nothing is blocked"; return; fi
  if grep -qE "^$PORT/tcp +ALLOW" <<<"$status"; then ok "TCP $PORT (Oper) open"; else bad "TCP $PORT (Oper) closed"; fi
  if grep -qE "^5353/udp +ALLOW" <<<"$status"; then ok "UDP 5353 (mDNS) open"; else bad "UDP 5353 (mDNS) closed"; fi
}

# ---------------------------------------------------------------- main
if command -v firewall-cmd >/dev/null && firewall-cmd --state >/dev/null 2>&1; then
  firewalld_main
elif command -v ufw >/dev/null; then
  ufw_main
else
  echo "No active firewalld/ufw — nothing to open."
fi

if [[ "$MODE" == "--check" ]]; then
  echo "Check only. To open: $0 --apply"
fi
