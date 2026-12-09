# Informe del Paso 5c: Apply-Peg-Transformation (BMP03), Colour-Override (CO01) y resolución de paletas (PL01)

Fecha: 30-11-2026. Rama: `lector-pegapply` (base `lector`, commit `be28837`). Sala B: solo se leyeron el plan, la entrega de Sala A (`LEEME`, `regla_BMP03`, `regla_CO01`, `regla_PL01`, `medicion_*.json`, `specs/`, `png/`) y este repositorio (`pegcraft/bake2/`, `sightread/`, `crates/`, `tests/`, `docs/`). No se abrió ni importó `pegcraft/bake/`, `pegcraft/deformador/` ni `pegcraft/planofmt/` (la única vez que corre `bake/`, indirectamente, es `pegcraft ver --motor v1` en la comprobación de la escena mínima).

**Procedencia.**
- **BMP03** se midió en Harmony 24.0.2 `-batch` sobre escenas sintéticas (las `specs/` de la entrega, una escena por caso, con una imagen de prueba de cuatro cuadrantes): fuente **Harmony**. Las pruebas del repo reutilizan esas especificaciones tal cual (`tests/datos/bmp03/`) y solo los centroides y cajas medidos (`tests/datos/bmp03_medido.json`, 42 casos, ningún número de producción).
- **CO01** se midió sobre **un dibujo de producción** (`medicion_CO01.json` no se copió al repositorio): la regla queda con fuente **«Harmony (render), dibujo existente; pendiente de confirmación sintética»**. Las pruebas del repo usan un dibujo propio de rectángulos con ids y colores inventados y comprueban las **relaciones** de la regla (unión, intersección, vacío, antes de apilar), no sus cifras.
- **PL01** se observó con `sightread` (fuente **Obs**) y su efecto en el horneador se comprueba con un `.tvg` y una `.plt` inventados. No se copió ningún id de caso del banco ni nombre de escena.

## Qué cambia

| Pieza | Cambio |
|---|---|
| `pegcraft/bake2/apilado.py` | `_peg_apply` (BMP03), `_color_override` (CO01), `_mapear` (copia una capa aplicando una función a cada hoja de su árbol: composites bitmap y efectos incluidos). Constructor con `aplicar_peg` |
| `pegcraft/bake2/hornear.py` | `hoja_con_peg` (BMP03 R2: matriz y Z del PEG delante de la cadena); `formas_por_arte(ref, colores)` (CO01) con caché por `(archivo, colores)`; `declaradas_de` (PL01). Se quita el aviso «BMP01 se midió con la cámara de omisión» (BMP03 midió la cámara movida) |
| `pegcraft/bake2/coloroverride.py` (nuevo) | lectura de `renderMode` y de la lista `selectedColors` del nodo (ids normalizados a 16 hex) |
| `pegcraft/bake2/formas.py` | `por_arte_del_modelo(m, etiqueta, paradas, colores, declaradas)`: paleta declarada (PL01) y filtro por id (CO01, con un centinela único por color y restitución del RGB real) |
| `pegcraft/bake2/degradados.py` | `paletas_declaradas` (todas las filas `Solid`/`Gradient`/`Texture`, la de la escena gana) y `modelo_con_paleta_declarada`; `paradas_de_paleta` pasa a ser un filtro de la anterior |
| `pegcraft/bake2/constantes.py` | `PEG_APPLY3_V2` y `COLOR_OVERRIDE_TVG` entran en `TIPOS_RECORTE`; constantes BMP03 / CO01 |
| `tests/test_bake2_5c.py`, `tests/datos/bmp03/`, `tests/datos/bmp03_medido.json` | 42 pruebas (ver «Números») |

## BMP03: lo que hace el horneador

`M = M_peg_apply . M_cadena . M_read`. El PEG del puerto 2 del Apply es el padre **más externo** de la cadena de la imagen, en 3D: su matriz (con sus propios padres) se multiplica por la izquierda y su Z se **suma** a la de la cadena, de modo que la perspectiva de C01 (`12 / (12 - z)` con la Z total) amplifica también su traslación (a Z 5,696, 5,42 campos del Apply se ven como `5,42 · 60 · 12 / (12 - 5,696)` px: prueba `test_r2_la_perspectiva_amplifica_la_traslacion_del_apply`). Se aplica a cada hoja `READ` del árbol que llega por el puerto 0, con o sin un COMPOSITE aplanado en medio (`a01 = a02`), vale igual para bitmap y vector, y también actualiza lo que usan los efectos (`S`, `cadena_mu`, `campos`).

Se deja pasar la imagen sin cambio, sin aviso, en lo que la regla midió: Apply **apagado** (`a10`), **sin PEG** en el puerto 2 (`a12`) o con el PEG **solo en el puerto 1** (`a11`).

**Lo no medido se avisa** (`BMP03: …`, una vez por escena): varios `READ` por el puerto 0 («se mediría como una sola imagen aplanada»; el PEG se aplica a cada uno), un PEG animado en el puerto 2 (se evalúa en el fotograma), una tarjeta o un matte en la imagen (no se transforman), un puerto 2 que no trae un PEG, una cadena del PEG sin matriz, y un apilador construido sin `aplicar_peg` (`PEG_APPLY3_V2 … sin aplicar`).

**Nada se cruza en silencio.** Cualquier nodo de un tipo sin regla en el camino de la imagen se sigue contando y avisando por tipo (`avisos_de_cruce`: «`T`: n nodo(s) … se cruzan por el puerto 0 sin aplicar su efecto»); lo fija `test_un_nodo_de_tipo_desconocido_en_la_cadena_de_dibujo_siempre_avisa` (mutación M12: en rojo si se quita la cuenta). El Apply tampoco puede volver a ignorarse sin aviso: o se aplica, o avisa.

## CO01: lo que hace el horneador

Con `renderMode = RenderSelectedColors` (o sin `renderMode`) el nodo es un **filtro por id de color antes de apilar**: la hoja se dibuja solo con las formas (relleno **y línea**) cuyo color está en la lista; los colores elegidos conservan su RGB de paleta (CO01 1). Se compara por `id` (el atributo `palette` no cuenta, CO01 2). Una lista = unión; dos nodos **en serie** = intersección de listas (se acumula en `datos["colores"]` de la hoja); **en paralelo** cada camino lleva su copia filtrada y el COMPOSITE las suma = unión (CO01 3). Lista vacía o id que el dibujo no usa = vacío (CO01 4). Como el filtro está en la hoja, lo que tapaba deja de tapar (CO01 5). `selectedOnly = false` y `applyToMattePorts = true` no cambian nada (CO01 6).

Para saber qué id pintó cada forma, con filtro activo **todos** los colores de la paleta se cambian por un centinela único (como ya se hacía con los degradados) y al emitir se restituye el RGB real; el negro por omisión (`…03`, sin entrada de paleta) cuenta como ese id. Un relleno con degradado quitado cuenta igualmente para asociar la matriz `TGCO` por orden de aparición (GR05b).

**`RenderAllButSelectedColors` no tiene efecto medido:** se declara con un aviso (`CO01: … con renderMode = RenderAllButSelectedColors: sin efecto medido (la imagen sale sin cambio)`) y la imagen pasa. Un mapa de bits o una tarjeta bajo el nodo (no hay ids de color de dibujo) también pasan con aviso.

## PL01: de dónde salía el color equivocado

`pegcraft/bake2/formas.py::por_arte_del_modelo` pedía el SVG a `sightread.tvg.a_svg(modelo)` con **`modelo["paleta"]` = la copia de paleta (TPAL) que el `.tvg` lleva por dentro**. Las paletas declaradas (`PALETTE_LIST` / `.plt`) solo se consultaban para los ids de **degradado** (`degradados.paradas_de_paleta` filtraba las filas `Gradient`); un id de relleno **sólido** nunca miraba la `.plt`. Por eso el color no cambiaba al editar la paleta declarada, y por eso un id que la copia interna del dibujo no traía quedaba sin pintar. No es un hueco de `sightread.plt`.

Corrección (PL01 y PLT-v0 §5-§7): el color de un id sale de las paletas **declaradas** de la escena y del elemento (la de la escena gana sobre la del elemento; entre paletas del mismo ámbito, la primera; una no declarada o sin archivo no se carga); la copia interna solo vale para un id que ninguna declarada define. Una fila `Gradient` declarada manda sobre un sólido interno (se dibuja el degradado) y el alfa sale de la paleta declarada. Las dos rutas de color (sin y con los centinelas de CO01) usan la misma función. Sin tocar: texturas (siguen omitiéndose con aviso, GR07) y la matriz propia del degradado (GR05b, pendiente de confirmación sintética).

## Números

Todos salen de las salidas crudas de los comandos de esta tabla.

| Comando (en el worktree `lector-pegapply`) | Resultado |
|---|---|
| `cargo build --release --manifest-path crates/Cargo.toml` | `Finished 'release' profile [optimized] target(s) in 1m 13s` |
| `cargo test --workspace` (`crates/`) | `pegcraft_gpu` `paridad` 11 passed; `pegcraft_scene_ir` (lib) 4; `degradados_harmony` 20; `doradas` 37; `doradas_v1_1` 13; `doradas_v1_2` 20; `equivalencia_rapido` 12; `roundtrip` 5; `comandos` 41; sin fallos, `rc=0` |
| `python -I -m unittest discover -s sightread -t . -p "test_*.py"` | `Ran 316 tests … OK` |
| `python -m unittest discover -s tests` (Python con numpy, Pillow, scipy y fontTools) | `Ran 557 tests … OK (skipped=5)` |
| `python -B -m unittest discover -s tools/publicar -p "test_publicar.py"` | `Ran 14 tests … OK` |
| `python -m unittest discover -s tests -p "test_bake2_5c.py"` (el mismo Python) | `Ran 42 tests … OK` |
| La misma suite nueva contra el código de antes (`be28837`, solo se retiraron los 5 `.py` de `bake2` que cambian) | `Ran 42 tests … FAILED (failures=41, errors=3)` (Rojo del TDD: Apply, filtro de CO01 y paleta declarada) |
| `pegcraft ver ejemplos/escena_minima/escena.xstage 1 --bg gris` (`--motor v1` y `--motor v2`) | v1: diferencia máxima 0 contra `esperado_f1.png`; v2: `px_ok` (T = 8) 1,0000, diferencia máxima 2 niveles |
| Error de los centroides de cuadrante contra lo medido en Harmony (16 cadenas `z` + 2 con cámara movida + 14 con Apply + 2 con PEG de padre propio) | todos < 0,5 px (tolerancia de la prueba), con cuadrantes visibles comprobados |
| Opacidad 40 | `round(0,4 · 255) = 102`, igual a lo medido (`alfa_max` 102) bajo cadena con Z |
| Cajas del vector (`v03 v05 v08 v09 v10 v11 a09`) | dentro de 2,5 px de la caja medida (mapeando la del control con `T · T00^-1` del propio horneador) |

### Mutaciones en rojo (una por regla; el archivo se restaura por sha256 y se verifica)

Salida del script de mutaciones de la sesión (aplica un cambio al fuente, corre `test_bake2_5c.py`, restaura):

| Mutación | Resultado |
|---|---|
| M1 Apply ignorado (pasa la imagen sin PEG) | `FAILED (failures=20)` |
| M2 Apply sin su Z (traslación no amplificada: «2D sobre pantalla») | `FAILED (failures=3)` |
| M3 Apply como padre **interior** (después de la cadena del READ) | `FAILED (failures=10)` |
| M4 Apply apagado se aplica igual | `FAILED (failures=3)` |
| M5 solo cuenta el PEG del puerto 1 | `FAILED (failures=22)` |
| M6 CO01 en serie = unión (sin intersección) | `FAILED (failures=1)` (`…dos_nodos_en_serie_son_la_interseccion…`) |
| M7 CO01 sin filtro (la lista se ignora) | `FAILED (failures=7)` |
| M8 CO01 no quita los rellenos no elegidos (filtro de relleno apagado) | `FAILED (failures=5)` |
| M9 id de CO01 mal normalizado | `FAILED (failures=4)` |
| M10 PL01 paleta interna en vez de la declarada | `FAILED (failures=7, errors=1)` |
| M11 PL01 gana la del elemento | `FAILED (failures=1)` (`…la_de_la_escena_gana_sobre_la_del_elemento`) |
| M12 un nodo sin regla se cruza sin aviso | `FAILED (failures=1)` |

## Decisiones y supuestos

1. **La estructura XML de `COLOR_OVERRIDE_TVG` se supone.** La entrega dice que el nodo lleva `selectedOnly`, `renderMode`, `applyToMattePorts` y `selectedColors` de `<color id palette name>` «en `options`», pero no trae el XML. La lectura (`coloroverride.py`) busca esos elementos **por nombre en todo el módulo**, sin distinguir mayúsculas, y normaliza el id (`0x…` o hex, cualquier caja) a 16 hex minúsculas. Si no encuentra `selectedColors`, **avisa y deja pasar la imagen** en vez de vaciarla (prueba `test_un_nodo_sin_lista_reconocible_avisa_y_pasa_la_imagen`). Las pruebas escriben el nodo con la forma supuesta (`<selectedColors><color id=…/></selectedColors>` dentro de `<options>`). **Hay que confirmarla con un nodo real (Sala A).**
2. **El filtro actúa sobre la hoja, no sobre la imagen aplanada.** Equivale a «antes de apilar» y a la unión en paralelo; con una mezcla entre el nodo y el COMPOSITE (matte) no está medido y no se transforma.
3. **BMP03 aplica el PEG a cada READ** cuando hay varios (la regla solo midió uno) y lo avisa; una tarjeta no se mueve (CC01) y también se avisa.
4. **Se quitó el aviso de zoom de BMP01** para el mapa de bits: BMP03 (`serie_cam`) midió una cámara con offset, z 9, giro y PEG de cámara y da el mismo resultado (prueba `test_r1_con_camara_movida_da_lo_mismo`). Los avisos de zoom de DF01/DF02/DC01 y de BL02 siguen.
5. **El filtro de CO01 carga las formas dos veces** (con y sin filtro; una por cada conjunto de colores distinto y cacheadas): el costo es el del `.tvg`, no del render.
6. **El marcador blanco de la imagen de prueba es de 2 × 2 px** (el de las pruebas de BMP01 es de 4 × 4): con 2 × 2 el centroide del cuadrante rojo coincide con lo medido a < 0,5 px.

## Pendientes

- **CO01**: confirmación sintética (la regla se midió sobre un dibujo de producción) y el XML real del nodo (supuesto 1). Sin medir: máscara en el puerto 1 de un READ bajo el nodo, `applyToMattePorts = true` **con** matte, el trazo con degradado elegido, y un mapa de bits bajo el nodo.
- **BMP03**: varios READ o composites no aplanados en el puerto 0, columnas animadas en el PEG del puerto 2 y otros puertos del nodo (todos avisan).
- **PL01**: texturas (política actual: omitir con aviso), la matriz propia del degradado (GR05, escena sintética con giros 0, 90 y 45) y re-medir con este HEAD la caída del banco atribuida al color (Sala A).
- **No hecho aquí**: nada de `bake/`, `deformador/` ni `planofmt/`; sin push ni regenerar el limpio.
