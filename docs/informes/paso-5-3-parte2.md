# Informe del Paso 5.3 (parte 2): los consumidores pasan a `bake2` y a `scene_ir` 1.3

Fecha: 30-11-2026. Rama: `lector-p53b` (base `lector`, commit `cc188a1`). Sala B. Solo se leyeron este repositorio (`pegcraft/`, `sightread/`, `crates/`, `tests/`, `docs/`) y el informe de la parte 1. No se abrió ni se copió código de `pegcraft/bake/` ni de `pegcraft/deformador/`; de ahí solo se leyeron las líneas `import` de los consumidores (con `grep`). Nada de producción: las pruebas usan escenas sintéticas (`tests/bake2_util.py`, generador de `sightread/sintetico`). No se empujó nada y no se fusionó en `lector`. El v1 sigue disponible con `--motor v1`; **no se retiró nada**.

## 1. Qué cambia

| Pieza | Cambio |
|---|---|
| `docs/formato/scene-ir.md` | v1.3, aditiva: campo opcional `piece` (§3.4), regla de validación (§9), historial (§13) |
| `crates/pegcraft-scene-ir/src/model.rs` | `Piece` (`key`, `source`, `ports`, `matrix`, `order`, `depth`, `extra`), `piece` en `group`/`shape`/`image` y en las fuentes de matte, `VERSION = 1.3`, `valida_pieza`; `pegcraft-render` y `pegcraft-gpu` lo comparten y lo ignoran |
| `pegcraft/bake2/hornear.py` | `hornear(..., procedencia=True)`: `piece` en cada READ, mapa de bits y tarjeta; documento `scene_ir` 1.3 |
| `pegcraft/bake2/procedencia.py` (nuevo) | `numerar`, `piezas`, `descomponer`/`rearmar` (esqueleto + series, ida y vuelta exacta), `sin_procedencia`, `solo_piezas`, `clave_activo` |
| `pegcraft/compilar/plano_v2.py` (nuevo), `plano.py`, `cli.py`, `avisos.py` | plano v2 y `compilar --motor v2` |
| `pegcraft/planofmt/desde_ir.py` (nuevo), `exportar.py` | `planofmt.exportar(motor="v2")` por el puente `escena_de_ir`; `tensores` no cambia |
| `pegcraft/medir/render.py`, `diag/solos.py`, `gpu/render_lote.py` | `renderizar_ir`, `renderizar_pieza_sola_ir`, `solos(motor="v2")`, `render_lote` sobre planos v2 (y el `import` roto de `GPU_EXE`, ver §6) |
| `pegcraft/bake2/constantes.py`, `analisis/escena_v2.py` (nuevo), `escena.py`, `lote.py`, `compartible.py`, `verificar.py` | `TIPOS_MODELADOS` propio de `bake2` y `analizar` sobre `bake2` |
| `pegcraft/__main__.py`, `keyframes.py` | `--motor` por omisión = `v2` en todos los subcomandos; `hornear --procedencia` |

## 2. D1: contrato `scene_ir` 1.3 (opción 1, aditiva)

`piece` va en el nodo que representa una pieza y no cambia ni un píxel (no es parte del dibujo). Campos: `key` (identidad estable entre fotogramas, obligatoria), `source`, `ports`, `matrix` (matriz de origen `[a b c d e f]` en las unidades del productor), `order`, `depth` y `extra` (objeto libre: recorte, avisos, tipo...). La spec es genérica: no nombra ningún programa de animación ni sus nodos.

**Compatibilidad, dicho con precisión.** Un lector 1.2 estricto (§9: versión desconocida y campo desconocido son error) rechaza un `scene_ir: 1.3` con `piece`; no hay manera honesta de que lo lea «sin cambios» sin romper el principio 4 del contrato. Lo que sí se garantiza y está probado:

1. Un lector 1.3 lee 1, 1.1 y 1.2 igual que antes (`lo_anterior_sigue_valiendo_en_todas_las_versiones`; las doradas v1, v1.1 y v1.2 siguen en verde).
2. `piece` no cambia la imagen: un 1.3 con `piece` rinde byte a byte igual que su equivalente sin `piece` (`piece_no_cambia_la_imagen`, en Rust; `test_la_procedencia_no_cambia_ni_un_pixel`, con `pegcraft-render`).
3. Quitando los `piece` y bajando la versión (`bake2.procedencia.sin_procedencia`, 1.1 o 1.2 según haya `image`) sale el documento que **cualquier lector 1.2 lee**, y es **idéntico** al que `hornear` da sin procedencia (`test_la_procedencia_no_cambia_el_dibujo`).
4. Por omisión `hornear` **no** emite `piece`: `ver`, `hornear` y `hornear-rango` siguen escribiendo el documento de antes, legible por lectores 1.2. Solo `compilar`, `planofmt`, `diag-solos` y `hornear --procedencia` piden 1.3.
5. `pegcraft-render` y `pegcraft-gpu` aceptan 1.3 e ignoran lo nuevo (`doradas_v1_3.rs` y la salida de `pegcraft-gpu scene-ir` sobre un 1.3).

Pruebas existentes que cambiaron de expectativa (todas por una decisión de esta parte, ninguna por un fallo oculto): `doradas_v1_1::acepta_la_version_1_la_1_1_y_la_1_2_y_rechaza_otras` rechazaba la `1.3` como versión futura, ahora acepta 1 a 1.3 y rechaza 1.4, 2 y 0 (se renombró); `tests/test_bake2.py` y `tests/test_motor_v2_consumidores.py` fijaban `--motor` por omisión = v1 (ahora v2, con una prueba por subcomando); `tests/test_analisis.py` fija el analizador de v1 llamándolo con `motor="v1"`.

## 3. Qué guarda el plano v2 (formato de plano: series por pieza, como pide D1)

`compilar/plano_v2.py` descompone cada documento con `procedencia.descomponer`:

- **esqueleto**: el documento con cada pieza reducida a `{type, piece:{key}, id?, blend?, mattes?}`. Es igual entre fotogramas mientras el apilado no cambia (tabla `esqueletos`); lleva los grupos de efecto (`blur`, `blend`), los mattes y la estructura de composites tal cual.
- **series por pieza** (tensores): `baked` F32 y `exacto` F64 con la matriz de origen, opacidad, profundidad y orden (la forma del D-Tab de v1); `px` F64 con el `transform` de `scene_ir` (NaN = el nodo no lleva `transform`); canales Hold y pistas de exposición como en v1.
- **activos**: el contenido de cada pieza (formas o imagen), direccionado por contenido: `plano/dibujos/<clave>.json`. Dos piezas con las mismas formas comparten activo.
- `fuentes.json` guarda por activo el `.tvg` de origen y su sha256 (la pieza lo declara en `extra.dibujo`).
- Cabecera `formato`: versión 4, `requiere: ["scene_ir-1.3"]` (el mecanismo R3 que ya había: un lector que no entiende ese contrato lo rechaza; `Plano.REQUIERE_SOPORTADO` ahora lo declara). Los avisos se cuentan por id de regla (`C01`, `BL01`...: `avisos.codigo_v2`).
- `Plano.cuadro_ir(n)` rearma el documento **igual al dedo** (los decimales no cambian): `test_ida_y_vuelta_exacta_de_cada_cuadro` y `test_compilar_por_omision_es_v2_y_el_cuadro_es_el_horneado`. `render-plano` detecta el plano y dibuja con `pegcraft-render scene-ir`; el cuadro rinde **igual** que `ver` (diferencia máxima 0, `test_cli_compilar_y_render_plano`).

## 4. Qué consumidores quedaron en v2

| Consumidor | Estado | Cómo |
|---|---|---|
| `hornear`, `hornear-rango`, `ver`, `keyframes` | **v2** (por omisión) | ya estaban; ahora por omisión |
| `compilar`, `render-plano`, `vuelta-plano` | **v2** | `compilar --motor v2` (por omisión); `render-plano` detecta el plano; `vuelta-plano` no depende del horneador (capa C0) |
| `planofmt` (`exportar`, `tensores`) | **v2** | `exportar(motor="v2")` por omisión; `tensores` consume la vista por pieza de `desde_ir.escena_de_ir` |
| `gpu/render_lote` | **v2** | planos v2 por `scene-ir` (CPU y GPU) |
| `medir/render` | **v2** | `renderizar_ir`, `renderizar_pieza_sola_ir`; `render --motor v2` |
| `diag-solos` | **v2** | `--motor v2` sobre un `scene_ir` 1.3 (`hornear --procedencia`) |
| `analizar` | **v2** | `escena_v2.py` y `TIPOS_MODELADOS` de `bake2` |
| `censo` | **solo v1** | no hay equivalente (diagnóstico de los deformadores del horneador anterior); con v2 es un error claro. Se retira con él |
| `lamina`, `medir`, `dibujo` | sin dependencia | |

Con `--motor v2` ningún camino carga `pegcraft.bake*`, `pegcraft.deformador` ni `sightread.lector.compat`: lo prueban `TestSinHorneadorAnterior` (parte 1) y `test_el_analisis_v2_no_importa_el_horneador_anterior`. Los únicos `import` de `bake`/`deformador`/`compat` que quedan fuera de esos paquetes son los de las ramas `--motor v1`: `__main__.py` (3), `ver.py`, `keyframes.py`, `compilar/cli.py`, `planofmt/exportar.py`, `analisis/escena.py` (v1) y la ruta de `bake/gradientes.py` que `compilar/almacen.py` hashea (plano v1).

## 5. Lo que un consumidor perdió respecto de v1 (declarado, no inventado)

- **Unidades de la matriz.** `matriz_campo` de v1 estaba en campos de la escena; `piece.matrix` está en `mu` (campos × K, antes de la cámara), que es lo que `bake2` calcula. Convertir a campos necesita K (`afin.a_mu`), que el plano v2 **no guarda** (`unidades_matriz` lo dice en el sidecar). Brecha abierta: si algún consumidor externo lee las series en campos, hay que guardar `kx`/`ky` en `extra` o en el modelo.
- **`orden_lista`, `razon`** del orden y el **`recorte` por pieza**: en v2 el recorte es parte de la estructura del documento (nodo con `mattes`), no de una pieza; `desde_ir` los deja en `None`/ausentes. El plano v2 sí conserva el recorte completo (en el esqueleto), lo que `planofmt` (formato externo) no puede expresar y ya no podía en v1 salvo como extensión.
- **`mezcla`, `ganancia`, `color_glow`, `desenfoque` por pieza**: ahora son nodos del esqueleto (`blend`, `blur`, grupos de efecto). `planofmt` no los exporta por pieza (v1 sí los guardaba en `extras`); el plano v2 los conserva dentro del esqueleto.
- **Almacén de activos de SVG** (`compilar/almacen.py`, caché entre corridas): v2 no lo usa; cada corrida lee los `.tvg` otra vez. No se midió el costo.
- **Flags de muestreo** `--ss 2 --aa-gauss 0.45 --opacidad-grupo`: no existen en el contrato `scene_ir`; `render-plano` y `render_lote` los ignoran con planos v2. La imagen v2 es la del rasterizador de referencia.
- **Lote de GPU**: el modo heredado abría el dispositivo una vez para todo el lote; `render_gpu_ir` lanza un `pegcraft-gpu scene-ir` por cuadro (`init_gpu_ms` queda `None`). Más lento por cuadro; no se midió.
- **`analizar`**: ya no decodifica cada `.tvg` y `.plt` en una etapa aparte; lo que falla en un dibujo llega por los avisos de `bake2` de los fotogramas de la muestra. El tope `MAX_TVG` no se usa en v2. Las categorías son las mismas; lo nuevo es que `nodo_tipo_no_soportado` también sale de los nodos que `bake2` cruza sin aplicar su efecto.
- **`censo`**: sin equivalente (arriba).

## 6. Hallazgos

- `pegcraft/gpu/render_lote.py` **no se podía importar** antes de este cambio: `RAIZ / ... / "pegcraft-gpu" + ".exe"` suma un `Path` y un `str` (`TypeError`). Arreglado (paréntesis) y cubierto por una prueba (la mutación PLANO-M5 la devuelve a rojo).
- `compilar.cli.rango` leía el número de fotogramas por `sightread.lector.compat`; ahora usa `abrir(...).n_fotogramas` (el modo `paridad` no entra por ahí).
- Los avisos de `bake2` no son del formato de los de v1: `compilar/avisos.py` tiene un clasificador aparte (`codigo_v2`: el id de la regla) para el recuento del plano.

## 7. Mutaciones en rojo (reemplazo de texto con `mutar.py` del scratchpad; archivo restaurado y verificado por sha256)

| Criterio | Mutación | Resultado |
|---|---|---|
| Contrato: `piece` exige 1.3 | RS-M1 la validación no mira la versión | `doradas_v1_3`: `FAILED. 6 passed; 1 failed` |
| Contrato: acepta 1.3 | RS-M2 la 1.3 no está entre las versiones | `doradas_v1_1`: `FAILED. 12 passed; 1 failed` |
| Contrato: `key` | RS-M3 acepta `key` vacía | `FAILED. 6 passed; 1 failed` |
| Contrato: estricto | RS-M4 `piece` acepta campos desconocidos | `FAILED. 6 passed; 1 failed` |
| Contrato: `extra` | RS-M5 `extra` acepta cualquier JSON | `FAILED. 6 passed; 1 failed` |
| Contrato: umbral de versión | RS-M6 la 1.3 se confunde con la 1.2 | `FAILED. 3 passed; 4 failed` |
| Contrato: no cambia la imagen | RS-M7 `piece` baja la opacidad a la mitad | `FAILED. 6 passed; 1 failed` |
| `bake2` emite `piece` | PROC-M1 la fuente repetida sin `#n` | `FAILED (failures=5)` |
| | PROC-M2 la matriz de origen es la identidad | `FAILED (failures=1)` |
| | PROC-M3 con procedencia la versión es 1.1 | `FAILED (failures=1, errors=1)` |
| | PROC-M5 sin procedencia aún se emite `piece` | `FAILED (failures=2, errors=1)` |
| Descomposición exacta | PROC-M4 `rearmar` pierde el `transform` | `FAILED (failures=1)` |
| | PLANO-M8 `solo_piezas` conserva el fondo | `FAILED (failures=1)` (`test_procedencia_ir`) |
| Plano v2 | PLANO-M1 la cabecera no exige `scene_ir-1.3` | `FAILED (failures=1)` |
| | PLANO-M2 el plano guarda un `transform` identidad | `FAILED (failures=6)` |
| | PLANO-M3 los activos no se comparten por contenido | `FAILED (failures=2, errors=2)` |
| | PLANO-M4 `compilar` v2 hornea sin procedencia | `FAILED (failures=3)` |
| | PLANO-M7 el recuento de avisos usa los códigos de v1 | `FAILED (failures=1)` |
| `planofmt` | PLANO-M6 `exportar` v2 no declara el `.tvg` de origen | `FAILED (failures=1)` |
| `render_lote` | PLANO-M5 vuelve el error de precedencia | `FAILED (errors=1)` |
| `TIPOS_MODELADOS` | ANAL-M1 sin `CAMERA` | `FAILED (failures=2)` |
| | ANAL-M2 sin los deformadores | `FAILED (failures=2)` |
| `analizar` v2 | ANAL-M3 el cruce sin regla no se clasifica | `FAILED (failures=1)` |
| | ANAL-M4 no se hornean los fotogramas | `FAILED (failures=1)` |
| | ANAL-M5 `compartible` redacta los tipos modelados | `FAILED (failures=1)` (añadió una prueba: sobrevivió la primera vez) |
| `--motor` por omisión | MOTOR-M1 el valor por omisión vuelve a v1 | `FAILED (failures=2)` |
| | MOTOR-M2 `keyframes` por omisión v1 | `FAILED (failures=1)` |
| | MOTOR-M3 `censo` con v2 no avisa | `FAILED (failures=1)` |

Dos mutaciones sobrevivieron la primera vez y se corrigieron con pruebas: PLANO-M8 (se corría solo `test_plano_v2`, que enmascara el fondo en otra capa; el candado está en `test_procedencia_ir`) y ANAL-M5 (faltaba una prueba directa de `depurar`). Un candado que no se puede probar: las comprobaciones `is_finite()` de `piece.matrix`/`depth` son defensa en profundidad, porque JSON no puede expresar NaN ni infinito (`serde_json` ya rechaza el número); no se pueden alcanzar por texto.

## 8. Números

Salidas de los comandos sobre el commit `7534238` (worktree `lector-p53b`; el informe se añade después):

| Comando | Resultado |
|---|---|
| `cargo test --workspace --offline --manifest-path crates/Cargo.toml` | `RC=0`; suma de las líneas `test result`: `passed=170 failed=0` (13 `doradas_v1_1`, 7 `doradas_v1_3`, 11 `paridad`, 37 `doradas`, 20 `doradas_v1_2`, 41 `comandos`...) |
| `python -m unittest discover -s tests` (Python con numpy, Pillow, scipy, safetensors y fontTools) | `Ran 649 tests in 54.012s` · `OK (skipped=5)` (antes: 595; +15 `test_procedencia_ir`, +21 `test_plano_v2`, +17 `test_analisis_v2`, +1 `TestPorOmisionEsV2`) |
| `python -I -m unittest discover -s sightread -t . -p "test_*.py"` | `Ran 320 tests in 6.888s` · `OK` (no se tocó `sightread`) |
| `python -B -m unittest discover -s tools/publicar -p "test_publicar.py"` | `Ran 14 tests in 3.798s` · `OK` |
| `python -B tools/publicar/publicar.py --origen <worktree> --destino <limpio> --prohibidos <lista local> --en-seco` | `escaner limpio: 483 archivos permitidos` · `rc=0` (0 hallazgos) |
| `pegcraft ver ejemplos/escena_minima/escena.xstage 1 --bg gris --motor v1` contra `esperado_f1.png` | diferencia máxima `0` · `px>8: 0` |
| `pegcraft ver ejemplos/escena_minima/escena.xstage 1 --bg gris` (v2, por omisión) | diferencia máxima `2` · `px>8: 0` |

## 9. Lista de retiro actualizada (no hecha; la hace otro agente después de medir el oráculo)

Ya **no hay consumidor en v2 que dependa** de lo siguiente; se puede retirar sin romper el camino por omisión, en este orden (D2, con la etiqueta `antes-del-retiro-v1`):

| A retirar | Qué hay que quitar a la vez |
|---|---|
| `pegcraft/bake/` y `pegcraft/deformador/` | las ramas `--motor v1` de `__main__.py` (`hornear`, `hornear-rango`, `censo`), `ver.py`, `keyframes.py` (rama v1 y `compat`), `compilar/cli.py::compilar` (rama v1), `planofmt/exportar.py` (rama v1), `analisis/escena.py` (analizador v1, `_dibujos_y_paletas`, `TIPOS_LEIDOS_DIRECTO`...), la ruta `bake/gradientes.py` de `compilar/almacen.py::version_conversor` |
| subcomando `censo`, `ver.py`, `keyframes(motor="v1")`, `analizar --motor v1`, `compilar --motor v1`, `exportar(motor="v1")`, `hornear --motor v1`, `hornear-rango --motor v1`, `render --motor v1`, `diag-solos --motor v1` | y el parámetro `--motor` (queda solo v2) |
| `compilar/plano.py` (parte v1: `escribir`, `cuadro`), `compilar/almacen.py`, `planofmt/exportar.py::_nombres` y `tensores.py` | cuidado: `plano.py` también lee planos v2 (`cuadro_ir`, `es_v2`) y `exportar._nombres` lo usa `plano_v2` por `planofmt`; mover `_nombres` antes de borrar |
| modo `paridad` de `sightread` (`modo="paridad"`, `peg_apagado="cuenta"`, `lector/compat.py`) | ahora **solo** lo usan `bake/*`, `analisis/escena.py` (v1) y `keyframes` v1: el valor por omisión de `Evaluador` se puede cambiar a `"harmony"` al retirarlos, reescribiendo los tests de `sightread/tests/lector/` de la parte 1 §1.2 |
| modo heredado del crate (`escena.json` + SVG) en `pegcraft-render`, `pegcraft-gpu/src/legacy.rs` | `medir/render.py::renderizar` y `renderizar_pieza_sola`, `gpu/render_lote.py::render_gpu` (rama heredada), y `pegcraft-viewer-craft` (`abrir.rs`, `comparar_gpu.rs`): **no se tocó** (lo trabaja el Paso 6) |
| Pruebas que importan `pegcraft.bake` o `deformador` | las de la parte 1 §4 más `tests/test_analisis.py` (analizador v1) y la rama v1 de `test_compilar.py`; las pruebas v2 (`test_procedencia_ir`, `test_plano_v2`, `test_analisis_v2`) no importan nada de eso |

Brechas que quedan (no bloquean el retiro): guardar `kx`/`ky` en el plano v2 si algún consumidor necesita la matriz en campos; medir el costo de compilar y de `render_lote` con v2; el visor (`pegcraft-viewer-craft`) sigue leyendo el modo heredado.

## 10. Herramientas del scratchpad que se repitieron

`mutar.py` (aplica un reemplazo, corre la prueba, restaura y verifica el sha256, adaptándose a CRLF) se usó unas 30 veces (31 mutaciones) y en los informes 5a-5d se repitió a mano: es candidata a CLI del repo (`tools/`). Las sondas `probe*.py` fueron de una sola vez.
