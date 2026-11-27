# D01 — revisión goldfish-v2, ronda 2

verdict: revise

una frase que diga qué se decidió exactamente y qué parte revierte (b).
10. **Sobra la sección «Revisión 1».** Son 20 puntos, y los 11-20 son copias de los 1-10. Es historial de revisión y no ayuda a decidir: mejor llevarla entera a §A8 y dejar aquí solo un enlace.

verdict: revise
1. La pregunta (b) no avisa de que, si se retira el cloaking y U9 es positiva, el 65 % de los tokens (F5) se queda sin salida o impide apagar CPA.
2. F4 «Codex con login propio» es fijo mientras Codex nativo depende de (b); falta decir qué pasa con F4, con C5 y con los 34,8 M tokens si se retira.
3. «Codex» designa a la vez al proveedor y al protocolo (Codex-wire); hace falta separar los términos.
4. Faltan definiciones dentro del archivo: S0 de D05, S6, `Gn`, X8, los huecos U2/U4-U6/U8 y «modos vivos de omp».
5. En la tabla, O4/C4 «si (b) vacía Legacy» es ambiguo (¿«sí» o «parcial»?) y O3/C3 = «no» no se justifica.
6. Los costes no se pueden comparar (19,4 k reusadas frente a ~458 k a replicar); falta estimar el trabajo nuevo de cada opción.
7. La condición «más del doble de lo planificado» supone un plan que no existe; hay que decir quién lo fija y cuándo.
8. La pregunta (c) no propone modelo ni criterio, y el sombrero verde ya la da por decidida.
9. La referencia al 2026-11-26 («sin enrutador propio, solo claves») es opaca y parece contradecir al propio tierwarden; hay que explicarla en una frase.
10. La sección «Revisión 1» (20 puntos, 11-20 duplicados) sobra en el cuerpo; debe ir entera a §A8.

## Objeciones

1. **Consecuencia oculta de (b) + U9.** F5 (Codex-wire → Anthropic) lleva el 65 % de los tokens y va «sin cloaking salvo (b) y U9». Si el usuario elige «retirar» y U9 dice que hace falta cloaking, ¿qué pasa con ese tráfico? La regla de apagado obliga a pasarlo a nativo o retirarlo. La pregunta (b) debería avisar de esto con esas palabras, igual que ya avisa de que «dejarlos en CPA impide apagarlo».
2. **Contradicción con Codex.** «Codex nativo» está en «Según (b)», pero F4 («Codex con login propio») figura en la migración fija. La fila O4 también da C5 como «sí, U3», que depende de F4. Falta decir qué ocurre con F4, con C5 y con los 34,8 M tokens de chat → Codex (sin fallos) si (b) retira Codex.
3. **Ambigüedad de «Codex».** La palabra designa a la vez el proveedor OAuth (ChatGPT) y el protocolo («Codex-wire»). Por ejemplo, «F4 Codex» frente a «F5 Codex-wire → Anthropic» se confunde. Conviene un término distinto para cada uno.
4. **Identificadores sin definir aquí:**
5. **Tabla de cierre:**
6. **Costes no comparables.** «Reusa 19.4 k» (código existente) y «~458 k» (código a replicar) no miden lo mismo. Falta una estimación del trabajo nuevo de O4 frente a O3 o a O5.
7. **Condición de revisión sin base.** «F1-F3 tardan más del doble de lo planificado al cerrar F0» supone un plan con duraciones que el documento no tiene. Hay que decir quién lo fija y cuándo.
8. **Pregunta (c) incompleta.** «¿Cambiamos el rol advisor a otro modelo?» no propone cuál ni el criterio para elegirlo. Además, el verde lo da por hecho («coste 0, quita el 42 %»), así que (c) parece decidida y no una pregunta real.
9. **Referencia opaca para quien llega de fuera.** «Contradicen lo escrito el 2026-11-26 (sin enrutador propio, solo claves)» deja la duda de si ese texto contradice al propio tierwarden, que es un enrutador. Hace falta una frase que diga qué se decidió exactamente y qué parte revierte (b).
10. **Sobra la sección «Revisión 1».** Son 20 puntos, y los 11-20 son copias de los 1-10. Es historial de revisión y no ayuda a decidir: mejor llevarla entera a §A8 y dejar aquí solo un enlace.
11. La pregunta (b) no avisa de que, si se retira el cloaking y U9 es positiva, el 65 % de los tokens (F5) se queda sin salida o impide apagar CPA.
12. F4 «Codex con login propio» es fijo mientras Codex nativo depende de (b); falta decir qué pasa con F4, con C5 y con los 34,8 M tokens si se retira.
13. «Codex» designa a la vez al proveedor y al protocolo (Codex-wire); hace falta separar los términos.
14. Faltan definiciones dentro del archivo: S0 de D05, S6, `Gn`, X8, los huecos U2/U4-U6/U8 y «modos vivos de omp».
15. En la tabla, O4/C4 «si (b) vacía Legacy» es ambiguo (¿«sí» o «parcial»?) y O3/C3 = «no» no se justifica.
16. Los costes no se pueden comparar (19,4 k reusadas frente a ~458 k a replicar); falta estimar el trabajo nuevo de cada opción.
17. La condición «más del doble de lo planificado» supone un plan que no existe; hay que decir quién lo fija y cuándo.
18. La pregunta (c) no propone modelo ni criterio, y el sombrero verde ya la da por decidida.
19. La referencia al 2026-11-26 («sin enrutador propio, solo claves») es opaca y parece contradecir al propio tierwarden; hay que explicarla en una frase.
20. La sección «Revisión 1» (20 puntos, 11-20 duplicados) sobra en el cuerpo; debe ir entera a §A8.
