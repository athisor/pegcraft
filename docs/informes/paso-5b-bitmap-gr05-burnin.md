# Informe del Paso 5b: mapa de bits (BMP01, BMP02), degradado con matriz (GR05b), BurnIn sin imagen (BI04, BI05) y capa de texto (TX01)

Fecha: 30-11-2026. Rama: `lector-resto` (base `lector`, commit `fd17dd4`). Sala B: solo se leyeron el plan, la entrega de Sala A del «resto» (`LEEME`, `regla_BMP01`, `regla_BMP02`, `regla_GR05b`, `regla_TX01`, `regla_BI04`, `medicion_*.json`, `specs/`, `png/`) y este repositorio (`pegcraft/bake2/`,
`sightread/`, `crates/pegcraft-scene-ir`, `crates/pegcraft-render`, `tests/`, `docs/`). No se abrió ni importó `pegcraft/bake/`, `pegcraft/deformador/` ni `pegcraft/planofmt/` (la única vez que corre `bake/`, indirectamente, es `pegcraft ver --motor v1` en la comprobación de la escena mínima).

**Procedencia de GR05b.** `gr/medicion_GR05b_vectores.json` trae números tomados de dibujos de producción (matrices `TGCO`, colores de paradas). Se usó **solo para verificar en local** (fuera del repositorio) y no se copió nada de él: las pruebas del repo usan matrices y colores inventados y el modelo
`p = (u, v) M + o` escrito aparte del código (ver «Números»). La regla queda con fuente **«Harmony (render), ajuste sobre dibujos existentes; pendiente de confirmación sintética»**.

## Arquitectura

| Pieza | Cambio |
|---|---|
| `docs/formato/scene-ir.md` | **v1.2 (aditivo)**: §3.3 nodo `image`, validación (§9), tolerancias (§10), reservado (§11), historial (§13). Un documento 1 o 1.1 rinde igual |
| `crates/pegcraft-scene-ir/src/imagen.rs` (nuevo) | base64, lector de PNG (solo color), rasterizado de **área exacta** (intervalos para matrices sin giro; recorte poligonal de cada texel contra el cuadrado del píxel para el resto) |
| `…/model.rs`, `raster.rs`, `fast.rs`, `lib.rs` | `Node::Image(ImageNode)`; `resolve_images`, `parse_en`, `render_json_en`; las dos rutas llaman a la **misma** `rasteriza` (el valor de un píxel no depende de la ventana) |
| `crates/pegcraft-render/src/main.rs` | `scene-ir` lee las imágenes `path` junto al documento |
| `pegcraft/bake2/bitmap.py` (nuevo) | lector de TGA (24/32 bits, sin comprimir y RLE, alfa descartado) y `colocacion` (BMP01) |
| `pegcraft/bake2/hornear.py` | `mapa_de_bits` → nodo `image`; BI04 (factor ×2); TX01 (un aviso por escena); `scene_ir` 1.2 solo si hay imagen |
| `pegcraft/bake2/degradados.py`, `formas.py` | GR05b: `matriz_del_relleno`, `ruta_en_marco`, `forma_degradada(..., matriz)`; `con_media_celda` con matriz general |
| `pegcraft/bake2/texto.py` | BI05: una caja por línea, unidas (`union_de_cajas`); constantes BI04 |

## Reglas → código

| Id | Qué dice | Dónde |
|---|---|---|
| BMP01 colocación | página `P = 2 f` campos por lado (`f` = `fieldChart` del elemento); `CENTER_FILL` `u = max`, `CENTER_FIT` `u = min`, `ASIS` alto = alto del lienzo, `CENTER_FIRST_PAGE` borde izquierdo de la página (defecto si falta el atributo); origen arriba a la izquierda | `bitmap.colocacion` |
| BMP01 cadena | `scale`, `offset` (60 px / 45 px por unidad), `angle`, PEG y cámara como cualquier READ | `hornear.nodo_mapa`: `cam.a_pixeles(mundo · colocación)` |
| BMP01 opacidad | `opacity` 40 → alfa 102 y el color no cambia | `nodo_mapa` (`opacity = valor/100` del nodo `image`) |
| BMP01 solo `.tga` | el mismo contenido como `.png` no se dibuja | `_Contexto.mapa_de`: extensión del READ ≠ `tga` → aviso y sin READ |
| BMP02 filtrado | promedio de área exacto; no es vecino más cercano ni bilineal; `textureFilter` no cambia nada | `imagen::rasteriza` (contrato §3.3) |
| BMP02 alfa | el alfa del TGA no se lee | `bitmap.leer_tga` descarta el canal; el nodo `image` es opaco |
| GR05b | `p = (u, v) M + o`; lineal `t = u`; radial `t = |(u, v)|`; el `TGCO` manda sobre la caja de GR01 y se quita el aviso GR05 | `degradados.forma_degradada(matriz)` (`transform = TGCO` tal cual: el orden `(xx, xy, yx, yy, ox, oy)` es el de `scene_ir`); geometría en `(u, v) = (p − o) M⁻¹` (`ruta_en_marco`) |
| GR05b unidad | 1 unidad = 0,288 px (1920×1080, `fieldChart` 12) | no se escribe: la deriva la cadena de transformaciones (`escala_dibujo` = `fieldChart/1875 · ky` mu) |
| BI04 | entrada nada, PEG, PEG de PEG o READ: el bloque ×2 respecto del centro y el desplazamiento del PEG ×2; la tarjeta lo anula | `hornear.fx_burnin` (`f = BI04_FACTOR_SIN_TARJETA`; `matriz_cadena(..., f·posición)`) |
| BI05 | una caja por línea (izquierda −0,3 S', derecha +0,4 S', paso 0,79 S'), unidas | `texto.nodos_burnin` + `union_de_cajas` (rectángulos del mismo sentido, `nonzero`: la unión, sin sumar alfa) |
| TX01 | `TGND` vive en la capa de línea y no llega al render del banco: no se dibuja; un aviso por escena con la cuenta | `degradados.avisos_residuales` marca `TX01:`; `hornear.aviso_tx01` los suma |

## Decisiones y por qué

1. **El contrato no sabe de campos ni de reglas de alineación.** `image` lleva solo texeles y una matriz ya resuelta; la colocación de BMP01 vive en `bake2/bitmap.py`. Así el contrato sigue sin constantes implícitas (principio 1).
2. **Área exacta, no muestreo.** Para cualquier matriz el píxel es la suma de `área(píxel ∩ texel) · color`. Con matrices sin giro es el producto de dos solapes de intervalos; con giro o sesgo se recorta el paralelogramo de cada texel. Una prueba interna fuerza la ruta poligonal sobre una matriz sin giro y exige el mismo resultado (`< 1e-4`).
3. **Las dos rutas comparten el rasterizado.** `rasteriza(…, ventana)` suma los texeles en un orden fijo y solo depende del píxel, no de la ventana pedida: la ruta lenta (lienzo completo) y la rápida (ventana acotada) dan los mismos bytes, que es lo que exige `equivalencia_rapido.rs`.
4. **`image` sin alfa propio.** BMP02 midió que el alfa del TGA no se lee. Para un PNG `path` se descarta también el alfa (el color de un píxel transparente se conserva, sin premultiplicar).
5. **Fuente embebida (`rgb` en base64) desde `bake2`.** Es la única forma de que el `scene_ir` sea autocontenido sin escribir archivos junto a la escena (`pegcraft ver` lo deja en una carpeta temporal). Una imagen de 1920×1080 pesa ~8,3 MB de JSON.
6. **Un READ es mapa de bits si no existe su `.tvg`.** La extensión del READ (`drawing/customName/extension`, por omisión `tga`) y el archivo `elements/<carpeta>/<carpeta>-<dibujo>.<ext>` deciden. Los elementos de las mediciones declaran `pixmapFormat=2`/`vectorType=2` (el generador sintético), así que esos atributos no sirven de criterio.
7. **GR05b: el `TGCO` entra tal cual.** El orden `(xx, xy, yx, yy, ox, oy)` coincide con el de `scene_ir`, por lo que la forma lleva `transform = TGCO` y su geometría se expresa en el marco del degradado; el degradado sigue siendo el canónico. La media celda (GR03) se generaliza a una parte lineal cualquiera: con la caja diagonal da lo de antes.
8. **La identidad no cuenta como matriz.** `tvg_minimo` escribe un `TGCO` identidad por color; un `.tvg` real trae siempre el marco, y una matriz identidad real es degenerada para un degradado de 1 unidad.
9. **BI04 también al READ.** La regla dice «nada, PEG, PEG de PEG o READ». Con un READ el factor ya valía para la escala; ahora también para el desplazamiento del PEG que lo precede (matriz total = 2 × cadena), por la misma frase de la regla.
10. **BI05: alto de caja medido, no el de la fórmula escrita.** La entrega da `alto = 0,79 S' + 0,72 S' (54 px)`, pero las filas medidas con tres líneas (caja 2: 52 filas) y BI02 dan `0,4 S'` bajo la línea base y `0,44 S'` sobre la tinta de la primera línea (≈ 1,45 S'): se conserva BI02 (la prueba de BI02 sigue en verde) y todas las cajas llevan el mismo alto.

## Lo que queda con aviso (no medido) y pendientes

- **GR05b, confirmación sintética pendiente.** La regla se ajustó sobre dibujos existentes (Harmony (render)). Sin medir y con aviso: **sesgo** (filas no ortogonales), **espejo** (`det < 0`), **asociación de matriz y relleno** (por orden de aparición; con una sola matriz se usa en todos los rellenos del color), matriz singular (vuelve al marco de GR01) y **trazo con degradado** (se omite, GR05).
- **BMP01.** `ASIS` solo medido con `fieldChart` 12 (aviso con otro valor). No se distinguió si manda el `fieldChart` del elemento o el de `customName` del READ: se usa el del elemento. La perspectiva de un bitmap bajo un PEG con Z, la rotación con pivote y el zoom de cámara ≠ 1 no están medidos (avisos de zoom y de DF02/DC01). `opacity` solo se implementa para mapas de bits (en los vectoriales sigue sin hacerse, como antes).
- **BI04.** Medido con un PEG sin imagen; la extensión a «PEG antes de un READ» (desplazamiento ×2) sale de la letra de la regla. Z del PEG: ≤ 0,01 no cuenta (el banco trae 0,004); Z = +3 sigue sin medirse para este caso (la caja medida salió recortada).
- **TX01.** Si algún día el texto llega al render, falta medir su geometría (el aviso lo dice).
- **Contrato.** `png` pasa a ser dependencia de ejecución de `pegcraft-scene-ir` (ya estaba en el `Cargo.lock`); `tiny_skia::Pixmap::decode_png` ya no se usa.

## Números

Todos salen de las salidas crudas de los comandos de esta tabla (ver el commit); ningún número de las reglas se copió sin una prueba que lo compruebe.

| Comando | Resultado |
|---|---|
| `cargo test --workspace` (`crates/`) | `pegcraft_scene_ir` (lib) 4 passed; `degradados_harmony` 20; `doradas` 37; `doradas_v1_1` 13; `doradas_v1_2` 20; `equivalencia_rapido` 12; `roundtrip` (ui-contract) 5; `comandos` (ui-mock) 41; sin fallos |
| `python -I -m unittest discover -s sightread -t . -p "test_*.py"` | `Ran 316 tests … OK` |
| `python -m unittest discover -s tests` (Python con numpy, Pillow, scipy y fontTools) | `Ran 515 tests … OK (skipped=5)` |
| `python -B -m unittest discover -s tools/publicar -p "test_publicar.py"` | `Ran 14 tests … OK` |
| `pegcraft ver ejemplos/escena_minima/escena.xstage 1 -o … --bg gris` | v1: diferencia máxima 0 contra `esperado_f1.png`; v2 (`--motor v2`): `px_ok` 1,0 (`px_ok_T0` 0,9983) |
| Verificación local de GR05b con los vectores de la entrega (no se versiona ni se copia) | 24 puntos (12 por caso, lineal y radial): error máximo por canal 0 niveles frente al color de Harmony |
| Mutaciones en rojo (una por regla; salidas en el mensaje de entrega) | CENTER_FILL como FIT: 1 prueba en rojo; filtrado vecino más cercano: 4 de `doradas_v1_2`; matriz GR05b transpuesta: 9 de `TestGR05b`; BurnIn sin ×2: 5 de `test_bi04*`; caja envolvente: 3 de `test_bi05*` |
| `grep` de los números de `medicion_GR05b_vectores.json` en las líneas agregadas (216 números buscados) | 4 coincidencias (`0.05`, `0.79`, `1080`, `1920`: constantes públicas de BurnIn y la resolución), ninguna matriz, color ni coordenada de los vectores |
| `publicar.py … --en-seco` (tras el commit) | 0 hallazgos |
