# Paso 6: interfaz de estudio desacoplada, fases 1 a 5 y pasos 6.2 y 6.3

Rama `lector-ui` (desde `lector` en `cc188a1`). Sala B. Para revisores: qué se hizo, cómo, por qué y qué queda abierto.

## Qué hay

| crate | papel | depende de |
|---|---|---|
| `pegcraft-ui-contract` | datos `serde` y trait `StudioBackend` (fase 0, más `StudioSnapshot::empty` y un ejemplo) | solo `serde` |
| `pegcraft-ui-mock` | backend sintético (fase 0, sin cambios) | contrato |
| `pegcraft-ui-shell` | **nuevo**: marco, docking, 14 paneles, iconos, CLI de capturas | contrato, `egui`, `eframe`, `egui_dock`, `roxmltree`, `png`, `serde` |
| `pegcraft-ui-ir` | **nuevo**: backend real que abre un `scene_ir` (paso 6.3) | contrato, `pegcraft-scene-ir` |
| `pegcraft-ui-app` | **nuevo**: ejecutable `pegcraft-estudio` (elige el backend) | los anteriores |

Frontera estricta, comprobada en `pegcraft-ui-shell/tests/estructura.rs` con `cargo tree`: el contrato no trae `egui`, `eframe`, `winit`, `wgpu`, `vello`, `tiny-skia` ni `kurbo`; el shell, en sus dependencias directas, no trae `tiny-skia`, `kurbo`, `vello`, `scene-ir`, el mock ni el backend de `scene_ir`.
(Lo que `egui` arrastra por dentro, por ejemplo `kurbo` y `vello_cpu` de `epaint`, es del toolkit y no del motor.)
Por eso el shell es solo biblioteca y la elección del backend vive en `pegcraft-ui-app`.

## Fases

- **1. Marco, docking e iconos.** 10 menús con atajos y estado (Deshacer se habilita según `undo_state`), 5 barras conmutables desde `Ventanas`, 5 espacios con disposición propia (`dock.rs`), pestañas con icono, `+` (menú de paneles), `×` (emite `SetPanelOpen`), divisores con botones de colapso,
  borde de acento en el panel enfocado, desacople a ventanas flotantes (`Ventanas > Desacoplar panel activo`, arrastrar la pestaña, `--float`). El arreglo del usuario se conserva por espacio hasta `ResetWorkspace`.
  114 iconos SVG propios (24x24, trazo `currentColor`, ancho 2, remates redondos) en `crates/pegcraft-ui-shell/iconos/svg/`, con `manifiesto.json` y `ATRIBUCION.md` generado (`pegcraft-estudio --atribucion-iconos`); `generar_iconos.py` los produce.
  La hoja de contacto se genera con `--hoja-iconos` (no se versiona: el publicador no admite binarios).
- **2. Cámara, herramientas, línea de tiempo.** Cámara con zoom con rueda centrado en el puntero, mano, zoom, rotar vista, espejo, caja de selección con asas de escala y rotación, pivote y cadena IK, barra de estado (`%`, `sRGB`, herramienta, `Fr N`).
  Barra de 16 grupos con triángulo en la esquina y flyout por clic derecho, clic en la esquina o pulsación larga; el botón recuerda la variante. Propiedades de herramienta declarativas. Transporte, regla con cabezal arrastrable, árbol de capas con ojo y candado, canales con claves (cuadrado `Hold`, círculo `Linear`, rombo `Bezier`).
- **3. Vista de nodos, biblioteca, propiedades.** Lienzo con pan y zoom, tres niveles de detalle (bloque, nombre, completo), forma por tipo y color por señal, interruptor amarillo y triángulo de miniatura, cables curvos o angulados, sólidos o punteados, atenuación de los que no tocan la selección, backdrops, minimapa, migas de pan,
  búsqueda, inserción rápida con `Intro`, selección con banda (`Mayús`), conexión arrastrando de salida a entrada, `Supr` borra cable o nodos, arrastre desde la biblioteca. Propiedades por secciones con restablecer por parámetro.
- **4. Paneles secundarios.** Carta de rodaje, sustituciones, color (paletas o colores, selector HSV/RGBA), curvas con manijas, controlador maestro (sliders, almohadilla 2D, botones), vista de dibujo, vista cenital, registro con filtro, consola.
- **5. Guía.** `docs/guia-backend-ui.md` y `crates/pegcraft-ui-contract/examples/backend_minimo.rs` (menos de 50 líneas, ejecutado por `cargo test -p pegcraft-ui-contract --examples`).

## Paso 6.2

- `[patch.crates-io]` y `Cargo.lock` heredados fuera. El lock se generó desde cero (`cargo generate-lockfile`); una prueba verifica que no hay `[patch` en `crates/Cargo.toml`, ni `git+https` ni `storytold` en el lock.
- `craft-ui` no compila contra `egui` de crates.io (ya medido el 30-11), así que el docking es `egui_dock` 0.22 (MIT). La API de pestañas, divisores, ventanas flotantes y menú `+` alcanzó.
- **Copias de `render.rs`: el visor nuevo no tiene ninguna.** Muestra imágenes del contrato; `pegcraft-ui-ir` usa `pegcraft_scene_ir::render`. La copia adaptada vive solo en `pegcraft-viewer-craft`.
- **`abrir.rs` y Python: el visor nuevo no tiene ninguno.** `SceneIrBackend::abrir` lee un archivo por su ruta; una prueba lo abre con el directorio actual cambiado.
- `pegcraft-viewer-craft` **no se borró**: quedó en `exclude` de `crates/Cargo.toml` (no compila sin el `[patch]`) con su manifiesto intacto. Ver «Retiro propuesto».

## Paso 6.3

`pegcraft-estudio --abrir crates/pegcraft-ui-ir/ejemplos/escena_basica.json`. El grafo es el árbol del documento; un `matte` es un nodo `Cutter` con cable punteado a un `Composite`; la visibilidad (nodo o capa), la opacidad y el desenfoque se editan en vivo con deshacer (borradores y confirmación).
La imagen del visor es idéntica pixel a pixel a `render_json` (prueba con una escena opaca y otra translúcida, que detectó una mutación). Lo que el formato no expresa se rechaza con motivo: animación, sustituciones, crear o borrar nodos, transformar.

## Decisiones

1. **`egui_dock` en vez de `craft-ui`** (D5, sin forks).
2. **Iconos trazados como vectores por egui** con un subconjunto propio de SVG; sin `resvg` (MPL-2.0) ni rasterización. Iconos propios, sin Lucide.
3. **Gestos: `Cx::borrador`.** Un arrastre manda borradores (`commit: false`) y guarda su versión final; al soltar el puntero el shell envía la confirmación. Un gesto es un solo paso de deshacer.
4. **Fase 0 revisada.** Los 4 comandos añadidos se usan y hacen falta: `SetViewTransform` (mano, zoom, rotar, rueda), `SetPanelOpen` (menú `Ventanas`, `+` y `×`), `SelectLayer` (línea de tiempo, lista de curvas), `SelectCells` (carta de rodaje). Los tres estados de `CommandResult` se aprovechan: `Rejected` aparece en la barra de estado.
   «Favoritos» quedó local en el shell, sin tocar el contrato. `BTreeMap` no dio problemas.
5. **Atajos de herramienta** con una letra (y `Mayús`); sin repetidos (prueba). Con el puntero sobre la vista de nodos mandan `A`, `D`, `T` e `Intro`.
6. **Pruebas sin ventana**: `egui::Context::run_ui` con eventos inyectados, y un registro de rectángulos (`estado::registrar`) para apuntar los gestos. No hace falta GPU. Las capturas sí abren una ventana breve.

## Huecos del contrato (para decidir)

- No hay comando para mover ni redimensionar backdrops (se dibujan, no se arrastran).
- No hay «elegir canal» en curvas (se elige la capa dueña) ni mover una clave (solo manijas).
- No hay edición de pivote (el pivote se dibuja; arrastrarlo equivale a mover).
- No hay valor por omisión por propiedad: «restablecer» vuelve al primer valor visto. Convendría un campo `default` en `PropertyControl`.
- No hay selección desde el lienzo (falta información de impacto por pieza; §6 del plan).
- La vista cenital no recibe Z: usa el orden de capas. El contrato no tiene cambio de paleta activa ni edición de paradas de degradado. `expanded` de las capas no tiene comando (override local).

## Licencias de lo nuevo

Todo de crates.io. `egui`, `eframe` 0.37: MIT OR Apache-2.0; `egui_dock` 0.22: MIT; `roxmltree` 0.21, `png` 0.18, `serde`, `serde_json`: MIT OR Apache-2.0. Resolución completa del shell, la app y el backend (119 paquetes, `cargo metadata`):
solo MIT, Apache-2.0, BSD, Zlib, ISC, Unicode, Unlicense y 0BSD, **más dos excepciones**: `self_cell` (`Apache-2.0 OR GPL-2.0-only`, se toma Apache-2.0) y las fuentes de texto de `egui` con `default_fonts`
(`(MIT OR Apache-2.0) AND OFL-1.1 AND Ubuntu-font-1.0`: licencias libres, pero fuera de la lista de D5). **Decide el orquestador** si se aceptan o si se sustituyen las fuentes. Detalle en `ATTRIBUTION.md`.

## Retiro propuesto de `pegcraft-viewer-craft` (no ejecutado)

Lo reemplaza `pegcraft-estudio` salvo el horneado de `.xstage` desde Python (`abrir.rs`), que el plan separa. Antes de borrarlo: `tools/empaquetar/empaquetar.py` (líneas 135-153) arma el paquete con su ejecutable (zona de otro agente), y `scripts/grafo_visor.py`, `docs/hoja-de-ruta-cleanroom.md`, `docs/plan-workspace-rust.md` y `ATTRIBUTION.md` lo nombran.

## Gate

- `cargo test --workspace`: rc=0; 235 pruebas pasadas, 0 fallidas (`gate_cargo.txt`). Shell: 26 gestos, 19 estructura, 11 espacios. Backend de `scene_ir`: 13. App: 2. Contrato: 5 más el ejemplo.
- Pruebas de Python (`unittest discover`): `Ran 320 tests ... OK`.
- `publicar.py --en-seco`: `escaner limpio: 621 archivos permitidos` (0 hallazgos; antes detectó el PNG de la hoja de contacto, que se retiró del repositorio).
- Higiene: sin rutas absolutas ni nombres internos en el código del repositorio (lo cubre el escáner).
- Mutaciones (`mutaciones/mutaciones.txt` y `mutaciones_2.txt`): 15 cambios a propósito, uno por criterio; 13 cayeron en rojo de entrada. Dos sobrevivieron (agrupación de los espacios, píxeles translúcidos del backend); se escribieron pruebas nuevas y se repitieron: en rojo.
  Ejemplo: contrato con `egui` añadido: `test el_contrato_no_depende_de_ninguna_biblioteca_grafica_ni_de_motor ... FAILED`.

## Capturas

Capturas (PNG, fuera del repositorio): `f1_ws_<espacio>.png` (los 5), `f1_hoja_iconos.png`, `f1_flotante.png`, `f1_flyout.png`, `f2_herramienta_pincel.png`, `f2_herramienta_transformar.png`, `f3_nodos_raiz.png`, `f3_nodos_dentro_Bot_Rig.png`, `f3_nodos_lod_zoom_bajo.png`, `f4_handdrawn_pieza.png`, `f4_animating_curvas.png`.
Revisadas a ojo: Default, Compositing, Hand-Drawn, flyout, flotantes, hoja de iconos y vista de nodos; las demás se generaron sin avisos pero no se miraron una a una.

## Pendiente

- Arrastrar una pestaña con el ratón fuera del grupo y devolverla (reacople) no se probó: solo el desacople por programa y por menú.
- No se capturan menús desplegados (`--screenshot` no abre popups). La inserción rápida, el panel de consola y la almohadilla 2D no tienen prueba de gesto.
- Las capturas de `Animating` y `Scripting` no se revisaron visualmente.
- El disco de trabajo se llenó durante el trabajo: se borraron (con `limpieza.py`, registrado) la caché incremental y los ejecutables de prueba obsoletos del `target` de este worktree.
- `cargo vendor` sigue sin hacerse (ya no hay dependencias git, pero sí crates.io).
