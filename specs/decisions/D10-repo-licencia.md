# D10 — Repo, visibilidad, licencia y atribución

Tipo: **producto**. Detalle y plantillas: [anexo](evidence/D10-repo-licencia-anexo.md) (`AX §n`).

## Contexto y glosario

- **tierwarden**: gateway (pasarela) de LLM nuevo en Rust que une el motor de **CLIProxyAPI (CPA)**, gateway Go que el usuario usa hoy (`:8317`: traduce protocolos, rota credenciales, hace logins OAuth), y el de **freellmapi**, gateway TypeScript (ranking, cuotas por modelo, presupuesto, fallback). Ambos MIT.
- **omp**: agente de código del usuario y casi único cliente. **EasyCLIProxyAPI**: app que lanza y vigila CPA. **OmniRoute**: otro gateway local (`:20128`); no se toca. **llm-tierbridge**: repo Rust previo y público del usuario (catálogo, IPC, crates reutilizables).
- Licencias: **MIT**, permisiva; **Apache-2.0**, permisiva con cesión de patentes; **AGPL**, copyleft: quien ofrezca una versión modificada como servicio publica sus cambios. **NOTICE**: archivo de avisos de terceros. **SPDX**: identificador de licencia (`MIT OR Apache-2.0`).
- Siglas: LLM modelo de lenguaje; OAuth login delegado; ToS términos de servicio; IPC comunicación entre procesos; CI integración continua; SDK kit para autores de extensiones; Dnn otra decisión; On opción; Cn criterio; Rn condición de revisión.
- **Puerta P**: chequeo que el repo pasa antes de hacerse público. **gitleaks**: escáner de secretos en git.

## Sombrero azul

**Pregunta.** ¿Dónde vive el código, quién lo ve, con qué licencia y cómo se atribuye a CPA, freellmapi y sus terceros?

**No decide (se asume):** ToS y cloaking: pregunta (b) de D01. Qué se reutiliza: D01 (motor `tierwarden` y `sync` sí; `cpa-plugin` no, solo su técnica de generación, D01:114). Copiar código de CPA: D05 (reimplementar leyendo es obra derivada: se atribuye). Credenciales y secretos: D09 (nunca en el repo). Fuentes del catálogo: D08 (regla vigente: `router-for-me/models`, sin licencia, no se redistribuye). Extensiones: D04 (procesos aparte con IPC tipado, D05:76).

**Buena respuesta:** (C1) cumple la MIT de CPA y freellmapi y las licencias que traen dentro; (C2) nunca publica secretos, datos de uso ni la postura de seguridad del usuario; (C3) reutiliza los crates de llm-tierbridge sin fricción; (C4) terceros pueden extender y contribuir con reglas claras; (C5) barato y reversible; (C6) no expone al usuario antes de resolver D01 (b).

## Sombrero blanco

- CPA: MIT, Luis Pater y Router-For.ME. freellmapi: MIT, Tashfeen Ahmed. La MIT solo exige conservar el aviso y permite sublicenciar (AX §1).
- freellmapi incrusta el prompt base de Codex CLI (22 KB), de origen **Apache-2.0**: copiarlo exige esa licencia (AX §2). Su feed de catálogo es de pago y la MIT no lo cubre; decisión vigente: ni consumirlo ni redistribuirlo (`llm-tierbridge/docs/freellmapi-into-cpa.md:104-106`).
- CPA lleva en código identificadores de cliente OAuth y al menos un secreto de cliente (Antigravity, tipo `GOCSPX-`). Un identificador de app instalada no es secreto, pero usarlo es presentarse como esa app (AX §2).
- llm-tierbridge (público, MIT, un solo autor) ya tiene un crate `tierwarden`: el núcleo del motor (4.8 k líneas, `publish = false`). El nombre está libre en crates.io (AX §3).
- tierwarden: 7 commits locales, sin remoto ni LICENSE. `discovery/live-usage.md` (uso real) está en la historia desde `f7699dd` y 6 archivos de `specs/` lo citan; su línea 339 describe la postura de seguridad del usuario (claves débiles, interfaces expuestas). gitleaks: 0 hallazgos en historia y árbol (AX §4).
- Dependencias de los crates reutilizados: 192 paquetes; fuera de la lista prevista solo CDLA-Permissive-2.0 (`webpki-roots`, vía `ureq` de `sync`) y MIT-0 (solo pruebas) (AX §5).
- GitHub: sin escaneo de secretos en el repo privado del usuario; en el público, escaneo y protección de push activos (AX §8).
- **Desconocido:** si el usuario quiere comunidad o solo uso propio.

## Sombrero rojo

- Publicar algo que imita clientes oficiales antes de los ToS me pone nervioso.
- «Código público, datos privados» ya le funciona al usuario.
- tierwarden dentro de llm-tierbridge huele a cajón de sastre.

## Sombrero amarillo

- **O1 público ya, MIT:** cero fricción, como los proyectos de origen.
- **O2 privado ahora, `MIT OR Apache-2.0`, público tras P:** licencia definitiva desde el primer commit; Apache añade patentes y es la norma en Rust. El motor ya es público en llm-tierbridge: la fase privada solo protege `specs/`, datos y ejecutores de (b).
- **O3 dentro de llm-tierbridge:** un solo workspace; los crates ya están ahí.
- **O4 privado sin licencia abierta:** control total.

## Sombrero negro

- **O1:** publica antes de (b) y obliga a hacer toda la limpieza antes del primer push; lo que entra en una historia pública no se retira.
- **O2:** dos archivos de licencia; P puede olvidarse (mitigación: tarjeta del tablero); sin protección en el servidor mientras sea privado (mitigación: hook local de gitleaks desde el primer commit); la historia nueva de P pierde el rastro de las decisiones (mitigación: archivarla en `tierwarden-data`).
- **O3:** mezcla el catálogo con el gateway; nace público sin puerta.
- **O4:** nadie externo puede usarlo ni extenderlo; cambiar de idea obliga a relicenciar.
- **Todas:** sin credenciales de cliente OAuth en el repo, cada usuario, él incluido, configura las suyas para los proveedores «según (b)» (Codex y Antigravity nativos); copiar el prompt de Codex o el feed sin cumplir sus términos.

## Sombrero verde

- **O5 fork de CPA:** descartada; no hay código común y un fork de repo público no puede ser privado.
- **O6 AGPL-3.0:** no alcanza a extensiones en otro proceso (D05), así que no frena a sus autores; su coste recae en quien ofrezca un tierwarden modificado como servicio o enlace el núcleo como biblioteca. Solo compensa si el usuario quiere impedir forks cerrados como servicio (desconocido).
- **O7 repo privado `tierwarden-data`** para uso real, evidencias crudas e historia privada. Se suma a O2.
- **O8 higiene:** `cargo deny` en CI con la lista real de licencias, cabecera SPDX por archivo y hook de gitleaks. Se suma a O2.
- **O9 contrato permisivo:** el crate de contrato o SDK que enlazan las extensiones (sucesor de `tierbridge-ipc`) es `MIT OR Apache-2.0` sea cual sea la licencia del núcleo. Se suma a O2 (y a O6).

## Cierre

**Comparación** (✔ cumple, ~ parcial, ✘ no; Cn del azul; AX §6).

| Opción | C1 | C2 | C3 | C4 | C6 | Coste h (C5) | Riesgo principal |
|---|---|---|---|---|---|---|---|
| O1 público ya, MIT | ✔ | ~ prisa | ✔ | ✔ | ✘ | 5 ya | exponer antes de (b) |
| **O2 privado, `MIT OR Apache-2.0`, público tras P** | ✔ | ✔ | ✔ | ✔ | ✔ | 3 + 3 en P | P se queda sin hacer |
| O3 dentro de llm-tierbridge | ✔ | ✘ | ✔ | ~ | ✘ | 5 ya | acoplamiento; público heredado |
| O4 privado sin licencia | ✔ | ✔ | ~ | ✘ | ✔ | 0.5 | relicenciar si cambia de idea |
| O6 AGPL-3.0, público tras P | ✔ | ✔ | ~ | ~ | ✔ | 3 + 3 en P | frena el núcleo como biblioteca |

**Propuesta: O2 con O7, O8 y O9.** Repo `blyzer/tierwarden` privado con `LICENSE-MIT`, `LICENSE-APACHE` y `NOTICE` (avisos MIT de CPA, freellmapi y lo que se mueva de llm-tierbridge; la línea de `cpa-plugin` solo si se mueve). El crate `tierwarden` de llm-tierbridge entra como semilla, se relicencia (autor único) y se retira de allí para no tener dos; no se publica en crates.io hasta una versión usable. Secretos de cliente OAuth nunca en el árbol; identificadores solo si (b) aprueba los nativos. Al pasar P se publica con **historia nueva** (un commit raíz del árbol limpio), no con `filter-repo`; en `specs/` solo quedan porcentajes redondeados que justifican decisiones; el resto, a `tierwarden-data` (AX §4-§5).

**Por qué gana O2.** Es la única que cumple los seis criterios. La licencia es correcta desde el primer commit: abrir solo cambia la visibilidad. No expone nada que dependa de (b) ni de los datos del usuario, y cuesta 1 h más que O1 cuando O1 hace su propia limpieza. O9 protege a los autores de extensiones.

**Revisar si:** (R1) (b) sin cloaking y sin datos ⇒ adelantar P; (R2) D05 copia código literal de CPA ⇒ aviso de origen por archivo; (R3) hace falta el prompt de Codex ⇒ Apache §4 o leerlo del cliente instalado; (R4) el usuario quiere cerrar o vender ⇒ O4; (R5) primer contribuidor externo ⇒ firma de origen por commit (DCO); (R6) `tierwarden` tomado en crates.io ⇒ renombrar; (R7) impedir forks cerrados como servicio ⇒ O6 en el núcleo, con O9.

**Pregunta al usuario:** ¿cómo quieres publicar tierwarden?

1. Público ya, MIT, como llm-tierbridge.
2. **(Recomendada)** Privado al principio con licencia MIT o Apache-2.0 desde el primer día, y público tras un chequeo: sin secretos, sin tus datos de uso ni de seguridad, historia nueva y términos de servicio resueltos.
3. Dentro de llm-tierbridge.
4. Privado para siempre, sin licencia.

## Revisión 1

Elefante (11-20 resumen 1-10: misma respuesta que n−10). Pez dorado: sin objeciones.

1. Aceptada. Historia nueva en P (6 archivos citan el uso); la privada, a `tierwarden-data`; regla de cifras en AX §4.
2. Aceptada. C2 y P incluyen «postura de seguridad del usuario», con revisión manual (AX §4-§5).
3. Aceptada. La línea `cpa-plugin` del `NOTICE` y AX §3 quedan condicionadas a moverlo (D01:114).
4. Aceptada (`f317139`, MIT, `publish = false`). Entra como semilla y se retira de llm-tierbridge; crates.io sin reserva (R6).
5. Aceptada. Sin `cargo-deny` instalado, `cargo metadata` da CDLA-Permissive-2.0 y MIT-0, ya en `deny.toml` (AX §5).
6. Aceptada y verificada (`security_and_analysis: null` en el privado). Hook gitleaks desde el primer commit; protección de push al abrir (AX §8).
7. Aceptada. O1 suma su limpieza: 5 h frente a 6 h de O2; diferencia 1 h (AX §6).
8. Aceptada. O6 reescrito para extensiones fuera de proceso; O9 fija el contrato permisivo.
9. Aceptada. Identificadores según (b), secretos nunca; cada usuario configura su cliente OAuth (negro, propuesta).
10. Aceptada. Cita unificada en 104-106; `router-for-me/models` pasa a supuesto de D08.

## Decisión del usuario (2026-11-27)

Opción 1: público ya, licencia MIT, como llm-tierbridge. Las objeciones abiertas de la ronda 2 pasan como tareas.
