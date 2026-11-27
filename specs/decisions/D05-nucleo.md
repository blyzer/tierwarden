# D05 — Núcleo: runtime async, HTTP, streaming y traducción entre formatos

**Tipo:** técnica. **Evidencia:** [`evidence/D05-nucleo-anexo.md`](evidence/D05-nucleo-anexo.md) («Anexo §N»).

## Contexto y glosario

- **tierwarden**: gateway de modelos de lenguaje (LLM) en Rust. **CLIProxyAPI (CPA)**: gateway actual en Go (`:8317`): traduce formatos, pools de credenciales, OAuth (login delegado) de CLIs (programas de terminal). **freellmapi**: gateway TypeScript con ranking, cuotas, presupuesto y fallback. **omp**: agente de código, cliente principal. **EasyCLIProxyAPI**: app de escritorio que gestiona CPA. **OmniRoute**: router LLM local que CPA usa como proveedor.
- **HTTP/SSE/WS**: web, eventos del servidor, WebSocket. **TLS**: cifrado; su **huella** delata al cliente. **Cloaking**: CPA imita al cliente oficial. **IPC**: entre procesos (serde+postcard, binario tipado, por socket Unix). **PII**: datos personales. **Pánico**: fallo abortivo de Rust. **TTFT/p95**: tiempo al primer token / percentil 95.
- **Formatos**: Chat y Responses de OpenAI (**Codex-wire**: Responses de Codex, HTTP y WS), Anthropic Messages, Devin. **compat**: proveedores OpenAI-compatibles. **Antigravity**: OAuth de Google. **IR**: representación canónica interna; **códec**: formato ↔ IR; **pasante**: reenviar bytes sin traducir (solo entre formatos iguales); **parche tipado**: cambiar campos conocidos y dejar el resto byte a byte; **`ext`**: campos que la IR no modela, conservados y contados.
- **Ejecutor**: módulo que habla con un proveedor; **etapa**: paso que transforma la petición. **Compromiso**: el cliente ya recibió contenido. **Contrapresión**: el productor espera al consumidor. **Corpus**: casos grabados para probar códecs.
- De D01: **`Legacy`** (reenvío a CPA sin tocar); pares **T1** chat→compat, **T2** chat→Codex, **T3** chat→Antigravity, **T4** Responses→Anthropic con razonamiento firmado; funciones **G1** reintento por nombre, **G2** bucle `tierwarden/auto*`, **G4** recorte del nivel de razonamiento, **G5** redacción que falla cerrada, **G12** grabación, **G14** aislamiento; fases **F0-F6** (F0: proxy puro en `:8318`; su **puerta** es la prueba que la cierra). Bibliotecas: tokio, hyper, tower, axum, reqwest, rustls.

## Sombrero azul

**Pregunta.** Cuatro subdecisiones acopladas: **Q1** runtime y pila HTTP; **Q2** streaming; **Q3** traducción (pares, IR o mezcla); **Q4** qué cruza al planificador (D06) y a procesos aparte, con qué control de flujo. Van juntas: cancelar (Q2) depende del runtime (Q1) y la frontera (Q4) de la IR (Q3).

**Fuera de alcance** (supuestos): alcance, fases y presupuestos de reintento (D01); extensiones (D04); selección y tope global de reintentos (D06); persistencia (D07); niveles de razonamiento (D08); retención (D09).

**Buena respuesta:** **C1** fidelidad (mismo formato ⇒ byte-idéntico; nada se pierde en silencio); **C2** cancelación y contrapresión; **C3** reintentar solo antes del compromiso; **C4** un componente caído no tumba el gateway, la redacción falla cerrada; **C5** contratos tipados entre procesos; **C6** formato nuevo = un códec. Umbrales: Anexo §6.

## Sombrero blanco

- 7 días: 4,077 chat y 1,681 Codex-wire HTTP + 185 WS; 90 % streaming; pico 7-8 en vuelo. Codex-wire va a Anthropic (T4, 72.9 M tokens, casi todo WS); chat → Codex (T2) 34.8 M; Responses → Codex: 0 eventos (Anexo §2.1, §9.1).
- Para el núcleo: 419 streams vacíos (⇒ regla de compromiso); 980 «modelo retirado» que CPA da como 502 (⇒ clasificar por status y cuerpo); 164 recortes + 725 rechazos de razonamiento (⇒ G4); 4,746 redacciones (⇒ G5); 9 reinicios de CPA (⇒ reintento de conexión) (Anexo §2.1).
- CPA traduce por pares (25 celdas); v1 iguala ≈21k líneas Go: T1-T4 ≈9.3k, firmas y caché ≈7.4k, cloaking ≈4.6k; 587 commits en 30 días (Anexo §2.2, §9.6).
- D01: G1 ≤3 intentos y ≤30 s; G2 ≤20 en ≤45 s; `Legacy` no reintenta respuestas, solo la conexión, y luego `429`/`503` con `Retry-After`. omp reintenta 3 y tiene fallback. tierbridge probó el reintento en el núcleo (Anexo §2.3-§2.4).
- Medido: cancelar con tokio+axum+reqwest ≈7 ms (Anexo §3).
- **Desconocido:** protocolo y sesión WS de Codex; si omp mezcla modelos en un socket; huella TLS de CPA; si sus tests sirven de corpus (Anexo §2.6).

## Sombrero rojo

- Con 8 en vuelo no decide el rendimiento: deciden corrección, cancelación y mantenimiento.
- Copiar los pares de CPA da pereza, pero una IR muy «limpia» mata los detalles de Claude.
- Si el WS de T4 falla, nada importa: byte-fiel desde el día uno.
- Un filtro de seguridad que falla abierto (como hoy en CPA) es inaceptable.

## Sombrero amarillo

- **Async:** cancelar es soltar el futuro; WS sin hilos extra. **Pares:** fidelidad, 1:1 con CPA. **Pivote Chat:** lo más barato. **IR híbrida:** G4 y uso escritos una vez para pares distintos; formato N = un códec, no N−1 pares; el pasante protege C1. **Delegar a CPA:** cero traducción; buen puente.

## Sombrero negro

- **Síncrono:** un `read` bloqueado no se cancela; dos hilos por WS. **Pares:** N·(N−1) y lógica duplicada. **Pivote Chat:** pierde razonamiento firmado, justo T4. **IR siempre:** pierde campos en mismo formato.
- **IR híbrida:** dos caminos que probar; `ext` y atajos pueden degenerar en pares; en v1 cuesta más que pares.
- **Transversal:** huella de rustls ≠ Go (posible 403); pánico a mitad de stream; reintentos apilados con omp.

## Sombrero verde

- **V1 Corpus primero:** grabar contra un CPA de prueba en otro puerto, nunca `:8317`. **V2** códec compat por datos. **V3** códecs puros (sin E/S), probados con entradas aleatorias. **V4** `Legacy` sirve lo no migrado; un par sale al pasar su corpus.

## Cierre

| Opción | C1 | C2-C3 | C4-C5 | C6 | Coste v1 | Riesgo principal |
|---|---|---|---|---|---|---|
| A. Síncrono + pares | ✔ | ✘ | ~ | ✘ | ≈21k + hilos WS | no cancela |
| B. Async + pivote Chat | ✘ | ✔ | ✔ | ~ | < 21k | T4 no cabe |
| C. Async + pares (réplica CPA) | ✔ | ✔ | ✔ | ✘ | ≈21k | lógica duplicada; ritmo de CPA |
| **D. Async + IR híbrida** | ✔ | ✔ | ✔ | ✔ | > C: C + IR + corpus | IR incompleta en T4 |
| E. Async + IR siempre | ~ | ✔ | ✔ | ✔ | ≈ D | pierde campos |
| L. Delegar a CPA | ✔ | ~ doble salto | ✘ | ✘ | ≈0 | el motor sigue en Go |

**Propuesta: D, con L (`Legacy`) como puente** (Anexo §5).

- **Q1:** tokio; front hyper + tower; axum solo en rutas nativas; reqwest tras `UpstreamClient` sustituible. Descartado axum en todo (latencia en `Legacy`).
- **Q2:** cadena *pull* en la tarea de conexión, sin cola. Compromiso = primer evento significativo (texto, razonamiento, herramienta o fin con contenido; no ping ni solo uso). Antes se retiene ≤1 MiB; al llegar al tope se compromete. Un fallo previo (vacío, error inicial) pasa al siguiente intento; después, error terminal en el formato del cliente. Alternativas: tarea + canal acotado por petición (igual en C2, más copias: respaldo, R6); comprometer en el primer byte (✘ C3).
- **Reintentos:** bucle en el núcleo con G1/G2. `Legacy`: solo la conexión rechazada antes de enviar, acotada, y luego la respuesta de límite de D01 (`Retry-After`). Contra el apilado: un dueño por tramo, nada tras el compromiso, `Retry-After` real para el fallback de omp. En F0 G1/G2 no actúan: es el comportamiento de hoy (Anexo §9.2).
- **Q3:** mismo formato ⇒ respuesta byte a byte y petición con parche tipado (G4, `model`); distintos ⇒ IR con `ext`; si no basta, atajo de par con caso de corpus o `Legacy`.
- **Q4:** el planificador ve una cabecera de ruta. Ejecutor externo: bytes del proveedor + control tipado (intento, refresco OAuth de dueño único, cancelar). Redacción G5 externa sin IR: bytes → `Patch` o bloqueo, igual en ambos caminos; caída ⇒ la petición no sale. `Legacy` no pasa por G5 (CPA aplica la suya) y ninguna ruta pasa a nativa sin ella. Una conexión Unix por flujo: contrapresión del kernel, cancelar = cerrar. Descartados: todo por IR (la congela); multiplexar sin créditos por flujo (✘ C2).
- **WS:** destino **por socket**, según el primer `response.create`; un mensaje posterior que ese destino no sirve recibe un evento de error (Anexo §9.4).
- **Entrega:** F0 todo por `Legacy` con grabación G12 y decodificador WS pasivo que tapa credenciales (Anexo §9.5); T1 en F3; T2 y ejecutor Codex aparte en F4; Codex-wire nativo con T4 en F5 (Anexo §6).

**Por qué D.** En v1 cuesta más que C; se elige por el futuro: (1) un formato nuevo es un códec y no N−1 pares que seguir al ritmo de CPA (C6); (2) G4 y uso, una vez para los pares distintos; (3) frente a E, el pasante conserva C1; (4) B no lleva T4 y A no cancela. C4-C5 no la distinguen de C. Async gana por cancelación y WS.

**Condición:** T4 espera a **S0**, prueba acotada contra un CPA de prueba (WS de Codex, sesión, firmas) (Anexo §4).

**Supuestos:** D01 (frente `:8318`, T1-T4, G1-G14, fases); procesos aparte con contrato tipado (D01 G14, `README.md`); D04 empaqueta; D06 (plan y tope global); D08; D09.

**Revisar si:** (R1) más de uno de T1-T4 necesita atajo ⇒ C en esos; (R2) el front falla la puerta de F0 ⇒ quitar axum; (R3) un upstream rechaza rustls ⇒ otro `UpstreamClient`; (R4) S0 exige estado fuera de la IR ⇒ almacén de sesión o T4 en `Legacy`; (R5) D04 elige WebAssembly ⇒ reencuadrar Q4; (R6) capturar pánicos a mitad de stream falla ⇒ tarea + canal por petición; (R7) omp mezcla modelos en un socket ⇒ destino por mensaje.

**Pregunta al usuario:** no aplica (técnica).

## Revisión 1

Detalle y evidencia: Anexo §9.

**Elefante.**
1. Aceptada. Los 34.8 M son de chat → Codex y las 1,681 + 185 de Anthropic (`LU:147-154`); Responses → Codex no tiene tráfico. F4 queda en T2 + ejecutor Codex; Codex-wire nativo pasa a F5 con T4 (blanco, Entrega; Anexo §9.1, §6).
2. Aceptada. `Legacy` reintenta solo la conexión rechazada antes de enviar, acotada, y luego la respuesta de límite, como D01; la puerta K0 (antes G0) lo prueba (Anexo §5 P6, §9.2).
3. Aceptada. `Legacy` no pasa por G5 (D01: sin tocar; CPA filtra); la etapa externa usa `bytes → Patch | Block` sin IR, igual en los dos caminos (Q4; Anexo §9.3).
4. Aceptada. Destino por socket con el primer `response.create`; un mensaje que no se puede servir recibe un evento de error; R7 si omp mezcla (Anexo §9.4).
5. Aceptada. Decodificador pasivo aparte (máscara, fragmentos, `permessage-deflate` con estado por sentido) que tapa credenciales en cabeceras y tramas sin frenar la copia; K0 compara mensajes (Anexo §9.5).
6. Aceptada. C lleva ✔ en C4-C5 y «Por qué D» ya no usa ese argumento (Anexo §9.6).
7. Aceptada. Fases F0-F6 y funciones G1-G14, como fija D01; opción L; puertas de D05 = K (Anexo §9.7).
8. Aceptada. 502, no 404; Devin según D01 P5; «pasante» solo entre formatos iguales (Anexo §9.8).
9-16. Repiten 1-8 en el mismo orden: mismas respuestas.

**Pez dorado.**
1. Aceptada. Frase quitada; frente a E, D solo gana en C1 (Por qué D, punto 3).
2. Aceptada. Como elefante 7; la opción F es ahora L.
3. Aceptada. «Plan B» desaparece: se nombra «tarea + canal por petición» (Q2, R6).
4. Aceptada. El glosario define T1-T4, recorte, ejecutor, etapa, `ext`, puerta, compat y Antigravity.
5. Aceptada. El requisito sale de D01 G14 y de `README.md` (fila D04); D04 no se da por hecho (R5; Anexo §9.9).
6. Aceptada. Una sola unidad: líneas Go de CPA a igualar (≈21k para C). D cuesta más y se elige por el futuro (tabla, Por qué D; Anexo §9.6).
7. Aceptada. Evento significativo definido; al llegar a 1 MiB se compromete (Q2; Anexo §9.9).
8. Aceptada. Mitigación en Reintentos; tope global en D06. En F0 no actúan G1/G2: es el comportamiento de hoy, no una regresión (Anexo §9.2).
9. Aceptada. Cada cifra del blanco apunta a su pieza; 0.4 µs, 199 consumidores y ≈61k quedan en el anexo.
10. Aceptada en parte. Pregunta dividida en Q1-Q4, con alternativas de Q2 y Q4 en el Cierre (Anexo §8.4). No se separan en decisiones: están acopladas (azul).
11-20. Repiten 1-10 en el mismo orden: mismas respuestas.

## Estado (2026-11-27)

Decisión técnica aceptada con la propuesta del Cierre; las objeciones abiertas de la ronda 2 pasan como tareas.
