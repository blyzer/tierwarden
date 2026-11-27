# Rebanada 6: plugin de CLIProxyAPI para ranking, cuotas por modelo y presupuesto. Estudio de solapamientos

Estudio de solo lectura sobre el CPA vivo 8.1.7 (commit `47f18e4d`). No se modificó el CPA vivo, su config, sus plugins ni su proceso. No hubo peticiones a modelos upstream.

- Los números de línea de `internal/…` y `sdk/…` son de `git show 47f18e4d:<ruta>`.
- Los de los plugins son del `HEAD` de la rama por defecto, clonado el 2026-11-27 en /tmp y borrado al final.
- El `HEAD` de cada plugin puede ser más nuevo que la versión instalada. No se comprobaron los tags.
- Los secretos de `config.yaml` no se imprimieron. Solo se leyeron claves estructurales y metadatos `store`.

## 0. Hallazgos que cambian el diseño

1. **Un Scheduler no puede hacer el ranking entre modelos.**
   - El host resuelve primero qué provider o pool sirve el modelo pedido. Después el Scheduler elige una credencial entre candidatos (`sdk/pluginapi/types.go:582-585` y `593-609`: `Provider`, `Providers`, `Model`, `Candidates`).
   - Para elegir qué modelo usar (ranking entre plataformas, fallback entre modelos) hace falta un **ModelRouter**. Este decide "antes de la resolución de modelo a provider y de la selección de auth" (`types.go:108-110`) y puede devolver `TargetKind=provider` + `TargetModel` (`types.go:914-923`).
   - `design.md:172-176` (§6 ítem 6) pide `Scheduler`+`QuotaProvider`+`ManagementAPI`. Falta `ModelRouter`.
2. **Los dos tipos de capacidad se componen distinto ante errores.**
   - Un error de **Scheduler aborta la petición** (`internal/pluginhost/scheduler.go:23-26`, `333-336`; `sdk/cliproxy/auth/conductor_selection.go:1449-1452`).
   - Un error de **ModelRouter se salta** y sigue el siguiente (`model_router.go:47-50`, `88-92`).
   - Nuestro plugin debe devolver `Handled:false`, nunca un error, ante cualquier fallo propio de Scheduler.
3. **Ningún plugin vivo implementa ranking por catálogo, cuota por modelo ni presupuesto.** Solo hay cuota por credencial, y solo para Claude, Codex y Antigravity (§3).
4. **Los 32 plugins están con prioridad 0 y sin configuración propia.**
   - `config.yaml:138` abre `plugins:`. Cada `plugins.configs.<id>` solo trae `enabled` y `store`. `our-free-model` añade `catalog-revision`. Ninguno trae `priority`.
   - Todo corre con valores por defecto. El orden de la cadena es el id alfabético (§2).
   - `priority-auto-router` queda inerte: sin `clients` no enruta nada (`config.go:112-121`; `router.go:42-52` devuelve `Handled:false`).

## 1. Capacidades por plugin (los 11 marcados, verificadas en código)

Estado vivo: los 32 aparecen como `plugin registered` bajo 8.1.7 en `oauth/logs/core-start-output.log:71982-72051`. Los logs solo traen cargado/registrado por plugin, no por capacidad. La API de gestión tampoco expone `Scheduler` ni `ModelRouter` (`internal/api/handlers/management/plugins.go:28-44`: solo `supports_oauth` y `supports_quota`). Por eso la evidencia sale del código fuente de cada plugin.

| Plugin (versión viva) | Capacidades registradas | Evidencia |
|---|---|---|
| priority-auto-router 0.1.2 | **ModelRouter**, Executor (static) | `main.go:67-73`, `abi.go:266-267`. Solo atiende `client_models` (por defecto `code`). Candidatos Claude/Codex con prioridad estática y fallback. Canales: `claude_api_key`, `codex_api_key`, `codex_oauth` (README, "Fields") |
| quota-router 0.5.0 | **Scheduler**, ManagementAPI | `config.go:198`. Aparta del uso las cuentas OAuth de Claude que llegan al corte de 7 días (store description) |
| quota-monitor 0.7.3 | solo ManagementAPI | `internal/plugin/plugin.go:633`. Panel de lectura de cuota restante de Codex, Claude y Antigravity |
| cpa-codex-weight-balancer 0.7.2 | ManagementAPI, UsagePlugin. **No es Scheduler** | `plugin/runtime.go:147`. Reescribe los pesos de credenciales Codex según la cuota semanal restante (paquete `internal/authfile`) |
| effort-router 0.1.1 | RequestNormalizer | `abi.go:125`. Elige el esfuerzo de razonamiento por turno. No enruta |
| free-model-hub 1.0.1 | ModelProvider, AuthProvider, Executor, **QuotaProvider**, ManagementAPI, ResponseBeforeTranslator | `internal/app/main.go:188-197`. Un solo provider para muchos canales gratuitos (Kilo, OpenCode Zen, OpenRouter `:free`, Groq, Cerebras, NVIDIA NIM…). No tiene Scheduler (solo aparece en el SDK vendorizado, `cpasdk/pluginapi/types.go:84`) |
| cpa-freetier-plugin 1.5.4 | ModelProvider, Executor (static), RequestNormalizer, ManagementAPI | `main.go:671-678`. OpenCode Zen y Kilo sin clave; sanea el payload de agentes |
| our-free-model 0.5.16 | ModelProvider, **ModelRouter**, Executor (static), **RequestInterceptor**, RequestLifecyclePlugin, ResponseBeforeTranslator, ManagementAPI | `config.go:80-86`. Agrega canales gratuitos en un pool; README:46 habla de un "quota breaker that honors `Retry-After`" |
| model-mapper 0.5.17 | **ModelRouter**, Executor (static) | `main.go:55-60`. Reglas ordenadas exact/wildcard/por API key. Es estático |
| freetier2api 0.1.23 | **Sin fuente**: el repo `jiandanc/CLIProxyAPI-freetier2api-plugin` devuelve 404 (privado o borrado) | Según la `store.description`: auth, model, executor, quota y management. No verificado |
| headroom 0.6.0 | **RequestInterceptor**, ManagementAPI | `plugin.go:94`. Comprime mensajes y salidas de herramientas |

Resto de plugins (detectado por patrón de registro; no leí todos los archivos completos):
- UsagePlugin y ManagementAPI: cap-token-usage-tracker (`internal/plugin/lifecycle.go:283`), codex-token-usage (`main.go:460`), usage-audit (`plugin.go:337`), usage-report (`plugin/main.go:166`), usage-statistics (`main.go:123`).
- cpa-account-config-manager: casi todo. En `internal/manager/app.go:1120-1125` declara Management, Usage, **Scheduler** (condicionado a `registrationSchema >= SchemaVersion`, por tanto probablemente activo en un host v8), RequestInterceptor, RequestLifecycle, Auth, Model, Executor y QuotaProvider. Su Pick (`app.go:1171-1186`, `account_concurrency.go:469,498`) filtra por cuota y por sticky.
  - Cuando el filtro deja 0 candidatos devuelve `Handled:true` sin AuthID (`app.go:1178`). El host lo trata como respuesta inválida y la salta (`scheduler.go:360-362`).
- cpa-account-warmup: ManagementAPI, y solo si `recordUsage` además FrontendAuthProvider, **ModelRouter** y Executor (`internal/plugin/server.go:263-268`).
- Proveedores de auth/modelo/executor: github-copilot (`plugin.go:322-326`), kiro4cpa (`plugin.go:68-81`), oc2cpa (`registration.go:168-179`, con `scheduler:false`), omc-opencode-zen-free (`go/dispatch.go:79-86`), experiential-labs (`main.go:200-208`).
- grok-inspection: `Scheduler:false` explícito, "never monopolize CPA global scheduler slot" (`main.go:76-80`).
- grok-panel: ManagementAPI (`main.go:631`).
- Interceptores de petición o respuesta: jshandler (`abi.go:267-269`), prompt-rules (`abi.go:204`), pii-filter (`abi.go:342`), privacyfilter (`abi.go:335`), deepseek-vision (`rpc.go:212`).
  - deepseek-harness-session y opencode-session-mapper: solo aparecen en sus scripts `verify-registration.py:87` y `:191`. Menor certeza.

Plugins con capacidad de selección o enrutamiento en la instalación viva:
- **Scheduler**: quota-router (seguro) y cpa-account-config-manager (probable).
- **ModelRouter**: priority-auto-router, model-mapper, our-free-model, cpa-account-warmup (condicional).
- **QuotaProvider**: free-model-hub, experiential-labs, github-copilot, kiro4cpa, omc-opencode-zen-free, cpa-account-config-manager. Probablemente freetier2api.

## 2. Cómo el host compone varios plugins con la misma capacidad

Regla general: **cadena ordenada, no "gana el primero registrado" ni error de conflicto.**
- Orden de la cadena: prioridad descendente, luego id ascendente (`internal/pluginhost/snapshot.go:173-180`). La prioridad sale de `plugins.configs.<id>.priority` (`config.go:61-65`; por defecto 0, `config.go:13`).
- Con los 32 plugins en prioridad 0 el orden es alfabético.
- No hay detección de conflictos entre plugins para Scheduler, ModelRouter, QuotaProvider ni RequestInterceptor.
- Un panic en una llamada deja al plugin "fusionado" (`adapters_usage_translation.go:97-106`). Ese plugin se omite de todas las cadenas. La entrada solo se borra al reemplazarlo (`host.go:421`).

| Capacidad | Regla | Evidencia |
|---|---|---|
| **Scheduler** | Los plugins se consultan en orden. El primero que responde `Handled` con respuesta válida **termina la cadena**, y el built-in solo corre si se delega o nadie decide | `scheduler.go:12-58` (`:42-51`) |
| | `Handled:false` + `ExcludeCandidates` estrecha los candidatos que ve el siguiente (única vía de composición real) | `scheduler.go:30-40`, `376-` |
| | Respuesta inválida (sin AuthID ni delegado, AuthID fuera de los candidatos, delegado desconocido): se salta | `scheduler.go:340-374` |
| | `Reject:true` + `Handled:true` termina con error | `scheduler.go:347-356`; `conductor_selection.go:1457-1466` |
| | `DelegateBuiltin` (`round-robin` o `fill-first`) devuelve la decisión al selector del host | `types.go:575-577`; `conductor_selection.go:1473-1482` |
| | Cada plugin solo ve la capa de mayor prioridad de auth, salvo que declare `SchedulerAcrossPriorities`. Con más de un Scheduler activo el host pide todas las capas | `scheduler.go:201-206`, `82-100`; `types.go:101-104` |
| | Error de plugin: aborta la selección | `scheduler.go:23-26`, `333-336` |
| **ModelRouter** | Cadena en orden. `!Handled` o error: sigue el siguiente. El primero válido gana | `model_router.go:33-75` |
| | Un destino `provider` exige un built-in con auth registrada. Un destino `self` o `executor` exige un executor listo. Si no, se salta | `model_router.go:56-72`, `133-138` |
| | Se invoca desde las rutas de handlers | `sdk/api/handlers/handlers_routing.go:340-344`; `internal/api/server_routes.go:292` (búsqueda Codex Alpha) |
| **RequestInterceptor** | **Pipeline**: todos los plugins, en orden. Cada uno ve los headers y el body ya modificados por el anterior | `adapters_interceptors.go:132-197`, `201-216` |
| | `Path`: gana el último que lo fija. `Terminate:true` corta el pipeline y responde con ese cuerpo | `adapters_interceptors.go:217-229` |
| **QuotaProvider** | Se resuelve **por id o provider**: el primer registro que coincide con el identificador de cuota, el id del plugin o el id del auth provider. Las rutas de gestión son por plugin (`/plugins/:id/quota`). No hay conflicto entre plugins | `quota_provider.go:198-232`; `server_management_v8.go:69-71` |
| | Es una capacidad de exposición: "surfaces credential quota and billing information for management clients" (`types.go:176-177`). No verifiqué si alguna ruta de selección la consume | `types.go:176-177` |

Orden concreto en la instalación viva (todos con prioridad 0, ids ascendentes):
- Scheduler: `cpa-account-config-manager` → `quota-router`. Un plugin nuestro llamado `tierbridge` iría después de ambos.
- ModelRouter: `cpa-account-warmup` → `model-mapper` → `our-free-model` → `priority-auto-router`.
- RequestInterceptor: todos los interceptores en orden alfabético de id. `headroom` y `our-free-model` ven todo el tráfico.

Contexto del selector base vivo: `config.yaml` tiene `routing.strategy: round-robin`, `session-affinity: false` y `request-retry: 3`. El plugin Scheduler corre **antes** del selector built-in (`types.go:99-100`).

## 3. Matriz: funciones del núcleo de freellmapi frente a los plugins vivos

Fuente de las funciones de freellmapi: `docs/freellmapi-vs-cpa.md:9-24` y `docs/freellmapi-into-cpa.md:22-31`.

Leyenda: C = cubre, P = parcial, N = no, ? = no verificado (sin fuente o sin evidencia), I = innecesario para esa columna.

| Función freellmapi | priority-auto-router | quota-router | quota-monitor | codex-weight-balancer | effort-router | free-model-hub | cpa-freetier | our-free-model | model-mapper | freetier2api | headroom | Host base |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| Ranking por calidad y velocidad entre plataformas (`intelligence_rank`, `speed_rank`) | P (prioridad manual, solo Claude/Codex) | N | N | N | N | ? | N | ? | P (reglas estáticas) | ? | N | N (round-robin) |
| Cuota por modelo (rpm, rpd, tpm, tpd) | N | N (por credencial) | N (solo muestra) | N | N | ? (hay QuotaProvider) | N | P (breaker de cuota) | N | ? | N | N |
| Cuota por credencial | N | P (Claude, 7 días) | P (lectura) | P (Codex, semanal) | N | P? | N | P? | N | ? | N | P (suspensión por cuota) |
| Presupuesto mensual de tokens o coste | N | N | N | N | N | N | N | N | N | N | N | N |
| Cooldown por 429 con `Retry-After` | N | N | N | N | N | ? | N | P (breaker propio) | N | ? | N | C (`conductor_cooldown.go`) |
| Cadena de fallback entre modelos o plataformas | C (candidatos configurados, solo hasta el primer chunk en stream) | N | N | N | N | ? | N | P ("fallback chains", README:205) | P (reglas de respaldo) | ? | N | P (siguiente credencial o upstream si falla antes de producir salida) |
| Catálogo de modelos gratuitos y bóveda de claves | N | N | N | N | N | C | P (OpenCode Zen, Kilo) | C | N | P (vendors chinos) | N | P (`openai-compatibility`) |
| Coste por millón de tokens | N | N | N | N | N | N | N | N | N | N | N | N |

Conclusión de la matriz:
- Lo que ya cubre el entorno: cooldown, fallback básico y un catálogo de proveedores gratuitos.
- Lo que no existe en ningún plugin vivo: ranking guiado por catálogo, cuota por modelo (rpm/rpd/tpm/tpd) y presupuesto.
- Ese hueco es el núcleo que la rebanada 6 aporta.
- Los plugins de cuota existentes (`quota-router`, `cpa-codex-weight-balancer`, `quota-monitor`) trabajan por credencial para Claude y Codex. No tocan los free-tiers.

## 4. Opciones para la rebanada 6

| Opción | Qué implica | Ventajas | Riesgos para el entorno vivo |
|---|---|---|---|
| **(a) Plugin propio** | `ModelRouter` (ranking y fallback entre modelos) + `QuotaProvider` + `ManagementAPI`. `Scheduler` como filtro opcional | Es la única que implementa el núcleo. Usa el catálogo con procedencia tal cual. Control total del orden y de los fallos | Duplicación parcial con `our-free-model`/`free-model-hub` en canales gratuitos (Kilo, OpenCode Zen aparecen en 3 o 4 plugins). Un Scheduler que decide (`Handled:true` + AuthID) **anula** `quota-router` y `cpa-account-config-manager` y los pesos de `cpa-codex-weight-balancer`. Un error de Scheduler aborta peticiones. La ABI cambia a menudo y hay que fijar la versión del CPA |
| **(b) Alimentar el catálogo a un plugin existente** | Generar su YAML desde `catalog.json` | Sin código nuevo. Reversible | Ningún candidato encaja. `priority-auto-router` solo acepta canales `claude_api_key`, `codex_api_key` y `codex_oauth`, solo atiende `code` y no tiene cuota. `model-mapper` solo mapea nombres. `our-free-model` y `free-model-hub` tienen su propio catálogo y modelo de cuota. Para ellos no leí un formato de configuración que acepte nuestro `catalog.json` y no tienen config alguna en `config.yaml` hoy |
| **(c) Contribuir upstream** | Extender `quota-router` o `our-free-model` | Menos mantenimiento propio a largo plazo | Alcance ajeno (Claude 7 días, Codex). Depende del ritmo de terceros. No puede validar nuestro catálogo ni nuestras pruebas |
| **(d) Descartar la rebanada** | Quedarse con el host y los plugins | Cero riesgo | Se pierde el ranking entre plataformas, la cuota por modelo y el presupuesto. El diseño no puede medir la mejora de `design.md:172-176` |

### Recomendación: (a), acotada y por fases

1. **Fase 1, solo aditiva.**
   - Plugin con `ManagementAPI`, `QuotaProvider` y un `ModelRouter` que **solo atiende un alias propio** (por ejemplo `tierbridge/auto`) y devuelve `Handled:false` para todo lo demás.
   - Así no toca el tráfico existente. Los modelos de `model-mapper`, `our-free-model` y `priority-auto-router` siguen sin cambios.
   - El router decide el modelo por ranking del catálogo y cuota restante, y devuelve `TargetKind=provider` + `TargetModel`. Esto cubre ranking, cuota por modelo y presupuesto sin tocar el selector de credenciales.
   - Si falla internamente, devuelve `Handled:false`. El error de ModelRouter se salta (`model_router.go:47-50`).
2. **Fase 2, opcional.** Añadir un `Scheduler` **de solo filtro**: `Handled:false` + `ExcludeCandidates`, o `DelegateBuiltin`. Nunca `Handled:true` con AuthID. Así los plugins de cuota actuales siguen mandando (`scheduler.go:30-40`).
3. **Despliegue.**
   - Probar primero en una instancia separada del CPA, no en la viva.
   - Fijar la versión de CPA 8.1.7. Fijar `priority` explícita en `plugins.configs.tierbridge`. Un valor bajo la deja al final de la cadena; no vi validación de rango, ni confirmé que acepte negativos.
   - Probar fallos del plugin: qué hace el host con error, con panic (fusible permanente hasta recarga, `host.go:421`) y con respuesta inválida.

Si no se quiere código nuevo, la alternativa de menor riesgo es (b) con `model-mapper`: un alias fijo hacia el mejor modelo según el catálogo, regenerado a mano. Eso cubre ranking estático solamente, sin cuotas ni presupuesto. No es sustituto de (a).

## 5. Lagunas y límites del estudio

- `freetier2api`: sin fuente pública (404). Sus capacidades salen solo de la descripción de la tienda.
- No leí en profundidad ni probé el comportamiento de `free-model-hub` y `our-free-model` en ranking y cuota. Sus celdas con "?" no son "no".
- Los interceptores de respuesta y de chunks (`adapters_interceptors.go:328-409`) no se leyeron en detalle.
- La API de gestión del CPA vivo no se consultó: pedía la clave de gestión y no aporta capacidades de Scheduler ni de ModelRouter.
- La detección por patrón del resto de plugins (sección 1, segunda lista) puede incluir falsos positivos.
- No se ha medido el comportamiento en vivo. Todo se deriva del código en `47f18e4d` y de los plugins en `HEAD`.
