# Informe del Paso 4a: `OffsetModule` rígido (DF01) y corrección del giro del BurnIn (BI03) en `bake2`

Fecha: 30-11-2026. Rama: `lector-bake2-4a` (base `lector`, commit `a823ba2`). Sala B: solo se leyeron el plan, la entrega de Sala A del paso 4 (`LEEME.md`, `regla_DF01.md`, `medicion_DF01.json`, `regla_DC01.md` primera pasada, `specs/`, `png/`), la corrección de BI03 del paso 3c (`regla_BI03_correccion.md`, `medicion_BI03_correccion.json`) y este repositorio (`pegcraft/bake2/`, `sightread/`, `docs/informes/paso-3a` a `3d`, `docs/formato/scene-ir.md` 1.1). No se abrió ni importó `pegcraft/bake/`, `pegcraft/deformador/` ni `pegcraft/planofmt/`. No se leyó `atributos_tipos_harmony.json` (fuera de la lista de lectura): los nombres de atributo de `OffsetModule` son un supuesto (§3).

## 1. Cambios al contrato

Ninguno. DF01 es una matriz afín 2x3 por READ (la regla lo dice: «sin malla»), que `scene_ir` 1.1 ya expresa con `transform`. La corrección de BI03 también cabe en el `transform` del grupo del texto.

## 2. Tabla id → función

| Id | Qué dice | Dónde |
|---|---|---|
| DF01 | Cuerpo rígido en px de imagen: `p' = R_px(dth)(p − Prest) + Prest + D`, `Prest` = posición de reposo, `phi(o) = atan2(45 sen o, 60 cos o)`, `dth = phi(orientation) − phi(restingOrientation)`. 60 y 45 px por campo salen de las métricas: son `kx` y `ky` (`2 aX / (aY nY)`, `2 / nY`) en el espacio `mu`, no números escritos. Con orientación y offset iguales a los de reposo, identidad exacta | `deformadores.fase`, `matriz_offset`, `leer_offset`, `analizar`; `hornear._Contexto.hoja_read` (la matriz va entre el PEG y la matriz propia del READ) |
| DF01 (cadenas) | PEG → Offset → READ y PEG → Offset → DC → READ no dibujan (0 px); solo dibuja con un `CurveModule` aguas abajo del Offset. Un Offset apagado no se aplica y no apaga el dibujo (R16, igual al control) | `deformadores.analizar` (`Deformacion.visible`); `hoja_read` devuelve `None` y avisa |
| DF02 | Abierta. El `CurveModule` no se aplica | aviso «CurveModule sin regla (DF02 abierta)…» por READ; `constantes.FUERA_DE_ALCANCE` ya no lista `OffsetModule` y deja `CurveModule` como «4a (DF02 abierta)» |
| DC01 (parcial) | La matriz de la cabeza (DC → KinematicOutput → PEG → READ) suma el Offset (= DF01, giro rígido de 23,42°) y la traslación del `offset` del Curve; `orientation0` no entra | solo la parte del Offset, que es DF01 y no depende de nada más. La traslación del `offset` del Curve y las cadenas con varios Curve **no** se aplican (un caso por separado, sin medir juntos con una rotación): aviso «KinematicOutputModule en la cadena…» |
| BI03 (corrección) | `p' = c + R(θ)·S·(p − c) + T`: escala por eje de pantalla, luego giro rígido alrededor del centro del lienzo (sin corrección de aspecto), luego posición | `texto.matriz_cadena` (parámetro `giro`), `hornear.fx_burnin` (θ = ángulo de la primera columna de la matriz del PEG en `mu`; la escala por eje sigue siendo la norma de las columnas) |

## 3. Decisiones y supuestos (declarados, con aviso)

| # | Decisión | Por qué |
|---|---|---|
| 1 | El Offset se calcula en `mu` (isotropo, y arriba) con `kx`, `ky`; no en px del lienzo | así sigue a la cámara como el resto de `bake2`. Con 1920x1080 y métricas por omisión da 60 y 45 px exactos (prueba contra la fórmula en px de la regla, escrita aparte) |
| 2 | Aviso si `W aY/(aX nY)` (P02, lo que dice la regla) difiere de `kx H/2` (lo que usa `mu`), o el ajuste de la cámara no es vertical | las dos coinciden solo cuando `W/H = (aX/aY)²`, como 1920x1080 con 4:3; fuera de eso la regla no está medida («fuera de las métricas medidas») |
| 3 | Aviso si la cámara tiene zoom ≠ 1 | se midió con la cámara de omisión; con zoom el desplazamiento del Offset se escala con la imagen y no está medido |
| 4 | Orden: `mundo = PEG · Offset · matriz propia del READ` y aviso cuando el PEG o el READ no son la identidad y el Offset se mueve | la regla se midió con ambos en reposo. Dónde actúa el Offset respecto de ellos no está medido; se eligió «el deformador cuelga del PEG» |
| 5 | Nombres de atributo: `restingOffset/x`, `restingOffset/y`, `restingOrientation`, `offset/x`, `offset/y`, `orientation` (con alternativas `restingoffset/…` y `…/X`); lo que no existe vale 0 | sin acceso a `atributos_tipos_harmony.json`; son los nombres de scripting de `graf.json` con el eje en minúscula, como el `offset/x` de un READ. Si el XML real los llama distinto, el Offset sale en identidad (sin aviso propio); **Sala A debe confirmarlos** contra un `.xstage` real |
| 6 | Varios Offset en la cadena: se componen en orden, con aviso | no medido |
| 7 | BI03: aviso si el PEG tiene pivote ≠ 0 o `rotation/separate = true` | la regla lo deja como «no medido»; el giro se hace siempre respecto del centro del lienzo |
| 8 | En el generador sintético `rotation/anglez` se copia a `angle` (P23) y el lector lee `rotation/anglez` antes que `angle`: las pruebas giran con `rotation/anglez` y no pueden reproducir el control «`rz30` no gira» de la regla (necesita un XML con `rotation/separate = false` y `angle` aparte) | límite del fixture, no de la regla |

## 4. Pruebas (`tests/test_bake2_4a.py`, 16; y la de BI03 de `test_bake2_3c.py`, que pasó de afirmar «rotación ignorada» a afirmar el giro)

- DF01 contra la fórmula en px de la regla en cuatro puntos del dibujo: identidad en reposo (igualdad exacta), traslación (+2 campos x = +120 px, +2 campos y = −90 px), 30 nominales = 23,413° en el plano de la imagen (rígida: no cambia las escalas), pivote fijo en 1020/540, 840/495 y 1140/585 (los medidos), rotación de reposo (`phi(50) − phi(20)` = 26,52, no 23,41), mezcla, −45 (= −36,87) y 90.
- Cadenas: sin Curve aguas abajo no hay nodo del READ (con y sin DC); Offset apagado = control; aviso de DF02; avisos de orden, de métricas y de zoom.
- BI03: centro (640,9; 721,3) con `angle` 30 → (774,7; 856,1) (±0,5) y contra el giro exacto; ángulos 10, 30, 90, −45; orden escala → giro → posición con los tres casos medidos ((912,6; 776,5), (867,1; 697,8), (864,7; 856,1)); `giro = 0` deja la matriz de antes; avisos de pivote y de rotación 3D.
- Mutaciones en rojo (`probes` de sesión; cada una restaurada por copia): sin pivote de reposo → 4 fallan (`pivote`, `rotacion_de_reposo`, `mezcla`, `30_nominales`); 45 → 60 en Y (`ky` → `kx` en la traslación) → 2 fallan; giro en campos sin `phi` → 5 fallan; giro → escala en vez de escala → giro (BI03) → falla `orden_escala_giro_posicion`.

## 5. Lo que queda esperando DF02 (y 4b)

- La **deformación del `CurveModule`**: todo READ cuya cadena lo cruza queda con la forma sin deformar; el lector ya avisa y `bake2` también. Según la entrega, probablemente es una deformación por punto y habrá que entregar las formas ya deformadas sobre los puntos Bézier (cambio de `formas.py`/`scene_ir`, no de la matriz).
- DC01 general: traslación del `offset` del Curve en la matriz de la cabeza, `outputKinematicChain` 2..n, `outputSelectedOnly`, `TransformationSwitch` por puerto; `BezierMesh` (4c).
- Medir el orden Offset/PEG/READ y el efecto del zoom de cámara (supuestos 3 y 4).
