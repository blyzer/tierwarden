# F0: proxy `Legacy` en `:8318` (informe)

Estado: construido y probado; **no está en vivo**. omp sigue apuntando a CPA en `:8317`.

## Qué se construyó

- `tierwarden` escucha en `127.0.0.1:8318` y reenvía todo a CPA en `127.0.0.1:8317`: HTTP, SSE y WebSocket (túnel tras el `101`), byte a byte y sin buffer.
- Reintento solo si la conexión falla antes de enviar la petición (cada 250 ms, máximo 5 s). Después responde `503` o `429` con `Retry-After`. Una petición enviada nunca se repite.
- `--record <DIR>` (G12): graba cada intercambio con las credenciales tapadas en cabeceras, query, cuerpos, SSE y frames WS (incluidos los comprimidos). Directorio 0700, archivos 0600, prohibido dentro de un repo git, tope de 8 MiB por intercambio.
- `--inject-limit`: responde `429`/`503` sin tocar CPA, para la prueba U7 en vivo.
- Apagado ordenado con SIGTERM/SIGINT (vacía conexiones, máximo 30 s).

## Puertas

| Puerta | Resultado | Umbral |
|---|---|---|
| K0 byte a byte | 13 goldens HTTP/SSE y 22 sesiones WS idénticas en ambos sentidos; 1 intento por sesión; 0 credenciales en las capturas | idéntico; ≥20 sesiones WS |
| K2 TTFT extra p95 | **pasa sin grabación** (10/10 ejecuciones release, con pool a CPA y clientes con conexión persistente como omp): 1,8–3,0 ms (p50 0,16–0,42); con grabación 3,1–5,8 ms, falla 3/10; ruido directo contra directo 0,9–1,4 ms. Antes del pool: 5,8–7,2 ms, 0/5 (el 61 % de la CPU del proxy era abrir y cerrar conexiones TCP) | ≤5 ms |
| U7 límite | `503`/`429` con `Retry-After`; con `--inject-limit`, ≤2 ms sin contactar CPA | `Retry-After` real |
| Reinicio | tras SIGKILL, el proceso relanzado sirve en 30–40 ms; puerto ocupado ⇒ sale con 1 | reinicio automático |
| Vuelta atrás | 0,54–0,95 s (sobre un `models.yml` sintético) | ≤60 s |

K2 mide pares: una petición directa al upstream falso y otra por el proxy, lanzadas a la vez (cuál primero alterna de un par a otro), con 8 en vuelo escalonadas (media 7,9, muestreada cada ms) y 64 pares de calentamiento y 4 de enfriamiento descartados. La puerta es el p95 de las 1000 diferencias por par, no la resta de dos p95 medidos por separado. Con pares seguidos en vez de simultáneos, el ruido directo contra directo ya era de 7,8–11,8 ms p95 (build de desarrollo), por encima del umbral. Las cifras anteriores (1,9–2,9 ms; con grabación 4,4–4,6) restaban p95 en build de desarrollo; con ese método, el 2026-11-27 daba 6,3 ms (12,5 con grabación). TCP_NODELAY ya estaba en los sockets aceptados y de upstream del proxy; ponerlo también en el falso y en el cliente de prueba no cambió las cifras. El upstream falso mantiene la conexión abierta como CPA (keep-alive de Go). La CPU del proxy sale de la CPU del proceso en cada ejecución, menos la de la ejecución directo contra directo, entre los 1068 pares. Perfil con `sample` de macOS (release con símbolos, 10 s de la fase `Legacy`): el ~95 % de la CPU está en llamadas al sistema; `connect` es el 42 % de las muestras activas y abrir y cerrar conexiones (`connect`, `socket`, `setsockopt`, `accept`, `close`) el 61 %, frente al 27 % de E/S (`sendto`, `writev`, `recvfrom`). El análisis de cabeceras, la conservación de mayúsculas, el bombeo del cuerpo y la grabación quedan por debajo del umbral de 5 muestras. Un pool keep-alive hacia CPA se probó y se descartó: reutilizar una conexión que CPA cierra deja una petición ya enviada sin respuesta (502 en K0), y esa petición no se puede reintentar. Máquina cargada: load 6–13 en 10 núcleos.

Medición en vivo de solo lectura (`scripts/live-gates.sh --run`): CPA `/healthz` correcto; tierwarden no estaba arrancado. Conteo U7 de los últimos 7 días: 562 `model_change`, 49 por fallback.

## Cómo pasarlo a vivo (requiere aprobación del usuario)

1. `scripts/install-launchd.sh --apply` (agente `dev.tierwarden.proxy`, KeepAlive, logs en `~/Library/Logs/tierwarden`; binario en `dist/tierwarden`).
2. `scripts/live-gates.sh --run` para comparar `/v1/models` por ambos puertos.
3. `scripts/switch-omp.sh --apply`: copia de seguridad de `~/.omp/agent/models.yml` y cambio de las URLs locales `:8317` → `:8318`.
4. Vuelta atrás: `scripts/rollback.sh --apply` (o `--from-backup latest`).

## Riesgos abiertos

- K2 con grabación (`--record`) queda en el límite (falla 3 de 10). La grabación es opcional: F0 pasa a vivo sin ella, y se activa solo en ventanas cortas para capturar el corpus.
- K2 se midió con un upstream falso en una máquina con carga 6–13; falta confirmarlo en vivo.
- El reinicio se probó relanzando el binario, no con launchd real.
- tierwarden pasa a ser punto único para omp hasta la vuelta atrás; mitigado con KeepAlive y `rollback.sh`.

## Pendiente de F0

- Catálogo y export a omp (D01 §A4): traer `catalog` y `sync` de llm-tierbridge.
- El rol advisor queda fuera por decisión del usuario.

## Catálogo

Ensayo `tw-sync sync run --dry-run` (909fb6f) del 2026-11-27 sobre las entradas reales, solo lectura: copia temporal de `~/.omp/agent` (`models.yml`, `config.yml`, `cliproxyapi-models.json`) y clon temporal de `llm-tierbridge-data`; candidato revalidado con `tw-sync validate --config`.

| Medida | Antes | Después |
|---|---|---|
| Proveedores | 9 | 9 |
| Modelos en `models.yml` | 1103 | 1112 |
| easycliproxy | 983 | 993 (+14 −4) |
| dsh | 45 | 44 (+0 −1) |
| dg-ai-free, jarvis-free, kilo-free, omniroute, ovh-free, vercel, vireonix-free | 18, 9, 16, 19, 12, 0, 1 | sin cambios |
| Referencias de `config.yml` sin resolver (roles / fallback) | 0 / 2 | 0 / 2 |
| Avisos de cadena rota (entradas de `fallbackChains` sin resolver) | 2 | 2 (0 nuevas rotas) |
| Validación | — | OK (exit 0) |

- Referencias: 36 en `config.yml`, 10 contra proveedores gestionados (8 resuelven, 2 ya no resolvían antes), 26 externas.
- Fuentes: catálogo fusionado de 4385 modelos; models.dev +21 −9, omp-live:easycliproxy +34 −3, omp-live:dsh −1, el resto sin cambios.
- `~/.omp/agent/models.yml`: mtime y sha256 iguales antes y después; `config.yml` y el repo de datos, intactos.

### Traspaso del catálogo

Pasa el sincronizado diario de `dev.blyzer.llm-tierbridge.sync` (llm-tierbridge) a `dev.tierwarden.sync`
(`tw-sync`), con el mismo horario (06:00) y logs en `~/Library/Logs/tierwarden/`. Plantilla:
`ops/launchd/dev.tierwarden.sync.plist`; script: `scripts/catalog-cutover.sh` (dry-run por defecto);
pruebas: `scripts/test-cutover.sh` (HOME sintético, `launchctl` simulado, `tw-sync` real).

**Pasos de `--apply`**, en orden:
0. Comprobaciones sin tocar nada: el repo de datos es un clon limpio (`git status --porcelain` vacío) y su
   `origin` responde (`git ls-remote`); `cargo build --release -p tw-sync` y copia a `dist/tw-sync`. Si algo
   falla aquí, sale sin copia, sin binario instalado y con el job viejo cargado.
1. Copia `~/.omp/agent/models.yml` a `models.yml.pre-cutover-<UTC>-<pid>.bak` (0600); instala `dist/tw-sync`
   en `~/.local/bin/tw-sync` (`TW_INSTALL_DIR`; uno previo se aparta) y anota copia y binario en
   `~/Library/Application Support/tierwarden/cutover-state`.
2. `launchctl bootout gui/<uid>/dev.blyzer.llm-tierbridge.sync` (si estaba cargado).
3. En una copia TEMPORAL: `tw-sync sync apply --data-repo <repo> --models-yml <copia>` y
   `tw-sync validate --before models.yml --after <copia> --config config.yml` (parsea, no desaparece
   ningún proveedor, no hay menos modelos, las referencias de `modelRoles`/`fallbackChains` que resolvían
   siguen resolviendo).
4. Solo si valida: escribe el archivo vivo (atómico, conserva el modo), el wrapper
   `~/Library/Application Support/tierwarden/sync-launchd.sh` y el plist, y `launchctl bootstrap` del nuevo job.
5. Cualquier fallo desde el paso 1 (apply, validación, YAML, lint del plist, carga del job): restaura la copia,
   quita el binario instalado (o devuelve el previo), el wrapper y el plist, descarga el job nuevo si llegó a
   cargarse, recarga el de llm-tierbridge y sale con código distinto de cero y el motivo.

**Qué se reutiliza.** `tw-sync` usa el mismo repo de datos que tierbridge, leído del `--data-repo` del
wrapper viejo (`~/repositories/llm-tierbridge-data`: `sync-state.json` v1, `overrides/omp.yml`, remoto
`origin`), y la misma caché (`TW_CACHE_DIR=~/.cache/llm-tierbridge`, misma estructura `raw/`, `latest.json`).
No hay migración: los marcadores del bloque gestionado (`tierbridge-managed modelOverrides`) y las copias
`models.yml.tierbridge-*.bak` son los mismos. El wrapper nuevo copia el `PATH` y las variables `load_keychain`
del viejo y busca cada secreto en el servicio `tierwarden` y, si no está, en `llm-tierbridge`: no hace falta
crear entradas nuevas en el Keychain. Binario: el que instala `--apply` en `~/.local/bin/tw-sync`.

**Cómo revertir.** `scripts/catalog-cutover.sh --revert`: descarga `dev.tierwarden.sync`, borra su plist de
`~/Library/LaunchAgents`, su wrapper y el `tw-sync` que instaló `--apply` (o devuelve el previo), restaura la
copia anotada (o la `pre-cutover` más reciente) y recarga `dev.blyzer.llm-tierbridge.sync`. Los logs se quedan.

**Pruebas** (`scripts/test-cutover.sh`, 62/62; `cargo` simulado, `tw-sync` release real, repo de datos clonado de
un `origin` local): dry-run sin escrituras, compilación ni llamadas a `launchctl`; éxito (compila, `dist/`,
instala, wrapper apunta al binario instalado); `--revert` (quita plist, wrapper y binario, conserva logs); fallo
forzado de validación; fallo al cargar el job nuevo con un `tw-sync` previo (se devuelve); abortos sin tocar
nada por compilación fallida, repo sucio y `origin` inalcanzable; shellcheck limpio; sha256 del `models.yml`
real y `launchctl list` de tierbridge sin cambios.

**Riesgos.** El job nuevo ejecuta `sync run`, que empuja ramas y abre PRs en el mismo repo que el job viejo:
no deben correr los dos a la vez. `--apply` no se ha ejecutado contra el HOME real.
