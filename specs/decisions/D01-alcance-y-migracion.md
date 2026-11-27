# D01 — Alcance de la v1 y migración desde CLIProxyAPI

Tipo: **producto** (confirma el usuario). Detalle y cifras: [anexo](evidence/D01-anexo.md) (`§An`); `LU:n` = línea n de `specs/discovery/live-usage.md`.

## Contexto y glosario

- **tierwarden**: gateway (pasarela) de LLM nuevo en Rust que une el motor de **CLIProxyAPI (CPA)**, gateway actual en Go (8.1.7, `:8317`: traduce protocolos, rota credenciales, hace logins OAuth), y el de **freellmapi**, proyecto abierto sin usar (ranking, cuotas por modelo, presupuesto, fallback). **llm-tierbridge**: repo Rust previo del usuario (catálogo de modelos con procedencia, `sync`, motor, IPC).
- **omp** (oh-my-pi): agente de código del usuario y casi único cliente. **EasyCLIProxyAPI** («la GUI»): app que lanza y vigila CPA. **OmniRoute**: otro gateway del usuario (`:20128`); no se toca.
- Proveedores: **compatibles** (APIs de terceros con formato OpenAI), **Anthropic** con clave y, por OAuth de suscripción, **Codex** (ChatGPT), **Antigravity** (Google) y **Devin** (Codeium). **Cloaking**: CPA se hace pasar por el cliente oficial.
- **Nativo**: lo sirve tierwarden con sus ejecutores (módulos por proveedor). **Legacy**: tierwarden reenvía a CPA sin tocarlo. **Cola larga**: proveedores con uso ≈0. **Superficie**: endpoint servido. **Puerta**: prueba medible que cierra una fase. **Manifiesto**: lista de rutas con un test que falla si una ruta usada no tiene destino.
- **Petición**: línea del log de CPA (incluye sondas). **Evento**: registro de uso de un intento de inferencia hacia un proveedor. **Ventana**: 7 días.
- Siglas: LLM modelo de lenguaje; API/CLI/GUI interfaz programable/de comandos/gráfica; SSE streaming HTTP; WS WebSocket; OAuth login delegado con tokens que se refrescan; ToS términos de servicio; TTFT tiempo al primer token; p95 percentil 95; 5xx error de servidor; ABI C interfaz binaria; Codex-wire protocolo Responses de OpenAI; `serde`+`postcard` serialización tipada de Rust.
- IDs: On opción, Cn criterio, Fn fase, Gn función, Sn superficie, Un desconocido, Dnn otra decisión. Los «sombreros» son las secciones del método (`README.md`).

## Sombrero azul

**Pregunta.** ¿Qué hace la v1 y cómo convive con CPA hasta apagarlo sin romper el día a día? Van juntas: dejar algo fuera es gratis solo si CPA sigue detrás.
**Decide:** contenido de v1, puertos, orden de migración, dueño de credenciales, reversa y regla de apagado.
**No decide** (se asume): gestión/GUI (D02), extensiones (D04), núcleo (D05), planificador y tope global de reintentos (D06), persistencia (D07), catálogo (D08), bóveda y retención (D09), licencia (D10).
**Buena respuesta:** C1 cubre lo usado, medido; C2 incluye el motor de freellmapi; C3 reversa ≤60 s; C4 acaba con CPA apagado por una regla medible; C5 un dueño por credencial OAuth; C6 respeta lo decidido: Rust, contratos tipados entre procesos propios, aislamiento de fallos y control del ciclo de vida.

## Sombrero blanco

Una ventana de CPA vivo (§A1):
- 85,146 peticiones: 44 % `GET /v1/models` (omp sondea cada ~4 s), 40 % sonda de la GUI. Inferencia: 5,758 peticiones y 3,953 eventos, solo chat y Codex-wire; el resto ≈0 (LU:82-84).
- Fallan 2,520 eventos (63.7 %); por peticiones, el 60.7 % acaba en 5xx (otro denominador). Reparto: Devin 1,070 (42 %), compatibles casi muertos 1,262 (50 %), resto 188.
- Devin llega solo por el rol `advisor=id-privado-01` de omp (LU:270): 1,307 eventos, falla el 82 % (modelos retirados), 237 éxitos (16.5 % de todos).
- Tokens: Codex-wire → Anthropic 72.9 M (65 %, casi todo WS; omp usa `openaiResponsesWebsockets` y `openaiLiveSteering`, LU:272); chat → Codex 34.8 M sin fallos.
- Alias: 3 cadenas de omp mandan `id-privado-02` y `id-privado-03` a `:8317` (15 eventos, todos fallidos); 8 usan `omniroute/auto/smart`. omp avisa ≥3,231 veces de cadenas con modelos inexistentes (§A1).
- omp cambia de modelo con `fallbackOn "usage-limit"` y `rateLimitWalksChain` (LU:257); **no está probado** ante `503`.
- Reutilizable de llm-tierbridge: ≈19.4 k líneas Rust; CPA + freellmapi suman ~458 k (§A2).
- **Desconocido:** U1 si la GUI deja mover CPA de puerto; U3 si un segundo login OAuth invalida el primero; U7 ese fallback ante `503`; U9 si Anthropic con clave necesita cloaking (más en §A1).

## Sombrero rojo

- Copiar todo CPA asusta: no acaba.
- WS → Anthropic con cloaking inquieta: la de más tokens y menos documentada.
- Un plugin en CPA tienta, pero huele a eterno.

## Sombrero amarillo

- **Valor sin tocar el tráfico:** el catálogo y su export a omp arreglan cadenas rotas, límites y el rol de Devin.
- **Frente lateral:** omp cambia dos URLs y vuelve con un script; cada ruta se compara con CPA antes de pasar.
- **Fallos, sin inflar:** el 42 % (Devin) se quita en omp, no en el gateway; el 50 % (compatibles muertos) no se recupera: el motor deja de insistir y responde rápido para que omp cambie de modelo. Codex y la ruta pesada ya funcionan: ahí se gana paridad y aislamiento.
- **Aislamiento:** ejecutores frágiles (cloaking, OAuth) en proceso propio.

## Sombrero negro

Riesgo → mitigación (§A5):
- **Punto único para omp** → supervisor con reinicio automático y reversa ensayada en F0.
- **CPA vivo por la cola y Devin** → manifiesto y regla de apagado.
- **Doble refresco OAuth** → login propio de tierwarden, sin compartir token con CPA; U3 con cuenta desechable.
- **GUI ciega a lo nativo hasta F6; reinicios de CPA (9) cortan Legacy** → uso en almacén propio; se reintenta solo la conexión.
- **Reintentos apilados** (omp 3 × tierwarden 3) → Legacy no reintenta respuestas; `auto*` solo antes del primer byte.
- **Fuga de prompts al grabar** → capturas locales 0600 fuera de git, credenciales tapadas antes de escribir, borradas al cerrar F5; al repo, solo goldens sintéticos.
- **ToS:** cloaking y OAuth de suscripción usan cuentas de terceros y revierten lo escrito el 2026-11-26 (§A3) → lo decide el usuario en (b).

## Sombrero verde

- **Corregir el rol advisor en omp** (coste 0): quita el 42 % de los fallos.
- **Catálogo primero:** export de llm-tierbridge a omp antes del proxy.
- **Alcance por manifiesto:** toda ruta con ≥1 % de los éxitos queda marcada nativa, Legacy o fuera (§A6).
- **tierwarden supervisa CPA** como paracaídas si U1 sale mal.

## Cierre

| Opción | C1 | C2 | C3 | C4 | C5 | C6 | Coste | Riesgo |
|---|---|---|---|---|---|---|---|---|
| **O1** Plugin en CPA | sí | parcial | no | no | sí | no: dentro de CPA | bajo | medio: ABI C de CPA |
| **O2** Corte directo | al final | no | no | sí | sí | sí | alto | alto: sin vuelta |
| **O3** Frente en `:8317` | sí | sí | no | sí | sí | sí | medio-alto | medio: U1 bloquea el día 1 |
| **O4** Frente lateral | sí | sí | hasta F5 | si (b) vacía Legacy | sí, U3 | sí | medio: reusa 19.4 k | medio-bajo: punto único |
| **O5** Paridad ancha | sí | sí | sí | tarde | sí | sí | muy alto: ~458 k | alto: sin final |

### Propuesta: O4

**Por qué O4.** No gana en todo: O5 cubre más y O3 llega antes a `:8317`. Es la única con reversa ≤60 s mientras se migra lo arriesgado (WS, OAuth) y coste acotado; aplaza U1 y la gestión de la GUI a F6 en vez de exigirlas el día 1, y si U1 sale mal F0-F5 conservan su valor. Lo paga con CPA vivo hasta cumplir la regla de apagado y una reversa de minutos en F6.

**Alcance v1** (§A3). *Fijo:* S1 chat (JSON+SSE), S2 `/v1/models` (todos los de CPA), S3-S4 Codex-wire HTTP y WS, S5 salud; compatibles y Anthropic con clave, importados en solo lectura; motor (ranking, cooldown, cuotas aprendidas de `429`, presupuesto diario, alias `tierwarden/auto*`; un modelo pedido por nombre no cambia); estado persistente, recarga en caliente, filtro de secretos que falla cerrado, aislamiento probado. *Según (b):* cloaking, Codex, Antigravity y Devin nativos con activación explícita, o retirados. *Fuera, entra por el manifiesto:* Gemini, embeddings, multimedia, ~180 rutas de gestión, extensiones C (D04).

**Migración** (§A4). F0 catálogo y rol advisor en omp; proxy puro en `:8318` (byte-fiel, TTFT +≤5 ms p95, reversa ≤60 s, prueba U7; umbrales fijos); F1 `/v1/models`; F2 motor y reasignaciones aprobadas; F3 chat → compatibles; F4 Codex con login propio; F5 Codex-wire → Anthropic (prueba S0 de D05 y paridad con los modos de omp); F6 gestión mínima para la GUI y paso a `:8317`.

**Regla de apagado.** CPA se apaga cuando F0-F6 pasaron y, durante 4 ventanas seguidas, Legacy sirve <2 % de los éxitos y ningún par (superficie, proveedor) en Legacy llega al 1 %. Un par con ≥1 % dos ventanas seguidas pasa a nativo o se retira. «Nunca apagar» no es compatible con O4.

### Condiciones de revisión

- F0 falla una puerta → O1 como estado intermedio y reabrir.
- U1 negativa → F6 sustituye la GUI (D02) o tierwarden supervisa CPA; si nada vale, reabrir.
- U3: el login propio invalida el de CPA → parar F4; la reversa OAuth deja de ser ≤60 s.
- U7: omp no cambia de modelo con `503` → responder `429` con `Retry-After`; si tampoco, reabrir el pin por nombre.
- D05 no pasa S0, o D04 conserva la ABI C de CPA → reabrir esa parte.
- F1-F3 tardan más del doble de lo planificado al cerrar F0 → recortar alcance.

### Pregunta al usuario

¿Cómo pasamos de CLIProxyAPI a tierwarden? **Recomendada: O4.**
**O4** frente lateral solo para omp, por partes; **O3** ocupar `:8317` desde el día 1 (la GUI debe dejar mover CPA); **O1** plugin en CPA (CPA no se retira); **O2** cambio de golpe; **O5** todo CPA y todo freellmapi.

Si eliges O4: (a) ¿confirmas el alcance v1 y la regla de apagado, o añades una fecha límite? (b) Codex, Antigravity, Devin y el cloaking usan cuentas de terceros y contradicen lo escrito el 2026-11-26 (sin enrutador propio, solo claves): ¿pasan a nativos con activación explícita o se retiran? Dejarlos en CPA impide apagarlo. (c) ¿Cambiamos en F0 el rol advisor de omp a otro modelo?

## Revisión 1

Detalle y evidencia de cada respuesta: §A8.

**Elefante.**
1. Aceptada. Devin solo entra por el rol advisor de omp: el verde y F0 proponen cambiarlo (pregunta c) y la regla de apagado exige Devin nativo o retirado (b).
2. Aceptada. Amarillo rehecho sin el «~64 %»: el 42 % se quita en omp y el 50 % no se recupera. Puertas de F2/F3 por éxito visto por el cliente y fallo rápido (§A4).
3. Aceptada. La demanda inicial del motor son los dos `auto/*` que omp ya manda a `:8317`; X8 y §A7 corregidos.
4. Aceptada. U7 nuevo, prueba en F0 y condición de revisión con salida `429`.
5. Aceptada. Solo lectura queda para claves; OAuth usa login propio, así CPA conserva su token y su reversa (U3 lo verifica).
6. Aceptada. Catálogo y export a omp en F0, antes del proxy (amarillo, verde, migración).
7. Aceptada. Funciones `Gn` y superficies S1-S6 sin huecos (§A0); D05 debe citar `Gn`.
8. Aceptada. La puerta de F5 exige S0 de D05 y paridad con los modos vivos de omp.
9. Aceptada en parte. Se recuentan `sync` y el export a omp (≈19.4 k). `cpa-plugin` sigue fuera: sus goldens fijan la ABI de plugins, no bytes HTTP/WS; se reusa su técnica de generación (§A2).
10. Aceptada. ToS y la reversión de `design.md` §0.1/§0.4 van en la pregunta (b), no en D10.

**Pez dorado.**
1. Aceptada. Regla de apagado fijada; «nunca» se declara incompatible con O4.
2. Aceptada. Alcance en dos partes, fijo y «según (b)»; F5 va sin cloaking salvo (b) y U9.
3. Aceptada. El 82 % es la tasa de fallo propia de Devin; pesa el 42 % de los fallos; su salida, en (b) y (c).
4. Aceptada. El «por qué» dice que O4 aplaza U1 y la gestión; reversa ≤60 s hasta F5, de minutos en F6.
5. Aceptada. Tabla con C1-C6; C5 se cumple con login propio y U3 lo comprueba.
6. Aceptada. Petición y evento definidos; 60.7 % y 63.7 % tienen denominadores distintos (§A1).
7. Aceptada. Glosario ampliado; «⊇», «plugin previo» y «estimado en F0» ya no se usan.
8. Aceptada. Puertas de F0 fijas; umbrales unidos: ventana de 7 días, 1 % por par, 2 % en total (§A6).
9. Aceptada. Cada riesgo del negro lleva su mitigación; ToS en (b).
10. Aceptada en parte. Pregunta con los nombres On, con O5 y con confirmación de alcance. Rechazado quitar el sombrero rojo (el método pide los siete, `README.md`) y OmniRoute (8 cadenas de omp y un upstream muerto pasan por él, LU:261-268, LU:281).
11-20. Repiten 1-10 en el mismo orden (11↔1 … 20↔10): mismas respuestas.

## Decisión del usuario (2026-11-27)

O4. (a) Apagado de CPA por regla medida, sin fecha límite. (b) Codex, Antigravity, Devin y el cloaking pasan a nativos con activación explícita. (c) El rol advisor de omp no se cambia. Las objeciones abiertas de la ronda 2 pasan como tareas.

Nota de alcance: F0 ya no incluye el cambio del rol advisor de omp (respuesta (c) = no). La fila F0 de §A4 del anexo lo sigue nombrando; prevalece esta decisión.
