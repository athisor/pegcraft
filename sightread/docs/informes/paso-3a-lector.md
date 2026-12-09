# Paso 3a (lado del lector): pivote implícito del READ, columnas que Harmony no evalúa y `<camera>` del generador

Fecha: 2026-11-30. Rama `paso3a-lector`. Entrada: la entrega de la sala de medición del paso 3a (cámara → píxeles, apilado y `COLOR_CARD`, medidos en Harmony 24.0.2 `-batch`
con escenas sintéticas). Esta sala solo implementa lo que es del **lector**; el horneado (píxeles, apilado, color card) lo hace otro agente.

## 1. Qué cambió

| Qué | Dónde | Regla |
|---|---|---|
| El modo `harmony` suma el pivote implícito `c_x` del READ a su matriz | `lector/evaluar.py` (`Evaluador.pivote_implicito_x`, `_local`) | C02 |
| El modo `harmony` ignora la columna del pivote de un PEG y de todo atributo de un nodo CAMERA (vale el `val`) | `lector/evaluar.py` (`_sin_columna`, usada por `_fuente` y `valor`) | C01, trampa 1 |
| El generador escribe `<camera val>` antes de `defaultDisplay` (como la escena medida) | `sintetico/generador.py` | C01 |
| 3 fixtures nuevos: `c30_read_metricas_16_9`, `c31_read_metricas_ny30`, `c32_columnas_no_evaluadas`; `c25` a `c27` regenerados | `tests/fixtures/lector/casos/` | C02, C01 |
| Pruebas | `tests/lector/test_paso3a.py` (11) y una aserción en `sintetico/test_generador.py` | C02, C01 |
| Reglas registradas | `docs/PROCEDENCIA.md`: filas C02 y C01 (fuente Harmony) y la sección «Reglas medidas para el horneado (las aplica quien dibuja)» | C01 a C04, Z01, Z02, CC01 |

El modo `paridad` (por omisión) **no cambia**: lo prueban `test_el_modo_paridad_no_cambia` y `test_el_modo_paridad_sigue_evaluando_las_columnas`.

## 2. C02: cómo y por qué

La regla mide que `getMatrix` de un READ pivota además en `(c_x, 0)` campos, con `c_x = 16·aY/aX − 12·nX/nY`. Se implementó exactamente así en `_local`: para un READ, en modo
`harmony`, el pivote horizontal (en campos) se suma `c_x` **antes** de escalar por `K`, de modo que la fórmula general `tx = px + vx − (L·v)` ya produce `c_x·(1 − s)` en la matriz y,
con giro, el `ty` correspondiente. Decisiones:

- **Solo el READ**: la entrega mide que el PEG no lo lleva; el fixture trae PEG de control con traslación 0.
- **Antes de `K`**: el pivote se mide en campos y todo lo demás ya se escala por `K` (A4-02). Se comprobó contra los 16 valores medidos (8 nodos × 2 casos) con error ≤ 1e-5
  (el error de lectura de `getMatrix` es 5,1e-6).
- **Sin `nZ`**: la fórmula no lo usa y la prueba lo fija.
- **Métricas degeneradas**: `nY = 0` da 0 (como `_konstantes`, que ya protege la división); sin métricas vale 0 (4:3, 24, 24, 12).
- **Método público** `pivote_implicito_x()`: el horneador necesita el mismo `c_x` para su desplazamiento de render y así no lo recalcula con otra fórmula.
- **Escala 1 y sin giro**: la matriz no cambia (`c_x·(1 − s) = 0`), también medido (`R_sin`).

Dos fixtures porque cada uno aísla una causa: `c30` cambia el aspecto (`c_x` = −3) y `c31` cambia solo `numberOfUnitsY` (`c_x` = 2,4). La seccion `medicion` de ambos lleva las matrices de
Harmony en campos (`F = D⁻¹·M·D`) y en espacio de matriz, y entran solas en `test_medicion_a7b.py`, que ya compara toda matriz medida contra el modo `harmony` (se pidió `z` por nodo: 0).
Además `test_pivote_implicito_x_para_las_metricas_medidas` prueba la fórmula con 11 de las 19 combinaciones de `<metrics>` medidas.

## 3. C01 (trampa 1): columnas

Harmony usa el `val` del XML y no la columna en el pivote de un PEG y en los atributos del nodo CAMERA. El lector las seguía por R1. En modo `harmony` ahora:

- `_fuente` (canales de la matriz) y `valor` (y con él `atributos`) no consultan la columna cuando `_sin_columna` es cierto;
- `canales()["columnas"]` ya no lista `pivote.x` para ese PEG, para no afirmar que se animó.

Decisiones:

- **Solo el pivote del PEG, no el del READ ni el del `StaticConstraint`**: la entrega solo dice «pivote de un PEG». El pivote del READ con columna no está medido; sigue evaluándose y queda anotado.
- **Todo atributo de un CAMERA**, como dice la regla; el lector no usa el CAMERA para nada más (la cámara es del horneado), pero `valor`/`atributos` son la puerta para leerla.
- La medición fue por **render** (los marcadores no siguen la columna), no por `getMatrix`; por eso `c32` deja `medicion` en «pendiente» y la prueba afirma el comportamiento de la regla, no una
  matriz de Harmony. Es la frontera honesta de lo respaldado.
- El control (`Col_EscX`, escala por columna) sigue evaluándose: así se ve que solo se ignoran las que dice la regla.

## 4. Generador

El generador ya escribía `<camera val>` (opción `camara`, A8-02) pero **después** de `defaultDisplay`; la escena medida lo lleva antes. Se movió y se regeneraron `c25` a `c27` (una línea
cambiada en cada uno). Las demás escenas de la entrega (36 specs) se regeneraron con el generador sin error y las que no usan cámara salen idénticas byte a byte a las entregadas, de modo
que no hacía falta más. `--verificar` sigue en verde (sección 5).

## 5. Verificación

Salida cruda en la respuesta de entrega. Mutaciones (cada una cae en rojo y se restauró):

| Mutación | Resultado |
|---|---|
| quitar `vx += self.pivote_implicito_x()` | `test_paso3a.py`: 2 fallos |
| `_sin_columna` siempre falso | `test_paso3a.py`: 3 fallos |
| `_sin_columna` sin la rama CAMERA | `test_paso3a.py`: 1 fallo |
| `<camera>` después de `defaultDisplay` | `test_generador.py`: 33 fallos (la aserción y la verificación de fixtures) |

## 6. Qué queda para el horneado

- **Desplazamiento de render del READ** (C02 a): el dibujo sale desplazado `c_x` campos en x, sin escala ni giro. `pivote_implicito_x()` lo da; aplicarlo es del que dibuja.
- **Unidades del dibujo** (C02 b): una unidad del `.tvg` vale `fieldChart/1875` campos en y.
- **C01, C03, C04, Z01, Z02, CC01**: proyección campos → píxeles, recorte, apilado, composites anidados y `COLOR_CARD`; registradas en `docs/PROCEDENCIA.md`, sección «Reglas medidas para el
  horneado», sin implementar aquí. Quien las aplique cita el identificador.
- Pendientes de la entrega: `nearPlane`/`farPlane` del CAMERA (¿de ahí sale el 1000?), el tercer valor de `outputZ`, `INVERT_MATTE_PORT`.
- Fuera de alcance de esta sala: la columna de pivote de un READ (no medida) y medir `c32` con `getMatrix`.
