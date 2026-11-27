#!/usr/bin/env bash
# Point omp at tierwarden: rewrite local base URLs :8317 -> :8318 in models.yml.
# Default is --dry-run (prints the diff). --apply backs up, rewrites, validates.
set -euo pipefail
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
# shellcheck source-path=SCRIPTDIR source=lib/ops-common.sh
. "$here/lib/ops-common.sh"

usage() {
  cat <<USAGE
usage: $(basename "$0") [--dry-run | --apply] [--file PATH]
  --file PATH  models.yml to edit (default: \$HOME/.omp/agent/models.yml)
  --dry-run    show what would change (default)
  --apply      back up to PATH.bak-tierwarden-<timestamp>, rewrite, validate YAML
USAGE
}

apply=0
file=""
while [ $# -gt 0 ]; do
  case "$1" in
    --apply) apply=1 ;;
    --dry-run) apply=0 ;;
    --file) file="${2:?--file needs a path}"; shift ;;
    -h|--help) usage; exit 0 ;;
    *) usage >&2; die "unknown argument: $1" ;;
  esac
  shift
done
[ -n "$file" ] || file="$(default_models_file)"
[ -f "$file" ] || die "no such file: $file"
yaml_valid "$file" || die "$file is not valid YAML; refusing to touch it"

n="$(count_base_urls "$TW_CPA_PORT" "$file")"
if [ "$n" -eq 0 ]; then
  note "nothing to switch: no local base URL on :$TW_CPA_PORT in $file"
  exit 0
fi

tmp="$(mktemp "$(dirname "$file")/.models.yml.tw.XXXXXX")"
trap 'rm -f "$tmp"' EXIT
rewrite_base_urls "$TW_CPA_PORT" "$TW_PROXY_PORT" "$file" "$tmp"
yaml_valid "$tmp" || die "rewrite produced invalid YAML; $file left unchanged"
left="$(count_base_urls "$TW_CPA_PORT" "$tmp")"
[ "$left" -eq 0 ] || die "rewrite left $left base URL(s) on :$TW_CPA_PORT; $file left unchanged"

if [ "$apply" -eq 0 ]; then
  note "dry-run: would rewrite $n base URL(s) in $file (:$TW_CPA_PORT -> :$TW_PROXY_PORT)"
  diff -u "$file" "$tmp" | sed -E 's/(api_?key[^:]*:[[:space:]]*).*/\1<redacted>/I' || true
  note "dry-run: nothing written; pass --apply to switch"
  exit 0
fi

backup="$file.bak-tierwarden-$(date +%Y%m%d%H%M%S)"
[ ! -e "$backup" ] || backup="$backup-$$"
cp -p "$file" "$backup"
chmod "$(stat -f '%Lp' "$file")" "$tmp"
mv -f "$tmp" "$file"
trap - EXIT
yaml_valid "$file" || { cp -p "$backup" "$file"; die "post-write YAML check failed; restored $backup"; }
note "switched $n base URL(s) to :$TW_PROXY_PORT in $file"
note "backup: $backup"
printf '%s\n' "$backup"
