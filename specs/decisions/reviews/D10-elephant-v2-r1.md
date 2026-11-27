# D10 — revisión elephant-v2, ronda 1

verdict: revise

nte no existe mientras el repo es privado.

Además, choca con D01 sobre `cpa-plugin` y pasa por alto que ya hay un crate `tierwarden` público con licencia MIT en llm-tierbridge, sin decidir cómo se reutiliza. Son correcciones acotadas que no cambian la opción elegida, pero hacen falta antes de presentarla al usuario.

verdict: revise
1. Hay que decidir cómo se limpia la historia (historia nueva o `filter-repo`) y qué cifras de uso se quedan en `specs/`.
2. P debe incluir una categoría de «postura de seguridad del usuario» (`live-usage.md:339`).
3. El `cpa-plugin` del `NOTICE` y del anexo §3 debe quedar condicionado, en línea con D01:114.
4. Hay que decidir qué pasa con el crate `tierwarden` ya público en llm-tierbridge, cómo se reutiliza y qué se hace con el nombre en crates.io.
5. El `deny.toml` no permite CDLA-Permissive-2.0 (`webpki-roots` vía `ureq`): hay que ejecutar `cargo deny` sobre lo reutilizado.
6. La protección de push no está disponible en un repo privado personal (verificar): poner gitleaks local desde el primer commit.
7. La diferencia de coste entre O2 y O1 es de 4 h, no de 3, y O1 omite su propia limpieza.
8. Reformular el argumento contra la AGPL considerando extensiones fuera de proceso, y exigir que el crate de contrato sea permisivo.
9. Hacer explícita la consecuencia de no traer credenciales OAuth (D01 b, D09) y separar identificadores de cliente de secretos.
10. Unificar la cita 104-106 y marcar la regla de `router-for-me/models` como supuesto para D08.

## Objeciones

1. **La historia de git ya contiene los datos de uso.**
2. **Datos de seguridad que el escaneo no detecta.** `live-usage.md:339` describía la postura de seguridad local (retirada del texto público).
3. **Contradicción con D01 sobre `cpa-plugin`.** D01:114 dice que `cpa-plugin` sigue fuera y que solo se reutiliza su técnica de generación. Sin embargo, la plantilla de `NOTICE` («tipos del API de plugins (cpa-plugin)») y el §3 del anexo («hueco a cerrar al mover `cpa-plugin` a tierwarden») dan por hecho que se reutiliza. Esa línea del `NOTICE` debería depender de que el crate o sus goldens se muevan de verdad.
4. **Ya existe un crate `tierwarden` público y con licencia MIT.** Está dentro de llm-tierbridge desde el commit `f317139` y es el núcleo del motor: ranking, cuotas, presupuesto y persistencia. D10 no decide:
5. **La CI de licencias saldría en rojo desde el primer día.** El `deny.toml` propuesto no permite la licencia CDLA-Permissive-2.0, que es la de `webpki-roots` 1.0.12. Ese crate llega a través de `ureq` 3, que usa el crate `cli` de llm-tierbridge, y D01:114 cuenta `sync` como código reutilizable. Antes de dar por buena la condición «`cargo deny check licenses` en verde», habría que ejecutar `cargo deny` sobre los crates que se van a reutilizar y sacar de ahí la lista real.
6. **La protección de push de GitHub no sirve mientras el repo sea privado (pendiente de verificar).** Hasta donde sé, el escaneo de secretos y la protección de push no están disponibles en un repo privado de una cuenta personal sin GitHub Secret Protection, que es de pago. Si es así, durante toda la fase privada no hay ninguna protección en el servidor. Conviene poner desde el primer commit un hook local de gitleaks, y dejar la protección de push como algo que se activa al hacerse público.
7. **Los costes no cuadran.**
8. **El argumento contra O6 (AGPL) no es preciso.** El usuario quiere extensiones en procesos separados conectadas por IPC tipado (D05), y la AGPL no alcanza a extensiones que corren en otro proceso. El coste real recae en quien ofrezca un tierwarden modificado como servicio y en combinar el código con los crates. Más importante que eso: D10 debería fijar que el crate de contrato o SDK que enlazan los autores de extensiones (el sucesor de `tierbridge-ipc`) sea permisivo.
9. **Falta la consecuencia de dejar fuera las credenciales OAuth.** Con el paso 5 de P y el supuesto de D09, un tierwarden público no traerá credenciales de cliente OAuth, así que cada usuario, incluido él, tendrá que configurarlas a mano. Esto afecta a los proveedores «según (b)» de D01, es decir Codex y Antigravity como nativos. Además, la decisión no separa los identificadores de cliente de una app instalada, que no son secretos, de los secretos de cliente (`GOCSPX-…`).
10. **Citas desalineadas y una regla que le toca a D08.**
11. Hay que decidir cómo se limpia la historia (historia nueva o `filter-repo`) y qué cifras de uso se quedan en `specs/`.
12. P debe incluir una categoría de «postura de seguridad del usuario» (`live-usage.md:339`).
13. El `cpa-plugin` del `NOTICE` y del anexo §3 debe quedar condicionado, en línea con D01:114.
14. Hay que decidir qué pasa con el crate `tierwarden` ya público en llm-tierbridge, cómo se reutiliza y qué se hace con el nombre en crates.io.
15. El `deny.toml` no permite CDLA-Permissive-2.0 (`webpki-roots` vía `ureq`): hay que ejecutar `cargo deny` sobre lo reutilizado.
16. La protección de push no está disponible en un repo privado personal (verificar): poner gitleaks local desde el primer commit.
17. La diferencia de coste entre O2 y O1 es de 4 h, no de 3, y O1 omite su propia limpieza.
18. Reformular el argumento contra la AGPL considerando extensiones fuera de proceso, y exigir que el crate de contrato sea permisivo.
19. Hacer explícita la consecuencia de no traer credenciales OAuth (D01 b, D09) y separar identificadores de cliente de secretos.
20. Unificar la cita 104-106 y marcar la regla de `router-for-me/models` como supuesto para D08.
