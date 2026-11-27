Leí solo el archivo pedido. Para ver el texto completo tuve que sacarlo con `sed`, porque las lecturas largas salían cortadas. No abrí el Anexo ni ningún otro documento.

## Revisión GOLDFISH, ronda 1: D05-nucleo.md

**Resumen.** La decisión está bien armada. Separa datos, riesgos y alternativas, y una tabla resume las seis opciones. A grandes rasgos, un lector externo entiende por qué se descartan A (no puede cancelar), B (no puede con T4) y F (el motor sigue en Go). El problema está en el paso decisivo, D frente a C y E. Dentro del archivo hay una contradicción: se dice que D es «la única» con un tipo que cruza procesos, pero la tabla le da lo mismo a E. Además, varias razones dependen de cosas que el lector no puede comprobar: «lo que pide el usuario», los umbrales del Anexo y lo que decida D04. La letra «F» y la etiqueta «B» significan cosas distintas según el sitio, y quedan sin definir T1-T3, «recorte», «ejecutor» frente a «etapa», «puerta F0» y Antigravity. Por último, en la parte de streaming falta decir qué pasa en dos casos límite. La propuesta parece razonable, pero así no se sostiene sola ante alguien sin contexto.

**Objeciones**

1. **Contradicción en «Por qué D» (2).** Dice que D «es la única con un tipo que cruza procesos». La tabla, sin embargo, le pone ✔ a E en «Aislamiento y tipos C4-C5», y E también usa una IR. Contra E, la ventaja real de D es solo C1 (punto 3). Hay que corregir la frase o la tabla.
2. **La letra F significa tres cosas.** Es fase (F0-F6), es función (F1-F14) y es la opción F de la tabla («`Legacy` (F)»). Así, «F4» es recorte, pero «F3-F5» son fases, y en F0 todo va por la opción F. Hacen falta prefijos distintos, por ejemplo P0-P6 para las fases.
3. **«Plan B» es ambiguo.** En Streaming, «tarea + canal por petición (plan B)» se descarta. En R6, «⇒ plan B» parece ser el plan de respaldo. Ninguno de los dos es la opción B de la tabla (pivote Chat). Hay que renombrarlo o explicarlo.
4. **Términos sin definir, de los que depende el argumento:**
   - T1-T3: solo se explica T4.
   - «recorte»: ¿recorte de qué?
   - «ejecutor externo» frente a «etapa externa».
   - «refresco OAuth de dueño único».
   - «cabecera de ruta».
   - «puerta F0».
   - «`ext` contado».
   - «identificador de formato abierto».
   - Antigravity y Devin.
   - Los «sombreros», que vienen del método de los seis sombreros de De Bono.

   Basta con una línea por término en el glosario.
5. **Supuestos que el lector no puede comprobar:**
   - «Lo que pide el usuario (aislamiento, contratos tipados, extensiones por proceso)» se cita sin fuente, y es una razón central.
   - El diseño de la frontera («una conexión Unix por flujo», ejecutores en proceso propio) da por hecho que D04 elegirá procesos, aunque D04 queda «fuera de alcance» y R5 admite que podría elegir WebAssembly.

   Hay que declararlos como supuestos explícitos, con sus consecuencias.
6. **Coste de C y D poco claro.** Para C se da «≈9.3k líneas» (T1-T4), pero la evidencia añade ≈7.4k de firmas y caché más el cloaking. El sombrero rojo habla de «copiar 51k líneas». Y D cuesta «≈C + corpus», o sea que en v1 sale más caro que C. Conviene dar una cifra coherente para cada opción y decir con claridad que D se elige por su beneficio futuro, no por ahorro en v1.
7. **Huecos en la regla de streaming:**
   - Falta decir qué pasa si se llega a 1 MiB retenido sin haber recibido el «primer evento significativo»: ¿se compromete, se falla o se reintenta?
   - Falta definir qué es «significativo» en cada formato. Es justo lo que decide si se cuelan los 419 streams vacíos.
8. **Riesgo de reintentos sin mitigar.** El sombrero negro señala «reintentos de tierwarden × omp», es decir, que los reintentos se multipliquen. La propuesta no dice cómo se evita. Además, como «`Legacy` [va] sin reintentos propios» y en F0 todo va por `Legacy`, parece que en F0 no se aplican los presupuestos F1/F2. Hay que aclarar si eso es una regresión aceptada.
9. **Datos sin conexión con la decisión.** Los «980 "modelo retirado" servidos como 502» y los «164 recortes + 725 rechazos» aparecen como «Para el núcleo», pero ninguna parte de la propuesta los resuelve. Lo mismo pasa con «CPA dice ≈61k, sin conciliar». Además, como el sombrero rojo dice que el rendimiento no decide nada con 8 peticiones en vuelo, las medidas de 0.4 µs y de 199 consumidores sobran. Hay que relacionarlos con la decisión o quitarlos.
10. **La pregunta mezcla al menos cuatro decisiones:** runtime, pila HTTP, modelo de streaming, traducción y frontera. La tabla solo compara combinaciones de runtime y traducción. Streaming y frontera se resuelven con un «Descartados» de una línea, sin alternativas evaluadas ante C2-C5. Habría que separarlas o añadir una mini-comparación para cada una.

verdict: revise
1. Contradicción: «la única con un tipo que cruza procesos» frente a E ✔ en C4-C5.
2. «F» usada para fases, funciones y la opción F.
3. «Plan B» ambiguo (en Streaming, en R6 y como opción B).
4. Términos sin definir (T1-T3, recorte, ejecutor/etapa, puerta F0, `ext` contado, Antigravity, etc.).
5. Supuestos que no se pueden comprobar (requisito del usuario sin fuente; D04 dado por hecho).
6. Cifras de coste de C y D incoherentes.
7. Streaming: falta qué pasa al llegar a 1 MiB y qué cuenta como «evento significativo».
8. Reintentos tierwarden × omp sin mitigar; en F0 no hay reintentos.
9. Datos que no se conectan con la decisión o que sobran.
10. Pregunta con varias decisiones dentro; streaming y frontera sin comparar alternativas.