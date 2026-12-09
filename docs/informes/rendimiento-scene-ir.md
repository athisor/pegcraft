# Informe: rendimiento del rasterizador `scene_ir`

Fecha: 30-11-2026. Rama: `lector-rend` (base `lector` en `b1cdcc8`). Sala B: solo se tocó `crates/pegcraft-scene-ir` (y un flag en el subcomando `scene-ir` de `pegcraft-render`). La semántica del contrato (`docs/formato/scene-ir.md` v1.1) no cambió.

## Problema

El rasterizado dominaba el tiempo del horneador v2: escenas de 990, 2 992 y 4 466 formas tardaban 13 s, 37 s y 50 s (≈ 11–13 ms por forma, lineal). Causa: cada nodo creaba una capa f32 del lienzo completo (≈ 33 MB a 1920×1080) para pintarla, desenfocarla, aplicar mattes y componerla, aunque la forma ocupara 40×40 píxeles.

## Qué se optimizó

| # | Cambio | Dónde |
|---|---|---|
| 1 | **Capas acotadas (`Tile`).** Cada nodo produce una ventana rectangular de píxeles f32 (la caja de su contenido más, si hay desenfoque, el margen `ceil(3σ)`); fuera de la ventana todo es transparente. | `src/fast.rs` |
| 2 | **Hojas simples sin capa intermedia.** Una forma `normal`, opaca, sin matte ni desenfoque efectivo se compone directamente desde el pixmap de 8 bits sobre el padre, sin construir un `Tile`. | `componer_en` |
| 3 | **Grupos del tamaño de sus hijos.** El acumulador de un grupo es la unión de las cajas de sus hijos (`limites`), no el lienzo. | `tile_nodo` |
| 4 | **Mattes acotados.** `inside` recorta la capa a la ventana del matte; `outside` solo multiplica donde hay matte. | `Tile::mascara` |
| 5 | **Desenfoque por filas, paralelo.** Ambos pasos acumulan `fila += k[j] * otra_fila` (memoria contigua, vectorizable) y reparten las filas entre hilos. | `Tile::desenfoca`, `par_filas` |
| 6 | **Pixmap de trabajo reutilizado** por hilo y tamaño (se limpia solo la caja usada). | `Dibujo`, `toma_pixmap` |

La ruta lenta se conserva intacta como `render_slow` (`Motor::Lento`, `pegcraft-render scene-ir … --lento`). La fórmula de mezcla por píxel se extrajo a `layer::blend_px` y la usan las dos rutas.

## Por qué es equivalente (byte a byte)

1. **Fuera de la ventana no hay nada.** Un píxel fuente con alfa 0 no cambia el destino (`blend_px` sale antes), así que componer solo dentro de la ventana de la fuente es exacto. Matte y opacidad multiplican, y `0·k = 0`: el contenido fuera de la ventana sigue siendo 0. El desenfoque suma términos `k·0 = 0` fuera del contenido; se omiten sin cambiar ninguna suma.
2. **Mismo orden de suma.** El desenfoque acumula por píxel y canal los mismos términos en el mismo orden (`j` ascendente, acumulador inicial 0) que `Layer::blur`; por eso el reparto en filas y en hilos no cambia el resultado (hay una prueba con 1, 5 y todos los hilos).
3. **Misma transformación al pintar.** Una primera versión pintaba cada forma en un pixmap del tamaño de su caja restando su origen a la transformación; eso cambió 0,01–0,03 % de los bytes (máx. 25 niveles) por redondeo f32 del borde antialias (se comprobó fijando el origen en 0: 0 diferencias). La versión final pinta con **exactamente** la transformación de la ruta lenta sobre un pixmap del lienzo del nodo (reserva perezosa y reutilizada: solo se tocan las páginas de la caja) y lee solo la caja. Los lienzos ampliados del desenfoque se modelan igual que en la ruta lenta (origen 0, traslación `m` dentro de la base), no con coordenadas absolutas.
4. **La caja es conservadora.** `caja_forma` toma la caja de la ruta (puntos de control), la ampla por el trazo (`w/2·max(miter_limit, 1,5)`), la transforma con sus cuatro esquinas y añade 2 px de holgura por el antialias.

**Tolerancia declarada: 0 niveles.** Las doradas existentes (37 v1, 13 v1.1, 20 degradados) pasan **sin tocar sus tolerancias**.

## Pruebas

`crates/pegcraft-scene-ir/tests/equivalencia_rapido.rs` (9 pruebas): 6 escenas sintéticas de 200–500 formas a 320×180 (mattes anidados, desenfoques, los 7 modos, degradados, trazos, transformaciones), una de 120 formas a 1280×720, y casos escritos a mano (formas fuera del lienzo y con coordenadas negativas, desenfoque anidado con contenido fuera del lienzo, mattes anidados con desenfoque en el matte, todos los modos con opacidad, trazos anchos con ingleta, grupos vacíos y formas degeneradas), más la independencia del número de hilos. El generador es `pegcraft_scene_ir::sintetica::escena_sintetica(formas, semilla, w, h)`.

### Mutación (rojo y restauración)

Mutación: en `caja_forma`, `x0: c((x0 - 2.0).floor())` → `c((x0 + 3.0).floor())` (la caja pierde 5 px por la izquierda y se recorta de más).

```
test trazos_anchos_con_ingleta_y_remates_en_el_borde ... ok
test el_resultado_no_depende_del_numero_de_hilos ... ok
assertion `left == right` failed: degeneradas: 45 bytes distintos (max 204 niveles) entre el rapido y el lento
assertion `left == right` failed: formas fuera del lienzo: 324 bytes distintos (max 68 niveles) entre el rapido y el lento
assertion `left == right` failed: mezclas: 3174 bytes distintos (max 111 niveles) entre el rapido y el lento
assertion `left == right` failed: mattes anidados: 4844 bytes distintos (max 255 niveles) entre el rapido y el lento
assertion `left == right` failed: desenfoque anidado: 5596 bytes distintos (max 7 niveles) entre el rapido y el lento
assertion `left == right` failed: sintetica 200 formas semilla 1: 2411 bytes distintos (max 131 niveles) entre el rapido y el lento
assertion `left == right` failed: sintetica HD 120 formas: 14576 bytes distintos (max 210 niveles) entre el rapido y el lento
test result: FAILED. 2 passed; 7 failed
```

Restaurado: `test result: ok. 9 passed; 0 failed`.

## Tiempos (1920×1080, escena sintética de `escena_sintetica(n, 7, 1920, 1080)`, `cargo build --release`)

Comando: `crates\target\release\examples\bench_scene_ir.exe 1000 3000 5000 --lento` (y con `--hilos 1` para un solo hilo). La suma de bytes de la imagen coincide en las dos rutas (misma salida). Equipo de 28 hilos lógicos; hay otros procesos en la máquina, así que las cifras varían ±20 % entre corridas.

| Formas | Lento (antes) | Rápido (28 hilos) | Rápido (1 hilo) | Aceleración (28 hilos / 1 hilo) |
|---|---|---|---|---|
| 1 000 | 17,47 s | 1,01 s | 1,24 s | 17× / 14× |
| 3 000 | 49,43 s | 3,39 s | 4,40 s | **15× / 11×** |
| 5 000 | 85,97 s | 5,62 s | 7,20 s | 15× / 12× |

Meta («al menos 5× en 3 000 formas»): cumplida incluso con un solo hilo. La mayor parte del tiempo que queda es pintar formas con `tiny-skia` (serie) y componer las grandes. La escena sintética es más exigente que las reales (10 % de formas de 120–640 px, 4 % con desenfoque de σ hasta 14), de modo que la ganancia en escenas reales de muchas formas pequeñas debería ser mayor; no se midió porque esta sala no abre escenas de producción.

Antes de las capas acotadas, la distribución medida en esta escena (3 000 formas) era: ≈ 60 % desenfoque, el resto composición y pintado; por eso el desenfoque es la parte paralelizada.

## Verificación (salidas crudas)

| Qué | Comando | Salida |
|---|---|---|
| Rust | `cargo test --workspace` (desde `crates\`) | `degradados_harmony … 20 passed`, `doradas … 37 passed`, `doradas_v1_1 … 13 passed`, `equivalencia_rapido … 9 passed`, `EXIT=0` |
| `ver` v1 y v2 idénticos al binario anterior | `python -m pegcraft ver ejemplos/escena_minima/escena.xstage 1 [--motor v2]` con el binario nuevo y con `PEGCRAFT_EXE` apuntando al anterior; `ImageChops.difference(...).getbbox()` | `v1 (1920, 1080) (1920, 1080) bbox_diff None` / `v2 (1920, 1080) (1920, 1080) bbox_diff None` |
| sightread | `python -I -m unittest discover -s sightread -t . -p "test_*.py"` | `Ran 316 tests … OK` |
| pegcraft | `python -m unittest discover -s tests` (entorno con numpy, Pillow, scipy y fontTools) | `Ran 389 tests … OK (skipped=5)` |
| publicar | `python -B -m unittest discover -s tools/publicar -p "test_publicar.py"` | `Ran 14 tests … OK` |

## Riesgos y lo que queda

- La caja de una forma depende de que `p.bounds()` (puntos de control) cubra la curva y de la holgura del trazo; los trazos con `miter_limit` enorme y vértices muy agudos son el caso límite (hay una prueba con ingleta 10). Si una forma se recorta, la prueba de equivalencia contra la ruta lenta lo detecta: conviene correrla al cambiar `tiny-skia`.
- El pixmap de trabajo reutilizado asume que `tiny-skia` solo escribe dentro de la caja calculada; si la caja fuese menor que lo pintado, el residuo se arrastraría a la forma siguiente. La misma prueba lo cubriría.
- No se paralelizó el pintado de formas (serie por naturaleza del orden de composición) ni la composición de tiles grandes; es el siguiente candidato si hace falta más.
