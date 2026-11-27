#!/usr/bin/env bash
# D01 U7: count omp `model_change` entries that are fallbacks, in a time window.
# A change counts as fallback when role == "fallback", it carries a `fallback`
# object (from/trigger/reason), or (older format) reason == "fallback".
# Read-only: it only reads session .jsonl files; --apply is refused.
set -euo pipefail
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
# shellcheck source-path=SCRIPTDIR source=lib/ops-common.sh
. "$here/lib/ops-common.sh"

usage() {
  cat <<USAGE
usage: $(basename "$0") [--dir DIR] [--since TIME] [--until TIME]
  --dir DIR     omp sessions root (default: \$HOME/.omp/agent/sessions)
  --since TIME  ISO 8601 (2026-11-20, 2026-11-20T10:00:00Z) or relative (7d, 12h, 30m); default 7d
  --until TIME  same formats; default now
Prints key/value lines: window, files_scanned, model_changes, fallback_model_changes, by_trigger.
USAGE
}

dir="${HOME:?HOME unset}/.omp/agent/sessions"
since=7d
until=now
while [ $# -gt 0 ]; do
  case "$1" in
    --dir) dir="${2:?--dir needs a path}"; shift ;;
    --since) since="${2:?--since needs a time}"; shift ;;
    --until) until="${2:?--until needs a time}"; shift ;;
    --dry-run) ;;
    --apply) die "u7-count is read-only; there is nothing to apply" ;;
    -h|--help) usage; exit 0 ;;
    *) usage >&2; die "unknown argument: $1" ;;
  esac
  shift
done
[ -d "$dir" ] || die "no such directory: $dir"

exec python3 - "$dir" "$since" "$until" <<'PY'
import collections, datetime as dt, json, os, re, shutil, subprocess, sys

root, since_s, until_s = sys.argv[1:4]
now = dt.datetime.now(dt.timezone.utc)

def when(s):
    m = re.fullmatch(r"(\d+)([smhdw])", s)
    if m:
        unit = {"s": "seconds", "m": "minutes", "h": "hours", "d": "days", "w": "weeks"}[m[2]]
        return now - dt.timedelta(**{unit: int(m[1])})
    if s == "now":
        return now
    t = dt.datetime.fromisoformat(s.replace("Z", "+00:00"))
    return t if t.tzinfo else t.replace(tzinfo=dt.timezone.utc)

try:
    since, until = when(since_s), when(until_s)
except ValueError as e:
    sys.exit(f"error: bad time: {e}")
if since >= until:
    sys.exit("error: --since must be before --until")

# An entry written at time t lives in a file whose mtime is >= t.
files = []
for d, _, names in os.walk(root):
    for n in names:
        if n.endswith(".jsonl"):
            p = os.path.join(d, n)
            try:
                if os.stat(p).st_mtime >= since.timestamp():
                    files.append(p)
            except OSError:
                pass

needle = '"type":"model_change"'
def lines():
    rg = shutil.which("rg")
    for i in range(0, len(files), 200):
        chunk = files[i:i + 200]
        if rg:
            out = subprocess.run([rg, "-N", "--no-filename", "-F", needle, *chunk],
                                 capture_output=True, text=True, errors="replace")
            yield from out.stdout.splitlines()
        else:
            for p in chunk:
                with open(p, errors="replace") as f:
                    yield from (l for l in f if needle in l)

total = fallback = 0
triggers = collections.Counter()
for line in lines():
    try:
        o = json.loads(line)
    except ValueError:
        continue
    if o.get("type") != "model_change":
        continue
    try:
        t = dt.datetime.fromisoformat(str(o.get("timestamp", "")).replace("Z", "+00:00"))
    except ValueError:
        continue
    if not (since <= t < until):
        continue
    total += 1
    fb = o.get("fallback")
    if o.get("role") == "fallback" or isinstance(fb, dict) or o.get("reason") == "fallback":
        fallback += 1
        triggers[(fb or {}).get("trigger", "unknown") if isinstance(fb, dict) else "unknown"] += 1

print(f"window {since.isoformat()} {until.isoformat()}")
print(f"files_scanned {len(files)}")
print(f"model_changes {total}")
print(f"fallback_model_changes {fallback}")
for k, v in triggers.most_common():
    print(f"by_trigger {k} {v}")
PY
