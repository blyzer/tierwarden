#!/usr/bin/env bash
# shellcheck disable=SC2016  # bash -c bodies use positional args on purpose
# Self-contained checks for the ops scripts (no bats). Everything runs against a
# synthetic models.yml in a throwaway HOME; the real ~/.omp/agent/models.yml is
# never read for content, and its mtime is checked to be unchanged at the end.
set -euo pipefail
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
real_home="${HOME:?HOME unset}"
real_models="$real_home/.omp/agent/models.yml"
fixture="$here/fixtures/models.yml"

pass=0
fail=0
ok() { pass=$((pass + 1)); printf 'ok   %s\n' "$1"; }
bad() { fail=$((fail + 1)); printf 'FAIL %s\n' "$1"; }
check() { local name="$1"; shift; if "$@"; then ok "$name"; else bad "$name"; fi; }
mtime() { stat -f '%m' "$1"; }

real_mtime=""
[ -f "$real_models" ] && real_mtime="$(mtime "$real_models")"

work="$(mktemp -d "${TMPDIR:-/tmp}/tw-test-ops.XXXXXX")"
trap 'rm -rf "$work"' EXIT
fake_home="$work/home"
mkdir -p "$fake_home/.omp/agent"
models="$fake_home/.omp/agent/models.yml"
cp "$fixture" "$models"
chmod 600 "$models"

# Every --apply below runs with HOME pointing at the throwaway tree.
run() { HOME="$fake_home" "$@"; }
[ "$(cd "$fake_home" && pwd -P)" != "$(cd "$real_home" && pwd -P)" ] || { echo "fake HOME is real HOME" >&2; exit 1; }

# --- switch-omp.sh -----------------------------------------------------------
before="$(shasum "$models")"
run "$here/switch-omp.sh" >/dev/null 2>&1
check "switch: dry-run is the default and writes nothing" test "$before" = "$(shasum "$models")"
check "switch: dry-run leaves no backup" test -z "$(find "$fake_home/.omp/agent" -name '*.bak-tierwarden-*')"

run "$here/switch-omp.sh" --apply >/dev/null 2>"$work/switch.err"
backup="$(find "$fake_home/.omp/agent" -name 'models.yml.bak-tierwarden-*' | head -n 1)"
check "switch: --apply writes a timestamped backup" test -n "$backup"
check "switch: backup is byte-identical to the original" cmp -s "$fixture" "$backup"
check "switch: three local base URLs now on :8318" test "$(grep -c ':8318' "$models")" -eq 3
check "switch: no local baseUrl left on :8317" test "$(grep -Ec 'baseUrl: .*(127\.0\.0\.1|localhost):8317([/"'\'']|$)' "$models")" -eq 0
check "switch: only the three baseUrl lines changed" test "$(diff "$fixture" "$models" | grep -c '^>')" -eq 3
check "switch: comment, docsUrl, :83170 and remote host untouched" \
  grep -q 'comment mentioning http://127.0.0.1:8317/v1' "$models"
check "switch: docsUrl untouched" grep -q 'docsUrl: http://127.0.0.1:8317/v1' "$models"
check "switch: :83170 untouched" grep -q '127.0.0.1:83170/v1' "$models"
check "switch: remote :8317 untouched" grep -q 'api.example.invalid:8317' "$models"
check "switch: result parses as YAML" ruby -ryaml -e 'Psych.respond_to?(:unsafe_load_file) ? Psych.unsafe_load_file(ARGV[0]) : Psych.load_file(ARGV[0])' "$models"
check "switch: file mode preserved (600)" test "$(stat -f '%Lp' "$models")" = 600
run "$here/switch-omp.sh" --apply >/dev/null 2>&1
check "switch: second --apply is a no-op (no new backup)" \
  test "$(find "$fake_home/.omp/agent" -name 'models.yml.bak-tierwarden-*' | wc -l | tr -d ' ')" -eq 1

# --- rollback.sh (rewrite) ---------------------------------------------------
switched="$(shasum "$models")"
run "$here/rollback.sh" >/dev/null 2>&1
check "rollback: dry-run is the default and writes nothing" test "$switched" = "$(shasum "$models")"
out="$(run "$here/rollback.sh" --apply 2>/dev/null)"
elapsed="$(printf '%s\n' "$out" | sed -n 's/^rollback elapsed: \([0-9.]*\) s.*/\1/p')"
check "rollback: reports elapsed time" test -n "$elapsed"
check "rollback: elapsed <= 60 s ($elapsed s)" perl -e 'exit($ARGV[0] <= 60 ? 0 : 1)' "${elapsed:-999}"
check "rollback: rewrite restores the original bytes" cmp -s "$fixture" "$models"

# --- rollback.sh (from backup), with tierwarden assumed down -----------------
run "$here/switch-omp.sh" --apply >/dev/null 2>&1
printf '# edited after switch\n' >> "$models"
out2="$(run "$here/rollback.sh" --apply --from-backup latest 2>/dev/null)"
check "rollback --from-backup latest: restores the backup" cmp -s "$fixture" "$models"
check "rollback --from-backup: reports elapsed time" grep -q '^rollback elapsed:' <<<"$out2"

# --- refusal paths ------------------------------------------------------------
printf 'providers:\n  x: [unclosed\n' > "$work/broken.yml"
cp "$work/broken.yml" "$work/broken.orig"
check "switch: refuses invalid YAML input" bash -c '! "$0" --apply --file "$1" >/dev/null 2>&1' "$here/switch-omp.sh" "$work/broken.yml"
check "switch: invalid YAML input left unchanged" cmp -s "$work/broken.orig" "$work/broken.yml"
check "switch: rejects unknown flags" bash -c '! "$0" --aply >/dev/null 2>&1' "$here/switch-omp.sh"

# --- launchd scripts (dry-run only, rendered into the fake HOME) --------------
if [ -x "$here/install-launchd.sh" ]; then
  run "$here/install-launchd.sh" >"$work/install.out" 2>&1
  check "install-launchd: dry-run writes no plist" test ! -e "$fake_home/Library/LaunchAgents"
  check "install-launchd: dry-run renders a plist that lints" bash -c \
    'sed -n "/^<?xml/,/^<\/plist>/p" "$0" > "$1" && plutil -lint "$1" >/dev/null' "$work/install.out" "$work/rendered.plist"
  check "install-launchd: rendered plist has KeepAlive and log dir" bash -c \
    'grep -q "<key>KeepAlive</key>" "$0" && grep -q "Library/Logs/tierwarden/" "$0"' "$work/rendered.plist"
  run "$here/uninstall-launchd.sh" >/dev/null 2>&1
  ok "uninstall-launchd: dry-run exits 0"
fi
if [ -f "$here/../ops/launchd/dev.tierwarden.proxy.plist" ]; then
  check "ops plist template lints" plutil -lint "$here/../ops/launchd/dev.tierwarden.proxy.plist"
fi

# --- u7-count.sh (synthetic sessions) -----------------------------------------
if [ -x "$here/u7-count.sh" ]; then
  s="$work/sessions/-proj-"
  mkdir -p "$s/sub"
  cat > "$s/a.jsonl" <<'JSONL'
{"type":"session","id":"x","timestamp":"2026-11-20T00:00:00.000Z"}
{"type":"model_change","id":"1","timestamp":"2026-11-20T01:00:00.000Z","model":"a/b","resolvedModelIsFallback":false}
{"type":"model_change","id":"2","timestamp":"2026-11-20T02:00:00.000Z","model":"c/d","role":"fallback","resolvedModelIsFallback":true,"fallback":{"from":"a/b","trigger":"request-error","reason":"429 too many"}}
{"type":"model_change","id":"3","timestamp":"2026-11-25T02:00:00.000Z","model":"c/d","role":"fallback","resolvedModelIsFallback":true,"fallback":{"from":"a/b","trigger":"usage-preflight","reason":"Usage preflight"}}
{"type":"message","id":"4","timestamp":"2026-11-20T03:00:00.000Z","message":{"content":"model_change reason fallback in text"}}
JSONL
  cat > "$s/sub/b.jsonl" <<'JSONL'
{"type":"model_change","id":"5","timestamp":"2026-11-20T04:00:00.000Z","model":"e/f","reason":"fallback"}
not json at all
JSONL
  touch "$s/a.jsonl" "$s/sub/b.jsonl"
  u7="$("$here/u7-count.sh" --dir "$work/sessions" --since 2026-11-19T00:00:00Z --until 2026-11-21T00:00:00Z 2>/dev/null)"
  check "u7-count: 2 fallback changes of 3 in window" grep -q '^fallback_model_changes 2$' <<<"$u7"
  check "u7-count: 3 model_change total in window" grep -q '^model_changes 3$' <<<"$u7"
  u7b="$("$here/u7-count.sh" --dir "$work/sessions" --since 2026-11-19T00:00:00Z --until 2026-11-30T00:00:00Z 2>/dev/null)"
  check "u7-count: wider window counts 3 fallback" grep -q '^fallback_model_changes 3$' <<<"$u7b"
fi

# --- live-gates.sh (plan only; never contacts anything in tests) --------------
if [ -x "$here/live-gates.sh" ]; then
  check "live-gates: default dry-run prints plan without network" bash -c \
    '"$0" --cpa 127.0.0.1:9 --proxy 127.0.0.1:9 2>&1 | grep -q "dry-run"' "$here/live-gates.sh"
  check "live-gates: refuses --apply (read-only)" bash -c '! "$0" --apply >/dev/null 2>&1' "$here/live-gates.sh"
  check "live-gates: no management API path in script" bash -c '! grep -q "v0/management" "$0"' "$here/live-gates.sh"
fi

# --- shellcheck ---------------------------------------------------------------
if command -v shellcheck >/dev/null 2>&1; then
  check "shellcheck clean" shellcheck -x "$here"/*.sh "$here"/lib/*.sh
else
  printf 'skip shellcheck (not installed)\n'
fi

# --- the live file was not touched --------------------------------------------
if [ -n "$real_mtime" ]; then
  check "real ~/.omp/agent/models.yml mtime unchanged" test "$real_mtime" = "$(mtime "$real_models")"
fi

printf '\n%d passed, %d failed; rollback elapsed %s s\n' "$pass" "$fail" "${elapsed:-?}"
[ "$fail" -eq 0 ]
