# D10 — Anexo de evidencia (repo, visibilidad, licencia, atribución)

Todo se obtuvo en solo lectura el 2026-11-27 sobre los clones locales de `~/repositories` y con `gh repo view`/`gh api` (lectura). No se tocó el CPA vivo (`:8317`). Ningún secreto se imprime: de las credenciales solo se citan rutas.

## §1 Licencias de origen

| Repo | Licencia | Titulares (línea de copyright tal cual) | Commit local |
|---|---|---|---|
| router-for-me/CLIProxyAPI | MIT (`LICENSE:1`) | `Copyright (c) 2025-2005.9 Luis Pater` / `Copyright (c) 2025.9-present Router-For.ME` (la errata «2005.9» es del original: se copia literal) | `38fe9295` (2026-11-25) |
| tashfeenahmed/freellmapi | MIT (`LICENSE:1`; `cli/package.json:5`) | `Copyright (c) 2026 Tashfeen Ahmed` | `0d64e07b` (2026-11-25) |
| router-for-me/Cli-Proxy-API-Management-Center | MIT | `Copyright (c) 2026 Router-For.ME` | `3866a168` |
| cheaper-inference/OmniRoute | MIT (según GitHub; clon local parcial) | — | `9671192` |

- Condición única de la MIT (`CLIProxyAPI/LICENSE:13-14`): «The above copyright notice and this permission notice shall be included in all copies or substantial portions of the Software». Permite sublicenciar, así que una obra derivada puede salir como `MIT OR Apache-2.0` o incluso cerrada, siempre que conserve esos avisos.
- Uso previsto de CPA: D05 anexo:327 «referencia y fuente de casos; no se importa código Go (`internal/` no es importable); atribución según D10». Reimplementar leyendo el código (unas 21 k líneas Go según D05:25) puede ser obra derivada; la postura prudente es atribuir siempre.
- `llm-tierbridge/crates/cpa-plugin`: los tipos Rust del cable replican `sdk/pluginapi/types.go` de CPA (pin `47f18e4d`, v8.1.7). `tests/golden/generator/make-host-types.sh` deriva una copia temporal de ese archivo que **no** se commitea (`tests/golden/README.md`); los goldens `host/*.json` son JSON serializado con esos structs. **Supuesto D01:114:** `cpa-plugin` no se reutiliza; solo su técnica de generar goldens desde la fuente. Mientras siga así, tierwarden no contiene esos tipos y no necesita atribuirlos; la línea del `NOTICE` (§5) se activa solo si el crate o sus goldens se mueven.

## §2 Terceros incrustados en los proyectos de origen

- **Prompt de Codex CLI** en freellmapi: `server/src/services/codex-base-instructions.ts` (22 020 bytes); la línea 8 cita su fuente en `openai/codex` (`codex-rs/models-manager`). `gh repo view openai/codex` → licencia `apache-2.0`. Si tierwarden lo copia: incluir `LICENSE-APACHE` de ese origen, conservar avisos y marcar cambios (Apache-2.0 §4). Alternativa sin copia: leerlo en ejecución del Codex instalado (decisión técnica, no de D10).
- **Prompt de Claude Code** en CPA: `internal/misc/claude_code_instructions.txt` (122 bytes, una frase). Texto mínimo, pero su origen es un producto propietario: no se copia como archivo; si hace falta, lo genera la configuración del ejecutor (D05/D01 b).
- **Credenciales de cliente OAuth de terceros** en CPA: `internal/auth/antigravity/constants.go`, `internal/misc/oauth.go` (líneas 29, 80, 93, 122 declaran identificadores de cliente), y usos en `internal/runtime/executor/antigravity_executor.go` y `internal/api/handlers/management/api_tools.go`. Valores no reproducidos. Clasificación por nombre de variable (sin valores): `antigravity/constants.go:6` `ClientID` y `:7` `ClientSecret`; `misc/oauth.go:29,122` `ClientID` y `:80,93` `client_id`. Valores con forma `GOCSPX-` aparecen en 3 archivos (`antigravity/constants.go`, `antigravity_executor.go`, `api_tools.go`).
  - **Identificador de cliente** de app instalada: público por diseño (cliente público, RFC 8252); no es secreto, pero usarlo es presentarse como la app de un tercero ⇒ entra en el árbol solo si D01 (b) aprueba esos proveedores como nativos.
  - **Secreto de cliente** (`GOCSPX-…`): aunque Google lo trate como no confidencial en apps instaladas, los escáneres lo marcan y su redistribución depende de los términos del tercero ⇒ nunca en el árbol (supuesto D09).
  - **Consecuencia:** un tierwarden público no trae credenciales de cliente OAuth. Cada usuario, él incluido, las configura en local (p. ej. importándolas en solo lectura de su config de CPA, D09) para Codex y Antigravity nativos («según (b)» de D01). La migración (D01) debe contar ese paso.
- **Feed de catálogo de freellmapi**: `GET {api.freellmapi.co}/v1/latest`, firmado (Ed25519), nivel `live` de pago (19 USD/año) o `monthly`; decisión vigente «no consumirlo ni redistribuirlo» (`llm-tierbridge/docs/freellmapi-into-cpa.md:104-106`). La MIT cubre el código y las 56 migraciones abiertas, no el feed.
- `router-for-me/models` no publica licencia: ya excluido en `llm-tierbridge/NOTICE:42-45`. **Supuesto para D08** (dueña del catálogo): mismo trato en tierwarden; D10 solo lo refleja en el `NOTICE`.

## §3 Precedentes del usuario y nombres

`gh repo view` (lectura):

| Repo | Visibilidad | Fork | Licencia |
|---|---|---|---|
| blyzer/llm-tierbridge | PUBLIC | no | MIT (`Cargo.toml:8`, todos los crates `license.workspace = true`) |
| blyzer/llm-tierbridge-data | PRIVATE | no | MIT |
| blyzer/tierbridge-console | PUBLIC | sí (de Cli-Proxy-API-Management-Center) | MIT |
| blyzer/tierwarden | no existe | — | — |

- `git shortlog` de llm-tierbridge: 33 commits, un único autor (blyzer) → el usuario puede relicenciar sus crates a `MIT OR Apache-2.0` sin pedir permiso a nadie. Crates: `catalog` (1.4 MB), `cli`, `cpa-plugin`, `tierbridge-ipc`, `tierwarden`.
- `llm-tierbridge/NOTICE`: atribuye models.dev, modelparams.dev, freellmapi (fixture en commit `0d64e07`), dsh-our-free-model y oh-my-pi, con el aviso MIT al final; menciona CLIProxyAPI solo para decir que sus listados no se redistribuyen (`NOTICE:47`). No atribuye los tipos de plugin de CPA: hueco de llm-tierbridge (se cierra allí); en tierwarden solo importa si `cpa-plugin` se mueve, contra el supuesto D01:114.
- **Crate `tierwarden` en llm-tierbridge:** creado en `f317139` («the engine core (router file, selector, accounting, persistence, analytics, views) and its IPC server»); 4 795 líneas `.rs`; `license.workspace = true` ⇒ MIT; `publish = false` en el workspace (`Cargo.toml:9`), así que **no** ocupa el nombre en crates.io. Ya es público en GitHub: no se puede ni hace falta retirarlo.
  - Plan: entra en el repo nuevo como semilla del motor (D01 lo cuenta reutilizable), relicenciado a `MIT OR Apache-2.0` por su autor único; en llm-tierbridge se elimina o se deja un puntero, para que no haya dos fuentes llamadas `tierwarden`. Su historia MIT anterior sigue pública: es código, no datos, y no forma parte de P.
  - crates.io: sin reserva previa (la política de uso de crates.io prohíbe ocupar nombres sin contenido); se publica con la primera versión usable. Si el nombre se pierde, R6: renombrar.
- tierwarden local: 7 commits (blyzer), sin remoto, sin `LICENSE`.
- crates.io (API pública, 2026-11-27): `tierwarden` → «crate does not exist»; `tierbridge` → igual.
- `blyzer` es cuenta de usuario (no organización).

## §4 Datos del usuario en `specs/` y en la historia

- **Patrones** contados con `grep -rEo … | wc -l` (sin mostrar coincidencias): correos, `sk-…`, `ya29.`, JWT `eyJ…`, `/Users/<nombre>`, `GOCSPX`, ids `*.apps.googleusercontent` → **0** en todos.
- **gitleaks 8.30.1** (`--redact`, solo se contó el número de hallazgos): 0 en la historia completa (7 commits) y 0 en el árbol de `specs/`.
- **Historia:** `specs/discovery/live-usage.md` (341 líneas, tráfico, credenciales por número, reinicios, clientes) entró en `f7699dd` y está en todas las revisiones posteriores. La citan 6 archivos: D01, D07, D10 y los anexos de D01, D05 y D10. Ningún escaneo por patrones lo detecta: no es secreto, es dato privado.
- **Postura de seguridad del usuario** (`live-usage.md:339`): retirada del texto público; se conserva solo en la copia privada.
- **Limpieza elegida: historia nueva.** En P se crea un commit raíz con el árbol ya limpio (`git checkout --orphan`) y se publica solo esa rama; la historia privada completa se empuja a `tierwarden-data`. Se descarta `git filter-repo`: habría que reescribir cifras repartidas en 6 archivos y en cada revisión, y un fallo deja el dato publicado para siempre.
- **Regla de cifras en `specs/` público:** quedan porcentajes redondeados y órdenes de magnitud que justifican una decisión («la mayoría de peticiones falla hoy»). Salen a `tierwarden-data`: recuentos por cuenta, proveedor o suscripción (qué contrata el usuario), nombres de clientes, puertos y hosts, rutas de credenciales y todo lo de postura de seguridad. `live-usage.md` entero se mueve; las decisiones lo citan como «dato privado en `tierwarden-data`».

## §5 Plantillas (boceto, no implementado)

**Cargo (workspace):** `license = "MIT OR Apache-2.0"`; cada crate `license.workspace = true`.

**Cabecera SPDX por archivo:** `// SPDX-License-Identifier: MIT OR Apache-2.0`.

**`NOTICE`** (raíz):

```
tierwarden
Copyright (c) 2026 blyzer. Licensed under MIT OR Apache-2.0 (LICENSE-MIT, LICENSE-APACHE).

Este proyecto reimplementa en Rust ideas, comportamiento y formatos de:
1. CLIProxyAPI (https://github.com/router-for-me/CLIProxyAPI)
   Copyright (c) 2025-2005.9 Luis Pater
   Copyright (c) 2025.9-present Router-For.ME
   Usado: traducción de protocolos, ejecutores y casos de prueba.
   [Solo si se mueve cpa-plugin o sus goldens: tipos del API de plugins (sdk/pluginapi/types.go).]
2. freellmapi (https://github.com/tashfeenahmed/freellmapi)
   Copyright (c) 2026 Tashfeen Ahmed
   Usado: ranking, cuotas por modelo, presupuesto, fallback; esquema de datos abierto. No incluye su feed de pago.
3. llm-tierbridge (crates reutilizados) y sus fuentes de datos: ver su NOTICE, que se conserva.
<texto íntegro del aviso de permiso MIT, aplicable a 1-3>
```

**`deny.toml`** (O8):

```toml
[licenses]
allow = ["MIT", "MIT-0", "Apache-2.0", "Apache-2.0 WITH LLVM-exception", "BSD-2-Clause", "BSD-3-Clause",
         "ISC", "Unicode-3.0", "Zlib", "CDLA-Permissive-2.0", "MPL-2.0"]
confidence-threshold = 0.9
```

`MPL-2.0` se permite como dependencia (copyleft por archivo, no contagia) pero no como licencia propia.

**Lista sacada de lo reutilizado.** `cargo-deny` no está instalado en la máquina (no se instaló nada); en su lugar, `cargo metadata --offline` sobre el workspace de llm-tierbridge (192 paquetes, todos los objetivos y dependencias de desarrollo, que `cargo deny` también revisa por defecto). Expresiones vistas: 107 `MIT OR Apache-2.0`, 26 `MIT`, 18 `Unicode-3.0`, 13 `Apache-2.0 OR MIT` y variantes con alternativas permitidas (`Unlicense OR MIT`, `Apache-2.0 OR BSL-1.0`, `MIT OR Apache-2.0 OR LGPL-2.1-or-later`…). Fuera de la lista original solo:

| Licencia | Paquete | Camino | Tipo |
|---|---|---|---|
| CDLA-Permissive-2.0 | `webpki-roots` 1.0.12 | `ureq` 3.5.2 → `tierbridge-cli` (`sync`) | normal |
| MIT-0 | `borrow-or-share` 0.2.4 | `fluent-uri` → `referencing` → `jsonschema` → `tierbridge-catalog` | desarrollo |

CDLA-Permissive-2.0 es permisiva (datos: el almacén de certificados de Mozilla) y MIT-0 es MIT sin cláusula de aviso; ambas se añaden. La condición de P sigue siendo `cargo deny check licenses` en verde en CI: la primera ejecución real confirma o amplía esta lista.

**Puerta P** (tarjeta del tablero, con dueño y fecha):

1. **Secretos:** hook local `pre-commit` de gitleaks desde el primer commit (sin protección en el servidor mientras sea privado, §8); antes de abrir, gitleaks sobre toda la historia en CI, limpio; al abrir, escaneo y protección de push activados.
2. **Historia nueva:** commit raíz del árbol limpio; la historia privada archivada en `tierwarden-data` (§4).
3. **Datos de uso:** `live-usage.md` y evidencias crudas en `tierwarden-data`; en `specs/` solo cifras según la regla de §4.
4. **Postura de seguridad del usuario:** revisión manual de entropía de claves, interfaces y puertos expuestos, red y TLS, rutas de credenciales: fuera o en términos genéricos.
5. **ToS:** pregunta (b) de D01 respondida.
6. **Licencias:** `NOTICE` completo (línea de `cpa-plugin` solo si se movió) y `cargo deny check licenses` en verde con la lista real.
7. **Terceros:** ningún secreto de cliente OAuth; identificadores solo si (b) aprobó los nativos (§2); ningún prompt de producto propietario.

## §6 Coste estimado (horas de una persona)

La limpieza (escaneo de historia, mover datos, revisión de cifras y postura, historia nueva) cuesta unas 3 h en cualquier opción que se haga pública; la diferencia es cuándo se paga.

| Opción | Ahora | Luego | Detalle |
|---|---|---|---|
| O1 | 2 + 3 = 5 | — | repo, LICENSE, NOTICE; limpieza completa antes del primer push y sin (b) |
| O2 | 3 | 3 en P | lo base de O1 + `LICENSE-APACHE`, `deny.toml` con la lista real, cabeceras SPDX, hook gitleaks; en P, la limpieza |
| O3 | 2 + 3 = 5 | — | mover al workspace de llm-tierbridge, ampliar su NOTICE y limpiar antes de empujar (el repo ya es público) |
| O4 | 0.5 | relicenciar si cambia | solo NOTICE |
| O6 | 3 | 3 en P | como O2 con LICENSE AGPL y revisión de compatibilidad |

O2 cuesta 6 h frente a 5 h de O1: 1 h de diferencia, a cambio de no publicar antes de (b).

## §7 Comandos usados (solo lectura)

```sh
head -4 CLIProxyAPI/LICENSE freellmapi/LICENSE llm-tierbridge/LICENSE
git -C <repo> remote -v; git -C <repo> log -1 --format='%h %ci'; git -C llm-tierbridge shortlog -sn HEAD
gh repo view <owner/repo> --json name,visibility,isFork,parent,licenseInfo
gh repo view openai/codex --json licenseInfo
curl -s https://crates.io/api/v1/crates/tierwarden
grep -rIl -E 'Apache License|SPDX-License-Identifier|GNU General' CLIProxyAPI freellmapi
grep -n -E 'ClientID|ClientSecret|client_id|client_secret' CLIProxyAPI/internal/misc/oauth.go | cut -d: -f1,2   # solo líneas
grep -rEo '<patrón>' tierwarden/specs | wc -l   # solo cuentas
git -C tierwarden log --oneline -- specs/discovery/live-usage.md
gitleaks git --redact --report-format json --report-path <tmp> tierwarden   # solo se contó len(), luego se borró
gitleaks dir --redact --report-format json --report-path <tmp> tierwarden/specs
grep -n -oE '[A-Za-z_]*(ClientID|ClientSecret|client_id|client_secret)[A-Za-z_]*' <archivos de CPA>   # solo nombres
cargo metadata --format-version 1 --offline   # en llm-tierbridge; licencias agrupadas por expresión
cargo tree --offline -i webpki-roots -e normal; cargo tree --offline -i borrow-or-share -e all --target all
gh api repos/blyzer/<repo> --jq '{visibility, security_and_analysis}'
```

## §8 Protección de secretos en GitHub

`gh api` (lectura, 2026-11-27):

| Repo | Visibilidad | `security_and_analysis` |
|---|---|---|
| blyzer/llm-tierbridge-data | privado | `null` (función no disponible) |
| blyzer/llm-tierbridge | público | `secret_scanning: enabled`, `secret_scanning_push_protection: enabled` |

Coincide con la documentación: escaneo de secretos y protección de push son gratuitos en repos públicos; en privados de cuenta personal requieren GitHub Secret Protection, de pago (https://docs.github.com/en/code-security/getting-started/github-security-features). Por eso la protección durante la fase privada es local (hook de gitleaks, instalado: 8.30.1) y la del servidor se activa al abrir (P paso 1).
