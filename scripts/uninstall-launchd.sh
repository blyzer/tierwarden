#!/usr/bin/env bash
# Remove the tierwarden LaunchAgent. Logs are kept. Default is --dry-run.
# Roll omp back to :8317 first (scripts/rollback.sh), or its requests will fail.
set -euo pipefail
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
# shellcheck source-path=SCRIPTDIR source=lib/ops-common.sh
. "$here/lib/ops-common.sh"
label=dev.tierwarden.proxy

apply=0
while [ $# -gt 0 ]; do
  case "$1" in
    --apply) apply=1 ;;
    --dry-run) apply=0 ;;
    -h|--help) printf 'usage: %s [--dry-run | --apply]\n' "$(basename "$0")"; exit 0 ;;
    *) die "unknown argument: $1" ;;
  esac
  shift
done
dest="${HOME:?HOME unset}/Library/LaunchAgents/$label.plist"
domain="gui/$(id -u)"

if [ "$apply" -eq 0 ]; then
  note "dry-run: would run: launchctl bootout $domain/$label (if loaded)"
  note "dry-run: would remove: $dest$([ -e "$dest" ] || printf ' (not present)')"
  note "dry-run: logs in ${HOME}/Library/Logs/tierwarden are kept; pass --apply to uninstall"
  exit 0
fi

launchctl bootout "$domain/$label" 2>/dev/null || note "$label was not loaded"
rm -f "$dest"
note "removed $dest (logs kept)"
