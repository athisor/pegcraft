# Informe del Paso 7: auditoría final y declaración documental (*full clean room*)

Fecha: 30-11-2026. Rama: `lector-paso7` (base `lector`, commit `0e605ae`); en sightread, rama `paso7` (base `main`, commit `8669e2a`). Sala B: se leyeron el plan, las decisiones del orquestador (D1 a D11), los informes de los pasos y este repositorio; no se abrió ningún dato de producción ni el repositorio de desarrollo con nombres internos. Nada se fusionó ni se empujó.

Todo número de este informe sale de una salida cruda pegada debajo de su comando. Las rutas del equipo se omiten: se escriben como `<worktree>` o `<limpio>`.

## 1. Veredicto

**Sí se puede declarar *full clean room*, con seis reservas que quedan escritas (no escondidas) en `README.md`, `NOTICE`, `ATTRIBUTION.md` y `LIMPIEZA_PENDIENTE.md`:**

1. **GR05b, cerrada con GR05c (01-12-2026).** Era la única regla de `bake2` cuya fuente era «Harmony (render) sobre dibujos existentes» (decisión D9). Un dibujo sintético hecho en la interfaz de Harmony 24.0.2 (marco girado y estirado a mano) la confirmó sin enmiendas: su fuente es ahora «Harmony (escena sintética, interfaz)». La prueba `tests/test_procedencia_bake2.py` falla si alguna regla pasa a declarar un render como fuente. Sigue sin medir: sesgo, espejo, asociación matriz-relleno, más de dos paradas y trazo con degradado.
2. **Quince filas de sightread son convención declarada (`Compat`), no medida** (`A3-01`, `P40`, `P41`, `P42`, `P43`, `P44`, `P46`, `A6-01`, `A6-02`, `A8-06`, `R5`, `R6`, `R7`, `R12`, `R13`). El método (`sightread/docs/PROCEDENCIA.md`, «Método», punto 1c) las admite, rotuladas; no son verdad medida y se listan en `LIMPIEZA_PENDIENTE.md`.
3. **Registro externo de los lectores de dibujos.** El código de `sightread/tvg/` citaba nueve `CENSO-n` que no tenían fila en `PROCEDENCIA.md` (su registro vive fuera del repositorio, como declara el «Alcance»). Esta auditoría las encontró y les puso fila (fuente `Obs`) con el texto del propio código; **falta confirmar con el registro externo que el «oráculo»** que citan `CENSO-8`, `CENSO-20` y `CENSO-21` **es una exportación de Harmony (caja negra) y no otro lector**. Es la única cosa que esta auditoría no pudo verificar desde el repositorio.
4. **La evidencia primaria de las reglas de `bake2` (`regla_*.md`, `medicion_*.json` de la sala de medición) vive fuera del repositorio.** Dentro quedan los datos de las pruebas (`tests/datos/`, fixtures de `crates/pegcraft-scene-ir/tests/`) y los informes de cada paso; ninguna regla de `bake2` puede volver a medirse sin Harmony. La tabla de §2.2 se apoya en esos informes y en los informes de Sala A, que declaran como fuente única «Harmony 24.0.2 `-batch`, escenas sintéticas».

5. **Código vivo del commit inicial (`0ffd2c9`, anterior al plan)**: §2.7. No se encontró copia de una biblioteca pública más allá de dos líneas genéricas de preparación de textura, ni código de Toon Boom; pero cuatro archivos llevan conocimiento de la forma de los archivos del formato (XML canónico, censo de atributos, árbol de origen, nomenclatura de exportación) escrito antes del método y **sin fila de procedencia**: se declaran `Obs` por autoría y no están auditados con el método.
6. **Historial del repositorio público ya publicado**: §2.8. Su `origin/main` contiene `pegcraft/bake/` y `pegcraft/deformador/` (13 archivos) en sus dos commits. Es **decisión del dueño del proyecto**; no se hizo nada.

Además quedan reglas **parciales** (avisan lo que no está medido; §7) y trabajo de **producto** que no afecta la procedencia (`LIMPIEZA_PENDIENTE.md`).

Lo consultado de la familia ArtCraft (`ATTRIBUTION.md`) es diseño de aplicaciones y de rasterizado, de código abierto y con licencia permisiva; no es dependencia ni se copió código, y ninguna regla del formato de Harmony sale de allí.

## 2. Auditoría (Paso 7.1)

### 2.1 Reglas de `sightread` sin respaldo: 0 (tras añadir 11 filas)

Método: (a) por cada identificador de regla citado en el código de `sightread/` (`lector`, `tvg`, `plt`, `sintetico`, `tools`) se comprueba que `docs/PROCEDENCIA.md` tiene una fila con ese identificador; (b) se comprueba que ninguna fila declara por fuente un render de producción
(`Harmony (render)`). La comprobación quedó como prueba permanente, `sightread/tests/test_procedencia_cubre_citas.py`.

Antes (sobre `sightread/` de `0e605ae`, sin tocar):

```
citados: 90 | con fila propia en PROCEDENCIA: 79 | sin fila propia: 11
  CENSO-12 (NO aparece en PROCEDENCIA) | sintetico/tvg_minimo.py, tvg/registros.py
  CENSO-13 (NO aparece en PROCEDENCIA) | tvg/modelo.py
  CENSO-14 (NO aparece en PROCEDENCIA) | tvg/modelo.py
  CENSO-15 (NO aparece en PROCEDENCIA) | tvg/svg.py
  CENSO-2 (NO aparece en PROCEDENCIA) | tvg/modelo.py
  CENSO-20 (NO aparece en PROCEDENCIA) | sintetico/tvg_minimo.py, tvg/svg.py
  CENSO-21 (NO aparece en PROCEDENCIA) | tvg/perfil.py
  CENSO-3 (NO aparece en PROCEDENCIA) | tvg/modelo.py
  CENSO-8 (NO aparece en PROCEDENCIA) | tvg/perfil.py
  TVG-v0 (aparece en el texto de PROCEDENCIA) | tvg/contenedor.py, tvg/modelo.py, tvg/registros.py
  TVG-v1 (aparece en el texto de PROCEDENCIA) | sintetico/tvg_minimo.py, tvg/contenedor.py, tvg/modelo.py
```

Después de añadir la sección «Reglas de los lectores de dibujos y paletas» (`TVG-v0`, `TVG-v1`, `CENSO-2`, `-3`, `-8`, `-12` a `-15`, `-20`, `-21`):

```
citados: 90 | con fila propia en PROCEDENCIA: 90 | sin fila propia: 0
```

La prueba nueva y sus tres mutaciones en rojo están en §6. Filas de `PROCEDENCIA.md` por tipo de fuente (114 filas de reglas; `C01` aparece dos veces porque hay dos hechos con ese identificador):

| Fuente declarada | Filas |
|---|---|
| Obs | 58 |
| Harmony | 38 |
| Compat | 15 |
| Obs + Harmony | 2 |
| Harmony (parcial) | 1 |

Ninguna fila tiene la fuente `Harmony (render)`; la fila de la tabla «Tipos de fuente» que la definía decía que R14 la conservaba y se corrigió (R14 se midió con escenas sintéticas en el paso 5f).

Tabla por regla (id y fuente tal como las declara el documento; las notas largas están en `PROCEDENCIA.md`):

| ID | Fuente |
|---|---|
| P01 | Obs |
| P02 | Harmony |
| P03 | Obs |
| P04 | Obs |
| P05 | Obs |
| P06 | Obs |
| P07 | Obs |
| P08 | Obs |
| P09 | Obs |
| P10 | Obs |
| P11 | Obs |
| P12 | Obs |
| P14 | Obs |
| P15 | Obs + Harmony |
| P16 | Obs |
| P17 | Obs |
| P18 | Obs |
| P19 | Obs |
| P20 | Obs |
| P21 | Obs |
| P22 | Obs |
| P23 | Obs |
| P24 | Obs |
| P25 | Obs |
| P26 | Obs |
| EL01 | Obs |
| P30 | Harmony |
| P31 | Harmony |
| P32 | Harmony |
| P33 | Obs + Harmony |
| P34 | Harmony |
| P35 | Obs |
| P36 | Obs |
| A3-01 | Compat |
| A3-02 | Obs |
| A4-08 | Obs |
| A7b-05 | Harmony |
| A7b-06 | Harmony (parcial) |
| A7b-07 | Harmony |
| A7b-08 | Harmony |
| A7b-09 | Harmony |
| A7b-10 | Harmony |
| P40 | Compat |
| P41 | Compat |
| P42 | Compat |
| P43 | Compat |
| P44 | Compat |
| P45 | Harmony |
| P46 | Compat + Harmony |
| P48 | Obs |
| P49 | Obs |
| P52 | Obs |
| A2-01 | Obs |
| A2-03 | Obs |
| A2-06 | Obs |
| A4-01 | Harmony |
| A4-02 | Harmony |
| A4-03 | Harmony |
| A4-04 | Harmony |
| A4-05 | Harmony |
| A6-01 | Compat |
| A6-02 | Compat |
| A7-01 | Obs |
| A7b-01 | Harmony |
| A7b-02 | Harmony |
| A7b-03 | Harmony |
| A7b-04 | Harmony |
| A8-01 | Harmony |
| A8-02 | Harmony |
| A8-03 | Harmony |
| A8-04 | Harmony |
| A8-05 | Harmony |
| A8-06 | Compat |
| A8-07 | Harmony |
| C02 | Harmony |
| C01 | Harmony |
| R1 | Obs (P21, P33) |
| R2 | Harmony + Compat (A3-01) |
| R3 | Obs (P21-P24) |
| R4 | Harmony |
| R5 | Compat |
| R6 | Compat; medido en A4-03 |
| R7 | Compat + Harmony |
| R8 | Obs (P14) |
| R9 | Obs (P48) |
| R10 | Obs (P49) |
| R11 | Obs (P18, P20, P30, EL01) |
| R12 | Compat |
| R13 | Compat |
| R14 | Harmony |
| R15 | Harmony |
| R16 | Harmony |
| R17 | Obs (sin medir) |
| R18 | Obs |
| R19 | Obs |
| R20 | Obs (los COMPOSITE apagados: Compat) |
| CENSO-R1 | Obs |
| CENSO-R2 | Obs (censo) |
| TVG-v1 | Obs |
| TVG-v0 | Obs |
| CENSO-2 | Obs |
| CENSO-3 | Obs |
| CENSO-8 | Obs (ver nota del «oráculo») |
| CENSO-12 | Obs |
| CENSO-13 | Obs |
| CENSO-14 | Obs |
| CENSO-15 | Obs |
| CENSO-20 | Obs (ver nota del «oráculo») |
| CENSO-21 | Obs (ver nota del «oráculo») |
| C03 | Harmony |
| C04 | Harmony |
| Z01 | Harmony |
| Z02 | Harmony |
| CC01 | Harmony |

### 2.2 Reglas de `bake2` sin respaldo: 0 sin fila; 0 abiertas (GR05b se cerró con GR05c, 01-12-2026)

La procedencia de las reglas del horneador está en los informes `docs/informes/paso-3a` a `paso-5f` (cada informe cita la entrega de Sala A que las midió) y en los docstrings. Esta tabla las reúne: cada identificador que `pegcraft/bake2/` cita tiene una fila, y la prueba
`tests/test_procedencia_bake2.py` falla si aparece uno sin fila, con una fuente fuera de las admitidas, o si alguna regla declara un render como fuente (GR05b lo hacía hasta GR05c: su respaldo es ahora «Harmony (escena sintética, interfaz)», con la entrega de Sala A `gr05b_gui`, regla `GR05c`, comprobada en `tests/test_bake2_gr05c.py`).
Los identificadores de la columna «Fuente» «Harmony (escena sintética)» son los que los informes de Sala A declaran medidos con escenas sintéticas en Harmony 24.0.2 `-batch` (escena editada desde una escena vacía del usuario, una variable por caso, sin código ni constantes del horneador anterior).

<!-- reglas-bake2:inicio -->
| ID | Regla | Paso | Fuente | Estado |
|---|---|---|---|---|
| C01 | campos a px: cámara, `fovFit`, resolución, PEG de cámara | 3a | Harmony (escena sintética) | cerrada |
| C02 | pivote implícito del READ y tamaño en px de un dibujo | 3a | Harmony (escena sintética) | cerrada |
| C03 | recorte de profundidad (`0 < prof < 1000` campos; tarjeta incluye 0 y 1000) | 3a | Harmony (escena sintética) | cerrada |
| C04 | sesgo `K(θ)` en px (orden R·K·S, también con pivote) | 3a | Harmony (escena sintética) | cerrada |
| Z01 | apilado: mayor Z delante; empate bajo 7,5e-6 mu lo decide el puerto | 3a | Harmony (escena sintética) | cerrada |
| Z02 | composite anidado: `outputZ` (LEFTMOST/RIGHTMOST), passthrough, apagado | 3a | Harmony (escena sintética) | cerrada |
| CC01 | `COLOR_CARD`: plano de un color, alfa sin premultiplicar, `offsetZ` -12 por omisión | 3a | Harmony (escena sintética) | cerrada |
| M01 | mattes: puerto 1 (`inside`), `INVERT_MATTE_PORT` (`outside`); solo cuenta el alfa | 3b | Harmony (escena sintética) | cerrada |
| M02 | la fuente de un matte es un nodo completo (cadena, Z, mattes propios) | 3b | Harmony (escena sintética) | cerrada |
| M03 | fuente de matte ausente frente a vacía | 3b | Harmony (escena sintética) | cerrada |
| M04 | `APPLY_MATTE_TO_COLOR` no cambia el render | 3b | Harmony (escena sintética) | cerrada |
| CU01 | `CUTTER`: puerto 0 imagen, 1 matte; `INVERTED`; apagado pasa | 3b | Harmony (escena sintética) | cerrada |
| CU02 | la Z y el camino de puertos de un CUTTER son los de la imagen | 3b | Harmony (escena sintética) | cerrada |
| LS01 | `LAYER_SELECTOR` y banderas del READ solo restan artes | 3b | Harmony (escena sintética) | cerrada |
| LS02 | `APPLY_TO_MATTE_PORTS` propaga el filtro a las fuentes de matte | 3b | Harmony (escena sintética) | cerrada |
| V01 | `VISIBILITY`: `SOFTRENDER = N` no se dibuja; `OGLRENDER` no cuenta | 3b | Harmony (escena sintética) | cerrada |
| V02 | apagado de READ, grupo, COMPOSITE, CUTTER, LS, VISIBILITY y AutoPatch | 3b | Harmony (escena sintética) | cerrada |
| AP01 | `AutoPatchModule`: sin arte de color emite vacío; apagado pasa | 3b | Harmony (escena sintética) | cerrada |
| P01 | el alfa final es el producto de factores (el orden no importa); no es el `P01` de sightread | 3b | Harmony (escena sintética) | cerrada |
| BL01 | desenfoque: `k = floor(2,7·B·S·W/1920)`, `σ = 0,985·k` (σ(k) y el direccional, enmendados por BL07) | 3c | Harmony (escena sintética) | cerrada |
| BL02 | escala del desenfoque (READ × PEG × zoom de cámara) | 3c | Harmony (escena sintética) | cerrada |
| BL03 | mapa de radio por puerto 1; con forma no expresable | 3c | Harmony (escena sintética) | parcial (avisa lo no medido) |
| BL04 | el desenfoque ve lo de fuera del lienzo | 3c | Harmony (escena sintética) | cerrada |
| BL05 | `MATTE_BLUR` = ley del glow con color uniforme | 3c | Harmony (escena sintética) | cerrada |
| BL06 | `MATTE_RESIZE` | 3c | Harmony (escena sintética) | parcial (avisa lo no medido) |
| BL07 | desenfoque fuera de lo medido: `σ(k)` por tramos (0,9872·k hasta 40; 0,9873·k − 1,166 desde 41), `k` hasta 100 (isotrópico) y 162 (por eje); direccional con `Angle` y `Bidirectional` | 5j | Harmony (escena sintética) | cerrada (avisa lo no medido) |
| WR01 | varios `WRITE` encendidos: cada uno se renderiza desde su cadena; la referencia es el primero en el orden del archivo (raíz antes que grupos) | 5j | Harmony (escena sintética) | cerrada (avisa lo no medido) |
| BM01 | `blendMode` del XML a mezcla del contrato | 3c | Harmony (escena sintética) | cerrada |
| BM02 | alfa parcial, apagado = normal, cadena de mezclas | 3c | Harmony (escena sintética) | cerrada |
| BM03 | la mezcla actúa sobre todo lo de debajo del mismo composite; un composite anidado aísla | 3c | Harmony (escena sintética) | cerrada |
| BM04 | `flashBlendMode` no afecta | 3c | Harmony (escena sintética) | cerrada |
| GL01 | glow: emite solo luz `P = min(1, C·A·G·a)` | 3c | Harmony (escena sintética) | cerrada |
| GL02 | σ del glow con la tabla medida (`RADIUS·S·W/1920`) | 3c | Harmony (escena sintética) | cerrada |
| GL03 | composición aditiva con cualquier destino | 3c | Harmony (escena sintética) | cerrada |
| GL04 | `MULTIPLICATIVE = Y` divide; direccional no modelado | 3c | Harmony (escena sintética) | parcial (avisa lo no medido) |
| BI01 | BurnIn: líneas, anclas (0,3/0,5/0,7·W), paso y tamaño de la tipografía | 3c | Harmony (escena sintética) | cerrada |
| BI02 | BurnIn: caja de fondo | 3c | Harmony (escena sintética) | cerrada |
| BI03 | BurnIn: proporcional a W, cámara sin efecto, posición tras escalar | 3c y 4a | Harmony (escena sintética) | cerrada |
| GR01 | marco por omisión del degradado = caja de todos los puntos del contorno | 3d | Harmony (escena sintética) | cerrada |
| GR02 | paradas RGBA sin premultiplicar, posiciones de la paleta, hasta 8 | 3d | Harmony (escena sintética) | cerrada |
| GR03 | muestreo media celda atrás en el marco del objeto | 3d | Harmony (escena sintética) | cerrada |
| GR04 | el degradado es solidario con la forma (escala, giro y espejo por la cadena) | 3d | Harmony (escena sintética) | cerrada |
| GR05 | matriz propia del degradado no medida: aviso (la completa GR05b) | 3d | Harmony (escena sintética) | aviso (superada por GR05b) |
| GR06 | decisión de alcance: corrección sobre cobertura en degradados raros | 3d | Decisión de alcance (sin regla del formato) | cerrada |
| GR07 | texto `TGND`, `tGTB` de 29 B y texturas: solo aviso con cuenta | 3d | Decisión de alcance (sin regla del formato) | aviso (no implementada) |
| GR05b | matriz propia del degradado (`TGCO`): `p = (u, v) M + o`; lineal `t = u`, radial `t = |(u, v)|` | 5b, 5f y GR05c | Harmony (escena sintética, interfaz) | cerrada (GR05c): dibujo sintético hecho en la interfaz de Harmony 24.0.2, marco girado y estirado; 2 casos × 12 puntos, error máximo 0,8 de 255; sin medir: sesgo, espejo, asociación matriz-relleno, más de dos paradas y trazo con degradado |
| GR08 | tipo y paradas de un relleno sin color sólido: paleta del elemento, escena (orden de `PALETTE_LIST`), archivo con el nombre del `.tvg`, `TCGC` del `.tvg` | 5h | Harmony (escena sintética) | cerrada en la resolución (paletas escritas a mano); el marco es GR05b (ABIERTA) y el `.tvg` es un dibujo existente; avisan: más de 8 paradas, sin `TGCO`, `TCGC` distinto de la fila |
| DF01 | `OffsetModule`: cuerpo rígido en px, pivote = reposo | 4a | Harmony (escena sintética) | cerrada |
| DC01 | `KinematicOutputModule`: la matriz de la cabeza suma el Offset más la traslación del Curve | 4a y 4b | Harmony (escena sintética) | cerrada |
| DF02 | `CurveModule` (influencia Infinito): deformación por punto, 1 y 2 tramos, lazos, `localReferential` N | 4b | Harmony (escena sintética) | cerrada; elíptica, de forma y `symmetric` sin medir (avisan) |
| MZ01 | `BezierMesh`: identidad de los 105 puntos; la superficie no está cerrada | 4b | Harmony (escena sintética) | aviso (no implementada) |
| LS01b | READ: apilado underlay < colour < line < overlay y los cuatro selectores | 5a | Harmony (escena sintética) | cerrada |
| AP01b | AutoPatch con arte de color: `alfa_color · (1 - alfa_línea)` | 5a | Harmony (escena sintética) | cerrada |
| CU03 | CUTTER con capas sueltas: se compone el grupo y se corta la capa aplanada | 5a | Harmony (escena sintética) | cerrada |
| BM05 | `eMULTIPLY` v1 y v2 | 5a | Harmony (escena sintética) | cerrada |
| BMP01 | mapa de bits: página, alineación (`CENTER_FILL`/`FIT`/`ASIS`/`FIRST_PAGE`), `offset` 60/45 px, opacidad, solo `.tga` | 5b | Harmony (escena sintética) | cerrada |
| BMP02 | mapa de bits: filtrado por promedio de área exacto; el alfa del TGA no se lee | 5b | Harmony (escena sintética) | cerrada |
| BI04 | BurnIn sin imagen, PEG o READ: el bloque se escala ×2 respecto del centro | 5b | Harmony (escena sintética) | cerrada |
| BI05 | BurnIn: una caja de fondo por línea (unión escalonada) | 5b | Harmony (escena sintética) | cerrada |
| TX01 | texto `TGND`: no se dibuja; un aviso por escena con la cuenta | 5b | Decisión de alcance (sin regla del formato) | aviso (no implementada) |
| BMP03 | `Apply-Peg-Transformation`: la matriz y la Z del PEG del puerto 2 se anteponen a la cadena | 5c | Harmony (escena sintética) | cerrada |
| CO01 | `Colour-Override`: seis reglas de selección y filtrado por color | 5c y 5f | Harmony (escena sintética) | cerrada; el efecto sobre arte de línea no tiene respaldo sintético |
| PL01 | resolución de paletas (la de la escena gana sobre la copia local) | 5c | Obs (sightread) | cerrada |
| PL02 | el id de color `0x…03` se resuelve por paleta como cualquier otro id (la primera de `PALETTE_LIST`; si ninguna, la copia del `.tvg`) | 5l | Harmony | cerrada para el relleno; avisan: paleta de elemento con el id 3, el id 3 como trazo, alfa distinto de 255; sin ninguna paleta queda el negro opaco por omisión (sin medir) |
| TX02 | relleno de textura (`TCTC`): la imagen RGBA se coloca con el `TGCO` `(a, 0, 0, d, e, f)` (`X = e + a x/ancho`, `Y = (f + d) − d y/alto`, `k = 0,288`), filtro bilineal afilado `t' = clamp((t − 0,5)·s + 0,5, 0, 1)` y alfa × opacidad del READ | 5m | Harmony | medida en una escena de trabajo (el formato del `TCTC`, en 4 registros de 3 escenas), no con imagen sintética; cerrada para `TGCO` diagonal; avisan: `TGCO` con eje negativo, varios rellenos o texturas por dibujo, textura junto a trazos, reducción por debajo de 0,5 px por texel y deformación DF02; el `TGCO` girado o sesgado no se dibuja (aviso) |
| TX03 | complemento de TX02: la imagen se pinta solo dentro de la forma del relleno (medido en 3 dibujos reales); el `TGCO` se asocia a su `TCTC` por el id del `TCID`; formato `L = n + 19` | 5m | Harmony | huella medida en dibujos reales; los casos de la entrega son **derivados** del modelo de TX02 (no medidos con imagen sintética: un `.tvg` está firmado); cerrada para el recorte; avisa: la forma que desborda la imagen sin mosaico (lo que pasa fuera de ella no está medido; se pinta nada) |
| TX04 | amplía TX02 y TX03 con una imagen **sintética propia** de 96 × 64: mosaico `u − floor(u)` fuera de la imagen (fila `Texture … Tile`); matriz `TGCO` completa `X = a u + c v + e`, `Y = b u + d v + f` (giro, estirado, sesgo y espejo en x); filtro por eje (afilado si `s > 1`, promedio de caja de 8 × 8 si algún eje mide menos de 1 px por texel, sin mipmaps); en `-batch` Harmony lee la imagen de `<paleta>_textures/<id>.tga`, no del `TCTC` | 5n | Harmony | medida en una escena hecha en la interfaz (3 `TGCO`, escalas del READ 1,0, 0,4 y 0,15; `px_ok` 0,95 a 1,0000 del modelo contra Harmony); las pruebas de aquí comparan contra un oráculo en numpy, no contra píxeles de Harmony; cerrada para `Tile`; avisan: espejo en y, modo de la fila `Texture` distinto de `Tile` (o sin fila o sin modo: se asume `Tile`), alfa menor que 255, `.tga` y `TCTC` distintos, `.tga` ilegible, y la fila `Texture` sin su `.tga` (Harmony pintaría un marcador rojo y transparente; aquí se usa el `TCTC`) |
| PA02 | `Apply-Peg-Transformation`: `M = Persp(zA+zB)·(T_B R_B S_B)·(T_A R_A S_A)` | 5d | Harmony (escena sintética) | cerrada |
| BI06 | BurnIn: numeración del timecode (sin cero), `%s`, `%e`/`%j` dependen de la instalación | 5d | Harmony (escena sintética) | cerrada |
| DC02 | `TransformationSwitch`: el PEG de la entrada elegida cuenta en la cadena del READ | 5d | Harmony (escena sintética) | cerrada |
| PA02b | de dónde sale la cadena A de un READ cuyo puerto 0 no viene de un PEG | 5e | Harmony (escena sintética) | cerrada |
| PA02c | enmienda a PA02b: el composite solo ofrece entradas vivas (READ encendido); sin vivas, la cadena heredada es la identidad | 5g | Harmony (escena sintética) | parcial (casos sin medir con aviso; la contradicción de `g_g2off` con V02 la resuelve V02b) |
| V02b | un grupo apagado no emite su contenido ni deja pasar sus entradas, salvo que su interior sea una cadena pura de 1 entrada a 1 salida: entonces es transparente; los PEG de dentro siguen transformando | 5i | Harmony (escena sintética) | parcial (cutters, mattes, efectos y grupos anidados en la cadena, otros puertos y el RIGHTMOST de `h_g2off` sin medir o sin explicar, con aviso) |
| V02c | enmienda a V02b: el grupo apagado es transparente solo si su Multi-Port-In declara exactamente 1 puerto, su Multi-Port-Out exactamente 1, y el tipo del de entrada es el de la señal (IMAGE para una imagen, PEG para un PEG) y el de salida el mismo; si no, emite vacío | 5k | Harmony (escena sintética) | parcial (un puerto extra de tipo PEG con la entrada en el idx 1, el orden de los puertos, grupos anidados y nodos de cutter/matte/efectos sin medir, con aviso) |
| R14 | `PointConstraint2`: la ley de los dos pivotes (vive en el lector) | 5f | Harmony (escena sintética) | cerrada |
| P02 | métricas por omisión de la escena | sightread | Harmony | Ver PROCEDENCIA (sightread) |
| A4-02 | `getMatrix` en espacio de matriz (escala por K) y vuelta a campos `F = D⁻¹·M·D` | sightread | Harmony | Ver PROCEDENCIA (sightread) |
| A4-04 | un grupo apagado impide dibujar sus READ pero no cambia ninguna matriz | sightread | Harmony | Ver PROCEDENCIA (sightread) |
| A4-05 | matriz local del PEG con sesgo `R·K·S` | sightread | Harmony | Ver PROCEDENCIA (sightread) |
| A8-02 | PEG apagado = identidad | sightread | Harmony | Ver PROCEDENCIA (sightread) |
| R1 | valor de un atributo: columna, si no `val`, si no `defaultValue` | sightread | Obs | Ver PROCEDENCIA (sightread) |
| R2 | columnas: exposición, Bézier, trayectoria 3D con guardas | sightread | Harmony + Compat (A3-01) | Ver PROCEDENCIA (sightread) |
| R5 | matriz mundo = producto aguas arriba por el puerto 0; transparentes | sightread | Compat | Ver PROCEDENCIA (sightread) |
| R15 | `KinematicOutputModule` no es transparente | sightread | Harmony | Ver PROCEDENCIA (sightread) |
| R16 | `CurveModule` y `OffsetModule` deforman la forma del dibujo | sightread | Harmony | Ver PROCEDENCIA (sightread) |
<!-- reglas-bake2:fin -->

Salida de la prueba que vigila la tabla (comando en §5):

```
test_cada_fuente_es_de_las_admitidas (test_procedencia_bake2.TestProcedenciaBake2.test_cada_fuente_es_de_las_admitidas) ... ok
test_hay_reglas_que_comprobar (test_procedencia_bake2.TestProcedenciaBake2.test_hay_reglas_que_comprobar) ... ok
test_la_unica_regla_con_render_es_gr05b_y_esta_abierta (test_procedencia_bake2.TestProcedenciaBake2.test_la_unica_regla_con_render_es_gr05b_y_esta_abierta) ... ok
test_sightread_no_tiene_filas_con_render_de_produccion (test_procedencia_bake2.TestProcedenciaBake2.test_sightread_no_tiene_filas_con_render_de_produccion) ... ok
test_toda_regla_citada_tiene_fila (test_procedencia_bake2.TestProcedenciaBake2.test_toda_regla_citada_tiene_fila) ... ok
Ran 5 tests in 0.012s
OK
```

Reglas que **no** son del formato de Harmony aunque estén en la tabla: `GR06`, `GR07` y `TX01` son decisiones de alcance (qué no se implementa y se avisa). `TX01` se apoya además en una observación sobre las referencias del banco (no llega al render), que es una razón de alcance, no una regla.

Otros módulos de `pegcraft/` (`compilar`, `medir`, `planofmt`, `analisis`, `dibujo`, `diag`, `gpu`, `formato`, `config`) no cargan reglas del formato: el barrido de constantes medidas contra renders (`px_ok`, «calibrado», «banco», `FACTOR`, `MARGEN`) no encuentra nada fuera de las pruebas del rasterizador, cuyo margen de 3 px es el de la regla GR.

```
$ git grep -n -i -E "px_ok|calibrad[oa]|render(es)? de referencia|renders? reales?|escenas? real(es)?|banco_resultados|banco de (36|pares)|FACTOR *=|MARGEN_X|BASE_Y" -- pegcraft crates
pegcraft/__main__.py:10:  medir           px_ok / px_ok_personajes / (con --solo-ref --solo-mio) metrica de un grupo solo
pegcraft/__main__.py:73:    m = sp.add_parser("medir", help="px_ok contra una referencia de Harmony")
pegcraft/__main__.py:75:    m.add_argument("--sil", default=None, help="render de Harmony solo de los personajes (define px_ok_personajes)")
pegcraft/__main__.py:76:    m.add_argument("--solo-ref", default=None, help="con --solo-mio: metrica de un grupo renderizado solo (px_ok en la union e IoU)")
pegcraft/bake2/constantes.py:75:# BM05: nombres de `blendMode` de un BLEND_MODE_MODULE sin atributo `version` o de version 1 (los de las escenas reales). Con `version = 2
pegcraft/bake2/hornear.py:571:        """`S` del efecto de `e`. `Truck_Factor = N`: 1. Con dibujos de escalas distintas (no medido, BL02) se toma la del que queda delante
pegcraft/bake2/texto.py:38:BI03_READ_FACTOR = 2.0         # con un READ como fuente el texto escala 2 x la escala propia del READ
pegcraft/diag/laminas.py:56:               "px_ok_union": round(float(((d <= 24) & (aa | bb)).sum() / u), 4)}
pegcraft/diag/laminas.py:67:    Devuelve por zona/etiqueta px_ok (T=24), px_mal y desplazamiento (dx, dy) por correlacion de fase. Escribe tambien <salida>.json."""
pegcraft/diag/laminas.py:77:            res.setdefault(z, {})[etq] = {"px_ok": round(float((d <= 24).mean()), 4), "px_mal": int((d > 24).sum()), "dx": round(dx, 2), "dy":
pegcraft/medir/bordes.py:27:        r[f"px_ok_T{t}"] = float((d <= t).mean())
pegcraft/medir/bordes.py:34:            r[nm][f"px_ok_T{t}"] = 1 - malos / max(n, 1)
pegcraft/medir/metricas.py:1:"""px_ok / px_ok_personajes, IoU de alfa y metrica por grupo."""
pegcraft/medir/metricas.py:43:    """px_ok: max|dc| <= T en toda la imagen. Personajes: alfa>8 de `sil` (render solo de los personajes), dilatada ~4 px.
pegcraft/medir/metricas.py:62:    r = {f"px_ok_T{t}": float((dk <= t).mean()) for t in T}
pegcraft/medir/metricas.py:65:    r["px_ok"] = r["px_ok_T24"]
pegcraft/medir/metricas.py:75:            r[f"px_ok_personajes_T{t}"] = float((d[s] <= t).mean()) if s.any() else None
pegcraft/medir/metricas.py:76:        r["px_ok_personajes"] = r.get("px_ok_personajes_T24")
pegcraft/medir/metricas.py:87:    """Un grupo/personaje renderizado SOLO (fondo transparente) en ambos: px_ok dentro de la union de siluetas y IoU de alfa,
pegcraft/medir/metricas.py:94:    return {"caja": [int(x0), int(y0), int(x1), int(y1)], "px_ok": float(((d <= T) & (a | b)).sum() / u), "iou_alfa": float((a & b).sum() /
pegcraft/planofmt/exportar.py:31:  razon del orden, avisos. Sin esto el render NO se reproduce (cutters = 0,053 de px_ok medido en PLANO fN).
lineas: 21
```

### 2.3 Lo que la auditoría encontró y corrigió

| Hallazgo | Qué se hizo |
|---|---|
| Nueve `CENSO-n` y dos `TVG-v*` citados en `sightread/tvg/` sin fila propia | Filas nuevas (fuente `Obs`) en `PROCEDENCIA.md`, con la nota del «oráculo»; prueba permanente |
| La tabla de tipos de fuente decía que R14 conserva `Harmony (render)` | Corregida: ninguna regla la conserva |
| `pegcraft/analisis/__init__.py` (`matriz_aviso`) decía «PointConstraint2 no medido» | Corregido: R14 lo midió y lo modeló |
| `scripts/hornear.py` citaba las banderas del horneador retirado (`--matriz-causal`, `--deformadores`...) y una ruta de archivo | Docstring reducido a lo que hace |
| `tools/empaquetar/comparar_png.py` (lo usa `prueba_limpia.ps1`) exigía `max diff <= 1` y la escena mínima de `bake2` difiere de la dorada en 1 píxel por 2/255 | Mismo criterio que `tests/test_ejemplo_minimo.py` (IoU y fracción a ±1) + 2 pruebas; ver §5 |
| `README.md`, `NOTICE`, `ATTRIBUTION.md`, `LIMPIEZA_PENDIENTE.md` y `docs/hoja-de-ruta-cleanroom.md` describían un horneador, un visor y un modo `paridad` que ya no existen | Reescritos (§3) |
| `docs/aportar/AGENTE.md` mandaba a un menú del visor retirado | Corregido |

### 2.4 `Cargo.lock` heredado: 0

El lock se generó desde cero en el Paso 6 (commit `3fc001e`) y lo vigila `crates/pegcraft-ui-shell/tests/estructura.rs` (sin `[patch`, sin `git+https`, sin `storytold`).

```
$ git ls-files | grep -c "Cargo.lock"   (un solo lock en el repositorio)
1
$ grep -c -E "^\[patch|git\+|source = \"git" crates/Cargo.lock crates/Cargo.toml   (0 = ninguno)
crates/Cargo.lock:0
crates/Cargo.toml:0
$ grep -c -i -E "storytold|craft-libs|viewer-craft|(^|[^g])craft-ui" crates/Cargo.lock crates/Cargo.toml
crates/Cargo.lock:0
crates/Cargo.toml:0
$ grep -E "^source = " crates/Cargo.lock | sort | uniq -c   (todas del registro crates.io)
    293 source = "registry+https://github.com/rust-lang/crates.io-index"
$ git log --format="%h %s" -3 -- crates/Cargo.lock   (3fc001e lo genera desde cero; 6b6a337 lo regenera al retirar el visor)
6b6a337 refactor(crates): retirar el visor heredado y el modo escena.json (D10)
3fc001e chore(crates): Cargo.lock generado desde cero para el workspace con la interfaz nueva
6009608 merge: paso 5.1-5.2, pegcraft-gpu consume scene_ir con paridad contra CPU
$ cargo test -p pegcraft-ui-shell --test estructura --offline   (candado de `[patch`, `git+https` y `storytold`)
test no_hay_parche_de_crates_ni_dependencias_git_en_el_workspace ... ok
test result: ok. 19 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.20s
```

### 2.5 `publicar.py --en-seco`: 0 hallazgos

```
$ python -B tools/publicar/publicar.py --origen <worktree> --destino <limpio> --prohibidos <lista local> --en-seco   (origen = commit b7aacf4)
escaner limpio: 603 archivos permitidos
rc=0
```

### 2.6 Referencias vivas a lo retirado: 0

`auditar_v1.py` (sesión; lo que sirve queda en las pruebas de `tests/test_retiro_crates.py` y `tests/test_motor_v2_consumidores.py`, que afirman que esos módulos no se cargan) recorre todos los `.py` con `ast` (imports reales) y busca el texto con `git grep`, y clasifica cada resultado: informe histórico, plan o atribución históricos, prueba que afirma que **no** están, u otro.

```
$ python auditar_v1.py <worktree>   (commit b7aacf4)
imports vivos de modulos retirados: 0
carpetas o archivos retirados que existen: []
referencias a crates retirados en manifiestos y lock: 0
[bake/deformador] total 38: informes 25, plan/atribucion historicos 10, pruebas 3, otros 0
[paridad (modo)] total 58: informes 28, plan/atribucion historicos 5, pruebas 8, otros 17
      LIMPIEZA_PENDIENTE.md:39:- **Sesgo (skew):** el horneador anterior y el modo `paridad` se retiraron; queda solo `harmony`, que lo aplica como `K(θ)=[[
      README.md:11:> de deformadores, el modo `paridad` y el visor heredado se retiraron. De dónde sale cada regla: [`sightread/docs/PROCEDENCIA.md`](sightr
      README.md:89:  espacio de matriz y devuelta en campos. El modo de compatibilidad `"paridad"` se retiró el 30-11-2026 (etiqueta git `antes-del-retiro-p
      sightread/README.md:30:Un solo modo de evaluación, `"harmony"` (medido; `Evaluador(escena)`). El modo de compatibilidad `"paridad"` se retiró el 30-11
      sightread/docs/PROCEDENCIA.md:38:   `harmony` (sección `medicion`). La etiqueta histórica `paridad` (convención de compatibilidad) se retiró con el mo
      sightread/docs/PROCEDENCIA.md:55:- **Retirado: el modo `paridad`** (30-11-2026, etiqueta git `antes-del-retiro-paridad`). Era el de compatibilidad con
      sightread/docs/PROCEDENCIA.md:58:  `resumen`. `Evaluador(escena, modo="paridad")` da un error que lo dice. Los valores de los fixtures `c*.esperado.js
      sightread/docs/PROCEDENCIA.md:59:  (etiqueta `paridad`) no se pasaron a `harmony` por no estar medidos en Harmony: ver «Lo que no está respaldado».
      sightread/docs/PROCEDENCIA.md:68:| **Compat** | convención de compatibilidad (no medida, o contradicha por una medición; el modo `paridad`, que las ag
      sightread/docs/PROCEDENCIA.md:133:| P45 | (Retirada) Un PEG apagado contaba en la suma de Z en el modo `paridad`; Harmony lo trata como identidad (A4-
      sightread/docs/PROCEDENCIA.md:150:| A7b-02 | La matriz del modo `paridad` (sin compensar el aspecto), retirado, difería de la de Harmony cuando hay ro
      sightread/docs/PROCEDENCIA.md:169:| C02 | **Pivote implícito del READ en métricas no estándar.** `getMatrix` de un READ incluye un pivote horizontal i
      sightread/docs/PROCEDENCIA.md:170:| C01 | **Columnas que Harmony no evalúa** (trampa 1 de la regla C01): el **pivote de un PEG** y **todo atributo de
      sightread/docs/PROCEDENCIA.md:199:| R15 | **`KinematicOutputModule` no es transparente.** Cada READ cuya cadena lo cruza lleva el aviso «KinematicOutp
      sightread/lector/evaluar.py:105:        """``modo`` solo acepta ``"harmony"``: el modo de compatibilidad ``"paridad"`` (y la regla ``peg_apagado="cuen
      sightread/lector/evaluar.py:107:        if modo == "paridad":
      sightread/sintetico/esperado.py:10:(Antes la etiqueta se llamaba "paridad", por el modo del lector que la reproducia; ese modo se retiro y con el la m
[compat (adaptador)] total 14: informes 11, plan/atribucion historicos 0, pruebas 2, otros 1
      sightread/docs/PROCEDENCIA.md:57:  (R7, P45; la opción `peg_apagado="cuenta"` y la variable de entorno `PEGCRAFT_PEG_APAGADO`), el adaptador `lector/c
[viewer-craft] total 42: informes 12, plan/atribucion historicos 25, pruebas 4, otros 1
      README.md:36:- `crates/Cargo.toml` es el workspace de todos los crates. El visor heredado (`pegcraft-viewer-craft`) y el modo `escena.json` de `pegcra
[escena.json] total 56: informes 32, plan/atribucion historicos 7, pruebas 5, otros 12
      LIMPIEZA_PENDIENTE.md:27:10. **Workspace Rust: resuelto el 30-11-2026.** `crates/Cargo.toml` agrupa los crates (`pegcraft-render`, `pegcraft-scene-ir`
      README.md:36:- `crates/Cargo.toml` es el workspace de todos los crates. El visor heredado (`pegcraft-viewer-craft`) y el modo `escena.json` de `pegcra
      crates/pegcraft-gpu/src/main.rs:6://! * Sin subcomando (o con otro): error de uso (codigo 2). El modo heredado `escena.json` se retiro el 30-11-2026 (
      crates/pegcraft-render/src/main.rs:3:// El modo heredado (`escena.json` + SVG por dibujo del horneador anterior) se retiro el 30-11-2026 (decision D10
      docs/formato/scene-ir.md:248:`scene_ir` es el único modo de `pegcraft-render` y de `pegcraft-gpu`: el modo anterior (`escena.json` + SVG por dibujo de
      pegcraft/__main__.py:3:El horneador es `bake2`, que escribe `scene_ir` (docs/formato/scene-ir.md). El horneador anterior (`escena.json` + SVG, `--moto
      pegcraft/bake2/rango.py:4:no es el `escena.json` del horneado anterior (ver docs/informes/paso-5-3-consumidores.md).
      pegcraft/compilar/plano.py:98:            raise PlanoNoSoportado(f"{self.dir}: es un plano del horneador anterior (escena.json), retirado: recompilar
      pegcraft/medir/render.py:3:Solo documentos `scene_ir` (`docs/formato/scene-ir.md`, el del horneador `bake2`): `renderizar_ir` y `renderizar_pieza_sola
      pegcraft/planofmt/desde_ir.py:1:"""Documento `scene_ir` 1.3 (con `piece`) -> la vista por pieza que usan `exportar` y `tensores` (la forma del `escena
      pegcraft/planofmt/desde_ir.py:7:Lo que el `escena.json` daba y aqui no hay (se declara, no se inventa): `orden_lista`, `razon` del orden, `recorte` po
      pegcraft/planofmt/tensores.py:18:    """jsons = {frame: escena.json dict del horneado}. Escribe plano/anim/escena.tensores.{json,safetensors}."""
... (2 lineas mas)
```

Las líneas «otros» son avisos y errores que dicen que el modo se retiró (`sightread/lector/evaluar.py` rechaza `modo="paridad"` con un mensaje), documentación de lo retirado (`README.md`, `LIMPIEZA_PENDIENTE.md`, `sightread/docs/PROCEDENCIA.md`, `docs/formato/scene-ir.md`) y docstrings que nombran la forma `escena.json` como vista del plano (`pegcraft/planofmt/desde_ir.py` la declara «la forma del `escena.json`» y construye esa vista desde `scene_ir`). Ninguna es un import ni una dependencia.

### 2.7 Procedencia del código vivo que viene del commit inicial

El commit inicial (`0ffd2c9`) es anterior al plan clean room. Método: `git blame -w -M -C` de cada archivo `.py`, `.rs` y `.toml` de `crates/` y `pegcraft/` en `HEAD`, contando las líneas atribuidas a `0ffd2c9` (o sea, no reescritas en los Pasos 2 a 6); y, para el código Rust, comparación línea a línea (normalizada, >= 25 caracteres) contra el código fuente de las dependencias públicas del registro de cargo (`vello`, `wgpu`, `wgpu-core`, `kurbo`, `peniko`, `tiny-skia`, `png`, `pollster`, `vello_cpu`, `vello_common`, `vello_shaders`).

```
archivos revisados: 128; con lineas del commit inicial vivas: 33
  366/  366 100%  pegcraft/compilar/residual.py
  225/  225 100%  pegcraft/formato/xmlfiel.py
  139/  156  89%  pegcraft/planofmt/exportar.py
   87/  191  45%  pegcraft/__main__.py
   83/   84  98%  pegcraft/diag/laminas.py
   79/  114  69%  pegcraft/compilar/plano.py
   78/   79  98%  pegcraft/planofmt/censo_crudo.py
   77/  111  69%  pegcraft/gpu/render_lote.py
   70/   72  97%  pegcraft/planofmt/tensores.py
   69/   77  89%  pegcraft/planofmt/comun.py
   59/   65  90%  pegcraft/diag/solos.py
   46/   47  97%  pegcraft/medir/bordes.py
   45/  102  44%  pegcraft/medir/metricas.py
   40/  121  33%  crates/pegcraft-gpu/src/contexto.rs
   38/   62  61%  pegcraft/compilar/cli.py
   30/  226  13%  pegcraft/compilar/plano_v2.py
   20/   79  25%  crates/pegcraft-gpu/src/main.rs
   12/  234   5%  crates/pegcraft-scene-ir/src/raster.rs
   11/  672   1%  crates/pegcraft-gpu/src/ir.rs
   11/   24  45%  pegcraft/keyframes.py
   10/   26  38%  pegcraft/compilar/avisos.py
   10/   28  35%  pegcraft/config.py
    8/   22  36%  crates/pegcraft-gpu/Cargo.toml
    8/    8 100%  pegcraft/formato/__init__.py
    8/   50  16%  pegcraft/medir/render.py
    6/   38  15%  crates/pegcraft-render/src/main.rs
    5/    7  71%  crates/pegcraft-render/Cargo.toml
    5/  172   2%  pegcraft/analisis/lote.py
    5/    5 100%  pegcraft/planofmt/__init__.py
    3/  191   1%  pegcraft/dibujo/modelo.py
    1/    2  50%  pegcraft/__init__.py
    1/    1 100%  pegcraft/diag/__init__.py
    1/    1 100%  pegcraft/medir/__init__.py
lineas heredadas en total: 1656
```

```
crates publicos indexados: 20 | lineas (>=25 car.): 68050
crates/pegcraft-gpu/src/contexto.rs: 40 lineas del commit inicial; 2 identicas a una linea de un crate publico
     ('let texture = device.create_texture(&wgpu::TextureDescriptor {', 'vello-0.10.0')
     ('dimension: wgpu::TextureDimension::D2,', 'vello-0.10.0')
crates/pegcraft-gpu/src/main.rs: 20 lineas del commit inicial; 0 identicas a una linea de un crate publico
crates/pegcraft-gpu/Cargo.toml: 8 lineas del commit inicial; 0 identicas a una linea de un crate publico
crates/pegcraft-scene-ir/src/raster.rs: 12 lineas del commit inicial; 0 identicas a una linea de un crate publico
crates/pegcraft-gpu/src/ir.rs: 11 lineas del commit inicial; 0 identicas a una linea de un crate publico
crates/pegcraft-render/src/main.rs: 6 lineas del commit inicial; 0 identicas a una linea de un crate publico
```

Clasificación (nada se borró ni se movió):

| Archivo(s) vivo(s) con líneas del commit inicial | Clase | Razón |
|---|---|---|
| `crates/pegcraft-gpu/src/contexto.rs` (40 líneas), `src/main.rs` (20), `Cargo.toml` (8), `src/ir.rs` (11 de 672) | **derivado de una biblioteca pública** (`vello` y `wgpu`, `MIT OR Apache-2.0`; ya anotadas en `ATTRIBUTION.md`) + **escrito para este repo** | `contexto.rs` es la preparación del dispositivo `wgpu` y del `Renderer` de `vello` (API pública; 2 líneas idénticas a un ejemplo de `vello 0.10`: creación de la textura de salida); `main.rs` es la CLI. El commit inicial declara que la lógica de lectura de escenas se copió de `pegcraft-render` (mismo repositorio), y esa parte ya no vive: el modo `escena.json` se retiró. Sin copia de otro proyecto |
| `crates/pegcraft-render/src/main.rs` (6 de 38), `crates/pegcraft-scene-ir/src/raster.rs` (12 de 234), `Cargo.toml` de render | **escrito para este repo** | líneas sueltas de arranque y de uso de `tiny-skia`/`kurbo` por su API pública; sin coincidencias con el código de las bibliotecas |
| `pegcraft/medir/` (`bordes.py`, `metricas.py`, `render.py`), `pegcraft/diag/` (`laminas.py`, `solos.py`), `pegcraft/gpu/render_lote.py`, `pegcraft/keyframes.py`, `pegcraft/config.py`, `pegcraft/compilar/` (`plano.py`, `avisos.py`, `cli.py`, `plano_v2.py`), `pegcraft/__main__.py`, `pegcraft/dibujo/modelo.py`, `pegcraft/analisis/lote.py` | **escrito para este repo**, sin reglas del formato | métricas de imagen, láminas de comparación, orquestación y CLI propias; no codifican ninguna regla de Harmony (el barrido de §2.2 no halla constantes medidas) |
| `pegcraft/planofmt/` (`tensores.py`, `comun.py`), `pegcraft/formato/xmlfiel.py`, `pegcraft/compilar/residual.py`, `pegcraft/planofmt/censo_crudo.py`, `pegcraft/planofmt/exportar.py` | **escrito para este repo, con conocimiento de la forma del archivo y SIN fila de procedencia** | `xmlfiel.py` recuerda la forma léxica canónica del XML de una escena (sangría, comillas, fin de línea), `residual.py` el conjunto de archivos que forman un proyecto, `censo_crudo.py` cuenta atributos de escenas y `exportar.py` traduce a la nomenclatura de un formato externo. Todo es observación de archivos propios por la forma en que está escrito, pero **no está en `PROCEDENCIA.md` y no pasó por el método**: se declara `Obs` por autoría, no auditada |
| (ninguno) | **sin procedencia clara** | no se encontró ningún archivo vivo con código de origen desconocido o copiado de otro proyecto |

### 2.8 Historial del repositorio público ya publicado

El repositorio público ya publicado tiene dos commits y ambos contienen el horneador anterior y el evaluador de deformadores. La regeneración local los quita del árbol, pero siguen en el historial.

```
$ git -C <limpio> log --oneline origin/main
cf5bcfa dibujo: modelo de dibujo editable v1 (JSON y SVG con los datos del trazo), en desarrollo
2922652 pegcraft: estado inicial del repositorio
$ git -C <limpio> ls-tree -r --name-only origin/main | grep -E "^pegcraft/(bake|deformador)/"
pegcraft/bake/__init__.py
pegcraft/bake/apilado.py
pegcraft/bake/censo.py
pegcraft/bake/deformadores.py
pegcraft/bake/gradientes.py
pegcraft/bake/hornear.py
pegcraft/bake/matriz_causal.py
pegcraft/bake/rango.py
pegcraft/deformador/__init__.py
pegcraft/deformador/escena.py
pegcraft/deformador/esquema.py
pegcraft/deformador/evaluador.py
pegcraft/deformador/refinado.py
total: 13
$ idem en cada commit
cf5bcfa: 13
2922652: 13
$ git -C <limpio> status -sb | head -1
## main...origin/main [ahead 5]
```

**Decisión del dueño del proyecto (no se hizo nada):** (a) dejar el historial como está, (b) reescribirlo con `push --force` (quita esos archivos de los dos commits; cambia los identificadores de commit de quien ya clonó), o (c) publicar en un repositorio nuevo. Anotado también en `LIMPIEZA_PENDIENTE.md`.

## 3. Documentos actualizados (Paso 7.2)

- `README.md`: la advertencia de «envoltorio no auditado» se retiró y se reemplazó por la declaración con sus reservas; se quitaron la captura del visor retirado, los dos modos de evaluación (queda `harmony`), la sección del git subtree (ahora `tools/sincronizar_sightread.py`), la regla de «fijar por `rev`» y los tiempos de la Raspberry medidos con el horneador anterior.
- `NOTICE`: se reescribió la sección de procedencia (ya no dice «envoltorio que se irá reemplazando») y la de la familia ArtCraft (ya no es dependencia). Dice lo que la auditoría deja abierto.
- `ATTRIBUTION.md`: el encabezado y una sección final sobre lo consultado y las reglas del formato.
- `LIMPIEZA_PENDIENTE.md`: reorganizado en procedencia (4 puntos abiertos), trabajo de producto (GR05b queda en el primero; `BezierMesh`, huecos de la interfaz D11, el estudio abre `scene_ir`, empaquetado sin correr, `piece.matrix` en `mu`) y portabilidad.
- `docs/hoja-de-ruta-cleanroom.md`: nota de documento histórico con puntero a este informe. `sightread/docs/PROCEDENCIA.md`: 11 filas y la corrección de la tabla de fuentes (en sightread, commit `86cf7a5`, copiado aquí con la herramienta de §4).

## 4. Herramientas consolidadas (dos que se repitieron en cinco pasos)

Ambas con prueba y documentación (`tools/README.md`), listadas en `tools/publicar/publicar.permitidos`.

| Herramienta | Qué hace | Prueba |
|---|---|---|
| `tools/sincronizar_sightread.py` | deja `sightread/` igual al árbol commiteado de sightread en una referencia (`git archive`, la ruta de sightread por argumento, `--en-seco`, rechaza rutas que salgan del destino, sin CRLF aunque el repositorio tenga `autocrlf`) | `tools/test_sincronizar_sightread.py` |
| `tools/mutar.py` | aplica una mutación por reemplazo de texto, corre la prueba, restaura el archivo y verifica el sha256; estados `ROJO`, `SOBREVIVIO`, `NO APLICA`, `ERROR`; adapta patrones de varias líneas a CRLF; spec JSON documentada | `tools/test_mutar.py` |

Comprobación de la primera contra el árbol real (la copia de este repositorio ya es igual a la rama `paso7` de sightread, 0 escritos):

```
$ python -I tools/sincronizar_sightread.py <repo_sightread> paso7 --en-seco   (despues de quitar los __pycache__ que dejaron las pruebas)
en seco: sincronizados: 194 archivos en el origen, 0 escritos, 0 borrados
$ git status -s sightread | wc -l
0
```

## 5. Gate completo (sobre el commit indicado en cada salida)

commit a9bbbfc (cargo test corrio sobre b7aacf4; crates/ no cambio entre los dos)
$ (crates) cargo test --workspace --offline
30 bloques 'test result', todos ok: True; passed=242 failed=0 ignored=0; ultima linea: rc=0; warnings: 0
$ python -B -m unittest discover -s tests
rc=0
Ran 560 tests in 46.968s
OK
$ python -B -I -m unittest discover -s sightread/tests -t .
rc=0
Ran 297 tests in 3.877s
OK
$ python -B -I -m unittest discover -s tools/publicar
rc=0
Ran 14 tests in 3.495s
OK
$ python -B -I -m unittest discover -s tools -p test_*.py
rc=0
Ran 21 tests in 2.855s
OK
$ pegcraft ver ejemplos/escena_minima/escena.xstage 1 + tools/empaquetar/comparar_png.py contra esperado_f1.png
bytes identicos: False | formas (1080, 1920, 4) (1080, 1920, 4)
pixeles distintos: 3455 de 2073600 | max diff 2 | IoU (alfa): 1.0 | dentro de +-1: 1.0
rc=0
$ python -I -m unittest discover -s tests -p test_procedencia_bake2.py
Ran 5 tests in 0.012s
OK

## 6. Mutaciones (todas en rojo; archivo restaurado y verificado por sha256)

$ python -B tools/mutar.py spec.json --raiz .   (20 mutaciones; el nombre dice el archivo y el cambio)
mutar.py MU1 invierte ROJO/SOBREVIVIO | ROJO | FAILED (failures=4) | restaurado=True
mutar.py MU2 no restaura el archivo | ROJO | FAILED (failures=7) | restaurado=True
mutar.py MU3 ignora CRLF | ROJO | FAILED (failures=1) | restaurado=True
mutar.py MU4 el codigo de salida siempre 0 | ROJO | FAILED (failures=4) | restaurado=True
mutar.py MU5 restaurado siempre verdadero | ROJO | FAILED (failures=1) | restaurado=True
mutar.py MU6 no cuenta apariciones | ROJO | FAILED (errors=1) | restaurado=True
mutar.py MU7 no atrapa el tiempo agotado | ROJO | FAILED (errors=1) | restaurado=True
sincronizar MS1 sin autocrlf=false | ROJO | FAILED (failures=5) | restaurado=True
sincronizar MS2 no borra lo que sobra | ROJO | FAILED (failures=1) | restaurado=True
sincronizar MS3 el modo en seco escribe | ROJO | FAILED (failures=2) | restaurado=True
sincronizar MS4 reescribe lo igual | ROJO | FAILED (failures=3) | restaurado=True
sincronizar MS5 acepta rutas fuera del destino | ROJO | FAILED (failures=1) | restaurado=True
sincronizar MS6 deja carpetas vacias | ROJO | FAILED (failures=1) | restaurado=True
comparar_png MC1 ignora la fraccion a +-1 | ROJO | FAILED (failures=1) | restaurado=True
comparar_png MC2 ignora el IoU | ROJO | FAILED (failures=1) | restaurado=True
procedencia_bake2 MB1 quita la fila de GR05b | ROJO | FAILED (failures=2) | restaurado=True
procedencia_bake2 MB2 C01 con fuente render | ROJO | FAILED (failures=1) | restaurado=True
procedencia_bake2 MB3 fuente no admitida | ROJO | FAILED (failures=1) | restaurado=True
procedencia_bake2 MB4 GR05b deja de estar abierta | ROJO | FAILED (failures=1) | restaurado=True
procedencia_bake2 MB5 el codigo cita una regla sin fila | ROJO | FAILED (failures=1) | restaurado=True
ROJO: 20 de 20; restaurado=True: 20 de 20

## 7. Reglas y puntos abiertos (lo que el Paso 7 deja declarado)

| # | Qué | Por qué queda abierto | Dónde se declara |
|---|---|---|---|
| 1 | **GR05b** (cerrada con GR05c): matriz propia del degradado (`TGCO`) | confirmada con un dibujo sintético hecho en la interfaz; sesgo, espejo, asociación matriz-relleno, más de dos paradas y trazo con degradado sin medir | `pegcraft/bake2/degradados.py`, `LIMPIEZA_PENDIENTE.md` §1 |
| 2 | Quince convenciones `Compat` | no medidas; el método las admite rotuladas | `PROCEDENCIA.md`, `LIMPIEZA_PENDIENTE.md` §2 |
| 3 | Nueve `CENSO-n` y el «oráculo» | registro externo; confirmar que el oráculo es Harmony | `PROCEDENCIA.md`, `LIMPIEZA_PENDIENTE.md` §3 |
| 4 | Parciales: `R19` (solo la selección por dibujo), `R15` (una red), `CO01` sobre arte de línea, `DF02` elíptica/forma/`symmetric`, `BL03` con forma, `BL06`, `GL04` direccional, matte por luminancia | cada una avisa; ninguna inventa un valor | `LIMPIEZA_PENDIENTE.md` §4 |
| 5 | Sin implementar: `BezierMesh` (`MZ01`), texto `TGND` (`TX01`), `tGTB` de 29 B y texturas cuyo `TCTC` no se puede leer (`GR07`; las legibles se dibujan desde el paso 5m, `TX02`) | `bake2` avisa y no dibuja | `LIMPIEZA_PENDIENTE.md` §4 |
| 6 | Huecos del contrato de la interfaz (D11), el estudio abre `scene_ir` (D10), empaquetado real sin correr (pide red), `piece.matrix` en `mu` | trabajo de producto | `LIMPIEZA_PENDIENTE.md` §7 a §11 |
| 7 | Cuatro archivos del commit inicial con conocimiento de la forma del archivo y sin fila de procedencia | anteriores al método | `LIMPIEZA_PENDIENTE.md` §5, informe §2.7 |
| 8 | Historial público con `bake/` y `deformador/` | decisión del dueño del proyecto (dejar, reescribir o repositorio nuevo) | `LIMPIEZA_PENDIENTE.md` §6, informe §2.8 |

## 8. Límites de esta auditoría

- Las reglas de `bake2` se apoyan en los informes de cada paso; esta auditoría no repitió ninguna medición en Harmony (no es posible desde la sala de revisión).
- No se regeneró `<limpio>`: es del orquestador. Solo se corrió `publicar.py --en-seco`.
- El empaquetado real y `prueba_limpia.ps1` no se corrieron (piden red y compilar en release).
- La prueba de §5 de la escena mínima corrió con un `pegcraft-render` compilado de este árbol (`cargo build --release -p pegcraft-render --offline`).
