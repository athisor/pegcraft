# Informe: Paso 5.1-5.2, `pegcraft-gpu` consume `scene_ir` y se compara con el rasterizador CPU

Fecha: 30-11-2026. Rama: `lector-gpu-ir` (base `lector` en `478a8bd`). Sala B: solo se tocó `crates/` y documentación. Quedan fuera el Paso 5.3 (migrar
`planofmt`, `compilar`, `dibujo`, `analisis` a `bake` v2) y retirar `paridad`.

## Qué se unificó

| Antes | Ahora |
|---|---|
| `pegcraft-gpu` era un binario que leía `escena.json` + SVG y copiaba la lógica de `pegcraft-render` | `pegcraft-gpu` es biblioteca + binario. El modo `scene_ir` (`src/ir.rs`) **depende del crate** `pegcraft-scene-ir`: usa su modelo (`Scene`, `Node`, `Paint`…), su validación (`parse`, `validate`) y su rasterizador CPU como respaldo. No copia código. |
| Creación de dispositivo, textura de salida y lectura de vuelta dentro de `main` | `src/contexto.rs` (`Contexto`, `Blanco`), compartido por el modo `scene_ir` y el heredado |
| `main.rs` de 710 líneas con todo | `main.rs` (despacho), `legacy.rs` (modo heredado, el código anterior movido y sin la creación del dispositivo ni la lectura de textura), `ir.rs`, `contexto.rs` |

`pegcraft-scene-ir` exporta ahora `parse_color` y `Affine` (única modificación de ese crate).

**El modo heredado se conserva** (`pegcraft-gpu <escena.json> …`, sin subcomando): lo invoca `pegcraft/gpu/render_lote.py` (`GPU_EXE` con `--lote`, `--ss`, `--aa-gauss`…).
Se comprobó: `python -m pegcraft hornear ejemplos/escena_minima/escena.xstage 1 <dir>` y luego `pegcraft-gpu <dir>/escena.json` produce el PNG (`cuadros_por_s` 69). Su
lectura de `escena.json` sigue duplicando la de `pegcraft-render` y la del visor (`render_gpu.rs`): se unifica con el Paso 6, no aquí.

No quedó dependencia que retirar de `pegcraft-gpu`: `roxmltree`, `png`, `serde_json` y `pollster` los siguen usando el modo heredado y la CLI. Se añadió `pegcraft-scene-ir` y la
característica `debug_layers` de `vello` (ver «Memoria de vello»). `crates/Cargo.lock` actualizado (una entrada nueva de dependencia interna y `pegcraft-gpu` 0.0.1 → 0.1.0).

## Uso

```powershell
crates\target\release\pegcraft-gpu.exe scene-ir escena_ir.json --out salida.png [--fallback-cpu] [--adaptador-reserva] [--etapas-cpu] [--repetir N]
```

Imprime un JSON con el adaptador, los nodos en GPU y en CPU, los tiempos y los avisos. Código de salida 3 si la política estricta rechaza algo.
Biblioteca: `pegcraft_gpu::{Contexto, renderizar, renderizar_json, Politica::{Estricta, FallbackCpu}}`.

## Qué soporta la GPU y qué no

Nada se aproxima en silencio. Con `Politica::Estricta` (por omisión) lo que vello no dibuja con la semántica del contrato es `Error::NoSoportado` con la ruta del nodo y el
motivo; con `Politica::FallbackCpu` ese nodo se rasteriza en CPU (`pegcraft-scene-ir`) con su opacidad y sus mattes, se recorta a su caja con contenido y se incrusta
como imagen premultiplicada; cada caso queda en `Informe::avisos`.

| Característica del contrato | GPU | Cómo |
|---|---|---|
| Formas: ruta SVG, rectángulo (con esquinas), elipse; `nonzero` / `evenodd` | sí | `Scene::fill` con la ruta de `kurbo` (misma tolerancia de aplanado que la CPU) |
| Trazos: ancho, `cap`, `join`, `miter_limit` | sí | `Scene::stroke` en espacio local (la transformación del nodo lo escala) |
| Transformaciones, orden, grupos aislados | sí | un grupo con hijos de mezcla no `normal` abre capa propia (aislamiento); si no, sus hijos se dibujan directo (equivalente por asociatividad) |
| `opacity` | sí | alfa de la capa del nodo, aplicado después de los mattes |
| Degradados lineal y radial, interpolación sin premultiplicar, *pad* | sí, con corrección | vello evalúa el degradado en la esquina del píxel y el contrato en el centro: se corrige con medio píxel de `brush_transform` (medido: sin la corrección, hasta 5 niveles de error en un degradado de 56 px) |
| `multiply`, `screen` | sí | `Mix::Multiply` / `Mix::Screen` con `SrcOver` (fórmulas idénticas a §6) |
| `add`, `light` | **solo con destino opaco** (nivel superior con fondo `#rrggbb`) | `Compose::Plus`. Con destino translúcido `Plus` acota el alfa a 1 y el contrato define `As + Ad − As·Ad`: el **padre** pasa a CPU |
| `divide` | no | vello no divide por el color de la fuente: el **padre** pasa a CPU |
| Mattes `inside` / `outside`, en cadena, anidados, con sus propios mattes y opacidad | sí | capa `DestIn` / `DestOut` dentro de la capa del nodo, con la transformación del padre |
| `blur` (desenfoque gaussiano de nodo) | no | vello no trae desenfoque de nodo: el **nodo** con `blur` pasa a CPU |
| Nodo `image` (`scene_ir` 1.2, §3.3) | no | vello filtra por vecino más cercano, bilineal o bicúbico, no por promedio de área exacto (BMP02): el **nodo** pasa a CPU (ver «Imágenes») |
| Mezcla imposible en un nodo del nivel superior | no | no hay padre al que pasar a CPU: se rasteriza **toda la escena** en CPU (aviso `Escena`) |

### Memoria de vello (hallazgo, no estaba en el plan)

`Renderer::render_to_texture` no reserva memoria dinámica de forma robusta. Con una escena sintética de 3 000 formas a 1920×1080 agotó su pila de mezclas (fija en `1<<20`
palabras: 4 096 baldosas con más de 4 capas anidadas) y **devolvió la textura entera transparente sin ningún error** (`bump.failed = 0x10`, etapa `coarse`). Las
primeras mediciones de tiempo de este informe (15–20 ms para 5 000 formas) eran de esa imagen vacía; se descartaron.

Corrección: se activa la característica `debug_layers` de `vello` (única forma de recibir los contadores `BumpAllocators`) y se usa `render_to_texture_async` (obsoleta pero
estable en 0.10) con un hilo que sondea el dispositivo mientras espera. Si `failed != 0`, el nivel superior se reparte en lotes (cada lote sobre la imagen del anterior, vía
imagen premultiplicada) y un lote que se parte hasta un solo nodo y aún falla pasa a CPU (reserva) o es error (estricta, mensaje con los contadores). En la escena de 5 000
formas a 1080p fallan 2 nodos del nivel superior (de ~700); el resto va por GPU. Con `--etapas-cpu` (`use_cpu`) vello no deja descargar los contadores
(`Buffer 'vello.bump_buf' is not available`): ese modo es solo de depuración y **no** detecta memoria agotada.

**Segundo hallazgo: el atlas de imágenes.** Los nodos pasados a CPU y la imagen del lote anterior entran a vello como imágenes. Su atlas llega a 8192×8192 (67 M px), conserva
las imágenes de pasadas anteriores hasta que llevan 2 generaciones sin usarse y solo las desaloja cuando una nueva no cabe; si aun así no cabe, **la omite sin aviso**. Con ~130 nodos
con desenfoque a 1080p (35 M px de recortes) quedó un hueco transparente de 45 000 px, y con otros tamaños el resultado cambiaba de una ejecución a otra (el orden de desalojo
depende de un `HashMap` con semilla aleatoria: con 12 M px por pasada falló 3 de 4 corridas). Mitigación: tope de 8 M px de imágenes por pasada (`PX_ATLAS_MAX`); si se supera, el lote se parte
igual que ante el agotamiento de memoria. Con ese tope, 5 corridas seguidas de la suite completa dieron el mismo resultado (media de borde 1,545 en la escena de 3 000 formas con desenfoques,
8 lotes). Es un **parche medido, no una garantía**: la causa está en vello (`vello_encoding::image_cache`) y no se probó otro adaptador. `PEGCRAFT_GPU_TRAZA=1` imprime por pasada
los contadores, los píxeles de imagen y los píxeles transparentes.

## Paridad GPU ↔ CPU

`crates/pegcraft-gpu/tests/paridad.rs`: 9 pruebas, todas con escenas 100 % sintéticas (catálogo construido a mano, fixtures de `pegcraft-scene-ir` y su generador
`sintetica::escena_sintetica`). Cada escena se rasteriza con el rasterizador CPU (`render`, ruta rápida) y con vello y se compara sobre el RGBA8 premultiplicado.
Sin adaptador wgpu las pruebas se **saltan con el mensaje `PRUEBA SALTADA …`** (`PEGCRAFT_GPU_REQUIERE=1` lo vuelve fallo). Aquí corrieron en una NVIDIA GeForce RTX 5060 Ti.

La comparación separa dos poblaciones: **borde** (píxeles a 1 px de un salto de más de 12 niveles entre vecinos, en cualquiera de las dos imágenes) e **interior** (el resto).

| Clase | Qué contiene | interior | borde máx. | borde p99 | borde media |
|---|---|---|---|---|---|
| `Alineada` | geometría en enteros: formas, orden, opacidad, `multiply`/`screen`/`add`/`light`, mattes, grupos, fondo translúcido | 1 | 1 | 1 | 1 |
| `Antialias` | elipses, rutas con curvas, rotación, trazos con cap/join, mattes con curvas, nodos con `blur` o `divide` en CPU | 1 | 48 | 32 | 4 |
| `Degradado` | lineal, radial, con alfa, rotado, trazo con degradado, fixtures `GRF01..04`, fixture completo | 2 | 48 | 32 | 4 |
| `Mixta` | escenas sintéticas de 120 a 5 000 formas | 10 | 128 | 32 | 4 |
| `Cpu` | toda la escena sale de la CPU | 0 | 0 | 0 | 0 |

### Por qué esas tolerancias

* **Alineada, 0–1:** cuando no hay antialias los dos rasterizadores dan el mismo píxel salvo el redondeo de la composición (el contrato ya admite 1 nivel).
* **Borde con antialias, 32 (p99) / 48 (máx.):** ningún motor da la cobertura exacta. `el_error_de_cobertura_de_cada_motor_contra_la_geometria_exacta` mide el error de cada uno contra la
  cobertura geométrica de un borde recto (rectángulo con bordes en fracciones de píxel): tiny-skia hasta 33 niveles (su cobertura sale de un supermuestreo de 4 sublíneas,
  cuantizada en pasos de 1/4, error ≈ 1/8) y vello hasta 9; en el área de una elipse tiny-skia da −0,62 % y vello −1,03 % (vello es **peor** en área). La diferencia entre
  ambos en un borde recto es, por tanto, ≲ 42; con dos bordes que se cruzan en un pixel se midió hasta 38 en las escenas de borde. 48 deja margen sobre lo medido; 32 en el p99 es la
  cota de un solo borde.
* **Degradado, interior 2:** tras la corrección de medio píxel los degradados difieren ≤ 1 en el interior (rampa de 8 bits de vello frente a paradas de 8 bits de tiny-skia); 2 deja un nivel de margen.
* **Mixta, interior 10 y máximo 128:** en miles de bordes superpuestos se mide interior de 4 a 8 y un máximo de 114 (un píxel aislado: p99 ≤ 22). **La causa del interior de 4–8 no está
  identificada**: se descartaron por separado los degradados, los trazos, los mattes, la opacidad, las mezclas, las transformaciones y la profundidad de anidamiento (quitar cada una
  deja el mismo error; diez grupos anidados con opacidad y `multiply` dan ≤ 1). No hay prueba de que no sea un defecto de vello o de la traducción; queda como pendiente.

Todo lo que pasa por la CPU de reserva coincide con el rasterizador CPU a ≤ 1 nivel (la imagen se cuantiza a 8 bits al incrustarla y vello la recompone).

### Resultados medidos

La tabla por caso (interior, borde, nodos en GPU y CPU) se imprime con `cargo test --release -p pegcraft-gpu --test paridad -- --nocapture --test-threads=1`. Resumen del catálogo (RTX 5060 Ti): 60 casos (catálogo hecho a mano, fixtures de `pegcraft-scene-ir` y escenas del generador sintético), todos dentro de su clase; `Alineada` máximo 1; `Antialias` borde máximo 35 y p99 28; `Degradado` interior 2, borde máximo 38; el catálogo con las etapas de vello en CPU (`use_cpu`) da los mismos valores.

## Tiempos CPU frente a GPU

`cargo run --release -p pegcraft-gpu --example bench_gpu_vs_cpu -- 1000 3000 5000`: lienzo 1920×1080, escena de `escena_sintetica(n, 7, …)`, mediana de 2–3
corridas tras una de calentamiento; GPU incluye la lectura de vuelta a la CPU; «CPU» es `pegcraft_scene_ir::render` (ruta rápida, todos los hilos).

Medido con el binario final (RTX 5060 Ti, 1 corrida tras calentamiento; los milisegundos de «GPU» incluyen la lectura de vuelta; «dif media» = diferencia media por byte RGBA contra la CPU):

| Formas | Escena | CPU ms | GPU ms (render + lectura) | traducción ms | CPU de reserva ms | Nodos GPU / CPU | dif. media |
|---|---|---|---|---|---|---|---|
| 1 000 | soportada (todo en vello) | 891 | 13 | 2 | 0 | 1 365 / 0 | 0,268 |
| 3 000 | soportada | 2 822 | 95 | 16 | 0 | 4 028 / 0 | 0,312 |
| 5 000 | soportada | 4 877 | 217 | 52 | 0 | 6 740 / 0 | 0,295 |
| 1 000 | con desenfoques | 1 115 | 47 | 65 | 1 159 | 1 226 / 51 | 0,273 |
| 3 000 | con desenfoques | 3 396 | 240 | 750 | 13 502 | 3 511 / 130 | 0,386 |
| 5 000 | con desenfoques | 5 846 | 402 | 1 314 | 23 614 | 5 966 / 247 | 0,302 |
| 1 000 – 5 000 | original del generador (con `add`/`light`/`divide` en el nivel superior) | = CPU | – | – | toda la escena | 0 / 0 | 0,000 |

Lo que se lee de la tabla: **cuando todo se dibuja en vello la GPU es 18–65 veces más rápida** (render y lectura de vuelta; con la traducción, 17–60×). **Cuando hay desenfoques la reserva por nodo
es más lenta que la CPU sola** (0,2×–0,9×): cada nodo en CPU se rasteriza en un lienzo completo y, con muchos, ese costo domina (ver pendientes). Un `divide`, un `add` sobre un destino translúcido o un `light`
en el nivel superior mandan **toda la escena** a la CPU, como el contrato exige. (Una primera tabla con tiempos de 15–20 ms para 5 000 formas era de la imagen vacía descrita arriba y se descartó.)

## Imágenes

`scene_ir` 1.2 agrega el nodo `image` (§3.3 de `docs/formato/scene-ir.md`): mapa de bits RGB opaco cuyo valor por píxel es el **promedio de área exacto** de los texeles bajo la
transformación (BMP02). Política de la GPU: **todo nodo `image` se rasteriza en CPU**, nunca con el filtro de vello.

* **Por qué no vello.** `ImageQuality` de vello/peniko ofrece `Low` (vecino más cercano), `Medium` (bilineal) y `High` (bicúbico); ninguno es el filtro de caja exacto. Coinciden con el
  contrato solo en casos particulares (copia píxel a píxel con traslación entera y escala 1; ampliación entera con bordes sobre enteros) y fallan en cuanto el borde cae en una fracción
  (el píxel de borde debe mezclar `0,769` del color de la izquierda) o hay reducción, giro o sesgo, donde vello aliasea o promedia con otra función. El atlas de imágenes de vello, además, descarta
  sin aviso lo que no le cabe (hallazgo 2, arriba), así que subir la fuente completa de una imagen grande tampoco es seguro. Detectar los casos exactos y mandar solo esos a vello se
  descartó por ahora: el ahorro es pequeño (la CPU rasteriza el nodo a ~26 ms a 1080p) y duplicaría la superficie que hay que mantener en paridad.
* **Política estricta (por omisión).** Un nodo `image` es `Error::NoSoportado` con su ruta (`layers[0]`, `layers[0].children[1]`, `layers[0].mattes[0].source`) y el motivo «vello no filtra por
  promedio de área exacto»; el binario sale con código 3.
* **`--fallback-cpu`.** El nodo (con su opacidad, `blend`, `blur` y mattes) se rasteriza con `pegcraft-scene-ir`, se recorta a su caja con contenido y se incrusta en la escena de vello como imagen
  premultiplicada; el aviso queda en `Informe::avisos`. Una imagen como **fuente de un matte** también va a CPU (solo cuenta su alfa, que es 1 dentro de su rectángulo). El tope `PX_ATLAS_MAX`
  cuenta los píxeles recortados del nodo, no la fuente, de modo que una imagen de fuente grande ya reducida no agota el atlas; el reparto en lotes es el de siempre.
* **Fuentes `path`.** `pegcraft-gpu scene-ir` resuelve los PNG relativos a la carpeta del documento (`renderizar_json_en`); `renderizar_json` sin carpeta rechaza una fuente `path` igual que
  `pegcraft_scene_ir::parse`.

Paridad medida (`cargo test --release -p pegcraft-gpu --test paridad`; imágenes sintéticas generadas en la prueba: cuadrantes de 4 colores y tableros). Tolerancias: las de la clase del caso, y
en los casos de imagen solos la diferencia medida fue de 0 a 1 nivel porque los mismos píxeles de la CPU pasan por una composición `SrcOver` de vello sobre el fondo (redondeo de 8 bits):

| caso | clase | interior máx | borde máx |
|---|---|---|---|
| `imagen_alineada_entera`, `imagen_con_opacidad`, `imagen_girada`, `imagen_volteada_horizontal`, `imagen_tablero_reducido_a_la_mitad`, `imagen_sobre_fondo_translucido`, `imagen_con_mezcla_multiply`, `imagen_como_fuente_de_un_matte` | Alineada / Antialias | 0 | 0 |
| `imagen_con_borde_fraccionario`, `imagen_recortada_por_un_matte` | Antialias | 0 | 1 |
| `imagen_entre_formas_de_vello_en_un_grupo` (el borde es el antialias del círculo de vello, no de la imagen) | Antialias | 0 | 30 (p99 15) |
| `una_imagen_con_ruta_png_se_resuelve_junto_al_documento` (PNG con alfa 0 en un texel, que sale opaco) | exacta | ≤ 1 | ≤ 1 |

Las pruebas estrictas añaden tres rechazos (`imagen`, `imagen anidada`, `imagen como fuente de matte`) con su ruta y motivo.

## Limitaciones y pendientes

* **Fallback por nodo caro:** cada nodo pasado a CPU se rasteriza en un lienzo completo (≈ 26 ms a 1080p aunque el nodo sea pequeño; ≈ 100 ms con un `blur` grande) y sus recortes se suben al atlas
  de imágenes de vello. Con muchos nodos con `blur` la GPU pierde (tabla). Rasterizar cada nodo en un lienzo recortado a su caja más el margen `ceil(3σ)` lo arreglaría; no se hizo. Las cajas ya
  rasterizadas se conservan entre reintentos de lote (`cache`), a costa de memoria (≈ 140 MB con 35 M px de recortes).
* `blur`, `divide` y `add`/`light` sobre destino translúcido no tienen versión GPU. Un desenfoque en un *compute shader* propio sobre una textura intermedia es viable (el modo
  heredado ya trae uno para la reducción) y queda para después.
* La causa del error de interior de 4–8 niveles en escenas mixtas grandes no está identificada (ver arriba).
* Un solo nodo del nivel superior que agota la pila de mezclas de vello pasa entero a CPU; partir un grupo grande por sus hijos reduciría esos casos.
* El modo heredado (`escena.json`) sigue copiando la lectura de `pegcraft-render` y el visor tiene otra copia (`render_gpu.rs`): Paso 6.

## Verificación (salidas crudas resumidas)

| Qué | Comando | Salida |
|---|---|---|
| Rust, todo el workspace | `cargo test --workspace --offline` (desde `crates\`) | `pegcraft-gpu paridad: 10 passed (116 s en debug)`, `degradados_harmony 20 passed`, `doradas 37 passed`, `doradas_v1_1 13 passed`, `equivalencia_rapido 9 passed`, `EXIT=0` |
| Rust, release | `cargo build --release --offline` | `Finished release`, `EXIT=0` |
| Paridad en release, 5 corridas seguidas | `cargo test --release -p pegcraft-gpu --test paridad -- --test-threads=1` | `10 passed; 0 failed` las 5 veces, mismos números (media de borde 1,545 en la escena de 3 000 formas con desenfoques) |
| Mutación (orden de los nodos del nivel superior invertido en vello: `for i in rango.rev()`) | mismo comando, solo `paridad_gpu_cpu_del_catalogo` | `68 fallo(s) de paridad` (p. ej. `orden_de_capas: interior 255 > 1`, `fondo_translucido: interior 128 > 1`, `sintetica_120_formas_semilla_1_sin_cpu: interior 223 > 10`); restaurado: `10 passed` |
| `pegcraft ver` de la escena mínima, motor v1 | `python -m pegcraft ver ejemplos/escena_minima/escena.xstage 1 -o …`; comparación con la salida del binario anterior y con `esperado_f1.png` | `max 0 n>0 0` en las dos (idéntico byte a byte) |
| Modo heredado de `pegcraft-gpu` | `python -m pegcraft hornear … 1 <dir>` y `pegcraft-gpu <dir>/escena.json --out …` | genera el PNG; diferencia máxima 66 contra `pegcraft-render` (antialias) |
| sightread | `python -I -m unittest discover -s sightread -t . -p "test_*.py"` | `Ran 316 tests … OK` |
| pegcraft | `python -m unittest discover -s tests` (entorno con numpy, Pillow, scipy y fontTools) | `Ran 450 tests … OK (skipped=5)` |
| publicar | `python -B -m unittest discover -s tools/publicar -p "test_publicar.py"` | `Ran 14 tests … OK` |
| Escáner anti-fugas | `publicar.py --origen <worktree> --destino <limpio> --prohibidos … --en-seco` (tras el commit) | `escaner limpio: 433 archivos permitidos` (0 hallazgos) |
