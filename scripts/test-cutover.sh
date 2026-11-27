#!/usr/bin/env bash
# shellcheck disable=SC2016  # bash -c bodies use positional args on purpose
# Self-contained checks for scripts/catalog-cutover.sh (no bats). Runs in a synthetic HOME with a
# stub launchctl (state in a temp dir) and the real tw-sync (built in debug if missing) against a
# synthetic data repo. The real ~/.omp/agent/models.yml (sha256) and `launchctl list` entries for
# tierbridge/tierwarden are compared before and after.
set -euo pipefail
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
repo="$(cd "$here/.." && pwd)"
real_home="${HOME:?HOME unset}"
real_models="$real_home/.omp/agent/models.yml"
cutover="$here/catalog-cutover.sh"

pass=0
fail=0
ok() { pass=$((pass + 1)); printf 'ok   %s\n' "$1"; }
bad() { fail=$((fail + 1)); printf 'FAIL %s\n' "$1"; }
check() { local name="$1"; shift; if "$@"; then ok "$name"; else bad "$name"; fi; }
real_jobs() { launchctl list 2>/dev/null | grep -E 'tierbridge|tierwarden' || true; }

real_sha=""
[ -f "$real_models" ] && real_sha="$(shasum -a 256 "$real_models")"
real_jobs_before="$(real_jobs)"

tw_sync="${TW_SYNC_BIN:-}"
if [ -z "$tw_sync" ]; then
  for c in "$repo/target/debug/tw-sync" "$repo/target/release/tw-sync"; do
    [ -x "$c" ] && { tw_sync="$c"; break; }
  done
fi
if [ -z "$tw_sync" ]; then
  (cd "$repo" && cargo build -q -p tw-sync) || { echo "cannot build tw-sync" >&2; exit 1; }
  tw_sync="$repo/target/debug/tw-sync"
fi

work="$(mktemp -d "${TMPDIR:-/tmp}/tw-test-cutover.XXXXXX")"
trap 'rm -rf "$work"' EXIT
fake_home="$work/home"
[ "$(mkdir -p "$fake_home" && cd "$fake_home" && pwd -P)" != "$(cd "$real_home" && pwd -P)" ] || { echo "fake HOME is real HOME" >&2; exit 1; }
agent="$fake_home/.omp/agent"
agents="$fake_home/Library/LaunchAgents"
old_support="$fake_home/Library/Application Support/llm-tierbridge"
data="$work/data-repo"
models="$agent/models.yml"
state="$work/launchd"
mkdir -p "$agent" "$agents" "$old_support" "$state/loaded" "$work/bin" "$data/overrides"

# --- stub launchctl: print / bootout / bootstrap / list over a state dir ------
cat > "$work/bin/launchctl" <<'STUB'
#!/usr/bin/env bash
state="${STUB_LAUNCHD_STATE:?}"
printf '%s\n' "$*" >> "$state/calls.log"
case "$1" in
  print) [ -f "$state/loaded/${2##*/}" ] ;;
  bootout)
    l="${2##*/}"
    [ -f "$state/loaded/$l" ] || { echo "Boot-out failed: 3: No such process" >&2; exit 3; }
    rm -f "$state/loaded/$l" ;;
  bootstrap)
    l="$(basename "$3" .plist)"
    [ -f "$3" ] || { echo "Bootstrap failed: 2: No such file" >&2; exit 2; }
    if [ "${STUB_FAIL_BOOTSTRAP:-}" = "$l" ] || [ -f "$state/loaded/$l" ]; then
      echo "Bootstrap failed: 5: Input/output error" >&2; exit 5
    fi
    : > "$state/loaded/$l" ;;
  list) for f in "$state"/loaded/*; do [ -e "$f" ] && printf -- '-\t0\t%s\n' "${f##*/}"; done; true ;;
  *) exit 64 ;;
esac
STUB
chmod +x "$work/bin/launchctl"
is_loaded() { [ -f "$state/loaded/$1" ]; }
not_loaded() { [ ! -f "$state/loaded/$1" ]; }

# --- synthetic omp files, old job and data repo --------------------------------
cat > "$work/original.yml" <<'YML'
# Synthetic omp models.yml for scripts/test-cutover.sh. Fake providers and keys only.
providers:
  easycliproxy:
    baseUrl: http://127.0.0.1:8317/v1
    apiKey: sk-test-0000000000000000cutover # gitleaks:allow
    discovery:
      type: openai-models-list
  dsh:
    baseUrl: http://127.0.0.1:8326/v1
    apiKey: sk-test-1111111111111111cutover # gitleaks:allow
YML
cp "$work/original.yml" "$models"
chmod 600 "$models"
printf 'modelRoles:\n  default: easycliproxy/a/b\n' > "$agent/config.yml"
cat > "$agents/dev.blyzer.llm-tierbridge.sync.plist" <<'PL'
<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict><key>Label</key><string>dev.blyzer.llm-tierbridge.sync</string></dict></plist>
PL
cat > "$old_support/sync-launchd.sh" <<SH
#!/bin/sh
PATH='/opt/homebrew/bin:/usr/bin:/bin'
export PATH
load_keychain 'FAKE_GATEWAY_KEY'
exec '/nonexistent/tierbridge' sync run --data-repo '$data' --tools-dir '/nonexistent/tools'
SH
: > "$state/loaded/dev.blyzer.llm-tierbridge.sync"

overrides() { printf 'providers:\n  easycliproxy:\n    modelOverrides:\n      %s:\n        contextWindow: 4096\n' "$1" > "$data/overrides/omp.yml"; }
git -C "$data" init -q -b main
printf '{"version": 1, "sources": {}}\n' > "$data/sync-state.json"
overrides a/b
git -C "$data" add -A
git -C "$data" -c user.name=t -c user.email=t@t.invalid commit -q -m init

run() {
  HOME="$fake_home" LAUNCHCTL="$work/bin/launchctl" STUB_LAUNCHD_STATE="$state" TW_UID=4242 \
    TW_SYNC_BIN="${STUB_TW_SYNC:-$tw_sync}" TW_TOOLS_DIR="$work/tools" "$cutover" "$@"
}
backups() { find "$agent" -maxdepth 1 -name 'models.yml.pre-cutover-*.bak' | wc -l | tr -d ' '; }

# --- dry-run --------------------------------------------------------------------
before="$(shasum -a 256 "$models")"
out="$(run 2>&1)"
check "dry-run: default, models.yml unchanged" test "$before" = "$(shasum -a 256 "$models")"
check "dry-run: no backup, no new plist" test "$(backups)" -eq 0 -a ! -e "$agents/dev.tierwarden.sync.plist"
check "dry-run: no launchctl call" test ! -s "$state/calls.log"
check "dry-run: names the data repo read from the old wrapper" grep -qF "data repo: $data" <<<"$out"
check "rejects unknown flags" bash -c '! "$0" --aply >/dev/null 2>&1' "$cutover"

# --- success path -------------------------------------------------------------
rc=0; run --apply >"$work/apply.out" 2>&1 || rc=$?
check "apply: exit 0" test "$rc" -eq 0
backup="$(cat "$fake_home/Library/Application Support/tierwarden/cutover-backup")"
check "apply: timestamped backup equals the original" cmp -s "$work/original.yml" "$backup"
check "apply: live file has the managed overrides" grep -q 'tierbridge-managed modelOverrides' "$models"
check "apply: live file has a/b" grep -q 'a/b:' "$models"
check "apply: file mode preserved (600)" test "$(stat -f '%Lp' "$models")" = 600
check "apply: old job unloaded" not_loaded dev.blyzer.llm-tierbridge.sync
check "apply: new job loaded" is_loaded dev.tierwarden.sync
check "apply: launchctl used domain gui/4242" grep -q '^bootout gui/4242/dev.blyzer.llm-tierbridge.sync$' "$state/calls.log"
newp="$agents/dev.tierwarden.sync.plist"
check "apply: new plist lints" bash -c 'plutil -lint "$0" >/dev/null' "$newp"
check "apply: new plist points at the synthetic HOME" grep -qF "$fake_home/Library/Logs/tierwarden/sync.out.log" "$newp"
check "apply: new plist keeps the 06:00 schedule" bash -c 'plutil -extract StartCalendarInterval.Hour raw "$0" | grep -qx 6' "$newp"
wrapper="$fake_home/Library/Application Support/tierwarden/sync-launchd.sh"
check "apply: wrapper runs tw-sync on the old data repo" grep -qF "sync run --data-repo '$data'" "$wrapper"
check "apply: wrapper reuses the tierbridge cache" grep -qF "TW_CACHE_DIR='$fake_home/.cache/llm-tierbridge'" "$wrapper"
check "apply: wrapper loads the old Keychain variables" grep -qx "load_keychain 'FAKE_GATEWAY_KEY'" "$wrapper"
check "apply: wrapper is valid sh" sh -n "$wrapper"
cp "$models" "$work/applied.yml"

# --- revert -----------------------------------------------------------------
rc=0; run --revert >"$work/revert.out" 2>&1 || rc=$?
check "revert: exit 0" test "$rc" -eq 0
check "revert: original bytes restored" cmp -s "$work/original.yml" "$models"
check "revert: old job loaded" is_loaded dev.blyzer.llm-tierbridge.sync
check "revert: new job unloaded" not_loaded dev.tierwarden.sync
check "revert: new plist removed" test ! -e "$newp"

# --- forced validation failure: the new overrides drop a/b, which config.yml uses
cp "$work/applied.yml" "$models"
overrides c/d
git -C "$data" -c user.name=t -c user.email=t@t.invalid commit -q -am drop-a-b
rc=0; run --apply >"$work/fail.out" 2>&1 || rc=$?
check "validation failure: exit non-zero" test "$rc" -ne 0
check "validation failure: reason printed" grep -q 'tw-sync validate rejected the candidate' "$work/fail.out"
check "validation failure: live file restored (unchanged)" cmp -s "$work/applied.yml" "$models"
check "validation failure: backup written" cmp -s "$work/applied.yml" "$(cat "$fake_home/Library/Application Support/tierwarden/cutover-backup")"
check "validation failure: old job reloaded" is_loaded dev.blyzer.llm-tierbridge.sync
check "validation failure: new job not loaded" not_loaded dev.tierwarden.sync
check "validation failure: no new plist" test ! -e "$newp"

# --- forced failure after the live write: the new job will not load ------------
cp "$work/original.yml" "$models"
rc=0; STUB_FAIL_BOOTSTRAP=dev.tierwarden.sync run --apply >"$work/fail2.out" 2>&1 || rc=$?
check "load failure: exit non-zero" test "$rc" -ne 0
check "load failure: reason printed" grep -q 'could not load dev.tierwarden.sync' "$work/fail2.out"
check "load failure: written live file rolled back" cmp -s "$work/original.yml" "$models"
check "load failure: old job reloaded" is_loaded dev.blyzer.llm-tierbridge.sync
check "load failure: no new plist" test ! -e "$newp"

# --- refusals -------------------------------------------------------------------
rc=0; STUB_TW_SYNC="$work/missing" run --apply >/dev/null 2>&1 || rc=$?
check "apply: refuses a missing tw-sync before touching anything" test "$rc" -ne 0 -a "$(backups)" -eq 3
check "apply: refusal left the old job loaded" is_loaded dev.blyzer.llm-tierbridge.sync

# --- shellcheck ------------------------------------------------------------------
if command -v shellcheck >/dev/null 2>&1; then
  check "shellcheck clean" shellcheck -x "$cutover" "$here/test-cutover.sh"
else
  printf 'skip shellcheck (not installed)\n'
fi

# --- nothing live changed --------------------------------------------------------
if [ -n "$real_sha" ]; then
  check "real models.yml sha256 unchanged" test "$real_sha" = "$(shasum -a 256 "$real_models")"
fi
check "real launchctl tierbridge/tierwarden jobs unchanged" test "$real_jobs_before" = "$(real_jobs)"

printf '\n%d passed, %d failed\n' "$pass" "$fail"
[ "$fail" -eq 0 ]
