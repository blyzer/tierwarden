# D05 — Anexo: evidencia, mediciones y esbozo técnico

Anexo de [`../D05-nucleo.md`](../D05-nucleo.md). Contiene el detalle que el cuerpo resume: hechos con `archivo:línea`, mediciones, la precondición S0, el esbozo técnico **ilustrativo** (no vinculante: las firmas finales las fija el corpus de conformidad), criterios con umbrales, puertas y condiciones de revisión. El glosario básico está en el cuerpo.

**Glosario adicional.** *Cloaking*: reescritura de cabeceras y cuerpo que hace CPA para parecer el cliente oficial de un proveedor. *Huella TLS*: rasgos del saludo TLS por los que un servidor reconoce la biblioteca cliente. *Bytes dorados (goldens)*: bytes de serialización fijados en pruebas para detectar cambios de contrato. *Fuzz*: pruebas con entradas aleatorias. *Pin*: commit concreto de CPA usado como referencia. *Upgrade*: paso de HTTP a WS (respuesta `101`). Etiquetas internas: **B** hechos, **M** mediciones, **U** desconocidos, **T/S** opciones de traducción/pila, **P** piezas de la propuesta, **RB** rebanadas de entrega, **K** puertas (pruebas de aceptación de D05; las **Gn** son funciones de D01), **CR** condiciones de revisión; `D01-T1…T7` son los pares de D01. Subpreguntas: **Q1** pila, **Q2** streaming, **Q3** traducción, **Q4** frontera con planificador y extensiones. Los umbrales marcados *(propuesto)* son del autor, no medidos en producción.

## §0 Correspondencia con la D01 vigente (leer antes que el resto)

La migración (antes D03) se integró en [`../D01-alcance-y-migracion.md`](../D01-alcance-y-migracion.md) y D01 renumeró sus elementos. Las citas `D01:<línea>` y `D03:<línea>` de las secciones siguientes apuntan a borradores anteriores; **mandan las equivalencias de esta tabla**. El cuerpo de D05 ya usa la numeración vigente.

| Término de este anexo | Equivalente en la D01 vigente (anexo de D01, §A3 y §A4) |
|---|---|
| Identificadores del cuerpo | **Fn** = fases de D01 (F0-F6); **Gn** = funciones de D01 (G1-G14; en este anexo aún «F1, F2, F4, F5, F12, F14» cuando se habla de funciones = G1, G2, G4, G5, G12, G14); opción **L** = delegar en CPA (antes «F»); **Kn** = puertas de D05 |
| «4 pares Must» `D01-T1…T4` | T1 chat→compat, T2 chat→Codex, T3 chat→Antigravity, T4 Responses→Anthropic con razonamiento y firma (v1) |
| «Should» `D01-T5…T7` | T5 Responses→compat (vía planificador con `503`+`Retry-After` o `Legacy`); T6 chat→Claude y T7 Responses→Codex, deseables |
| «F4/F5 Must» | F4 recorte (*clamp*) de razonamiento; F5 filtro de secretos/PII que falla cerrado; ninguna ruta nativa sin redacción equivalente a la de CPA |
| aislamiento F14 | F14: prueba de aceptación en la fase F2 (matar un ejecutor y provocar un pánico en un filtro con streams vivos) |
| grabación P11 / V4 | F12 modo `record`: carpeta local 0600 fuera de git, credenciales sustituidas antes de escribir; al repo solo goldens sintéticos contra un CPA de prueba |
| clase **N** (pin duro) | modelo pedido por nombre (F1): `request-retry 3`, espera ≤30 s; agotado ⇒ `429`/`503` con `Retry-After` |
| clase **A** (`auto*`) | F2: bucle ≤20 intentos / ≤45 s solo para `tierwarden/auto*` |
| clase **L** (`Legacy`) | ruta a CPA: 0 reintentos de **respuestas** (CPA ya hace 3); sí reintento acotado de **conexión** rechazada hacia `:8317` (reinicios de CPA) y, agotado, la respuesta de límite de D01 (`429`/`503` con `Retry-After`, según su U7) — D01 §A4, contrato de Legacy |
| M0 / «D03 F0.x» | fase F0: proxy puro en `:8318`; SSE/WS byte-fieles en goldens; TTFT +≤5 ms p95; ≥20 sesiones WS; reversa ≤60 s; F12 con redacción de credenciales |
| M1…M4 / «D03 F1…F6» | RB0 ⇒ F2 (motor, G5, G14) + F3 (T1); RB1 ⇒ F4 (T2 chat → Codex, ejecutor Codex aparte; **sin** Codex-wire nativo); RB2 ⇒ F5 (Codex-wire nativo HTTP+WS + T4); RB3 ⇒ F6 y cola (T3, T5-T7; Devin solo si D01 lo hace nativo, P5) |
| R6/R10 de D01 (`D01:359`, `D01:363`) | condición de revisión vigente de D01: «D05 no traduce Responses → Anthropic sin perder razonamiento ⇒ reabrir esa parte» |
| «D03 Anexo B» (`copy_bidirectional`, `legacy_fallback_before_first_byte`) | topología de D01 §A4 (omp → `:8318` → nativo o `Legacy` → CPA); la mecánica queda en §5 P1 y P6 de este anexo |

Gemini/Vertex y realtime quedan fuera de v1 (D01); el códec Gemini es solo una prueba de C6 (CR8).

## §1 Claves de evidencia

**Claves de evidencia** (todas con `archivo:línea`; las líneas son las del archivo tal como está hoy):

| Clave | Archivo |
|---|---|
| `CC` | `specs/discovery/cpa-capabilities.md` |
| `FE` | `specs/discovery/freellmapi-engine.md` |
| `LU` | `specs/discovery/live-usage.md` |
| `PC` | `specs/discovery/cpa-plugin-composition.md` |
| `TF` | `specs/discovery/tierbridge-plugin-findings.md` |
| `UL` | `~/repositories/llm-tierbridge/docs/usage-and-language.md` |
| `FC` | `~/repositories/llm-tierbridge/docs/freellmapi-into-cpa.md` |
| `IPC` | `~/repositories/llm-tierbridge/crates/tierbridge-ipc/src/lib.rs` |
| `LTB` | `~/repositories/llm-tierbridge/` (rutas relativas: `Cargo.toml`, `crates/tierwarden/src/*.rs`) |
| `SPK` | `specs/decisions/evidence/D05-spike*.rs` (mediciones hechas para esta decisión; reproducibles) |

## §2 Hechos

### §2.1 (B1) Qué tráfico hay que sostener (ventana de 7 días)

| Hecho | Evidencia |
|---|---|
| 85,146 líneas de petición; inferencia: `POST /v1/chat/completions` 4,077, `POST /backend-api/codex/responses` 1,681, WebSocket de ese mismo path 185. `/v1/messages`, `/v1beta/*`, imágenes, audio, embeddings: 0 hits | `LU:70-82` |
| 90.4 % de los eventos (3,574 de 3,953) tienen TTFT > 0, es decir, son SSE; `reasoning_effort` en 80.7 % | `LU:141` |
| El WebSocket de Responses lleva 69 M de 79 M `[tok]` proxiados; 365 sesiones WS, 67.3 M `[tok]`, media 7.2 s; 185 *upgrades* HTTP (`LU:80`): las dos cifras no cuadran (U11) | `LU:294`, `LU:161`, `LU:80` |
| Pares de formato en uso: Chat → {compat ×7 hosts, Codex, Devin, Antigravity, Meta}; **Responses (HTTP y WS) → Anthropic Messages** es el camino pesado (72.9 M tokens) | `LU:161` |
| Concurrencia pico: CPA 7-8 peticiones en vuelo, 6-7 req/s; omp 16; OmniRoute 20-25 | `UL:42-48` |
| CPA pesa 70 MB de binario y ~163 MB de RSS | `UL:13`, `UL:82` |
| Latencia de llamadas OK: chat p50 6.9 s, p90 16.8 s, máx 60 s; codex p50 9.6 s, p90 19.2 s, máx 38.9 s | `LU:195` |
| Fallos de hoy: 60.7 % de 5xx; "Stream ended before producing a non-ping SSE event" 419 veces; 413 111 veces (causa no registrada); "modelo retirado" 980: `not_found` del upstream que CPA sirve como **502** | `LU:192`, `LU:202`, `LU:217`, `LU:201` |
| Razonamiento: 164 recortes (clamp) + 725 validaciones fallidas; `minimal` no admitido (niveles válidos low/medium/high); 276 fallos de ExperientialLab | `LU:141`, `LU:203` |
| Filtro previo (redacción de secretos/PII) actuó en 4,746 peticiones | `LU:318` |
| 9 reinicios del núcleo en 7 días; recarga en caliente de config y credenciales obligatoria | `LU:218`, `LU:322` |
| Cabeceras de traza/versión y CORS abierto | `LU:323` |
| Hoy `streaming bootstrap/keepalive` está en 0 | `LU:316` |

### §2.2 (B2) Cómo lo hace CPA (lo que hay que igualar o superar)

| Hecho | Evidencia |
|---|---|
| Traductores por pares `internal/translator/<to>/<from>`, registro `translator.Register(from, to, reqFn, …)` | `CC:21`, `CC:69` |
| Matriz de 5 orígenes × 5 destinos con una celda nativa: 25 celdas con traductor (+ `interactions/claude`). La suma de las celdas de `CC:73-77` es **51,764 líneas Go** (suma mía). `CC:21` dice "≈61k (+5,389 `common`)": no cuadran, **desconocido** cuál es la cifra buena | `CC:73-77`, `CC:79`, `CC:21` |
| Celdas más grandes: Responses → Gemini 5,971 y Responses → Claude 5,505 (el par que más tráfico real lleva) | `CC:77`, `LU:161` |
| **Pares observados en el tráfico real** (Chat→compat 107, Chat→Codex 2,008, Chat→Antigravity 1,718, Responses→Claude 5,505, Responses→compat 3,539) suman **12,877 líneas Go** (suma mía) = 24.9 % de la matriz; son 4 Must de D01 + Responses→compat (ver B5) | `CC:73-77`, `LU:161` |
| xai, kimi, copilot, devin, meta no tienen directorio de traductor como destino; Devin habla un cable propio (`helps/devin_wire.go`) | `CC:80`, `CC:95` |
| `internal/thinking`: 3,628 líneas, con tipo canónico `ThinkingConfig` y un aplicador por proveedor | `CC:25` |
| `internal/signature` (3,951 líneas) e `internal/cache` (3,405, "request-signature caching", `AGENTS.md`): firma y caché de request-signature; puntos de entrada no inspeccionados | `CC:39` |
| El ejecutor de Claude incluye cloaking (4,565 líneas), firma y política de huella; Antigravity, reproducción de razonamiento (3,798) | `CC:87`, `CC:91` |
| Cloaking activo hoy para claude/xai/codex | `LU:39` |
| Interfaz `ProviderExecutor`: `Identifier`, `Execute`, `ExecuteStream`, `Refresh`, `CountTokens`, `HttpRequest` | `CC:99` |
| Ganchos de pipeline que CPA expone a plugins: `request.translate/normalize/intercept_before/after/patch_body_*`, `response.translate/normalize_*/intercept_stream_chunk` | `CC:149-150` |
| Los manejadores WebSocket de Responses de CPA son ≈5.0k líneas en 8 archivos; el paquete `session` tiene 3,942 líneas (contenido no inspeccionado) | `CC:18`, `CC:24` |
| Bucle de reintento en el conductor: `request-retry`, `max-retry-credentials`, `max-retry-interval`; hoy 3 y 30 s | `CC:161-164`, `LU:24` |
| Ritmo de cambio: 587 commits en 30 días; `openai_compat_executor.go` 17 cambios, `sdk/pluginapi/types.go` 15; `internal/translator/` "aislado, no tocar" según su `AGENTS.md` | `FC:45`, `FC:52-53`, `FC:58-60` |
| Licencia de CPA: MIT | `LTB/docs/sources.md:14` |

### §2.3 (B3) Cómo lo hace freellmapi

| Hecho | Evidencia |
|---|---|
| Interfaz de proveedor: `chatCompletion` y `streamChatCompletion` → `AsyncGenerator<ChatCompletionChunk>`; ayudantes `fetchWithTimeout`, `readWithStallTimeout`, `firstByteBudgetMs`, `readSseStream` | `FE:224`, `FE:228` |
| 104 proveedores; 36 son configuración declarativa de `OpenAICompatProvider` | `FE:234-239` |
| Superficies Anthropic/Gemini/Ollama/Responses con mapas `anthropic-map.ts` (232), `gemini-map.ts` (81), `gemini-wire.ts` (531), `inbound-chat.ts` (607). **Inferencia mía:** el pivote interno es el formato Chat; el estudio no verificó los internos de esas rutas | `FE:288`, `FE:302-317`, `FE:418` |
| Bucle de fallback con ganchos (`route`, `dispatch`, `logFailure`, `onFatal`…); 20 reintentos máx., presupuesto de tiempo 45 s, silencio máximo de un intento en stream 60 s | `FE:182`, `FE:172-174` |

### §2.4 (B4) Lecciones del plugin de tierbridge (lo ya probado en vivo)

| Hecho | Evidencia |
|---|---|
| El host de CPA no vuelve a preguntar al router cuando el modelo elegido falla: el reintento tiene que vivir en el núcleo | `TF:59-62` |
| Con el ejecutor propio, el fallback en streaming solo es válido **antes del primer chunk**; defaults `max-attempts 3` (1-50), `deadline-seconds 120` (en streams solo cubre la espera del primer chunk) | `TF:106-107` |
| El host nunca envía `plugin.shutdown`; se perdió estado reciente hasta flushear en `quiesce` | `TF:69` |
| Se verificó contra un CPA de prueba en puerto aparte (18417), sin tocar el vivo | `TF:39`, `TF:115` |

### §2.5 (B5) Trabajo previo en Rust que se puede reutilizar

| Hecho | Evidencia |
|---|---|
| Workspace edición 2024, `resolver 3`, `unsafe_code = "forbid"`, `panic = "unwind"` (el plugin hace `catch_unwind`), `ureq 3` (cliente síncrono), `postcard 1` | `LTB/Cargo.toml:2,7,28,36,17,22` |
| El motor `tierwarden` previo es **síncrono**: un hilo por conexión sobre socket Unix; estado en `std::sync::Mutex` | `LTB/crates/tierwarden/src/server.rs:1-2,72-74`, `engine.rs:36,116-118` |
| IPC: una petición a la vez por conexión; `MAX_FRAME` = 16 MiB; regla "solo añadir variantes al final"; `PROTO_MAJOR` 1 | `IPC:11`, `IPC:40`, `IPC:16-21`, `IPC:34` |
| Entorno: `rustc 1.99.0`, `cargo 1.99.0`; el registro local de cargo ya contiene tokio 1.54, axum 0.8.9, hyper 1.12, reqwest 0.13.5, tokio-tungstenite 0.28, rustls 0.23.46, postcard 1.2 (observado en `~/.cargo/registry/src`; probablemente por el workspace de oh-my-pi, **inferido**) | observación del autor |
| Borradores de otras decisiones (no adoptados): D03 propone `tokio` + `hyper 1.x` + `hyper-util` + `tower`, WS byte-fiel con `copy_bidirectional` sobre streams *upgraded* y sniff del primer byte para RESP (Anexo B de D03, `D03:333-334`; `legacy_fallback_before_first_byte` en `D03:343`). D01: **Must** `D01-T1…T4` = chat→compat, chat→codex, chat→antigravity, responses→anthropic (+ razonamiento), 9,338 líneas Go (`D01:252`); **Should** `D01-T5…T7` = responses→compat 3,539, chat→claude 1,347, responses→codex 607 (`D01:253`); F4/F5 Must (`D01:265-266`); clases de reintento N/A/L (`D01:277-285`); hitos M0-M4 (`D01:338-342`). Las versiones del registro local no se usan para juzgar | `D03:333-334`, `D03:343`, `D01:252-253`, `D01:265-266`, `D01:277-285`, `D01:338-342` |

### §2.6 (B7) Desconocido (marcado, no inferido)

| Id | Qué no sabemos | Por qué importa |
|---|---|---|
| U1 | Formato y extraibilidad de los fixtures de las 644,262 líneas de test de CPA (`CC:5`) | de ahí saldría el corpus de conformidad |
| U2 | Distribución real de TTFT (solo se sabe qué parte es > 0, `LU:141`) | calibra los timeouts de la tabla P6 |
| U3 | Si CPA suplanta la huella TLS (uTLS o similar) hacia Claude/Codex; solo se sabe que hay cloaking y política de huella (`CC:87`, `LU:39`) | un cliente rustls tiene otra huella que Go |
| U4 | Protocolo WS de Codex más allá de "≈5.0k líneas": eventos de entrada, cancelación, continuidad de sesión, `previous_response_id`/`store` (`CC:18`, `CC:24`) | define la máquina de estados del socket; lo resuelve S0 (§4) antes de RB2 |
| U5 | Cómo gestiona CPA `previous_response_id`/`store` de Responses y si el replay de razonamiento exige estado de sesión | afecta a la IR (el `SessionStore` reservado en P3); lo resuelve S0 |
| U6 | Contradicción 51,764 vs ≈61k líneas de traductores (B2) | tamaño de la referencia |
| U7 | Si las secciones críticas del motor previo (`Mutex`) se mantienen sin cruzar `await` | riesgo al llamarlo desde async |
| U8 | Un front tokio que sirva HTTP y RESP en el mismo puerto (sniff del primer byte): **no probado** | `LU:333`; afecta a D02/D03 |
| U9 | Memoria por conexión de streaming y por sesión WS | gate K7 |
| U10 | Cuántos campos de cada formato no tienen equivalente 1:1 en otro | solo lo dirá el corpus |
| U11 | Qué cuenta `[tok]` en el almacén de uso de CPA (¿incluye entrada y caché?) y la conciliación 185 *upgrades* (`LU:80`) vs 365 sesiones (`LU:161`) | el "87 %" y la base de K7 dependen de ello; lo resuelve S0 |

## §3 (B6) Mediciones para esta decisión

Código reproducible en `evidence/D05-spike1-ir.rs`, `D05-spike1-uds.rs`, `D05-spike2-cancel.rs` y `D05-spike3-ipc-flows.rs` (clave `SPK`). Una máquina, perfil release: sirven como orden de magnitud, no como confirmación ni presupuesto (las medidas vinculantes son las puertas K2/K3/K7/K10).

| Id | Medición | Resultado |
|---|---|---|
| M1 | ¿Puede una IR con JSON abierto viajar en postcard? (`SPK/D05-spike1-ir.rs`) | `serde_json::Value`: serializa pero **no deserializa** (`WontImplement`). `RawValue`: falla (`SerdeDeCustom`). `#[serde(flatten)]`: falla al serializar (`SerializeSeqLengthUnknown`). `skip_serializing_if`: no hace ida y vuelta (`DeserializeBadOption`). `Vec<u8>` con el JSON crudo y un `enum` simple: **sí** (el `Ev::Text` ocupa 7 bytes) |
| M2 | Coste por chunk (chunk Chat de 273 B → IR → SSE de Claude), 2 M iteraciones | solo validar el JSON 254 ns; decodificar a IR 320 ns; decodificar + codificar 393 ns; + salto postcard 426 ns |
| M3 | Salto síncrono a un proceso extensión por socket Unix (`SPK/D05-spike1-uds.rs`), 100 k idas y vueltas | p50 21-22 µs, p99 103-115 µs para 64 B, 512 B y 4 KiB; el máximo llegó a 7.3 ms (valor atípico) |
| M4 | Cancelación de punta a punta (`SPK/D05-spike2-cancel.rs`): cliente → axum 0.8 → reqwest 0.13 → upstream SSE falso, **sin códec ni búfer previo al compromiso** (una muestra, solo SSE) | el primer chunk llega a 54 ms (el upstream emite cada 50 ms); al cerrar el cliente, el stream del upstream se descarta a **7 ms** (granularidad de sondeo 5 ms). Binario de 6.3 MB sin strip; compilación en frío 67 s |
| M5 | Canal asíncrono real: host y extensión en **procesos distintos**, una conexión Unix por flujo (`SPK/D05-spike3-ipc-flows.rs`), 8 y 200 flujos, 273 B cada 20 ms, un consumidor parado, una cancelación | latencia p50 ≈ 260 µs, p99 5-7 ms, máx 16-26 ms; consumidor parado sin efecto en los demás; RSS 2.5 → 3.2 MiB; cancelación cruzando el proceso 37-83 µs; alta en reposo p50 74 µs (en ráfaga de 200, p50 13 ms) |

**Supuesto marcado:** 7 req/s × ~50 chunks/s por petición = 350 chunks/s (el 7 sale de `UL:47`, el 50 es mío). Con M2 (393 ns) el códec ocupa 0.014 % de un núcleo (con 426 ns, 0.015 %).

## §4 Precondición S0 (camino Responses → Anthropic)

**S0, precondición para adoptar T4 en el camino pesado (no bloquea RB0' ni RB0 ni RB1).** El camino Responses → Anthropic (≈60-87 % de los `[tok]` según el denominador, ver B1) depende de incógnitas que solo se resuelven mirando a CPA: el protocolo WS de Codex (U4), `previous_response_id`/`store`/entrada incremental (U5) y el comportamiento de `internal/signature` (3,951 líneas) e `internal/cache` (3,405, "request-signature caching") más el *thinking replay* del ejecutor de Claude (`CC:39`, `CC:87`), que ninguna IR sin estado reproduce. S0 captura todo eso **contra un CPA de prueba en puerto aparte** (patrón de `TF:39`/`TF:115`, p. ej. 18417; credenciales sintéticas, upstreams falsos; **nunca** el vivo `:8317`, sobre el que no se hace nada):

1. ≥ 20 sesiones WS sintéticas con y sin `previous_response_id`/`store`, entrada incremental, cancelación y error: secuencia ordenada de tramas en ambos sentidos.
2. Peticiones multi-turno con herramientas y razonamiento firmado: diferencia de lo que recibe el Anthropic falso en el turno 2+ con y sin la caché de firmas.
3. Conciliar 185 *upgrades* (`LU:80`) con 365 sesiones (`LU:161`) con un contador explícito (conexión vs. `response.create`) y fijar qué cuenta `[tok]`.

*Salida:* `specs/discovery/cpa-ws-signature.md` y uno de tres veredictos: (a) la IR sin estado basta; (b) hace falta el `SessionStore` (ya reservado en P3: no reabre D05); (c) el par se queda en `Legacy` o en T1 (`D01:359`; pasante no es posible entre formatos distintos). **Efecto sobre la adopción:** D05 se adopta salvo "T4 para Responses → Anthropic", que queda **condicionada a S0**; la rebanada RB2 no empieza sin S0, y S0 corre en paralelo a RB0'.

## §5 Esbozo técnico (ilustrativo)

### §5 P1. Pila (Q1)

| Pieza | Elección |
|---|---|
| Runtime | `tokio 1.5x` multi-hilo, sin ajustes (pico de 8 en vuelo; los hilos por defecto sobran) |
| Front | `hyper 1.12` + `hyper-util` + `http-body-util` con bucle de aceptación **propio** (no `axum::serve`) + `tower` (auth, límites, trazas) + **`tower-http`** (`CatchPanicLayer` para pánicos *antes* de enviar la cabecera; ver P10) + `axum 0.8` solo como `Router` de rutas nativas |
| Cliente hacia CPA (`Legacy`) | `hyper::client::conn::http1` (`with_upgrades`) + `hyper::upgrade::on` en ambos lados + `tokio::io::copy_bidirectional` sobre los streams *upgraded* (D03 Anexo B, `D03:333`): ni parsea ni reencuadra tramas WS. `reqwest` no se usa aquí porque no expone el *upgrade* crudo |
| Cliente upstream nativo | `reqwest 0.13` (rustls) **detrás de `trait UpstreamClient`** (un cliente por configuración de proxy/credencial, cacheado); si U3 se confirma, se cambia la implementación sin tocar nada más |
| WS nativo | servidor y cliente con `tokio-tungstenite 0.28` (solo a partir de RB2; `Legacy` no lo usa; el tap de grabación usa su propio decodificador pasivo, §9.5) |
| Perfil | `panic = "unwind"`, `unsafe_code = "forbid"` en todos los crates `tw-*`, `lto` en release |
| Estado compartido | `ArcSwap<Config>` para recarga en caliente; ningún `Mutex` cruza un `await` (regla de revisión; U7) |

### §5 P2. Crates (orientativo: el reparto exacto lo confirma la primera rebanada)

```text
tw-canon     IR, WireId, traits Codec/FrameDecoder/EventEncoder, FrameRef, SseTap, JsonPatch        [sin tokio, sin E/S]
tw-codecs    un módulo por formato (openai_chat, openai_responses, anthropic_messages, cloudcode, codex, codeium) + `compat` dirigido por datos (V2)
tw-core      pipeline, Executor/Planner/Next, bucle de intentos por clase, punto de compromiso, supervisor de componentes (P10), apagado   [tokio]
tw-upstream  UpstreamClient (reqwest), cliente hyper `conn` para Legacy, cliente WS, pools por proxy
tw-http      front hyper, rutas nativas (axum), auth, SSE/WS hacia el cliente, `LegacyExecutor` pasante, sniff HTTP/RESP (F6), tap de grabación (P11)
tw-ipc       evolución de `tierbridge-ipc` (postcard; una conexión por flujo; control + latido; P7)
conformance  corpus + arnés (V1); cargo-fuzz sobre decode_request y FrameDecoder
```

`tw-canon` y `tw-codecs` **no dependen de tokio**: así los fuzzers, los *goldens* y una posible extensión WASM los usan tal cual (V3).

### §5 P3. La IR (reglas; la forma exacta la fija el corpus K1)

Lo que sigue es **ilustrativo**: enuncia qué debe poder expresar la IR y las reglas que la mantienen serializable con postcard (M1). Las firmas finales se fijan con el corpus, no antes (riesgo de T3).

```rust
pub struct WireId(pub String);   // ABIERTO: "openai-chat", "openai-responses", "anthropic-messages", "cloudcode", "codex", "codeium"
                                 // son constantes de tw-canon; un formato nuevo es una cadena nueva y no obliga a editar este crate
pub struct CanonRequest {
    model: String, system: Vec<Part>, turns: Vec<Turn>,
    tools: Vec<ToolDef>,                       // esquema como Vec<u8> (JSON crudo), nunca serde_json::Value
    tool_choice: ToolChoice, parallel_tool_calls: Option<bool>,
    sampling: Sampling,                        // temperature, top_p, top_k, seed, penalizaciones (Option<f32>/Option<u32>)
    stop: Vec<String>, response_format: Option<ResponseFormat>,   // esquema de salida estructurada como JSON crudo
    reasoning: Option<Reasoning>, max_output_tokens: Option<u32>, stream: bool,
    service_tier: Option<String>, store: Option<bool>, previous_response_id: Option<String>,
    origin: WireId, ext: Vec<ExtField>,        // ext: (wire, ruta, JSON crudo) de lo que no tiene equivalente, con cuenta de pérdidas
}
// Part: Text{text, cache: Option<CacheHint>} | Image | ToolCall | ToolResult | Reasoning{text, signature, opaque}
// Reasoning { effort: Option<Effort>, budget_tokens, summary }      Effort(String): abierto
// Event: Start | PartStart | Delta | PartStop | Usage | Stop{reason} | Ping | Incomplete{reason} | Error{kind, message, retryable, raw} | Ext
```

Reglas (todas verificables):

1. **Serialización (M1):** sin `serde_json::Value`, `RawValue`, `flatten`, `untagged` ni `skip_serializing_if`; el JSON abierto viaja como `Vec<u8>`.
2. **Evolución:** en los enums solo se **añaden** variantes al final (regla de `IPC:16-21`). En las `struct`, postcard codifica por orden y **no tolera campos nuevos**: cualquier cambio de campos sube `ir_major`, el `Hello` de `tw-ipc` lo declara y el supervisor rechaza una extensión con otro `ir_major`. Por eso la IR solo cruza a **etapas** compiladas en el mismo release (P7), nunca a ejecutores.
3. **Formato abierto:** `WireId` es una cadena registrada (el `WireRegistry` de `tw-core` asocia id → códec); los nativos son constantes y **no hay `enum Wire` cerrado**. Un ejecutor externo declara en su `Hello` el `WireId` que habla; si es un formato nuevo y cliente y upstream coinciden, funciona como pasante sin tocar `tw-canon`. Traducir desde o hacia un formato nuevo exige un códec en proceso (un módulo en `tw-codecs`, o WASM si D04 lo elige): **los códecs fuera de proceso quedan fuera de alcance de v1** (hoy solo cruzan tramas de proveedor y etapas, P7).
4. **Razonamiento:** `Effort` es abierto (los niveles reales incluyen `low/medium/high/xhigh/max`, `sources.md:82`; además `none`/`minimal`). **El orden no sale de la posición de una variante ni de `derive(Ord)`**: lo da una función explícita `rank()` (`none < minimal < low < medium < high < xhigh < max`; nivel desconocido ⇒ no se recorta, se deja pasar y se cuenta). `clamp(permitidos)` elige el nivel permitido de rango más próximo, y a igual distancia el inferior (`minimal` → `low`, `LU:141`, `LU:203`); los permitidos son la lista ordenada por modelo del catálogo (D08, `reasoning_options`). Cada recorte incrementa `tw_reasoning_clamped_total{model,from,to}`. Hoy `internal/thinking` ocupa 3,628 líneas (`CC:25`).
5. **Campos que la IR debe cubrir desde el primer corpus:** `stop`, `response_format`, `parallel_tool_calls`, `service_tier` (campo de `LU:321`), `previous_response_id`/`store`, `cache_control` por parte. Si el corpus K1 encuentra otros, suben `ir_major` antes de RB0.
6. **Errores como eventos:** `Event::Error` (Anthropic `event: error`, Responses `response.failed`) y `Event::Incomplete` (`response.incomplete`) son parte de la IR; sin ellos el punto de compromiso no podría clasificar un `200` cuyo primer evento es un error (caso `LU:202`).
7. **Estado:** la IR es sin estado, pero `EncodeCx` lleva un `&dyn SessionStore` (vacío hasta que S0 lo pida) para firmas, `previous_response_id` y *replay* de razonamiento. El estado propio de un proveedor (la caché de firmas de Claude) vive en **su ejecutor**, no en la IR.
8. **Agrupamiento Responses → `Turn`:** los ítems planos de Responses se agrupan por rol (razonamiento + mensaje + llamada a herramienta de un turno de asistente = un `Turn`); los ids de ítem y `encrypted_content` viajan en `Part::Reasoning.opaque` y `ext`. Que sea sin pérdidas es una **hipótesis**: la valida el corpus de Responses → Messages (K1) y S0.
9. **Decodificación tolerante:** `decode_request` nunca rechaza lo que CPA aceptaba: un campo desconocido va a `ext`, no es un error; solo el JSON malformado da 400 (como CPA). La política `strict-loss` (pérdida de campo ⇒ error) existe pero está **desactivada por defecto**.

### §5 P4. Códecs y camino de datos

```rust
// ILUSTRATIVO. FrameRef es prestado (entrada de los decodificadores); UpFrame es propio (lo que sale de un ejecutor), no se mezclan.
pub struct FrameRef<'a> { pub event: Option<&'a str>, pub data: &'a [u8] }          // SSE, mensaje de texto WS o línea NDJSON
pub struct UpFrame { pub event: Option<Bytes>, pub data: Bytes }
pub trait Codec: Send + Sync + 'static {
    fn wire(&self) -> WireId;
    fn head(&self, req: &RawRequest) -> Result<Head, CodecError>;        // lectura ligera y tolerante: model, stream, effort
    fn patch_request(&self, body: &mut JsonBody, p: &Patch) -> Result<(), CodecError>;      // mismo formato: modelo/alias, clamp, redacción
    fn is_significant(&self, f: &FrameRef<'_>) -> Significance;           // Significant | Neutral(Ping/Start) | Error(kind): sin IR
    fn error_frame(&self, e: &ErrorInfo) -> Bytes;                        // error terminal en este formato
    fn decode_request(&self, head: &Head, body: &[u8]) -> Result<CanonRequest, CodecError>;
    fn encode_request(&self, req: &CanonRequest, to: &Target, cx: &EncodeCx) -> Result<Encoded, CodecError>;   // body, ruta, pérdidas
    fn decode_response(&self, body: &[u8]) -> Result<CanonResponse, CodecError>;
    fn encode_response(&self, r: &CanonResponse) -> Result<Bytes, CodecError>;
    fn stream_decoder(&self) -> Box<dyn FrameDecoder>;                    // FrameRef → Events
    fn stream_encoder(&self, cx: &StreamCx) -> Box<dyn EventEncoder>;     // Event → tramas
}
```

El encuadre (`SseParser`, lector WS, NDJSON) va **separado** del códec. Los codificadores son con estado (índices de bloque de Anthropic; `sequence_number` e `item_id` de Responses; Gemini exige los argumentos de herramienta completos y los acumula).

**Qué garantiza C1, con precisión.** Hay clamp (`reasoning_effort` en el 80.7 % de los `[ev]`, `LU:141`), redacción obligatoria (`D01:266`; 4,746 peticiones, `LU:318`) y reescritura de `model`/alias; todas necesitan *leer* el cuerpo. Por eso C1 no promete "bytes intactos en la petición" sino:

- **Respuesta y stream con el mismo formato de cliente y upstream:** tramas idénticas byte a byte. El pasante reenvía los chunks tal como llegan; un **`SseTap`** (encuadrador SSE mínimo, sin códec, que solo observa) más `is_significant` detecta el primer evento significativo, el stream vacío y el `usage` final sin alterar nada. Hasta el compromiso se retienen los bytes (≤ 1 MiB, el límite de evento); después, se reenvían sin copiar.
- **Petición del mismo formato:** el cuerpo original se conserva como `JsonBody` (JSON con orden de claves y números exactos, *in-process*: la restricción de M1 es solo para lo que cruza procesos) y se aplica un **parche tipado** (`Patch`: fijar `model`, recortar el nivel, redactar textos). Resultado: **sin parche, bytes idénticos; con parche, idéntico salvo las rutas parcheadas**; los campos desconocidos sobreviven siempre.
- **Entre formatos distintos:** lo que no tiene equivalente va a `ext`, se cuenta (`tw_codec_loss_total`) y, si `strict-loss` está activa, da error.

**Camino de una petición.** El planificador trabaja sobre una **cabecera de ruta** (`RouteCx`: clase, formato, modelo, flujo sí/no, nivel de razonamiento, cliente, ruta), *no* sobre la IR; así sirve también a `Legacy` y a rutas sin IR (modelos, gestión). La IR se decodifica **después** de planificar y solo si hay traducción entre formatos distintos. Las etapas se dividen en dos niveles: **de petición** (alias, redacción F5 —solo en rutas nativas, contrato bytes → `Patch`, §9.3—: una vez, antes del primer intento, para que un reintento no vuelva a redactar ni envíe nada sin redactar) y **de intento** (clamp, que depende del modelo elegido por el planificador; reescritura de `model`; cloaking dentro del ejecutor).

```text
ingreso(formato A) ─head tolerante→ RouteCx ─[alias]→ Planner(D06) ─[si nativo: redacción G5, §9.3] ─→ Attempt{ejecutor, credencial, modelo, formato B}
   ├─ clase L (Legacy)        → reenvío crudo HTTP/SSE/WS a CPA; sin IR, sin etapas salvo auth/cabeceras y la reasignación aprobada de D01 (cambia solo `model`); sin redacción G5 propia (CPA aplica la suya, §9.3)
   ├─ A == B                  → JsonBody + parche tipado (clamp, model) → Executor → bytes crudos + SseTap → cliente
   ├─ existe PairOverride(A,B)→ camino a medida
   └─ A != B                  → decode_request tolerante → CanonRequest ─[etapas de intento]→ encode_request(B) ─Executor→ UpFrame
                                 ─FrameDecoder(B)→ Events ─[etapas de chunk]→ EventEncoder(A) → cliente
```

`PairOverride` solo se admite con un caso del corpus que la IR no pueda pasar y con anotación en el código del campo perdido; el primer candidato es Responses → Messages. La IR añade ≈ 0.4 µs por chunk (M2): el pasante es por **fidelidad** (C1) y por no decodificar lo que no hace falta, no por velocidad. **Dónde sirve cada camino** (tráfico real, B1): pasante puro = `Legacy` (todo lo no migrado) y compat→compat; pasante con parche = T1 chat → compat (mismo formato) y, si algún día tiene tráfico, T7 Responses → Codex (mismo cable; hoy **0 eventos**: las 1,681 POST + 185 WS de Codex-wire van a Anthropic, y los 34.8 M `[tok]` son de **chat → Codex**, `LU:147-154`); IR = los pares entre formatos distintos: el camino pesado Responses → Anthropic (T4), chat → Codex (T2), chat → Antigravity (T3) y chat → Devin si D01 lo hace nativo.

### §5 P5. Contrato de ejecutor y de planificador (Q4, parte núcleo)

```rust
// ILUSTRATIVO (traits `dyn` ⇒ futuros en caja). Fija qué debe poder hacer, no firmas definitivas.
pub struct RouteCx { pub class: Class /* N | A | L */, pub wire: WireId, pub model: String, pub stream: bool,
                     pub effort: Option<String>, pub client: ClientId, pub path: String, pub started: Instant }
pub trait Executor: Send + Sync + 'static {
    fn id(&self) -> &str;
    fn wire(&self) -> WireId;                                                       // formato que habla hacia arriba
    fn execute(&self, cx: &Cx, a: &Attempt, body: Bytes) -> BoxFuture<'_, Result<UpResponse, ExecError>>;
    fn execute_stream(&self, cx: &Cx, a: &Attempt, body: Bytes) -> BoxFuture<'_, Result<UpStream, ExecError>>;
                                                                                    // UpStream { head, frames: BoxStream<'static, Result<UpFrame, ExecError>> }  (UpFrame es propio: Bytes)
    fn refresh(&self, cx: &Cx, cred: &CredRef) -> BoxFuture<'_, Result<Refreshed, ExecError>>;   // OAuth con UN dueño por credencial (D01 P3; D03 U3)
    fn http_request(&self, cx: &Cx, a: &Attempt, req: RawHttp) -> BoxFuture<'_, Result<RawHttpResponse, ExecError>>; // llamada genérica a upstream (D01 F9)
    fn health(&self) -> Health;                                                     // para /healthz por componente (D01 F14)
    fn close(&self) -> BoxFuture<'_, ()>;                                           // cierre ordenado y cancelación de lo en vuelo
}   // `CountTokens` (CC:99) queda fuera de v1 (D01 X1): respuesta 501 por defecto
pub trait Planner: Send + Sync { fn start(&self, cx: &RouteCx) -> Result<Box<dyn Plan>, PlanError>; }   // sin IR: sirve a Legacy y a rutas sin cuerpo canónico
pub trait Plan: Send { fn next(&mut self, last: Option<&Outcome>) -> Next; }
pub enum Next { Attempt(Attempt), Wait(Duration, Attempt), GiveUp { status: u16, retry_after: Option<Duration>, reason: GiveUpReason } }
pub enum Outcome { Ok { ttft: Duration, usage: Usage },
                   Failed { class: FailClass, status: Option<u16>, retry_after: Option<Duration>, committed: bool }, Canceled }
```

El **bucle de intentos vive en `tw-core`** (lección de `TF:59-62`: el host no vuelve a preguntar) y llama a `Plan::next` con el resultado del intento anterior. Reglas del bucle, que cumple D01 (`D01:277-285`):

- `Next::Wait(d, a)` expresa "espera `d` antes del siguiente intento" (cooldown corto) y `Next::GiveUp{status, retry_after}` "abandona y devuelve `429`/`503` con el menor `Retry-After` restante": es lo que omp necesita para activar su cadena de modelos (`D01:285`, `UL:66`: 92 de 141 fallos de advisor traen `retry-after-ms`). El presupuesto de cada clase lo **impone el bucle** (el `Plan` no puede saltárselo); los valores están en P6.
- **Pin duro (clase N):** un nombre de modelo fijo solo admite intentos con **ese mismo modelo** rotando credenciales; agotado, `GiveUp`, **nunca un `200` de otro modelo**. El bucle lo verifica (compara el modelo del `Attempt` con el pedido) y la prueba K4 lo cubre.
- `FailClass`: `Transport | Timeout | Auth | Quota | ModelGone | Upstream5xx | BadRequest | Protocol | EmptyStream | ExtensionDied | Canceled`. La clasificación mira **status y cuerpo**: CPA devuelve el `not_found` "modelo retirado" como `502` (`LU:201`, 980 veces), de modo que `ModelGone` en rutas `Legacy` se decide por el texto/código del cuerpo y no solo por el status. La correspondencia con 429/502/503 y `Retry-After` hacia el cliente la define D02/D06 (`LU:315`).

### §5 P6. Streaming (Q2)

| Regla | Decisión |
|---|---|
| Forma | cadena **pull**: `UpStream → (SseTap/FrameDecoder) → etapas → EventEncoder → cuerpo`. No se añade una tarea propia por petición para el stream (hyper ya ejecuta una tarea por conexión y la cadena se sondea dentro de ella): si el cliente es lento, hyper deja de leer y el TCP del upstream se frena; si se va, el *drop* cierra el upstream (M4: 7 ms en un tubo mínimo). Excepciones: el WebSocket (dos sentidos ⇒ una tarea por socket con `select`) y las extensiones (un flujo = una conexión, P7). Los pánicos dentro de la cadena los captura el adaptador `CatchBody` (P10), porque ocurren en el `poll` del cuerpo, que `CatchPanicLayer` no cubre |
| Punto de compromiso | el primer evento **significativo** (`Codec::is_significant`: texto, razonamiento, llamada a herramienta o `Stop` con contenido; **no** `Ping`/`Start`). Hasta entonces se retienen cabecera y bytes (≤ 1 MiB) y un fallo reintenta con el siguiente intento sin haber enviado nada: error de stream, `Event::Error` como primer evento, **stream vacío** (EOF sin evento significativo; caso `LU:202`, 419 veces) ⇒ `Failed{committed:false}`. Después: error terminal en el formato del cliente (`Codec::error_frame`), se marca la credencial, **sin reintento** (evita duplicar texto). Con keepalive > 0 el `200` sale antes del compromiso, y si se agotan los intentos el error va dentro del stream |
| Presupuesto por clase | ver la tabla siguiente (de `D01:277-285`; un solo dueño del reintento por tramo) |
| Plazos fijos *(propuestos; sin dato medido: se calibran con las capturas de RB0' y U2)* | conexión 10 s; el plazo de cada intento es **lo que quede del presupuesto de su clase** (el `Plan` puede acortarlo); silencio de un stream ya comprometido 60 s (`FE:174`) |
| Keepalive SSE | comentario `: keep-alive` cada N s solo si N > 0; por defecto 0, paridad con hoy (`LU:316`) |
| Límites *(provisionales: sin dato)* | cuerpo de petición 32 MiB; evento SSE ≤ 1 MiB; `413` explícito con el límite. El 413 de hoy no tiene causa registrada (`LU:217`): el `record` de RB0' mide los tamaños reales y los límites se fijan con el p99.9 de 7 días ×2 |
| WebSocket | **`Legacy`:** tras el `101`, `copy_bidirectional` sobre los streams *upgraded*, sin parsear tramas (`D03:333`). **Nativo (RB2+):** el encuadre WS entrega a los códecs `FrameRef` de texto; un socket = una tarea secuencial por `response.create`; el destino (nativo o `Legacy`) se fija **por socket** con el primer `response.create` (§9.4); el protocolo exacto lo fija S0 (U4/U5). Un fallo nativo antes del primer byte puede caer a `Legacy` si `legacy_fallback_before_first_byte` está activo (`D03:343`); para ello se retiene la primera trama del cliente |
| Apagado y recarga | `with_graceful_shutdown` + drenaje de streams hasta 30 s; la config nueva (`ArcSwap`) solo afecta a peticiones nuevas y no corta streams (D01 F7); los componentes en proceso aparte reciben `Shutdown` y se drenan (P10); flush de estado en el apagado (lección `TF:69`) |
| Aislamiento | por capas, ver P10 (un `catch_unwind` solo no basta) |
| Observabilidad | un evento de uso por petición al terminar (campos de `LU:321`: TTFT, tokens, ejecutor, credencial, estado, cancelación); `tracing` con id de petición |

| Clase (`D01:277-285`) | Quién reintenta | Intentos | Plazo previo al compromiso | Al agotarse |
|---|---|---|---|---|
| **N** nombre fijo (pin duro) | tierwarden, rotando credenciales **del mismo modelo** | ≤ 3 | espera total ≤ 30 s (cuentan las `Wait`) | `429`/`503` con el menor `Retry-After` real; **nunca un 200 de otro modelo** |
| **A** `tierwarden/auto*` | planificador, bucle propio | ≤ 20 (los candidatos en banco no cuentan) | ≤ 45 s para **todo el bucle** (`FE:173`) y silencio de 60 s por intento de stream (`FE:174`), solo antes del primer byte | `503` + `Retry-After` |
| **L** `Legacy` | CPA; tierwarden solo la conexión | **0 de respuestas** (CPA aplica los suyos, 3); conexión rechazada o cerrada **antes de enviar la petición**: reintento cada 250 ms *(propuesto)* | ≤ 5 s *(propuesto; se calibra con los reinicios grabados en F0)* | lo que devuelva CPA, íntegro; si la conexión no vuelve, respuesta de límite de D01 (`429`/`503` con `Retry-After`, U7 de D01); la otra excepción es `legacy_fallback_before_first_byte` en sentido nativo → `Legacy` |

Por qué 3 y 20: en clase N solo hay credenciales del mismo modelo que rotar y omp ya reintenta 3 veces (3 × 3 no debe multiplicarse); en clase A hay muchos candidatos baratos y los del banco no cuentan (`FE:172`). El "120 s / 3 intentos" de `TF:107` es la configuración del plugin anterior, no de D01, y se abandona; tampoco se usa "45 s por intento" (eran 45 s del bucle completo). Abierto para D06: tope global por cliente (omp 3 × clase A 20, `D01:285`).

### §5 P7. Frontera con extensiones en otro proceso (Q4; D05 decide qué cruza y cómo se controla el flujo; el modelo de extensión —descubrimiento, manifiesto, instalación, WASM— lo decide D04)

- **Ejecutor externo:** cruzan **tramas del cable del proveedor** (bytes, `UpFrame`) más mensajes de control (`Attempt`, `Refresh`, `HttpRequest`, `Cancel`, `Health`). Los detalles de cada proveedor (cloaking, firmas) quedan en el proceso extensión y la IR no se congela como ABI.
- **Etapa externa de redacción (G5):** **no** usa la IR: `RedactReq{formato, cuerpo: bytes}` → `Patch(Vec<Span>) | Block(motivo)` (§9.3), igual en mismo formato y entre formatos. **Etapa externa semántica** (futura, D04): cruza la IR en postcard, con `ir_major` en el `Hello`. Es por petición, no por chunk; las etapas de chunk (`intercept_stream_chunk` de CPA, `CC:150`) son opcionales.
- **Transporte y control de flujo: una conexión (socket Unix) por flujo**, no un canal multiplexado por id. Es el modelo que `tierbridge-ipc` ya tiene ("una petición a la vez por conexión; el *shim* abre tantas como necesita", `IPC:10-11`) y evita el defecto de multiplexar sin control de flujo: la **contrapresión pull de P6 llega hasta el proceso extensión** (si el host no lee, el `write` de la extensión se bloquea y no acumula: el kernel es la ventana), un flujo lento **no bloquea** a los demás (no hay cola compartida) y **cancelar es cerrar el socket**. Tope por trama: **1 MiB** en tramas de stream (= el evento SSE máximo, P6) y 16 MiB en tramas de control (`MAX_FRAME`, `IPC:40`); no hace falta tope por flujo porque el host no guarda búfer de flujo. Se añaden a los enums, al final (`IPC:16-21`), los tipos `Chunk`/`End`/`Cancel` para esas conexiones. Se mantiene un **pool de conexiones precalentadas** por componente.
- **Medido (M5, `SPK/D05-spike3-ipc-flows.rs`):** *host* y extensión son procesos distintos; 8 y 200 flujos con un chunk de 273 B cada 20 ms (10,000 chunks/s con 200 flujos, 28× el supuesto de B6); un consumidor parado y un flujo cancelado en cada caso. Latencia emisor→receptor p50 ≈ 260 µs, p99 5-7 ms (incluye la coalescencia del temporizador de 200 tareas a la vez), máx 16-26 ms; **el consumidor parado no afecta a los demás flujos** y la extensión no crece (RSS 2.5 → 3.2 MiB con 200 flujos); **cancelación cruzando el proceso: 37-83 µs** hasta que la extensión ve el EOF; alta de una conexión en reposo p50 74 µs / p99 250 µs (en ráfaga de 200 simultáneas p50 13 ms: de ahí el pool). Es un banco local, un solo chunk de tamaño fijo y sin `reqwest` en medio: orden de magnitud, no un presupuesto (la medida vinculante es K3/K10 sobre el pipeline real).
- **Multiplexar por id sobre una sola conexión** queda **descartado salvo evidencia contraria**: exigiría créditos por flujo, prioridad de `Cancel` y topes por flujo para igualar lo que el kernel ya da; con 200 flujos son ≈ 200 descriptores, muy por debajo de los límites. Si M5/K10 mostraran que el número de conexiones importa, se reabre con esas tres exigencias (CR10).

### §5 P8. Reutilización

| Qué | Cómo |
|---|---|
| `tierbridge-ipc` | base de `tw-ipc` (postcard, apretón de manos con versión mayor, bytes dorados, una conexión por flujo) |
| Motor `tierwarden` (`engine.rs`, `selector.rs`, `accounting.rs`) | cuerpo del planificador de D06; sus `Mutex` hay que auditarlos antes de llamarlo desde async (U7) |
| `crates/catalog` | capacidades por modelo (niveles de razonamiento, contexto) para el clamp (D08) |
| `crates/cpa-plugin` (FFI, wire, goldens) | congelado; sus goldens son un modelo para el formato del corpus (V1); válido solo si D03 mantiene CPA delante o detrás |
| CPA (MIT) | referencia y fuente de casos; no se importa código Go (`internal/` no es importable); atribución según D10 |

### §5 P10. Aislamiento y ciclo de vida (C4, D01 F14)

`catch_unwind` **no** es el aislamiento: no cubre cuelgues, *deadlocks*, tareas async bloqueadas, desbordamiento de pila, falta de memoria ni el aborto por doble pánico. La defensa es por capas, y lo que de verdad aísla es el **proceso**:

| Capa | Qué cubre | Cómo |
|---|---|---|
| 1. Código puro en proceso (códecs, clasificadores, clamp, `JsonPatch`, planificador) | pánicos de lógica | sin E/S ni bloqueos (V3) y fuzz (K6); límites de profundidad JSON y de cuerpo para la pila; `CatchPanicLayer` (`tower-http`) para pánicos **antes** de enviar la cabecera (⇒ `500`) y un adaptador **`CatchBody`** (`catch_unwind` sobre cada `poll_next`) para pánicos **a mitad de stream**: emite el error terminal del formato (`error_frame`) y cierra solo ese stream. Contador y *circuit breaker* por par (si un par entra en pánico repetidamente, esa ruta cae a `Legacy`) |
| 2. Componentes frágiles en **proceso propio** | cuelgues, fugas, aborto, OOM, fallo de un SDK de proveedor | ver emplazamiento por defecto abajo; el canal es `tw-ipc` (postcard, P7) |
| 3. Proceso principal | bloqueo o muerte del propio núcleo | vigilante de latencia del *scheduler* de tokio (un latido cada 100 ms; retraso > 500 ms alerta, > 5 s aborta); el LaunchAgent lo reinicia (D03 F0.5). **Se pierden los streams en vuelo**: es el riesgo residual que justifica sacar lo frágil a procesos (hoy 9 reinicios en 7 días, `LU:218`) |

**Emplazamiento por defecto en v1** (D04 decide el empaquetado; D05 decide *qué corre dónde*):

| Componente | Por defecto | Motivo |
|---|---|---|
| Códecs, clamp, planificador, ejecutor compat por datos | en proceso | puros o sin estado propio; es el camino caliente |
| Ejecutores Claude, Codex, Antigravity (y Devin si D01 lo hace nativo) | **proceso propio** cada uno (`tw-exec-<id>`) | los de más cambio y más frágiles (cloaking, firma, refresco OAuth: `CC:87`, `CC:91`); el estado de cada proveedor (caché de firmas, `.codex-refresh`) vive con su dueño. RB1 abre con Codex como piloto |
| Etapa de redacción F5 | **proceso propio** (el mismo código también enlazable en proceso para pruebas) | es la etapa de seguridad y la que más importa que no caiga abierta |
| Etapas opcionales de chunk | en proceso si son puras, si no proceso propio | cada salto cuesta ≈ 21 µs p50 y ≈ 100 µs p99 (M3) |

**Supervisión por componente (`tw-core::supervisor`):** estados `Arrancando → Listo → Degradado → Fallido → Parando`; apretón de manos `Hello` (versión de protocolo, `ir_major`, `WireId`) con plazo de 5 s; **latido** cada 2 s y 3 perdidos = muerto (se mata y se reinicia); reinicio con espera exponencial 1 s → 30 s y, tras 5 caídas en 5 minutos, `Fallido` (circuito abierto); parada ordenada con `Shutdown`, `SIGTERM` a los 10 s y `SIGKILL` a los 15 s; salud por componente en `/healthz` (D01 S6). *(Plazos y contadores propuestos; sin dato de campo.)*

**Si muere o se cuelga un proceso extensión:**

- *Ejecutor, antes del compromiso:* el intento es `Failed{class: ExtensionDied, committed:false}`: el bucle sigue con el siguiente candidato (el componente sale de los candidatos mientras esté `Degradado`/`Fallido`).
- *Ejecutor, después del compromiso:* error terminal en el formato del cliente, sin reintento (HTTP/SSE); cierre `1011` en WS.
- **Etapa de redacción: fail-closed.** Si el proceso cae, expira (plazo por llamada 2 s *(propuesto)*) o devuelve error, la petición **no sale**: `503` con `Retry-After`, contador `tw_filter_failclosed_total`. CPA hoy falla **abierto**: un plugin que entra en pánico se omite de la cadena (`PC:66`). Regla general: una etapa cuyo fin es seguridad (redacción) es *fail-closed* por defecto y no se puede degradar por configuración; las demás declaran su modo en el manifiesto (D04).
- Los cuelgues se detectan por latido y por plazos de llamada, no por `catch_unwind`.

### §5 P11. Grabación y diagnóstico (alineada con D01 F12)

Son dos cosas distintas:

1. **Modo `record` (D01 F12, D03 F0.1):** copia **cable crudo** (tramas SSE y WS tal como pasan, sin pasar por la IR) en los dos bordes (lado cliente y lado upstream), en una carpeta local con permisos 0600 fuera de git, sin `Authorization`/`x-api-key` (se sustituyen por un marcador). En WS el tap recibe una copia de los bytes y los decodifica **aparte** con el decodificador pasivo de §9.5 (máscara, fragmentos, `permessage-deflate`), sustituye credenciales también dentro de las tramas y nunca frena la copia viva. Es lo que alimenta el corpus byte-exacto de V1 y las puertas K0/K1. Contiene prompts y PII: **nunca se publica**; la retención (propuesta: 7 días, anillo por tamaño) y qué se guarda de las respuestas son asunto de D09; D05 solo fija el punto de captura.
2. **Grabadora de fallos:** anillo en memoria de las últimas 200 peticiones fallidas con **solo metadatos** (clase de fallo, cadena de intentos, tiempos, número y tamaño de tramas, tipo del primer evento, cuerpo de error truncado a 512 B y redactado). No guarda contenido de respuestas. Para una captura completa de un fallo hay que tener `record` activo.

## §6 Criterios, entrega y puertas

| Id | Criterio | Umbral |
|---|---|---|
| C1 | Fidelidad: **respuesta y stream** con el mismo formato = bytes sin alterar; **petición** del mismo formato = parche tipado que conserva los campos desconocidos; entre formatos, lo no mapeado va a `ext` y se cuenta; nunca se pierde un campo en silencio | SSE byte-idéntico en el corpus (K9 inyecta campos desconocidos); toda pérdida cuenta en una métrica y puede configurarse como error |
| C2 | Cancelación y contrapresión: si el cliente se va, el upstream se cierra; sin búferes sin cota | ≤ 50 ms *(propuesto)*, medido en el pipeline real y con extensión (K3/K10); M4 da 7 ms en un tubo mínimo |
| C3 | Seguro para el fallback: nunca se reintenta tras haber enviado un byte útil al cliente; sí antes | prueba con upstream falso, caso "stream vacío" de `LU:202` |
| C4 | Aislamiento de fallos: un pánico, cuelgue o caída de un códec, ejecutor o filtro tumba como mucho los streams de ese componente, no el gateway; el filtro de redacción es *fail-closed* | K5 (pánico antes y a mitad de stream) y K11 (extensión muerta/colgada): 0 caídas colaterales, 0 peticiones sin redactar |
| C5 | Contratos tipados: lo que cruza procesos es serde+postcard, con bytes dorados | prueba de bytes dorados por tipo (como `IPC` ya hace) |
| C6 | Extensible: un formato nuevo = un módulo de códec + su corpus, sin tocar los demás | revisión de diff del primer formato añadido tras v1 |
| C7 | Verificable sin credenciales ni red | el corpus de conformidad corre en CI con upstreams falsos |
| C8 | Coste razonable y sin sobrecoste visible | sobrecoste de TTFT ≤ 5 ms p95 en bucle local *(propuesto, igual que D03 F0.4)*; RSS ≤ 100 MB con 200 streams *(propuesto)* |

### §6 P9. Orden de entrega y puertas (rebanadas verticales, alineadas con D03 y D01)

| Rebanada | Fase D03 / hito D01 | Contenido | Puertas |
|---|---|---|---|
| **RB0'** | F0 / M0 | `tw-http` + `LegacyExecutor` pasante: HTTP, SSE y **WS por `copy_bidirectional`**; clase L: 0 reintentos de respuestas y reintento acotado de conexión (P6); `legacy_fallback_before_first_byte` desactivado; tap de grabación con **decodificador WS pasivo** y sustitución de credenciales en cabeceras y tramas (P11, §9.5); supervisor mínimo del proceso | K0, K2 |
| **RB0** | F1-F3 / M1 | `tw-canon` + arnés de conformidad; `D01-T1` chat → compat (pasante con parche) y compat por datos (V2); clamp F4; etapa de redacción F5 **como proceso, fail-closed**; `tw-ipc` y supervisor de componentes (F14); planificador con `Next` y clases N/A | K1 (T1), K3, K4, K5, K6, K8, K9, K10, K11 |
| **RB1** | F4 / M2 | `D01-T2` chat → Codex (IR: chat ↔ cable de Codex; 34.8 M `[tok]`); `refresh` con dueño único; **primer ejecutor externo** (Codex en proceso propio), que valida el contrato de P7. El Codex-wire nativo (S3/S4) **no** va aquí: hacia Codex no tiene tráfico (§9.1) | K1, K7 (sin WS), K11 |
| **RB2** | F5 / M3 | S3/S4 **Codex-wire nativo** (servidor HTTP + WS, máquina de estados del socket, destino por socket, §9.4) y `D01-T4` Responses → Anthropic: IR con `PairOverride` probable; ejecutor de Claude (cloaking, firmas) en proceso propio. **Requiere S0 hecha.** Si S0 da el veredicto (c) o saltan R6/R10 de D01 (`D01:359`, `D01:363`), el par queda en `Legacy` o con atajo de par | K1 (≥ 15 casos de razonamiento firmado), K7 con WS |
| **RB3** | F6 / M4 | `D01-T3` chat → Antigravity; Devin solo si D01 lo hace nativo (D01 P5: cambio del rol advisor de omp, nativo con opt-in o retirada; cable Codeium); S7 `POST /v1/messages`; Should `D01-T5` Responses → compat, `D01-T6` chat → Claude, `D01-T7` Responses → Codex | K1; sin código nuevo fuera de `tw-codecs` y del ejecutor (C6) |

Mientras una rebanada no llega, su tráfico sigue por `Legacy` (D03): cada par que pasa su corpus sale de `Legacy` (V4). La reproducción WS **empieza en RB0'** (como pasante byte-fiel, la primera puerta de D01 M0) y la versión nativa se prueba después, tras S0.

| Puerta | Prueba | Umbral y base *(propuesto salvo indicación)* |
|---|---|---|
| K0 | `Legacy` frente a capturas de CPA: SSE, y WS con la secuencia **ordenada** de tramas en ambos sentidos (≥ 20 sesiones, incluida una cancelada y una con error upstream; D03 puerta F0.3) | SSE byte-idéntico con mismos status y cabeceras (salvo `Date`); secuencias de **mensajes** WS idénticas, comparadas tras el decodificador pasivo (§9.5); el upstream falso ve exactamente 1 intento por petición entregada (clase L, 0 reintentos de respuestas); con `:8317` cerrado, reconexión acotada (P6) y respuesta de límite, sin entregar nada dos veces; 0 credenciales en las capturas. Base: `D01:338`, D03 F0 |
| K1 | corpus de conformidad por par: texto, herramientas paralelas, razonamiento con firma, imagen, **error como primer evento**, `Incomplete`, error a mitad de stream, `200` con error en el cuerpo, solo-uso, stream vacío, campos desconocidos | 100 % de las ternas del par; ≥ 15 por par (cifra de partida; se sube si el par pierde campos) |
| K2 | pasante chat → chat y `Legacy`; upstream falso con tic de 50 ms | sobrecoste de TTFT ≤ 5 ms p95 (igual que D03 F0.4) |
| K3 | cierre del cliente a mitad de stream, **en el pipeline real y con un ejecutor externo** | upstream cerrado ≤ 50 ms (M4: 7 ms en el tubo mínimo; M5: 37-83 µs entre procesos) |
| K4 | punto de compromiso y presupuestos: stream vacío / error primero ⇒ siguiente intento sin bytes al cliente; error tras compromiso ⇒ error terminal sin reintento; clase N: ≤ 3 intentos, ≤ 30 s, `GiveUp` con el menor `Retry-After`, **0 respuestas de otro modelo** (prueba de propiedades); clase A: ≤ 20 intentos y ≤ 45 s; clase L: 0 reintentos | 0 duplicados en 1,000 ejecuciones; 0 violaciones |
| K5 | **pánicos en proceso** con 50 streams vivos: (a) antes de la cabecera ⇒ `500`; (b) **a mitad de stream ⇒ error terminal en el formato del cliente**; (c) en el planificador | solo muere esa petición; 0 caídas colaterales |
| K6 | `cargo-fuzz` sobre `decode_request` y `FrameDecoder` de cada códec, sembrado con el corpus | 5 min por códec en CI (prueba de humo; el número es arbitrario) y 1 h nocturna; 0 pánicos |
| K7 | 200 streams concurrentes (≈ 4× la suma de picos observados, 8 + 16 + 25 = 49: busca fugas, no afirma demanda), con WS incluido; recarga y apagado con streams vivos | RSS ≤ 100 MB (CPA: ~163 MB, `UL:82`); drenaje ≤ 30 s; 0 cortes por recarga |
| K8 | bytes dorados postcard de cada tipo de `tw-canon` y `tw-ipc` | exactos |
| K9 | **C1**: a cada petición del corpus se le inyectan campos desconocidos (anidados, números grandes, claves en otro orden, unicode); decodificación tolerante | con parche: la salida difiere solo en las rutas parcheadas (diff de JSON); sin parche: byte a byte; todo lo que CPA aceptaba decodifica; respuesta y stream byte-idénticos |
| K10 | flujos por IPC: consumidor parado + 199 flujos vivos; cancelación cruzando el proceso | los demás flujos sin degradar; memoria de la extensión acotada; cancelación ≤ 50 ms |
| K11 | fallos de procesos extensión (P10): `SIGKILL` y `SIGSTOP` (cuelgue) con 50 flujos; redacción caída o colgada | solo mueren los flujos de ese componente; reinicio supervisado y salud visible; **ninguna petición sin redactar llega al upstream falso** |

## §7 Condiciones de revisión y abiertos

Correspondencia con el cuerpo: R1 = CR1, R2 = CR2, R3 = CR3, R4 = CR5, R5 = CR6, R6 = CR11.

| Id | Si ocurre… | Entonces |
|---|---|---|
| CR1 | Más de 1 de los 4 pares Must (`D01-T1…T4`, `D01:252`) o más de 2 de los 7 (con Should) necesitan `PairOverride` | la IR no aporta lo prometido: reconsiderar T1 (pares) para esos formatos |
| CR2 | K2 > 5 ms p95 de TTFT o K7 > 100 MB; o axum estorba | revisar la configuración de tokio/búferes y el medidor antes de cambiar de pila; si persiste, quitar axum (S4: solo hyper+tower) |
| CR3 | Un upstream rechaza a `reqwest+rustls` donde CPA funciona (U3) | cambiar la implementación de `UpstreamClient` por un cliente con huella configurable (candidato a verificar: un fork de reqwest con BoringSSL, p. ej. `wreq`) |
| CR4 | U1: los tests de CPA no son extraíbles | el corpus se genera solo con capturas del CPA de prueba; el plan de RB1-RB2 crece (se re-estima con la primera captura de RB0') |
| CR5 | S0 o RB1 muestran que el WS exige estado de sesión que la IR no modela | se activa el `SessionStore` ya reservado en P3 (no reabre D05); si implica rediseñar `Turn`, se reabre D05 y ese par queda en `Legacy` o con atajo de par (opción T1); pasante no es posible entre formatos distintos |
| CR6 | D04 elige WASM u otro modelo en vez de procesos | los códecs ya son puros (V3): solo cambia el encuadre de la frontera (P7); la capa 2 de P10 se reconsidera |
| CR7 | D03 deja CPA como motor definitivo de OAuth durante > 6 meses | el peso de T5 sube; se prioriza el pasante y se retrasa la IR de RB3 |
| CR8 | D01 admite Gemini/realtime como cliente (regla X1) | se añade un códec; si cuesta más de un módulo, la IR falla C6 |
| CR9 | Un diff del pin de CPA (587 commits/30 d, `FC:45`) rompe > 5 casos del corpus | proceso de actualización del corpus por pin, con revisión manual |
| CR10 | K10/M5 muestran que el nº de conexiones por flujo pesa (p. ej. TTFT de extensión > 5 ms p95 con pool) | multiplexar por id **con** créditos por flujo, prioridad de `Cancel` y topes por flujo |
| CR11 | `CatchBody` resulta frágil o no cubre algún pánico a mitad de stream (K5b) | respaldo de Q2: tarea por petición con canal acotado |

### Qué queda abierto

1. Si S0 dará el veredicto (a), (b) o (c) para el par Responses → Anthropic (RB2).
2. Valores de plazos, límites y contadores de P6 y P10: son iniciales y se calibran con las capturas de RB0' y con U2.
3. Las cifras M1-M5 son de una sola máquina y un solo chunk de 273 B; descartan riesgos de orden de magnitud, **no** son confirmación de la propuesta ni presupuestos (M4 mide un tubo `reqwest`→axum con una muestra y solo SSE: no incluye códec, búfer previo al compromiso ni WS; la medida vinculante son K2/K3/K7/K10).
4. Qué cuenta `[tok]` y la conciliación 185 vs 365 (U11, U12): las resuelve S0.

## §8 Detalle por opción

Correspondencia con la tabla del cuerpo: A = S2+T1, B = S1+T2, C = S1+T1, D = S1+T4 (propuesta), E = S1+T3, F = T5. S3 (actix) y S4 (hyper sin axum) son variantes de pila descartadas dentro de S1.

### §8.1 Beneficios por opción

#### Traducción (Q3)

| Opción | Beneficios concretos |
|---|---|
| **T1 Pares directos** (réplica del modelo de CPA) | Fidelidad máxima por par (cada par ve ambos formatos); el par pesado Responses → Claude se ajusta a mano; mapa 1:1 con el código de CPA, lo que facilita portar y comparar. Con los 4 pares Must de v1 (7 con Should, `D01:252-253`) son 4 traducciones direccionales (petición, respuesta y stream cada una), no las 20 de una matriz de 5 formatos. |
| **T2 Chat como pivote** (estilo freellmapi, `FE:288` inferido) | La más barata: 2 funciones por formato; ya hay precedente funcionando; todo proveedor compat entra gratis. |
| **T3 Hub con IR completa, siempre decodificar→IR→codificar** | Un solo sitio para razonamiento/clamp, redacción, métricas de uso y reporte de pérdidas; añadir formato nº N cuesta 1 códec en vez de N−1 pares (con 6 formatos: 12 mitades frente a 30 pares); las etapas se escriben una vez, no por par; IR tipada y serializable = base de extensiones tipadas. Coste medido ≈ 0.4 µs por chunk (M2). |
| **T4 Híbrido (propuesto):** T3 + *passthrough* de mismo formato + bolsa `ext` de campos sin equivalente + `PairOverride` solo donde la IR pierda | Todo lo de T3, más C1: mismo formato = bytes intactos (no depende de que la IR sea completa); lo no mapeado viaja en `ext` y se cuenta; el par pesado puede tener un camino a medida sin romper el resto; el passthrough puro es también el modelo del backend `Legacy` de D03 (borrador). |
| **T5 Delegar la traducción a CPA** (el borrador de D03 lo llama `Legacy`) | Cero código de traducción en v1; reutiliza 51k líneas ya probadas contra los upstreams; los pares observados funcionan hoy. |

#### Pila (Q1)

| Opción | Beneficios concretos |
|---|---|
| **S1 tokio + hyper 1 (bucle de aceptación propio) + axum 0.8 + reqwest 0.13 + tokio-tungstenite 0.28** | Cancelación por *drop* (M4: 7 ms); WS cliente y servidor en la misma pila; pánicos aislados por tarea; todas las versiones ya están en el registro local; se alinea con el borrador de D03 (tokio+hyper+tower); axum es una capa fina sobre hyper/tower y deja el `Service` de bajo nivel disponible para el modo byte-fiel. |
| **S2 hilos + ureq** (continuar `LTB/crates/tierwarden`) | Cero async; ya funciona; stack traces simples; suficiente para ≤ 25 en vuelo (`UL:82`). |
| **S3 actix-web** | Maduro y rápido; actores y runtime por núcleo. |
| **S4 solo hyper + tower (sin axum)** | Una dependencia menos; control total del `Service`; sin extractores que interfieran con el reenvío byte-fiel. |

### §8.2 Riesgos por opción

#### Traducción (Q3)

| Opción | Riesgos concretos |
|---|---|
| **T1 Pares directos** | Crece N·(N−1): añadir Gemini como formato de cliente son 4 pares nuevos de ≈1.5k-6k líneas cada uno en CPA (`CC:73-77`). La lógica transversal (clamp de razonamiento 164+725 casos, `LU:141`; redacción) se duplica en cada par o se vuelve un segundo sistema. La frontera de ejecutor (bytes + control tipado) sería igual que en T4: lo que T1 no tiene es un tipo semántico para etapas externas futuras (ninguna en v1). Con el ritmo de CPA (587 commits/30 d, `FC:45`) seguir 14,831 líneas a mano (7 pares) es un coste continuo. |
| **T2 Chat como pivote** | Pierde lo que Chat no tiene: ítems de razonamiento con firma, `cache_control`, bloques de Responses (`reasoning`, `function_call_output`), eventos de estado. Justo el camino pesado (Responses → Claude, 72.9 M tokens, `LU:161`) depende de eso. Sin reporte de pérdidas, fallos silenciosos. |
| **T3 IR completa, siempre pasando por ella** | Si la IR es incompleta, se pierden campos aunque cliente y upstream hablen lo mismo (viola C1). Mayor riesgo de diseño inicial: hay que acertar la forma de `Part`/`Event` antes de tener el corpus. La IR queda congelada por postcard si cruza procesos (M1: sin `Value`, sin `flatten`, sin `skip_serializing_if`): cada cambio es una migración. |
| **T4 Híbrido** | Dos caminos (pasante y IR) = dos conjuntos de pruebas; el pasante necesita un análisis ligero (modelo, primer evento significativo, `usage`) que no puede romper los bytes; `PairOverride` mal usado se convierte en T1 por la puerta de atrás (CR1). `ext` puede convertirse en cajón de sastre sin disciplina. **En v1 la IR no ahorra código frente a T1:** 4 pares Must (7 con Should) frente a 6 formatos con dos mitades (12); su valor es transversal (clamp, redacción, métricas, tipos para extensiones) y de crecimiento, no de líneas. |
| **T5 Delegar a CPA** | El producto "reescrito en Rust" no traduce nada: el motor sigue siendo Go y su ritmo de cambio (587 commits/30 d) manda; plugin/ABI y `internal/` de Go no son importables desde fuera, así que solo se puede usar por HTTP (regla del lenguaje, no de specs); doble salto de red y de reintento (D03 borrador pide un solo dueño del reintento); no ofrece nada de lo que pide el usuario (aislamiento, contratos tipados). Válido como **puente temporal**, no como arquitectura. |

#### Pila (Q1)

| Opción | Riesgos concretos |
|---|---|
| **S1** | Dependencias grandes: compilación en frío 67 s para tokio+axum+reqwest (M4), 6.3 MB; reqwest 0.13 es una semver joven y hay que aislarlo tras un `trait UpstreamClient`. La huella TLS de rustls difiere de la de Go: si CPA suplanta huella (U3) y el upstream la exige, 403 en Claude/Codex (los dos pesos fuertes, 72.9 M y 34.8 M tokens, `LU:304-305`). Requiere disciplina para no mantener `Mutex` a través de `await` (U7). |
| **S2** | Sin cancelación por drop: un hilo bloqueado en `read` no se interrumpe cuando el cliente se va, hay que cerrar sockets a mano. Timeouts de primer byte y de silencio (`FE:228`) son manuales. 200 streams = 200 hilos (cada uno reserva ≈ 2 MiB de pila virtual por defecto en Rust: **dato del lenguaje**, no medido aquí). El WS bidireccional de Codex (365 sesiones, `LU:161`) obliga a dos hilos por socket. |
| **S3** | Runtime propio de actix con futuros `!Send`: choca con `tokio-tungstenite`/`reqwest` en un mismo proceso y con el resto del ecosistema tokio que sí está en el registro local. No aporta nada medible con ≤ 8 en vuelo. |
| **S4** | Hay que escribir a mano enrutado, extractores y la actualización a WS (axum ya la trae). Más código propio por el mismo resultado. |

#### Riesgos transversales (cualquier opción)

| Riesgo | Coste |
|---|---|
| Corpus de conformidad (U1) no extraíble de los tests de Go | Sin oráculo propio: habría que generar casos contra un CPA de prueba en puerto aparte (como `TF:39`); semanas, no días |
| El camino WS de Responses (U4/U5) es mayor de lo estimado (≈5.0k líneas en CPA, `CC:18`, más `internal/signature`/`internal/cache`, `CC:39`) | es la mayor parte de los `[tok]`; retrasa RB2, no RB0' (pasante) ni RB1; S0 lo mide antes |
| Streaming a mitad de respuesta: si el upstream cae tras emitir texto no hay forma limpia de continuar | se corta con un error en el formato del cliente y se marca la credencial; el cliente decide reintentar |
| Deriva de formatos upstream (Responses/Anthropic cambian) | los goldens fallan tarde; mitigar con un job que reejecuta el corpus ante cada cambio de pin de CPA |

### §8.3 Alternativas nuevas

**V1. Corpus primero (el corpus es el producto).** Antes de escribir un códec, se construye `conformance/` con ternas `(petición del cliente, petición upstream
esperada, stream upstream, stream cliente esperado)` por par, de dos fuentes: (a) los tests de CPA en el pin `47f18e4d` (si U1 resulta extraíble) y (b) capturas
de un CPA de prueba en puerto distinto de 8317 contra upstreams falsos (método ya usado en `TF:39`, `TF:115`; **nunca** se envía tráfico al CPA vivo). El corpus
corre igual contra cualquier implementación (Go, Rust, IPC): convierte la traducción en un problema de pruebas y no de fe. Aprovecha que `LU:161` ya
nombra los pares que importan.

**V2. Perfiles declarativos para la familia OpenAI-compat.** Un único `CompatCodec` dirigido por datos (TOML: `base_url`, `prefix`, campos que el host descarta,
mapa de cabeceras, nombre del campo de uso, `keyless`) cubre los 10 proveedores configurados (7 alcanzados, `LU:303`) y las 36 configuraciones inline de
freellmapi (`FE:239`) sin código por proveedor. El código Rust solo existe para los formatos distintos (Responses, Messages, Gemini/cloudcode, Codeium).

**V3. Códecs sin E/S y listos para WASM/fuzz.** Un códec es una máquina de estados pura (`push(bytes) → eventos`, `push(evento) → tramas`) sin sockets ni reloj. Eso permite fuzzear (K6) sin red, ejecutar el mismo código en una extensión WASM si D04 lo elige y repetir un incidente desde una cinta.

**V4. Puente temporal T5 con salida por par.** Usar T5 solo para los pares aún no nativos mientras se construye el núcleo (alineado con D03, borrador),
con una regla explícita: cada par que pasa su corpus sale de `Legacy`.

### §8.4 Veredicto detallado y alternativas de Q2/Q4

**Q3, opciones frente a criterios** (✔ cumple, ~ parcial, ✘ no cumple; la razón de cada celda está en §8.1 y §8.2):

| Opción | C1 fidelidad | C5 contratos tipados entre procesos | C6 formato nuevo sin tocar el resto | C8 coste | Veredicto |
|---|---|---|---|---|---|
| T1 pares directos | ✔ por par | ✘ no hay tipo común que cruce un proceso | ✘ N·(N−1) pares | ✔ (mapa 1:1 con CPA) | no es la base; vale **por par** vía `PairOverride` |
| T2 Chat como pivote | ✘ pierde razonamiento firmado y ítems de Responses | ~ | ~ 2 funciones por formato | ✔✔ | descartada: el par pesado (D01-T4) no cabe |
| T3 IR siempre | ~ depende de que la IR sea completa | ✔ | ✔ | ~ | insuficiente sola: si la IR falla, falla C1 |
| **T4 híbrido** | ✔ pasante + parche tipado + `ext` | ✔ | ✔ | ~ dos caminos, dos juegos de pruebas | **propuesta** |
| T5 delegar a CPA | ✔ (bytes de CPA) | ✘ | ✘ | ✔✔ | **puente** (`Legacy`), no arquitectura |

**Por qué T4 y no T1+T2 en v1.** En v1 la IR **no ahorra código**: 4 pares Must (7 con Should) frente a 6 formatos con dos mitades (12). Se elige por tres razones que no son de líneas: (i) la lógica transversal obligatoria de D01 (clamp de razonamiento F4, 164 recortes + 725 validaciones fallidas, `LU:141`; redacción F5, 4,746 peticiones, `LU:318`; métricas de uso) con T1 se repite en cada par; (ii) *(corregido en la revisión 1, §9.6)* los contratos tipados entre procesos **no** distinguen T4 de T1: el ejecutor externo y la redacción cruzan bytes con control tipado en ambas; T4 añade un formato nuevo = un códec (C6); (iii) T2 no puede llevar el par pesado. Si en la práctica la IR falla en el par pesado, la condición CR1 y `D01:359` (R6) ya prevén el retroceso: ese par pasa a `Legacy` o a T1 (pasante no es posible entre formatos distintos).

**Q1, pila:** S1 gana a S2 (hilos+`ureq`) por cancelación por *drop* (S2 no interrumpe un `read` bloqueado) y por WS bidireccional sin dos hilos por socket; a S3 (actix) por no mezclarse con `tokio-tungstenite`/`reqwest`; y a S4 (solo hyper+tower) por poco: **cierro la duda de axum así**: el *front* es hyper+tower (bucle de aceptación propio, router por prefijo de ruta, la ruta `Legacy` es un manejador hyper puro **fuera** de axum), y las rutas nativas son un `axum::Router` montado como `Service` bajo ese front, solo para extractores, SSE y subida a WS. Es reversible a S4 sin tocar otros crates (CR2). El bucle propio no lo exige solo el sniff HTTP/RESP (U8, que es de D02/D03 y llega en F6): también hace falta para el *upgrade* WS byte-fiel de `Legacy`.

**Q2 y Q4, alternativas descartadas:**

| Pregunta | Elegida | Alternativas descartadas y por qué |
|---|---|---|
| Q2 forma del stream | cadena **pull**: sin cola, la contrapresión del cliente llega al TCP del upstream y el *drop* cancela | (b) tarea por petición + canal acotado (*push*): aislamiento de pánico "gratis" (el `JoinHandle` lo captura) pero añade una copia/cola por stream y obliga a cancelar dos extremos; **queda de respaldo** (CR de pánicos; R6 del cuerpo) si el adaptador `CatchBody` (P10) resulta frágil. (c) acumular la respuesta entera: TTFT y memoria inaceptables, y no es SSE |
| Q2 punto de compromiso | primer evento *significativo* (texto, razonamiento, herramienta, `Stop` con contenido) | primer byte: comprometería con `Ping`/`Start` y dejaría pasar al cliente los 419 "Stream ended before producing a non-ping SSE event" de `LU:202`; fin del stream: no es streaming |
| Q4 qué cruza a procesos | ejecutor externo = **bytes** del proveedor; redacción = bytes → `Patch`; etapa externa semántica (futura) = **IR** en postcard | (b) todo por IR: congela la IR como ABI de v1 y pierde las particularidades del proveedor (cloaking, firmas). (c) todo bytes: cada etapa externa tendría que parsear N formatos y no habría tipo que verificar |

## §9 Revisión 1: detalle y evidencia de las respuestas

### §9.1 Atribución del tráfico Codex-wire (elefante 1/9)

`LU:147-154`: el WS `GET /backend-api/codex/responses` va a **claude** (386 eventos, 68.8 M) y a omniroutefree/devin (sin tokens); el `POST` del mismo path va a omniroutefree (471, todos fallidos), **claude** (331, 4.1 M) y experientiallab/devin. El ejecutor **codex** solo recibe `POST /v1/chat/completions` (304 eventos, 0 fallos, 34.8 M). Por tanto: las 1,681 POST + 185 WS son T4 (y T5 fallido), los 34.8 M son T2, y T7 (Responses → Codex) tiene 0 eventos. Consecuencia: RB1 (F4) queda en T2 + ejecutor Codex aparte; el servidor Codex-wire nativo (HTTP+WS) se mueve a RB2 (F5), donde está su tráfico. D01 §A4 ya asigna F4 = T2 y F5 = S3+S4+T4: ahora coinciden.

### §9.2 Reintentos de `Legacy` y apilado con omp (elefante 2/10; pez 8/18)

- Contrato de D01 (anexo §A4, «Contrato de Legacy» y «Visibilidad y reinicios»): `Legacy` no reintenta respuestas de CPA; sí reintenta, acotado, errores de **conexión** hacia `:8317` (9 reinicios en 7 días, `LU:218`); agotado, respuesta de límite (`429` o `503` con `Retry-After`, la que confirme U7 de D01).
- Mecanismo D05 (P6, clase L): reintento solo si la conexión se rechaza o se cierra **antes de haber enviado la petición** (nada pudo llegar a CPA); cada 250 ms, ≤ 5 s *(propuestos; se calibran con los reinicios grabados en F0)*; agotado, respuesta de límite con `Retry-After: 5`. Para WS, igual en el *upgrade*. K0 lo prueba con `:8317` cerrado.
- Apilado (D01 §A5: peor caso 3 × 3 = 9 con pin, 3 × 20 con `auto*`): (1) un solo dueño del reintento por tramo (CPA en `Legacy`, tierwarden en nativo); (2) nunca tras el compromiso; (3) al agotar se devuelve el menor `Retry-After` real para que omp pase a su fallback en vez de reintentar el mismo modelo; (4) el tope global por cliente es de D06 (supuesto de D01).
- F0: todo va por `Legacy`, así que G1/G2 no actúan. Es el comportamiento de hoy (omp × CPA), sin reintentos añadidos: no es una regresión, es la definición de F0 en D01.

### §9.3 Redacción G5 (elefante 3/11)

- **`Legacy` no pasa por G5 de tierwarden.** D01 define `Legacy` como «sin tocar nada» (salvo la reasignación aprobada, que solo cambia `model`) y exige SSE/WS byte-fieles en F0; CPA aplica su propio filtro (4,746 redacciones, `LU:318`, que hoy falla abierto). Por eso D01 prohíbe activar una ruta nativa sin redacción equivalente: el hueco se cierra ruta a ruta al migrar. Cambiarlo es decisión de D01/D09.
- **Contrato de la etapa externa, igual en ambos caminos (sin IR):**

```rust
struct RedactReq { format: FormatId, body: Bytes }          // cuerpo tal como lo envió el cliente
enum RedactReply { Patch(Vec<Span>), Block { reason: String } }
struct Span { start: u32, end: u32, replacement: String }   // rango de bytes dentro de una cadena JSON
```

El núcleo comprueba que los `Span` están ordenados, no se solapan y caen dentro de un token de cadena JSON; aplica el parche, revalida el JSON y solo entonces sigue (al pasante con parche o a `decode_request` de la IR). Cualquier fallo, `Block`, caída del proceso o plazo *(propuesto: 200 ms)* ⇒ la petición no sale (falla cerrada, K11). La redacción mira solo hojas de texto JSON, así que no necesita conocer el formato ni congela la IR como contrato entre procesos.

### §9.4 WS: granularidad nativo/`Legacy` (elefante 4/12)

- **Por socket.** El núcleo retiene la primera trama del cliente (el primer `response.create`), decide el destino con su `model` y abre el upstream (CPA o ejecutor nativo). `Legacy` sirve cualquier modelo, así que un socket `Legacy` nunca mezcla.
- Un socket nativo cuyo `response.create` posterior pide un modelo que ese destino no sirve recibe un evento `error` en formato Responses (código propio, contado como métrica) y el socket sigue abierto; omp puede reintentar por otro socket.
- Por qué no por mensaje: exigiría un segundo upstream WS hacia CPA en el mismo socket y repartir el estado de sesión (`previous_response_id`, firmas) entre dos dueños; S0 dice si hace falta. Hoy no se sabe si omp mezcla modelos en un socket (365 sesiones, casi todas `claude-sonnet-5-5`, `LU:161`): S0 lo mide y R7 del cuerpo reabre si pasa.

### §9.5 Decodificador WS pasivo para G12 y K0 (elefante 5/13)

- `Legacy` copia bytes con `copy_bidirectional`; el tap recibe una **copia** por un canal acotado *(propuesto: 8 MiB por socket)*. Si se llena, la captura se marca `incompleta` y el decodificador de ese socket se detiene (no se puede retomar `permessage-deflate` a mitad): la copia viva nunca espera.
- El decodificador (≈300 líneas propias + `flate2` en modo *raw*; no `tokio-tungstenite`, que es un extremo activo) cubre: máscara de 4 bytes de cliente a servidor (RFC 6455 §5.3); fragmentos (`FIN`/continuación, con tramas de control intercaladas); `permessage-deflate` (RFC 7692) negociado en el `101`, mensajes con `RSV1`, añadir `00 00 ff ff` al final y **un estado de *inflate* por sentido** desde el principio del socket salvo `*_no_context_takeover`.
- Credenciales: en el *upgrade*, `Authorization`, `Cookie`, `x-api-key`, `chatgpt-account-id` y similares se sustituyen por un marcador; dentro de los mensajes, claves JSON que parecen credenciales (`api_key`, `token`, `authorization`, `secret`, sin distinguir mayúsculas) y valores con forma de clave (`sk-…`, JWT `eyJ…`) se sustituyen **antes de escribir**. K0 exige 0 coincidencias en las capturas.
- K0 compara **secuencias de mensajes** (opcode + carga ya inflada), no bytes de trama: fragmentación y compresión pueden variar entre ejecuciones sin cambiar el contenido.

### §9.6 «Por qué D» y costes (elefante 6/14; pez 1/11, 6/16)

| Opción | Referencia de CPA a igualar (líneas Go) | Coste v1 | Distingue por |
|---|---|---|---|
| A, C (pares) | T1-T4 ≈9.3k + firmas y caché ≈7.4k (3,951 + 3,405) + cloaking 4,565 ≈ **21k** (`CC:73-77`, `CC:39`, `CC:87`) | ≈21k; A suma dos hilos por WS | C1 |
| B (pivote Chat) | < 21k | el más bajo | no lleva T4 |
| D (IR híbrida) | los ≈12k de ejecutor, igual que C; en vez de 4 pares, IR + 4 formatos × 2 mitades + corpus | **> C** (cifra al cerrar el primer códec, RB0) | C6, lógica transversal una vez |
| E (IR siempre) | como D sin el camino pasante | ≈ D | — |
| L (delegar) | 0 | ≈0 | puente, no destino |

Aislamiento y contratos tipados (C4-C5) no distinguen D de C: el ejecutor externo cruza bytes + control tipado y la redacción cruza bytes → `Patch` en ambas. D se elige por beneficio futuro (C6 y no seguir 25 celdas al ritmo de 587 commits/30 días), no por ahorro en v1. Frente a E, la ventaja de D es solo C1.

### §9.7 Identificadores (elefante 7/15; pez 2/12, 3/13)

Fases = **F0-F6** y funciones = **G1-G14**, como fija D01 (anexo de D01 §A0, que pide a D05 citar `Gn`); la opción «delegar a CPA» pasa a **L**; las puertas de D05 pasan de G a **K** (renombradas en este anexo); «plan B» desaparece: se nombra «tarea + canal acotado por petición» (respaldo de Q2, CR11 / R6).

### §9.8 Erratas (elefante 8/16)

- 980 «modelo retirado»: es un `not_found` del upstream que CPA sirve como **502** (`LU:201`); §2.1 decía 404.
- Devin: D01 P5 (cambio del rol advisor de omp, nativo con opt-in o retirada) manda; RB3 y P10 solo lo tratan como nativo si D01 lo decide.
- «Pasante» solo existe entre formatos iguales; donde decía «pasante» como salida de T4 ahora dice `Legacy` o atajo de par (cuerpo, §4, CR5, §8.4).

### §9.9 Términos, supuestos, datos y pregunta (pez 4/14, 5/15, 7/17, 9/19, 10/20)

- Términos: el glosario del cuerpo define T1-T4, recorte, ejecutor, etapa, `ext`, Antigravity, compat, puerta de F0 y `Legacy`.
- Supuestos con fuente: contratos tipados y procesos aparte vienen de D01 G14 («el canal entre procesos propios es `serde`+`postcard`», anexo de D01 §A3) y de `README.md` (D04: «procesos aparte con contrato tipado»); D05 no da D04 por hecho: solo asume que ejecutores frágiles y redacción corren aparte (G14), y R5 reencuadra si D04 elige otra cosa.
- Streaming: «evento significativo» = delta de texto o razonamiento no vacío, inicio de llamada a herramienta, o fin con contenido; no lo son ping, inicio de respuesta, metadatos ni solo uso. Al retener 1 MiB sin evento significativo se compromete a la fuerza: se envía lo retenido y ya no se reintenta (preámbulos tan largos no se han visto; se mide en F0).
- Datos: cada cifra del blanco apunta a una pieza (419 vacíos → compromiso; 980 → clasificar por status y cuerpo, `FailClass::ModelGone` en P5; 164 + 725 → etapa G4; 4,746 → G5; 9 reinicios → reintento de conexión). 0.4 µs, 199 consumidores y «≈61k» quedan aquí (§2.2, §3) y no en el cuerpo.
- Pregunta: se declara como cuatro subdecisiones acopladas (Q1-Q4). La tabla del cuerpo compara Q1×Q3; Q2 y Q4 llevan sus alternativas frente a C2-C5 en el Cierre y aquí en §8.4. No se separan en decisiones aparte porque la cancelación (Q2) depende del runtime (Q1) y la frontera (Q4) de la IR (Q3).
