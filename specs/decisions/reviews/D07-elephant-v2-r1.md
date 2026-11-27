# D07 — revisión elephant-v2, ronda 1

verdict: revise

La revisión de D07 ya está completa en mi respuesta anterior y no hace falta ninguna herramienta más. No he editado ningún archivo ni tocado el CPA vivo de `:8317`. Las 10 objeciones numeradas están en esa respuesta.

**Resumen.** La propuesta C, que separa credenciales y diario de refresco en archivos y deja estado y uso en un SQLite con un solo escritor, es sensata, y las cifras citadas que comprobé son correctas. Aun así, toma por decidido el OAuth nativo, que D01(b) deja abierto para el usuario. El importador también choca con el auth-dir real de CPA: mezcla OAuth y claves, CPA reescribe truncando y no hay dónde guardar `cred_id` en archivos de solo lectura. Al compactar el diario se pierde la protección contra reusar un refresh token. Los criterios (2) y (4) se dan por cumplidos con más seguridad de la que permiten el diseño y los datos.

verdict: revise

## Objeciones

(ninguna)
