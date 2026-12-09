# Informe del Paso 3d: degradados en `bake2` (GR01-GR04) y residuales del `.tvg` (GR05, GR07)

Fecha: 30-11-2026. Rama: `lector-bake2-3d` (base `lector`, commit `bdaec0a`). Sala B: solo se leyeron el plan, la entrega de Sala A del paso 3d (`LEEME.md`, `regla_GR01` a `regla_GR07`, `medicion_*.json`, `fixtures/GRF01-19`, `specs/`) y este repositorio (`pegcraft/bake2/`, `sightread/`, `crates/pegcraft-scene-ir`, `docs/informes/paso-3a` a `3c`,
`docs/formato/scene-ir.md` v1.1). No se abrió ni importó `pegcraft/bake/` (en especial `gradientes.py`), `pegcraft/deformador/` ni `pegcraft/planofmt/`.

Declaración: un `grep` amplio que se lanzó para ubicar los usos de `sightread.plt` listó, por accidente, tres líneas de `pegcraft/bake/gradientes.py` (dos `import`/llamadas a `plt.paletas` y a `plt.paleta_tvg`). No se abrió el archivo ni se usó nada de ahí: la lectura de las paradas sale de la API pública y documentada de `sightread.plt` (`paletas`, `leer`) y su docstring. Queda dicho para que Sala A lo pueda
descontar o repetir el paso si lo considera contaminación.

## 1. Cambios al contrato

Ninguno. `scene_ir` 1.1 ya expresa Harmony: interpolación sin premultiplicar y *pad* (§3.2); el marco no uniforme se logra con `transform` y el degradado canónico. Las dos aclaraciones que propone Sala A para §3.2 (un marco no uniforme se escribe con `transform`, no con `r` distinto por eje; el muestreo en el centro es del contrato y un traductor de Harmony compensa la media celda) **no se
editaron** aquí: son texto del contrato y se dejan a quien lo mantiene.

**Propuesta, sin implementar: `paint.sample_offset`** (px, defecto `[0, 0]`) en lugar de correr los puntos en el traductor.
A favor: la media celda es una propiedad del muestreo y no de la geometría del degradado; el traductor no tendría que conocer la matriz al lienzo para escribir el degradado (hoy `hornear` lo corrige al emitir, cuando ya hay `px`); un degradado calculado por otro productor se corregiría igual.
En contra: sube el contrato (campo nuevo, versión 1.2) y hay que implementarlo en el rasterizador y en `pegcraft-gpu`; la corrección actual cuesta 30 líneas en el traductor y deja el contrato intacto. Se prefirió no tocar el contrato en este paso.

## 2. Tabla id → función

| Id | Qué dice | Dónde |
|---|---|---|
| GR01 | marco por omisión = caja de **todos** los puntos del contorno (extremos y puntos de control Bézier); lineal `t = (u − x0)/w`, marco `(x0, centro y, w, w)`; radial elipse de centro la caja y semiejes `w/2`, `h/2`. Se escribe como `transform` = marco del contorno, geometría normalizada `((u − ox)/xx, (v − oy)/yy)` y degradado canónico (`linear (0,0)→(1,0)`, `radial (0,0) r=1`) | `degradados.leer_ruta`, `todos_los_puntos`, `caja`, `marco`, `ruta_normalizada`, `forma_degradada`; `formas._formas_de` |
| GR02 | paradas RGBA sin premultiplicar, posiciones de la paleta (0 a 100) → `offset` 0..1; *pad* y corte duro son del contrato; hasta 8 paradas, las demás se descartan con aviso; paradas desordenadas se ordenan con aviso | `degradados.paradas_de_fila`, `paradas_de_paleta` (lee la `.plt` con `sightread.plt.paletas` y `leer`; la paleta de la escena gana sobre la del elemento) |
| GR03 | muestreo media celda atrás en el marco del objeto: `o_img = −0,5 (n_u + n_v)` con `n_u`, `n_v` los unitarios (lienzo, y abajo) de las imágenes de los ejes `+u`, `+v` del dibujo; se corren los puntos del degradado `δ = (S⁻¹ L⁻¹)(−o_img)` (`L` = parte lineal de la matriz dibujo → lienzo, `S = diag(xx, yy)`); la geometría no se mueve | `degradados.media_celda`, `con_media_celda`; se aplica en `hornear._Contexto.nodo_ir`, porque necesita la matriz al lienzo (`px`) que solo existe al emitir |
| GR04 | el degradado es solidario con la forma: escala, giro y espejo llegan por la cadena de transformaciones (no hay operación propia). `skew` no medido: aviso si los ejes del dibujo llegan no ortogonales | cadena de `hornear` (sin código nuevo); `con_media_celda` (el aviso) |
| GR05 | la matriz propia del degradado (`TGCO`) no está medida: si no es la identidad, aviso con la matriz y se usa el marco por omisión; trazo con degradado: aviso y se omite el trazo | `degradados.matriz_propia`; `formas._formas_de` |
| GR06 | corpus: degradados raros en producción → la prioridad fue la corrección, no la cobertura | (decisión de alcance, §4) |
| GR07 | texto `TGND`, `tGTB` de 29 B y texturas: solo aviso con cuenta por dibujo, sin implementar | `degradados.avisos_residuales`; `formas.por_arte_del_modelo` |

### Cómo se obtiene el degradado de un dibujo (decisión de diseño)

`sightread.tvg.a_svg` no dibuja los degradados ni las texturas (descarta esa forma sin avisar). Sin tocar `sightread` (se sincroniza en un solo sentido), `formas.por_arte_del_modelo` hace una **copia del modelo** de `decodificar` en la que cada color de paleta de tipo `degradado` o `textura` se cambia por un color sólido **centinela único** (uno que ningún otro color de la paleta usa) y pide el SVG a `a_svg`. La forma que sale pintada con un
centinela es el degradado (o la textura); se reconstruye con su marco y sus paradas. Así el armado de los contornos (regiones, huecos, `evenodd`) sigue siendo el del lector y no se duplica. El modelo original no se modifica (hay una prueba).

## 3. Decisiones y por qué

| # | Decisión | Por qué |
|---|---|---|
| 1 | La media celda se aplica al **emitir** (`nodo_ir`), sobre una copia de la forma | depende de la matriz dibujo → lienzo (giro, espejo, escala de la cadena y de la cámara); las formas se guardan en caché por dibujo y no pueden llevar un `δ` de un READ concreto. La copia evita contaminar la caché entre dos READ del mismo dibujo (hay una prueba) |
| 2 | Marco lineal con `yy = w` y radial con `(w/2, h/2)` | es lo que lee Harmony (GR01); el `yy` del lineal no interviene en `t` pero así el marco coincide con el medido |
| 3 | Un degradado en varios contornos de **una misma capa** usa la caja del conjunto, con aviso | un marco por contorno no está medido. Contornos en capas distintas son rellenos distintos y cada uno tiene su marco |
| 4 | Tipo de degradado desconocido (no `Linear`/`Radial`), sin paradas, o sin fila en ninguna paleta declarada: se omite la forma con aviso | no se inventa un degradado |
| 5 | Más de 8 paradas: se conservan las 8 primeras con aviso | GR02 midió que el color de paleta creado por script conserva las 8 primeras; en una `.plt` guardada desde la interfaz no está medido |
| 6 | GR05: «matriz distinta de la identidad» = alguna de las matrices `TGCO` del color con un valor a más de 1e-6 de `(1,0,0,1,0,0)`; el degradado se dibuja igual con el marco por omisión | es el criterio del encargo. Si Harmony guarda siempre una matriz no identidad (no se pudo observar: ver §5), el aviso saldrá en todos los degradados reales, lo que sería información, no ruido |
| 7 | Los avisos de GR07 salen con cuenta por dibujo (y por tamaño de `tGTB`); ya no se repite un aviso por arte | el aviso del lector sale una vez por arte; se agrupa con cuenta |
| 8 | El nodo `shape` de un degradado lleva `transform`; los demás nodos siguen sin él (hay una prueba) | el contrato lo permite (§3.2); no se cambia la forma de los sólidos |

## 4. Alcance y lo que no se hizo

- **Prioridad**: corrección sobre cobertura (los degradados son raros en producción, GR06). Cada caso soportado está medido contra Harmony por las fixtures; lo demás avisa.
- No se implementó GR07 (texto `TGND`, `tGTB` de 29 B, texturas): solo aviso con cuenta.
- No medido y avisado: `skew`, marco girado o sesgado del degradado y su relación con el `TGCO` (GR01/GR05), trazos con degradado, cadenas con cámara en perspectiva, `READ` con posición fraccionaria.
- **Revisar `BI03` (3c)**: GR04 observa que `rotation/z` con `separate = false` no gira nada y que el atributo que gira es `angle`; la «rotación del PEG ignorada» del BurnIn se midió con `rotation/z`. No se tocó (es del paso 3c y de Sala A repetir la medida con `angle`); el evaluador de `sightread` ya lee `rotation/anglez` y, si falta, `angle`
  (`sightread/lector/evaluar.py`). Las pruebas de GR04 de este paso usan `rotation/anglez`.

## 5. Pruebas

### Rust: `crates/pegcraft-scene-ir/tests/degradados_harmony.rs`

Rinde los 19 `scene_ir` de las fixtures (`tests/fixtures/degradados/GRF01-19`: `scene_ir`, PNG esperado de Harmony y `meta.json`). Revisión previa de las fixtures: 100 % sintéticas (ids `grfNN`, formas geométricas, sin rutas de disco ni nombres; se buscó `X:\`, `X:/` en los 57 archivos: ninguno), así que se copiaron tal cual. Pesan 348 KB. Los 19 PNG esperados se admiten al publicar con una línea en `tools/publicar/fixtures.permitidos` (el escáner exige PNG real y sin metadatos de texto: pasan).
Se añadió `png = "0.18"` como `dev-dependency` (ya estaba en `Cargo.lock` como dependencia de `tiny-skia`; el cambio del `Cargo.lock` es una línea).

Criterio de comparación: **solo el interior** (a 3 px o más del borde; el borde se calcula rindiendo la misma forma con relleno sólido, así que no depende del alfa del degradado) y el color solo donde ambos alfas pasan de 8. Con los dos alfas desde 240 el color se compara sin premultiplicar; con menos alfa, **premultiplicado y con cota doble** (`|d(c·a)| ≤ |dc|·a + c·|da|`).
Motivo: el rasterizador guarda 8 bits premultiplicados y el color recto se amplifica `255/alfa` veces (cuantización, no error del degradado); con comparación recta sin más, `GRF02`, `GRF03`, `GRF07` y `GRF11` fallaban por 3 a 19 niveles en pixeles de alfa 20 a 130 que valen lo mismo a la vista.

Error medido (`cargo test --release -p pegcraft-scene-ir --test degradados_harmony -- --nocapture`, color / alfa, en niveles de 8 bits; tolerancia 2):

| GRF | color / alfa | GRF | color / alfa | GRF | color / alfa |
|---|---|---|---|---|---|
| 01 | 1 / 0 | 08 | 1 / 0 | 15 | 1 / 0 |
| 02 | 2 / 1 | 09 | 1 / 0 | 16 | 1 / 0 |
| 03 | 1 / 1 | 10 | 1 / 0 | 17 | 1 / 0 |
| 04 | 1 / 0 | 11 | 1 / 1 | 18 | 1 / 0 |
| 05 | 1 / 0 | 12 | **4 / 2** (tol. 3 de Sala A) | 19 | 2 / 0 |
| 06 | 0 / 0 | 13 | 1 / 0 | | |
| 07 | 2 / 1 | 14 | 1 / 0 | | |

**Desviación declarada en `GRF12`**: Sala A midió 2,89 con una evaluación en coma flotante y fijó la tolerancia en 3; el rasterizador de 8 bits premultiplicados llega a 4 en la zona de pendiente de más de 3 niveles por píxel (verificado: coincide con el modelo analítico dentro de ±1 en esos píxeles). La prueba usa 4 **solo ahí** (`tolerancia + 1` para `GRF12`). Alfa 2 ≤ 3.

### Python: `tests/test_bake2_3d.py` (43 pruebas)

Declaración: `tvg_minimo` solo escribe colores sólidos y no se obtuvo un `.tvg` de degradado de Harmony (GR05). Las pruebas escriben un `.tvg` real cuya TPAL declara un color de degradado (`TCGC` con cuerpo de un byte: el lector solo mira la etiqueta) o de textura (`TCTC`), con las paradas en una `.plt` de la escena
(`PALETTE_LIST` + `palette-library`). **Lo que se verifica es la traducción de la estructura que lee `sightread.tvg`, no el contenido de un `.tvg` guardado por Harmony.** El `TGCO` con matriz no identidad (GR05) también está simulado.

| Grupo | Qué prueba |
|---|---|
| `TestMarco` (GR01) | marco lineal y radial (GRF01, GRF09/10), caja con puntos de control Bézier (contorno con arco de punto más alto real 425 y control a 500 → `oy = yy = 250`), triángulo, caja degenerada, un marco por capa, varios contornos en una capa, el centinela no choca con un sólido ya existente y el modelo original no se toca |
| `TestParadas` (GR02) | RGBA tal cual (un color con alfa 0 cuenta), posiciones 0..100 → 0..1, corte duro, 12 paradas → 8 con aviso, exactamente 8 sin aviso, desordenadas, tipo desconocido, sin fila en la paleta |
| `TestMediaCelda` (GR03, GR04) | tabla medida de `regla_GR03.md` (sin giro, 90°, 160°, espejos), la fórmula `o_up` independiente para 6 combinaciones de giro, escala y espejo, `δ` lineal y radial contra la `meta.delta_local` de `GRF12`, la forma original y la geometría no se tocan, la forma sólida pasa igual, aviso de ejes sesgados |
| `TestResiduales` (GR05, GR07) | matriz propia → aviso y misma forma, trazo con degradado → aviso, texturas contadas, texto y `tGTB` de 29 B con cuenta |
| `Escena` | `hornear` de una escena con un READ: marco, paradas y `δ > 0`; dos READ del mismo dibujo con escalas distintas (el `δ` local es proporcional a `1/escala` y la caché no se contamina); sin paleta: omite con aviso y dibuja el trazo; los avisos de GR07 llegan a `Horneado.avisos`; un dibujo sin degradados no cambia |
| `TestRender` | de punta a punta: hornea, rasteriza con `pegcraft-render` y compara con el modelo analítico de Harmony (`t` evaluado en `centro + o_img`) en el interior, a 1920×1080: lineal y radial elíptico sin giro (error 0,50), cinco combinaciones de giro 30°, escala 1,4×0,6, giro 160° con escala 0,7, espejo horizontal con giro 30° y espejo doble (error 0,49 a 0,50), y un alfa 255 → 0 sin premultiplicar (tolerancia 3). Control: sin la media celda el mismo caso se aparta más de 2 |

### Mutaciones en rojo (cada una sobre el código, restaurado después con comparación byte a byte)

| Mutación | Pruebas que caen |
|---|---|
| **interpolación premultiplicada** (Rust: `stops_sk` premultiplica los colores de las paradas antes de interpolar) | `grf02_lineal_alfa_255_a_0`, `grf03_lineal_alfa_200_a_60`, `grf07_lineal_4_paradas_con_alfa`, `grf11_radial_alfa_255_a_0`, `grf12_radial_meseta_y_pad` (5 de 20; las opacas no cambian) |
| **interpolación premultiplicada** (Python: `paradas_de_fila` premultiplica el RGB) | `test_gr02_rgba_tal_cual_y_posiciones_de_0_a_100_a_0_1`, `test_gr02_el_contrato_interpola_sin_premultiplicar_no_se_convierte_el_color`, `test_gr02_alfa_sin_premultiplicar_en_el_render` |
| **sin media celda** (`con_media_celda` con `δ = 0`) | 14 fallos: `test_gr03_sin_giro_corre_...`, `test_gr03_radial_mueve_el_centro`, `test_gr03_cuadra_con_el_delta_local_de_las_fixtures_de_harmony`, `test_gr01_gr03_lineal_negro_a_blanco_en_la_caja_con_media_celda`, `test_gr01_gr03_radial_elipse_oblicua`, `test_gr04_el_degradado_sigue_al_giro_la_escala_y_el_espejo` (5 subcasos), `test_la_escena_con_un_degradado_...`, `test_la_cache_de_formas_...` (las dos últimas aparecen dos veces porque `TestRender` hereda `Escena`) |
| **marco sin los puntos de control** (`todos_los_puntos` devuelve solo el último punto de cada comando) | `test_gr01_la_caja_incluye_los_puntos_de_control_bezier`: `[500.0, 0.0, 0.0, 100.0, 500.0, 100.0] != [500.0, 0.0, 0.0, 250.0, 500.0, 250.0]` |

Una primera versión de la prueba del arco Bézier usaba un contorno cuyos extremos quedaban en la misma altura: la mutación la hacía caer por una caja degenerada (un `ValueError`) y no por la aserción del marco. Se rehízo con extremos a distinta altura y ahora cae por el valor.

### Verificación (salidas crudas, en el worktree)

| Comando | Resultado |
|---|---|
| `cargo test --workspace --manifest-path crates/Cargo.toml` | `degradados_harmony`: 20 passed; `doradas`: 37 passed; `doradas_v1_1`: 13 passed; el resto 0 pruebas; sin fallos |
| `python -I -m unittest discover -s sightread -t . -p "test_*.py"` | `Ran 316 tests … OK` |
| `python -m unittest discover -s tests` (un Python con numpy, Pillow, scipy y fontTools) | `Ran 373 tests … OK (skipped=5)` (330 + las 43 de `test_bake2_3d.py`) |
| `python -B -m unittest discover -s tools/publicar -p "test_publicar.py"` | `Ran 14 tests … OK` |
| `pegcraft ver ejemplos/escena_minima/escena.xstage 1` | v1: idéntico a `esperado_f1.png`; v2 (`--motor v2`): `px_ok` T0 0,99833, T1 y T8 1,00000 (error máx. 2/255; igual que en 3a y 3c) |

## 6. Pendientes

- Sala A: el pedido de los dibujos pintados a mano (degradado lineal y radial con el marco girado y sesgado) sigue abierto; con eso se cierra GR01/GR05 (marco general y relación con el `TGCO`) y se puede sustituir la prueba con `.tvg` simulado por una con un `.tvg` de Harmony.
- `BI03`: repetir la medida de la rotación del PEG con `angle` (§4).
- Contrato: decidir entre las aclaraciones de §3.2 y el campo `paint.sample_offset` (§1).
- GR07 en orden de peso: texto (renderizar uno con capa de texto y otro sin ella), `tGTB` de 29 B, texturas.
- `GRF12`: si se quiere la tolerancia de 3, el rasterizador tendría que acumular en coma flotante hasta la salida (hoy 8 bits premultiplicados).
