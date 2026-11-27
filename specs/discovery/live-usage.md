# Live usage of the current setup (what v1 has to replace)

Read-only snapshot of the user's running setup. Facts, counts and tables only. No credentials, emails, auth-file names or
key fragments are recorded here. Where a value is a secret (management key, API keys, per-provider keys) only its existence
and count are stated.

## 0. Method and limits

| Item | Value |
|---|---|
| Snapshot taken | 2026-11-27 ~05:45 local (UTC-04:00) |
| 7-day window | 2026-11-20 05:36 → 2026-11-27 05:35 local (request log) and 2026-11-20 05:40 → 2026-11-27 05:40 (usage DB) |
| Request-line source | `oauth/logs/main*.log` (debug level; 3 files cover the window: 2 rotated + `main.log`). `request-log = false`, so no bodies, no headers except in `error-*.log` |
| Usage-event source | `usage-records/usage.db` (GUI-persisted CPA usage events, 42,682 events since 2026-09-10): endpoint, provider, executor, model, UA, failure status/body, tokens, TTFT |
| Plugin source | live `GET /v8/management/plugins` (read-only) + startup logs + `sdk/pluginapi/types.go` `Capabilities` struct |
| Not available | `docs/slice6-study` does not exist in `tierwarden/` (`docs/discovery/` was empty). Per-plugin `Capabilities` are therefore **inferred** from the plugin's config fields, menus, `supports_oauth`, `supports_quota` and log traces, not read from the plugin binaries |
| Client attribution | Management and `/v1/models` lines carry no UA in `main.log` (all `127.0.0.1`). UA is only known from usage events (inference calls) and 11 `error-*.log` files (all 2026-11-17, all `omp/18.22.0`). Attribution of management polling to the GUI is by endpoint family (`/v8/management/*` with the GUI's key), not by UA |

## 1. Running components

| Component | Fact |
|---|---|
| CLIProxyAPI core | `cli-proxy-api`, version **8.1.7** (config-version 8), `127.0.0.1:8317`, started by EasyCLIProxyAPI (`cpa-gui`, app auto-update 0.3.120). 86 core starts since 2026-09-28, **9 in the last 7 days**; 34 distinct core versions seen (7.3.8 → 8.1.7) |
| EasyCLIProxyAPI GUI | `com.cpa.gui`; `port 8317`, `host 127.0.0.1`, `allow-lan=false`, `routing-strategy=round-robin`, `request-retry=3`, `max-retry-interval=30`, `debug=true`, `commercial-mode=true`, `plugins-enabled=true`, `usage-statistics-enabled=true`, `request-log=false`, `disable-cooling=false`, `transient-error-cooldown-seconds=0`. Auto-update for app and core. |
| OmniRoute | node `omniroute` v16.4.2, `serve --no-open`, listens on `:20128`. Uptime ~2.7 days at snapshot |
| dsh | "DeepSeek Harness.app" (Electron/node), `127.0.0.1:8326`, OpenAI-compatible `/v1` |
| our-free-model runtime | node child (`.../cli-proxy-api/our-free-model/runtime/node-v24…`) spawned by the `our-free-model` plugin |

## 2. CLIProxyAPI config (structure only)

Top-level sections of `cpa-core/config.yaml` (4,538 lines): `models`(catalog, codex-catalog, devin-catalog: all empty strings), `routing`, `client.codex`, `plugins`, `quota-exceeded`, `server`, `requests`, `multimedia`, `observability`, `upstream`, `access`, `credentials`, `management`, `oauth`, `api-keys`.

| Key | Value |
|---|---|
| `routing` | strategy `round-robin`; session-affinity `false` (subagents `true`); force-model-prefix `false`; cooldown on; request-retry 3; max-retry-credentials 0; max-retry-interval 30 |
| `quota-exceeded` | switch-project `true`, switch-preview-model `true` |
| `client.codex` | `enable-apply-patch=true`, `optimize-multi-agent-v2=true` |
| `requests` | passthrough-headers `true`; streaming bootstrap-retries 0; nonstream-keepalive-interval 0 |
| `upstream.claude/xai/codex` | cloaking on, model-level-cooling off, response-steering off, orphan-delegation-compatibility off, inject-x-search off |
| `credentials` | `concurrency` (heartbeat 3s, reclaim-grace 5s, release-flush 250ms) and `in-flight` snapshot (every 2s, stale-after 10s) blocks present |
| `oauth.providers` | antigravity (`antigravity-credits`), aistudio (`ws-auth`), codex (`live-media-relay`) |
| `server` | tls off, discovery (mDNS `_ai-gateway._tcp`) off, trusted-proxies none, commercial-mode on |
| `management` | allow-remote `false`, control-panel enabled |
| `api-keys` | `access.api-keys`: 1; `claude`: 2 entries (keys+name, no base-url → default Anthropic upstream); `openai-compatible`: 10 (see §4) |

### Credential store (`oauth/`, provider TYPES and counts only)

| Type | Auth files |
|---|---|
| codex | 2 (+2 `.lock`) |
| antigravity | 2 |
| freehub (free-model-hub plugin) | 2 |
| copilot | 1 |
| devin | 1 |
| meta | 1 |
| oc2cpa | 1 |
| xai | 1 |
| openai-compatibility entry file | 1 (ovh) |
| Other | `kv.db` (1), `.codex-refresh/` (2,045 hashed refresh-state files), `.cpa-account-config-manager/` (16 files), `logs/` (20 files, 10 MiB rotation) |

11 JSON credentials in total. The `claude` upstream uses API keys from config, not OAuth files; `xai` had 1,697 events all-time (last 2026-11-02) and 0 in the window.

## 3. Client endpoints actually hit

### 3.1 Registered route surface (printed at startup, non-management: 66 routes)

Inference/data: `POST /v1/chat/completions`, `/v1/completions`, `/v1/responses` (+`/compact`), `GET /v1/responses`, `POST /v1/messages` (+`/count_tokens`), `GET /v1/models` (+`/*model`), `GET /v1beta/models` (+`/*action`), `POST /v1beta/models/*action`, `POST /v1beta/interactions`, `POST /v1/images/{generations,edits}`, `POST /v1/audio/speech`, `/v1/tts`, `/v1/videos*` (+`/openai/v1/videos*`), `/v1/realtime*` (14 routes), `/v1/live*`, `/v1/tunnel` (5 methods), `GET /v1/ws`, `/backend-api/codex/{responses (POST+GET), responses/compact, alpha/search}`, `/v1/alpha/search`, `/muse-code/*` (4), `/healthz` (GET+HEAD), OAuth callbacks (`/callback`, `/codex/callback`, `/anthropic/callback`, `/antigravity/callback`, `/devin/callback`), `GET /management.html`.
Management: **194** routes (50 under `/v8/management/*`, 144 under `/v0/management/*`) in 63 groups.

### 3.2 Hits in the 7-day window (85,146 request lines)

| Endpoint | Count | Share | Status split |
|---|---:|---:|---|
| `GET /v1/models` (37,443 with `?client_version=pi`, 258 plain) | 37,701 | 44.3% | 200: 37,679; 401: 22 |
| `GET /v8/management/config/requests/proxy-url` | 33,686 | 39.6% | 200: 33,676; 500: 10 |
| `GET /v8/management/credentials` | 5,030 | 5.9% | 200 |
| `POST /v1/chat/completions` | 4,077 | 4.8% | see §5 |
| `GET /v8/management/config/api-keys` | 2,594 | 3.0% | 200 |
| `POST /backend-api/codex/responses` | 1,681 | 2.0% | see §5 |
| `GET /backend-api/codex/responses` (WebSocket upgrade) | 185 | 0.2% | 200 |
| other management (see §3.4) | ~190 | 0.2% | |
| **`/v1/responses`, `/v1/messages`, `/v1beta/*`, `/v1/ws`, `/v1/realtime*`, images, audio, video, embeddings, `count_tokens`, `/v1/completions`, `/healthz`** | **0** | | not hit in the window |

Retained logs (2026-09-08 → 2026-11-27, ~11.5 weeks) confirm the same shape: `POST /v1/chat/completions` 40,993; `POST /backend-api/codex/responses` 3,854; `GET /backend-api/codex/responses` (WS) 594; `POST /v1/messages` **7** in total; no `/v1/responses`, no Gemini paths. OAuth browser callbacks seen: codex 15, antigravity 15, anthropic 12 (login flows). Plugin resource pages (`/v0/resource/plugins/<id>/…`) were served for `our-free-model` (console assets), `cap-token-usage-tracker`, `experiential-labs` (login), `antigravity-priority`.

### 3.3 Per-day (local day; request lines)

| Day | `GET /v1/models` | `POST /v1/chat/completions` | `POST /backend-api/codex/responses` | WS `GET /backend-api/codex/responses` | mgmt `proxy-url` poll |
|---|---:|---:|---:|---:|---:|
| 11-20 (from 05:36) | 8,723 | 6 | 175 | 24 | 3,799 |
| 11-21 | 11,555 | 3 | 229 | 75 | 5,130 |
| 11-22 | 11,672 | 0 | 0 | 0 | 4,844 |
| 11-23 | 4,664 | 307 | 89 | 6 | 4,579 |
| 11-24 | 711 | 0 | 270 | 18 | 4,843 |
| 11-25 | 312 | 0 | 856 | 54 | 4,728 |
| 11-26 | 9 | 2,349 | 62 | 8 | 4,629 |
| 11-27 (to 05:35) | 55 | 1,412 | 0 | 0 | 1,134 |

`GET /v1/models?client_version=pi` is a periodic refresh (median interval 4 s, p90 6 s while active; 136 distinct active hours; 8 gaps > 30 min). It is the model-list refresh of omp's CLIProxyAPI provider (cache file `~/.omp/agent/cliproxyapi-models.json`: 1,704 models, `modelsUrl=…:8317/v1/models?client_version=pi`, `inferenceBaseUrl=…:8317/backend-api/`).

### 3.4 What the EasyCLIProxyAPI GUI polls/calls (management API, `/v8/management/…`)

| Endpoint | Count / 7d | Pattern |
|---|---:|---|
| `GET config/requests/proxy-url` | 33,686 | liveness/config probe; median **17 s** (p10 16 s, p90 19 s), constant all week; 10 × 500 |
| `GET credentials` | 5,030 | bursts: 4,963 of them on 11-24 (median 1 s apart) = credentials page open; ~0 other days |
| `GET config/api-keys` | 2,594 | same 11-24 burst (median 3 s) |
| `GET plugins` / `GET plugins/store` | 51 / 32 | plugins page |
| `POST requests/api-call` | 52 (50×200, 2×502) | generic upstream proxy call (provider health / quota queries) |
| `GET config/server` | 11 | |
| `POST plugins/<id>/quota` | 7 (`free-model-hub` 6, `github-copilot` 1) | plugin quota query |
| `POST plugins/store/<id>/install?source=` | 6 (quota-monitor 2, github-copilot, cpa-freetier-plugin, usage-statistics, usage-audit) | plugin install from store source (`raw.githubusercontent.com`) |
| `GET config/api-keys/{openai-compatibility,claude}` | 4 + 4 | 200 |
| `GET config/api-keys/{codex,meta,gemini,vertex,interactions,xai}` | 3 each | **404** (6 families × 3, per page open) |
| `GET credentials/download?name=` | 3 | |
| `GET credentials/models?name=` | 1 | |
| `GET config/plugins/configs/experiential-labs` | 1 | |
| `GET observability/usage/queue?count=` | 1 | HTTP fallback; the main channel is the Redis-protocol subscription below |

**Usage collection channel**: the GUI does **not** use HTTP polling for usage. Its DB records `collector_source`: `redis_subscribe:usage` 41,856 events, `redis_pull:usage` 14, `http_pull` 1, `desktop_health_check` 813. CPA therefore serves a Redis (RESP) pub/sub/pull endpoint for a `usage` queue (retention 60 s) alongside HTTP. HTTP lines never show it.

GUI health check: `POST /v1/chat/completions` with no UA, provider label `openai`, executor `DesktopProviderHealthCheck` — 55 events in the window, 813 all-time.

The GUI also runs a separate scanner of local agent logs (`agent-usage/agent_usage.db`: sources antigravity, claude, codex, copilot, gemini, kimi, mcode, omp, opencode, pi, zcode; 10,994 files) — independent of the gateway.

### 3.5 Inference clients (usage events, 7 days: 3,953 events)

| UA | Endpoint | Events | Failed |
|---|---|---:|---:|
| `omp/19.2.1` | `POST /v1/chat/completions` | 1,890 | 1,597 |
| `omp/19.1.1` | `POST /backend-api/codex/responses` | 731 | 731 |
| `omp/19.0.1` | `GET /backend-api/codex/responses` (WS) | 393 | 14 |
| `omp/19.0.1` | `POST /backend-api/codex/responses` | 307 | 68 |
| `omp/2.0.0` | `POST /v1/chat/completions` | 331 | 27 |
| `curl/8.7.1` | `POST /v1/chat/completions` | 195 | 34 |
| none (GUI health check) | `POST /v1/chat/completions` | 55 | 0 |
| omp 19.1.x/19.0.1 (other) | mixed | ~51 | ~48 |

All-time UA mix: `omp` 41,515; none 813; `curl` 243; `grok-shell` 97; `claude-cli` 6; `Python-urllib` 6; `grok-pager` 2. All-time endpoints: `POST /v1/chat/completions` 38,029; `POST /backend-api/codex/responses` 2,841; WS `GET /backend-api/codex/responses` 1,742; `POST /v1/messages` 65; `POST /openai/v1/chat/completions` 5.

Request traits: 3,574 of 3,953 events (90.4%) show a non-zero TTFT (SSE streaming); `reasoning_effort` present on 3,189 (80.7%); thinking-level clamp/validation lines in the log: 164 clamped + 725 validation failures (e.g. `level "minimal" not supported, valid levels: low, medium, high`). Privacy-filter plugin redacted fields on 4,746 requests in the window.

### 3.6 Endpoint × upstream executor (usage events, 7 days)

| Client endpoint | Upstream provider (executor) | Events | Failed | Tokens |
|---|---|---:|---:|---:|
| WS `GET /backend-api/codex/responses` | claude (ClaudeExecutor, API key) | 386 | 7 | 68.8 M |
| | omniroutefree / devin | 42 / 4 | 42 / 2 | 0 / 19.6 k |
| `POST /backend-api/codex/responses` | omniroutefree | 471 | 471 | 0 |
| | claude | 331 | 92 | 4.1 M |
| | experientiallab / devin | 224 / 13 | 224 / 13 | 0 |
| `POST /v1/chat/completions` | devin (DevinExecutor, OAuth) | 1,290 | 1,055 | 4.25 M |
| | experientiallab | 328 | 328 | 0 |
| | codex (CodexExecutor, OAuth) | 304 | 0 | 34.8 M |
| | omniroutefree | 213 | 211 | 567 |
| | mastra | 155 | 0 | 7 k |
| | antigravity (OAuth) | 77 | 21 | 242 k |
| | meta (OAuth) | 47 | 47 | 0 |
| | ovh / agnesai / freehub plugin / llm7 / kilo | 13 / 11 / 2 / 1 / 1 | 13 / 8 / 0 / 0 / 1 | ≤78 k |

Wire pairs exercised: Chat Completions → {OpenAI-compat ×7 hosts, Codex (ChatGPT backend), Devin, Antigravity (Google cloudcode), Meta, plugin provider}; **Responses over HTTP and over WebSocket (Codex wire) → Anthropic Messages** (the heavy path: 72.9 M tokens in 7 d, mostly `claude-sonnet-5-5` over WS: 365 WS sessions, 67.3 M tokens, avg 7.2 s); Responses → Devin / OpenAI-compat. 7-day token total by provider: claude 72.9 M, codex 34.8 M, devin 4.3 M, antigravity 0.24 M, others < 0.1 M.

Top successful models (7 d): `claude-sonnet-5-5` (WS 359, HTTP 230), `gpt-5.6-sol` via codex (304), `id-privado-01` (235 chat), mastra `nvidia/nemotron-3.5-lightning` (80), antigravity `gemini-3.1-flash-lite` (56), mastra `reflection/beam-1.0-501b-a23b` (56), `claude-fable-5-2` (WS 20), `claude-haiku-5-5` (9).

## 4. OpenAI-compatible providers (10)

| Name | Base host | Models | Keys | State | Prefix |
|---|---|---:|---:|---|---|
| OmniRouteFree | `http://localhost:20128/v1` | 530 | 1 | enabled | – |
| 9Router | `http://localhost:20128/v1` | 861 | 1 | **disabled** | – |
| DSH | `http://127.0.0.1:8326/v1` | 35 (all `our-free-model/*`) | 1 | enabled | – |
| AgnesAI | `https://apihub.agnes-ai.com/v1` | 12 | 1 | enabled | – |
| Groq | `https://api.groq.com/openai/v1` | 11 | 1 | enabled | – |
| ExperientialLab | `https://api.experientiallabs.ai/v1` | 310 | 1 | enabled | – |
| Mastra | `https://gateway-api.mastra.ai/v1` | 681 | 1 | enabled | – |
| Kilo | `https://ai-gateway.kilo.ai/api/v1` | 16 | 0 (keyless) | enabled | `kilo` |
| OVH | `https://oai.endpoints.kepler.ai.cloud.ovh.net/v1` | 12 | 0 (keyless) | enabled, `disable-cooling` set | `ovh` |
| LLM7 | `https://api.llm7.io/v1` | 1 | 0 (keyless) | enabled | `llm7` |

Entry fields used: `name, base-url, keys, models[{name,(alias)}]`, optional `prefix`, `disabled`, `disable-cooling`. Model lists are static in config (2,469 names total; OmniRouteFree's include `auto/*` combos, `aihorde/*` 165, `dva/*` 125, `anthropic/*` 42, `aug/*` 28, `cxa/*` 26). Two of the ten providers point at OmniRoute's `:20128` (one disabled), one at dsh.

Window outcome per compat provider (usage events): mastra 155/155 ok; agnesai 3/11 ok; ovh 0/13; **omniroutefree 2/722 ok**; **experientiallab 0/542 ok**; kilo 0/1; llm7 1/1.

## 5. Errors, retries, cooldowns (7 days)

### 5.1 Inference status classes (request lines)

| Endpoint | Total | 2xx | 4xx | 5xx |
|---|---:|---:|---:|---:|
| `POST /v1/chat/completions` | 4,077 | 778 (19.1%) | 908 | 2,391 |
| `POST /backend-api/codex/responses` | 1,681 | 240 (14.3%) | 335 | 1,106 |
| **Both** | **5,758** | **1,018 (17.7%)** | **1,243 (21.6%)** | **3,497 (60.7%)** |

Chat codes: 200 778; 400 169; 401 9; 403 6; 404 1; 413 111; 429 605; 499 7; 500 1; **502 1,040**; **503 1,349**; 504 1. Codex codes: 200 240; 400 210; 429 125; 500 18; **502 412**; **503 676**. In usage events: failed 2,520 of 3,953 (63.7%), 11 canceled; failure statuses 502 ×1,490, 400 ×422, 429 ×278, 503 ×205, 500 ×99, 499 ×11, 402 ×7, 403 ×6.
Latency of successful calls: chat p50 6.9 s / p90 16.8 s / max 60 s; codex responses p50 9.6 s / p90 19.2 s / max 38.9 s. Unauthenticated calls: 22 × 401 on `/v1/models`, 9 × 401 on chat.

### 5.2 Failure causes (usage-event failure bodies)

| Cause | Provider | Count |
|---|---|---:|
| "This model is no longer available for your account" (not_found, mapped to 502) | devin | 980 (+79 "internal error") |
| "Stream ended before producing a non-ping SSE event" (502) | omniroutefree | 419 |
| thinking `level "minimal"` not supported (400, request translation validation) | experientiallab | 276 |
| `insufficient_credits` (429) | experientiallab | 257 |
| "Codex app-server transport is not configured (missing url or token)" (503 from OmniRoute) | omniroutefree | 186 |
| "credit balance is too low" (400) | claude | 97 |
| `connect: connection refused` to `localhost:20128` (500) | omniroutefree | 96 |
| model rejected / `billing_not_configured` | meta | 40 + 7 |
| "No capacity available for model" (503) | antigravity | 21 |
| "API rate limit exceeded" (429) | ovh | 13 |

### 5.3 Cooldown/selection

- `auth unavailable: N of N candidate(s) … are in cooldown [reason=quota, remaining=…]` warnings: **574** in the window (565 ExperientialLab, 7 meta+experientiallab, 1 antigravity, 1 ovh) → client sees 429. Window total of 429s: 605 chat + 125 codex.
- `503 auth_unavailable: no auth available (providers=…, model=…)`: no auth for provider (meta billing, omniroutefree). 1,156 chat/codex requests failed before any auth was selected (no `Use API key/OAuth` line); the rest failed in an upstream attempt.
- Retry: `request-retry=3`; the usage log still counts one event per client request; devin shows 2 warn lines per failed attempt (`devin_executor` + `conductor_execution`).
- `413` (111 chat): request-size rejection (88 of them logged no auth selection; cause not recorded in the logs).
- A core restart happened 9 times in 7 days; plugins loaded 33/33 each time (earlier history had transient `dlopen` failures and plugin-register failures for `model-fallback-router` ×48 and `cpa-quota-estimator`, both no longer present).

## 6. Plugins (33, all enabled, all registered)

Loaded from `cpa-core/plugins/darwin/arm64/*.dylib` (Go C-ABI shared libraries, 33 files + `.shadow/` copies of 7–13 MB). Each has a `config.configs.<id>` block with `enabled` and a `store` of 14–16 keys, config fields count shown. Install source: GitHub raw store (`plugins/store`).

The exact `pluginapi.Capabilities` of each is **not observable** from the running API (it only exposes `supports_oauth`, `supports_quota`, `menus`, `config_fields`). The `Capabilities` struct has 38 fields: ModelRegistrar, ModelProvider, AuthProvider(s), FrontendAuthProvider, Scheduler, SchedulerContinuity, ModelRouter, Executor (+InputFormats/OutputFormats/AuthProviders/ModelScope), RequestTranslator/Normalizer, ResponseTranslator/Before/After, RequestInterceptor (+body patch variants), RequestLifecyclePlugin, ResponseInterceptor, StreamChunkInterceptor, WebSocketResponseObserver, ThinkingApplier, UsagePlugin, CommandLinePlugin, ManagementAPI, QuotaProvider. Grouping below is inferred.

| Group | Plugin (version) | Observable facts |
|---|---|---|
| Providers with OAuth + quota (7) | cpa-account-config-manager 0.3.1532 (oauth `codex-agent-identity`), experiential-labs 0.1.4, free-model-hub 1.0.1 (oauth `freehub`), freetier2api 0.1.23 (oauth `freetier`), github-copilot 0.1.2 (`copilot`), kiro4cpa 1.0.10, omc-opencode-zen-free 0.1.4 (`opencode-zen-free`) | `supports_oauth` and `supports_quota` true; 2 of them have a console menu; free-model-hub and freetier2api have 49 config fields each (realms `cn global`) |
| Provider with OAuth, no quota (1) | oc2cpa 0.4.4 (OpenCode free models, usage_log, dynamic_models) | 189 log lines in window; 1 credential |
| Free-model providers (3) | our-free-model 0.5.16 (runs the node runtime for dsh models), cpa-freetier-plugin 1.5.4, deepseek-harness-session 0.1.2 | our-free-model 565 log lines; 73 usage events all-time, all failed (last 2026-10-30) |
| Routing / selection (6) | tierbridge 0.1.0 (**priority −10**, router-file, alias, daily-budget-usd, cooldown-seconds, state-path, max-attempts; no `store` block), cpa-codex-weight-balancer 0.7.2, quota-router 0.5.0, priority-auto-router 0.1.2 (`client_models`, `clients`, `fallback`), effort-router 0.1.1, model-mapper 0.5.17 (rules per format: global, claude_messages, codex_responses, openai_completions) | weight-balancer logged 76 "wrote N weight changes across 2 credentials"; others only load/unload lines in the window |
| Session/header mapping (1) | opencode-session-mapper 0.3.2 (no config) | |
| Request/response transforms (5) | privacyfilter 0.3.0 and pii-filter 0.4.0 (gitleaks toml, replacement labels, skip_models/formats), prompt-rules 0.2.1, headroom 0.6.0 (compression via external service), deepseek-vision 0.3.1 (vision→text via vision model, 121 log lines), jshandler 1.1.0 (script_paths) | privacy-filter redactions: **4,746 requests / 7 d**; headroom: "compression skipped: Headroom unavailable or timed out" **22,518** lines in core stdout log (service is down, so effectively inactive); prompt-rules interceptor logged 1 "context canceled" |
| Usage / observability (6) | cap-token-usage-tracker 2.0.11 (bbolt), codex-token-usage 0.1.45, usage-statistics 0.3.2, usage-audit 0.6.8, usage-report 0.4.0, quota-monitor 0.7.3 | 6 have dashboard menus served at `/v0/resource/plugins/<id>/…` |
| Account maintenance (4) | cpa-account-warmup 0.4.2 (claude_model, codex_model), grok-inspection 0.1.20 (autoban), grok-panel 1.1.25, | 631 log lines mention grok; grok accounts not in `oauth/` now |

Totals: 33 plugins; 8 with `supports_oauth`; 7 with `supports_quota`; 18 with a UI menu (served via `/v0/resource/plugins/…`); 5 without any config field. Plugin management endpoints in use: list, store list, install, per-plugin quota, config get.

## 7. omp side

`~/.omp/agent/config.yml` (357 lines) + `models.yml` (5,707 lines).

### 7.1 `models.yml` providers (9) and who points at the gateway

| omp provider | Base | API | Models | Points at |
|---|---|---|---|---|
| **easycliproxy** | `http://127.0.0.1:8317/v1` | openai-completions, `authHeader`, discovery `openai-models-list` | 0 listed, **983 modelOverrides** (context/max tokens/cost 0) | **CLIProxyAPI** |
| **dsh** | `http://127.0.0.1:8326/v1` | openai-completions, discovery | 0 listed, 45 overrides | **dsh** |
| **omniroute** | `http://localhost:20128/v1` | openai-completions, `auth: none` | 19 (`auto`, `auto/{coding,fast,cheap,offline,smart}`, `nemotron-3-ultra-free`, `muse-spark-1.2-contributor-free`, 11 `cohere/*`) | **OmniRoute** |
| kilo-free / vireonix-free / ovh-free / jarvis-free / dg-ai-free | direct upstream hosts (kilo.ai, vireonix.ai, kepler.ai.cloud.ovh.net, jarvisclaw.ai, workers.dev) | openai-completions, `auth: none` | 16 / 1 / 12 / 9 / 18 | not the gateway |
| vercel | `ai-gateway.vercel.sh/v1` | openai-completions, discovery | 0 | not the gateway |

easycliproxy override prefixes (983 total): 268 bare, `openai` 94, `dva` 57, `anthropic` 56, `devin` 38, `google` 35, `our-free-model` 28, `ofm` 23, `cxa` 20, `kilo` 17, `qwen` 16, `mistralai` 14, `tllm` 14, `aug` 13, … (mirror of CPA's merged model list). In addition, a second omp integration talks the **Codex wire to `:8317/backend-api/`** with a 1,704-model catalog from `/v1/models?client_version=pi` (cache `cliproxyapi-models.json`); it is the source of `POST/GET /backend-api/codex/responses` from `omp/19.x`. It is not declared in `models.yml`.

### 7.2 `config.yml` retry / fallback

`retry`: `enabled`, `modelFallback`, `maxRetries 3`, `fallbackOn "usage-limit"`, `usageAwareFallback`, `rateLimitWalksChain`. **17 fallback chains** (keyed by model); providers named in them: openai-codex, anthropic, xai-oauth, cursor, devin, zai, claude-bridge, kilo-free, vireonix-free, jarvis-free, apple, google-antigravity, **omniroute**, **easycliproxy**. Gateway providers appear in **11 of the 17** chains, always as the last or near-last hop:

| Chain head → gateway hop |
|---|
| claude-bridge/opus → omniroute/auto/smart |
| openai-codex/gpt-6.1-sol → omniroute/auto/smart |
| claude-bridge/sonnet → id-privado-04 |
| openai-codex/gpt-6.1-terra → omniroute/auto/smart, id-privado-04 |
| cursor/composer-2.5, cursor/grok-4.7, xai-oauth/grok-4.7, zai/glm-5.3 → omniroute/auto/smart |
| openai-codex/gpt-6-luna → easycliproxy/agnes-3.0-flash |
| google-antigravity/gemini-3.8-flash → easycliproxy/aug/gemini-3.1-pro-preview |
| `default` → omniroute/auto/smart, id-privado-05 |

`modelRoles` (providers only): default/plan/slow/task=anthropic, advisor=devin, judge/tiny/memory=local, smol=groq, commit=apple, vision=google-antigravity, free=kilo-free. None of the roles points at easycliproxy/omniroute/dsh directly. `dsh` appears in no chain. The `id-privado-01` advisor role is the one whose traffic reaches CPA's Devin OAuth executor (1,290 chat events in the window, 82% failing: model unavailable).

Other omp provider flags relevant to the wire: `providers.openaiResponsesWebsockets=true`, `openaiLiveSteering=true`, `anthropic.serverSideFallback=true`, `muse-code.storeResponses=true`.

## 8. OmniRoute (:20128) and dsh (:8326) roles

| | OmniRoute | dsh |
|---|---|---|
| What | local multi-provider router/aggregator (npm `omniroute` 16.4.2) with `auto/*` combo models | DeepSeek Harness app exposing the "our free model" free-model catalog as OpenAI-compatible `/v1` |
| Consumers | omp (`omniroute` provider, 11 fallback hops) **and** CPA (`OmniRouteFree` compat provider, 530 models; `9Router` same URL disabled) | omp (`dsh`, 45 overrides) and CPA (`DSH` compat provider, 35 models); CPA's own `our-free-model` plugin runs the same runtime |
| Wire | Chat Completions (CPA calls it with Chat Completions; observed upstream errors: `Codex app-server transport is not configured`, `Stream ended before producing a non-ping SSE event`) | Chat Completions |
| CPA traffic, 7 d | 722 events, **2 ok** (99.7% fail: 515 `id-privado-13`, 189 `id-privado-14`, 8 `id-privado-03`, 7 `id-privado-02`, 5 `id-privado-15`); 96 `connection refused` before it was up | 0 events in window (25 all-time, all failed, last 2026-11-16) |
| Exposure | [omitido: postura de seguridad local] | loopback only |

## 9. What v1 must cover to replace today's usage

Derived strictly from §3–§8. "Must" = observed in the 7-day window (or the only channel for something the GUI/omp depend on).

### 9.1 Client protocols

| Priority | Item | Evidence |
|---|---|---|
| Must | `POST /v1/chat/completions` (SSE streaming 90%, reasoning-effort/thinking-level mapping and clamping, 413 size handling, 401 on bad key) | 4,077 req; 2,482 usage events |
| Must | `GET /v1/models` incl. `?client_version=pi`, merged list from all providers (983–1,704 ids), refresh every ~4 s while omp is active | 37,701 req (44% of all traffic) |
| Must | Responses wire at `/backend-api/codex/responses`: **HTTP POST and WebSocket upgrade** (WS carries 69 M of 79 M proxied tokens in the window) | 1,681 POST + 185 WS lines |
| Must | `/backend-api/` model catalog (omp's Codex-wire integration; `inferenceBaseUrl`) | `cliproxyapi-models.json` |
| Should | `POST /v1/messages` | 7 hits in 11.5 weeks, 65 events all-time |
| Not observed in window | `/v1/responses`, `/v1beta/*`, `/v1/realtime*`, images/audio/video, `/v1/ws`, tunnel, `count_tokens`, `/v1/completions` | 0 hits |

### 9.2 Upstream providers/executors

| Priority | Item | Evidence |
|---|---|---|
| Must | OpenAI-compatible executor, static model lists, per-provider `prefix`, keyless providers, per-provider `disabled` / `disable-cooling`; 10 configured providers (7 reached in window) | §4 |
| Must | Anthropic Messages executor with API keys (2) and cloaking, reached from the **Responses→Messages** translation | 72.9 M tokens |
| Must | Codex (ChatGPT backend) OAuth executor, 2 credentials, `.codex-refresh` token refresh | 34.8 M tokens, 0 failures |
| Must | Devin OAuth executor (traffic is real, upstream currently refuses the model) | 1,290 events |
| Must | Antigravity OAuth (Google cloudcode streaming, credits query) | 77 events; routing includes `credits_query` and `generate_stream` operations |
| Should | Meta OAuth, xAI OAuth, GitHub Copilot, kiro, opencode-zen, oc2cpa, freehub/freetier providers | credentials exist (11 files) or plugin providers loaded; meta 47 failed events; xai 0 in window |
| Must | OAuth login flows incl. callbacks for codex, antigravity, anthropic, devin | 15/15/12 callbacks seen |

### 9.3 Behavior

| Priority | Item | Evidence |
|---|---|---|
| Must | Round-robin credential selection, `request-retry 3`, max-retry-interval 30 s, per-(credential, model) cooldown with reason `quota` and remaining time, 429/503 `auth_unavailable` semantics, `Retry-After` header on 503 | 574 cooldown warnings; error log shows `Retry-After` |
| Must | Streaming bootstrap/keepalive settings (0 today), `passthrough-headers` | config |
| Must | Reasoning/thinking level translation between wires (OpenAI `reasoning_effort`, Anthropic thinking budget, `minimal`→`low` clamp) | 889 thinking lines; 276 failed validations |
| Must | Pre-send request filters: secret/PII redaction (privacyfilter/pii-filter, `skip_models/formats`) | 4,746 redactions |
| Should | Model alias/mapper rules per wire (`model-mapper` global + per-format), priority/effort routers, tier router with daily budget (tierbridge) | 33 plugins loaded; little direct log evidence |
| Should | Image→text bridge for text-only models (`deepseek-vision`), prompt rules, JS handler, compression proxy (`headroom`, down today) | 121 vision log lines; headroom 22,518 skipped |
| Must | Usage queue: Redis-protocol `usage` pub/sub+pull (retention 60 s) feeding the GUI; per-event fields: timestamp, latency, ttft, provider, executor, auth_index/type, api key hash/display/remark, request id, client ip, UA, model/alias/response_model, reasoning_effort, service_tier, failure status/body, canceled, token breakdown | 41,856 events delivered via `redis_subscribe:usage` |
| Must | Hot reload of auth dir (fs watch, incremental) and config; core restarts ~1.3×/day | `auth file changed (WRITE)` lines; 9 restarts / 7 d |
| Must | Response headers `X-CPA-TRACE-ID`, `X-CPA-VERSION`, `X-CPA-COMMIT`, `X-CPA-BUILD-DATE`, `X-CPA-SUPPORT-PLUGIN`, … exposed via CORS; permissive CORS (`Access-Control-Allow-Origin: *`) | error-log response headers |

### 9.4 Management API (to keep EasyCLIProxyAPI working)

| Priority | Item | Evidence |
|---|---|---|
| Must | `/v8/management` bearer-key auth; ~1 request / 17 s probe on `config/requests/proxy-url` all week (GUI health) | 33,686 |
| Must | `credentials` (list, download, models), `config/api-keys` (+ family sub-paths with 404 for unsupported families), `config/server`, `config/requests/proxy-url` | GUI pages |
| Must | `plugins` (list), `plugins/store` (list, install by source), `plugins/<id>/quota`, `config/plugins/configs/<id>`, `requests/api-call` generic proxy call | 51 / 32 / 6 / 7 / 1 / 52 |
| Should | Remaining 190+ routes (50 v8 + 144 v0 incl. `oauth-session`, `auth-files`, `quota-exceeded`, `request-retry`, `routing/cooldown/reset`, per-provider api-key CRUD) — registered, not exercised in the window | route table |
| Must | Redis-protocol listener on the same port for usage (see §3.4) | `collector_source` |
| Must | Plugin resource hosting `/v0/resource/plugins/<id>/…` (dashboards for 18 plugins) — if plugins stay | served for 4 plugins in history |

### 9.5 Facts that constrain v1 (current pain, not requirements)

- 60.7% of inference requests end 5xx and 21.6% 4xx today; in usage events the failures concentrate in four upstream paths (Devin model withdrawn 1,059, OmniRouteFree 720, ExperientialLab 542, Anthropic key credit 97 of 2,520 failed events). A v1 benchmark of "parity" should compare against successful paths only (claude WS, codex, mastra, antigravity).
- [omitido: postura de seguridad local; solo en la copia privada]
- omp reaches the gateway through **two** independent integrations (OpenAI-completions provider `easycliproxy`, and a Codex-wire provider on `/backend-api/`) and through OmniRoute/dsh separately; v1 sits only at the first two and CPA's upstream compat entries for the last two.
- Static model lists in config (≈2,469 names, 983 in omp overrides) and `/v1/models` polled every 4 s imply the model catalog must be cheap to serve and stable across restarts.
