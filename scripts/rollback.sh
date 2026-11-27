#!/usr/bin/env bash
# Point omp back at CPA: local base URLs :8318 -> :8317 in models.yml, timed.
# Default is --dry-run. --apply rewrites (or, with --from-backup, restores a backup).
# Works with tierwarden down: it only edits a file. Fails if it takes over 60 s.
set -euo pipefail
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
# shellcheck source-path=SCRIPTDIR source=lib/ops-common.sh
. "$here/lib/ops-common.sh"
start="$(now)"
budget=60

usage() {
  cat <<USAGE
usage: $(basename "$0") [--dry-run | --apply] [--file PATH] [--from-backup [PATH|latest]]
  --file PATH          models.yml to edit (default: \$HOME/.omp/agent/models.yml)
  --from-backup PATH   restore this backup instead of rewriting; "latest" picks the
                       newest PATH.bak-tierwarden-* (later edits to models.yml are lost)
  --dry-run            show what would change (default)
  --apply              do it, validate YAML, report elapsed time (budget ${budget} s)
USAGE
}

apply=0
file=""
backup=""
while [ $# -gt 0 ]; do
  case "$1" in
    --apply) apply=1 ;;
    --dry-run) apply=0 ;;
    --file) file="${2:?--file needs a path}"; shift ;;
    --from-backup)
      if [ $# -gt 1 ] && [ "${2#--}" = "$2" ]; then backup="$2"; shift; else backup=latest; fi ;;
    -h|--help) usage; exit 0 ;;
    *) usage >&2; die "unknown argument: $1" ;;
  esac
  shift
done
[ -n "$file" ] || file="$(default_models_file)"
[ -f "$file" ] || die "no such file: $file"

report() {
  local end elapsed
  end="$(now)"
  elapsed="$(perl -e 'printf "%.3f", $ARGV[1] - $ARGV[0]' "$start" "$end")"
  printf 'rollback elapsed: %s s (budget %s s)\n' "$elapsed" "$budget"
  perl -e 'exit($ARGV[0] <= $ARGV[1] ? 0 : 1)' "$elapsed" "$budget" || die "rollback exceeded ${budget} s"
}

tmp="$(mktemp "$(dirname "$file")/.models.yml.tw.XXXXXX")"
trap 'rm -f "$tmp"' EXIT

if [ -n "$backup" ]; then
  if [ "$backup" = latest ]; then
    backup="$(find "$(dirname "$file")" -maxdepth 1 -name "$(basename "$file").bak-tierwarden-*" -type f -print 2>/dev/null | sort | tail -n 1)"
    [ -n "$backup" ] || die "no $(basename "$file").bak-tierwarden-* backup next to $file"
  fi
  [ -f "$backup" ] || die "no such backup: $backup"
  cp -p "$backup" "$tmp"
  how="restore $backup"
else
  rewrite_base_urls "$TW_PROXY_PORT" "$TW_CPA_PORT" "$file" "$tmp"
  how="rewrite :$TW_PROXY_PORT -> :$TW_CPA_PORT"
fi
yaml_valid "$tmp" || die "result is not valid YAML; $file left unchanged"
left="$(count_base_urls "$TW_PROXY_PORT" "$tmp")"
[ "$left" -eq 0 ] || die "result still has $left local base URL(s) on :$TW_PROXY_PORT; $file left unchanged"

if cmp -s "$file" "$tmp"; then
  note "already on :$TW_CPA_PORT: $file needs no change"
  report
  exit 0
fi

if [ "$apply" -eq 0 ]; then
  note "dry-run: would $how in $file"
  diff -u "$file" "$tmp" | sed -E 's/(api_?key[^:]*:[[:space:]]*).*/\1<redacted>/I' || true
  note "dry-run: nothing written; pass --apply to roll back"
  report
  exit 0
fi

chmod "$(stat -f '%Lp' "$file")" "$tmp"
mv -f "$tmp" "$file"
trap - EXIT
yaml_valid "$file" || die "post-write YAML check failed on $file"
note "rolled back ($how): $file"
report
