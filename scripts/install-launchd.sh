#!/usr/bin/env bash
# Install tierwarden as a per-user LaunchAgent (KeepAlive, logs in ~/Library/Logs/tierwarden).
# Default is --dry-run: print the rendered plist and the commands. --apply does them.
set -euo pipefail
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
repo="$(cd "$here/.." && pwd)"
# shellcheck source-path=SCRIPTDIR source=lib/ops-common.sh
. "$here/lib/ops-common.sh"
label=dev.tierwarden.proxy
template="$repo/ops/launchd/$label.plist"

usage() {
  cat <<USAGE
usage: $(basename "$0") [--dry-run | --apply] [--bin PATH] [--no-load]
  --bin PATH   tierwarden binary (default: $repo/target/release/tierwarden)
  --no-load    write the plist but do not bootstrap it into launchd
  --dry-run    print the plist and the commands (default)
  --apply      write ~/Library/LaunchAgents/$label.plist and bootstrap it
USAGE
}

apply=0
load=1
bin="$repo/target/release/tierwarden"
while [ $# -gt 0 ]; do
  case "$1" in
    --apply) apply=1 ;;
    --dry-run) apply=0 ;;
    --bin) bin="${2:?--bin needs a path}"; shift ;;
    --no-load) load=0 ;;
    -h|--help) usage; exit 0 ;;
    *) usage >&2; die "unknown argument: $1" ;;
  esac
  shift
done
home="${HOME:?HOME unset}"
agents="$home/Library/LaunchAgents"
logs="$home/Library/Logs/tierwarden"
dest="$agents/$label.plist"
domain="gui/$(id -u)"
[ -f "$template" ] || die "missing template: $template"
case "$bin" in /*) ;; *) bin="$(pwd)/$bin" ;; esac

rendered="$(sed -e "s#__TIERWARDEN_BIN__#$bin#g" -e "s#__HOME__#$home#g" "$template")"

if [ "$apply" -eq 0 ]; then
  note "dry-run: would write $dest:"
  printf '%s\n' "$rendered"
  note "dry-run: would run: mkdir -p $logs $agents (logs 0700)"
  [ "$load" -eq 0 ] || note "dry-run: would run: launchctl bootout $domain/$label (if loaded); launchctl bootstrap $domain $dest"
  [ -x "$bin" ] || note "warning: $bin is not executable yet (cargo build --release -p tierwarden)"
  note "dry-run: nothing written; pass --apply to install"
  exit 0
fi

[ -x "$bin" ] || die "$bin is not executable (cargo build --release -p tierwarden)"
mkdir -p "$agents"
mkdir -p "$logs"
chmod 700 "$logs"
tmp="$(mktemp "$agents/.$label.XXXXXX")"
trap 'rm -f "$tmp"' EXIT
printf '%s\n' "$rendered" > "$tmp"
plutil -lint "$tmp" >/dev/null || die "rendered plist does not lint"
chmod 644 "$tmp"
mv -f "$tmp" "$dest"
trap - EXIT
note "wrote $dest"
if [ "$load" -eq 1 ]; then
  launchctl bootout "$domain/$label" 2>/dev/null || true
  launchctl bootstrap "$domain" "$dest"
  note "loaded $label; logs in $logs"
fi
