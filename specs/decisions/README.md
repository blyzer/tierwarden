# Decisiones de tierwarden

## Proceso

Cada decisión técnica o de producto que necesite atención sigue el mismo camino y queda en un archivo `DNN-<tema>.md`:

1. **Sombrero azul (proceso):** pregunta exacta, alcance y qué cuenta como buena respuesta.
2. **Blanco (hechos):** solo datos con evidencia (`archivo:línea`, cifras de `docs/discovery/`). Lo que no sabemos, marcado.
3. **Rojo (intuición):** reacciones breves, sin justificar.
4. **Negro (riesgos):** fallos concretos y su coste.
5. **Amarillo (beneficios):** valor concreto de cada opción.
6. **Verde (alternativas):** al menos una opción que no estaba en la mesa.
7. **Azul (cierre):** propuesta y condiciones para revisarla.

Después, dos revisiones independientes:

- **Elefante:** un revisor con todo el contexto (estudios, decisiones previas, el setup real del usuario) comprueba que la propuesta
  encaja con lo ya sabido y no contradice decisiones anteriores.
- **Pez dorado:** un revisor sin contexto lee solo el archivo de la decisión y señala lo que no se entiende, las suposiciones ocultas
  y lo que sobra.

La decisión se adopta cuando ambos convergen (o sus objeciones quedan resueltas en el archivo). Las decisiones de producto las
confirma el usuario.

## EGM autónomo (Elefante-Pez dorado)

Cada decisión la trabajan tres agentes independientes, sin intervención del coordinador entre rondas:

1. **Autor:** escribe `DNN-<tema>.md` con la plantilla de Seis Sombreros y evidencia de `specs/discovery/`.
2. **Elefante:** recibe todo el contexto (`specs/discovery/`, decisiones ya tomadas, `llm-tierbridge/docs/`) y devuelve
   `verdict: accept | revise` con objeciones numeradas.
3. **Pez dorado:** recibe solo el archivo de la decisión y devuelve `verdict: accept | revise` con objeciones numeradas.
4. Si alguno pide `revise`, el autor responde a cada objeción en una sección `## Revisión N` y se repiten las revisiones. Máximo 2
   rondas; si no convergen, la decisión pasa a `user-confirm` con las objeciones abiertas a la vista.

Las revisiones se guardan en `specs/decisions/reviews/DNN-{elephant,goldfish}-rN.md`. El tablero está en `specs/board.yaml`.

`verify:` `for f in specs/decisions/D*.md; do for h in "Sombrero azul" "Sombrero blanco" "Sombrero rojo" "Sombrero amarillo"
"Sombrero negro" "Sombrero verde" "Cierre"; do grep -q "$h" "$f" || echo "$f: falta $h"; done; done`

## Pendientes

| Id | Pregunta | Tipo |
|---|---|---|
| D01 | Alcance de la v1 y migración/convivencia con CLIProxyAPI (incluye la antigua D03) | Producto |
| D02 | Compatibilidad: config, API de gestión y clientes de CLIProxyAPI (EasyCLIProxyAPI, Management Center/consola, omp) | Producto |
| D03 | Integrada en D01 (`D01-alcance-y-migracion.md`) | — |
| D04 | Modelo de extensión: traits nativos, procesos aparte con contrato tipado (postcard), WASM, compatibilidad con los 33 plugins C-ABI | Técnica |
| D05 | Núcleo: runtime async, HTTP, streaming y traducción entre formatos (representación canónica) | Técnica |
| D06 | Selección: unir el pool de credenciales de CLIProxyAPI y el ranking/cuotas/presupuesto de freellmapi en un solo planificador | Técnica |
| D07 | Persistencia: archivos, SQLite o ambos (estado, uso, analítica, bóveda de claves) | Técnica |
| D08 | Catálogo: integración del catálogo normalizado de llm-tierbridge como fuente de verdad de modelos | Técnica |
| D09 | Seguridad: bóveda de claves y tokens OAuth, aislamiento de extensiones, superficie de la API de gestión | Técnica |
| D10 | Repo y licencia: dónde vive, visibilidad, atribución a CLIProxyAPI y freellmapi (MIT) | Producto |
