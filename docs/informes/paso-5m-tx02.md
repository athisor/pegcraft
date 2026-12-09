# Informe del Paso 5m: TX02 (relleno de textura) y TX03 (recorte por la forma)

Fecha: 01-12-2026. Rama: `lector-tx02` (base `lector` `e38074e`). Sala B. Solo se leyeron las entregas de Sala A de TX02 (`LEEME`, `regla_TX02`, `casos_TX02.json`) y, durante el trabajo, el complemento TX03 (`regla_TX03`, `casos_TX03.json`), el contrato `docs/formato/scene-ir.md` y este repositorio.

**Fuentes.** TX02 es la fuente **medida** (Harmony 24.0.2 `-batch`, una escena de trabajo; el formato del `TCTC`, en registros de varias escenas). TX03 complementa a TX02 con el recorte por la forma (medido en la huella de tres dibujos reales), la asociación por id y la precisión del formato del registro; **sus casos son derivados** del modelo de TX02, no medidos con una imagen sintética (un `.tvg` está firmado y no se puede crear): aquí se prueban como consistencia.

## Qué hacía antes y qué hace ahora

Antes, un relleno cuyo color de paleta es una textura (`TCTC`) se omitía con el aviso `GR07: … relleno de textura sin dibujar`. Ahora:

| Pieza | Cambio |
|---|---|
| `sightread` (commits `c605aa6` y `100c1d0`, rama `tctc`, sin fusionar) | decodifica el `TCTC`: `paleta[id]["textura"] = {ancho, alto, rgba}` (campo aditivo; si el registro no cuadra, la entrada sigue siendo una textura sin imagen). Pruebas sintéticas propias y filas `TX02` y `TX03` en `PROCEDENCIA.md` |
| `sightread/` de este repo | sincronizado con `c605aa6` y luego con `100c1d0` (`tools/sincronizar_sightread.py`), un commit cada uno |
| `scene_ir` (`pegcraft-scene-ir`) | **aditivo, sin subir la versión**: `source.rgba` (RGBA con alfa recto) y `filter` (`area` por omisión, `sharp_bilinear`) del nodo `image`; `rasteriza_afilado` (CPU); `Pixels.alpha`. Documentado en `docs/formato/scene-ir.md` §3.3, §11 y §13. `pegcraft-gpu` ya pasa todo nodo `image` a CPU: no cambió |
| `pegcraft/bake2/texturas.py` (nuevo) | la forma del relleno de textura: un grupo con el nodo `image` (`transform = [a/ancho, 0, 0, −d/alto, e, f + d]`, `filter: sharp_bilinear`) recortado por un matte `inside` con la **misma ruta del relleno** (TX03), y los avisos |
| `pegcraft/bake2/formas.py`, `degradados.py`, `hornear.py` | el relleno de textura se resuelve por `_relleno_textura`; la paleta declarada que dice «Texture» conserva la imagen del `.tvg`; `hornear` aplica la opacidad del READ al grupo de la textura, avisa la reducción y la deformación DF02, y declara `scene_ir` 1.2 si hay una imagen |
| `tests/test_bake2_tx02.py`, `tests/datos/tx02/` | 15 pruebas con los casos de ambas entregas |
| `crates/pegcraft-scene-ir/tests/doradas_tx02.rs` | 11 doradas analíticas del filtro, el alfa y la validación |
| `docs/informes/paso-7-auditoria.md`, `LIMPIEZA_PENDIENTE.md` | filas `TX02` y `TX03`; las texturas ya no son «sin implementar» salvo las de `TCTC` ilegible |

## La regla, como quedó

```
tctc      = TCTC | u32 L | u8 0 | u32 n | u32 ancho | u32 alto | u32 bpp = 32 | u16 0 | n bytes RGBA recto     (L = n + 19; n = ancho·alto·4)   # TX03 §4
tgco      = el TGCO cuyo id de 8 bytes es el del TCID de la textura                                                                      # TX03 §3 (clave de modelo["tgco"])
caja      = esquina inf. izq. (e, f), tamaño (a, d)  con  TGCO = (a, 0, 0, d, e, f)
pixel(X,Y)= e + a·x/ancho ,  (f + d) − d·y/alto        px = (960 + k·X·S + tx, 540 − k·Y·S + ty),  k = 0,288    # TX02
filtro    = bilineal afilado:  t' = clamp((t − 0,5)·s + 0,5, 0, 1),  s = px por texel, sobre RGBA premultiplicado
alfa      = alfa de la textura × opacity del READ                                                                 # TX02
pintar(px)= forma_del_relleno.contiene(px) ? muestra(imagen) : nada                                               # TX03 §1
```

## Avisos (lo que las entregas declaran sin medir)

| Aviso | Cuándo |
|---|---|
| `TX03: … la forma … desborda la imagen: lo que pasa fuera de la imagen no esta medido; aqui no se pinta nada` | la caja de la forma (con sus puntos de control) sale de la caja `(e, f, a, d)` |
| `TX02: … la matriz TGCO … esta girada o sesgada … no se dibuja` | `b` o `c` distintos de 0 (no hay fórmula medida) |
| `TX02: … eje negativo …; se usa la misma formula` | `a` o `d` negativos (determinante negativo): se dibuja |
| `TX02: … N rellenos de textura (M id(s)): la asociacion id -> TGCO no esta medida` | más de un relleno de textura en el dibujo; con varias matrices se asocian por orden de aparición |
| `TX02: … relleno de textura junto a trazos del mismo dibujo: no esta medido` | el dibujo trae un trazo visible |
| `TX02: la textura de … se reduce a X px por texel (< 0,5)` | al emitir, con la matriz al lienzo (no hay mipmaps; TX03 declara que TX02 no está validado ahí) |
| `TX02: la deformacion DF02 de … no mueve la imagen` | el READ tiene una deformación DF02 |
| `TX02: … no trae matriz TGCO / singular / no finita … no se dibuja` | el `TGCO` no permite colocar la imagen |

El aviso `GR07 … relleno de textura sin dibujar` queda **solo** para la textura cuyo `TCTC` no se pudo leer. Sin aviso propio (pasan por el camino de cualquier forma): `readColorArt = false` (el filtro de artes del READ) y el giro del READ (TX03 §5: la imagen gira rígida con el READ, que es lo que hace la cadena de transformaciones; signo y pivote sin medir).

## Pruebas

Los números salen de las salidas pegadas más abajo. Las entregas traen **números, no píxeles de Harmony**: el valor esperado de cada prueba de dibujo sale de un oráculo en numpy escrito aparte (el pseudocódigo de `regla_TX02.md`), con la esquina y la escala de cada caso como dato. La textura es sintética (40 × 30 texeles, rampas y tablero, generada en código). Como la caja del banco cubre el lienzo con miles de texeles y la sintética no, las pruebas de dibujo usan la **misma escala** (`a` y `d`) con la imagen centrada (`M1`); la prueba de colocación usa la esquina del banco tal cual (`M0`).

| Prueba | Casos | Resultado |
|---|---|---|
| Colocación contra el JSON (sin dibujar) | 10 de `variantes_en_harmony_vs_modelo` | esquina a 0,05 px y escala a 0,06 % |
| Dibujo contra el oráculo, tolerancia 2 niveles | los mismos 10 (escalas de peg 0,3 a 1,6; desplazamientos de 60 y −45 px) | `px_ok` 1,0000 en los 10; error máximo 0,50 niveles (premultiplicado, 8 bits) |
| Controles negativos de la entrega (tolerancia 8) | 4 | boca abajo 0,0532; esquina en `f` 0,0000; `k` = 0,30 0,6569; `k` = 0,28 0,7198: los cuatro caen por debajo de 0,9 |
| Opacidad | 44 y 100 | alfa 112 y 255 en el interior opaco (tolerancia 1) |
| Pila de alfa | textura al 44 % bajo una capa al 40 % | 169 (tolerancia 1; `1 − 0,6 × 0,56`) |
| Filtro | afilado contra bilineal puro y vecino más cercano a 3,93 px por texel | el afilado cierra (≥ 0,995); el puro y el vecino quedan por debajo de 0,95 y 0,97 |
| TX03, caso derivado | 32 muestras de la rejilla 8 × 4, tolerancia 8 por canal | dentro de la forma: el color esperado; fuera: alfa 0 |
| TX03, forma que cubre la caja | huella en pantalla | a 1 px de `caja_px_esperada` |
| TX03, asociación por id | un dibujo con un relleno de color y uno de textura | el de color sigue sólido; el de textura lleva imagen |

Los controles negativos del banco que **no** se pueden ejercitar: ninguno; los cuatro se aplican y fallan.

## Mutaciones (salida de `tools/mutar.py`)

| Mutación | Estado | Primera línea de la falla |
|---|---|---|
| textura boca abajo (`transform` con `+d/alto` y `f`) | ROJO, 46 fallas | `Lists differ: [8.53125, 0.0, 0.0, 8.53125, -6634.27, 2131.21] != [8.53125, 0.0, 0.0, -8.53125, -6634.27, 2387.15]` |
| esquina en `f` en vez de `f + d` | ROJO, 47 fallas y 1 error | `Lists differ: [… -8.53125, -6634.27, 2131.21] != [… -8.53125, -6634.27, 2387.15]` |
| bilineal puro (`t' = t`), en las doradas de Rust | ROJO, 2 fallas | `test result: FAILED. 9 passed; 2 failed` (`doradas_tx02`) |
| bilineal puro, compilado y probado de punta a punta | ROJO, 15 fallas | `AssertionError: 0.427… not greater than or equal to 0.995` |
| alfa sin la opacidad del READ | ROJO, 2 fallas | `AssertionError: np.float64(255.0) != 112 within 1 delta` |

Las cinco restauraron el archivo byte a byte (`restaurado=True`). Las mutaciones de la cuarta fila se compilaron en un directorio de destino aparte (`pegcraft_target_tx02m`).

## Gate

Con `PEGCRAFT_EXE` y `PEGCRAFT_GPU_EXE` apuntando a los binarios compilados de este árbol (`cargo build --release`):

| Comando | Salida cruda |
|---|---|
| `cargo test --workspace --offline` (en `crates\`) | `passed 264 failed 0` (suma de las líneas `test result`) |
| `python -m unittest discover -s tests` (un Python con numpy y Pillow) | `Ran 666 tests in 76.378s` · `OK` |
| `python -I -m unittest discover -s sightread/tests -t .` | `Ran 315 tests in 4.703s` · `OK` |
| `python -m unittest discover -s tools/publicar` | `escaner limpio: 1 archivos permitidos` (y `commit nuevo`) |
| `python -B tools/publicar/publicar.py --origen . --destino <limpio> --prohibidos <lista> --en-seco` sobre `8d44e4a` | `escaner limpio: 632 archivos permitidos` (0 hallazgos) |

## Límites que siguen abiertos

- **Qué pasa fuera de la imagen cuando la forma la desborda** (mosaico, estirado o nada): no se pudo medir; aquí no se pinta nada y se avisa. El corte del borde de la imagen es duro (el centro del píxel decide), sin cobertura parcial: tampoco está medido.
- **`TGCO` girado o sesgado**: no aparece en el corpus (TX03 §6); no se dibuja.
- **Varios rellenos o varias texturas por dibujo**: la asociación por orden de aparición no está medida (avisa).
- **Reducción por debajo de 0,5 px por texel**: TX03 declara que TX02 no está validado ahí (5702 × 2234 texeles a 0,445 px por texel con capas encima; 7 % de píxeles dentro de ±8). Aquí se aplica la misma fórmula y se avisa.
- **Giro del READ**: la imagen gira rígida (TX03 §5); signo y pivote sin medir.
- **Las pruebas de dibujo no comparan contra píxeles de Harmony**: comparan contra la fórmula de la regla. Que la fórmula sea la de Harmony lo dice la entrega (`px_ok` 0,995 a 1,0000 en el banco); aquí no se reproduce.
- **La opacidad del READ en un dibujo vectorial** solo se aplica a la textura (es lo medido); a los rellenos sólidos no (no estaba medido y no cambió).
- **Rendimiento**: la imagen viaja en base64 dentro del `scene_ir` (una textura de 5702 × 2234 pesa ~68 MB de texto) y se codifica una vez por dibujo y por id; no se probó con una textura de ese tamaño (no hay en el repositorio).
- **El layout del `TCTC`** de la primera lectura de TX02 (bandera + `u32` sin interpretar, 23 B de cabecera) se corrigió con TX03 (`L = n + 19`, 19 B): no se probó con un `.tvg` real (no se leen datos de producción); la prueba usa el layout de TX03.
