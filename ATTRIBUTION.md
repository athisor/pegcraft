# Atribución

pegcraft es un proyecto independiente, hecho con el método de sala limpia de `sightread/` (ver [NOTICE](NOTICE) y la auditoría del Paso 7, [`docs/informes/paso-7-auditoria.md`](docs/informes/paso-7-auditoria.md)). Durante el diseño se consultó la familia
de aplicaciones y bibliotecas de código abierto **ArtCraft** (organización de GitHub `storytold`). Este archivo registra,
**por separado para cada paquete**, qué se (1) *usó como dependencia*, (2) *solo se observó* como referencia de diseño,
(3) *se copió o adaptó* y (4) *se extendió o modificó*, y qué *no se usó en absoluto*.

Etiquetas de evidencia: **[M]** verificado en el código, los manifiestos o el historial (se hizo una comparación de texto contra las fuentes originales);
**[I]** inferido de documentación o lectura; **[N]** no verificado. Nada se afirma como copiado si no lleva [M].

Todos los paquetes declaran `license = "MIT OR Apache-2.0"` en su `Cargo.toml` y traen `LICENSE-MIT`, `LICENSE-APACHE` y un `NOTICE` que dice
«Copyright (c) 2026 ArtCraft Team and the *\<paquete\>* contributors» [M, leído en los repositorios originales].
pegcraft no usa los nombres ArtCraft, AniCraft, VectorCraft, EffectCraft, FilmCraft, MaterialCraft ni SoundCraft como nombre o marca propios.

## Resumen

| Paquete | Dependencia | Solo observado | Copiado / adaptado | Extendido |
|---|---|---|---|---|
| craft-ui / craft-libs | **no desde el Paso 6** (retirada; antes git con rev fijo) | ejemplo de docking | sin código [M] | no |
| forks de egui / winit (`storytold/egui`, `storytold/winit`) | **no desde el Paso 6** (el `[patch]` se quitó) | – | el bloque `[patch]` se copió del manifiesto de FilmCraft y **ya no existe** [M] | no |
| FilmCraft | no | lectura adelantada, shuttle, notas de composición | nada vigente: el bloque `[patch]` y su comentario se retiraron del repositorio (Paso 6); el `Cargo.lock` se generó desde cero [M] | no |
| AniCraft | no | rasterizador, trazos, recortes/máscaras, UI de línea de tiempo y escenario | **nada** [M] | no |
| VectorCraft | no | uso de `vello_cpu`, trazos de ancho variable, pruebas doradas | nada [N: no se comparó código] | no |
| EffectCraft | no | máscaras tiny-skia/kurbo, track matte, keyframes, dock | nada [M en dock y panel kit; N en el panel de capas] | no |
| MaterialCraft | no | patrones del editor de nodos | nada [M] | no |
| SoundCraft | no | solo arquitectura | nada | no |

## craft-ui y craft-libs  (`storytold/craft-libs`)

**Estado actual (30-11-2026, Paso 6): ya no es dependencia de ningún crate del workspace.** La interfaz nueva (`pegcraft-ui-shell`) usa `egui_dock` (MIT, crates.io) para el acoplado de paneles. `pegcraft-viewer-craft`, único usuario de `craft-ui`, se retiró el 30-11-2026 (decisión D10); lo que sigue describe su historia.

1. **Dependencia [M].** `craft-ui` desde `https://github.com/storytold/craft-libs`, fijado en la revisión
   `6e03f65bf45181db77ba6229716e6624db9eb25b`, características `serde` y `system_fonts` (ver `crates/pegcraft-viewer-craft/Cargo.toml`; los forks, en `crates/Cargo.toml`).
   Se usa para el docking (`craft_ui::docking`, `craft_ui::layout`) y la pila de fuentes (`craft_ui::fonts`). Licencia: MIT OR Apache-2.0.
   Vienen con él crates transitivos de craft-libs (por ejemplo de i18n y fuentes) [I]. La API es inestable (v0.1.0) y solo se obtiene por git.
2. **Observado [M].** `crates/ui/examples/docking_native.rs`: la idea de un `enum` de paneles más un `Layout<Panel>` dibujado por una implementación de `DockContent`.
3. **Copiado/adaptado.** Ningún código. Una comparación de líneas normalizadas entre `docking_native.rs` y `crates/pegcraft-viewer-craft/src/main.rs` halló solo 5 líneas comunes de 354,
   todas del arranque estándar de `eframe` o de las firmas obligatorias de `DockContent` (`body`, `logical_label`) [M]. Los cuerpos son distintos.
4. **Extendido.** Nada se modifica; pegcraft solo llama a la API pública.

## Forks de egui y winit  (`storytold/egui`, `storytold/winit`)

**Estado actual (30-11-2026, Paso 6): ya no son dependencia.** `crates/Cargo.toml` no tiene `[patch]` y `Cargo.lock` no contiene fuentes git; egui y eframe vienen de crates.io. Lo que sigue describe la historia del visor heredado.

1. **Dependencia [M].** Mediante `[patch.crates-io]` en `crates/Cargo.toml` (raíz del workspace): `storytold/egui` en `6d518fc799681571963842f95b55a6b68431b15a`
   (egui, epaint, ecolor, emath, egui-winit, egui-wgpu, egui_glow, egui_extras, egui_kittest y otros) y `storytold/winit` en
   `a517b3846ee8457d84ee4975110bfda6797c44dc`. Licencias: MIT OR Apache-2.0 (fork de egui) y Apache-2.0 (fork de winit, según detecta GitHub) [M].
   La característica `default_fonts` de egui trae sus fuentes incluidas, con sus propias licencias (OFL / Ubuntu Font Licence) [I]; este repositorio no las redistribuye.
2. **Observado.** –
3. **Copiado.** La lista de URL de git y revisiones fijas del bloque `[patch.crates-io]` (ver FilmCraft abajo).
4. **Modificado.** No.
Riesgo: las revisiones solo viven en GitHub; conviene `cargo vendor` antes de depender de ellas.

## FilmCraft  (`storytold/filmcraft`)

1. **Dependencia.** Ningún crate de FilmCraft es dependencia [M].
2. **Observado [I].** Documentación y cabeceras: un lector con lectura adelantada y un control shuttle en el crate de UI, y un compositor CPU en f32 premultiplicado de luz lineal.
   La comparación de código de `play_ahead.rs` y `shuttle.rs` contra `main.rs` no halló líneas comunes [M].
3. **Copiado/adaptado [M].** `crates/Cargo.toml` (antes `crates/pegcraft-viewer-craft/Cargo.toml`):
   - el bloque `[patch.crates-io]` (unas 20 entradas git con revisiones fijas) y la línea de comentario que lo precede, tomados del `Cargo.toml` raíz de FilmCraft.
     11 de las 19 líneas normalizadas de ese manifiesto son idénticas a líneas de FilmCraft. Son datos de configuración, pero están copiados.
     Licencia de origen: MIT OR Apache-2.0. Se añadió un aviso de procedencia al inicio del archivo de destino.
   - `Cargo.lock`: ya no se copia de FilmCraft. Se sembró con el suyo hasta el 30-11-2026; ese día se descartó y el workspace `crates/` tiene un único `Cargo.lock` generado desde cero con `cargo generate-lockfile`. El bloque `[patch]` sigue copiado y vive ahora en `crates/Cargo.toml` (compilar sin forks falla: `craft-ui` exige la API de los forks de egui).
4. **Extendido.** El manifiesto se redujo a las dependencias que el visor necesita.

## AniCraft  (`storytold/anicraft`)

1. **Dependencia.** No [M].
2. **Observado [M lo leído, I la lección].**
   - `crates/render/src/raster.rs` y `lib.rs`: cobertura exacta por acumulación de áreas firmadas de las aristas, una suma por fila, reglas de relleno (no-cero / par-impar),
     tolerancia de aplanado, composición f32 premultiplicada, bandas de filas deterministas. Lección: la precisión de cobertura en bordes con antialias podría explicar diferencias residuales;
     medirlo contra renders de referencia quedó escrito como experimento.
   - `crates/render/src/stroke.rs` y los ADR (ancho variable, clipPath como máscara, tolerancias de aceptación de GPU): trazos como unión de polígonos no-cero compuestos una sola vez; los trazos finos se desvanecen en vez de desaparecer.
   - Fuentes del crate de UI (`timeline.rs`, `stage.rs`, `panels.rs`, `library.rs`): transporte + lista de capas + rejilla de fotogramas virtualizada; escenario con caché por teselas.
   - `README`, `NOTICE`, `ATTRIBUTION.md`, `docs/brand/`: términos de licencia y de marca.
3. **Copiado/adaptado: nada [M].** Una nota de planificación temprana proponía copiar `raster.rs` al renderizador CPU. **No se hizo**:
   `crates/pegcraft-render` rasteriza con `tiny_skia::Pixmap::fill_path` y no tiene código de acumulación de áreas firmadas.
   La comparación por líneas normalizadas y por nombres de función entre `raster.rs` y `lib.rs` y `pegcraft-render/src/main.rs` y `pegcraft-gpu/src/main.rs` no halló nombres de función comunes y
   solo 3 líneas comunes, todas llamadas genéricas del codificador PNG o del cronómetro (`set_color`, `set_depth`, `elapsed`); el `main.rs` del visor comparte 1 línea trivial (`let ctx = ui.ctx().clone();`) con las fuentes de escenario y línea de tiempo.
4. **Extendido.** –

## VectorCraft  (`storytold/vectorcraft`)

1. **Dependencia.** No [M]. (`pegcraft-gpu` usa `vello` 0.10 de crates.io, que es un proyecto de Linebender y no de la familia ArtCraft [M].)
2. **Observado [I].** Documentación y fuentes leídas por la API de GitHub: delegación en `vello_cpu` (tiras dispersas, modos calidad/velocidad), contornos de trazo de ancho variable con perfiles monótonos (Fritsch–Carlson),
   pruebas de imagen dorada con aserciones por muestras de píxel. Lección: comparar imágenes con estadísticas y tolerancias, no con hashes.
3. **Copiado/adaptado.** Nada. No se comparó texto de ningún archivo de VectorCraft [N], pero ningún crate de VectorCraft es dependencia y ningún archivo lleva cabecera de VectorCraft.
4. **Extendido.** –

## EffectCraft  (`storytold/effectcraft`)

1. **Dependencia.** No [M]. (Un plan temprano de depender de su crate de keyframes no se llevó a cabo.)
2. **Observado [I].** `fill_coverage` con `tiny_skia::Mask`, aplicación de track matte (alfa / luma, invertidos), crate de keyframes (interpolación temporal Bézier y trayectoria espacial), dock y panel kit.
   Su pila de raster (kurbo + tiny-skia) es la misma que usa `pegcraft-render`; la elección de esos crates es una decisión independiente sobre crates públicos [I].
3. **Copiado/adaptado: nada [M en `dock.rs` y `panel_kit.rs`**, comparados con las fuentes del visor sin líneas comunes no triviales**]**. El panel de capas no se pudo descargar para compararlo **[N]**.
4. **Extendido.** –

## MaterialCraft  (`storytold/materialcraft`)

1. **Dependencia.** No [M].
2. **Observado [M].** El editor de nodos de `crates/ui-egui/src/graph/`: cámara (desplazar/zoom), tarjetas de nodo, cables Bézier, puertos numerados, rejilla, navegación por grupos.
   La cabecera de `crates/pegcraft-viewer-craft/src/nodos.rs` dice que se imitó el *patrón* de cámara/tarjetas/cables y que el código es original.
3. **Copiado/adaptado: nada [M].** Se compararon ocho archivos originales (`wire_geometry`, `graph_camera`, `node_card`, `port_hit`, `grid`, `node_layout`, `canvas`, `node_style`) con `nodos.rs`:
   sin líneas normalizadas comunes ni nombres de función comunes.
4. **Extendido.** `nodos.rs` es un visor de solo lectura alimentado por una exportación JSON del grafo de la escena; no edita nada.

## SoundCraft  (`storytold/soundcraft`)

1. **Dependencia.** No [M].
2. **Observado [I].** Solo documentos de arquitectura (crates en capas, registro de comandos). Sus funciones de forma de onda y mezcla se juzgaron fuera de alcance.
3. **Copiado/adaptado.** Nada. 4. **Extendido.** –

## Archivos que adaptan código propio de pegcraft

No es material de ArtCraft; se listan porque sus cabeceras dicen «adaptación» (ambos archivos se retiraron el 30-11-2026): `crates/pegcraft-viewer-craft/src/render.rs` adaptaba `crates/pegcraft-render/src/main.rs` (mismo repositorio; no es copia byte a byte: 741 a 758 líneas de `diff`). El spike `pegcraft-viewer`, que tenía otro `render.rs`, se retiró el 30-11-2026 [M],
y `crates/pegcraft-gpu/src/legacy.rs` (modo heredado `escena.json`, antes `main.rs`; retirado con el visor el 30-11-2026) copiaba la lógica de lectura de escenas de `pegcraft-render`. El modo `scene_ir` de `pegcraft-gpu` (`src/ir.rs`, 30-11-2026) no copia nada: usa el modelo, la validación y el rasterizador CPU de `pegcraft-scene-ir` como dependencia de crate.

## No usado

- El nombre **ArtCraft**, su wordmark y logos, el ícono de la app AniCraft y todo lo de `docs/brand/`: son marcas y **no** están cubiertas por las licencias de código abierto; aquí no se usan ni se distribuyen.
- Fuentes y conjuntos de íconos de terceros (Lucide, Feather, Noto, `egui-phosphor`): no se incluye ninguno. Los íconos de la interfaz nueva son dibujos propios (`crates/pegcraft-ui-shell/iconos/svg/`, con `manifiesto.json` y `ATRIBUCION.md`); las fuentes de texto son las que trae `egui` con `default_fonts` (ver abajo).
- Documentos de muestra, corpus XFL, fixtures de prueba, imágenes doradas, presets, shaders y otros recursos de cualquier app ArtCraft.
- Cualquier código de Adobe, Toon Boom u otros productos comerciales (ver NOTICE).

## Bibliotecas de terceros (no ArtCraft)

Rust: `kurbo`, `tiny-skia`, `roxmltree`, `serde_json`, `png`, `pollster`, `rfd`, `vello`/`wgpu`, `egui`/`eframe`; Python: `numpy`, `Pillow`, `safetensors`, `scipy`, `fontTools`, entre otras.
Cada una conserva su propia licencia (ver los manifiestos y los archivos lock). Los textos de licencia no se reverificaron para este archivo **[N]**.

## Interfaz de estudio desacoplada (`pegcraft-ui-*`, Paso 6, 30-11-2026)

Crates propios: `pegcraft-ui-contract`, `pegcraft-ui-mock`, `pegcraft-ui-shell`, `pegcraft-ui-ir` y `pegcraft-ui-app`, todos `MIT OR Apache-2.0`. Dependencias nuevas, todas de crates.io con `Cargo.lock` generado desde cero y sin `[patch]`:

| crate | versión | licencia | uso |
|---|---|---|---|
| `egui`, `eframe` | 0.37 | `MIT OR Apache-2.0` | interfaz inmediata y ventana nativa (`glow`) |
| `egui_dock` | 0.22 | `MIT` | pestañas, divisores, ventanas flotantes y menú `+` |
| `roxmltree` | 0.21 | `MIT OR Apache-2.0` | solo lee el XML de los SVG propios de los iconos |
| `png` | 0.18 | `MIT OR Apache-2.0` | escribe las capturas `--screenshot` |
| `serde`, `serde_json` | 1 | `MIT OR Apache-2.0` | contrato y manifiesto de iconos |

La resolución completa del shell, la app y el backend de `scene_ir` (119 paquetes, medida con `cargo metadata`) solo contiene licencias MIT, Apache-2.0, BSD, Zlib, ISC, Unicode, Unlicense y 0BSD, más dos excepciones que conviene saber:
`self_cell` (`Apache-2.0 OR GPL-2.0-only`: se toma la opción Apache-2.0) y las **fuentes de texto** que `egui` incluye con `default_fonts` (`epaint_default_fonts`: `(MIT OR Apache-2.0) AND OFL-1.1 AND Ubuntu-font-1.0`), licencias libres de fuentes que no figuran en la lista de D5.
No se copió código de ningún crate de ArtCraft; el docking es `egui_dock`, no `craft-ui`.

## Lo consultado y las reglas del formato (Paso 7, 30-11-2026)

Lo que se consultó de la familia ArtCraft (arriba) es diseño de aplicaciones y de rasterizado, de código abierto y con licencia permisiva; según este archivo nada de ello se copió y ninguna regla del formato de Harmony sale de allí:
cada regla del lector y del horneador cita su fuente (observación de archivos propios o medición en Harmony con escenas sintéticas) en `sightread/docs/PROCEDENCIA.md` y en `docs/informes/paso-7-auditoria.md`.
La herramienta `tools/sincronizar_sightread.py` copia `sightread/` en una sola dirección desde su repositorio; `tools/mutar.py` solo aplica y restaura pruebas de mutación: ninguna de las dos trae código de terceros.
