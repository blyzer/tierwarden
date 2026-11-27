# Anexo de D07 — Evidencia, cifras y bocetos

Respalda `specs/decisions/D07-persistencia.md`. Los bocetos de §4 y §6 no son vinculantes: nombres de crates, tablas y mensajes los fija la implementación, y lo que tocan D02, D04, D06 y D09 queda abierto. Nada de este anexo se obtuvo contra el CPA vivo de `:8317`: solo lectura de código fuente, `stat` de archivos y medidas en archivos temporales propios.

## §1. Hechos de código

**CLIProxyAPI, repo fuente `~/repositories/CLIProxyAPI`** (no el proceso vivo). Comprobado en `47f18e4d` y de nuevo en `38fe9295` (HEAD el 2026-11-27).

- `sdk/auth/filestore.go:140` (`FileTokenStore.Save`): si el archivo existe y el JSON cambió, `os.OpenFile(path, os.O_WRONLY|os.O_TRUNC, 0o600)` y escribe encima; si no existe, `os.WriteFile(path, raw, 0o600)` (:152). Sin temporal, sin `fsync`, sin renombrado: una caída a mitad deja la credencial truncada o vacía. Los tokens van en claro (`json.Marshal(auth.Metadata)`).
- **Diario de refresco de Codex** (`internal/auth/codex/`):
  - `refresh_journal.go:20-24`: «RefreshJournal records consumption before sending a refresh grant. Claims never expire: an absent response is not evidence that the provider did not rotate it. Implementations must atomically create claims in the authoritative store, not a disposable local mirror. Receipts contain credentials and require the same protection as the credential store.»
  - `refresh_journal.go:130-131`: una reclamación incompleta no se vuelve a reclamar nunca, ni tras una caída.
  - `refresh_journal_file.go:14-16`: el diario vive fuera de los JSON de credencial «so watcher reloads and credential replacement cannot erase unresolved outcomes». Reclamar = `os.Mkdir` atómico de `.codex-refresh/<sha256>` y `fsync` de los directorios (:30-50); el recibo se escribe en temporal, `Sync()` y `Rename` a `receipt` (:76-105).
  - `openai_auth.go:386-388`: códigos de error `refresh_token_reused` y `refresh_token_invalidated`. Es decir, el refresh token es de un solo uso: reenviar uno ya canjeado invalida la sesión y obliga a repetir el login.
  - Hoy hay 2,045 entradas en `.codex-refresh/` (LU:59) para 2 credenciales de Codex (LU:305): las reclamaciones no se compactan.
  - Implementaciones alternativas del mismo diario: Postgres y objeto (`internal/store/postgres_refresh_journal.go`, `object_refresh_journal.go`).
- `internal/kvstore/types.go:1-2`: KV local sobre bbolt con TTL; `go.mod` trae `bbolt`, `pgx/v5`, `go-redis/v9`.
- `internal/config/config.go:107-108`: `SaveCooldownStatus` persiste los cooldowns junto a los archivos de credencial; `parse.go:73` lo pone a `false` por defecto (CC:174).
- Almacenes de tokens alternativos: `internal/store/{gitstore,postgresstore,objectstore}` (CC:29), elegidos en `main.go:643-649` (CC:213).
- Las claves de Anthropic (`claude`) van en la config, no en archivos de credencial (LU:61): el importador de tierwarden debe leer las dos fuentes.

**freellmapi** (FE).

- Un archivo `data/freeapi.db` o `FREEAPI_DB_PATH`; WAL, `foreign_keys = ON`, `busy_timeout = 5000` (FE:324-325); driver `better-sqlite3`.
- Claves cifradas con `aes-256-gcm` (`server/src/lib/crypto.ts`), clave maestra en `ENCRYPTION_KEY`; columnas `encrypted_key`, `iv`, `auth_tag` (FE:199); rotación de clave con un script (FE:202).
- 56 migraciones: `20260101_000000_legacy_baseline` y 55 incrementales hasta `20261124_000001_oidc_identities` (FE:328). 21 tablas listadas en FE §5.2 (FE:330-353), entre ellas `requests`, `request_attempts`, `request_hourly`, `key_monthly_usage`, `model_monthly_usage`, `rate_limit_usage`, `rate_limit_cooldowns`.
- Ciclo de vida de datos en código propio: `request-retention.ts` (440 líneas) y `backups.ts` (654) (FE:287). `rate_limit_usage` se poda a 1 día como mucho una vez por minuto (FE:138).

**llm-tierbridge** (`~/repositories/llm-tierbridge` @ `f317139`).

- `crates/tierwarden/src/persist.rs:1-4`: contadores en JSON, escritura atómica (temporal y renombrado, 0600), como mucho una vez por `SAVE_INTERVAL` tras un cambio y en `Persister::flush` (SIGTERM, apagado); compatible con el `state.json` v1 del plugin Go.
- `persist.rs:30`: `SAVE_INTERVAL = 1 s`, que también acota lo perdido sin gancho de apagado.
- `persist.rs:23-25`: un cooldown leído del archivo se acota a 30 días (defensa ante archivo manipulado). Conviene conservarlo en la carga desde SQLite.
- `persist.rs:447-473` (`write_atomic`): `mode(0o600)`, `sync_all()`, `rename`. Mismo patrón en `crates/catalog/src/output.rs` y `omp_models_yml.rs`. Falta el `fsync` del directorio y `F_FULLFSYNC`.
- Probado en vivo: `state.json` 0600 escrito y recargado tras reinicio (TF:54, TF:128).

## §2. Micro-medidas (esta máquina, macOS, SQLite 3.54.1 del intérprete Python)

Primera serie, archivo en `/tmp`:

| Operación | Resultado |
|---|---|
| SQLite WAL, `synchronous=NORMAL`, 1 transacción por inserción (5,000) | 49,344/s, 20 µs por transacción |
| Igual, 5,000 inserciones en 1 transacción | 949,517/s |
| SQLite WAL, `synchronous=FULL`, 1 transacción por inserción (1,000) | 19,976/s, 50 µs |
| JSON de 35 KiB: temporal, escribir, `fsync`, renombrar (300 veces) | 1.07 ms por escritura |

Segunda serie, archivo bajo `~/Library/Caches` (volumen del usuario, donde vivirá tierwarden):

| Operación | Resultado |
|---|---|
| JSON de 35 KiB: temporal, `fsync`, renombrar (200) | 5.6 ms |
| Igual con `fcntl(F_FULLFSYNC)` en vez de `fsync` (100) | 14.7 ms |
| SQLite WAL, `synchronous=NORMAL`, 1 inserción por transacción (500) | 25.6 µs |
| SQLite WAL, `synchronous=FULL` + `PRAGMA fullfsync=1` + `checkpoint_fullfsync=1` (500) | 6.5 ms |

Lectura:

- En macOS `fsync` no fuerza el vaciado de la caché del disco; solo `F_FULLFSYNC` lo hace (en SQLite, `PRAGMA fullfsync`). Con `fsync` se mide durabilidad ante caída del proceso, no ante corte de luz.
- Credenciales: un refresco cada varias horas por credencial; 15 ms por escritura es irrelevante, así que el almacén de credenciales usa siempre `F_FULLFSYNC`.
- Base: con lotes de 1 s, incluso el modo más duradero cuesta 6.5 ms por segundo en el hilo escritor (fuera del camino crítico). Por defecto `NORMAL` (se pierde como mucho el último lote ante corte de luz); la condición de revisión 5 activa el modo duradero.
- Carga real a comparar: 0.14 peticiones/s de media (85,146 líneas en 7 días, LU:70) y 3,953 eventos de inferencia en 7 días (LU:126). Cualquier opción tiene varios órdenes de magnitud de margen.
- No se midió desde Rust (`rusqlite`); se espera igual o mejor, porque domina el coste de SQLite y del sistema de archivos.

## §3. Almacenes que existen hoy (solo `stat`, sin leer contenido)

| Archivo | Dueño | Tamaño |
|---|---|---|
| `~/Library/Application Support/com.cpa.gui/usage-records/usage.db` | GUI EasyCLIProxyAPI (uso de CPA) | 60.6 MB |
| `~/.cli-proxy-api/usage-report.sqlite` | informe de uso de CPA | 11.7 MB |
| `~/.cli-proxy-api/plugins/codex-token-usage/usage.db` | plugin | 18.1 MB |
| `~/.cli-proxy-api/plugins/usage-statistics/usage.db` | plugin | 10.1 MB |
| `~/Library/Application Support/com.cpa.gui/agent-usage/agent_usage.db` | GUI (logs de agentes, no del gateway, LU:124) | 27.7 MB |
| `~/Library/Application Support/com.cpa.gui/oauth/kv.db` | CPA, bbolt | 0.5 MB |
| `~/.omniroute/storage.sqlite` (+ `-wal`, `-shm`) | OmniRoute | 69.1 MB |
| `~/Library/Application Support/FreeLLMAPI/freeapi.db` | freellmapi | 3.2 MB |

Cuatro bases guardan el uso de CPA.

**Crecimiento estimado.** La base de la GUI tiene 42,682 eventos desde 2026-09-10 (LU:14): unos 1.42 KB por evento con índices (60.6 MB / 42,682). Con el ritmo de la ventana (3,953 / 7 ≈ 565 eventos al día): ≈ 0.8 MB al día, ≈ 22 MB para el piso de D01 (4 ventanas, 28 días) y ≈ 290 MB al año sin borrar nada. El resumen horario añade poco (filas = horas × combinaciones activas de proveedor, modelo y credencial). Es una estimación: el esquema de tierwarden será otro. La condición de revisión 4 (1 GB) quedaría a unos 3.5 años sin retención.

## §4. Inventario por clase de dato y dónde va en C

| Clase | Quién la escribe | Quién la lee | Medio en C |
|---|---|---|---|
| Config | usuario, API de gestión (D02) | núcleo al arrancar y al cambiar | archivo, recarga por watcher |
| Credenciales (tokens OAuth propios, claves) | núcleo: login, refresco (pedido por el ejecutor vía IPC), importación | núcleo; el ejecutor recibe el token por IPC | un archivo por credencial, 0600, `F_FULLFSYNC`; cifrado: D09 |
| Diario de refresco OAuth | núcleo, antes y después de cada canje | núcleo al arrancar | mismo almacén que las credenciales (el recibo lleva tokens) |
| Importación desde CPA | nadie (solo lectura) | importador | auth-dir y config de CPA, sin tocarlos |
| Estado del motor (cooldowns, ventanas rpm/rpd/tpm, cuotas aprendidas de `429`, mensual, presupuesto) | planificador (D06) en memoria; el hilo escritor copia | núcleo al arrancar | SQLite |
| Eventos de uso e intentos (con id de traza, superficie, ruta nativa/Legacy) | núcleo; ejecutores vía IPC | gestión y canal de uso (D02), `xtask coverage` | SQLite |
| Resumen horario | hilo escritor | gestión, analítica, regla de apagado | SQLite |
| Estado de extensiones | extensión vía IPC (D04) | la misma extensión | SQLite, espacio propio por extensión |
| Afinidad de sesión y sesiones de WS | núcleo | núcleo | memoria; si D05 R4 pide almacén de sesión, tabla con caducidad |
| Catálogo de modelos | sync de llm-tierbridge | núcleo | archivos (supuesto de D08) |
| Logs y capturas G12 | núcleo | personas | archivos rotados, 0600; retención: D09 |

**De dónde salen los criterios** (D01 y su anexo): G6 «evento de uso por petición y estado persistente»; G7 «recarga en caliente sin cortar streams»; G10 canal de uso para la GUI; C5 un dueño por credencial OAuth y login propio; el manifiesto une la base de uso de CPA y el almacén de tierwarden por id de traza (`X-CPA-TRACE-ID`, LU:323); la regla de apagado mide, por ventana, la parte de éxitos servida por Legacy y por par (superficie, proveedor) durante 4 ventanas seguidas.

## §5. Coste estimado (semanas-persona, una persona, juicio del autor)

- **A:** 1. Escritor atómico ya escrito en tierbridge; falta un JSONL de uso con rotación. Analítica, manifiesto y regla de apagado quedan como scripts sobre JSONL.
- **B:** 2. Esquema, migraciones, hilo escritor, credenciales y diario en tablas, recarga por API y un importador desde CPA.
- **C:** 2. Esquema, migraciones e hilo escritor como B; las credenciales reutilizan el escritor atómico de tierbridge (más `F_FULLFSYNC` y `fsync` del directorio) y el watcher que G7 exige igualmente; se añaden diario de refresco y reconciliación de ids huérfanos.
- **D:** 1.5. Reutiliza `persist.rs` tal cual; SQLite solo para uso; hay que conciliar gasto en memoria, `state.json` y eventos tras cada caída.
- **E:** 4. Formato de segmentos, compactación, reconstrucción al arrancar y exportación analítica.
- **F:** 2. redb para estado y JSONL para uso; la analítica, como en A.

El diario de refresco cuesta lo mismo en todas las opciones; no cambia el orden.

## §6. Boceto de C (no vinculante)

**Esquema de partida** (columnas inspiradas en FE §5.2):

```sql
CREATE TABLE cooldown (cred_id TEXT, model TEXT, until_ms INTEGER, reason TEXT, set_ms INTEGER, PRIMARY KEY (cred_id, model));
CREATE TABLE window_usage (cred_id TEXT, model TEXT, kind TEXT, bucket_ms INTEGER, amount INTEGER, PRIMARY KEY (cred_id, model, kind, bucket_ms));
CREATE TABLE learned_limit (cred_id TEXT, model TEXT, kind TEXT, value INTEGER, source TEXT, seen_ms INTEGER, PRIMARY KEY (cred_id, model, kind));
CREATE TABLE monthly_usage (scope TEXT, scope_id TEXT, month TEXT, requests INTEGER, tokens INTEGER, cost_micro INTEGER, PRIMARY KEY (scope, scope_id, month));
CREATE TABLE usage_event (id INTEGER PRIMARY KEY, ts_ms INTEGER, trace_id TEXT, client TEXT, surface TEXT, route TEXT CHECK (route IN ('native','legacy')), provider TEXT, cred_id TEXT, model TEXT, served_model TEXT, status INTEGER, tin INTEGER, tout INTEGER, ttft_ms INTEGER, latency_ms INTEGER, failure TEXT);
CREATE INDEX usage_event_ts ON usage_event (ts_ms);
CREATE TABLE usage_attempt (event_id INTEGER REFERENCES usage_event(id) ON DELETE CASCADE, n INTEGER, provider TEXT, cred_id TEXT, model TEXT, status INTEGER, latency_ms INTEGER);
CREATE TABLE usage_hourly (hour_ms INTEGER, surface TEXT, route TEXT, provider TEXT, model TEXT, cred_id TEXT, requests INTEGER, failures INTEGER, tin INTEGER, tout INTEGER, cost_micro INTEGER, PRIMARY KEY (hour_ms, surface, route, provider, model, cred_id));
CREATE TABLE ext_kv (ext TEXT, key TEXT, value BLOB, expires_ms INTEGER, PRIMARY KEY (ext, key));
```

`cred_id` es un id estable asignado al crear o importar la credencial y guardado en su archivo (no el secreto ni su hash). Al arrancar y en cada recarga del almacén se marcan huérfanas las filas cuyo `cred_id` ya no existe: su estado operativo se borra pasado un plazo; el histórico de uso se conserva.

**Regla de apagado de D01 sobre el resumen** (ejemplo):

```sql
-- parte de todos los éxitos de la ventana que sirve Legacy, por par (superficie, proveedor); D01 pide <1 % por par y <2 % en total
SELECT surface, provider,
       SUM(CASE WHEN route = 'legacy' THEN requests - failures ELSE 0 END) * 1.0
         / (SELECT SUM(requests - failures) FROM usage_hourly WHERE hour_ms >= :w0 AND hour_ms < :w1) AS legacy_share
FROM usage_hourly WHERE hour_ms >= :w0 AND hour_ms < :w1
GROUP BY surface, provider ORDER BY legacy_share DESC;
```

**Almacén de credenciales y diario** (forma del contrato; el medio puede cambiar por D09):

```rust
trait CredentialStore {
    fn load_all(&self) -> Result<Vec<Credential>>;          // arranque y recarga
    fn put(&self, c: &Credential) -> Result<()>;            // atómico + F_FULLFSYNC + fsync del directorio
    fn claim_refresh(&self, cred: &CredId, rt_digest: &[u8; 32]) -> Result<Claim>; // duradero antes de enviar
    fn complete_refresh(&self, claim: Claim, new: &Credential) -> Result<()>;       // recibo y credencial nueva
    fn compact(&self) -> Result<usize>;                     // borra reclamaciones con recibo ya aplicado
}
```

Secuencia de un refresco con el ejecutor en proceso aparte: (1) el ejecutor pide por IPC «refresca `cred_id`»; (2) el núcleo hace `claim_refresh` y espera a que sea duradera (≈ 15 ms); (3) entrega el refresh token al ejecutor, que lo canjea; (4) el ejecutor devuelve el resultado por IPC; (5) el núcleo hace `complete_refresh` y solo entonces publica el token nuevo. Si el ejecutor muere entre (3) y (4), la reclamación queda abierta y no se reintenta con el mismo token (regla de CPA, §1): se marca la credencial como «requiere login». A diferencia de CPA, las reclamaciones completadas se compactan cuando la credencial nueva ya es duradera, así el directorio no crece sin límite.

**Hilo escritor de la base** (forma en Rust; `rusqlite` con SQLite embebido es la opción obvia por ser síncrono y vivir en su hilo; la elección de crate no cambia la decisión):

```rust
enum Write { Event(UsageEvent), Cooldown(CooldownRow), Counters(CounterDelta), Ext(ExtWrite), Flush(oneshot::Sender<()>) }

fn writer(rx: Receiver<Write>, db: Connection) {
    loop {
        let first = match rx.recv_timeout(Duration::from_secs(1)) { Ok(w) => w, Err(_) => continue };
        let tx = db.transaction();                      // un lote = una transacción: contadores y eventos juntos
        for w in std::iter::once(first).chain(rx.try_iter().take(1024)) { apply(&tx, w) }
        tx.commit();
    }
}
```

El camino crítico solo hace `try_send` a un canal acotado; si está lleno, cuenta un evento descartado (métrica visible en salud) y no bloquea la petición. Los contadores autoritativos viven en memoria y la base es su copia duradera, como en tierbridge. Lectores externos (API de gestión si corre aparte, `cargo xtask coverage`) abren con `mode=ro`; en WAL no frenan al escritor.

**Importación desde tierbridge (opcional).** Si el plugin de tierbridge está en uso al pasar a tierwarden, un importador de un solo uso lee su `state.json` v1 y siembra cooldowns y contadores, con el tope de 30 días de `persist.rs:23-25`.

**Pruebas que fijan el contrato:** (1) `kill -9` con escrituras en curso y rearranque: la base abre, contadores y eventos cuadran y como mucho falta el último lote; (2) un archivo de credencial nunca queda truncado con caída simulada entre escritura y renombrado; (3) muerte del ejecutor entre canje y respuesta: no se reenvía el mismo refresh token; (4) migración desde la base de la versión anterior (golden); (5) ninguna clave de config ni ningún secreto se lee o escribe en la base (test que recorre el esquema y busca columnas prohibidas).

## §7. Detalle de la revisión 1

### §7.1 Durabilidad del token rotado

- Medido en §2: `fsync` 1-6 ms; `fcntl(F_FULLFSYNC)` 14.7 ms. Solo el segundo sobrevive a un corte de luz en macOS (§2, notas).
- C escribe cada credencial así: archivo temporal en el mismo directorio → `write` → `fcntl(F_FULLFSYNC)` → `rename` → `F_FULLFSYNC` del directorio. Con esto el token rotado sobrevive a `kill -9` y a un corte de luz. Cualquier opción que use `fsync` a secas (hoy `persist.rs` de tierbridge, §1) puede perderlo.

### §7.2 Escrituras de credenciales y refresco

- El almacén de credenciales no pasa por el canal del hilo escritor de la base: tiene su propia tarea en el núcleo, que confirma al que pide (`oneshot`) solo tras el `F_FULLFSYNC`.
- Coste de disco de un refresco: reclamación ≈15 ms + credencial nueva ≈15 ms ≈ 30 ms; la red del proveedor domina.
- Refresco proactivo (boceto no vinculante): cuando falta menos de un margen (p. ej. 5 min) para caducar, en segundo plano. Caso residual: el equipo estuvo suspendido y el token caducó. El planificador (D06) elige otra credencial válida; si no hay, la petición espera al refresco. Es la única entrada de disco al camino crítico y ocurre como mucho una vez por credencial y caducidad.

### §7.3 Pérdida aceptada ante `kill -9`

- Ritmo de LU: 3,953 eventos / 7 días ≈ 565 al día ≈ 0.0065 por segundo. Un lote de 1 s pierde de media menos de 0.01 eventos; con 100 veces la carga, menos de 1. LU no da el pico por segundo: una ráfaga de omp puede perder unos pocos eventos.
- Efecto: contadores rpm/rpd/tpm, mensual y presupuesto se quedan cortos en ese segundo. No divergen de los eventos porque van en la misma transacción.
- Por qué se acepta: confirmar cada evento antes de responder mete disco en el camino crítico, contra (5). Si D06 necesita un límite estricto, condición 5: `synchronous=FULL` con `fullfsync`, 6.5 ms por lote, en el hilo escritor (§2).
- Un apagado ordenado (SIGTERM) vacía el lote pendiente: no pierde nada.

### §7.4 Estados del diario de refresco

| Estado tras reclamar | Señal | Acción | Credencial |
|---|---|---|---|
| Éxito | respuesta con tokens | recibo; credencial nueva duradera; se publica; se compacta | sigue activa |
| Rechazo definitivo | `refresh_token_reused`, `refresh_token_invalidated`, `invalid_grant` | recibo de fallo | «requiere login» |
| No enviado | error de conexión antes de escribir la petición | se libera la reclamación; reintento con espera exponencial | activa con el token actual |
| Desconocido | timeout tras enviar, ejecutor muerto, caída del núcleo | no se reenvía el mismo refresh token (regla de CPA, §1) | «requiere login» |

- Solo se bloquea la credencial afectada; las demás siguen. «Requiere login» se ve en salud y en la API de gestión (D02).
- Compactar borra reclamación y recibo cuando la credencial nueva ya es duradera, pero guarda en el archivo de la credencial la huella (SHA-256) de los últimos refresh tokens gastados (p. ej. 16). Al cargar o restaurar una copia, un token cuya huella ya está gastada no se canjea: pasa a «requiere login». La huella no permite recuperar el token.

### §7.5 Importador desde CPA

- El auth-dir mezcla OAuth y claves (§1). El importador toma solo las entradas de clave y las claves de la config de CPA; ignora OAuth (D01: login propio).
- CPA reescribe truncando: un archivo puede leerse vacío o a medias. Si el JSON no es válido, se conserva la última copia buena y se reintenta con el siguiente evento del vigilante, con la misma espera de 150 ms que CPA (CC:197).
- Los archivos de CPA son de solo lectura, así que el id estable no se escribe en ellos: tierwarden asigna su propio id y guarda en su almacén un índice `ruta de origen + huella de la clave → id`. Si la clave cambia en CPA, la huella cambia y se actualiza la credencial con el mismo id.

### §7.6 Piso de retención

- Regla de apagado de D01: 4 ventanas seguidas de 7 días cada una, así que mientras CPA viva hay que conservar al menos 28 días de eventos.
- Con 1.42 KB por evento y 565 eventos al día (§3): ≈ 0.8 MB/día × 28 ≈ 22 MB. La condición 4 (1 GB) queda unas 45 veces por encima.

### §7.7 Tabla

- (2) y (5) se quitaron de la tabla porque todas las opciones pueden cumplirlos con el mismo contrato (archivo atómico con `F_FULLFSYNC`, o transacción `FULL` en B; cola acotada y un escritor).
- A y D pasan de «~» a «✘» en (1): contador y evento en medios distintos sin transacción común pueden divergir tras `kill -9`.
- B con cifrado por columnas (D09) cumpliría a medias (3): el lector ya no ve secretos en claro, pero gestión, manifiesto y copias necesitan la base que los contiene, y quien descifre necesita la clave. Además, una base dañada sigue obligando a repetir todos los logins. Por eso C sigue por delante; si D09 exige una base cifrada, la condición 1 lleva el almacén de credenciales a una base aparte con la misma interfaz, no a B.

### §7.8 Fallo de SQLite en el núcleo

- SQLite publica una batería de pruebas con cobertura completa de ramas (MC/DC) y se usa de forma masiva; un fallo de memoria suyo es raro, pero tumbaría el núcleo entero.
- Se acepta: con WAL la base queda íntegra tras una caída y se pierde a lo sumo el último lote (§7.3). Se supone que el lanzador del núcleo (launchd u otro; ciclo de vida fuera de D07) lo reinicia.
- Mitigación disponible si se observa un fallo (condición 6): mover el hilo escritor a un proceso aparte que recibe lotes por IPC (serde+postcard), o pasar a F (redb, Rust puro). Coste estimado: 1 semana-persona más.
