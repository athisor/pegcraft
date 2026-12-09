# Paso 6, Fase 0: contrato de interfaz y backend sintetico

Alcance: solo la Fase 0 de [`plan-interfaz-desacoplada.md`](../plan-interfaz-desacoplada.md): los crates `pegcraft-ui-contract` y `pegcraft-ui-mock` dentro del workspace `crates/`. No se creo `pegcraft-ui-shell` (Fase 1) ni se toco ningun crate existente salvo la lista de miembros de `crates/Cargo.toml`.

## Que se definio

### `pegcraft-ui-contract`

- Unica dependencia: `serde` (con la caracteristica `rc`, para `Arc<[u8]>` en las imagenes). `serde_json` solo como dependencia de desarrollo (pruebas de ida y vuelta).
- `StudioSnapshot` con todas las secciones del §3.1 del plan: metadatos de escena, viewport (imagen RGBA, interruptores de vista, gizmos), grafo (tarjetas, cables, backdrops, biblioteca de nodos), linea de tiempo, carta de rodaje, sustituciones, paletas, seleccion, herramienta activa, propiedades de herramienta, propiedades de nodo, curvas, controladores, mensajes, espacios de trabajo y estado de deshacer.
- `UiCommand` exhaustivo (46 variantes), con `variant_name()` por `match` sin comodin y la constante `VARIANT_NAMES`: una variante nueva que no se registre no compila, y una prueba comprueba que las muestras de ida y vuelta cubren todas.
- `CommandResult` (`Applied`, `Unchanged`, `Rejected(razon)`), `BackendNotice`, `PropertyValue`, `NodeKind` (los 20 tipos del plan), `SignalFamily`, y el trait `StudioBackend` tal como lo pide el plan.
- Modulo `panels`: identificadores de los 16 paneles del catalogo y los 5 espacios de trabajo, para que `SetPanelOpen` y `WorkspaceState::open_panels` hablen el mismo idioma.
- Sin `egui`, sin I/O, sin `sightread`, `tiny-skia`, `vello` ni `kurbo` (ver "Verificacion").

### `pegcraft-ui-mock`

`MockBackend` implementa el trait sobre una escena geometrica en memoria, determinista, sin archivos, sin reloj y sin azar:

- Personaje articulado de 9 piezas (cuerpo, cabeza, ojos, dos brazos, dos manos, fondo y suelo). La mano derecha tiene tres dibujos intercambiables con miniaturas procedurales de 32x32.
- Grafo de 34 nodos en dos ambitos (`Top`: 10 nodos; `Top/Bot_Rig`: 24), con los 20 tipos visuales, cables solidos y punteados y dos backdrops de colores distintos.
- Linea de tiempo de 24 fotogramas: 4 canales animados con claves `Hold`, `Linear` y `Bezier` (la interpolacion Bezier usa las manijas de cada clave), exposiciones y carta de rodaje.
- Paleta de 6 muestras (4 solidas, 1 degradado, 1 textura).
- Rasterizador de software de 320x180 que reconstruye el buffer del viewport despues de cada comando. Una pieza se dibuja solo si su capa es visible y su nodo `Read` existe y esta activo (con todos sus grupos); el nodo `Glow` activo agrega un halo a los ojos.
- Pila Undo/Redo por instantaneas del modelo, con borradores: los comandos con `commit: false` no entran en la pila y el `commit: true` final registra un unico paso para todo el gesto.
- Consola minima (`help`, `echo`, `goto`, `workspace`) y acciones personalizadas (`ext.ping`, `ext.reset`) para ejercitar la ranura extensible.

## Decisiones del contrato y por que

1. **Cuatro variantes anadidas a `UiCommand`** sobre el esquema del plan: `SetViewTransform` (las herramientas mano, zoom y rotar necesitan fijar zoom, desplazamiento y giro, que el plan solo permite reiniciar), `SetPanelOpen` (el menu Ventanas y el boton `+`/`x` de las pestanas), `SelectLayer` y `SelectCells` (el plan define `selected_layer` y `selected_cells` pero ningun comando que los fije). Son aditivas: un backend que no las use devuelve `Rejected`.
2. **`BTreeMap` en lugar de `HashMap`** para `last_variant_per_group`: serializacion determinista, comparable en pruebas y apta para IPC.
3. **Claves dentro del canal.** El plan lista `keyframes` por canal; el contrato las pone dentro de `ChannelTrack::keys` (con su `KeyInterp`) en vez de duplicarlas. Los valores y las manijas van aparte, en `CurveData`, porque la linea de tiempo solo necesita el fotograma y el tipo de interpolacion.
4. **`SignalFamily::Mixed`** para los puertos de grupo y los puertos multiples (aceptan cualquier senal), y `PortSpec::multi` para saber si un puerto admite varios cables. Una entrada de mascara acepta una salida de imagen.
5. **`CommandResult` de tres estados.** `Unchanged` distingue "valido pero sin efecto" de "rechazado": la interfaz puede ignorar el primero y mostrar el segundo. Cada rechazo deja una linea de aviso en el registro y llega una vez por `poll_events`.
6. **Seleccion, tiempo, herramienta y vista no son deshacibles**; lo son los cambios de escena (nodos, cables, capas, colores, claves, sustituciones, propiedades). Una miniatura abierta tampoco: es estado de vista.
7. **Seleccionar un nodo ligado a una pieza selecciona tambien su capa**, de modo que las sustituciones y las propiedades siguen al nodo (criterio de la Fase 4 del plan, ya cubierto aqui).
8. **Favoritos** de la biblioteca de nodos no esta en el contrato (no hay marca de favorito en `NodeTemplate`): lo gestiona la interfaz con su propio estado. El mock expone las 10 categoriales restantes.
9. **Marcas de tiempo del registro** son un contador del backend, no hora de reloj, para que el mock sea reproducible.
10. **Nombres y textos originales.** Nombres de nodos y herramientas en terminologia estandar del dominio; ningun icono, texto ni nombre de software comercial; sin rutas.

## Verificacion (salidas crudas en la entrega del agente)

- `cargo test --workspace` en verde: `pegcraft-ui-contract` 5 pruebas, `pegcraft-ui-mock` 41 pruebas, mas las preexistentes (`pegcraft-scene-ir` 20+37+13+9).
- `cargo clippy -p pegcraft-ui-contract -p pegcraft-ui-mock --all-targets` sin avisos.
- `cargo tree -p pegcraft-ui-contract` y `-p pegcraft-ui-mock`: solo `serde` (y `serde_json` en desarrollo); ninguna coincidencia con egui, eframe, winit, vello, tiny-skia, kurbo, sightread, wgpu ni pyo3.
- `crates/Cargo.lock` solo gana los dos paquetes nuevos.
- Mutacion: sustituir en `Undo` la restauracion del modelo por un no-op deja 13 pruebas en rojo (`pila_undo_redo_con_etiquetas`, `transformar_la_seleccion_es_un_unico_paso_de_deshacer`, `editar_un_color_cambia_el_buffer_y_se_deshace`, `agrupar_la_seleccion_reconecta_la_frontera_y_se_deshace`, entre otras); restaurado, vuelven las 41 en verde.
- Suites de Python sin cambios: lector (316), `pegcraft` (450, 269 omitidas por falta de datos locales en un worktree) y `publicar` (14).

## Que queda para la Fase 1

- Crear `pegcraft-ui-shell`: barra de menus, 5 espacios de trabajo, menu `Ventanas`, pestanas con `+`/`x`/menu de vista, ventanas flotantes y `craft-ui` para el acople.
- Catalogo de iconos SVG 24x24 con `manifiesto.json`, `ATRIBUCION.md` generado y hoja de contacto. El mock ya publica identificadores de herramienta, de nodo y de panel que los iconos pueden usar como clave.
- Modo `--screenshot <ruta.png> --workspace <nombre> --select <nodo>` sobre `MockBackend` (el binario de la Fase 1 es el unico lugar donde deberia vivir `eframe`).
- Decidir si el shell dibuja el papel cebolla, la cuadricula y la mesa de luz sobre `frame_image` (el mock solo publica los interruptores; el buffer es la escena pura).
- Pendientes de comportamiento contextual del plan (§6) siguen abiertos: el contrato los admite de forma extensible, y el mock no los resuelve (sustituciones en jerarquias profundas con filtros de arte, gizmos de deformadores, pickers graficos, reacoplado de ventanas).
- Reproducibilidad offline: las dependencias de Fase 0 son solo `serde`/`serde_json` de crates.io; el `cargo vendor` pendiente del plan aplica cuando entren `egui`/`craft-ui` por git.
