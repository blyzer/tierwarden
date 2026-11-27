#!/usr/bin/env bash
# F0 live gates, read-only: CPA and tierwarden health, /v1/models byte compare via
# both ports, optional TTFT sample. Only GET requests, plus (with --ttft-model) tiny
# streaming chat completions; never the management API, never a config change.
# Default is --dry-run (print the plan). --run executes the checks. --apply is refused.
set -euo pipefail
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
# shellcheck source-path=SCRIPTDIR source=lib/ops-common.sh
. "$here/lib/ops-common.sh"

usage() {
  cat <<USAGE
usage: $(basename "$0") [--dry-run | --run] [options]
  --cpa HOST:PORT        CLIProxyAPI (default 127.0.0.1:$TW_CPA_PORT)
  --proxy HOST:PORT      tierwarden (default 127.0.0.1:$TW_PROXY_PORT)
  --api-key-env VAR      env var holding the CPA API key (default CPA_API_KEY)
  --models-file PATH     else read the apiKey of the provider whose baseUrl is the CPA or proxy port
                         (default \$HOME/.omp/agent/models.yml; read, never written)
  --ttft-model MODEL     also sample time to first SSE data line on both ports (inference, costs tokens)
  --ttft-samples N       samples per port (default 5)
  --run                  execute the checks (default is --dry-run)
USAGE
}

run=0
cpa="127.0.0.1:$TW_CPA_PORT"
proxy="127.0.0.1:$TW_PROXY_PORT"
key_env=CPA_API_KEY
models_file=""
ttft_model=""
samples=5
while [ $# -gt 0 ]; do
  case "$1" in
    --run) run=1 ;;
    --dry-run) run=0 ;;
    --apply) die "live-gates is read-only; there is nothing to apply (use --run)" ;;
    --cpa) cpa="${2:?}"; shift ;;
    --proxy) proxy="${2:?}"; shift ;;
    --api-key-env) key_env="${2:?}"; shift ;;
    --models-file) models_file="${2:?}"; shift ;;
    --ttft-model) ttft_model="${2:?}"; shift ;;
    --ttft-samples) samples="${2:?}"; shift ;;
    -h|--help) usage; exit 0 ;;
    *) usage >&2; die "unknown argument: $1" ;;
  esac
  shift
done
[ -n "$models_file" ] || models_file="$(default_models_file)"

if [ "$run" -eq 0 ]; then
  note "dry-run: would GET http://$cpa/healthz and http://$proxy/healthz (expect 200 on both)"
  note "dry-run: would GET /v1/models on both ports with the CPA key and compare bodies byte for byte"
  if [ -n "$ttft_model" ]; then
    note "dry-run: would POST $samples streaming /v1/chat/completions (model $ttft_model, max_tokens 1) per port and report TTFT p50/max"
  else
    note "dry-run: TTFT skipped (pass --ttft-model MODEL)"
  fi
  note "dry-run: no request sent; pass --run to execute (still read-only)"
  exit 0
fi

work="$(mktemp -d "${TMPDIR:-/tmp}/tw-gates.XXXXXX")"
chmod 700 "$work"
trap 'rm -rf "$work"' EXIT

# API key goes into a 0600 curl config file, never argv or output.
key="${!key_env:-}"
if [ -z "$key" ] && [ -f "$models_file" ]; then
  key="$(TW_PORT="${cpa##*:}" TW_PROXY="${proxy##*:}" ruby -ryaml -e '
    y = Psych.respond_to?(:unsafe_load_file) ? Psych.unsafe_load_file(ARGV[0]) : Psych.load_file(ARGV[0])
    (y["providers"] || {}).each_value do |p|
      next unless p.is_a?(Hash) && p["baseUrl"].to_s =~ %r{://(127\.0\.0\.1|localhost):(#{ENV["TW_PORT"]}|#{ENV["TW_PROXY"]})(/|$)}
      k = p["apiKey"].to_s
      k = ENV.fetch(k, "") if k =~ /\A[A-Z_][A-Z0-9_]*\z/  # omp treats an all-caps value as an env var name
      print k; break
    end' "$models_file" 2>/dev/null || true)"
fi
auth="$work/auth.curl"
( umask 077; : > "$auth"; [ -z "$key" ] || printf 'header = "Authorization: Bearer %s"\n' "$key" > "$auth" )
unset key

fails=0
gate() { if [ "$1" = ok ]; then printf 'PASS %s\n' "$2"; else printf 'FAIL %s\n' "$2"; fails=$((fails + 1)); fi; }

# GET only; anything under a management prefix is refused.
get() { # get HOSTPORT PATH OUTFILE -> prints HTTP status
  case "$2" in */manage*) die "refusing management path $2" ;; esac
  local code
  : > "$3"
  code="$(curl -sS -m 20 -K "$auth" -o "$3" -w '%{http_code}' "http://$1$2" 2>/dev/null || true)"
  printf '%s' "${code:-000}"
}

for target in "$cpa" "$proxy"; do
  code="$(get "$target" /healthz "$work/h")"
  if [ "$code" = 200 ]; then gate ok "health $target (200)"; else gate fail "health $target ($code)"; fi
done

c1="$(get "$cpa" /v1/models "$work/m.cpa")"
c2="$(get "$proxy" /v1/models "$work/m.proxy")"
if [ "$c1" = 200 ] && [ "$c2" = 200 ] && cmp -s "$work/m.cpa" "$work/m.proxy"; then
  gate ok "/v1/models identical via both ports ($(wc -c < "$work/m.cpa" | tr -d ' ') bytes, sha256 $(shasum -a 256 < "$work/m.cpa" | cut -c1-12))"
else
  gate fail "/v1/models differ or failed (cpa $c1, proxy $c2, $(wc -c < "$work/m.cpa" | tr -d ' ') vs $(wc -c < "$work/m.proxy" | tr -d ' ') bytes)"
fi

ttft() { # ttft HOSTPORT -> seconds to first SSE data line
  local body
  body="$(printf '{"model":"%s","stream":true,"max_tokens":1,"messages":[{"role":"user","content":"ping"}]}' "$ttft_model")"
  perl -MTime::HiRes=time -e '
    my $t0 = time; open(my $c, "-|", @ARGV) or exit 1;
    while (<$c>) { if (/^data:/) { printf "%.4f\n", time - $t0; close $c; exit 0 } }
    print "nan\n"' \
    curl -sS -N -m 60 -K "$auth" -H 'Content-Type: application/json' -d "$body" "http://$1/v1/chat/completions"
}
if [ -n "$ttft_model" ]; then
  for target in "$cpa" "$proxy"; do
    : > "$work/t.$target"
    for _ in $(seq "$samples"); do ttft "$target" >> "$work/t.$target"; done
  done
  stats() { sort -n "$1" | awk '$1!="nan"{a[n++]=$1} END{if(!n){print "nan nan"; exit} printf "%.1f %.1f\n", a[int((n-1)/2)]*1000, a[n-1]*1000}'; }
  read -r cp50 cmax < <(stats "$work/t.$cpa")
  read -r pp50 pmax < <(stats "$work/t.$proxy")
  printf 'TTFT ms  cpa p50 %s max %s | tierwarden p50 %s max %s | delta p50 %s\n' \
    "$cp50" "$cmax" "$pp50" "$pmax" "$(awk -v a="$pp50" -v b="$cp50" 'BEGIN{printf "%+.1f", a-b}')"
  note "TTFT gate (+<=5 ms p95) needs many samples; this is a spot check"
fi

[ "$fails" -eq 0 ]
