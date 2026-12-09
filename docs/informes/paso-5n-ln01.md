# Informe del Paso 5n: LN01 (perfil transversal de una línea)

Fecha: 01-12-2026. Rama: `lector-ln01` (base `lector` `c4a8aaf`). Sala B. Solo se leyó la entrega de Sala A de LN01 (`LEEME`, `regla_LN01`, `casos_LN01.json` y `ley_LN01.py`, usado como referencia y no copiado) y este repositorio.

**Procedencia.** Regla LN01, Sala A, medida en Harmony 24.0.2 `-batch` sobre escenas sintéticas (trazos rectos de grosor constante a 0 y 90 grados, antialiasing alto, exponente 1, 1920 × 1080). Los casos traen el alfa por píxel medido; aquí se compara contra esos valores, no contra píxeles de Harmony.

## Qué hacía antes y qué hace ahora

| Antes | Ahora |
|---|---|
| Un trazo de `scene_ir` se rasterizaba con la cobertura del rasterizador de formas (`tiny-skia`): cuantizada en pasos de 1/4, sin suavizado | Un trazo con `profile: "line"` tiene el perfil de la regla: la región del trazo convolucionada con un gaussiano de `σ = 0,36 px` fijo en píxeles de salida e integrada por píxel. Puntas y uniones son las del trazo (`cap`, `join`) |
| el borde de un relleno y el de un trazo compartían rasterizador | **separados**: el relleno no cambia (la regla no lo mide); solo el trazo con `profile: "line"` toma el camino nuevo |

| Pieza | Cambio |
|---|---|
| `pegcraft-scene-ir` `model.rs` | campo `stroke.profile` (`"area"` por omisión, `"line"`): **aditivo, sin subir la versión**; un documento que no lo usa rinde igual que antes |
| `pegcraft-scene-ir` `linea.rs` (nuevo) | `traza_linea`: contorno del trazo en el espacio local (`Path::stroke`), transformado por el nodo (así el ancho `w` escala con `s`); cobertura de área a 16 × 16 celdas por píxel; peso de cada celda = integral exacta del núcleo `caja de píxel ⊛ gaussiano` (separable, normalizado a 1); `σ` no escala. En bandas de 16 filas para acotar la memoria. Es un cálculo directo, no un desenfoque posterior de la imagen |
| `raster.rs`, `fast.rs` | `pinta_trazo` compartido: la ruta lenta y la rápida dan los mismos bytes |
| `pegcraft-gpu` `ir.rs` | un nodo con trazo `profile: "line"` pasa a CPU (vello da cobertura de área, sin ese núcleo): con la política estricta es `NoSoportado` con el motivo; con `FallbackCpu` se incrusta la CPU |
| `pegcraft/bake2/formas.py` | todo trazo se emite con `"profile": "line"`; el relleno no lo lleva |
| `docs/formato/scene-ir.md` §3.2 | el campo y la regla (con la fórmula de un píxel), sus límites |
| pruebas | `crates/pegcraft-scene-ir/tests/linea_ln01.rs` (7) con `fixtures/ln01_casos.json` (los 38 casos de la entrega); `crates/pegcraft-gpu/tests/paridad.rs::el_trazo_con_perfil_de_linea_pasa_a_cpu`; `tests/test_bake2_ln01.py` (2) |

## Decisiones

- **Opt-in por trazo (`profile`) y no un cambio global.** Los trazos con bordes en enteros salen exactos hoy (`doradas.rs`, paridad GPU «Alineada») y el contrato de `scene_ir` §3.2 lo declara; suavizar todo trazo rompería ese contrato. El horneador, que sabe que un trazo es una línea, es quien lo pide.
- **Rellenos intactos.** La entrega (§5) dice que el borde de un relleno sin línea no está medido: no se tocó. El camino de la línea es aparte (`linea.rs`), no comparte código con el de los rellenos.
- **La prueba coloca la línea en el centro medido**, no en el nominal: la entrega mide el perfil, y el centro medido de algunos casos difiere del nominal hasta 0,07 px (colocación de Harmony). Con el centro nominal el residuo máximo sube a 0,051 y la mediana a 0,0235.
- **16 × 16 celdas.** Con 8 × 8 el residuo máximo era 0,0471 y la mediana 0,0157; la cuantización de 1/4 del rasterizador de formas en cada celda pesaba. Con 16 × 16 el máximo coincide con el de la fórmula de referencia.

## Números de este informe

| Número | Comando | Salida cruda |
|---|---|---|
| fórmula de referencia contra los casos | `python -I ley_LN01.py casos_LN01.json` (entrega de Sala A) | `38 casos: residuo max 0.0353 mediana 0.0147` |
| motor antes de implementar (perfil `line` aún sin implementar, prueba en rojo) | `cargo test -p pegcraft-scene-ir --test linea_ln01` | `38 casos: residuo max 0.2667 (ln1_h_t2_f0.31) mediana 0.1451` y `FAILED` |
| motor con LN01 | `cargo test -p pegcraft-scene-ir --test linea_ln01 -- --nocapture` | `38 casos: residuo max 0.0353 (ln_p2_h_t5_f0.24) mediana 0.0157` y `7 passed` |
| mismo, con el ancho nominal `0,576·t·s` (sin el `+0,047` de las verticales) | `…::el_ancho_nominal_sin_la_constante_de_las_verticales_cae_en_tolerancia` | `ok` (todos ≤ 0,06) |
| `cargo test --workspace --offline` | en `crates\` | 283 pruebas `ok`, 0 fallidas |
| `python -m unittest discover -s tests` | `PEGCRAFT_EXE`, `PEGCRAFT_GPU_EXE` de este árbol | `Ran 700 tests in 409.661s`, `FAILED (errors=1)`: `test_plano_v2 ... test_diag_solos_v2_con_la_misma_pieza_de_referencia_da_iou_uno` (`KeyError: 'iou'`, `px_ref: 1`); tras ajustarla, `python -m unittest test_plano_v2` (en `tests\`) da `Ran 22 tests ... OK` y `iou: 1.0`. Las otras 699 pasaron en la corrida completa |
| `python -I -m unittest discover -s sightread/tests -t .` | | `Ran 325 tests ... OK` |
| `python -m unittest discover -s tools/publicar` | | `Ran 14 tests ... OK` |
| coste de una línea de 1920 × 1080 en diagonal (peor caso) más otra con perfil `area` | `pegcraft-render scene-ir perf.json --out perf.png` (release) | `real 0m2.029s` |

**Efecto observado en una prueba existente.** `test_diag_solos_v2_...` usaba un marcador cuya línea mide menos de 1 px: con el perfil de línea su alfa máximo queda bajo 0,5 y `diag.solos` (que cuenta alfa > 0,5) ve 1 px. Se agrandó el marcador M2 en esa prueba (escala 0,6); la herramienta no cambió. Es la consecuencia esperada de la regla: una línea fina ya no es un píxel a medio gris.

## Mutaciones (una por criterio, salida en rojo)

| Criterio | Mutación | Salida |
|---|---|---|
| `σ` = 0,36 px | `SIGMA = 0.001` | `38 casos: residuo max 0.2118 (ln1_h_t2_f0.54) mediana 0.1176`; `el_perfil_de_linea_reproduce_el_alfa_medido_de_cada_caso` y `el_ancho_nominal_…` FAILED |
| `w` escala con la transformación | el contorno se calcula después de transformar la ruta (el ancho local no escala) | `38 casos: residuo max 1.0000 (ln1_h_t5_f0.06) mediana 0.9843`; 4 pruebas FAILED (también `el_sigma_es_fijo_en_pixeles_de_salida_y_el_ancho_escala` y `la_ruta_lenta_y_la_rapida_dan_lo_mismo`) |
| el perfil `line` es otro camino | `Line` rasteriza como `area` (estado anterior) | residuo max 0,2667, mediana 0,1451, FAILED |

## Límites

- **Verticales `+0,047 px`.** Harmony ensancha las líneas verticales en esa constante; el motor no la aplica (un trazo de `scene_ir` no sabe su ángulo de Harmony y la constante no es de otras direcciones). Quien arma el ancho la suma. Sin ella, todos los casos siguen dentro de la tolerancia.
- **Solo trazos rectos a 0, 90 y 45 grados medidos**; curvas, ancho variable y otros ángulos: la regla es la sección transversal local, sin medir.
- **Bordes de relleno sin tocar** (no medidos). Color no negro y alfa parcial de la línea: no medidos (el color y el alfa del trazo se componen como siempre).
- **Puntas y esquinas** son las del trazo (`cap`, `join`); la entrega dice que el motor y Harmony no se distinguen del ruido.
- **Coste.** El perfil evalúa 256 celdas por píxel dentro de la caja del trazo (más 2 px de margen): una línea de pantalla completa en diagonal cuesta ~2 s en una forma; las líneas cortas, milisegundos.
- **GPU.** Un nodo con este perfil se rasteriza en CPU (mismo resultado que la CPU, probado con `el_trazo_con_perfil_de_linea_pasa_a_cpu`, que se salta si no hay adaptador wgpu).
- **Vector de oráculo.** El horneador ahora emite `profile: "line"` en todo trazo: cualquier escena horneada con líneas cambia de píxeles (es lo buscado); el banco debe recalcularse.
