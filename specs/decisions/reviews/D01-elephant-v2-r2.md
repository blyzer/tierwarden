# D01 — revisión elephant-v2, ronda 2

verdict: revise

patibles que esconde causas corregibles en F0, una puerta de F5 sin métrica de éxito y referencias cruzadas con D05 y D07 sin alinear. Son correcciones acotadas: no cambian la recomendación de O4, pero sin ellas O4 podría no ser viable o no llegar nunca a apagar CPA.

verdict: revise
1. U2 mal planteado: la integración Codex-wire de omp (65 % de tokens, todo el WS) no está en `models.yml`; hay que verificar si se puede apuntar a `:8318` antes de elegir O4.
2. Inventario de clientes incompleto: curl, `omp/2.0.0` y la sonda de la GUI suman el 36 % de los éxitos; falta puerta por cliente en F6 y clasificar el tráfico directo en §A6.
3. U9 sin fase y (b) mezcla cloaking sobre claves propias con OAuth de terceros: probar U9 (y la huella TLS) en F0 y dividir (b).
4. «El 50 % no se recupera» no cuadra con las causas: rechazos `minimal`, saldo agotado y nombres de modelo de omp corregibles en F0; son 5 cadenas a `:8317`, no 3.
5. La ruta pesada falla un 28 % por HTTP (saldo agotado): la puerta de F5 necesita éxito visto por el cliente y fallo rápido.
6. U8 está casi resuelto con LU:214-215: citarlo y reducirlo al resto (≈649).
7. Citas a corregir: P7 debe citar LU:61 (no LU:309) y explicar los 12 logins Anthropic; los 724 eventos de F3 incluyen freehub, que no es compatible.
8. Alinear con D05 (Gn, §A0, fases de lo nativo), con D07:86 y con `board.yaml` (D03 integrada).
9. Recontar la reutilización separando lógica de E/S síncrona: `server.rs` y `persist.rs` los sustituyen D05 y D07.

## Objeciones

1. **El desconocido que bloquea O4 está mal planteado.** omp llega a `:8317` por dos integraciones con tres URLs: la `baseUrl` de `easycliproxy` y el `modelsUrl` y el `inferenceBaseUrl` de la integración Codex-wire (LU:99, LU:253, LU:340). La segunda lleva el 65 % de los tokens y todo el WS, y «no está declarada en `models.yml`» (LU:253).
2. **Faltan clientes en el inventario, y la regla de apagado no los ve.** Reparto de los éxitos de la ventana por cliente (derivado de LU:130-137):
3. **U9 no tiene fase, y la pregunta (b) mezcla dos cosas.** Hoy el cloaking está activo en `upstream.claude` (LU:39), y LU:304 lo marca como imprescindible en la ruta del 65 %.
4. **La frase «el 50 % no se recupera: el upstream no responde» no cuadra con las causas medidas.**
5. **«La ruta pesada ya funciona» exagera.** Por HTTP, Codex-wire → claude falla 92 de 331 eventos (28 %, LU:150), con 97 fallos «credit balance is too low» (LU:206). La puerta de F5 no tiene métrica de éxito visto por el cliente.
6. **U8 está casi resuelto y no se usa.** LU:215 da 1,156 peticiones que fallan antes de elegir credencial, y LU:214 da 574 avisos de cooldown que llegan al cliente como 429. Hay que citarlos y reducir U8 al resto (≈649). Esa es también la línea base de CPA para la puerta de fallo rápido.
7. **Citas que no sostienen la frase.**
8. **Choques con otras decisiones.**
9. **La base de coste de O4 («reusa 19.4 k») cuenta código que D05 y D07 sustituyen.** `crates/tierwarden/src/server.rs`, junto con `persist.rs` y sus tests (≈782 líneas solo en persist), es E/S síncrona con hilos, `UnixStream` y `state.json`. D05 elige tokio y D07 elige SQLite. Lo reutilizable de verdad es la lógica: ranking, cuotas, cuentas, catálogo. Hay que recontar separando lógica y E/S.
10. U2 mal planteado: la integración Codex-wire de omp (65 % de tokens, todo el WS) no está en `models.yml`; hay que verificar si se puede apuntar a `:8318` antes de elegir O4.
11. Inventario de clientes incompleto: curl, `omp/2.0.0` y la sonda de la GUI suman el 36 % de los éxitos; falta puerta por cliente en F6 y clasificar el tráfico directo en §A6.
12. U9 sin fase y (b) mezcla cloaking sobre claves propias con OAuth de terceros: probar U9 (y la huella TLS) en F0 y dividir (b).
13. «El 50 % no se recupera» no cuadra con las causas: rechazos `minimal`, saldo agotado y nombres de modelo de omp corregibles en F0; son 5 cadenas a `:8317`, no 3.
14. La ruta pesada falla un 28 % por HTTP (saldo agotado): la puerta de F5 necesita éxito visto por el cliente y fallo rápido.
15. U8 está casi resuelto con LU:214-215: citarlo y reducirlo al resto (≈649).
16. Citas a corregir: P7 debe citar LU:61 (no LU:309) y explicar los 12 logins Anthropic; los 724 eventos de F3 incluyen freehub, que no es compatible.
17. Alinear con D05 (Gn, §A0, fases de lo nativo), con D07:86 y con `board.yaml` (D03 integrada).
18. Recontar la reutilización separando lógica de E/S síncrona: `server.rs` y `persist.rs` los sustituyen D05 y D07.
