# Slice 6 phase 1 — REPORT: DONE `f4a1b61`

Repo `~/repositories/llm-tierbridge`, branch main, **not pushed**. The tree is clean. Everything below was built and run for this slice; scratch evidence is in `local://slice6-acceptance-notes.md`.

## Commits (oldest first, on top of `95dccc5`)
| hash | what |
|---|---|
| `f91141a` | `tierbridge export cpa-router` (Rust) |
| `8ef18aa` | Go plugin skeleton + ModelRouter (`plugins/cpa-tierbridge/`) |
| `c2f5e19` | plugin reads the real `tierbridge-router/1` file |
| `e345f19` | scratch-CPA acceptance script |
| `822c242` | UsagePlugin accounting, budget, cooldown, persistence, management API |
| `e1f496e` | Spanish README section (end of root README) + plugin README |
| `2d41078` | acceptance covers management, usage match, cooldown, persistence |
| `36ec37b` | plugin flushes state on `plugin.quiesce` and the C shutdown hook, 1 s debounce |
| `67a24a4` | acceptance: `KILL_WAIT` for the shutdown-flush check |
| `f4a1b61` | plugin README: shutdown flush verified in the scratch run |

## Gates (run by me on the final tree)
- Rust: `cargo fmt --all -- --check` OK, `cargo clippy --workspace --all-targets -D warnings` clean, `cargo test --workspace` 224 passed / 0 failed.
- Go (`plugins/cpa-tierbridge`): `go vet ./...` OK, `gofmt -l .` empty, `go test -race ./...` ok in every package that has tests.
- `make dylib` builds `dist/tierbridge-v0.1.0.dylib` (darwin/arm64, git-ignored). It was not committed.

## What was built
- **`tierbridge export cpa-router`**
  - Writes `tierbridge-router.json` (`tierbridge-router/1`). It takes the same `--name`/`--alias-prefix` as `export cpa`.
  - A test proves that every candidate `model` is an alias in the `export cpa` output of the same options, and that `provider` is `openai-compatible-<lowercase name>`.
  - Profile `free-first`: known-free, then cheapest known cost, then unknown cost; tie-break by confidence, `contextWindow` descending, id.
  - Merged `catalog.json` has no `raw`, so free-tier limits come from `--freellmapi-observations FILE` (the `observations.freellmapi.jsonl` written by `catalog build --source freellmapi`). Without it every `quota` is null.
- **Plugin id `tierbridge`**
  - ModelRouter answers only the configured alias (default `tierbridge/auto`). Any other model gets `Handled:false`.
  - Selection checks context window, tools, image input, `AvailableProviders`, rpm/rpd/tpm/tpd, budget and cooldown.
  - No fit, any internal error or panic gives `Handled:false` with a `Reason`, and every entry point has `recover()`.
- **Accounting** through UsagePlugin; `usage.handle` never returns an error.
- **Management:** authenticated GET routes `/v0/management/tierbridge/{status,candidates,counters,budget,decisions}`. There is no `Menu`, so none is public.
- **Config keys** under `plugins.configs.tierbridge`: `router-file`, `alias`, `daily-budget-usd`, `cooldown-seconds`, `state-path`, `decisions-keep`, `debug-force-error` (test switch only).
- **No QuotaProvider** (decision from Main): the host's quota API is per credential (`auth_index`), so per-model quota, cooldown and budget are exposed through the management JSON. The README says so.

## Scratch-CPA acceptance (live binary 8.1.7 / 47f18e4d, port 18417, only our dylib, upstream = live easycliproxy via `export cpa`)
The script is `plugins/cpa-tierbridge/scripts/scratch-acceptance.sh`. It sends at most 10 tiny requests per run. The scratch process was killed, the temp dir deleted, and the live :8317 pid (60879) was unchanged.

| check | result |
|---|---|
| plugin loaded and registered | PASS |
| `tierbridge/auto` goes to the top fitting candidate | PASS |
| candidate with `rpm:1` skipped on the second request | PASS |
| non-alias `tb-<id>` unaffected | PASS |
| `debug-force-error`: alias gets 400 `model_not_found`, host stays up, non-alias gets 200 | PASS |
| five management routes: 200 with the Bearer secret, 401 without | PASS |
| `lastUsageModels` shows every usage record, all matched to a candidate | PASS |
| counters for the chosen model (`rpm 1/1`, `tpm 68`, `tpd 68`) | PASS |
| budget endpoint (`dailyBudgetUsd 1`, `spentUsd 0`) | PASS |
| cooldown: next alias request skipped the 429 model, reason `cooldown` | PASS |
| `state.json` written (0600) and reloaded on restart | PASS |
| state flushed on host stop (SIGTERM 0.2 s after a change: file = live counters 136) | PASS after `36ec37b`; it failed before |

## The two questions
1. **Does the host re-ask the router when the routed model fails?** No.
   - The host asks the router once per request and executes against the fixed `{provider, model}`. It does not re-ask the router and does not fall back to another credential or model.
   - A nonexistent id gives 503 `auth_not_found`. A second nonexistent id with `rpm:1` still gave the same 503; a re-ask would have skipped it.
   - An upstream 429 (`insufficient_credits`) passes straight through to the client.
   - So a failing candidate is only avoided on the **next** request, through cooldown. That is the phase-2 design constraint.
2. **Model name in usage records.** The routed request's record carries the **upstream id without the `tb-` prefix**.
   - Example: `model="nvidia/nemotron-3.5-lightning"`, `alias="tierbridge/auto"`, `provider="openai-compatible-tbscratch"`.
   - For direct `tb-<id>` requests, `alias` is `tb-<id>` and `model` is still the upstream id. A failed request shows `failed:true`, `status:429`.
   - The plugin therefore matches by `Model`, then `Alias`, then `Model` == candidate upstream `id` when the provider agrees.

## Bug found and fixed during the slice
Pending accounting state younger than the 5 s debounce was lost when the host stopped, because the host never sends `plugin.shutdown` and the C hook was empty. Fixed in `36ec37b`: flush on `plugin.quiesce` and the C hook, 1 s debounce. The 0.2 s kill test now passes.

## Not verified / limits
- Not deployed to the live CPA, and nothing in the live config or plugins dir was touched. The README recommends an explicit `priority` for `plugins.configs.tierbridge`; the scratch run used 100.
- It is unknown which shutdown path (C hook or `plugin.quiesce`) the host used on SIGTERM; the plugin logs nothing. Config-reload persistence was not exercised.
- The host logs no capabilities line and `/v0/management/plugins` shows none, so capability registration was not observable beyond the `plugin registered` line.
- The daily budget was only exercised with free candidates (spend stays 0); the budget-skip path is covered by unit tests only.
- Streaming failure behaviour and hot reload were not tested.
- The ABI types were read from the CPA checkout at 38fe9295, with the 47f18e4d pin applied for the rest; the scratch run against the live 47f18e4d binary exercised the wire shapes end to end.
- Without `--freellmapi-observations`, `export cpa-router` writes `quota: null` for every candidate.

## Phase 2 pointer
An optional filter-only Scheduler (`Handled:false` + `ExcludeCandidates`, never `Handled:true` with an AuthID), plus pre-emptive cooldown from the router, since the host will not retry a failed routed model on its own.

---

# 1b — executor redesign (option A): DONE `85b9580`

Not pushed; tree clean. The live CPA has no openai-compatibility provider and most models come from other plugins, so the plugin is now its own executor.

## Commits (on top of `6bf08ad`)
| hash | what |
|---|---|
| `02b9daf` | prepared `deploy-live.sh` / `rollback-live.sh` / `test-deploy.sh` (never run against live) |
| `aa1e1ca` | `export cpa-router`: host mode, `tierbridge-router/2`, `--model-prefix`, no `provider` (clean cutover; `--name`/`--alias-prefix` and /1 removed) |
| `bf68311` | self executor, in-request fallback, router file /2 in the plugin; provider mode removed |
| `6100c0e` | scratch acceptance for the executor |
| `ac88647` | streaming executor, fallback before the first chunk |
| `3315b29` | fall back when the host does not serve a candidate (400 `model_not_found`) |
| `78a0c85` | scratch acceptance covers streaming |
| `7627a16` | deploy script prints `max-attempts` / `deadline-seconds` |
| `85b9580` | READMEs (Spanish section + plugin README) for the executor design |

## Design as built
- Capabilities: `model_router`, `executor` (scope `static`, formats openai/openai-response/claude/gemini), `usage_plugin`, `management_api`. No QuotaProvider.
- ModelRouter returns `TargetKind=self` for the alias only (streams too); everything else `Handled:false`.
- The executor runs ranked candidates through `host.model.execute` / `execute_stream` by model name. The router skips itself, so there is no recursion.
- Fallback: 429, 5xx, transport error, timeout, 401/402/403/404/408/425, and 400/404 with `model_not_found` / `unknown provider for model`. Each failure cools the candidate and tries the next. Other 4xx go back to the client. A stream falls back only before its first chunk. If every attempt fails, the last upstream error is returned.
- Config: `max-attempts` (3, range 1-50), `deadline-seconds` (120, 0 = none; in streams it only covers the wait for the first chunk).
- `count_tokens`, `http_request` and `execute_stream` for unsupported cases answer `not_implemented` 501 (count_tokens is NOT estimated).
- `export cpa-router --model-prefix` (live: empty = plain id as in the CPA `/v1/models`; scratch: `tb-` to match `export cpa --alias-prefix tb-`). Test proves the agreement with `export cpa`.

## Gates (final tree)
- Rust: fmt OK, clippy `-D warnings` clean, 229 passed / 0 failed.
- Go: `go vet` OK, `gofmt -l` empty, `go test -race ./...` ok in every package; `make dylib` builds. Deploy self-test 11/11, shellcheck clean.

## Scratch acceptance (live binary 8.1.7, port 18417, upstream = live easycliproxy via `export cpa`; 11 of 12 requests, `STREAM=1 REQUIRE_MGMT=1 FAIL_UPSTREAM_ID=glm-4.7-flash PLUGIN_REF=HEAD` on plugin `3315b29`)
| check | result |
|---|---|
| plugin loaded and registered | PASS (no capabilities field visible in `/v0/management/plugins`) |
| alias served by the self executor | PASS |
| rpm-1 candidate skipped on the next request | PASS |
| IN-REQUEST fallback, nonexistent model first | PASS: one client 200; attempt 1 `400 model_not_found`, fallback, attempt 2 ok |
| in-request fallback on an upstream 429 | PASS: one client 200 |
| cooldown skips the 429 model on the next request | PASS |
| non-alias `tb-<id>` unaffected | PASS |
| `debug-force-error` | PASS: host alive; the alias answers 400 `model_not_found` ("unknown provider for model tierbridge/auto"); non-alias 200 |
| usage records / counters | PASS: inner executions carry the real model (`model` = upstream id, `alias` = candidate name, `matched:true`); `tierbridge/auto` no longer appears |
| management routes | PASS: 200 with Bearer, 401 without |
| persistence | PASS: 0600 file, counters survive restart |
| streaming: alias, fallback before first chunk, non-alias | PASS x3 (SSE 200 ending `[DONE]`; fallback client saw one normal stream) |

Before the `model_not_found` fix the nonexistent-model check failed: a stale router file would have blocked every alias request. Fixed in `3315b29` and re-run. Cleanup confirmed each run: scratch process stopped, nothing on :18417, temp dir removed, live :8317 pid 60879 unchanged. Notes: `local://slice6-acceptance-notes.md` ("Phase 1b").

## Live deployment: PREPARED, NOT PERFORMED
- `plugins/cpa-tierbridge/scripts/deploy-live.sh` (backs up `config.yaml` with a timestamp, copies the dylib as `tierbridge-v<semver>.dylib` into the live plugins dir, prints the exact `plugins.configs` YAML, never edits the config or restarts anything; `--dry-run`, `--force`) and `rollback-live.sh` (restores the backup with `--yes`, removes only the recorded dylib if its sha256 still matches). Tested only against a fake `CPA_HOME`. Manifest state lives outside the live dir (`~/.local/state/llm-tierbridge`).
- Live router file: `local-fixtures/live/tierbridge-router.live.json` (mode 0600, gitignored, never committed). 1245 candidates (36 retired and 416 placeholder-limits rows left out), 129 with freellmapi quota, all 1245 ids present in the live `/v1/models` (1726 ids). Details and commands in `local://live-router-report.md`.
- Top 10 (rank order): nvidia/nemotron-3.5-lightning; reflection/beam-1.0-501b-a23b; nvidia/nemotron-3-ultra-550b-a55b; id-privado-16; id-privado-17; google/gemma-4-26b-a4b-it; google/gemma-4-31b-it; id-privado-18; id-privado-19; id-privado-20
- The routed candidate ids that are `id-privado-21` or `id-privado-22` are served by other live plugins: the host resolves them by name, which the scratch run could only exercise through the `export cpa` upstream.

## Not verified / limits
- Nothing runs on the live instance: the interaction with the other 31 plugins' ModelRouter/executor chains and the explicit `priority` choice are untested there.
- `executor_model_scope:"static"` and the declared format list are untested on the live host (they were accepted by `executorPluginReady` in scratch).
- A client disconnect while the inner stream read is blocked is noticed on the next chunk or when the host closes the callback scope. The deadline covers only the first chunk.
- `count_tokens` and hot reload are not exercised; config-reload persistence is not exercised.
- The live router includes candidates served by other plugins whose behaviour under in-request fallback (cooldown, auth) was not observed.
