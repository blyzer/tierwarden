Leí solo el archivo pedido (104 líneas). El lector normal me lo devolvía recortado, así que lo leí completo con `sed` por tramos.

**Veredicto: revise**

**Objeciones**

1. **La propuesta se contradice sobre el apagado de CPA.** El criterio azul (4) exige "acaba con CPA apagado por un criterio medible". La tabla da a O4 "sí, con criterio medible" y el "Por qué O4" dice que "apaga CPA por una regla medible". Pero la pregunta (a) deja abierto apagar por umbral, por fecha o "nunca", y el umbral de ejemplo está "sin medir". Hoy no hay criterio, y si el usuario elige "nunca", O4 deja de cumplir el criterio que la hace ganar. Hay que fijar el criterio o quitar "nunca" como respuesta compatible con O4.

2. **El alcance da por decidido lo que la pregunta (b) deja abierto.** "Alcance v1" mete Codex y Antigravity OAuth como nativos, y F4 y F5 los migran. Luego (b) pregunta si las cuentas de suscripción (cloaking, Codex, Antigravity) pasan a nativas o se quedan en CPA. Además F5 (Codex-wire → Anthropic, el 65 % de los tokens, "casi todo WS") parece depender del cloaking, pero el alcance solo dice "Anthropic con clave". No queda claro si la ruta con más tráfico entra en v1.

3. **No se explica cómo sale Devin de CPA.** Devin produce más del 80 % de los fallos y va a Legacy, pero no está en la lista de "cola larga" ni en ninguna regla para promoverlo o descartarlo. Mientras siga en Legacy con tráfico real, CPA no puede apagarse. Tampoco cuadran las cifras: se dice que lo nativo cubre "~64 % de los fallos" cuando Devin solo ya suma el 82 %. Hay que explicar cómo encajan esos dos números y qué pasa con Devin.

4. **El argumento contra O3 también afecta a O4, y no se discute.** O3 se descarta por depender de U1 y por tener que servir la gestión de la GUI. Pero O4 necesita exactamente eso en F6 ("gestión mínima para la GUI y paso a `:8317`"). La única diferencia real es que O4 lo aplaza, y eso hay que decirlo. Tampoco se explica por qué O4 tiene "Reversa ≤60 s = sí" tras F6, si para entonces también habrá movido puertos, que es justo lo que le cuesta a O3 su "no".

5. **La tabla no evalúa los seis criterios que invoca la propuesta.** "Es la única que cumple los seis criterios" no se puede comprobar: no hay columnas para "cubre lo usado" (1), "un dueño por credencial" (5) ni "respeta lo decidido" (6). Y el (5) choca con U3, que sigue sin resolver. Falta una fila o columna que relacione cada opción con cada criterio.

6. **Las métricas base son confusas.** No se dice qué es un "evento" frente a una "petición": 3,953 eventos frente a 85,146 peticiones. Tampoco se ve cómo se relacionan el 63.7 % de eventos fallidos y el 60.7 % de inferencia con 5xx. Un lector de fuera no puede saber cuánta inferencia real hay ni qué peso tiene cada fallo.

7. **Términos sin explicar o ambiguos:**
   - El marco de "sombreros" (azul, blanco, rojo…).
   - "superficie", "puerta", "manifiesto".
   - "llm-tierbridge" (¿qué es y por qué se reutiliza?).
   - "plugin previo" en O1.
   - Antigravity y Devin (¿proveedores?).
   - "compatibles" usado a secas.
   - `serde`+`postcard`, "⊇", grok-shell.
   - "traducir Responses → Anthropic sin perder razonamiento".
   - "estimado en F0", cuando no aparece ninguna estimación.

8. **Umbrales que se definen y se recalibran a la vez.** Las puertas de F0 (TTFT +≤5 ms, reversa ≤60 s) son "provisionales, se recalibran en F0", es decir, en la misma fase que deben validar. Eso vacía la condición de revisión "F0 falla una puerta → O1". Tampoco encajan los umbrales entre sí: el manifiesto usa ≥1 % de éxitos en 7 días, la promoción usa >1 % durante dos semanas y el apagado usa <2 % en 30 días. No se explica cómo se relacionan.

9. **Riesgos del sombrero negro que la propuesta no mitiga:**
   - Los reintentos apilados (omp 3 × CPA 3 × planificador) no tienen respuesta en la propuesta.
   - La fuga de datos solo se trata con "grabación sin credenciales", que no cubre el contenido de los prompts.
   - La ratificación de los ToS se manda a D10, que según el propio glosario es "licencia". No es el lugar evidente.

10. **La pregunta final es confusa y está incompleta.**
    - Cambia la numeración: 1 = O4, 3 = O1. Hay que usar los IDs O*.
    - Omite O5 sin decirlo.
    - Solo pregunta por la migración, aunque la decisión es "alcance y migración" de tipo producto. Al usuario no se le pide confirmar el alcance, que ocupa la mitad del cierre.
    - Sobran el sombrero rojo, que no aporta a la decisión, y la mención a OmniRoute.

**Resumen**

Para alguien de fuera, la pregunta (qué incluye la v1 y cómo convive con CPA hasta apagarlo) se entiende bien. El glosario ayuda, y la elección de O4 (frente lateral en `:8318` con CPA detrás, migración por fases y reversa barata) tiene sentido. El problema es la justificación: se apoya en afirmaciones que el propio documento deja abiertas. Dice que O4 apaga CPA con un criterio medible, pero el criterio no existe y "nunca" sigue siendo una respuesta posible. Da por nativas las cuentas OAuth y de cloaking y luego pregunta si lo serán. Y no explica cómo sale Devin, que es la mayor fuente de fallos. Además, el argumento contra O3 también afecta a O4 en F6, la tabla no evalúa los seis criterios que invoca, las métricas mezclan "eventos" y "peticiones" sin definirlos y quedan varios términos sin explicar. Con esas contradicciones resueltas y la pregunta al usuario alineada con los IDs y con el alcance, el documento podría aceptarse.

verdict: revise
1. El criterio de apagado de CPA se da por cumplido, pero no está definido, y la pregunta (a) permite "nunca".
2. El alcance da Codex, Antigravity y la ruta a Anthropic (posible cloaking) por nativos mientras la pregunta (b) lo deja abierto.
3. Falta la regla para promover o descartar Devin desde Legacy, y el "~64 %" no cuadra con el 82 % de Devin.
4. El argumento contra O3 (U1 y gestión de la GUI) también afecta a O4 en F6, y no se justifica la reversa tras F6.
5. La tabla no evalúa los seis criterios azules que se invocan, y el criterio (5) choca con U3.
6. Métricas confusas: "evento" frente a "petición" y la relación entre 63.7 % y 60.7 %.
7. Términos sin explicar: sombreros, superficie, puerta, manifiesto, llm-tierbridge, plugin previo, Antigravity, Devin, compatibles, serde/postcard, ⊇, "estimado en F0".
8. Las puertas de F0 se recalibran en F0, y los umbrales de 1 %, 2 %, 7 días, 2 semanas y 30 días no encajan entre sí.
9. Sin mitigación para los reintentos apilados ni para la fuga de prompts, y los ToS se mandan a D10 (licencia).
10. La pregunta al usuario cambia la numeración, omite O5, no pide confirmar el alcance, y sobran el sombrero rojo y OmniRoute.