# Anexo de D01 — Alcance de la v1 y migración desde CLIProxyAPI

Detalle de evidencia, cuentas y bocetos de [D01](../D01-alcance-y-migracion.md). Nada de aquí cambia la propuesta; lo técnico es ilustrativo y lo fijan D02, D04, D05, D06, D08 y D09.

**Fuentes.** Bajo `specs/discovery/`: `LU` = `live-usage.md`, `CC` = `cpa-capabilities.md`, `FE` = `freellmapi-engine.md`, `PC` = `cpa-plugin-composition.md`, `TF` = `tierbridge-plugin-findings.md`. Bajo `~/repositories/llm-tierbridge/docs/`: `UL` = `usage-and-language.md`, `DG` = `design.md`, `FV` = `freellmapi-vs-cpa.md`. `X:n` = archivo X, línea n. **(derivado)** = cuenta mía sobre cifras citadas.

## §A0. Identificadores y medidas

| Prefijo | Significa | Rango |
|---|---|---|
| On | opción de D01 | O1-O5 |
| Cn | criterio del sombrero azul | C1-C6 |
| Fn | **fase** de migración | F0-F6 |
| Gn | **función** de v1 (antes «Fn» en este anexo; mismo número) | G1-G14 |
| Sn | superficie (endpoint servido) | S1-S6, sin huecos |
| Tn | par de traducción cliente → upstream | T1-T7 |
| Pn | proveedor | P1-P8 |
| Xn | fuera de v1 | X1-X9 |
| Un | desconocido | U1-U9 |

Renumeración de superficies: la antigua S6 (salud) es S5 y la antigua S7 (`/v1/messages`) es S6. D05 cita «F1 por nombre, F2 `auto*`, F12, F14» como funciones: con esta tabla son G1, G2, G12, G14. La «prueba S0» es de D05 (un experimento acotado), no una superficie.

**Medidas.** *Petición*: una línea de `main.log` de CPA, de cualquier endpoint (incluye `/v1/models` y la sonda de la GUI). *Evento*: un registro de `usage.db` (lo persiste la GUI), uno por intento de inferencia que llega a un ejecutor de proveedor, con su estado, tokens y TTFT (`LU:14`). *Cuota de éxitos*: eventos exitosos de un par (superficie, proveedor) / eventos exitosos totales de inferencia en la ventana. *Ventana*: 7 días.

## §A1. Hechos del uso real (una ventana)

| Hecho | Cifra | Evidencia |
|---|---|---|
| CPA vivo | 8.1.7 en `127.0.0.1:8317`, gestionado por la GUI; 9 arranques del núcleo en 7 días (~1.3/día) | `LU:23`, `LU:218` |
| Peticiones | 85,146; `GET /v1/models` 37,701 (44.3 %); sonda de gestión de la GUI 33,686 (39.6 %) | `LU:74`, `LU:99` |
| Sondeo de omp | `/v1/models` cada ~4 s; su caché guarda 1,704 modelos (el router vivo lista 1,726) | `LU:99`, `TF:135` |
| Peticiones de inferencia | chat 4,077 + Codex-wire POST 1,681 = 5,758; 3,497 acaban en 5xx (60.7 %) | `LU:190-192` |
| Eventos | 3,953; 2,520 fallidos (63.7 %), 1,433 éxitos **(derivado)** | `LU:194` |
| Ruta pesada | WS Codex-wire → Anthropic 386 eventos, 68.8 M tokens; POST → Anthropic 331, 4.1 M; total 72.9 M (65 %) | `LU:147`, `LU:150` |
| Codex OAuth | chat → codex: 304 eventos, 0 fallos, 34.8 M tokens | `LU:154` |
| Devin | chat 1,290 (1,055 fallidos) + Codex-wire 17 (15 fallidos) = 1,307 eventos, 1,070 fallidos (81.9 % de los suyos; 42.5 % de todos los fallos), 237 éxitos (16.5 % de 1,433) **(derivado)**; causa: «model no longer available» 980 + 79 «internal error» = 1,059 | `LU:148`, `LU:151-152`, `LU:201` |
| Origen de Devin | el rol `advisor=id-privado-01` de omp es el que llega al ejecutor Devin de CPA | `LU:270` |
| Compatibles casi muertos | OmniRouteFree 2 éxitos de 722; ExperientialLab 0 de 542; 1,262 fallos **(derivado)** | `LU:182` |
| Resto de fallos | 2,520 − 1,070 − 1,262 = 188 (Anthropic sin crédito 97, Meta 47, Antigravity 21, otros) **(derivado)** | `LU:157-159`, `LU:206`, `LU:338` |
| Responses → compatibles | ≥737 eventos Codex-wire a omniroutefree/experientiallab/devin, todos fallidos | `LU:148-151` |
| Sin uso | Gemini/Vertex/AI Studio/Kimi, embeddings, multimedia, realtime, `/v1beta/*`, `count_tokens`: 0 en 7 días y en 11.5 semanas; `/v1/messages`: 7 en 11 semanas | `LU:82`, `LU:84` |
| Fallback de omp | 17 cadenas, `fallbackOn "usage-limit"`, `rateLimitWalksChain`, `maxRetries 3`; gateways en 11 de las 17; 424 cambios de modelo por fallback en 7 días | `LU:257`, `UL:63` |
| Cadenas rotas | ≥3,231 avisos «fallback chain references unknown model» | `UL:69` |
| Alias por `:8317` | `id-privado-04` (2 cadenas) y `id-privado-05` (cadena `default`): 7 + 8 eventos, todos fallidos vía omniroutefree | `LU:263-268`, `LU:281` |
| `Retry-After` | 92 de 141 fallos del advisor traen `retry-after-ms` | `UL:66` |
| Modos de omp en el cable | `openaiResponsesWebsockets=true`, `openaiLiveSteering=true`, `anthropic.serverSideFallback=true`, `muse-code.storeResponses=true` | `LU:272` |
| Otros clientes | histórico: omp 41,515; curl 243, grok-shell 97, claude-cli 6 | `LU:139` |
| Latencia | éxito chat p50 6.9 s, Codex p50 9.6 s | `LU:195` |

**Por qué 60.7 % y 63.7 % no se suman ni se restan.** El primero cuenta peticiones de inferencia con 5xx (denominador 5,758 líneas del log); el segundo, eventos fallidos de cualquier estado (denominador 3,953 intentos que llegaron a un ejecutor). 1,805 peticiones no tienen evento **(derivado)**. Hipótesis sin verificar: CPA las rechaza antes de elegir ejecutor; lo apoya que el log tiene 2,025 respuestas 503 y los eventos solo 205 (`LU:194`). Es U8.

**Proveedores y credenciales.** OpenAI-compatible: 10 entradas (7 alcanzadas), 2,469 nombres `models[{name,alias}]`, campos `prefix`, `disabled`, `disable-cooling`; 3 sin clave (`LU:167-182`). Anthropic: 2 claves en `config.yaml`, cloaking activo, sin OAuth (`LU:39`, `LU:44`, `LU:61`). OAuth en disco: 11 JSON (codex 2, antigravity 2, devin 1; cola larga freehub 2, copilot 1, meta 1, oc2cpa 1, xai 1); estado de refresh de Codex en `.codex-refresh/` con 2,045 archivos (`LU:48-61`). xAI: 0 eventos en la ventana; Meta: 47 de 47 fallidos por `billing_not_configured` (`LU:158`, `LU:208`).

**Comportamientos vivos que v1 debe reproducir.** Afinidad de sesión para subagentes (`LU:35`); conmutadores `quota-exceeded` (`LU:36`); `cpa-codex-weight-balancer` reescribe pesos (76 veces, `LU:231`); `passthrough-headers=true` (`LU:38`); clamp de razonamiento `minimal`→`low` (`LU:141`, `LU:317`); filtros de secretos/PII antes de enviar (`LU:318`); recarga en caliente (`LU:322`, `CC:197`).

**Desconocidos.** U1: si la GUI deja cambiar el puerto del núcleo, no lanzarlo o lanzar otro binario. U2: si omp separa `modelsUrl`/`inferenceBaseUrl` de `baseUrl` (no bloquea O4). U3: si un segundo login OAuth (el de tierwarden) invalida la sesión que guarda CPA para la misma cuenta, y cómo rota el refresh. U4: forma de `/v1/models?client_version=pi`. U5: representatividad de 7 días. U6: si el canal de uso de la GUI lleva más que la cola `usage` (D02). **U7**: si omp recorre su cadena ante `503` con `Retry-After` (su configuración dice `fallbackOn "usage-limit"`; solo hay prueba indirecta con `retry-after-ms`). **U8**: qué son las 1,805 peticiones de inferencia sin evento. **U9**: si Anthropic con clave de API necesita cloaking o funciona sin él.

## §A2. Tamaño de lo que se sustituye y de lo que se reutiliza

- CPA: 382,906 líneas Go sin tests; traductores ≈61 k, ejecutores 57,149 (`CC:5`, `CC:21-23`, `CC:86-97`). freellmapi: 75,412 líneas TS (`FE:6`). Total de referencia **458,318 (derivado)**.
- Traductores con tráfico (`CC:73-77`): chat→compat 107, chat→codex 2,008, chat→antigravity 1,718, responses→claude 5,505 = **9,338 ≈ 15 % de 61 k (derivado)**.
- Rust de llm-tierbridge, recontado con un solo método (`wc -l` de `crates/<c>/src`, incluye tests en línea):

| Pieza | Líneas | Uso en tierwarden |
|---|---:|---|
| `catalog` (catálogo con procedencia, export a omp y a CPA) | 9,253 | catálogo (D08) y export a omp en F0 |
| `tierwarden` (motor) | 4,795 | ranking, cuotas, presupuesto (G2) |
| `tierbridge-ipc` | 1,406 | contratos entre procesos (`serde`+`postcard`) |
| `cli/src/sync` | 3,180 | `sync` del catálogo nombrado por el usuario: fetch, diff, apply, launchd |
| `cli/src/omp.rs` | 481 | `export`/`apply omp`: corrige cadenas y el rol advisor en F0 |
| `cpa-plugin/src/estimate.rs` | 292 | tamaño de petición independiente del protocolo (cuotas tpm) |
| **Total** | **≈19.4 k (derivado)** | |
| `cpa-plugin` resto (`ffi`, `wire`, `handler`, `config`) | 1,918 | no: es la ABI de plugins de CPA, solo sirve a O1 |
| `cli/src/main.rs` | 902 | no: CLI de tierbridge; tierwarden tiene la suya |

- Los goldens de `cpa-plugin/tests/golden` fijan los tipos JSON de la RPC de plugins (`host/`, `plugin/`, contra `sdk/pluginapi/types.go` de CPA 8.1.7, ver su `README.md`), no los bytes HTTP/SSE/WS que mide F0. Se reutiliza su **técnica**: un test Go metido temporalmente en el módulo de CPA, con reloj fijo, que vuelca goldens; F0 la aplica a un CPA de prueba con upstream falso.
- Ningún plugin vivo hace ranking por catálogo, cuota por modelo ni presupuesto (`PC:20`, `PC:111`); el host de CPA no vuelve a preguntar al router si falla el modelo elegido (`TF:58-59`): el planificador debe ser único y dueño del reintento.

## §A3. Alcance v1 completo

**Superficies.** S1 `POST /v1/chat/completions` (JSON+SSE, alias `/openai/v1/...`, `401`, `413` con límite explícito; `LU:77`). S2 `GET /v1/models` y `?client_version=pi` (incluye todos los ids de CPA en ese momento, orden estable entre reinicios, p99 ≤ el de CPA medido en F0; los modelos muertos se listan porque omp tiene 983 overrides por nombre, `LU:247`, pero no se eligen). S3 `POST /backend-api/codex/responses` y `POST /v1/responses`. S4 `GET /backend-api/codex/responses` por WS. S5 `/healthz` y salud por componente (`CC:45`). S6 `POST /v1/messages` sin `count_tokens` (deseable).

**Traducciones.** T1 chat→compat, T2 chat→codex, T3 chat→antigravity, T4 responses→anthropic con razonamiento y firma (`CC:39`); T5 responses→compat (tráfico sin éxitos: el planificador falla rápido si no hay candidato vivo); T6 chat→claude y T7 responses→codex, deseables.

**Proveedores, en dos bloques.**
- *Fijo:* P1 OpenAI-compatible por datos. P2 Anthropic con clave; **sin cloaking** salvo que (b) lo active y U9 lo exija.
- *Según la pregunta (b):* P3 Codex OAuth, P4 Antigravity OAuth, P5 Devin OAuth, cloaking de P2. Con «sí»: nativos con activación explícita y login propio (P7). Con «no»: se retiran al apagar CPA; mientras sigan en Legacy, la regla de apagado no se cumple.
- P5 **Devin**: su tráfico es el rol advisor de omp. Camino de salida, en este orden: (1) en F0 el usuario cambia el rol (pregunta c); su tráfico baja a ≈0 y deja de contar; (2) si el usuario quiere conservar Devin, pasa a nativo como P3/P4 (opt-in, ToS `caution`) y solo con modelos vivos; (3) si no, se retira. No hay un cuarto estado «Legacy para siempre».
- P6 cola larga → Legacy hasta que la regla del manifiesto la promueva o retire.
- P7 login por CLI de tierwarden para cada cuenta OAuth: una sesión propia, distinta de la de CPA. Anthropic OAuth no existe en disco (`LU:309`).
- P8 importación en **solo lectura** de las entradas de clave de `config.yaml` (`LU:44`, `LU:61`) y de los datos no secretos de `auth-dir` (`CC:245`). Los tokens OAuth no se importan: así ningún token tiene dos dueños y CPA conserva el suyo para la reversa. Formato y bóveda: D02/D09.

**Funciones.** G1 selección round-robin, ponderada (absorbe el balanceador de pesos) y afinidad de sesión; cooldown por (credencial, modelo); `request-retry 3`, espera ≤30 s (`CC:157`, `CC:169-172`). G2 motor: ejes `priority/balanced/smartest/fastest/reliable`, cuotas rpm/rpd/tpm/tpd por modelo donde haya dato (si no, se aprenden de `429`/`Retry-After`), presupuesto `daily-budget-usd` (coste `unknown` no se limita), bucle ≤20 intentos/≤45 s solo para `tierwarden/auto*` (`FE:70-78`, `FE:103-175`). G3 alias `tierwarden/auto*` y pin por nombre. G4 clamp de razonamiento. G5 filtro de secretos/PII que falla cerrado (CPA hoy falla abierto, `PC:66`). G6 evento de uso por petición y estado persistente. G7 recarga en caliente sin cortar streams. G8 CORS y cabeceras de traza. G9 gestión mínima para la GUI (forma: D02). G10 canal de uso para la GUI (D02). G11 keepalive y `passthrough-headers`. G12 modo `record` (§A4). G13 comprobación del manifiesto (§A6). G14 aislamiento y ciclo de vida: con streams activos se mata el proceso de un ejecutor y se provoca un pánico en un filtro; los demás streams terminan bien, la salud marca el componente y el supervisor lo reinicia (qué corre aparte: D04/D05).

**Demanda del motor.** Hoy nadie pide `tierwarden/auto*`. La demanda existente son los nombres `id-privado-02` y `id-privado-03` que tres cadenas de omp ya envían a `:8317` (15 eventos, todos fallidos porque CPA los reenvía a omniroutefree). En F2 una reasignación aprobada los lleva a `tierwarden/auto/coding` y `id-privado-06`. Las 8 cadenas con `omniroute/auto/smart` van a OmniRoute, que no se toca; el usuario puede apuntarlas a `tierwarden/auto*` cuando quiera. El motor entra en v1 por C2 aunque su demanda medida sea pequeña: lo que no tenga consumidor (por ejemplo, el presupuesto sin claves de pago dentro de `auto*`) se construye mínimo y se prueba con tráfico grabado.

**Fuera** (regla de entrada: §A6). X1 `/v1beta/*`, realtime, `/v1/ws`, túnel, multimedia, embeddings, `count_tokens`, `/v1/completions`. X2 ejecutores gemini, vertex, aistudio, kimi. X3 extras de freellmapi (fusión, exploración Beta, horas pico, compresión, Ollama, MCP, moderación, búsqueda). X4 ≈180 rutas de gestión sin uso. X5 almacenes Postgres/Git/objeto, mDNS, TLS propio, TUI (`CC:246`). X6 las 33 extensiones C-ABI (D04). X7 `model-mapper`, routers de prioridad/esfuerzo, `deepseek-vision`, prompt rules, `headroom`. X8 los alias de OmniRoute (`auto`, `id-privado-07`, `id-privado-08`) servidos por el proveedor `omniroute` de omp en `:20128`; **no** incluye los `auto/*` que llegan a `:8317`, que sí son demanda de v1 (arriba). X9 proveedores con ToS `blocked`.

**Compuerta de ToS.** Cloaking y OAuth de suscripción (Codex, Antigravity, Devin) usan cuentas de terceros. Activarlos contradice `FV:51` («para un producto, usar solo los canales de clave de API») y revierte `DG:9-11` (§0.1: CPA y OmniRoute como sidecars sin modificar) y `DG:21-26` (§0.4: sin enrutador propio, política como plugin de CPA), escritos el 2026-11-26. El encargo de reescribir el gateway en Rust ya revierte §0.4; lo que queda abierto es si las cuentas de suscripción entran: lo decide el usuario en la pregunta (b). Nunca entran en `tierwarden/auto*` por defecto. No se consume el feed de pago de freellmapi.

## §A4. Fases de migración

Topología hasta F6 (la GUI no pasa por tierwarden):

```text
omp ──8318──▶ tierwarden ─┬─ Nativo ─▶ ejecutores propios ─▶ upstream
                          └─ Legacy ─▶ 127.0.0.1:8317 ─┐
GUI ─────────────────8317──────────────────────────────▶ CPA 8.1.7 ─▶ upstream
```

Contrato de Legacy: reenvío sin parsear ni bufferizar (SSE y WS byte-fieles), conserva cabeceras, **no reintenta** respuestas de CPA; sí reintenta, acotado, errores de conexión hacia `:8317`. Una tabla de rutas por ruta/modelo/cliente decide Nativo, Legacy o Sombra (solo GET idempotentes); cambia en <1 s sin reiniciar. Un fallo nativo antes del primer byte puede caer a Legacy; después, no (`TF:106`). Supervisión: LaunchAgent de launchd con reinicio automático.

**Métrica de las puertas.** *Éxito visto por el cliente*: % de peticiones de omp cuya respuesta final de tierwarden es 2xx, por modelo pedido, en una ventana, frente a la misma métrica de CPA en la ventana anterior. *Fallo rápido*: cuando no hay candidato vivo, la respuesta llega en ≤1 s con `Retry-After` y sin intentos a pares en cooldown. Las puertas no se recalibran dentro de la fase que validan; un cambio de umbral lo aprueba el usuario antes de medir.

| Fase | Pasa a nativo | Peso medido | Puerta | Reversa |
|---|---|---|---|---|
| F0 | catálogo y export a omp (cadenas rotas, rol advisor); proxy puro HTTP+SSE+WS | ≥3,231 avisos; Devin 42 % de los fallos; ≈51 % de las peticiones | goldens SSE/WS byte-fieles; TTFT +≤5 ms p95; ≥20 sesiones WS; reversa con tierwarden caído ≤60 s cronometrada; reinicio automático probado; G12 con credenciales tapadas; **U7**: tierwarden inyecta `429` y `503` con `Retry-After` y se cuentan `model_change reason=fallback` en las sesiones de omp | volver las URLs de omp; restaurar su config |
| F1 | S2 `/v1/models` | 44.3 % de las peticiones | sombra: ids de CPA incluidos durante 3 días | ruta `models` a Legacy |
| F2 | G2-G3 motor; reasignaciones aprobadas (`auto/*` de `:8317` y Devin si sigue); G5 y G14 | 15 eventos `auto/*`; lo que quede de Devin tras F0 | éxito visto por el cliente ≥ CPA en los nombres reasignados; fallo rápido; prueba G14 | quitar alias/cadena |
| F3 | S1+T1+P1 chat → compatibles | 724 eventos, 561 fallidos (≈22 % de los fallos) | éxito ≥ CPA en cada modelo con éxito >0 en CPA; fallo rápido en los modelos con 0 éxitos; paridad PII | ruta por modelo a Legacy |
| F4 | P3+T2 Codex OAuth (chat), con login propio | 34.8 M tokens, 0 fallos | U3 probado con cuenta desechable; 0 fallos de auth en una ventana | ruta a Legacy (CPA conserva su token) |
| F5 | S3+S4+T4 (y T5) Codex-wire → Anthropic | 72.9 M tokens (65 %) | prueba S0 de D05 (WS de Codex, sesión, firmas) superada; goldens del corpus; paridad con `openaiResponsesWebsockets`, `openaiLiveSteering` y `storeResponses` activos; paridad PII; cloaking solo si (b) y U9 | ruta a Legacy |
| F6 | G9/G10 gestión y uso para la GUI; P4 si (b); promoción a `:8317` | sonda 39.6 % y cola de uso de la GUI | D02 y U1 resueltos | volver el puerto: minutos, no ≤60 s |

**Beneficio sin inflar.** Los 1,070 fallos de Devin (42 %) desaparecen en F0 si el usuario cambia el rol advisor: es configuración de omp, no mérito del gateway. Los 1,262 de compatibles casi muertos (50 %) no se convierten en éxitos con código: el upstream no responde. Lo que gana tierwarden es dejar de mandarles tráfico (cooldown, ranking) y contestar con fallo rápido para que omp cambie de modelo antes; mide intentos y latencia ahorrados, no éxitos. La ruta pesada y Codex ya funcionan: su valor es paridad, aislamiento y un solo planificador.

**Reasignación y Legacy.** Una entrada de la cadena aprobada (`<modelo pedido>` → destino elegido por el usuario) se sirve como ruta de tierwarden: lee el cuerpo, cambia solo `model` y reenvía (a un ejecutor nativo o a Legacy con el nombre nuevo). Es la única excepción a «Legacy sin tocar nada».

**Visibilidad y reinicios hasta F6.** La GUI solo ve lo que pasa por CPA; lo nativo lo muestra el almacén de uso de tierwarden. Durante cada reinicio de CPA (9 en 7 días, `LU:218`) Legacy recibe conexión rechazada, que tierwarden reintenta acotado y, agotado, devuelve la respuesta de límite que U7 confirme (`429` o `503` con `Retry-After`).

**Grabación (G12).** Capturas en carpeta local 0600 fuera de git, `Authorization`/`x-api-key` sustituidas por un marcador **antes de escribir**; los cuerpos llevan prompts: se borran al cerrar F5 (retención fina: D09) y nunca se publican. Al repo solo van goldens sintéticos generados contra un CPA de prueba con upstream falso (técnica de §A2).

**Umbrales fijos y origen.** TTFT +≤5 ms p95 (≈0.07 % del p50 de 6.9 s; D05); reversa ≤60 s (criterio del usuario); 3 días de sombra (~4 reinicios de CPA); 20 sesiones WS (muestra práctica); fallo rápido ≤1 s. «El doble de lo planificado»: el plan con estimación por fase se escribe al cerrar F0 y se compara contra él.

## §A5. Reintentos y pin de modelo

| Clase | Quién reintenta | Presupuesto |
|---|---|---|
| Nombre de modelo (pin), nativo | tierwarden, rotando credenciales del mismo modelo | ≤3 intentos, espera ≤30 s; agotado: respuesta de límite con el menor `Retry-After` real; nunca un 200 de otro modelo |
| `tierwarden/auto*` | planificador | ≤20 intentos, ≤45 s, silencio de stream 60 s, solo antes del primer byte (`FE:172-175`) |
| Legacy | CPA | 0 propios (CPA hace 3) |

Peor caso apilado: omp `maxRetries 3` × 3 de tierwarden (pin) = 9 intentos al upstream por petición del usuario; con `auto*`, 3 × 20 = 60, acotado por 45 s por intento de omp. Mitigación en v1: Legacy no suma; el fallo rápido corta los intentos a pares en cooldown; el tope global por cliente lo fija D06 (supuesto: existe). «Mismo modelo» = mismo id canónico del catálogo (D08) sin `prefix`.

## §A6. Manifiesto y umbrales unificados

`specs/coverage/v1.toml` + `cargo xtask coverage`: falla si un par (superficie, proveedor) con ≥1 % de los éxitos de inferencia en una ventana (hoy ≥15 de 1,433, **derivado**) no está marcado `native`, `legacy` u `out` con motivo. Fuentes: `usage.db` de CPA (incluye lo servido por Legacy) ∪ almacén de uso de tierwarden, unidos por id de traza (`X-CPA-TRACE-ID`, `LU:323`); tras F6, solo el propio. `/v1/models` y gestión no cuentan.

Un solo juego de umbrales, todos sobre la cuota de éxitos y en ventanas de 7 días:

| Regla | Umbral | Ventanas | Por qué |
|---|---|---|---|
| Marcado (test) | par ≥1 % | 1 | detectar pronto una ruta usada sin destino |
| Promoción o retiro | par ≥1 % en Legacy | 2 seguidas | evitar mover código por un pico |
| Apagado de CPA | Legacy total <2 % y ningún par en Legacy ≥1 % | 4 seguidas (≈30 días) | el 1 % por par impide que quede algo usado; el 2 % total acota la suma de muchos pares pequeños |

```toml
[[surface]] id = "S1"  route = "POST /v1/chat/completions"  status = "native"  evidence = "LU:77"
[[surface]] id = "P6"  route = "*"  executor = "meta"  status = "legacy"  reason = "47/47 fallidos"
```

## §A7. Lecturas de los datos que se prestan a error

- 72.9 M tokens salen de `LU:147` + `LU:150` (no de `LU:154`, que es Codex chat, 34.8 M).
- El tráfico Codex-wire va a claude, omniroutefree, experientiallab y devin; ninguno al ejecutor codex: F4 y F5 son fases distintas.
- responses→compat tiene tráfico (≥737 eventos, todos fallidos).
- Cadenas de omp con gateway: 8 encabezan un salto a `omniroute/auto/smart` (`LU:261-265`, `LU:268`) y 3 a `easycliproxy/auto/*`, que llegan a `:8317` (`LU:263-264`, `LU:268`). No todos los alias son de OmniRoute.
- Devin: el 82 % es la tasa de fallo de sus propios eventos; su peso en los fallos totales es el 42 %. La cifra antigua «~64 % de los fallos» sumaba Devin y compatibles como si el gateway los arreglara; ya no se usa.
- La grabación de F0 necesita redacción de credenciales desde F0.

## §A8. Evidencia de las respuestas a la revisión 1

- **Elefante 1, Pez 3 (Devin).** Cifras en §A1 (`LU:148`, `LU:151-152`, `LU:270`); camino de salida en §A3 P5. Sin cambiar el rol, Devin aporta el 16.5 % de los éxitos y bloquea el apagado (§A6).
- **Elefante 2 (beneficio y puertas F2/F3).** «Beneficio sin inflar» y «Métrica de las puertas» en §A4. La puerta antigua de F3 («éxito ≥ CPA») se cumplía sola en modelos con 0 éxitos; ahora esos se miden por fallo rápido.
- **Elefante 3 (demanda del motor, X8, §A7).** `LU:263-268` y `LU:281` muestran `id-privado-02` y `id-privado-03` por `:8317`; §A3 «Demanda del motor» y X8 corregido.
- **Elefante 4 (fallback de omp).** `LU:257` (`fallbackOn "usage-limit"`), `UL:63` (424 cambios por fallback), `UL:69`; U7 y prueba en la puerta de F0.
- **Elefante 5 (dueño OAuth).** P7/P8 en §A3: los tokens OAuth no se importan; login propio. Si U3 muestra que el segundo login invalida el primero, la reversa OAuth deja de ser ≤60 s (condición de revisión).
- **Elefante 6 (catálogo).** `DG:12-15` (§0.2: «el valor inmediato está en el catálogo»); F0 en §A4 con `cli/src/omp.rs` y `sync` (§A2).
- **Elefante 7 (IDs).** §A0.
- **Elefante 8 (F5).** D05 «Condición: T4 espera a la prueba acotada S0»; `LU:272`; puerta de F5 en §A4.
- **Elefante 9 (reutilización).** §A2: tabla recontada; `cpa-plugin/tests/golden/README.md` confirma que los goldens son de la RPC de plugins (`sdk/pluginapi/types.go`), por eso no valen como goldens HTTP/WS.
- **Elefante 10 (ToS).** Compuerta de ToS en §A3 con `DG:9-11`, `DG:21-26`, `FV:51`; pregunta (b) del cuerpo.
- **Pez 1, 8 (apagado y umbrales).** §A6.
- **Pez 2 (alcance según (b)).** §A3 «Proveedores, en dos bloques»; U9.
- **Pez 4 (O3 frente a O4).** O4 necesita U1 y G9 en F6, igual que O3 el día 1; la diferencia es el orden: F0-F5 no dependen de U1. La reversa de F6 es de minutos (tabla de §A4).
- **Pez 5 (criterios).** C5 por P7/P8 (sin token compartido); U3 es la prueba, no un conflicto.
- **Pez 6 (métricas).** §A0 y «Por qué 60.7 % y 63.7 %» en §A1.
- **Pez 9 (riesgos).** §A4 «Grabación», §A5 «Peor caso apilado».
- **Pez 10 (pregunta).** El sombrero rojo es obligatorio en el método (`specs/decisions/README.md`, paso 3). OmniRoute es destino de 8 cadenas de omp y, como omniroutefree, uno de los dos upstreams casi muertos (`LU:182`, `LU:281`).
