# shellcheck shell=bash
# Shared helpers for tierwarden ops scripts. Sourced, never executed.

export TW_CPA_PORT=8317
export TW_PROXY_PORT=8318

die() { printf 'error: %s\n' "$*" >&2; exit 1; }
note() { printf '%s\n' "$*" >&2; }

# Wall clock with sub-second resolution (macOS date has no %N).
now() { perl -MTime::HiRes=time -e 'printf "%.3f\n", time'; }

# yaml_valid FILE: parse FILE with Ruby's bundled Psych (no gems needed).
yaml_valid() {
  ruby -ryaml -e '
    f = ARGV[0]
    Psych.respond_to?(:unsafe_load_file) ? Psych.unsafe_load_file(f) : Psych.load_file(f)
  ' "$1" 2>/dev/null
}

# rewrite_base_urls FROM_PORT TO_PORT IN OUT
# Rewrites only base-URL keys (baseUrl / baseURL / base_url) whose host is
# 127.0.0.1 or localhost on FROM_PORT. Every other byte is copied unchanged.
rewrite_base_urls() {
  TW_FROM="$1" TW_TO="$2" perl -pe '
    s{^(\s*-?\s*["\x27]?base_?ur[li]["\x27]?\s*:\s*["\x27]?https?://(?:127\.0\.0\.1|localhost)):$ENV{TW_FROM}(?=[/"\x27\s#]|$)}{$1:$ENV{TW_TO}}i
  ' "$3" > "$4"
}

# count_base_urls PORT FILE: number of local base-URL lines on PORT.
count_base_urls() {
  perl -ne '$n++ if m{^\s*-?\s*["\x27]?base_?ur[li]["\x27]?\s*:\s*["\x27]?https?://(?:127\.0\.0\.1|localhost):'"$1"'(?=[/"\x27\s#]|$)}i; END { print $n // 0, "\n" }' "$2"
}

default_models_file() { printf '%s/.omp/agent/models.yml\n' "${HOME:?HOME unset}"; }
