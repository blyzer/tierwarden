#!/usr/bin/env bash
# Checks run before every commit: no secrets (gitleaks) and no private model ids (tools/private-ids.py).
# The private-id check needs the private rosters; set TIERBRIDGE_LOCAL_FIXTURES or keep them in local-fixtures/.
# Install as a hook: ln -sf ../../scripts/check-public.sh .git/hooks/pre-commit
set -euo pipefail
root="$(git rev-parse --show-toplevel)"
cd "$root"

gitleaks git --no-banner --redact --staged . >/dev/null 2>&1 || {
  echo "check-public: gitleaks found a possible secret in the staged changes" >&2
  gitleaks git --no-banner --redact --staged . >&2 || true
  exit 1
}

local_dir="${TIERBRIDGE_LOCAL_FIXTURES:-$root/local-fixtures}"
if [[ -d "$local_dir" ]]; then
  python3 tools/private-ids.py --local "$local_dir" --hits >&2 || {
    echo "check-public: private model ids in tracked files (see above)" >&2
    exit 1
  }
else
  echo "check-public: private rosters not found ($local_dir); private-id check skipped" >&2
fi
