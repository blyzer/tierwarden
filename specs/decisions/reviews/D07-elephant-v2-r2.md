# D07 — revisión elephant-v2, ronda 2

verdict: revise

e cita.

10. **Lanzador «supuesto».** El punto 6 y el AX §7.8 dan por hecho que el lanzador reiniciará el núcleo. D01, en su sombrero negro, ya pide un supervisor con reinicio automático: hay que citarlo para que deje de ser un supuesto suelto. Como el usuario valora el aislamiento ante caídas, la condición 6 debería tener también un disparador medible, por ejemplo «≥1 caída atribuible a SQLite en N semanas», en vez de solo «en uso real».

## Resumen

C sigue siendo una propuesta sensata y casi todas sus cifras están bien citadas: credenciales y diario en archivos aislados con `F_FULLFSYNC`, estado y uso en un SQLite con un solo escritor y vistas de solo lectura. Las respuestas a la ronda 1 son razonables. Pero la ronda 2 deja un error de hecho que invalida la garantía central del punto 5: con `synchronous=NORMAL` en WAL, un corte de luz no pierde «el último segundo» sino todo lo posterior al último checkpoint. Al ritmo real eso pueden ser días, y el modo duradero que lo arregla ya está medido y es barato. Además, la huella anti-reuso dentro del archivo de credencial repite el fallo que CPA evita guardando su diario aparte. El reparto del diario entre núcleo y ejecutor contradice el anexo de D05 sin reconciliarlo. Y el canal de uso de la GUI (G10) es una cola con protocolo Redis cuyos campos no cubre el esquema. Con esos cuatro puntos corregidos, y los menores sobre descartes, ids de claves de la config, presupuesto diario y citas, la decisión quedaría lista.

verdict: revise

## Objeciones

1. **Error de hecho sobre `synchronous=NORMAL`.** Afecta al glosario (línea 5), al punto 5, al AX §2 («Lectura») y al AX §7.3. En modo WAL con NORMAL, SQLite no sincroniza el WAL en cada commit, solo al hacer checkpoint. Un corte de luz puede deshacer todo lo confirmado desde el último checkpoint, no solo «la última transacción» o «el último segundo».
2. **La huella de los refresh tokens gastados no puede vivir en el archivo de la credencial** (punto 2 y AX §7.4). Contradice la lección de CPA que cita el AX §1 (`refresh_journal_file.go:14-16`): CPA guarda el diario aparte precisamente para que reemplazar la credencial no borre resultados pendientes.
3. **Contradice D05 sin reconciliarlo.** El anexo de D05 (línea 344) dice que «el estado de cada proveedor (… `.codex-refresh`) vive con su dueño», es decir, en el proceso `tw-exec-<id>`. Además, `Executor::refresh` está en el trait del ejecutor (línea 270). D07 pone la reclamación y el diario en el núcleo y deja al ejecutor solo el canje.
4. **G10 está mal descrito y el esquema no lo cubre.** La GUI no lee el uso por SQL. Lo recibe por una cola con protocolo Redis (`usage`, publicación/suscripción más lectura, retención de 60 s; LU:120, LU:321), y el anexo de D01 en F6 habla de «cola de uso de la GUI». El criterio (4), «uso consultable por SQL: GUI (G10)», no es correcto.
5. **Descartar eventos con la cola llena contradice (1) y G6** (AX §6, línea 169). G6 pide un evento por petición. Si se descarta el evento pero el contador en memoria avanza, contadores y eventos divergen. Además se sesga la regla de apagado, que trabaja con umbrales del 1 % y el 2 %.
6. **Id estable de las claves que vienen de la config de CPA.** Las claves de Anthropic están en la config (LU:61). Para ellas, el índice «ruta de origen + huella de la clave → id» (AX §7.5) no sirve: todas comparten la misma ruta. Si el usuario rota o reordena una clave, se crea un id nuevo y se quedan huérfanos sus cooldowns, cuotas y presupuesto. Hay que definir qué distingue una entrada de otra dentro del archivo (nombre, base-url, prefijo…) y qué pasa con claves duplicadas.
7. **Presupuesto diario.** G2 fija `daily-budget-usd`, pero el punto 4 y el boceto solo hablan de uso «mensual». Debe decir dónde vive la ventana diaria. También debe decir qué ocurre si la pérdida aceptada, ya corregida según el punto 1, deja el gasto por debajo de lo real y se sobrepasa el tope: o el planificador (D06) reserva antes de gastar, o se acepta y se declara.
8. **Cita imprecisa.** La «misma espera de 150 ms que CPA (CC:197)» del AX §7.5 es la espera de recarga de la config. Para el auth-dir, CC:197 da otras ventanas: 1 s al borrar y 50 ms para comprobar un reemplazo. Falta además decir cómo ignora el vigilante (G7) los cambios que tierwarden escribe en sus propios archivos de credencial, para no recargar en bucle.
9. **Durabilidad no medida.** El punto 1 confía en `F_FULLFSYNC` sobre el directorio, pero el AX §2 solo mide `F_FULLFSYNC` sobre el archivo. Hay que comprobar en un spike que funciona en APFS (y su coste) o usar `fsync` del directorio y decirlo. Además, la frase «un refresco cada varias horas por credencial» (AX §2) no tiene cita.
10. **Lanzador «supuesto».** El punto 6 y el AX §7.8 dan por hecho que el lanzador reiniciará el núcleo. D01, en su sombrero negro, ya pide un supervisor con reinicio automático: hay que citarlo para que deje de ser un supuesto suelto. Como el usuario valora el aislamiento ante caídas, la condición 6 debería tener también un disparador medible, por ejemplo «≥1 caída atribuible a SQLite en N semanas», en vez de solo «en uso real».
