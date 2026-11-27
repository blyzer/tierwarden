#!/usr/bin/env bash
# shellcheck disable=SC2016  # bash -c bodies use positional args on purpose
# Self-contained checks for scripts/catalog-cutover.sh (no bats). Runs in a synthetic HOME with a
# stub launchctl (state in a temp dir), a stub cargo, the real release tw-sync (built once) and a
# synthetic data repo cloned from a local bare origin. The real ~/.omp/agent/models.yml (sha256) and `launchctl list` entries for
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

# --apply builds tw-sync with `cargo build --release -p tw-sync`; the test builds it once here and
# hands the script a stub cargo, so the real release binary is what gets copied and installed.
release="$repo/target/release/tw-sync"
if [ ! -x "$release" ]; then
  (cd "$repo" && cargo build -q --release -p tw-sync) || { echo "cannot build tw-sync" >&2; exit 1; }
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
gitc() { git -C "$data" -c user.name=t -c user.email=t@t.invalid "$@"; }
git init -q --bare -b main "$work/origin.git"
git -C "$data" init -q -b main
git -C "$data" remote add origin "$work/origin.git"
printf '{"version": 1, "sources": {}}\n' > "$data/sync-state.json"
overrides a/b
git -C "$data" add -A
gitc commit -q -m init
git -C "$data" push -q -u origin main

# --- stub cargo: logs its arguments; the release binary already exists ---------
cat > "$work/bin/cargo" <<'STUB'
#!/usr/bin/env bash
printf '%s\n' "$*" >> "${STUB_LAUNCHD_STATE:?}/cargo.log"
[ -z "${STUB_CARGO_FAIL:-}" ] || { echo "error: could not compile" >&2; exit 101; }
STUB
chmod +x "$work/bin/cargo"

run() {
  HOME="$fake_home" LAUNCHCTL="$work/bin/launchctl" STUB_LAUNCHD_STATE="$state" TW_UID=4242 \
    CARGO="$work/bin/cargo" TW_DIST_DIR="$work/dist" TW_TOOLS_DIR="$work/tools" "$cutover" "$@"
}
bin="$fake_home/.local/bin/tw-sync"
wrapper="$fake_home/Library/Application Support/tierwarden/sync-launchd.sh"
newp="$agents/dev.tierwarden.sync.plist"
cargo_calls() { [ -f "$state/cargo.log" ] && wc -l < "$state/cargo.log" | tr -d ' ' || echo 0; }
backups() { find "$agent" -maxdepth 1 -name 'models.yml.pre-cutover-*.bak' | wc -l | tr -d ' '; }

# --- dry-run --------------------------------------------------------------------
before="$(shasum -a 256 "$models")"
out="$(run 2>&1)"
check "dry-run: default, models.yml unchanged" test "$before" = "$(shasum -a 256 "$models")"
check "dry-run: no backup, no new plist" test "$(backups)" -eq 0 -a ! -e "$agents/dev.tierwarden.sync.plist"
check "dry-run: no launchctl call" test ! -s "$state/calls.log"
check "dry-run: no build, nothing installed" test "$(cargo_calls)" -eq 0 -a ! -e "$bin" -a ! -e "$work/dist/tw-sync"
check "dry-run: names the data repo read from the old wrapper" grep -qF "data repo: $data" <<<"$out"
check "rejects unknown flags" bash -c '! "$0" --aply >/dev/null 2>&1' "$cutover"

# --- success path -------------------------------------------------------------
rc=0; run --apply >"$work/apply.out" 2>&1 || rc=$?
check "apply: exit 0" test "$rc" -eq 0
state_file="$fake_home/Library/Application Support/tierwarden/cutover-state"
backup="$(sed -n 's/^backup=//p' "$state_file")"
check "apply: ran cargo build --release -p tw-sync" grep -qx 'build --release -p tw-sync' "$state/cargo.log"
check "apply: copied the release build to dist/tw-sync" cmp -s "$release" "$work/dist/tw-sync"
check "apply: installed ~/.local/bin/tw-sync" cmp -s "$release" "$bin"
check "apply: installed binary is executable" test -x "$bin"
check "apply: timestamped backup equals the original" cmp -s "$work/original.yml" "$backup"
check "apply: live file has the managed overrides" grep -q 'tierbridge-managed modelOverrides' "$models"
check "apply: live file has a/b" grep -q 'a/b:' "$models"
check "apply: file mode preserved (600)" test "$(stat -f '%Lp' "$models")" = 600
check "apply: old job unloaded" not_loaded dev.blyzer.llm-tierbridge.sync
check "apply: new job loaded" is_loaded dev.tierwarden.sync
check "apply: launchctl used domain gui/4242" grep -q '^bootout gui/4242/dev.blyzer.llm-tierbridge.sync$' "$state/calls.log"
check "apply: new plist lints" bash -c 'plutil -lint "$0" >/dev/null' "$newp"
check "apply: new plist points at the synthetic HOME" grep -qF "$fake_home/Library/Logs/tierwarden/sync.out.log" "$newp"
check "apply: new plist keeps the 06:00 schedule" bash -c 'plutil -extract StartCalendarInterval.Hour raw "$0" | grep -qx 6' "$newp"
check "apply: wrapper runs the installed tw-sync on the old data repo" grep -qF "exec '$bin' sync run --data-repo '$data'" "$wrapper"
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
check "revert: new wrapper removed" test ! -e "$wrapper"
check "revert: installed tw-sync removed" test ! -e "$bin"
check "revert: logs kept" test -d "$fake_home/Library/Logs/tierwarden"

# --- forced validation failure: the new overrides drop a/b, which config.yml uses
cp "$work/applied.yml" "$models"
overrides c/d
gitc commit -q -am drop-a-b
git -C "$data" push -q origin main
rc=0; run --apply >"$work/fail.out" 2>&1 || rc=$?
check "validation failure: exit non-zero" test "$rc" -ne 0
check "validation failure: reason printed" grep -q 'tw-sync validate rejected the candidate' "$work/fail.out"
check "validation failure: live file restored (unchanged)" cmp -s "$work/applied.yml" "$models"
check "validation failure: backup kept" test "$(backups)" -eq 2
check "validation failure: installed tw-sync removed" test ! -e "$bin"
check "validation failure: no wrapper left" test ! -e "$wrapper"
check "validation failure: old job reloaded" is_loaded dev.blyzer.llm-tierbridge.sync
check "validation failure: new job not loaded" not_loaded dev.tierwarden.sync
check "validation failure: no new plist" test ! -e "$newp"

# --- forced failure after the live write: the new job will not load ------------
cp "$work/original.yml" "$models"
printf '#!/bin/sh\necho previous tw-sync\n' > "$bin"; chmod 755 "$bin"; cp "$bin" "$work/prev-tw-sync"
rc=0; STUB_FAIL_BOOTSTRAP=dev.tierwarden.sync run --apply >"$work/fail2.out" 2>&1 || rc=$?
check "load failure: exit non-zero" test "$rc" -ne 0
check "load failure: reason printed" grep -q 'could not load dev.tierwarden.sync' "$work/fail2.out"
check "load failure: written live file rolled back" cmp -s "$work/original.yml" "$models"
check "load failure: old job reloaded" is_loaded dev.blyzer.llm-tierbridge.sync
check "load failure: no new plist" test ! -e "$newp"
check "load failure: previous tw-sync put back" cmp -s "$work/prev-tw-sync" "$bin"
rm -f "$bin"

# --- refusals before anything live is touched: build failure, dirty or unreachable data repo
cp "$work/original.yml" "$models"
untouched() {
  [ "$(backups)" -eq "$1" ] && cmp -s "$work/original.yml" "$models" && [ ! -e "$bin" ] &&
    [ -f "$state/loaded/dev.blyzer.llm-tierbridge.sync" ] && [ ! -e "$newp" ] &&
    ! grep -q '^bootout ' <(tail -n +"$2" "$state/calls.log")
}
n="$(backups)"; mark=$(( $(wc -l < "$state/calls.log") + 1 ))
rc=0; STUB_CARGO_FAIL=1 run --apply >"$work/r1.out" 2>&1 || rc=$?
check "build failure: exit non-zero" test "$rc" -ne 0
check "build failure: reason printed" grep -q 'cargo build --release -p tw-sync failed' "$work/r1.out"
check "build failure: nothing touched" untouched "$n" "$mark"

: > "$data/stray.txt"
calls="$(cargo_calls)"
rc=0; run --apply >"$work/r2.out" 2>&1 || rc=$?
check "dirty data repo: exit non-zero" test "$rc" -ne 0
check "dirty data repo: reason printed" grep -q 'uncommitted changes' "$work/r2.out"
check "dirty data repo: aborted before the build" test "$(cargo_calls)" -eq "$calls"
check "dirty data repo: nothing touched" untouched "$n" "$mark"
rm -f "$data/stray.txt"

git -C "$data" remote set-url origin "$work/missing.git"
rc=0; run --apply >"$work/r3.out" 2>&1 || rc=$?
check "unreachable origin: exit non-zero" test "$rc" -ne 0
check "unreachable origin: reason printed" grep -q 'origin is not reachable' "$work/r3.out"
check "unreachable origin: aborted before the build" test "$(cargo_calls)" -eq "$calls"
check "unreachable origin: nothing touched" untouched "$n" "$mark"
git -C "$data" remote set-url origin "$work/origin.git"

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
