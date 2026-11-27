# D05 — revisión elephant-v2, ronda 2

verdict: revise

mas de razonamiento repetidas, porque las valida el upstream. Tampoco se reproducen `openaiLiveSteering` y `storeResponses`, que son la puerta de F5 en D01. Hay dos fuentes mejores:
   - las capturas reales de G12 en F0 (locales, 0600, credenciales tapadas) para el lado del cliente;
   - una comprobación contra el upstream real, con un CPA de prueba, una clave propia y otro puerto (nunca `:8317`).

   El criterio de aprobado de S0 debe estar en el cuerpo.

8. **R4 (y el veredicto (c) de S0) proponen «T4 en `Legacy`», y eso hace imposible la regla de apagado.** Codex-wire→claude son unos 618 de los 1,433 éxitos, el 43 % (`LU` §3.6), muy por encima del 2 %. Debe decir «reabrir D01», como pide su condición «D05 no pasa S0». Además, la variante «o en T1» del veredicto (c) no se entiende y `D01:359` apunta a una línea que ya no existe.

9. **R2 no se sostiene.** En F0 todo va por `Legacy` sobre hyper y axum no está en el camino, así que la puerta de F0 no puede culpar a axum. R2 debería ligarse a la primera ruta nativa (F3/K2). Además, «descartado axum en todo (latencia en `Legacy`)» no tiene medición: el anexo argumenta fidelidad y extractores, no latencia.

10. **El anexo arrastra restos sin corregir.**
    - Los U1-U11 del anexo chocan con U1/U3/U7/U9 de D01: el U7 del anexo es el `Mutex`, y el mismo anexo usa «U7 de D01» con otro sentido.
    - El plazo de G5 es 2 s en P10 y 200 ms en §9.3.
    - Quedan referencias viejas: «D03 F0.3», `D01:277-285`, «F12/F14» y «F = T5» en §8.

## Objeciones

1. **El compromiso con keepalive contradice D01.** El Anexo §5 P6 dice: «Con keepalive > 0 el `200` sale antes del compromiso, y si se agotan los intentos el error va dentro del stream». D01 (anexo §A4 y §A5) dice otra cosa: un fallo nativo cae a `Legacy` y `auto*` reintenta «solo antes del primer byte». Además, U7 de D01 necesita un `429`/`503` con `Retry-After`; un error dentro de un `200` no activa el fallback de omp. El keepalive es configuración Must (`LU:316`). El cuerpo debe fijar que, una vez enviada la cabecera, ya no hay caída a `Legacy` ni respuesta de límite, y decir qué hace el bucle en ese caso.
2. **El plazo previo al compromiso no está en el cuerpo y el anexo lo deriva mal.** El Anexo §5 P6 fija «el plazo de cada intento es lo que quede del presupuesto de su clase», que es 30 s en la clase N. Pero en CPA esos 30 s (`max-retry-interval`) son la espera acotada de cooldown (`CC:161-163`, `LU:35`), no un tope al primer evento. Las llamadas que terminan bien llegan a 60 s en chat y 38.9 s en Codex (`LU:195`), así que ese tope cortaría peticiones válidas. Además, retener hasta 1 MiB no tiene límite de tiempo. Hay que separar «espera entre intentos» de «plazo hasta el primer evento significativo» y calibrar este con las capturas de F0.
3. **No hay camino para modificar mensajes WS ni para reasignar en `Legacy`.**
4. **Q4 no dice qué vuelve del camino `Legacy` al planificador.** D01 importa las claves compat y de Anthropic en solo lectura, así que CPA y tierwarden usan las mismas a la vez hasta el apagado. Si el `Outcome` (status, `Retry-After`, uso) de `Legacy` no llega a D06, las cuotas aprendidas y el presupuesto diario no ven ese tráfico. Además, el anexo (P5) clasifica `ModelGone` en `Legacy` leyendo el cuerpo, y eso choca con «sin parsear». Hay que decidirlo: sacarlo del tap pasivo o declarar el planificador ciego a `Legacy`.
5. **La entrega no sigue a D01 en T5 y omite T3.** D01 pone T5 en F5 («S3+S4+T4 (y T5)», anexo §A4), pero el Anexo §0 lo manda a RB3/F6. T5 tiene 737 eventos en la ventana, todos fallidos (471 + 224 por POST y 42 por WS hacia compat, `LU` §3.6): es justo donde hace falta el fallo rápido de F5. T3 (Antigravity, 77 eventos, 242k tokens) no aparece en el cuerpo.
6. **La base de coste «≈21k» no es comparable.**
7. **S0, tal como está diseñada, no puede resolver su pregunta.** El Anexo §4 usa credenciales sintéticas y upstreams falsos. Así no se prueba que Anthropic acepte las firmas de razonamiento repetidas, porque las valida el upstream. Tampoco se reproducen `openaiLiveSteering` y `storeResponses`, que son la puerta de F5 en D01. Hay dos fuentes mejores:
8. **R4 (y el veredicto (c) de S0) proponen «T4 en `Legacy`», y eso hace imposible la regla de apagado.** Codex-wire→claude son unos 618 de los 1,433 éxitos, el 43 % (`LU` §3.6), muy por encima del 2 %. Debe decir «reabrir D01», como pide su condición «D05 no pasa S0». Además, la variante «o en T1» del veredicto (c) no se entiende y `D01:359` apunta a una línea que ya no existe.
9. **R2 no se sostiene.** En F0 todo va por `Legacy` sobre hyper y axum no está en el camino, así que la puerta de F0 no puede culpar a axum. R2 debería ligarse a la primera ruta nativa (F3/K2). Además, «descartado axum en todo (latencia en `Legacy`)» no tiene medición: el anexo argumenta fidelidad y extractores, no latencia.
10. **El anexo arrastra restos sin corregir.**
