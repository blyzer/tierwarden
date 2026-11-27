# D05 — revisión goldfish-v2, ronda 2

verdict: revise

 de historial.
10. **Tabla con celdas fusionadas y «~» sin justificar.** Fusionar C2-C3 y C4-C5 esconde qué criterio falla. Además, varias marcas no se explican en ningún sitio:
    - por qué A tiene «~» en C4-C5;
    - por qué L tiene ✘ en C4-C5;
    - por qué E tiene «~» en C1, más allá de «pierde campos».

    Bastaría una columna por criterio o una nota por cada celda que no sea ✔.

verdict: revise
1. G5/`Legacy`: la propuesta mantiene durante varias fases un filtro que falla abierto, aunque el texto lo llama inaceptable; hay que reconocerlo o resolverlo.
2. T3 y Devin no tienen fase en Entrega; F1, F2 y F6 no están definidas.
3. «Coste v1» no tiene unidad en la tabla, mezcla unidades y D no tiene cifra; falta una estimación de formatos futuros para justificar C6.
4. axum: descarte sin evidencia, en tensión con «el rendimiento no decide»; R2 es incoherente con que axum no esté en `Legacy`/F0.
5. «Byte-fiel» en T4 contradice que T4 es una traducción entre formatos distintos.
6. HTTP frente a WS: no se indica si las cifras son tokens o peticiones; formatos numéricos mezclados.
7. Jerga sin definir: tierbridge, uso, cabecera de ruta, créditos, V2, LU, K0, P5/P6, permessage-deflate, «puertas = K».
8. Glosario sobrante: freellmapi, EasyCLIProxyAPI, OmniRoute, PII, TTFT/p95, IPC.
9. «Revisión 1» con líneas duplicadas, cifras ausentes del documento y referencias opacas; moverla al anexo.
10. Tabla con criterios fusionados y «~»/✘ sin justificar (A en C4-C5, L en C4-C5, E en C1).

## Objeciones

1. **Contradicción con la redacción (G5) en `Legacy`.** Rojo dice: «Un filtro de seguridad que falla abierto (como hoy en CPA) es inaceptable». C4 exige que la redacción falle cerrada. Sin embargo, Q4 dice que «`Legacy` no pasa por G5 (CPA aplica la suya)», y en Entrega todo el tráfico de F0 va por `Legacy`, al menos hasta F3–F5. Es decir, la propuesta mantiene durante meses lo que llama inaceptable. Hay que reconocerlo de forma explícita (riesgo aceptado, mitigación o plazo) o resolverlo.
2. **T3 (chat→Antigravity) no aparece en Entrega.** Se listan T1 en F3, T2 en F4 y T4 en F5, pero T3 no tiene fase. Devin figura en «Formatos» y luego desaparece; solo hay una alusión a «D01 P5» en la revisión. Tampoco se dice qué son F1, F2 ni F6.
3. **La columna «Coste v1» no se puede comparar.**
4. **axum es incoherente en tres puntos.**
5. **Rojo: «Si el WS de T4 falla, nada importa: byte-fiel desde el día uno».** T4 es Responses→Anthropic, una traducción entre formatos distintos. Según el glosario y Q3, la fidelidad byte a byte (el pasante) solo aplica entre formatos iguales. Hay que aclarar qué debe ser byte-fiel: ¿el reenvío por `Legacy`? ¿La petición?
6. **Blanco, cifras ambiguas.** El texto da «1,681 Codex-wire HTTP + 185 WS» y a la vez dice que T4 es «casi todo WS». Supongo que lo segundo se refiere a tokens y lo primero a peticiones, pero no se dice. La revisión (Elefante 1) vuelve a mezclarlo («las 1,681 + 185 de Anthropic»). Además se mezclan formatos numéricos: coma de miles con punto decimal en un texto en español.
7. **Jerga sin definir en el cuerpo:**
8. **Glosario sobrante.** Se definen términos que el cuerpo nunca usa: freellmapi, EasyCLIProxyAPI, OmniRoute, PII, TTFT/p95, e IPC con serde+postcard. Ocupan espacio y hacen pensar que importan para la decisión. Conviene quitarlos o usarlos.
9. **«Revisión 1» es ruido para un lector nuevo.**
10. **Tabla con celdas fusionadas y «~» sin justificar.** Fusionar C2-C3 y C4-C5 esconde qué criterio falla. Además, varias marcas no se explican en ningún sitio:
11. G5/`Legacy`: la propuesta mantiene durante varias fases un filtro que falla abierto, aunque el texto lo llama inaceptable; hay que reconocerlo o resolverlo.
12. T3 y Devin no tienen fase en Entrega; F1, F2 y F6 no están definidas.
13. «Coste v1» no tiene unidad en la tabla, mezcla unidades y D no tiene cifra; falta una estimación de formatos futuros para justificar C6.
14. axum: descarte sin evidencia, en tensión con «el rendimiento no decide»; R2 es incoherente con que axum no esté en `Legacy`/F0.
15. «Byte-fiel» en T4 contradice que T4 es una traducción entre formatos distintos.
16. HTTP frente a WS: no se indica si las cifras son tokens o peticiones; formatos numéricos mezclados.
17. Jerga sin definir: tierbridge, uso, cabecera de ruta, créditos, V2, LU, K0, P5/P6, permessage-deflate, «puertas = K».
18. Glosario sobrante: freellmapi, EasyCLIProxyAPI, OmniRoute, PII, TTFT/p95, IPC.
19. «Revisión 1» con líneas duplicadas, cifras ausentes del documento y referencias opacas; moverla al anexo.
20. Tabla con criterios fusionados y «~»/✘ sin justificar (A en C4-C5, L en C4-C5, E en C1).
