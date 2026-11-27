## Contexto y glosario

- **tierwarden**: gateway LLM (modelo de lenguaje) nuevo en Rust. **CLIProxyAPI (CPA)**: gateway Go vivo en `:8317` (traduce protocolos, rota credenciales, login OAuth por CLI). **freellmapi**: gateway TypeScript con ranking, cuotas, presupuesto y fallback sobre SQLite. **omp**: agente de código del usuario, casi único cliente. **EasyCLIProxyAPI** («la GUI»): lanza CPA y guarda su uso aparte. **OmniRoute**: otro gateway local, ajeno aquí.
- Siglas: **OAuth** login delegado con tokens que se refrescan; **CLI/GUI/API** interfaz de comandos/gráfica/programable; **IPC** mensajes tipados entre procesos; **SQL** lenguaje de consulta; **WAL** modo de SQLite en que leer no bloquea al escritor; **JSONL** un JSON por línea; **KV** clave-valor; **rpm/rpd/tpm** peticiones por minuto/día, tokens por minuto; **`429`** HTTP «demasiadas peticiones»; **0600** solo el dueño lee; **`kill -9`** muerte brusca.
- Disco: en macOS **`fsync`** no vacía la caché del disco y **`F_FULLFSYNC`** sí (sobrevive a un corte de luz). En SQLite, **`synchronous=NORMAL`** puede perder la última transacción ante un corte de luz sin corromper; `FULL` con `fullfsync` no pierde nada. **`VACUUM INTO`**: copia consistente de la base.
- **Diario de refresco**: registro duradero de cada canje de refresh token (reclama antes de enviar, recibo después). **Id estable**: id propio de una credencial que no cambia al rotar el token. **Camino crítico**: lo que sirve una petición hasta su primer byte. **auth-dir**: carpeta de CPA, un JSON por credencial. **Codex**: OpenAI con login de ChatGPT. **tierbridge**: repo Rust previo `llm-tierbridge`.
- Sombreros: azul pregunta, blanco hechos, rojo intuición, amarillo ventajas, negro riesgos, verde alternativas. Dnn: otra decisión. De D01: **G6** uso por petición y estado persistente; **G7** recarga en caliente; **G10** canal de uso para la GUI; **Legacy** tráfico reenviado a CPA; **manifiesto** test que falla si una ruta usada no tiene destino (une la base de la GUI y la nuestra por id de traza, LU:323); **regla de apagado** CPA se apaga si Legacy sirve <2 % de los éxitos en 4 ventanas seguidas de 7 días (28 días). Citas `LU`, `CC`, `FE`, `TF` = `specs/discovery/` live-usage, cpa-capabilities, freellmapi-engine, tierbridge-plugin-findings; `AX` = [anexo](evidence/D07-persistencia-anexo.md).

## Sombrero azul

**Pregunta.** ¿En qué medio, con qué escritor y con qué garantías ante caída guarda tierwarden cada clase de dato: config, credenciales y su diario de refresco, estado del motor, eventos de uso y analítica?

**Supuestos (deciden otros):** formato y escritor de la config, API de gestión (D02); extensiones y ejecutores en procesos aparte con IPC (D04, D05); estado del planificador (D06); catálogo en archivos (D08); cifrado y retención (D09); logs en archivos 0600 (AX §4). De D01: claves de CPA en solo lectura; CPA vivo hasta la regla de apagado; login OAuth propio si D01(b) deja OAuth nativo (si no, el diario sobra).

**Buena respuesta:** (1) el estado del motor (cooldowns, cuotas, presupuesto) sobrevive reinicios y `kill -9` sin que contadores y eventos diverjan (G6); (2) un token rotado no se pierde ni con `kill -9` ni con un corte de luz, y un refresh token nunca se canjea dos veces; importar de CPA y recargar en caliente (G7); (3) lo que se consulta o se copia no lleva secretos y una base dañada no obliga a repetir logins; (4) uso consultable por SQL: GUI (G10), manifiesto, regla de apagado, analítica; (5) sin disco en el camino crítico y un escritor por almacén; (6) pocas piezas y poco código.

## Sombrero blanco

- **Carga baja.** 3,953 eventos en 7 días (LU:126). SQLite: 20-26 µs por transacción; JSON atómico: 1-6 ms con `fsync`, 15 ms con `F_FULLFSYNC` (AX §2).
- **Reinicios.** CPA: 9 en 7 días (LU:218); guarda cooldowns solo si se activa (CC:174).
- **Credenciales en CPA.** JSON 0600 con tokens en claro, reescrito truncando; el auth-dir mezcla OAuth y claves (AX §1); claves de Anthropic en la config (LU:61). Vigilar el auth-dir es obligatorio (LU:322, CC:197).
- **Codex: refresh token de un solo uso.** El diario de CPA reclama antes de enviar, no reintenta una reclamación abierta y no compacta: 2,045 entradas para 2 credenciales (AX §1).
- **freellmapi.** Un SQLite (FE:324), claves cifradas (FE:199), uso por intento y por hora (FE:347, FE:356).
- **tierbridge** (en vivo): `state.json` 0600 atómico, ≤1 escritura/s (TF:54, TF:128); sin `F_FULLFSYNC` (AX §1).
- **Desconocido:** cuánta historia quiere el usuario; si otros OAuth rotan tokens.

## Sombrero rojo

- Secretos junto a la analítica me inquietan aunque vayan cifrados: la analítica se copia sin pensar.

## Sombrero amarillo

- **A, solo archivos:** sin dependencias; tierbridge tiene el escritor atómico.
- **B, solo SQLite:** transacciones y SQL para todo; una copia; freellmapi se porta tabla a tabla.
- **C, híbrido:** credenciales y diario en archivos aislados; estado y uso en una base.

## Sombrero negro

- **A:** analítica, manifiesto y regla de apagado recorren JSONL a mano; sin transacción, contador y evento divergen tras una caída.
- **B:** todo lector (gestión, manifiesto, copias) toca secretos; con cifrado por columnas (D09), carga con la clave. Un archivo dañado obliga a repetir todos los logins.
- **C:** dos medios que probar; secretos colados en la base (regla y test); ids huérfanos al borrar una credencial (se reconcilian al arrancar).
- **Toda opción que use solo `fsync`:** un corte de luz puede perder el token rotado; C usa `F_FULLFSYNC` (propuesta, 1).
- **SQLite es C dentro del núcleo:** un fallo suyo tumba el proceso (propuesta, 6).

## Sombrero verde

- **D, reutilizar tierbridge:** estado en `state.json`, uso en SQLite; gasto en dos sitios que discrepan tras `kill -9`.
- **E, registro de eventos:** solo se añade; el estado se rehace en memoria; compactación propia.
- **F, KV en Rust puro (redb) y JSONL:** sin C, sin SQL.

## Cierre

**Comparación** (✔ sí, ~ parcial, ✘ no; (n) criterio del azul; coste en semanas-persona, AX §5). (2) y (5) no discriminan: todas los cumplen con los puntos 1-4.

| Opción | Estado (1) | Secretos (3) | Uso SQL (4) | Piezas (6) | Coste | Riesgo |
|---|---|---|---|---|---|---|
| A archivos | ✘ diverge | ✔ | ✘ | ✔ un medio | 1 | analítica a mano |
| B SQLite | ✔ | ✘; ~ con cifrado | ✔ | ✔ un medio | 2 | base dañada: todos los logins |
| **C híbrido** | ✔ | ✔ | ✔ | ~ dos medios | 2 | secretos colados en la base |
| D JSON+SQLite | ✘ diverge | ✔ | ✔ | ✘ tres medios | 1.5 | gasto en dos sitios |
| E eventos | ✔ | ✔ | ~ exportar | ✘ compactación | 4 | almacén hecho a mano |
| F redb+JSONL | ✔ | ✔ | ✘ | ~ dos medios | 2 | analítica a mano |

**Propuesta: C.**

1. **Credenciales:** un archivo por credencial, 0600, con el id estable; temporal, `F_FULLFSYNC`, renombrado y `fsync` del directorio. Escritura **síncrona, fuera del lote**: quien la pide espera la confirmación (≈15 ms). Un vigilante recarga (G7). El importador solo lee claves de CPA y tolera archivos a medias (AX §7). Llavero o cifrado (D09) solo cambian la implementación de su interfaz.
2. **Diario, en el mismo almacén:** el token nuevo es duradero antes de usarse; al compactar queda la huella (hash) del refresh token gastado, que impide reenviarlo. Rechazo definitivo: «requiere login». No enviado: se reintenta. Resultado desconocido: no se reenvía; «requiere login», como CPA. Solo bloquea esa credencial (AX §7).
3. **Refresco fuera del camino crítico:** se hace antes de caducar. Si una petición halla el token caducado, se usa otra credencial; si no hay, espera: única excepción a (5), ≈30 ms de disco más la red.
4. **`tierwarden.db`** (SQLite, WAL, `synchronous=NORMAL`): cooldowns, ventanas rpm/rpd/tpm, cuotas aprendidas de `429`, presupuesto; eventos con id de traza y ruta (nativa o Legacy); intentos; resumen horario; espacio por extensión (tabla KV; cada una ve solo lo suyo). Sin secretos, solo ids estables. Un hilo del núcleo escribe ≤1 lote (una transacción) por segundo y vacía al apagar; el camino crítico encola sin bloquear; los demás procesos mandan por IPC.
5. **Pérdida aceptada:** `kill -9` o corte de luz pierden como mucho el último segundo de uso; contadores y eventos no divergen, pero cuota y presupuesto quedan cortos. Evitarlo mete disco en el camino crítico; al ritmo de LU es menos de un evento de media (AX §7).
6. **Fallo de SQLite:** se acepta: es muy probada; WAL deja la base íntegra y el lanzador reinicia el núcleo (supuesto).
7. **Analítica:** SQL de solo lectura (`mode=ro`) sobre vistas estables `v_usage_*`, sin exportar. **Config:** archivos de D02; D07 solo exige escritura atómica y que no entre en la base.
8. **Retención:** plazo de D09; se borran eventos y queda el resumen; piso de D01 mientras CPA viva: 28 días, ≈22 MB (AX §7). **Migraciones** embebidas, solo hacia delante, copia `VACUUM INTO` antes y test con la base anterior (freellmapi lleva 56, FE:328).

**Por qué gana C (único lugar).** Única que cumple (1), (3) y (4) a la vez; lo paga con dos medios en (6). Frente a B, gestión, manifiesto y copias no tocan secretos ni claves y una base dañada no obliga a repetir logins. Frente a D, contadores y eventos van en una transacción. Cuesta lo mismo que B (AX §5).

**Condiciones para revisar.**

1. D09 exige secretos en base cifrada: el almacén pasa a una base aparte, misma interfaz.
2. Varias instancias con estado compartido: Postgres tras la misma interfaz.
3. Con 100 veces la carga de LU, el escritor usa >5 % de un núcleo o encolar tarda >1 ms en p99 (percentil 99).
4. La base supera 1 GB con la retención de D09.
5. D06 no tolera perder un segundo: `synchronous=FULL` con `fullfsync`, 6.5 ms por lote (AX §2).
6. Un fallo de SQLite tumba el núcleo en uso real: escritor aparte, o F.

**Pregunta al usuario:** no aplica (técnica).

## Revisión 1

Detalle y evidencia: AX §7.

**Pez dorado.**
1. Aceptada. (2) exige sobrevivir a un corte de luz; el punto 1 usa `F_FULLFSYNC` y `fsync` del directorio, lo que cierra el riesgo en C; el negro dice ahora «toda opción que use solo `fsync`» (AX §7.1).
2. Aceptada. Las credenciales se escriben de forma síncrona, fuera del lote; el refresco es previo a caducar y su única entrada al camino crítico queda declarada y acotada (puntos 1 y 3; AX §7.2).
3. Aceptada. Punto 5: se pierde como mucho 1 s de uso; cuota y presupuesto quedan cortos; justificación y cifra en AX §7.3.
4. Aceptada. Config (punto 7, escritor de D02), analítica por SQL de solo lectura con vistas, sin exportar (punto 7); logs y capturas pasan a supuestos.
5. Aceptada. Glosario: sombreros, G6/G7/G10, `429`, `synchronous`, `fsync`/`F_FULLFSYNC`, `VACUUM INTO`, id estable; espacio por extensión en el punto 4.
6. Aceptada. 4 ventanas de 7 días cada una: piso de 28 días, ≈22 MB, lejos de la condición 4 (AX §7.6).
7. Aceptada. Punto 2: éxito, rechazo, no enviado y resultado desconocido; solo bloquea esa credencial; «requiere login» cuando no se puede saber si el token se gastó (AX §7.4).
8. Aceptada. Salen (2) y (5), que todas cumplen; A y D pasan a ✘ en (1); B lleva «~ con cifrado» y su riesgo es la base dañada; por qué C sigue ganando frente a B cifrada, en «Por qué gana C» (AX §7.7).
9. Aceptada. Punto 6 lo acepta con su razón y la condición 6 fija cuándo aislarlo (AX §7.8).
10. Aceptada en parte. Fuera Postgres del verde, OmniRoute y las bases de uso del blanco; «56 migraciones» va al punto 8. El rojo se queda porque el formato pide los siete sombreros, reducido a una intuición que no está en el negro.
11-20. Repiten 1-10 en el mismo orden: mismas respuestas.

**Elefante.** Sin objeciones numeradas; los puntos de su resumen se atienden así: OAuth nativo pasa a supuesto ligado a D01(b); el importador solo lee claves, tolera archivos truncados por CPA y guarda el id en un índice propio (AX §7.5); la compactación conserva la huella del refresh token gastado (punto 2); (2) y (4) ya no se dan por cumplidos sin un mecanismo que los sostenga.

## Estado (2026-11-27)

Decisión técnica aceptada con la propuesta del Cierre; las objeciones abiertas de la ronda 2 pasan como tareas.
