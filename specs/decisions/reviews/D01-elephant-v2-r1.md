# D01 — revisión elephant-v2, ronda 1

verdict: revise

se (F0-F6) y también función (F1-F14). Por ejemplo, «F2 … F5 y F14» o «F6 evento de uso» frente a «fase F6». D05 ya cita «F1 por nombre, F2 `auto*`» refiriéndose a funciones. Además falta S5 entre las superficies. Propuesta: renombrar las funciones (p. ej. `Gn`) y numerar sin huecos.

8. **A la puerta de F5 le faltan condiciones de D05 y del uso real.** D05 condiciona T4 a la prueba S0 (WS de Codex, sesión, firmas), pero la puerta de F5 no la incluye. Tampoco recoge los flags vivos de omp `openaiResponsesWebsockets`, `openaiLiveSteering` y `storeResponses` (LU:272). Es la ruta con el 65 % de los tokens y debe exigir S0 y paridad en esos modos.

9. **La reutilización no coincide con lo que el usuario nombró.** El usuario citó «catalog with provenance, sync» y «cpa-plugin FFI/wire/goldens». El anexo §A2 descarta `cli`, que es donde vive `sync` (`crates/cli/src/sync`). También dice que `cpa-plugin` «solo sirve a O1», cuando su generador de goldens contra CPA (`tests/golden/generator`) y `wire.rs` sirven directamente para las puertas byte-fieles de F0. Hay que justificar la exclusión o recontar lo reutilizable.

10. **La ratificación de los ToS está en la decisión equivocada.** Se deja a D10, cuyo alcance es repo, licencia y atribución. Además, el cambio revierte decisiones escritas el 2026-11-26 (design.md §0.1/§0.4: sidecars sin modificar y sin enrutador propio; FV:51: solo canales de clave de API). Debe aparecer explícitamente en la pregunta al usuario (b), no remitirse a D10.

## Objeciones

1. **Devin en Legacy impide el apagado de CPA.** Devin genera 1,307 de 3,953 eventos (33 %) y 237 de 1,433 éxitos (16.5 %) (LU:148, LU:151-152). Con Devin en Legacy (P5), la regla de apagado «Legacy <2 %/30 días» nunca se cumple, y falla el criterio (4) del sombrero azul. La causa es de configuración del cliente: el rol `advisor=id-privado-01` de omp (LU:270) se arregla en omp sin código. Hay que decir cómo termina ese camino: cambiar el advisor, implementar Devin nativo o retirarlo. También hay que añadir «corregir el rol en omp» al sombrero verde como alternativa de coste cero.
2. **Las cifras de beneficio están infladas y las puertas F2/F3 están mal definidas.**
3. **El motor de F2 no tiene demanda y X8/§A7 son incorrectos.**
4. **El supuesto «omp hace fallback con `429`/`503`» no está demostrado.** La configuración de omp dice `fallbackOn "usage-limit"` y `rateLimitWalksChain` (LU:257). Nada prueba que un `503` haga que omp recorra la cadena. Además hay ≥3,231 avisos de cadenas que apuntan a modelos inexistentes (UL:69). Toda la política de pin duro, y la respuesta de Legacy cuando CPA se reinicia, dependen de ese fallback. Hace falta un desconocido explícito y una prueba en F0.
5. **La transferencia del dueño OAuth contradice la importación en solo lectura y la reversa ≤60 s.**
6. **Falta el valor inmediato del catálogo.**
7. **Los identificadores colisionan.** «Fn» significa fase (F0-F6) y también función (F1-F14). Por ejemplo, «F2 … F5 y F14» o «F6 evento de uso» frente a «fase F6». D05 ya cita «F1 por nombre, F2 `auto*`» refiriéndose a funciones. Además falta S5 entre las superficies. Propuesta: renombrar las funciones (p. ej. `Gn`) y numerar sin huecos.
8. **A la puerta de F5 le faltan condiciones de D05 y del uso real.** D05 condiciona T4 a la prueba S0 (WS de Codex, sesión, firmas), pero la puerta de F5 no la incluye. Tampoco recoge los flags vivos de omp `openaiResponsesWebsockets`, `openaiLiveSteering` y `storeResponses` (LU:272). Es la ruta con el 65 % de los tokens y debe exigir S0 y paridad en esos modos.
9. **La reutilización no coincide con lo que el usuario nombró.** El usuario citó «catalog with provenance, sync» y «cpa-plugin FFI/wire/goldens». El anexo §A2 descarta `cli`, que es donde vive `sync` (`crates/cli/src/sync`). También dice que `cpa-plugin` «solo sirve a O1», cuando su generador de goldens contra CPA (`tests/golden/generator`) y `wire.rs` sirven directamente para las puertas byte-fieles de F0. Hay que justificar la exclusión o recontar lo reutilizable.
10. **La ratificación de los ToS está en la decisión equivocada.** Se deja a D10, cuyo alcance es repo, licencia y atribución. Además, el cambio revierte decisiones escritas el 2026-11-26 (design.md §0.1/§0.4: sidecars sin modificar y sin enrutador propio; FV:51: solo canales de clave de API). Debe aparecer explícitamente en la pregunta al usuario (b), no remitirse a D10.
