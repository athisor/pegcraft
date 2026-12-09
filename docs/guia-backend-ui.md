# Guía para integradores: conectar un motor a la interfaz de estudio

La interfaz (`pegcraft-ui-shell`) no conoce ningún motor. Solo dibuja un `StudioSnapshot` y manda `UiCommand`. Para enchufar el tuyo
(un lector, un renderizador experimental, un puente MCP) implementas el trait `StudioBackend` del crate `pegcraft-ui-contract`.
El contrato es solo datos `serde` más el trait: no arrastra `egui`, ni rasterizadores, ni Python (se comprueba con `cargo tree` en `pegcraft-ui-shell/tests/estructura.rs`).

## El contrato en tres líneas

```rust
pub trait StudioBackend {
    fn snapshot(&self) -> &StudioSnapshot;                 // estado completo, de solo lectura
    fn dispatch(&mut self, cmd: UiCommand) -> CommandResult; // única forma de mutar
    fn poll_events(&mut self) -> Vec<BackendNotice> { vec![] } // avisos y, si quieres, el reloj de reproducción
}
```

Reglas que la interfaz da por hechas:

1. Tras cada `dispatch`, `snapshot()` ya refleja el cambio.
2. `CommandResult::Applied` (cambió algo), `Unchanged` (válido, sin efecto) o `Rejected(motivo)` (no cambió nada; el motivo se muestra en la barra de estado).
3. Los comandos con `commit` distinguen un **borrador** (`commit: false`, durante un arrastre) de la confirmación (`commit: true`). Un gesto entero debe ser un único paso de deshacer.
   El shell siempre cierra un borrador con su confirmación al soltar el puntero.
4. `TransformSelectionDraft` manda **incrementos** (`dx`, `dy`, `d_rot`, `d_sx`, `d_sy`), no valores absolutos; `MoveNodes` y `SetNodeProperty` mandan valores absolutos. Su campo `anchor` (opcional) es el punto del lienzo que no se mueve al escalar (la esquina opuesta a la asa); sin él se escala desde el pivote. `MovePivot { pos, commit }` mueve el pivote de la selección (centro de giro y de escala): es estado de edición, no entra en deshacer y se descarta al cambiar la selección.
5. Un comando que tu motor no puede cumplir se **rechaza con un motivo claro**; no se ignora en silencio. El shell lo tolera: no falla.

## Ejemplo mínimo (compilado y probado)

[`crates/pegcraft-ui-contract/examples/backend_minimo.rs`](../crates/pegcraft-ui-contract/examples/backend_minimo.rs) implementa un contador de cuadros en menos de 50 líneas
y se ejecuta con `cargo test -p pegcraft-ui-contract --examples`. Parte de `StudioSnapshot::empty(nombre, ancho, alto)`, una instantánea válida y vacía:

```rust
struct Contador { snap: StudioSnapshot }

impl StudioBackend for Contador {
    fn snapshot(&self) -> &StudioSnapshot { &self.snap }
    fn dispatch(&mut self, cmd: UiCommand) -> CommandResult {
        let m = &mut self.snap.scene_meta;
        match cmd {
            UiCommand::StepFrame(d) => { /* mover current_frame dentro del rango */ CommandResult::Applied }
            otro => CommandResult::Rejected(format!("{} no esta implementado", otro.variant_name())),
        }
    }
}
```

Para verla en pantalla: `Shell::new(Box::new(tu_backend))` y `pegcraft_ui_shell::cli::ejecutar(shell, &args)`, como hace `crates/pegcraft-ui-app/src/main.rs`.

## Qué llenar en el snapshot, por panel

| Panel | Campos del snapshot que lo alimentan |
|---|---|
| Cámara | `viewport.frame_image` (RGBA8 sin premultiplicar), `view_toggles`, `gizmos` |
| Vista de nodos / biblioteca / propiedades | `node_graph` (`nodes`, `edges`, `backdrops`, `node_library`), `node_properties`, `selection` |
| Línea de tiempo / carta de rodaje / curvas | `timeline.layers`, `xsheet`, `curves`, `scene_meta` |
| Sustituciones / vista de dibujo | `substitutions` (`None` si la selección no tiene dibujos intercambiables) |
| Color | `palettes` |
| Controlador maestro | `controllers` |
| Registro / consola | `messages`, y `RunConsoleScript` / `CustomAction` |
| Marco y menús | `workspaces` (`available`, `active`, `open_panels`), `undo_state` (también `undo_depth`, `redo_depth`, `memory_bytes`, `memory_limit`), `active_tool`, `tool_properties` |
| Sesión y guardado | `session` (`active`, `location`, `dirty`, `version`, `recovery`, `rejected`), `CustomAction("file.save")`, `RecoverSession` / `DiscardRecovery`. Un motor sin sesión deja el valor por omisión y el shell no pregunta nada al cerrar |

Lo que tu motor no tiene se deja vacío (`None`, listas vacías): el panel lo dice y no falla.

## Mapear un motor real

- **Backend de `scene_ir` (ya hecho).** `crates/pegcraft-ui-ir` abre un documento `scene_ir` (formato en [`docs/formato/scene-ir.md`](formato/scene-ir.md)), lo rasteriza con `pegcraft-scene-ir::render` y lo muestra:
  el árbol de la escena es el grafo de nodos, un `matte` es un nodo `Cutter` con cable punteado, y la visibilidad, la opacidad y el desenfoque se editan en vivo (cada cambio vuelve a rasterizar). Lo que el formato no expresa se rechaza con motivo.
  Uso: `cargo run -p pegcraft-ui-app -- --abrir ruta/scene_ir.json`.
  También abre un `.xstage` (`--abrir escena.xstage [--frame N]`): `SceneIrBackend::abrir_xstage` llama a `python -m pegcraft hornear` en una carpeta temporal propia (se quita al cerrar) y abre el `scene_ir` que sale; `SetFrame` vuelve a hornear. El Python se elige con `PEGCRAFT_PYTHON` y la carpeta del paquete con `PEGCRAFT_RAIZ`; si esa variable falta, la raíz se busca sola subiendo desde la carpeta del ejecutable y luego desde el directorio actual hasta la carpeta que contiene `pegcraft/` (`xstage::buscar_raiz_desde`), y si no aparece el error dice que fije `PEGCRAFT_RAIZ`.
  `pegcraft-estudio` abre el `.xstage` con una **sesión** (`abrir_xstage_en_sesion`): una carpeta junto a la de la escena con diario y versiones; las ediciones sobreviven al cambio de fotograma, Ctrl+S guarda una versión (`CustomAction("file.save")`, solo con sesión) y el `.xstage` no se toca. La interfaz marca los cambios sin guardar (título y barra de estado), pregunta Guardar / Descartar / Cancelar al cerrar con cambios y ofrece Recuperar / Descartar una sesión que dejó una caída. Formato, alcance de cada edición, deshacer diferencial con tope por memoria y salvaguarda de rutas protegidas (variable o `rutas_protegidas.txt` del usuario) en [`formato/sesion.md`](formato/sesion.md).
- **`pegcraft` / `sightread` como origen.** Un backend nuevo leería la escena horneada (o `scene_ir` ya resuelto), llenaría `node_graph` con la jerarquía y `timeline` con las columnas de exposición, y haría `dispatch` de
  `SetDrawingSubstitution` y `SetNodeProperty` sobre su propio modelo. Debe guardar la pila de deshacer él mismo (el shell solo muestra `undo_state`).
- **Lotte u otro motor.** Igual: un crate propio que depende de `pegcraft-ui-contract` y del motor. Nada del shell cambia.
- **Puente MCP o IPC.** `StudioSnapshot` y `UiCommand` son `Serialize`/`Deserialize` (hay ida y vuelta JSON en `crates/pegcraft-ui-contract/tests/roundtrip.rs`): un backend puede ser un cliente que reenvía comandos y recibe instantáneas.

## Reloj de reproducción

El trait no tiene "tick". Si tu motor reproduce, avanza el cuadro dentro de `poll_events()` (el shell lo llama en cada cuadro de pantalla y pide repintado mientras `playback_state != Stopped`).
`crates/pegcraft-ui-app/src/main.rs` muestra el adaptador para el backend sintético.

## Pruebas de tu backend

El banco de `crates/pegcraft-ui-shell/tests/comun/mod.rs` ejecuta el shell sin ventana (`egui::Context::run_ui`) e inyecta eventos de puntero y teclado;
`crates/pegcraft-ui-app/tests/integracion.rs` lo usa con un backend real. Con `--screenshot ruta.png` (más `--workspace`, `--select`, `--tool`, `--frame`, `--float`...) se captura cualquier estado a PNG; ver `--help`.
