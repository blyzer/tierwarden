# freellmapi engine discovery

- Target: `freellmapi` @ `0d64e07b829e5d33b5d4db037ad841844073d5b1` (clean tree)
- Scope: `server/src` (non-test), `client/src/pages`
- All paths are relative to `freellmapi/`. `file:N` means the line in that file at this commit. Sizes are line counts.
- Server non-test total: 75,412 lines across 325 files (`git ls-files server/src | grep -v __tests__ | xargs wc -l`).

---

## 1. Request lifecycle (`POST /v1/chat/completions`)

Handler: `server/src/routes/proxy.ts:1900`. The other surfaces (section 4) reuse the same router and fallback loop.

### 1.1 Ingress and mounting (`server/src/app.ts`)
| Step | Location |
|---|---|
| Host guard, helmet, `collapseDoubledV1Prefix`, CORS, `express.json({limit:'10mb'})` | app.ts:133, 156, 215, 216, 236 |
| `clientContextMiddleware` | app.ts:240 |
| Ollama paths rate-limited, then `ollamaRouter` at root | app.ts:249-253 |
| `/api/*` admin routers, each behind `requireAuth` | app.ts:271-323 |
| `/v1/t/:token` URL-token router | app.ts:343-344 |
| `/v1` proxy rate limiter → `anthropicRouter` → `proxyRouter` → `moderationRouter` → `responsesRouter` | app.ts:349, 355, 356, 358, 360 |
| `/v1beta` → `geminiRouter`; `/mcp` → `mcpRouter` | app.ts:363-364, 371-372 |

### 1.2 Auth
- `requireInferenceAuth` is at proxy.ts:73. It calls `resolveAuth` (`lib/system-prompt.ts:56-70`).
- A token is accepted in two cases:
  - it equals the unified key (`settings.unified_api_key`, `db/index.ts:265`), giving kind `unified`;
  - it has the client-profile prefix and matches `client_profiles.token_hash` on an enabled profile, giving kind `profile`.
- A profile's `system_prompt` is prepended by `prependSystemPrompt` (`lib/system-prompt.ts:79`, called at proxy.ts:2080).

### 1.3 Pre-routing (first call site of each step in the chat handler)
`safeParse` 1913 → `resolveListedClaudeAlias` 1937 → `resolveModelGroupCandidates` 1939 → `pickSamplingParams` 1952 → `compressRequest` 2063 → `maybeInjectSystemDate` 2073 → `prependSystemPrompt` 2080 → `normalizeMessageImages` 2085 → `estimateInputTokens` 2093 → vision gate `hasEnabledVisionModel` 2101 → `routingReserveTokens` 2119 → tools gate `hasEnabledToolsModel` 2128 → `applyTokenBudget` 2145 → **fusion branch** `isFusionModel` 2180 / `runFusion` 2203 → response cache `parseCacheDirective` 2312 / `computeCacheKey` 2317 / `getCachedResponse` 2362 → idempotency `normalizeIdempotencyKey` 2384 … `lookupIdempotencyReplay` 2399 → `resolveRoutingChain` 2431 (auto only) → context handoff 2439 → sticky model 2485-2552 → `newFallbackState` 2566 → `applyDecisionRouting` 2582 → `runFallbackLoop` 2585.

### 1.4 Model selection (auto vs named)
- `resolveRoutingChain` is at `services/router.ts:1495-1544`:
  - `model` absent, `auto`, an `auto:` with an empty suffix, or any non-`auto:` string: the active chain.
  - `auto:<axis>`: global sort. Aliases are in `GLOBAL_SORT_ALIASES` (router.ts:1343-1349, mapping to smart/fast/cheap/reliable/balanced). Each axis maps to a preset strategy in `GLOBAL_AXIS_STRATEGY` (1356-1362). An empty result returns 400.
  - `auto:<profile>`: `getChainByProfileName`. Returns 400 if the profile is unknown or has no enabled models.
- **Active chain** (`getActiveChain`, router.ts:1388-1422):
  - with an active profile: `profile_models JOIN models JOIN profiles`, which carries `profiles.routing_strategy`;
  - otherwise: `fallback_config JOIN models`;
  - both are ordered by `priority`. The result is cached in `chainCache` (1381).
- **Named model** (proxy.ts:2489-2552):
  - If unify is on (`isUnifyEnabled`), the model is resolved through model groups.
  - Otherwise `SELECT id FROM models WHERE model_id=? AND enabled=1` (2534).
  - Errors:
    - 404 `model_not_found` when the model is disabled or not in the catalog (2538-2546);
    - 503 `no_providers_configured` when a group has enabled members but none has a key (2506-2510);
    - 404 when every group member is disabled (2515-2519).
- **Pinning is soft.** `routeRequest` moves the preferred model to the front of the chain (router.ts:2338-2344). If it is not in the chain, it is looked up directly and prepended, unless tombstoned `upstream_eol` (2349-2372). The rest of the chain stays as the fallback. There is no strict-pin flag on the chat path.

### 1.5 `routeRequest` (router.ts:2267-2507)
1. **Strategy.** `strategyOverride`, else the profile preset, else `effectiveRoutingStrategy()` (2278-2281). The stats cache refreshes unless the strategy is `priority` (2282).
2. **Order.** Filter to `enabled` entries, then call `orderChain` (2284-2286).
3. **Explore.** With probability `EXPLORE_CHANCE = 0.1` (566), one under-sampled model (< `EXPLORE_MIN_SAMPLES = 5`, 569) is moved to the front. This requires a non-priority strategy, explore enabled, and no degraded mode (2304-2335).
4. **Preferred/pinned model** goes to the front (2338-2374).
5. **Routable filter.** Only platforms with at least one usable key count (`usableKeyCountsByPlatform`). The skipped platforms are listed in the 429 detail (2386-2399).
6. **Deferral.** Tool-benched and context-margin entries are moved to the back (2418-2428).
7. **Walk with gates**, each failure added to a `diag` line:
   - skipModels / skipPlatforms (2436, 2443);
   - vision (2447) and tools (2454);
   - structured output on platforms that drop `response_format` (2462);
   - strict context window × `CONTEXT_WINDOW_SAFETY_FACTOR = 1.25` (1947; check 2475-2482);
   - `tpm_limit` smaller than the estimate (2490).
   Each surviving entry goes to `selectKeyForModel` (2496).
8. **Exhaustion.** `RouteError(summarizeExhaustion(...), 429, diag)` (2502-2506).

### 1.6 Ranking (intelligence / speed / reliability)
- **Strategies** (`services/scoring.ts:36`): `priority | balanced | smartest | fastest | reliable | custom | decision`. Default is `balanced` (64).
- **Presets** (`BANDIT_PRESETS`, scoring.ts:49-59), as reliability / speed / intelligence:

  | Preset | reliability | speed | intelligence |
  |---|---|---|---|
  | balanced | 0.5 | 0.25 | 0.25 |
  | smartest | 0.35 | 0.1 | 0.55 |
  | fastest | 0.35 | 0.55 | 0.1 |
  | reliable | 0.7 | 0.15 | 0.15 |

- **`priority` strategy** (`orderChain`, router.ts:1261-1301): sort by `priority` + in-memory penalty, no bandit.
- **Other strategies** (`orderChain` 1309-1328):
  - optional task re-weighting (`taskAdjustedWeights`, `TASK_WEIGHT_SHARE = 0.3`, scoring.ts:207);
  - `applyReliabilityFloor` (router.ts:1224);
  - score each entry, then sort by `match_tier`, then score descending, then `priority`.
- **`scoreChainEntry`** (router.ts:1148-1215):
  - *reliability*: Beta-posterior sample (`reliabilityPosterior` + `sampleBeta`, i.e. Thompson sampling) over successes/failures, plus an optional community prior. Prior is 1/1 (scoring.ts:264-265).
  - *speed*: `speedScore(tokPerSec, avgTtfbMs)`. Constants: `SPEED_SCALE_TOK_S 60`, `TTFB_BEST_MS 300`, `TTFB_WORST_MS 5000`, `SPEED_PRIOR 0.6` (scoring.ts:303-309).
  - *intelligence*: `tierValue(size_label)*1000 − sqrt(intelligence_rank)*RANK_SCALE`, min-max normalised over the chain (scoring.ts:384, 400-411). Tier values: Frontier 4, Large 3, Medium 2, Small 1.
  - *headroom*: min of two factors.
    - monthly: `models.monthly_token_budget` × usable key count, compared with used tokens (router.ts:1178-1184);
    - rate window: rpm/rpd/tpm/tpd used fraction (1191-1197).
    - Floor 0.1, ramp start 0.2 (scoring.ts:421-422).
  - *rateLimit*: damping from the model penalty (`MAX_PENALTY 10`, `RATE_LIMIT_MAX_DAMP 0.6`, scoring.ts:485-486).
  - `combineScore` = weighted mean of the three axes × headroom × rateLimit (scoring.ts:534-541). Then `applyModelWeightOverride`.
- **Peak hours:** default window 18→6 UTC. During it, `PEAK_SPEED_TO_RELIABILITY 0.6` shifts speed weight to reliability. `fastest` and `reliable` are exempt (scoring.ts:90-121).
- **Speed-rank writeback:** `writeObservedSpeedRanks` (router.ts:1083), active once a model has at least `SPEED_RANK_MIN_SAMPLES = 20` samples (1068).
- **`decision` strategy** (`services/routing-decision.ts`):
  - A decision model picks one of four presets per request (`DECISION_PRESETS`, 20).
  - Timeout is 1500 ms (25) and the minimum probability is 0.5 (24).
  - Picks are cached for 30 min, up to 500 entries (34-35).
  - On doubt, timeout or error the request routes as Balanced (header comment 1-12).

### 1.7 Key selection and quota checks (`selectKeyForModel`, router.ts:1646-1809)
**Preconditions**
- Provider registered (1650) and `supportsChat !== false` (1659).
- Keys: `api_keys WHERE platform=? AND enabled=1 AND status IN ('healthy','unknown')` (1664-1666).
- Per-key `model_scope_json` filter (1676).

**Key order**
- `orderKeysByScore` (`KEY_SCORE_WEIGHTS` reliability 0.75, speed 0.25; 1550, 1560), otherwise round-robin (1702-1704).
- `orderKeysByRemainingQuota` when quota weighting applies (1710-1713).

**Per-key gates, in order** (skip-reason tags in brackets)
| # | Check | Tag | Line |
|---|---|---|---|
| 1 | custom endpoint key match | | 1727 |
| 2 | already failed this request | | 1730 |
| 3 | `isOnCooldown` | `cooldown` / `checkin-required` | 1732-1738 |
| 4 | `canUseProvider` | `provider-daily-cap` | 1740 |
| 5 | `canUseProviderMinute` | `provider-minute-cap` | 1744 |
| 6 | `canUseKeyConcurrency` | | 1748 |
| 7 | `canMakeRequest` | `rpm/rpd-limit` | 1749 |
| 8 | `canUseTokens` | `tpm/tpd-limit` | 1750 |
| 9 | `canUseProviderTokens` | | 1751 |
| 10 | `checkMonthlyBudget` | `monthly-budget-cap` | 1756 |
| 11 | decrypt; on failure sets `status='error'` | | 1758-1765 |
| 12 | Cloudflare neuron cap | | 1770 |
| 13 | resolve the custom provider by `base_url` | | 1772-1775 |
| 14 | `reserveMonthlyBudget` | | 1781 |
| 15 | `acquireLease` | | 1783 |

It returns a `RouteResult` with `release()` = release lease + budget (1784-1800). If every key fails, it writes a skip-tally diag line (1806-1807).

**Rate-window accounting (`services/ratelimit.ts`)**
- `canMakeRequest` (360-380): rpm over a 1-minute window and rpd over the daily window. In-flight leases are counted.
- `canUseTokens` (382-404): tpm/tpd checked as used + in-flight + estimate.
- Daily window: since Pacific midnight for `google`, a rolling 24 h otherwise (`dailyWindowMs`, 67-68).
- Usage is persisted in `rate_limit_usage` (INSERT 265-268). Rows older than 1 day are pruned at most once per minute (251, 272-274).
- Provider-level caps: daily requests 644/714, minute 655/738, daily tokens 664/832. Key concurrency is at 146-195.

### 1.8 Monthly budgets (two separate mechanisms)
1. **Per model:** `models.monthly_token_budget`. It is parsed by `lib/budget.ts` and used only as the headroom factor in scoring (router.ts:1178-1184).
2. **Per key:** `api_keys.monthly_request_cap` and `monthly_token_cap` (migration 20260904; `services/key-budget.ts:53-58`).
   - Usage lives in `key_monthly_usage(key_id, month, requests, tokens)` (82, 93-97).
   - `checkMonthlyBudget` (108) returns `monthly_request_cap` or `monthly_token_cap` with `retryAfterSec = secondsUntilNextMonth` (122-126).
   - `reserveMonthlyBudget` (132) holds the reservation until `release()`.

### 1.9 Cooldowns and Retry-After
- **Ladder** for the same platform:model:key within 24 h: 2 min → 10 min → 1 h → 1 day (`COOLDOWN_DURATIONS`, ratelimit.ts:930-935; `getNextCooldownDuration` 981-989).
- **Fixed durations:**
  - transient: 90 s (996);
  - unknown-limit cap: 10 min (1007);
  - local endpoint: 5 s (1104, 1177-1178);
  - payment-required: 1 day (1014);
  - model-forbidden: 1 day (1027).
- **Operator ceiling:** setting `routing_cooldown_ceiling_ms`, clamped to [1 min, 1 day] (947-949).
- **Decision** (`getCooldownDecisionForLimit`, 1163-1219):
  - The ladder is used only when rpd/tpd are exhausted or the null-limit hit heuristic fires. Otherwise the transient 90 s applies.
  - A Retry-After longer than the base wins as source `authoritative`, capped at 1 day (1215-1216).
- **Sources:** `heuristic | authoritative | credit | tier | checkin` (914).
- **Storage:** persisted in `rate_limit_cooldowns`, plus an in-memory map.
  - The upsert never lets a heuristic overwrite a non-heuristic expiry that is still live (1251-1267).
- **Retry-After parsing:** `providers/base.ts`
  - `parseRetryAfterMs` (37): header value, with units ms/s/m/h (62-65);
  - `parseStatedRetryMs` (115): from the body;
  - `providerHttpError` (156) sets `ProviderHttpError.retryAfterMs` (22).

### 1.10 Fallback chain (`lib/fallback-loop.ts`)
**Limits**
| Limit | Value | Line |
|---|---|---|
| `FALLBACK_MAX_RETRIES` | 20 | 73 |
| Time budget (setting `fallback_time_budget_ms`) | 45 s | 176, 193 |
| Streaming attempt-silent cap (setting `fallback_attempt_silent_ms`) | 60 s | 235, 239 |
| Model bench | 3 failures in 15 min → benched 10 min | 90-92 |
| Truncation streak | 3 → 5-min bench | 413, 417 |
| Auth-failure cooldown | 5 min | 717 |
| Model-not-found threshold per platform | 3 | 314 |

**State and hooks**
- `FallbackState` (268-294): `skipKeys` (`platform:model:key`), `skipModels`, `skipPlatforms`, observed/estimated tokens, `toolRejects`, `modelNotFoundPlatforms`.
- `FallbackHooks` (1363-1462): `route`, `dispatch`, `logFailure`, `onFatal`, `onRoutingExhausted`, `onExhausted`, plus budget and streaming options.

**Loop** (`runFallbackLoop` 1472; attempts in `runFallbackLoopAttempts` 1491)
- Each iteration calls `hooks.route(attempt)`, which in chat is `routeRequest` with the current skip sets (proxy.ts:2593-2606).
- Error branches:
  - stall → `recordRetryableFailure` (1750);
  - auth → `recordAuthFailure` (1778);
  - retryable → `recordRetryableFailure` (1785), which sets the cooldown (616) and updates the skip sets (515-610);
  - anything else → `onFatal` (1821).
- A consecutive-failure breaker stops the loop (1518-1533).
- Per-request attempts are persisted by `persistRequestAttempts` (1487).

**Model penalties:** `recordModelFailure` (router.ts:294), `recordRateLimitHit` (312), `recordSuccess` (319). Applied when no other usable key exists (fallback-loop.ts:695-702).

**Logging:** `logRequest` is called on success and error (proxy.ts:2803, 3116, 3145, 3380, 3397).

### 1.11 Key vault, per-key settings, keyless providers
- **Encrypted storage:** keys are stored as `api_keys.encrypted_key`, `iv`, `auth_tag` (baseline:120).
  - `encrypt()` returns `{encrypted, iv, authTag}` (`lib/crypto.ts`, 266 lines).
  - Decryption is cached by `cachedDecrypt` (router.ts:1638).
  - Rotation: `scripts/rotate-encryption-key.ts` (349).
- **Per-key columns:** `base_url` (custom), `model_scope_json`, proxy URL (`decryptProxyUrl`, `lib/key-proxy.ts`; migration 20260810), `monthly_request_cap` / `monthly_token_cap`, `group_label`, `last_health_error`, `last_healthy_at`, `verification_basis`.
- **Keyless flag:** `BaseProvider.keyless` (base.ts:259) is set true by:
  - `aihorde` (aihorde.ts:71);
  - `halx`, `aisense`, `classifierdev`, `tanod` (decision-only.ts:7);
  - `keenable` (keenable.ts:23) and `parallel` (parallel.ts:21);
  - OpenAI-compat `kilo` (index.ts:386) and `ovh` (index.ts:438).
- **Sentinel row:** keyless platforms get an encrypted `'no-key'` sentinel in `api_keys` (`services/keyless-defaults.ts:72-80`).
  - This happens once per new install, after the first verified catalog sync, for keyless platforms the catalog lists (87-97). The setting `keyless_defaults` tracks state `pending → done | skip` (25).
  - Existing installs get "Enable all" / dismiss instead (116-138).

---

## 2. Provider adapter interface (`server/src/providers/base.ts`, 574 lines)

`abstract class BaseProvider` (252):
| Member | Kind | Line |
|---|---|---|
| `platform: Platform`, `name: string` | abstract | 253-254 |
| `keyless = false` | field | 259 |
| `supportsChat = true` | field | 267 |
| `chatCompletion(apiKey, messages, modelId, options?, quotaContext?)` | abstract → `ChatCompletionResponse` | 269 |
| `streamChatCompletion(...)` | abstract → `AsyncGenerator<ChatCompletionChunk>` | 277 |
| `validateKey(apiKey, quotaContext?)` | abstract → `boolean \| {valid:false,error}` | 285 |
| `fetchQuota()` | default `false`. Only override: `openai-compat.ts:783` | 297 |
| `hasQuotaProbe`, `supportsKeyValidation`, `supportsKeyPolling` | getters | 305, 316, 329 |
| `fetchWithTimeout`, `readWithStallTimeout`, `firstByteBudgetMs`, `readSseStream` | protected helpers | 370, 436, 466, 502 |

`CompletionOptions` (173) extends `ExtendedSamplingOptions` with model, temperature, max_tokens, top_p, stop, tools, tool_choice, parallel_tool_calls, stream_options, contextBudget, timeoutMs, signal and anthropicCompat.

### 2.1 Registry (`providers/index.ts`, 761 lines)
- **Storage:** `Map<Platform, BaseProvider>` with a `register()` helper (69-73).
- **Count:** 104 `register()` calls (lines 78-721), giving **104 unique platform ids**. Checked by parsing every call and resolving the class's platform.
- **By class:**

  | Class | Count |
  |---|---|
  | `OpenAICompatProvider` with inline config (`openai-compat.ts`, 897 lines) | 36 |
  | `KeylessDecisionProvider` (`decision-only.ts`) | 4 |
  | Dedicated classes | 64 |

  Many dedicated classes subclass the OpenAI-compat base via `super({platform,…})`, e.g. airforce, apinex, beatapi, blaze, blockrun, clod, dreamprompting, freeinference, freemodel.
- **`supportsChat = false`:**
  - decision-only.ts:8 (4 platforms);
  - freeai.ts:21, freetts.ts:9, rime.ts:9, speechflow.ts:13, speechify.ts:12, varosity.ts:11;
  - voice-gateways.ts:8 (typecast, cartesia);
  - search-only.ts:15 (the base for search adapters; index.ts:312-314 says they serve `/v1/search` and never chat).
- **Removed providers:**
  - GitHub Models: comment at index.ts:305-308; migration `20261017_000002_remove_github_provider`.
  - auray: migration `20261019_000001_remove_auray_provider`.
- **`custom`:**
  - A placeholder is registered (721).
  - `resolveProvider('custom', base_url)` builds a per-key `OpenAICompatProvider` with a 120 s timeout (`CUSTOM_PROVIDER_TIMEOUT_MS`, 729; 741-753).
- **Exports:** `getProvider`, `resolveProvider`, `getAllProviders`, `hasProvider` (731-761).

**All 104 registrations** (`index.ts` line: platform; OAC = OpenAICompatProvider, KDP = KeylessDecisionProvider, unmarked = dedicated class):

78 google · 79 halx KDP · 80 aisense KDP · 81 classifierdev KDP · 82 tanod KDP · 83 nutrient · 86 groq OAC · 93 cerebras OAC · 105 sail · 106 puter · 107 aclide · 108 speka · 109 kenari · 110 kiosapi · 111 typhoon · 112 plugsky · 113 inferbase · 114 simplellm · 115 llmtr · 116 gizmo · 117 blockrun · 118 moondream · 119 jamai · 120 nabh · 121 zro · 122 novai · 123 freeinference · 124 freemodel · 125 beatapi · 126 apinex · 127 onomeo · 130 iteracompute · 131 serpsearch · 132 brave · 136 electronhub · 137 experiential · 141 router9 · 142 septor · 143 clod · 144 speechify · 145 varosity · 146 rime · 147 speechflow · 148 meldport · 149 typecast · 150 cartesia · 151 silvr · 152 freetts · 153 freeai · 154 blaze · 157 lucidity · 158 airforce · 159 dreamprompting · 160 waterfall · 161 logfare · 166 bai OAC · 186 anyapi OAC · 202 powertokens OAC · 217 cheapllm OAC · 226 llmkiwi · 235 tokenreply OAC · 247 radeon OAC · 268 nvidia OAC · 277 mistral OAC · 284 openrouter OAC · 311 cohere · 315 tavily · 316 exa · 317 firecrawl · 318 linkup · 320 parallel · 322 keenable · 323 outcrawl · 324 tinyfish · 327 cloudflare · 340 zhipu · 347 huggingface OAC · 366 ollama OAC · 381 kilo OAC · 397 pollinations · 403 llm7 OAC · 420 opencode OAC · 434 ovh OAC · 454 agnes OAC · 476 reka OAC · 487 siliconflow OAC · 511 routeway OAC · 526 bazaarlink OAC · 536 ainative OAC · 545 aion OAC · 554 requesty OAC · 563 navy OAC · 578 nara OAC · 588 sealion OAC · 601 orcarouter OAC · 620 unorouter OAC · 640 xkiro OAC · 666 modelscope · 678 qianfan OAC · 686 volcengine OAC · 694 longcat OAC · 702 xfyun OAC · 716 aihorde · 721 custom OAC

---

## 3. Components (sizes in lines)

| Area | File | Size | Role |
|---|---|---|---|
| App | `app.ts` / `index.ts` | 433 / 156 | Express wiring and mounts (§1.1) |
| Router | `services/router.ts` | 2644 | Chain resolve, ordering, explore, key selection, penalties, fusion chain (2095), routing scores (2529) |
| Scoring | `services/scoring.ts` | 541 | Presets, Beta posterior, speed/intelligence/headroom/rate-limit factors |
| Rate limits | `services/ratelimit.ts` | 1768 | Windows, leases, provider caps, cooldown ladder, learned limits (1619-1642) |
| Fallback | `lib/fallback-loop.ts` | 1859 | Retry loop, failure classification, exhaustion bodies/headers |
| Decision routing | `services/routing-decision.ts` | 263 | `decision` strategy |
| Key budget | `services/key-budget.ts` | 152 | Per-key monthly caps |
| Keyless | `services/keyless-defaults.ts` | 139 | Sentinel keys |
| Provider quota | `services/provider-quota.ts` / `quota-forecast.ts` / `quota-outlook.ts` | 625 / 203 / 88 | Quota observations and forecast |
| Health / probes | `services/health.ts` / `cooldown-probe.ts` / `model-probe.ts` | 724 / 227 / 345 | Key health, early cooldown clear, model probes |
| Degradation | `services/degradation.ts` | 173 | `isDegraded()` (gates explore) |
| Catalog | `services/catalog-sync.ts` / `model-discovery.ts` / `builtin-model-discovery.ts` | 1420 / 777 / 368 | Catalog sync and discovery |
| Model state | `services/model-state.ts` / `model-groups.ts` / `model-weight-overrides.ts` / `model-retirement.ts` | 428 / 406 / 185 / 119 | Overrides, tombstones, unify groups, weights |
| Fusion | `services/fusion.ts` | 1027 | Multi-model panel + judge |
| Decisions | `services/decision.ts` | 884 | `/v1/decisions` adapters |
| Media | `services/media.ts` (+ `media-*.ts`) | 1914 | Images/video/speech/transcription |
| Embeddings / rerank / search | `services/embeddings.ts` / `rerank.ts` / `search.ts` | 868 / 193 / 950 | Non-chat modalities |
| Cache / idempotency | `services/cache.ts` / `idempotency.ts` | 806 / 184 | Response cache, idempotency claims |
| Compression | `services/compression/*` (8 files) + `engines/*` (11 files) | pipeline 269 | Request compression |
| Context handoff | `services/context-handoff.ts` | 188 | Cross-model handoff injection |
| Retention / backups | `services/request-retention.ts` / `backups.ts` | 440 / 654 | Data lifecycle |
| Protocol maps | `services/anthropic-map.ts` / `gemini-map.ts`, `lib/gemini-wire.ts`, `lib/inbound-chat.ts` | 232 / 81, 531, 607 | Wire translation |
| Error classifier | `lib/error-classify.ts` | 788 | Retryable vs fatal, provider-moment |
| Server logs | `lib/server-logs.ts` / `lib/request-log.ts` | 565 / 199 | Log sinks |
| Routes | `proxy.ts` / `responses.ts` / `anthropic.ts` / `ollama.ts` / `gemini.ts` / `mcp.ts` | 3427 / 1782 / 1406 / 620 / 246 / 708 | Inference surfaces |
| Admin routes | `keys.ts` / `analytics.ts` / `fallback.ts` / `settings.ts` / `update.ts` / `models.ts` / `profiles.ts` / `auth.ts` | 2106 / 852 / 796 / 692 / 697 / 558 / 511 / 561 | `/api/*` |
| DB | `db/index.ts` / `migrate/runner.ts` / `migrate/cli.ts` / `model-pricing.ts` | 291 / 265 / 219 / 218 | Connection, migrations |
| Providers | `providers/*` (69 files) | base 574, index 761, openai-compat 897, google 936, sail 403 | Adapters |

---

## 4. Protocol surfaces

| Surface | Method + path (mounted prefix) | File:line |
|---|---|---|
| OpenAI chat | POST `/v1/chat/completions` | routes/proxy.ts:1900 |
| OpenAI legacy completions | POST `/v1/completions` | proxy.ts:1445 |
| Models | GET `/v1/models`, `/v1/models/:id`, `/v1/codex/models`; GET `/v1/usage` | proxy.ts:349, 393, 377; 587 |
| Embeddings / rerank | POST `/v1/embeddings`, `/v1/rerank` | proxy.ts:872, 907 |
| Search | POST `/v1/search`, GET `/v1/search/engines` | proxy.ts:947, 991 |
| Specialist text | GET `/v1/text/models`, POST `/v1/text/<path>` | proxy.ts:1077, 1081 |
| Decisions | POST `/v1/decisions`, `/v1/systemone`; GET `/v1/decisions/models` | proxy.ts:1089-1093 |
| Images / video | POST `/v1/images/generations`, `/v1/videos/generations` | proxy.ts:1138, 1176 |
| Audio | POST `/v1/audio/speech`, `/v1/audio/transcriptions` (auth before multipart parse, 1282) | proxy.ts:1232, 1281 |
| OpenAI Responses | POST `/v1/responses` | routes/responses.ts:682 |
| Anthropic | POST `/v1/messages`, `/v1/messages/count_tokens`; GET `/v1/models` (Anthropic shape) | routes/anthropic.ts:529, 1337, 1376 |
| Gemini | GET `/v1beta/models`, `/v1beta/models/*`; POST `:generateContent`, `:streamGenerateContent`, `:countTokens` | routes/gemini.ts:84, 99, 237, 239, 241 |
| Ollama | GET `/api/tags`, `/api/version`; POST `/api/show`, `/api/chat`, `/api/generate`, `/api/embed`, `/api/embeddings` (unified key check at ollama.ts:56) | routes/ollama.ts:96-605 |
| Moderation | `/v1` moderation router (73 lines) | routes/moderation.ts; app.ts:358 |
| MCP | `/mcp` (unified key check at mcp.ts:640-641) | routes/mcp.ts |
| URL token | `/v1/t/:token/*` rewrites `Authorization` to the unified key | routes/url-tokens.ts:32; app.ts:343-344 |

---

## 5. Data model (SQLite)

### 5.1 Engine and migrations
- **Database file:** `data/freeapi.db`, or `FREEAPI_DB_PATH` (`db/index.ts:15, 28`).
- **Pragmas:** WAL (83), `foreign_keys = ON` (93), `busy_timeout = 5000` (97).
- **Driver:** `better-sqlite3` (`^12.10.0`). On Android it is `node:sqlite` via `db/node-sqlite.ts` (`defaultDbFactory`, index.ts:45-47).
- **Migration tracking:** table `migrations(id, filename UNIQUE, applied_at)` (`migrate/runner.ts:35-41`). Files are discovered with `readdirSync` (225). Each exports `up(db)` / `down(db)` (`migrate/TEMPLATE.ts:8-22`). CLI: `migrate/cli.ts`.
- **56 migration files:** `20260101_000000_legacy_baseline` (2364 lines), then 55 incremental ones (19-165 lines each) up to `20261124_000001_oidc_identities`.

### 5.2 Tables (`CREATE TABLE`; origin is the migration date prefix, with line)
| Table | Origin | Notes |
|---|---|---|
| `models` | baseline:101 | id, platform, model_id, display_name, intelligence_rank, speed_rank, size_label, rpm/rpd/tpm/tpd_limit, monthly_token_budget, context_window, enabled, supports_vision. Added later: supports_tools, key_id, source (20260726) |
| `api_keys` | baseline:120 | id, platform, label, encrypted_key, iv, auth_tag, status, enabled, created_at, last_checked_at, plus the added columns in §1.11 |
| `requests` | baseline:133 | id, platform, model_id, key_id, status, input/output_tokens, latency_ms, error, created_at. Added: requested_model, ttfb_ms, request_type, client_ip, client_user_agent (20260706), served_model (20260726), client_agent (20260727), caller (20260901), model_db_id (20260913), failure_attribution (20261017), media_model_db_id (20261028) |
| `rate_limit_usage` | baseline:146 | Per-request rows (platform, model_id, key_id, kind, tokens, created_at_ms) |
| `rate_limit_cooldowns` | baseline:157 | PK (platform, model_id, key_id), expires_at_ms, source, set_at_ms |
| `fallback_config` | baseline:166 | model_db_id, priority, enabled (default chain) |
| `profiles` / `profile_models` | baseline:174 / 187 | Named chains. `routing_strategy` added 20261111_000002 |
| `settings` | baseline:196 | Key/value store (unified key, routing_*, fusion_*, keyless_*) |
| `users`, `sessions`, `user_oidc_identities` | baseline:202, 209; 20261124 | Dashboard auth |
| `provider_quota_state`, `provider_quota_observations` | baseline:223, 242 | Provider quota |
| `embedding_models` | baseline:2017 | |
| `media_models` (rebuilt 20261028) | baseline:2085 | Also holds decision models (`modality='decision'`, decision.ts:38, 881) |
| `quirks`, `quirk_targets` | baseline:2127, 2136 | |
| `catalog_model_tombstones`, `model_overrides` | 20260627 | |
| `request_hourly` | 20260628 (`request_aggregates`) | Hourly analytics rollup |
| `request_attempts` | 20260726 | Per-attempt trace (fallback-loop.ts:1487) |
| `url_tokens`, `models_endpoint_identity`, `client_profiles`, `custom_model_tombstones` | 20260727, 20260729, 20260805, 20260819 | |
| `playground_conversations`, `server_logs`, `backups` | 20260820, 20260823, 20260823 | |
| `idempotency_claims`, `response_cache` | 20260901, 20260903 | |
| `key_monthly_usage`, `model_monthly_usage` | 20260914, 20261111 | |
| `model_probe_status`, `search_requests`, `decision_requests`, `cloudflare_neuron_usage` | 20261007, 20261013, 20261016, 20261104 | |

### 5.3 Analytics, decisions and logs data
- **Request log:** one row per attempt outcome in `requests`, written by `logRequest(...)` from the routes. Rollups go to `request_hourly`. Fallback traces go to `request_attempts`.
- **Decisions:**
  - Calls are inserted into `decision_requests` (model_id, platform, key_id, status, latency_ms, question_count, input_tokens, client_agent, …) at `services/decision.ts:662`.
  - The model list counts this month's `status='ok'` rows (854-857).
  - Adapters (`ADAPTERS`, decision.ts:219-500): nutrient, tanod, silvr, google, classifierdev, halx, aisense, blockrun, apinex, beatapi, cloudflare, openrouter, custom.
- **Search:** `search_requests`.
- **Server/process logs:** `server_logs` (`lib/server-logs.ts`).

---

## 6. Client pages → backing APIs (`client/src/pages`)

| Page (lines) | Backing endpoints |
|---|---|
| AnalyticsPage (1259) | `/api/analytics/{summary,by-platform,by-client,timeline,by-model,by-key,errors,search,error-distribution,requests,requests/:id}`, `/api/cache/stats` |
| FallbackPage (756) | `/api/profiles/active`, `/api/fallback`, `/api/fallback/{token-usage,routing,rate-limit-usage}` |
| FusionPage (333) | `/api/settings/fusion` (GET/PUT, routes/settings.ts:149, 155; stored in setting `fusion_config`, fusion.ts:136), `/api/fallback`, `/api/settings/unify` |
| DecisionPage (5) → `components/decision-models.tsx` (265) | `/api/decisions/models`, `/api/decisions/models/:id` (PATCH), `/api/decisions/models/:id/test`, `/api/decisions/try` (routes/decisions.ts:11, 17, 51, 85) |
| AgentsPage (173) | Static `data/agent-tools.json`, `/api/settings/api-key`, recent agents via `/api/analytics/by-client?range=30d` (useRecentAgents.ts:37), Electron bridge `window.__FREEAPI_AGENT_SETUP__` (DesktopAgentsPage.tsx:23-25) |
| DesktopAgentsPage (162) | `/api/settings/api-key` |
| LogsPage (457) | `/api/logs` (lib/logs.ts:86), `/api/logs/clear` |
| KeysPage (150) | `/api/keys`, `/api/health`, `/api/health/check-all` |
| ModelDetailPage (647) | `/api/fallback`, `/api/fallback/routing`, `/api/fallback/rate-limit-usage`, `/api/models/:id`, `/api/settings/unify` |
| PlaygroundPage (1355) | `/api/settings/api-key`, `/api/media`, `/api/fallback`, `/api/profiles`, plus `/v1/*` |
| EmbeddingsPage (399) / EmbeddingDetailPage (103) | `/api/embeddings`, `/api/embeddings/usage`, `/api/embeddings/custom/:id` |
| AudioPage / ImagePage / VideoPage (5 each) → `components/media-models.tsx` | `/api/media`, `/api/media/usage`, `/api/media/:id`, `/api/media/custom/:id`, `/v1/{images,videos}/generations`, `/v1/audio/speech` |
| MediaDetailPage (124) | `/api/media`, `/api/media/:id` |
| SearchPage (5) → `components/search-engines.tsx` | `/api/search/engines/:id`, `/api/search/engines/:id/test`, `/api/analytics/search` |
| PremiumPage (251) | `/api/premium/{key,sync,portal}` |
| NotFoundPage (24) | none |

### Fusion internals (`services/fusion.ts`)
- **Trigger:** the virtual model id `fusion` (28, 30; proxy.ts:2180).
- **Request config** (`fusionConfigSchema`, 108-122): `models`, `k`, `judge`, `strategy` ∈ {`synthesize`, `best_of`}, `expose_panel`.
- **Panel size:** `DEFAULT_PANEL_K = 4` (44) and `HARD_MAX_PANEL_K = 8` (45). Settings `fusion_default_k` and `fusion_max_k` adjust them (102-105).
- **Tool-call timeout:** 12 s (61; setting `fusion_tool_timeout_ms`).
- **Panel selection:** `selectPanel` (574) over `getOrderedFusionChain` (router.ts:2095), with family diversification `diversifyChain` (542).
- **Judge prompt:** `buildJudgeMessages` (624). Entry point: `runFusion` (721).

---

## 7. Extension points
1. **New provider:** subclass `BaseProvider`, or pass config to / subclass `OpenAICompatProvider`, then call `register()` in `providers/index.ts`. Optional extras: `keyless`, `supportsChat=false`, overrides of `fetchQuota` / `supportsKeyValidation`.
2. **User-defined endpoint:** platform `custom` with a per-key `api_keys.base_url`, resolved per key (`resolveProvider`, index.ts:741).
3. **Decision backends:** add an entry to `ADAPTERS` in `services/decision.ts:219`. Models are rows in `media_models` with `modality='decision'`.
4. **Routing:**
   - strategies and presets: `scoring.ts:36-59`;
   - custom weights: `setCustomWeights`, router.ts:683;
   - per-model weight overrides: `services/model-weight-overrides.ts`;
   - community priors: router.ts:717-808;
   - task weighting and peak hours;
   - settings keys `routing_*` (router.ts:433-646; ratelimit.ts:947);
   - profiles with `routing_strategy`.
5. **New inference surface:** implement `FallbackHooks` (fallback-loop.ts:1363) around `routeRequest`.
6. **Schema:** add a migration from `db/migrate/TEMPLATE.ts` into `db/migrations/` (picked up by `readdirSync` in runner.ts:225).
7. **Compression:** engines under `services/compression/engines/` (11 files, `index.ts` 8 lines) and `services/compression/registry.ts` (20 lines).

---

## 8. Not verified in this pass
- Column lists of `request_hourly`, `request_attempts`, `server_logs`, `model_monthly_usage`.
- Which table `GET /api/logs` reads (`routes/logs.ts`, 107 lines).
- Internals of `responses.ts`, `anthropic.ts`, `gemini.ts` and `ollama.ts` beyond their route registrations, and whether they all enter `runFallbackLoop`.
- `lib/crypto.ts` cipher details.
- `services/declarative-config.ts` (608 lines).
- Which dedicated classes extend `search-only.ts`.
