# Informe del Paso 5n: TX04 (textura con imagen propia: mosaico, matriz completa, filtro por eje, reducción y fuente `.tga`)

Fecha: 01-12-2026. Rama: `lector-tx04` (base `lector` `f46d5b4`). Sala B. Solo se leyó la entrega de Sala A de TX04 (`LEEME`, `regla_TX04`, `casos_TX04.json`, la imagen sintética de 96 × 64 y el modelo `tx04_modelo.py`, usado como referencia del oráculo y no copiado), las de TX02 y TX03, este repositorio y `sightread` (para el lector de `.tga`).

**Fuente.** TX04 es **medido** en Harmony 24.0.2 `-batch` sobre una escena hecha en la interfaz con una imagen sintética propia (tres `TGCO`, escalas del READ 1,0, 0,4 y 0,15). Amplía TX02 y TX03; las entregas traen números (`px_ok` del modelo contra Harmony), no los píxeles de Harmony: aquí no se compara contra píxeles de Harmony.

## Qué hacía antes y qué hace ahora

| Antes (TX02 y TX03) | Ahora (TX04) |
|---|---|
| Fuera de la imagen no se pintaba nada; aviso «desborde sin medir» | Con la fila `Texture … Tile` (o sin fila o sin modo: se asume `Tile`, con aviso) la imagen se repite con la misma matriz: `repeat: "tile"`. El recorte por la forma (TX03) se mantiene. Sin aviso de desborde en `Tile`; los otros modos conservan el aviso |
| `TGCO` solo diagonal `(a, 0, 0, d, e, f)`; girado o sesgado no se dibujaba; eje negativo avisaba | Matriz completa `X = a u + c v + e`, `Y = b u + d v + f`; giro, estirado, sesgo y espejo en x se dibujan sin aviso |
| Bilineal afilado sobre `s` px por texel; aviso por debajo de 0,5 | Filtro por eje (`sharp_box`): afilado si `s > 1`, bilineal normal si no, y **promedio de caja de 8 × 8 muestras** si algún eje mide menos de 1 px por texel. Sin aviso de reducción |
| La imagen salía del `TCTC` del `.tvg` | Manda el `.tga` de `<paleta>_textures/<id>.tga` (lo que Harmony lee en `-batch`); sin él, el `TCTC` con aviso |

| Pieza | Cambio |
|---|---|
| `sightread` (commit `3d74135`, rama `tx04`, sin fusionar) | `plt.tga` (`leer_tga`: Targa de 8, 24 y 32 bit, sin y con RLE, con origen arriba o abajo), `plt.archivo_textura` y `plt.textura` (busca el `.tga` por el **valor** del id). 10 pruebas propias; filas `TX04` y `TGA-v0` en `PROCEDENCIA.md`. Sin dependencias |
| `sightread/` de este repo | sincronizado con `3d74135` (`1a350f8`, un commit aparte) |
| `scene_ir` (`pegcraft-scene-ir`) | **aditivo, sin subir la versión**: `filter: "sharp_box"` y `repeat: "none" \| "tile"` del nodo `image` (`imagen::rasteriza_muestreo`). `tile` exige `sharp_box` (validación). `sharp_bilinear` queda igual. Documentado en `docs/formato/scene-ir.md` §3.3 y §13. `pegcraft-gpu` lo rasteriza en CPU como todo nodo `image`: no cambió |
| `pegcraft/bake2/texturas.py` | `elegir_imagen` (prioridad `.tga` frente a `TCTC`, modo de la fila, alfa), `matriz_del_relleno` (singular, espejo en y), `nodo` con `transform = [a/ancho, b/ancho, −c/alto, −d/alto, e + c, f + d]`; se quitó `aviso_de_escala` |
| `pegcraft/bake2/degradados.py`, `formas.py`, `hornear.py` | la fila `Texture` declarada lleva el archivo de su paleta, su modo y el `.tga` leído (una vez por archivo y versión); `hornear` ya no avisa la reducción |
| `tests/test_bake2_tx04.py`, `tests/datos/tx04/`, `crates/pegcraft-scene-ir/tests/doradas_tx04.rs` | 21 pruebas de Python y 10 doradas de Rust |
| `tests/test_bake2_tx02.py` | las que codificaban lo contrario se ajustaron y citan TX04 (ver abajo) |

## Decisión: `.tga` frente a `TCTC`

La regla dice que Harmony lee `<paleta>_textures/<id>.tga` junto con la fila `Texture … Tile`, y que sin esa carpeta pinta un marcador rojo y transparente con el mismo mosaico; y a la vez que la imagen de producción «se toma del `TCTC` o del `.tga`: son la misma imagen». Lo que se hizo (`texturas.elegir_imagen`):

| Caso | Qué se dibuja | Aviso |
|---|---|---|
| hay `.tga` | el `.tga` | si el `TCTC` existe y no coincide (ancho, alto o bytes): «se usa el .tga, que es la que Harmony lee en -batch» |
| hay `.tga` ilegible y `TCTC` | el `TCTC` | «el .tga … no se pudo leer» |
| fila `Texture` sin `.tga`, con `TCTC` | el `TCTC` | «Harmony pinta entonces un marcador rojo y transparente (no está medido como dibujo); aquí se usa la imagen del TCTC, que no es lo que Harmony dibuja» |
| `.tga` sin `TCTC` | el `.tga` | — |
| ninguno | nada | el aviso de GR07 de siempre |

No se emula el marcador: la entrega no mide su dibujo (tamaño y fase de los cuadros), solo dice que tiene el mismo mosaico y la misma matriz. La decisión es que el `TCTC` sirve de respaldo con aviso, porque en producción es lo que hay cuando la carpeta de texturas no viaja con la escena.

## La regla, como quedó

```
A       = [[a, c], [b, d]]                                    # TGCO = (a, b, c, d, e, f); la traspuesta [[a, b], [c, d]] no sirve (0,003 a 0,46)
X, Y    = (px − 960)/(k S) ,  (540 − py)/(k S)                # k = 0,288, S = escala del READ
(u, v)  = A⁻¹ (X − e, Y − f)                                  # u hacia la derecha, v hacia arriba, la fila 0 de la imagen en v = 1
mosaico : u ← u − floor(u) ,  v ← v − floor(v)                # con la fila Tile; sin espejo alterno ni estirado
s_u, s_v = |(a, b)| k S / ancho ,  |(c, d)| k S / alto        # px por texel por eje
peso(t, s) = clamp((t − 0,5) s + 0,5, 0, 1) si s > 1, si no t  # sobre RGBA premultiplicado
pixel   = muestra(centro)                       si min(s_u, s_v) ≥ 1
        = promedio de 8 × 8 muestras del pixel  si no
```

## Avisos (lo que sigue sin medir, o lo que se decidió sin la entrega)

| Aviso | Cuándo |
|---|---|
| `TX04: … espejo que no es el de x …` | determinante negativo con `a ≥ 0` (solo se midió `a < 0`); se usa la misma fórmula |
| `TX04: … el modo '<m>' de la fila Texture … no está medido (solo Tile)` | modo distinto de `Tile`: se dibuja una vez, sin repetir (y avisa `TX03` si la forma desborda la imagen) |
| `TX04: … no tiene fila Texture …` / `… no trae modo …` | textura sin fila en una paleta declarada, o fila sin modo: se asume `Tile` |
| `TX04: … alfa menor que 255` | la imagen no es opaca (la sintética lo era) |
| `TX04: … no coinciden …`, `… no se pudo leer …`, `… marcador rojo y transparente …` | la fuente de la imagen (tabla de arriba) |
| `TX02: … singular …` | matriz de determinante nulo: no se dibuja |
| los de TX02 que siguen | varios rellenos o texturas por dibujo, textura junto a trazos, DF02 no mueve la imagen |

Se quitaron los avisos «`TGCO` girado o sesgado no se dibuja», «eje negativo» y «reducción bajo 0,5 px por texel».

## Pruebas

**La imagen.** El PNG en base64 de `casos_TX04.json` **no es** la imagen de la entrega: decodifica a 4896 píxeles distintos de 6144 (casi todos transparentes) frente a `textura_sintetica_96x64.png`, que sí es la opaca que describe `textura.nota`. Un repositorio público no admite `.png` (el escáner lo rechaza por tipo), así que la prueba **genera** la imagen con la descripción (R = x·255/95 y G = y·255/63 con división entera, B = 128 o 40 en damero de 8 × 8, marcas roja de 24 × 8 arriba-izquierda y azul de 8 × 8 abajo-derecha) y comprueba que su sha256 es el de los píxeles del PNG de la entrega. Conviene corregir el base64 del JSON en Sala A.

Los valores esperados salen de un oráculo en numpy escrito aparte (el pseudocódigo de `regla_TX04.md`), con las matrices y las escalas de los casos como datos. La imagen es la sintética de la entrega. La forma de cada caso es un rectángulo de 960 × 540 px del lienzo; la comparación deja fuera 2 px a cada lado del borde de la forma (cobertura parcial del recorte).

| Prueba | Casos | Resultado |
|---|---|---|
| Los 3 `TGCO` a las 3 escalas (9 horneados de punta a punta) contra el oráculo, tolerancia 2 niveles | `a_espejo_x`, `b_giro_68`, `c_giro_18_est` × escalas del READ 1,0, 0,4 y 0,15 | `px_ok` 1,00000 en los 9 (mínimo `peor px_ok(tol 2) = 1.00000`); **error máximo 0,52 niveles** (premultiplicado, 8 bits) |
| `s` de cada caso a escala 1,0 | los 3 | coincide con el de la entrega a 0,01 (`(0,97; 2,88)`, `(2,88; 2,88)`, `(4,21; 2,88)`) |
| Controles negativos de la entrega, tolerancia 8 | convención traspuesta, sin mosaico, `k` = 0,286 y 0,290 × 3 `TGCO` | los 12 caen por debajo de 0,9 |
| Mosaico: marca roja y marca azul de la imagen, en repeticiones lejanas del giro de 68 grados | ≥ 6 copias de cada una | igual color (3 niveles) y rojo ≠ azul |
| Transformación del nodo `image` | los 3 `TGCO` | `[a/an, b/an, −c/al, −d/al, e + c, f + d]`; cuatro texeles caen en la fórmula de la regla |
| Fuente de la imagen | 7 | `.tga` manda; igual no avisa; sin `.tga` usa el `TCTC` con aviso; `.tga` ilegible; ni uno ni otro: GR07; nombre `.TGA` en mayúsculas |
| Doradas de Rust (`doradas_tx04.rs`, ruta rápida y lenta con el mismo byte) | 10 | mosaico a los dos lados, borde de 1 px entre repeticiones, espejo, giro de 90°, sesgo, afilado con `s > 1`, promedio de caja (gris 128 ± 6) con un eje reducido, validación, matriz singular |

Pruebas de TX02 que se ajustaron por TX04: la forma de las de dibujo pasó de «más ancha que la imagen» a la caja del `TGCO` (con mosaico una forma más ancha muestra las repeticiones) y comparan sin 2 px del borde; el oráculo de TX02 es por eje y usa el promedio de caja con un eje bajo 1 px por texel (los casos de escala 0,3 y 0,4 del banco de TX02 estaban en ese régimen); el filtro del nodo es `sharp_box`; el `TGCO` girado, sesgado o con eje negativo se dibuja sin aviso; el aviso de reducción ya no existe.

## Mutaciones (salida de `tools/mutar.py`)

| Mutación | Estado | Primera línea de la falla |
|---|---|---|
| sin mosaico en el nodo (`repeat` no se escribe) | ROJO, 3 errores | `Ran 1 test in 0.005s` · `FAILED (errors=3)` |
| sin mosaico en el rasterizador (`repetir = false`) | ROJO, 10 fallas | `AssertionError: 0.0 not greater than or equal to 0.999` |
| matriz traspuesta (`b` y `c` cambiados en el `transform`) | ROJO, 3 fallas | `AssertionError: -4.491149999999999 != 10.921375000000001 within 1.0921375000000001e-08 delta` |
| espejo ignorado (`a = abs(a)`) | ROJO, 1 falla | `AssertionError: 8.0753 != -8.0753 within 8.075300000000001e-09 delta` |
| afilado también para `s < 1` (`peso_eje` con `s > 0`) | ROJO, 5 fallas | `AssertionError: 0.6626647099231874 not greater than or equal to 0.999` |
| sin promedio de caja (muestra puntual con un eje reducido) | ROJO, 6 fallas | `AssertionError: 0.1325700212327484 not greater than or equal to 0.999` |
| `TCTC` antes que el `.tga` | ROJO, 3 fallas | `AssertionError: False is not true : []` |

Las siete restauraron el archivo byte a byte (`restaurado=True`). Las de Rust compilaron en un destino aparte (con una mutación que no compila el auxiliar sale con 97, que no cuenta como ROJO).

## Gate

Con `PEGCRAFT_EXE` y `PEGCRAFT_GPU_EXE` apuntando a los binarios compilados de este árbol (`cargo build --release`):

| Comando | Salida cruda |
|---|---|
| `cargo test --workspace --offline` (en `crates\`) | `passed 274 failed 0` (suma de las 34 líneas `test result`; eran 264 antes de las 10 doradas de TX04) |
| `python -m unittest discover -s tests` (un Python con numpy y Pillow) | `Ran 698 tests in 283.406s` · `OK` (el informe del paso 5m daba 666 sobre una base anterior de `lector`) |
| `python -I -m unittest discover -s sightread/tests -t .` | `Ran 325 tests in 5.115s` · `OK` (eran 315) |
| `python -m unittest discover -s tools/publicar` | `Ran 14 tests in 4.108s` · `OK` |
| `python -m unittest discover -s tools -p test_mutar.py` | `Ran 11 tests in 1.686s` · `OK` |
| `python -B tools/publicar/publicar.py --origen . --destino <limpio> --prohibidos <lista> --en-seco` sobre el commit de TX04 | `escaner limpio: 640 archivos permitidos` (0 hallazgos; la primera corrida frenó un `.png` de datos, que se quitó) |

## Límites que siguen abiertos

- **No hay `.tga` real**: el lector sigue la convención pública de Targa (cabecera de 18 B, tipos 2/3 y 10/11, BGR(A), bits de origen). La entrega solo da el tamaño del archivo medido (23 714 B para 96 × 64; un TGA RLE de 32 bit de la misma imagen hecho con Pillow pesa 23 740 B, así que es plausible pero no está verificado byte a byte). El nombre del archivo se busca por el valor del id porque la entrega no dice cómo lo escribe Harmony.
- **El marcador rojo y transparente** de la fila sin archivo no se dibuja (se usa el `TCTC` con aviso).
- **Espejo en vertical** (`a ≥ 0` con determinante negativo): misma fórmula, con aviso. **Modos de la fila distintos de `Tile`**, **alfa < 255**, la reducción con la forma recortando el mosaico en diagonal o con otras capas encima: sin medir.
- **El promedio de caja es en los dos ejes** cuando solo uno mide menos de 1 px por texel (es lo que hace el modelo de Sala A y lo que midió 0,96 en el caso `a_espejo_x` a escala 0,4); la variante por eje separable no está medida.
- **El número de muestras** de la caja (8 × 8) es una elección: 4 × 4 y 8 × 8 no se distinguen en la entrega (0,95 a 0,99); se tomó 8 por el caso de 0,15 px por texel (0,948 contra 0,9895).
- **Las pruebas de dibujo no comparan contra píxeles de Harmony**: comparan contra la fórmula de la regla. Que la fórmula sea la de Harmony lo dice la entrega (`px_ok` 0,95 a 1,0000).
- **Rendimiento**: la reducción hace 64 muestras por píxel en toda la ventana antes de que el recorte por la forma las descarte, y el mosaico no tiene caja; no se midió con una textura de producción (no hay en el repositorio) ni se acotó la ventana a la caja de la forma.
- **Sin cambios** en `pegcraft-gpu` (pasa todo nodo `image` a CPU) y en `sharp_bilinear`, que sigue disponible para quien ya lo usa.
