# D05 — revisión elephant-v2, ronda 1

verdict: revise

ar sin uso. Choca con D01 en dos puntos: el reintento de conexión de `Legacy` y la situación de Devin. Deja sin resolver tres cosas del camino pesado: dónde va la redacción y con qué contrato, cómo se enruta por mensaje dentro de un WS mixto nativo/`Legacy`, y el decodificador WS pasivo que necesitan F12/G0. Además, justifica D frente a C con un argumento de tipos entre procesos que C también cumpliría. Corregido esto, la decisión estaría en condiciones de aceptarse.

verdict: revise
1. Responses → Codex mal atribuido (34.8 M y 1,681+185 son de chat → Codex y de Anthropic): RB1 apunta a T7, sin tráfico; mover Codex-wire nativo a RB2.
2. La clase L con 0 reintentos contradice D01 (línea 52 y anexo línea 80): falta el reintento acotado de conexión ante reinicios de CPA más `503` + `Retry-After`, y G0 debe ajustarse.
3. Redacción F5: decir si aplica a `Legacy`, y fijar el contrato de la etapa externa sin IR en el camino de mismo formato (bytes → `Patch`).
4. WS: definir la granularidad nativo/`Legacy` (por socket o por `response.create`) cuando un socket mezcla destinos.
5. F12/G0 en WS necesitan un decodificador de tramas pasivo (máscara, fragmentos, `permessage-deflate`) y redacción de credenciales dentro de las tramas.
6. La tabla y «Por qué D» exageran C4-C5 contra C: la frontera de ejecutor no usa la IR.
7. Colisión de identificadores F (fases frente a funciones): prefijar.
8. Erratas: 404 frente a 502, trato de Devin incoherente con D01, «pasante» entre formatos distintos.

## Objeciones

1. **Dato erróneo que desvía RB1.**
2. **Reintentos de `Legacy` contra D01.**
3. **La redacción (F5) está mal situada en el diseño.**
4. **WS: falta decidir la granularidad de enrutado.**
5. **Grabación F12 y puerta G0 sobre WS en RB0'.**
6. **«Por qué D» se apoya en un argumento exagerado.**
7. **Identificadores que chocan.**
8. **Erratas e incoherencias menores.**
9. Responses → Codex mal atribuido (34.8 M y 1,681+185 son de chat → Codex y de Anthropic): RB1 apunta a T7, sin tráfico; mover Codex-wire nativo a RB2.
10. La clase L con 0 reintentos contradice D01 (línea 52 y anexo línea 80): falta el reintento acotado de conexión ante reinicios de CPA más `503` + `Retry-After`, y G0 debe ajustarse.
11. Redacción F5: decir si aplica a `Legacy`, y fijar el contrato de la etapa externa sin IR en el camino de mismo formato (bytes → `Patch`).
12. WS: definir la granularidad nativo/`Legacy` (por socket o por `response.create`) cuando un socket mezcla destinos.
13. F12/G0 en WS necesitan un decodificador de tramas pasivo (máscara, fragmentos, `permessage-deflate`) y redacción de credenciales dentro de las tramas.
14. La tabla y «Por qué D» exageran C4-C5 contra C: la frontera de ejecutor no usa la IR.
15. Colisión de identificadores F (fases frente a funciones): prefijar.
16. Erratas: 404 frente a 502, trato de Devin incoherente con D01, «pasante» entre formatos distintos.
