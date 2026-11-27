# CLIProxyAPI capability map @ 47f18e4d

- Commit: `47f18e4d82bd72f7d2b5ecf5ede93e4837a4625e` (2026-11-27, "fix(pluginhost): preserve scheduler routing across reconfigure, hot reload, and dir errors"), on `origin/main`, 75 commits ahead of the local `main` checkout (`38fe9295`). Every fact and file:line here comes from `git archive 47f18e4d`, not from the working tree.
- Go module: `github.com/router-for-me/CLIProxyAPI/v8`.
- Size: 382,906 non-test Go lines and 644,262 test lines. Line counts are per package directory, non-test `.go` files only, with test lines in parentheses where they matter.
- Notation: **Not inspected** means that column was not read for this doc. It is a gap in this doc, not a statement about the code.

## 1. Module table

| Module | Lines (test) | Key types / entry points | External contracts | Coupling |
|---|---|---|---|---|
| `cmd/server` | 960 (514) | `main.go`: flags at :152-181 (`-codex-login`, `-codex-device-login`, `-claude-login`, `-antigravity-login`, `-kimi-login`, `-kimi-ai-login`, `-xai-login`, `-copilot-login`, `-devin-login`, `-meta-login`, `-vertex-import`, `-siwc-bind`, `-discover*`, `-config`, `-password`, `-home-jwt`, `-tui`, `-standalone`, `-management-base-url`, `-local-model`, `-no-browser`, `-oauth-callback-port`, `-login-proxy`) | Env: `HOME_JWT`, `PGSTORE_DSN/SCHEMA/LOCAL_PATH`, `GITSTORE_GIT_URL/USERNAME/TOKEN/BRANCH/LOCAL_PATH`, `OBJECTSTORE_ENDPOINT/ACCESS_KEY/SECRET_KEY/BUCKET/LOCAL_PATH`, `DEPLOY` (:278-351) | internal/cmd, config, store, sdk/auth, tui, registry, managementasset |
| `internal/cmd` | 1,485 (597) | `run.go:34 StartServiceWithPluginHost` builds `cliproxy.NewBuilder()` and calls `service.Run`. Files: `*_login.go` for anthropic/antigravity/copilot/devin/kimi/meta/openai/openai_device/xai, plus `vertex_import.go`, `siwc_bind.go`, `discover.go` | SIGINT/SIGTERM; when a local password is set, keep-alive shutdown after 10 s idle (run.go) | sdk/cliproxy, internal/api |
| `sdk/cliproxy` (service) | 9,051 (24,576) | `builder.go`. `service_lifecycle.go:34 Run`, `:260 Shutdown`. `service_config.go:49 applyWatcherConfigUpdate`, `:194 applyConfigRuntime`, `:110 newRoutingSelectorWithExisting`. `service_executors.go` builds executors per provider (:357-462). Other files: `service_models.go`, `service_plugins.go`, `service_home.go`, `discovery_advertiser.go`, `pprof_server.go` | Builder/Service SDK API (docs/sdk-*.md) | Hub: api, auth Manager, executors, watcher, pluginhost, registry, home |
| `internal/api` | 5,468 (11,703) | `server.go:43 Server`, `:133 NewServer`, `:328 Start`, `:453 Stop`. `server_routes.go:46 setupRoutes`. `server_management.go:14`, `server_management_v8.go:12`. Other files: `protocol_multiplexer.go`, `mux_listener.go`, `redis_queue_protocol.go`, `response_compression.go`, `server_reload.go`, `interceptor_host.go` | Client HTTP/WS surface (§2) | sdk/api/handlers, management, pluginhost, wstunnel, client/codex/live, client/musecode |
| `internal/api/middleware` | 1,635 (2,704) | **Not inspected** | — | api |
| `sdk/api/handlers` (base) | 5,700 (11,269) | `handlers_execution.go:40 ExecuteWithAuthManager`, `:45 ExecuteImageWithAuthManager`, `:152 ExecuteCountWithAuthManager`. `handlers_stream.go:23 ExecuteStreamWithAuthManager`, `:79 ExecuteImageStreamWithAuthManager`. `model_execution.go:112 ExecuteModel`, `:150 ExecuteModelStream`, `:186/:210 ExecuteProtocol(Stream)WithAuthManager`. `stream_forwarder.go:149 ExecuteStreamWithPreFTKeepAlive`. Other files: `handlers_interceptors.go`, `handlers_routing.go` | — | auth Manager, pluginapi, translator |
| `sdk/api/handlers/openai` | 11,140 (26,151) | `openai_handlers.go:118` (ChatCompletions). `openai_responses_handlers.go:997` (Responses). `openai_responses_websocket*.go` (≈5.0k lines across 8 files). `openai_images_handlers.go` (2,257). `openai_videos_handlers.go` (1,153). `openai_speech_handlers.go` (259) | OpenAI Chat, Completions, Responses (HTTP + WS), Images, Videos, Audio speech | base handlers |
| `sdk/api/handlers/claude` | 824 (1,820) | `code_handlers.go:74` (ClaudeMessages), count_tokens | Anthropic Messages | base handlers |
| `sdk/api/handlers/gemini` | 722 (2,015) | `gemini_handlers.go:135 GeminiHandler`, `interactions_handlers.go` | Gemini `v1beta/models/*:action`, Interactions | base handlers |
| `internal/translator/*` + `sdk/translator` | ≈61k translators (+5,389 `common`); sdk/translator 712 | `translator.Register(from, to, reqFn, …)` in each `init.go`, e.g. `claude/openai/chat-completions/init.go:10` registers `(OpenAI, Claude, ConvertOpenAIRequestToClaude, …)`. Directory layout is `internal/translator/<to>/<from>` | Wire formats (§3) | executors, handlers |
| `internal/runtime/executor` | 57,149 (154,512) + `helps/` 33,072 (32,036) | `New*Executor` constructors and `Execute` / `ExecuteStream` per provider (§4) | Upstream URLs (§6) | auth Manager (`ProviderExecutor`), translator, thinking, signature, cache, wsrelay |
| `sdk/cliproxy/auth` (conductor) | 40,335 (97,037), 60 files | `conductor.go:18 ProviderExecutor`, `:126 Selector`, `:130 PluginScheduler`, `:163 Hook`, `:204 Manager`, `:292 NewManager`. Execution: `conductor_execution.go:339 Execute`, `:521 ExecuteCount`, `:598 ExecuteStream`. Selection: `conductor_selection.go:3131 pickNextMixed`. Cooldown: `conductor_cooldown.go:1661 MarkResult`, `:4436 applyAuthFailureState`. Refresh: `conductor_refresh.go:49 StartAutoRefresh`. Other files: `scheduler.go` (1,920), `selector.go` (2,812), `selector_weighted.go`, `session_cache.go`, `conductor_home*.go`, `oauth_model_alias.go`, `cooldown_state.go` | Auth JSON metadata (`type`, `email`, weight, excluded models, `refresh_interval_seconds`, …) | Core: executors, stores, pluginhost scheduler, home |
| `sdk/cliproxy/{executor,pipeline,session,usage,executionregistry}` | 913 / 64 / 3,942 / 1,630 / 544 | `executor.Request`, `Options`, `Response`, `StreamResult`. `usage/accounting.go`. Other entry points **not inspected** | — | conductor, handlers |
| `internal/thinking` (+ `provider/*`) | 3,628 (4,074); providers: antigravity 243, claude 213, codex 103, gemini 171, interactions 209, kimi 148, openai 103, xai 29 | `ApplyThinking()` in `apply.go`, with `suffix.go`, `types.go` (canonical `ThinkingConfig`), `validate.go`, `convert.go`, `strip.go`, `claude_effort_directive.go`, `google_extra_body.go`. Per-provider `ProviderApplier` (AGENTS.md) | Model-name suffix plus body thinking/effort fields | executors |
| `internal/auth/*` + `sdk/auth` | auth: antigravity 643, claude 2,688, codex 3,216, copilot 551, devin 926, kimi 822, meta 564, xai 856, vertex 293. sdk/auth 3,451 | `sdk/auth/interfaces.go`: `Authenticator{Provider, Login, RefreshLead}`, `LoginOptions`. Token stores: `filestore.go`, `store_registry.go` (`RegisterTokenStore`), `refresh_journal.go` | OAuth endpoints (§6). Callback routes `/anthropic/callback`, `/codex/callback`, `/antigravity/callback`, `/callback`, `/devin/callback` (server_routes.go:173-250) | conductor, management, cmd |
| `internal/config` | 8,609 (9,652) | `config.go:14 Config` (flat legacy field names internally). `config_load.go:17 LoadConfig`, `:47 LoadConfigOptional`. `config_v8.go` maps v8 paths ↔ legacy paths. `config_yaml.go`, `config_normalization.go`, `config_upload.go` | YAML v8 layout: `config-version: 8` and top-level `models, server, management, access, routing, requests, client, upstream, oauth, multimedia, observability, plugins` (config.example.yaml) | Every module |
| `internal/watcher` (+ `diff`, `synthesizer`) | 2,168 (4,552) + 1,708 + 1,422 | `watcher.go:130 NewWatcher`, `:160 Start`, `:88 AuthUpdate`. `config_reload.go:29 scheduleConfigReload`, `:51 reloadConfigIfChanged` (hash check), `:92 reloadConfig`. `events.go:109 handleEvent`. `synthesizer/file.go` (auth file → `coreauth.Auth`). `diff.BuildConfigChangeDetails` | fsnotify on the config file and auth dir | sdk/cliproxy service, conductor, pluginhost (auth parser) |
| `internal/store` | 5,325 (6,091) | `gitstore` (1,758) with `git_checkout/config/worktree/refresh_journal`. `postgresstore` (732) with `postgres_cooldown_store`, `postgres_refresh_journal`. `objectstore` (688) with `object_refresh_journal`. `config_mirror` (151) | Postgres DSN/schema; git remote/branch; S3-style endpoint/bucket | sdk/auth token store registry, config mirror |
| `internal/api/handlers/management` | 18,988 (28,905) | `handler.go:39 Handler`, `:76 NewHandler`, `:351 Middleware`, `:418 authenticateManagementKey`. `config_v8.go` (`ConfigV8`). `auth_files*.go`, `oauth_*.go`, `plugins.go`, `plugin_store*.go`, `logs.go`, `usage.go`, `api_key_usage.go`, `in_flight.go`, `quota.go`, `model_definitions.go`, `vertex_import.go` | §5 | config, conductor, pluginhost, sdk/auth |
| `internal/pluginhost` + `sdk/{pluginabi,pluginapi,pluginhost,pluginstore}` + `internal/pluginstore`, `internal/homeplugins` | 18,359 (34,361); sdk: 311 / 2,178 / 511 / 215; internal/pluginstore 2,784; homeplugins 858 | `pluginabi` method names (§7). `pluginapi.SchedulerPickRequest/Response`, `AuthParseRequest`. Host: `RegisterManagementRoutes`, `ServeManagementHTTP`, `ServeResourceHTTP`, `HasExecutorCandidateProvider`. 22 Go examples under `examples/plugin/*` | Plugin RPC method names; `X-CPA-SUPPORT-PLUGIN` header. C ABI exported symbols **not inspected** | api, conductor, watcher, service |
| `internal/registry` | 4,564 (4,372) | `SetLocalModelCatalogs`, `StartModelCatalogUpdaters`, `UpdateModelCatalogSources`, `RefreshModelCatalogs(WithPolicy)`, `GetCodexClientModels{JSON,Revision,Snapshot}`. Embedded `registry/models/models.json` | Remote catalog URLs / local files (`models:` config); `--local-model` disables remote updates | service, api model lists, management |
| `internal/discovery` | 4,668 (2,239) | `cmd.DoDiscoverWithOptions` (LAN discovery, docs/lan-discovery.md) | mDNS-style service type flag `-discover-service-type` | cmd, service `discovery_advertiser.go` |
| `internal/logging` | 4,611 (2,617) | **Not inspected**. Config fields: `logging-to-file`, `logs-max-total-size-mb`, `error-logs-max-files`, `debug` | `/v8/management/observability/logs*` | api, management |
| usage (`sdk/cliproxy/usage`, `internal/redisqueue`, `internal/kvstore`) | 1,630 / 619 / 1,272 | `usage/accounting.go`, `coreusage.WithSelectionID` (conductor_execution.go:1296). `redis_queue_protocol.go` in api (670) | Config: `usage-statistics-enabled`, `redis-usage-queue-retention-seconds`, `kv-store`. `/v8/management/observability/usage/*` | conductor, api, management |
| `internal/tui` | 4,894 (1,193) | `tui.NewLogHook`, `tui.NewClient`, `tui.Run` (main.go:727-793) | `--tui`, `--standalone`; talks to the management API on the local port | management API |
| `internal/home` | 3,983 (6,122) | CLIProxyAPIHome control plane (bootstrap, RESP, dispatch). Conductor side: `conductor_home*.go`, `pickNextViaHome` (conductor_home.go:1038), `executeHome` (conductor_home_execution.go:16) | `HOME_JWT`; `cfg.Home.Enabled` disables local auth load and the watcher (service_lifecycle.go:61-109, 204) | conductor, service, api model lists |
| `internal/wstunnel` / `internal/wsrelay` | 1,672 (3,456) / 874 (607) | `/v1/tunnel` (`handleWebsocketTunnel`, server_routes.go:629). wsrelay `Manager` used by `NewAIStudioExecutor(cfg, id, relay)` | docs/websocket-tunnel.md; config `ws-auth` | api, aistudio executor |
| `internal/signature` / `internal/cache` | 3,951 (4,816) / 3,405 (3,090) | Signature: reasoning/thinking signature handling. Cache: request-signature caching (AGENTS.md). Entry points **not inspected** | Config `antigravity-signature-cache-enabled`, `antigravity-signature-bypass-strict` | executors (antigravity/claude replay) |
| `internal/client/*` | codex/live 3,971, codex/models 1,144, codex/optimize-multi-agent-v2 1,371, codex/tool-schema 821, codex/apply-patch 117, musecode 1,877, grokbuild 162, claude/models 100 | `codexlive.NewHandler` (realtime), `musecode.NewHandler` | `/v1/realtime*`, `/v1/live`, `/muse-code/*` | api, conductor |
| Misc | util 7,321; misc 1,555; clienterror 583; managementasset 452; access 127 + config_access 141; sdk/access 354; httpwire 376; modelconfig 237 | `managementasset.StartAutoUpdater` (main.go:725). `sdkaccess.Manager` → `AuthMiddleware` | — | — |

## 2. Client-facing endpoints (`internal/api/server_routes.go`)

- Health and UI: `GET/HEAD /healthz` (:55-56), `GET /management.html` (:58), `GET /` (:159).
- `/v1` group with `AuthMiddleware(accessManager)` (:69-95):
  - `GET /models` (unified OpenAI/Anthropic), `GET /models/*model`
  - `POST /chat/completions`, `/completions`
  - `POST /images/generations`, `/images/edits`
  - `POST /videos`, `/videos/generations`, `/videos/edits`, `/videos/extensions`; `GET /videos/:request_id` (xAI videos)
  - `POST /audio/speech`, `/tts`
  - `POST /messages`, `/messages/count_tokens`
  - `GET /responses` (websocket), `POST /responses`, `POST /responses/compact`
  - `POST /alpha/search`
  - `POST /live`, `GET /live/:call_id`
- `/v1/tunnel`: GET plus other methods (:98-100).
- `/v1/realtime`:
  - Realtime WS and HTTP routes (:105-118): `GET/POST /v1/realtime`, `/calls`, `/calls/:call_id`, `/translations`
  - Routes under standard auth: `client_secrets`, `sessions`, `transcription_sessions`, plus SIP controls `hangup`, `accept`, `reject`, `refer`
- `/openai/v1`: `POST /videos`, `GET /videos/:video_id`, `GET /videos/:video_id/content` (:120-125).
- `/backend-api/codex` (Codex direct): `GET`/`POST /responses`, `POST /responses/compact`, `POST /alpha/search` (:129-135).
- `/muse-code` (auth): `GET /models`, `GET /config`, `POST /search`, `POST /browser_open` (:139-145).
- `/v1beta` (auth): `GET /models`, `POST /interactions`, `POST`/`GET /models/*action` (:149-155).
- OAuth callbacks: `/anthropic/callback`, `/codex/callback`, `/antigravity/callback`, `/callback`, `/devin/callback` (:173-250).
- SDK extension point: `AttachWebsocketRoute(path, handler)` (:587). The service uses it for the wsrelay gateway (service_lifecycle.go:156-157).

## 3. Translator matrix (`internal/translator/<to>/<from>`)

Registration form: `translator.Register(from, to, requestFn, …)`, for example `claude/openai/chat-completions/init.go:10`.

| from → to | antigravity | claude | codex | gemini | openai (compat) |
|---|---|---|---|---|---|
| Claude messages | ✓ (3,032) | — (native) | ✓ (2,833) | ✓ (1,550) | ✓ (2,009) |
| Gemini | ✓ (1,725) | ✓ (1,476) | ✓ (1,630) | ✓ passthrough/normalize (463) | ✓ (1,760) |
| Gemini Interactions | ✓ (2,267) | ✓ (1,198) | ✓ (1,527) | ✓ (2,750) | ✓ chat (1,699) / responses (2,981) |
| OpenAI chat-completions | ✓ (1,718) | ✓ (1,347) | ✓ (2,008) | ✓ (1,587) | ✓ (107) |
| OpenAI responses | ✓ (475) | ✓ (5,505) | ✓ (607) | ✓ (5,971) | ✓ (3,539) |

- Also present: `interactions/claude` (1,071), plus shared code in `common` (5,389) and `gemini/common` (85).
- No translator directories exist for xai, kimi, copilot, devin, meta, or vertex as targets.

## 4. Executors per provider (registration: `sdk/cliproxy/service_executors.go:357-462`)

| Provider key | Executor | Execute / ExecuteStream | Notes |
|---|---|---|---|
| `codex` | `CodexAutoExecutor` (`codex_websockets_executor.go:51`), which wraps `CodexExecutor` (HTTP) and `CodexWebsocketsExecutor` | `codex_executor_execute.go:101`, `codex_executor_stream.go:22`, `codex_websockets_execute.go:20` | Also images (`codex_openai_images.go`) and `/backend-api/codex` |
| `claude` | `ClaudeExecutor` (`claude_executor.go:408`) | `claude_executor_execute.go:20`, `claude_executor_stream.go:24` | Includes cloaking (4,565 lines), signing, fingerprint policy, thinking replay |
| `gemini` / `GeminiInteractions` | `GeminiExecutor` (`gemini_executor.go:58`, `:63`) | `:129`, `:303` | API key |
| `vertex` | `GeminiVertexExecutor` (`gemini_vertex_executor.go:245`) | `:296`, `:324` | Service account / API key. `vertex-api-key`; `-vertex-import` |
| `aistudio` | `AIStudioExecutor` (`aistudio_executor.go:44`) | `:126`, `:228` | Over the wsrelay gateway. Registered only when `wsGateway != nil` |
| `antigravity` | `AntigravityExecutor` (`antigravity_executor.go:69`) | `antigravity_executor_execute.go:26`, `_stream.go:25` | Credits handling, reasoning replay (3,798) |
| `kimi` (`kimi-ai`, `kimi.ai`, `kimi.com`) | `KimiExecutor` (`kimi_executor.go:39`) | `:105`, `:247` | OAuth |
| `xai` | `XAIAutoExecutor` (`xai_websockets_executor.go:2082`), which wraps `XAIExecutor` and `XAIWebsocketsExecutor` | `xai_executor_execute.go:20`, `_stream.go:20` | Media/speech/videos |
| `copilot` | `CopilotExecutor` (`copilot_executor.go:32`) | `copilot_executor_response.go:18`, `:86` | GitHub OAuth |
| `devin` | `DevinExecutor` (`devin_executor.go:80`) | `:238`, `:365` | Codeium wire (`helps/devin_wire.go`) |
| `meta` | `MetaExecutor` (`meta_executor.go:58`) | `meta_executor_execute.go:139`, `_stream.go:20` | OAuth |
| openai-compat / unknown provider | `OpenAICompatExecutor(providerKey)` (`openai_compat_executor.go:58`) | `:104`, `:359` | Used when the plugin host has no executor candidate for the provider (:438-446) |

- Every executor implements the `ProviderExecutor` interface: `Identifier`, `Execute`, `ExecuteStream`, `Refresh`, `CountTokens`, `HttpRequest` (conductor.go:18-24).
- **Gemini CLI, Qwen and iFlow:** no executor or OAuth package for these exists at this commit. Auth files with `type: gemini` are relabelled `gemini-cli` and skipped by the built-in synthesizer unless a plugin auth parser handles them (`watcher/synthesizer/file.go:118-120`, `:239-240`).

## 5. Management API (`/v8/management`, `server_management_v8.go`)

**Auth** (`handler.go:351-506`):
- Key sources, in order: `Authorization: Bearer <key>` (or the raw header value), then `X-Management-Key`.
- Response headers: `X-CPA-VERSION`, `X-CPA-COMMIT`, `X-CPA-BUILD-DATE`, `X-CPA-SUPPORT-PLUGIN`, plus the server-id header.
- Accepted credentials: the `MANAGEMENT_PASSWORD` env secret, a hashed config secret, or the local password (localhost only).
- Remote clients are refused unless remote management is allowed.
- After 5 failures an IP is banned for 30 minutes.

**Route groups** (47 registrations):
- **OAuth callback:** `GET`/`POST /oauth/callback`. These sit outside the auth middleware and only pass the availability check.
- **config:** `GET`/`PUT`/`PATCH /config`; `GET`/`PUT /config.yaml`; `GET`/`PUT`/`PATCH`/`DELETE /config/*path`. The path mirrors the v8 YAML tree.
- **server:** `server-id`, `latest-version`.
- **requests:** `POST /requests/api-call`.
- **routing:** `POST /routing/cooldown/reset`, `GET /routing/model-definitions/:channel`, `POST /routing/model-definitions/refresh`, `POST /models/refresh`.
- **observability:** `GET`/`DELETE /logs`, `/logs/errors[/:name]`, `/logs/requests/:id`, `/usage/api-keys`, `/usage/queue`, `/requests/in-flight`.
- **credentials:**
  - `GET`/`POST`/`DELETE /credentials`
  - `/credentials/models`, `/credentials/download`
  - `PATCH /credentials/status`, `PATCH /credentials/fields`
  - `POST /credentials/refresh`, `POST /credentials/verify`
- **oauth:** `POST /oauth/import`, `GET`/`POST /oauth/auth-url`, `POST /oauth/siwc/bind`, `/oauth/siwc/status`, `/oauth/status`, `DELETE /oauth/session`.
- **plugins:** `GET /plugins`, `DELETE /plugins/:id`, `GET /plugins/store`, `POST /plugins/store/:id/install`, `GET`/`POST`/`DELETE /plugins/:id/quota`.

**Legacy `/v0/management`:** 142 routes, deprecated (AGENTS.md). Plugin-owned management routes are served through NoRoute under `/v0/management/*` and `/v0/resource/plugins/*` (`server_management.go:255-305`).

## 6. Upstream / OAuth endpoints (string constants)

- **Claude:** API `https://api.anthropic.com`; OAuth `claude.ai/oauth/authorize`, `platform.claude.com/v1/oauth/token`.
- **Codex:** API `https://chatgpt.com/backend-api/codex`; OAuth `auth.openai.com/oauth/{authorize,token}`.
- **Gemini:** `https://generativelanguage.googleapis.com`.
- **Vertex:** `https://aiplatform.googleapis.com`, plus regional `https://%s-aiplatform.googleapis.com` and `aiplatform.%s.rep.googleapis.com`.
- **Antigravity:** `https://cloudcode-pa.googleapis.com`, `daily-cloudcode-pa(.sandbox).googleapis.com`; Google OAuth scopes.
- **Copilot:** `api.github.com`, `api.individual.githubcopilot.com`.
- **Devin:** `app.devin.ai`, `api.devin.ai`, `server.codeium.com`.
- **Kimi:** `auth.kimi.{com,ai}`, `api.kimi.{com,ai}/coding`.
- **Meta:** `api.meta.ai/v1`, `auth.meta.com`.
- **xAI:** `api.x.ai/v1`, `cli-chat-proxy.grok.com/v1`, `auth.x.ai`; version lookup via `registry.npmjs.org/@xai-official/grok/latest`.

## 7. Plugin RPC contract (`sdk/pluginabi` method constants)

- **plugin:** `plugin.register`, `plugin.quiesce`, `plugin.reconfigure`, `plugin.shutdown`.
- **model:** `model.register`, `model.static`, `model.for_auth`, `model.route`.
- **auth:** `auth.identifier`, `auth.parse`, `auth.login.start`, `auth.login.poll`, `auth.refresh`.
- **frontend_auth:** `frontend_auth.identifier`, `frontend_auth.authenticate`.
- **scheduler:** `scheduler.pick`, `scheduler.continuity`.
- **executor:** `executor.identifier`, `executor.execute`, `executor.execute_stream`, `executor.count_tokens`, `executor.http_request`.
- **request:** `request.translate`, `request.normalize`, `request.intercept_before`, `request.intercept_after`, `request.patch_body_before`, `request.patch_body_after`, `request.complete`.
- **response:** `response.translate`, `response.normalize_before`, `response.normalize_after`, `response.intercept_after`, `response.intercept_stream_chunk`.
- **other:** `websocket.response_event`, `thinking.identifier`, `thinking.*`.

The complete list after `thinking.*`, the host-callback method names, and the C ABI symbol names were not captured for this doc.

## 8. Credential pool, selection, cooldown, refresh

- **Selectors** (`service_config.go:110-135`): `round-robin` (default), `weighted-round-robin`, and `fill-first`. Each can be wrapped by `SessionAffinitySelector`, configured with TTL, subagent affinity and rebind-on.
- **Selection fast path:** `scheduler.pickMixed` (conductor_selection.go:3193).
- **Legacy path:** `pickNextMixedLegacy` (:2916). It is used when a plugin scheduler is present, or when route/request-aware selection is needed (:3140, :3184).
- **Home mode:** `pickNextViaHome` (:3135).
- **Retry** (`conductor_execution.go:380-503`):
  - Limits come from `retrySettings()` (conductor_selection.go:1579): `request-retry`, `max-retry-credentials`, `max-retry-interval`.
  - Eligibility per attempt: `retryAllowedForRequest` (:1822).
  - Fallbacks: bounded cooldown wait and Antigravity credits fallback (:490).
- **Cooldown** (`conductor_cooldown.go:4436-4600`):

  | Upstream result | Cooldown |
  |---|---|
  | 401, 402, 403 | 30 min |
  | 404 | 12 h, or Retry-After if present |
  | 429 | Quota backoff: 1 s × 2^level, capped at 30 min (`conductor_refresh.go:40-41`, `nextQuotaCooldown` :4698) |
  | 408 / 5xx / 52x | `transientErrorCooldown` = 1 min |

  Related config: `disable-cooling`, `transient-error-cooldown-seconds`, `save-cooldown-status` (restored at startup, service_lifecycle.go:95-96).
- **Refresh:** `StartAutoRefresh` is started with 15 min (service_lifecycle.go:104-105); the per-auth check runs every 5 s (`refreshCheckInterval`). Other refresh constants:
  - max concurrency 16
  - pending backoff 1 min
  - failure backoff 5 min
  - `invalid_grant` backoff 1 min to 30 min
- **401 during a request:** `tryRefreshAfterUnauthorized` (conductor_refresh.go:1441) runs once and then the request is re-executed (conductor_execution.go:1424-1434).
- **Refresh leads** (`sdk/auth/*.go RefreshLead`):

  | Provider | Lead |
  |---|---|
  | antigravity | 30 min |
  | claude | 4 h |
  | codex | 96 h (`CodexOuterRefreshLead`; SIWC 5 min) |
  | copilot | 5 min |
  | kimi | `kimiRefreshLead` |
  | xai | `xaiauth.RefreshLead()` |
  | devin, meta | nil (no proactive lead) |

  A per-auth override comes from metadata `refresh_interval_seconds`.

## 9. Config hot reload

- **Trigger:** an fsnotify event calls `scheduleConfigReload`, debounced by 150 ms (watcher.go:124, config_reload.go:29). Other debounce windows: auth remove 1 s, replace check 50 ms, server update 1 s.
- **Change check:** `reloadConfigIfChanged` (:51) skips the reload when the SHA hash (`config.ComputeSourceHash`) is unchanged.
- **Reload:** `reloadConfig` (:92) re-resolves the auth dir and logs `diff.BuildConfigChangeDetails`. It re-syncs the auth-dir watch if the dir changed, then calls `reloadClients(authDirChanged, affectedOAuthProviders, forceAuthRefresh)`.
- **Service side:** `applyWatcherConfigUpdate` → `applyConfigRuntime` (service_config.go:194). That step applies:
  - discovery
  - kv-store
  - plugin runtime config
  - re-registered executors
  - config API-key auths
  - plugin model runtime
  - the `OnConfigApplied` hook
- **Management saves** trigger the same reload path: `reloadConfigAfterManagementSave`, handler.go:274.

## 10. Request lifecycle (non-stream OpenAI chat example)

1. `cmd/server/main.go:572` `config.LoadConfigOptional`.
2. `main.go:643-649` registers a token store: Postgres, object, git, or the default file store.
3. `main.go:819` `cmd.StartServiceWithPluginHost`, then `internal/cmd/run.go:34` builder `Build()` and `service.Run`.
4. `sdk/cliproxy/service_lifecycle.go:34 Run`. Startup order:
   1. `:91` `coreManager.Load`
   2. `:94` config API-key auths
   3. `:100` `registerAvailableExecutors`
   4. `:105` `StartAutoRefresh`
   5. `:140` `api.NewServer`
   6. `:182` `server.Start`
   7. `:212-228` watcher start
5. `internal/api/server.go:133 NewServer`, then `server_routes.go:46 setupRoutes`, which registers `/v1` with `AuthMiddleware` (:69-70) and `POST /v1/chat/completions` (:77).
6. `sdk/api/handlers/openai/openai_handlers.go:118` (ChatCompletions), then `sdk/api/handlers/handlers_execution.go:40 ExecuteWithAuthManager`. The stream variant goes to `handlers_stream.go:23`.
7. `sdk/cliproxy/auth/conductor_execution.go:339 Manager.Execute`, in this order:
   1. `:357` home branch (`executeHome`)
   2. `:365` retry settings
   3. `:380` attempt loop
   4. `:388` `executeMixedOnce` (:1233)
8. `executeMixedOnce` does the per-credential work:
   1. `:1278` `pickNextMixed` (conductor_selection.go:3131)
   2. `:1293` `WithAuthTransport`
   3. `:1299` alias / prepared models
   4. `:1311` `prepareRequestAuth`
   5. `:1414` `executor.Execute`
9. Provider executor, for example `internal/runtime/executor/claude_executor_execute.go:20`. It translates the request via the `internal/translator/claude/openai/chat-completions` registration (init.go:10), applies thinking (`internal/thinking/apply.go`), and calls `https://api.anthropic.com`.
10. On 401: `conductor_execution.go:1424` `tryRefreshAfterUnauthorized`, then re-execute at `:1434`.
11. Result: `:1470` `MarkResult` (conductor_cooldown.go:1661), then `applyAuthFailureState` (:4436) for failures. The retry loop continues or returns to the handler.

## 11. External contracts list

1. Client APIs: OpenAI Chat/Completions/Responses (HTTP + WS) / Images / Videos / Audio, Anthropic Messages + count_tokens, Gemini v1beta + Interactions, Codex backend-api, OpenAI Realtime, Muse Code, `/v1/tunnel` (§2).
2. Management API v8 and the deprecated v0 (§5). Management headers `Authorization` / `X-Management-Key`. Env `MANAGEMENT_PASSWORD`.
3. Config YAML v8 layout (`config-version: 8`), with legacy aliases mapped in `config_v8.go`.
4. Auth JSON files in `auth-dir` (`type` → provider; per-account weight, excluded models, refresh interval).
5. Store env contracts: `PGSTORE_*`, `GITSTORE_*`, `OBJECTSTORE_*`, `HOME_JWT`, `DEPLOY`.
6. Upstream provider HTTP/WS APIs and OAuth endpoints (§6).
7. Plugin RPC method set (§7) and the plugin store (`plugins.store-sources`, `store-auth`).
8. Model catalog sources (`models:`), the embedded `internal/registry/models/models.json`, and the `--local-model` switch.
9. CLI flags (§1, cmd/server) and OAuth callback routes.
