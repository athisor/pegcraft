# Informe del Paso 2: contrato `scene_ir` v1 y rasterizador de sala limpia

Fecha: 30-11-2026. Rama: `lector-scene-ir` (base `268580a`). Sala B: solo se usó este repositorio, la especificación del plan y fixtures inventados; no se abrió `bake/`, ni escenas ni renders de producción.

## Qué se hizo

| Entregable | Dónde |
|---|---|
| Especificación normativa `scene_ir` v1 | `docs/formato/scene-ir.md` |
| Biblioteca + validador + rasterizador | `crates/pegcraft-scene-ir/` (miembro nuevo del workspace) |
| Suite dorada sintética (37 pruebas) | `crates/pegcraft-scene-ir/tests/doradas.rs` |
| Ejemplos del documento (se validan y renderizan en las pruebas) | `crates/pegcraft-scene-ir/tests/fixtures/{minimo,completo}.json` |
| Subcomando `pegcraft-render scene-ir <json> --out <png>` | `crates/pegcraft-render/src/main.rs` (función `main_scene_ir`) |

`pegcraft-render` solo cambió en dos cosas: depende de la biblioteca y despacha el subcomando `scene-ir` antes de su análisis de argumentos. Su modo `escena.json` (el que usa `pegcraft ver`) no se tocó.

## Decisiones de diseño y por qué

1. **Crate de biblioteca nuevo en vez de partir `pegcraft-render` en lib + bin.** El contrato nuevo no comparte semántica con el `escena.json` de `bake/`; mezclarlos en el mismo crate habría arrastrado las heurísticas que el paso quiere separar y arriesgaba `pegcraft ver`. Así el rasterizador limpio no contiene ni una línea del `main.rs` viejo (se reutilizó, de forma independiente, solo el patrón de conversión `kurbo` → `tiny-skia`, que es API pública de esas bibliotecas). El gate del plan citaba `cargo test` de `pegcraft-render`; la batería vive ahora en `pegcraft-scene-ir` y se corre con `--workspace` o `-p pegcraft-scene-ir`.
2. **Formato JSON estricto con serde (`deny_unknown_fields`, `type` etiquetado).** Un contrato que ignora campos desconocidos esconde errores del traductor; aquí un campo mal escrito falla con su ruta. `serde` entra como dependencia directa (ya estaba en el árbol por `serde_json`).
3. **Espacio de coordenadas: píxeles del lienzo, `y` hacia abajo, centro de píxel en `+0,5`.** Elimina cualquier `div`, cámara o unidad de escena: el traductor entrega matrices ya en píxeles. Matriz `[a b c d e f]` con la convención de SVG/canvas, la más universal.
4. **Estructura: lista de nodos de atrás hacia adelante; `group` y `shape`; mattes como lista de `{source, mode}` en el nodo.** El orden es el de las listas, sin profundidad implícita. El matte es un **nodo completo**, de modo que el anidamiento de mattes, el matte desenfocado y el matte con opacidad salen del mismo mecanismo en vez de casos especiales.
5. **Grupos siempre aislados; nivel superior no aislado.** El aislamiento hace que `opacity` de un grupo signifique «opacidad del resultado» (distinta de la opacidad de cada hijo; hay una prueba que distingue ambas). El nivel superior compone sobre el lienzo inicializado con el fondo, para que `multiply`/`add` vean el fondo.
6. **Orden de operaciones: contenido → desenfoque → mattes → opacidad → mezcla.** El desenfoque antes del matte conserva bordes duros del recorte (prueba con mutación); quien quiera lo contrario anida un grupo. Los mattes se evalúan en el espacio del **padre**, para que su posición no dependa de la transformación del nodo recortado (prueba dedicada).
7. **Mattes con `mode` explícito `inside`/`outside`** (no un booleano `invertido`): lee sin ambigüedad. Solo cuenta el alfa del matte, no su color (el matte de luminancia queda reservado).
8. **Alfa premultiplicado, canales f32 entre operaciones, cuantización única al final.** Las fórmulas de mezcla, desenfoque y matte son lineales en premultiplicado, y no hay redondeos acumulados entre capas anidadas. Se pierde algo de memoria (16 B/px por capa); es aceptable para v1 y se anota abajo como riesgo.
9. **Modos `normal`, `multiply`, `screen`, `add`, con fórmulas escritas en el documento** y una composición propia en `layer.rs` (no `PixmapPaint` de tiny-skia): así la semántica la fija el documento y no la versión de una biblioteca. `add` acota por el alfa resultante para conservar la invariante `C ≤ A`.
10. **Desenfoque gaussiano separable con núcleo discreto de radio `ceil(3σ)`, cero fuera del lienzo y sin renormalizar en los bordes.** Es la definición más simple que da un valor cerrado comprobable (`Φ(d/σ)`).
11. **Degradados en el espacio local de la forma, interpolación sin premultiplicar, extensión *pad*, evaluados en el centro del píxel.** Se comprobó con una prueba que `tiny-skia` interpola sin premultiplicar (rojo opaco → azul transparente), así que el documento describe lo que el rasterizador hace y la prueba lo fija para que un cambio de versión lo delate.
12. **Primitivas `rect` (con radio) y `ellipse` además de `path`**, para que los casos simples no pasen por datos de ruta; se aproximan con tolerancia 0,01 unidades locales.

## Tolerancias de las doradas y por qué

Definidas en `docs/formato/scene-ir.md` §10: 0 niveles para geometría alineada a la rejilla y colores sin mezcla; 1 para composiciones con un redondeo final (el error de cuantizar a 8 bits solo es ±0,5); 2 para degradados y desenfoques (las paradas llegan cuantizadas a 8 bits desde el rasterizador de formas, y el núcleo discreto difiere de la integral continua por menos de un nivel). La energía del desenfoque se acota en ±2 % y el área del círculo en ±4 px². No hay PNG guardados: cada valor esperado se calcula en el propio test a partir de la fórmula del documento.

## Verificación (salidas crudas)

Comandos corridos desde la raíz del repositorio (un worktree de la rama `lector-scene-ir`).

| Número / resultado | Comando | Salida cruda |
|---|---|---|
| 37 pruebas doradas verdes | `cargo test --manifest-path crates/Cargo.toml --workspace` | `Running tests\doradas.rs` → `test result: ok. 37 passed; 0 failed` ; fin `EXIT=0` |
| `pegcraft ver` idéntico a la dorada del ejemplo | `python -m pegcraft ver ejemplos/escena_minima/escena.xstage 1 -o v.png` y `ImageChops.difference(a, b).getbbox()` | `size (1920, 1080) (1920, 1080) bbox_diff None` |
| `scene-ir` desde el binario | `pegcraft-render.exe scene-ir …/completo.json --out completo.png` | `scene_ir -> …completo.png (128x96)` |
| Error de archivo inexistente | `pegcraft-render.exe scene-ir /nada.json --out x.png` | `error: leer …nada.json: El sistema no puede encontrar el archivo especificado. (os error 2)` y `rc=1` |
| sightread | `python -I -m unittest discover -s sightread -t . -p "test_*.py"` | `Ran 273 tests … OK` |
| tests de pegcraft | `python -m unittest discover -s tests` (entorno con numpy, Pillow, scipy y fontTools) | `Ran 193 tests … OK (skipped=5)` |
| publicar | `python -B -m unittest discover -s tools/publicar -p "test_publicar.py"` | `Ran 14 tests … OK` |

### Mutaciones (rojo y restauración)

| Mutación | Efecto observado |
|---|---|
| `multiply` calculado como `normal` en `layer.rs` | 3 pruebas en rojo: `multiply_sobre_alfa_parcial_y_sobre_vacio` (`pixel (15,5) canal 0: obtenido [255, 128, 0, 255], esperado [128, 64, 0, 255]`), `multiply_sobre_gris_opaco` y `un_grupo_con_mezcla_multiply_mezcla_su_resultado_aislado` |
| desenfoque aplicado después de los mattes (invierte pasos 2 y 3 de §5) | 1 prueba en rojo: `el_desenfoque_del_nodo_se_aplica_antes_que_su_matte` (`pixel (31,16) canal 0: obtenido [140, 0, 0, 255], esperado [255, 0, 0, 255]`) |

Ambas se restauraron y la suite volvió a `37 passed`.

## Qué quedó fuera

- Traducción de ningún formato a `scene_ir` (es el siguiente paso, de la Sala A/B según el plan); no hay todavía un consumidor real del contrato, de modo que su adecuación a escenas complejas está por demostrar.
- Retirada del modo `escena.json` de `pegcraft-render` y de `bake/`; `pegcraft-gpu` y el visor siguen con su lector propio (la hoja de ruta pide unificarlos sobre esta biblioteca más adelante).
- Reservado en la especificación (§11): guiones en trazos, mattes de luminancia, otros modos de mezcla, mapas de bits y texto, grupos no aislados, animación.
- Paridad con el oráculo: no se midió nada contra renders externos (Sala A).

## Riesgos

- **Rendimiento y memoria.** Cada nodo (incluidas las hojas) crea una capa completa de lienzo en f32 (1920×1080 ≈ 33 MB) y los mattes añaden otra. Para escenas con cientos de piezas habrá que acotar cada capa a su caja o fusionar hojas con mezcla normal; no se hizo para no mezclar optimización con definición del contrato.
- **Dependencia de `tiny-skia` para la cobertura de bordes.** La cobertura se cuantiza a 8 bits y su antialias no está especificado más allá de «cobertura»; por eso los casos con borde fraccionario no se comprueban con tolerancia 0 y la especificación declara qué es exacto (bordes en enteros).
- **Convención de interpolación de degradados** (sin premultiplicar) elegida porque coincide con el rasterizador; si el traductor futuro necesita la otra, será un campo nuevo.
- **Lockfile.** `crates/Cargo.lock` ganó 11 líneas (paquete nuevo y las dependencias directas de `serde`); no se alteraron las versiones ya resueltas.
- **Validación de tamaño** acota el lienzo a 2^28 píxeles, pero no la cantidad de nodos; un `scene_ir` hostil con miles de grupos anidados no profundos agotaría memoria si se renderiza sin límite externo.
