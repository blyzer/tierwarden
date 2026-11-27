# D07 — revisión goldfish-v2, ronda 1

verdict: revise

ar.
9. **Riesgo del sombrero negro sin respuesta.** "SQLite es código C dentro del núcleo: un fallo suyo tumba el proceso" se menciona, pero la propuesta no lo mitiga ni lo acepta de forma explícita.
10. **Partes que sobran o se pueden recortar.**
    - El sombrero rojo repite argumentos del negro.
    - Postgres aparece en el sombrero verde y otra vez en la condición 2.
    - OmniRoute y "4 bases SQLite de CPA" no influyen en la decisión salvo como motivación.
    - "56 migraciones" solo sirve para justificar el punto 5, y basta con citarlo ahí.

verdict: revise
1. Contradicción en la durabilidad del token rotado: el criterio (2) y la tabla dicen ✔ para todas, el sombrero negro dice que puede perderse.
2. No se aclara si las escrituras de credenciales esquivan el lote de 1 s ni si un refresco ocurre en el camino crítico.
3. La pérdida de hasta 1 s de uso ante `kill -9` no se declara ni se justifica.
4. Config, analítica, logs y capturas quedan sin escritor ni garantías explícitas.
5. Jerga sin explicar: sombreros, G6/G7/G10, `429`, `synchronous`, `VACUUM INTO`, id estable, espacio por extensión.
6. "4 ventanas (7 días)" es ambiguo.
7. Falta el caso de fallo del canje en el diario de refresco.
8. La tabla tiene columnas que no discriminan y marcas incoherentes; B cumpliría si D09 impone cifrado.
9. El riesgo de que un fallo de SQLite tumbe el proceso no se mitiga ni se acepta.
10. Sobran o se pueden recortar: el sombrero rojo, Postgres duplicado, OmniRoute y "56 migraciones".

## Objeciones

1. **Contradicción en la durabilidad del token rotado.** El criterio (2) dice que "un token OAuth rotado nunca se pierde". El sombrero negro ("Todas") dice que en macOS `fsync` no vacía la caché y que un corte de luz puede perder ese token. Aun así, la tabla marca ✔ en (2) para las seis opciones. Hay que decir explícitamente si el "vaciado completo" del punto 1 de la propuesta es `F_FULLFSYNC`, si eso cierra el riesgo para C, y matizar la frase "Todas".
2. **El escritor por lotes choca con el criterio (2).** El punto 3 dice que un hilo escribe "un lote por segundo como mucho". El criterio (2) exige que el diario y el token sean duraderos *antes de usarse*. Falta aclarar si las escrituras del almacén de credenciales esperan su confirmación de forma síncrona, saltándose el lote. Falta también si un refresco de token puede ocurrir dentro del camino crítico, lo que chocaría con el criterio (5), "sin disco en el camino crítico".
3. **Pérdida ante `kill -9` no asumida.** Con lotes de hasta 1 s, un `kill -9` pierde el uso que está en la cola en memoria. Al ir todo en una misma transacción, contadores y eventos no divergen, pero ambos se quedan cortos: se subcuenta cuota y presupuesto. El criterio (1) se cumple solo en sentido estricto. Hay que declarar que se acepta perder hasta 1 s y por qué, porque la condición 5 solo lo insinúa.
4. **Config y analítica casi no aparecen en la respuesta.** La pregunta las nombra, pero la config solo aparece como "archivos" en el punto 4 de retención, sin escritor ni garantías (aunque las decida D02, conviene decirlo ahí). "Logs y capturas" aparecen de golpe, sin que la pregunta los mencione. La analítica no dice si es SQL directo sobre `tierwarden.db` o una vista o exportación.
5. **Jerga sin explicar.** Faltan explicaciones para:
6. **"4 ventanas (7 días)" es ambiguo.** No queda claro si cada ventana dura 7 días (piso de retención de 28 días) o si las 4 suman 7 días. Esto afecta directamente al tamaño de la base y a la condición 4.
7. **Diario de refresco: el caso de fallo queda sin cubrir.** Según el sombrero blanco, la reclamación de CPA "no caduca". Según la propuesta, el diario "se compacta al confirmar el token". No se dice qué pasa si el canje falla o nunca se confirma: si la entrada queda bloqueando, si se reintenta o si obliga a un nuevo login.
8. **La tabla tiene columnas que no discriminan y alguna marca dudosa.**
9. **Riesgo del sombrero negro sin respuesta.** "SQLite es código C dentro del núcleo: un fallo suyo tumba el proceso" se menciona, pero la propuesta no lo mitiga ni lo acepta de forma explícita.
10. **Partes que sobran o se pueden recortar.**
11. Contradicción en la durabilidad del token rotado: el criterio (2) y la tabla dicen ✔ para todas, el sombrero negro dice que puede perderse.
12. No se aclara si las escrituras de credenciales esquivan el lote de 1 s ni si un refresco ocurre en el camino crítico.
13. La pérdida de hasta 1 s de uso ante `kill -9` no se declara ni se justifica.
14. Config, analítica, logs y capturas quedan sin escritor ni garantías explícitas.
15. Jerga sin explicar: sombreros, G6/G7/G10, `429`, `synchronous`, `VACUUM INTO`, id estable, espacio por extensión.
16. "4 ventanas (7 días)" es ambiguo.
17. Falta el caso de fallo del canje en el diario de refresco.
18. La tabla tiene columnas que no discriminan y marcas incoherentes; B cumpliría si D09 impone cifrado.
19. El riesgo de que un fallo de SQLite tumbe el proceso no se mitiga ni se acepta.
20. Sobran o se pueden recortar: el sombrero rojo, Postgres duplicado, OmniRoute y "56 migraciones".
