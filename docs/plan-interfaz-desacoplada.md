> **Nota (30-11-2026):** documento de plan, historico. El visor heredado `pegcraft-viewer-craft` y el modo `escena.json` que cita se retiraron (decision D10); ver [`informes/paso-6-retiro-visor-y-modo-heredado.md`](informes/paso-6-retiro-visor-y-modo-heredado.md).

# Plan de implementación: Interfaz visual de estudio cutout desacoplada (sin backend)

Documento autocontenido para otro agente o desarrollador. Describe cómo construir un **shell visual completo de estudio cutout** equivalente en ergonomía y componentes a una herramienta profesional de animación por nodos, pero **100 % abstraído del motor**: sin lector de archivos `.xstage`/`.tvg`, sin Python, sin rasterizador acoplado y sin formatos propietarios.

El objetivo es que cualquier desarrollador pueda abrir la aplicación, recorrer los espacios de trabajo y paneles sobre datos sintéticos en memoria, y enchufar su propio motor (un lector/renderer experimental, una arquitectura de estudio propia o un puente MCP) implementando un único contrato en Rust.

---

## 1. Objetivo y alcance

- **Qué se construye:** un workspace Rust modular que replica los componentes visuales, la navegación espacial, el sistema de acoplado de paneles y los flujos de interacción clave (vista de cámara, barra de herramientas con variantes, propiedades contextuales, vista de nodos jerárquica, línea de tiempo, carta de rodaje, sustituciones de dibujo, paletas, editor de curvas, controladores y consola).
- **Qué NO incluye:**
  - No parsea `.xstage`, `.tvg`, `.plt` ni ejecuta scripts externos.
  - No incluye motor de renderizado de producción (`tiny-skia`, `vello`, etc.) dentro del crate de UI; el visor recibe buffers de imagen o primitivas vectoriales simples definidas en el contrato.
  - No escribe archivos de escena ni interactúa con rutas reales de producción.

---

## 2. Reglas de sala limpia y licencias (obligatorio)

1. **Prohibición de material propietario:** no copiar iconos, hojas de estilo, textos literales de diálogos, archivos `.ui` de Qt, ni definiciones XML de menús o atajos de software comercial. Toda nomenclatura, diseño visual y texto de interfaz debe redactarse de forma original o bajo terminología estándar del dominio de animación 2D.
2. **Solo datos sintéticos:** cero nombres de series, estudios, episodios, personajes reales o rutas absolutas locales de disco en código, comentarios, fixtures, capturas o documentación.
3. **Stack de UI alineado con `crates/pegcraft-viewer-craft`:**
   - Rust (edición 2024 o 2021 compatible con el workspace) + `egui` / `eframe` 0.37 (sobre el fork fijado por `rev` en `Cargo.toml` de `pegcraft-viewer-craft`).
   - `craft-ui` (`MIT OR Apache-2.0`, fijado por `rev`) para `docking`, temas (`Theme::Dark`) y `SvgIconSet`.
   - **Aislamiento del bucle:** mantener todos los paneles y widgets en `egui` puro (`ui: &mut egui::Ui` / `ctx: &egui::Context`), dejando `eframe` encapsulado únicamente en el punto de entrada binario para facilitar un eventual cambio de host de ventana o soporte de tableta.
   - **Reproducibilidad offline:** preparar o documentar `cargo vendor` si se agregan dependencias git por `rev` fijo.
4. **Sistema de iconografía:**
   - Fuente única de verdad: carpeta de **SVG 24×24 con `stroke="currentColor"`**, trazo `2`, remates redondos (`stroke-linecap="round"`, `stroke-linejoin="round"`), opcionalmente con segundo tono vía `fill-opacity="0.4"`.
   - Mezcla permitida y compatible en cuadrícula:
     - **Lucide** (licencia `ISC`, partes `MIT`) para acciones generales, transporte, archivo y herramientas básicas.
     - **Iconos de animación de `anicraft-*` / `photocraft`** (licencia `MIT OR Apache-2.0`) para fotogramas clave, huesos, máscaras y paneles.
     - **Iconos vectoriales propios** (licencia `MIT OR Apache-2.0`) para nodos de grafo específicos (*Peg*, *Read*, *Composite*, *Cutter*, *Group*, *Auto-Patch*, etc.), dibujados con las mismas métricas 24×24.
   - **Gobernanza:** acompañar la carpeta de iconos con un `manifiesto.json` (nombre, categoría, origen, autor, licencia), un archivo `ATRIBUCION.md` generado automáticamente y una **hoja de contacto** visual (HTML/PNG) para auditar coherencia de trazo en cada cambio.

---

## 3. Arquitectura desacoplada (3 crates con frontera estricta)

Organizar el proyecto en tres crates dentro del workspace Rust (por ejemplo bajo `crates/`):

```text
  pegcraft-ui-shell   (render egui + craft-ui; traduce gestos a UiCommand)
          │
          ▼  depende únicamente de
  pegcraft-ui-contract (tipos de datos serde + trait StudioBackend; cero egui, cero I/O)
          ▲
          │  implementado por
  pegcraft-ui-mock     (escena sintética rica en memoria + pila Undo/Redo; cero motores externos)
```

**Regla dura de dependencias:** `pegcraft-ui-shell` y `pegcraft-ui-contract` **no pueden** depender de `sightread`, Python, `tiny-skia`, `vello`, `kurbo` (salvo si se requiere geometría pura mínima en el mock), ni de lectores/escritores de archivos de escena.

### 3.1 `pegcraft-ui-contract`

Contiene exclusivamente estructuras `Serialize` / `Deserialize` (para permitir también puentes IPC/JSON o pruebas de round-trip) y el trait del backend:

```rust
pub trait StudioBackend {
    fn snapshot(&self) -> &StudioSnapshot;
    fn dispatch(&mut self, cmd: UiCommand) -> CommandResult;
    fn poll_events(&mut self) -> Vec<BackendNotice> { Vec::new() }
}
```

#### Contenido de `StudioSnapshot`

- `scene_meta`: nombre de escena, resolución `(w, h)`, `fps`, rango `(start_frame, stop_frame)`, `current_frame`, `playback_state` (`Stopped | Playing | Looping`).
- `viewport`:
  - `frame_image`: descriptor de textura/imagen RGBA ya evaluada (`width`, `height`, `pixels: Arc<[u8]>` o `ViewportLayerList` de primitivas sintéticas opcionales para overlay de selección/pivotes).
  - `view_toggles`: `onion_skin`, `grid`, `light_table`, `lock_guides`, `color_space_label` (`"sRGB"`), `zoom`, `pan`, `rotation_deg`, `mirrored`.
  - `gizmos`: selección actual (caja orientable, pivote `(px, py)` y cadena IK opcional de huesos/articulaciones para dibujar sobre el lienzo).
- `node_graph`:
  - `current_scope`: ruta jerárquica (`Vec<String>`, ej. `["Top", "Hero_Rig"]`).
  - `nodes`: `Vec<NodeCard>` con `id`, `name`, `kind` (`NodeKind`), `signal` (`SignalFamily`), `pos: [f32; 2]`, `enabled: bool`, `thumbnail_open: bool`, `inputs: Vec<PortSpec>`, `outputs: Vec<PortSpec>`, `group_child_count: Option<usize>`, `badge_text: Option<String>`.
  - `edges`: `Vec<EdgeLink>` con `src_node`, `src_port`, `dst_node`, `dst_port`, `signal` (`SignalFamily`), `style` (`Solid | Dashed`), `active: bool`.
  - `backdrops`: `Vec<BackdropBox>` con `id`, `title`, `color_rgba: [u8; 4]`, `rect: [f32; 4]`.
  - `node_library`: categorías y catálogo de `NodeTemplate` arrastrables al grafo.
- `timeline`:
  - `layers`: árbol jerárquico de pistas (`id`, `name`, `kind`, `depth`, `expanded`, `visible`, `locked`, `color_tag`, `channels: Vec<ChannelTrack>`, `exposures: Vec<ExposureSpan>`).
  - `keyframes`: por canal, lista de `(frame, interp: KeyInterp)` donde `KeyInterp` es `Hold | Linear | Bezier`.
- `xsheet`: columnas por elemento (`id`, `name`, `cells: Vec<(u32, String)>`, `active_frame`).
- `substitutions`: contexto de la pieza/capa seleccionada (`element_name`, `active_drawing`, `variants: Vec<DrawingThumb>`).
- `palettes`: lista de paletas (`id`, `name`) y muestras (`ColorSwatch { id, name, kind: Solid | Gradient | Texture, rgba: [u8; 4], stops }`), más el color seleccionado.
- `selection`: `selected_nodes: Vec<String>`, `selected_layer: Option<String>`, `selected_cells: Vec<(String, u32)>`.
- `active_tool`: `ToolId` + `last_variant_per_group: HashMap<ToolGroupId, ToolId>`.
- `tool_properties`: `ToolPropertySchema` dinámico (lista de controles declarativos: toggles con icono, presets, sliders, campos numéricos arrastrables, combos).
- `node_properties`: esquema contextual del nodo/capa seleccionada (secciones colapsables con parámetros editables tipados: posición, pivote, rotación, escala, sesgo, opacidad, parámetros de deformador/restricción/filtro).
- `curves`: canales disponibles y `CurveData` activo (puntos, valores, tangentes `Smooth | Broken | Flat`, handles `(lx, ly, rx, ry)`).
- `controllers`: lista de controles maestros declarativos (`Slider`, `Point2D`, `Toggle`, `ActionButton`) con ruta y valor actual.
- `messages`: bitácora estructurada (`timestamp`, `level`, `text`) y estado del slot extensible (`extension_status`, p. ej. `"Plugin bridge: idle"`).
- `workspaces`: lista de espacios de trabajo disponibles, el activo y estado de paneles abiertos.
- `undo_state`: `can_undo`, `can_redo`, `undo_label`, `redo_label`.

#### Contenido de `UiCommand`

Enum exhaustivo de intenciones del usuario (ninguna mutación ocurre en la UI sin emitir un comando):

- **Tiempo y transporte:** `SetFrame(u32)`, `PlayToggle`, `StepFrame(i32)`, `JumpStart`, `JumpEnd`, `ToggleLoop`, `SetFps(f32)`, `SetRange(u32, u32)`.
- **Herramientas y viewport:** `SelectTool(ToolId)`, `SetToolProperty { key: String, value: PropertyValue }`, `SetViewportToggle { key: String, value: bool }`, `ResetViewportView`, `TransformSelectionDraft { dx: f32, dy: f32, d_rot: f32, d_sx: f32, d_sy: f32, commit: bool }`.
- **Grafo de nodos:** `SelectNodes(Vec<String>)`, `MoveNodes { moves: Vec<(String, [f32; 2])>, commit: bool }`, `ToggleNodeEnabled(Vec<String>)`, `ToggleNodeThumbnail(Vec<String>)`, `EnterGroup(String)`, `ExitGroup`, `JumpToScope(usize)`, `CreateNode { template_id: String, pos: [f32; 2] }`, `DeleteSelectedNodes`, `ConnectPorts { src_node: String, src_port: usize, dst_node: String, dst_port: usize }`, `DisconnectEdge(usize)`, `WrapSelectionInGroup`, `CreateBackdropForSelection`.
- **Propiedades, sustituciones y animación:** `SetNodeProperty { node_id: String, key: String, value: PropertyValue, commit: bool }`, `SetLayerVisibility { layer_id: String, visible: bool }`, `SetLayerLocked { layer_id: String, locked: bool }`, `SetDrawingSubstitution { element_id: String, frame: u32, drawing_name: String }`, `InsertKeyframe { channel_id: String, frame: u32 }`, `DeleteKeyframe { channel_id: String, frame: u32 }`, `UpdateCurveHandle { channel_id: String, key_index: usize, handle: CurveHandles, commit: bool }`.
- **Paletas y controladores:** `SelectSwatch { palette_id: String, swatch_id: String }`, `UpdateSwatchRgba { palette_id: String, swatch_id: String, rgba: [u8; 4], commit: bool }`, `TriggerController { id: String, value: PropertyValue }`.
- **Edición general y ventanas:** `Undo`, `Redo`, `SwitchWorkspace(String)`, `ResetWorkspace`, `RunConsoleScript(String)`, `CustomAction(String)`.

### 3.2 `pegcraft-ui-mock`

Implementa `MockBackend` con una escena geométrica sintética rica y determinista (100 % en memoria, cero archivos externos):

- **Personaje sintético articulado** (*Geometric_Bot*): cuerpo, cabeza, brazo izquierdo/derecho, mano intercambiable (`Hand_Open`, `Hand_Point`, `Hand_Fist`), ojos y fondo geométrico.
- **Grafo de ~30 nodos en 2 niveles** (`Top` y grupo `Top/Bot_Rig`) cubriendo todos los tipos visuales: `Peg`, `Group`, `MultiPortIn`, `MultiPortOut`, `Read`, `LineArt`, `ColorArt`, `Composite`, `Cutter`, `AutoPatch`, `CurveDeformer`, `OffsetDeformer`, `PointConstraint`, `StaticConstraint`, `TransformationSwitch`, `Blur`, `Glow`, `MasterController`, `Display`, `Write`, y 2 `BackdropBox` de colores distintos.
- **Línea de tiempo de 24 fotogramas** con claves `Hold`, `Linear` y `Bezier`, exposiciones en `Xsheet` y 3 sustituciones de dibujo con miniaturas generadas proceduralmente.
- **Paleta sintética** de 6 colores (4 sólidos, 1 degradado lineal, 1 textura de ejemplo) con recálculo inmediato del buffer RGBA procedural del Viewport cuando el usuario cambia un color, apaga una capa, mueve/rota/escala una pieza, cambia una sustitución o desactiva un nodo.
- **Pila real de `Undo`/`Redo`** sobre instantáneas o comandos inversos en memoria para validar la experiencia de edición de punta a punta.

### 3.3 `pegcraft-ui-shell`

Contiene exclusivamente:

- Traducción de `StudioSnapshot` → widgets de `egui` / `craft-ui`.
- Emisión de `UiCommand` ante cada acción de ratón, teclado o menú.
- Modo CLI headless `--screenshot <ruta.png>` + `--workspace <nombre>` + `--select <nodo>` para capturar y verificar visualmente cada estado sin intervención manual.

---

## 4. Catálogo completo de componentes visuales a construir

### 4.1 Marco general, menús, docking y espacios de trabajo

1. **Barra de menús superior (10 menús):**
   - `Archivo`, `Editar`, `Vista`, `Reproducir`, `Insertar`, `Escena`, `Dibujo`, `Animación`, `Ventanas`, `Ayuda`.
   - Cada entrada declara etiqueta, atajo visible alineado a la derecha, estado habilitado/deshabilitado y `UiCommand` asociado (o `CustomAction(id)` si es extensible).
2. **Barras de herramientas superiores conmutables:**
   - Archivo (Nuevo/Abrir/Guardar), Edición (Deshacer/Rehacer/Cortar/Copiar/Pegar), Transporte (Inicio/Previo/Play/Pausa/Siguiente/Fin/Bucle/FPS), Selector de **Espacio de trabajo**, y Calidad/Vista.
   - Visibilidad configurable desde `Ventanas > Barras de herramientas`.
3. **Sistema de paneles acoplables (`craft-ui::docking`):**
   - Grupos con pestañas; cada grupo muestra:
     - Menú contextual de vista (`☰`) a la izquierda con opciones propias del panel activo (ej. en *Colour*: «Paletas» / «Colores»; en *Xsheet*: «Columnas» / «Exposición»).
     - Botón `+` a la derecha de las pestañas para añadir cualquier panel del catálogo al grupo actual, y `×` para cerrar la pestaña.
   - Divisores redimensionables entre grupos con botones rápidos de colapso/expansión (`^ v` / `< >`).
   - **Borde de foco activo** sutil (p. ej. acento rojo o turquesa configurable por tema) en el panel que recibe atajos de teclado.
   - **Desacople a ventanas flotantes:** arrastrar una pestaña fuera de su grupo la convierte en ventana flotante (compatible con segundo monitor, p. ej. llevar *Camera / Display* a una pantalla secundaria y dejar *Node View* + controles en la principal).
4. **5 Espacios de trabajo predefinidos y restaurables:**
   - **Default:** Viewport grande al centro, columna derecha superior (Controlador / Sustituciones / Curvas) e inferior (Paletas / Registro), Timeline + Node Library abajo.
   - **Animating:** Timeline dominante arriba, Viewport debajo, columna derecha con Tool Properties, Paletas y Node View.
   - **Compositing:** Viewport y Node View lado a lado en ancho equilibrado, Layer/Node Properties a la derecha.
   - **Hand-Drawn:** Viewport amplio con Xsheet y Tool Properties a la derecha.
   - **Scripting:** Editor/Consola de comandos dominante, Viewport compacto y Message Log.

### 4.2 Los 14 paneles y sus interacciones

1. **Camera / Viewport:**
   - Barra superior de vista (papel cebolla, cuadrícula, mesa de luz, bloqueo de guías, vista espejo, reset de cámara).
   - Lienzo interactivo con pan/zoom/rotación de vista y gizmos superpuestos según la herramienta activa (caja de transformación con manijas, pivote excéntrico arrastrable, cadena IK sobre el personaje sintético).
   - Barra de estado inferior: porcentaje de zoom, etiqueta de espacio de color (`sRGB`), nombre de la herramienta activa y fotograma actual (`Fr N`).
2. **Barra lateral de herramientas con flyouts (16 grupos):**
   - Botones de icono 24×24 con un **triángulo pequeño en la esquina inferior derecha** cuando el grupo tiene variantes.
   - Despliegue del flyout mediante **pulsación larga**, **clic derecho** o **clic en la esquina/flecha** (mejora de descubribilidad).
   - Cada fila del flyout muestra icono + nombre completo + atajo de teclado; al elegir una variante, el botón principal recuerda y muestra ese icono.
   - Grupos: (1) Seleccionar / Lazo / Cuchilla / Reposicionar todo; (2) Editor de contornos / Línea central / Lápiz / Suavizado / Perspectiva / Envolvente / Gradiente; (3) Pincel / Pincel de patrón; (4) Lápiz; (5) Sello; (6) Borrador vectorial; (7) Texto; (8) Rectángulo / Elipse / Línea / Polilínea; (9) Pintar / Tinta / Pintar no pintado / Repintar / Despintar / Línea invisible / Cerrar hueco; (10) Cuentagotas; (11) Pivote de dibujo; (12) Morphing; (13) Mano / Zoom / Rotar vista; (14) Animar (fotograma actual / intervalo papel cebolla / desactivado); (15) Transformar; (16) Cinemática inversa; más conmutador de papel cebolla al pie.
3. **Tool Properties:**
   - Vista única cuyo contenido se reconstruye declarativamente desde `ToolPropertySchema`: barra superior de conmutadores de opción por icono, lista de presets (ej. tamaños de pincel/lápiz/borrador), sliders y campos numéricos arrastrables (`X`, `Y`, `Ancho`, `Alto`, suavizado, extremos).
4. **Node View (Grafo de nodos):**
   - Lienzo infinito con pan/zoom, modo de cables (curvos vs angulados), **minimapa** en esquina inferior derecha y barra superior (`Root` · `Mostrar todo` · `Centrar selección` · `Cable angulado`).
   - Navegación jerárquica: migas de pan clicables (`Top > Grupo > Subgrupo`) en esquina inferior izquierda; `Ctrl+Enter` entra en un `Group` y `Ctrl+Shift+Enter` sube; cuadro de búsqueda rápida abajo a la derecha y diálogo de inserción rápida con `Enter`.
   - **Código visual unificado (color = familia de señal, forma = tipo de nodo):**
     - Verde (señal de transformación): píldora para *Peg*, *Offset* y restricciones.
     - Azul (señal de imagen): rectángulo para *Read*, *Line-Art*, *Colour-Art* y filtros (con glifo propio por tipo para distinguir lectura de capas de arte).
     - Violeta-azul en **trapecio** para *Composite* (fácil de reconocer a distancia).
     - Celeste en **cápsula** con contador interno para *Group*.
     - Violeta con **glifo externo a la izquierda** para *Cutter* / máscaras.
     - Gris / casi blanco para *Write* y *Display*.
   - **Anatomía de tarjeta:** interruptor cuadrado amarillo a la izquierda (`A` activar / `D` desactivar), triángulo de miniatura (`T` mostrar/ocultar), puertos cuadrados arriba (entrada) y abajo (salida) con tooltip del nombre del puerto, cables sólidos según señal y **cables punteados** para enlaces secundarios (recortes/restricciones), con atenuación de cables no conectados a la selección.
   - **Nivel de detalle por zoom (LOD):** a zoom bajo (grafos de 300–1200 nodos), simplificar tarjetas a bloques de color y agrupar visualmente bajo *Backdrops*; a zoom medio/alto, mostrar nombres, puertos e interruptores.
   - **Backdrops:** rectángulos de fondo con color y barra de título arrastrables y redimensionables.
5. **Node Library:**
   - Panel dividido en lista de categorías a la izquierda (Favoritos, Combinar, Deformación, Filtro, Generador, Grupo, Mover, Restricción, Salida, Tiempo, Varios) y cuadrícula de tarjetas con icono + nombre (tooltip completo) a la derecha, buscador incremental y drag-and-drop hacia *Node View*.
6. **Timeline / Dope Sheet:**
   - Barra de transporte con iconos, campos editables `Frame / Start / Stop / FPS`, regla numérica superior con cabezal rojo arrastrable, árbol de capas a la izquierda con icono de ojo/candado y canales expandibles, y celdas por fotograma con glifos codificados por tipo de clave (`Hold` cuadrado, `Linear` círculo, `Bezier` rombo).
7. **Xsheet (Carta de rodaje):**
   - Columnas verticales por elemento mostrando en cada celda el nombre o código del dibujo expuesto y permitiendo clic/doble clic para cambiar sustitución.
8. **Drawing Substitutions:**
   - Panel contextual sincronizado con el elemento/capa seleccionado: buscador por nombre + cuadrícula de miniaturas con la variante activa resaltada.
9. **Colour / Palettes:**
   - Selector superior o pestaña de paletas vinculadas + lista de muestras (indicando tipo sólido, degradado o textura y su `id` estable) + editor HSV/RGBA/stops conectado a `UiCommand::UpdateSwatchRgba`.
10. **Layer / Node Properties:**
    - Inspector contextual guiado por el esquema del nodo seleccionado (transformación, opacidad, parámetros de deformador, modo de composite o efecto), con botón de restablecer por parámetro.
11. **Function / Curve Editor:**
    - Lista de canales a la izquierda y lienzo de curva temporal a la derecha con rejilla, llaves arrastrables y manijas tangentes (`Smooth`, `Broken`, `Flat`).
12. **Master Controller / Picker:**
    - Lista filtrable de controladores y área interactiva de widgets declarativos (sliders, pads 2D, botones de pose) que disparan `UiCommand::TriggerController`.
13. **Drawing View y Top / Perspective View:**
    - *Drawing View:* lienzo aislado de fondo claro para inspeccionar el dibujo del elemento seleccionado fuera de la escena.
    - *Top View:* vista cenital esquemática mostrando planos de profundidad `Z` de las capas y el cono de campo de la cámara.
14. **Message Log & Command/Script Console:**
    - Bitácora filtrable por severidad + editor de comandos simple que envía `UiCommand::RunConsoleScript`, más ranura extensible en la barra de estado inferior para mostrar el estado de puentes externos (p. ej. servidor MCP o proceso auxiliar).

---

## 5. Fases incrementales de ejecución y criterios de verificación

El agente implementador debe avanzar por fases pequeñas, verificando cada una antes de pasar a la siguiente:

| Fase | Alcance | Verificación obligatoria |
|---|---|---|
| **0. Contrato + Mock** | Crear `pegcraft-ui-contract` y `pegcraft-ui-mock` con la escena sintética completa y pila Undo/Redo. | `cargo test -p pegcraft-ui-contract -p pegcraft-ui-mock` (round-trip `serde` de `StudioSnapshot`/`UiCommand`, pruebas de cada comando sobre `MockBackend`, cambio en el buffer del Viewport al editar color/capa/sustitución). |
| **1. Shell, Docking e Iconos** | Crear `pegcraft-ui-shell` con barra de menús, 5 espacios de trabajo, menú `Ventanas`, pestañas `+`/`×`/`☰`, ventanas flotantes y catálogo `SvgIconSet` con manifiesto + `ATRIBUCION.md` + hoja de contacto. | Compilación limpia sin dependencias de motor/Python; generar hoja de contacto y capturar `--screenshot` de los 5 espacios de trabajo. |
| **2. Viewport, Herramientas y Timeline** | Implementar *Camera/Viewport* (gizmos + barra de vista), barra lateral con los 16 grupos y flyouts, *Tool Properties* dinámico y *Timeline/Dope Sheet* sincronizada con el transporte. | Capturas `--screenshot` de al menos 2 herramientas distintas mostrando el cambio de *Tool Properties* y de un scrub entre fotogramas en `Timeline` + `Viewport`. |
| **3. Node View, Library y Node Properties** | Implementar *Node View* completo (LOD por zoom, navegación en `Group`, backdrops, código color/forma, cables sólidos/punteados, búsqueda, minimapa), *Node Library* y *Layer/Node Properties* contextual. | Capturas `--screenshot` en nivel raíz, dentro de `Top/Bot_Rig`, y con zoom bajo (LOD) + pruebas unitarias de selección/activación/conexión vía `UiCommand`. |
| **4. Paneles contextuales y secundarios** | Implementar *Xsheet*, *Drawing Substitutions*, *Colour/Palettes*, *Function Editor*, *Master Controller*, *Drawing View*, *Top View* y *Message Log/Console*. | Capturas `--screenshot` de los espacios *Hand-Drawn* y *Scripting*, y prueba de selección de pieza → actualización de *Drawing Substitutions* + *Node Properties*. |
| **5. Guía para integradores** | Escribir `docs/guia-backend-ui.md` con un ejemplo mínimo (~50 líneas) de cómo implementar `StudioBackend` y cómo mapear luego un motor real (`pegcraft` / `sightread` o Lotte). | Verificar que el ejemplo compila como test o ejemplo de `pegcraft-ui-contract` (`cargo test --examples`) y pasar auditoría de nombres/rutas (0 hallazgos). |

### Gate final del trabajo

1. `cargo test --workspace` (o sobre los crates nuevos) en verde sin advertencias graves.
2. Compilación verificada **sin Python** y **sin rutas de entorno local** en el código.
3. Suite de capturas `--screenshot` sobre `MockBackend` revisadas visualmente para confirmar que no hay textos cortados, paneles vacíos ni iconos faltantes.
4. Escáner de higiene anti-fuga sin hallazgos de rutas absolutas, correos ni términos internos.

---

## 6. Pendientes conocidos de comportamiento contextual

Ciertos detalles de interacción contextual en escenas complejas quedan abiertos para diseñarse sobre el contrato genérico y afinarse posteriormente mediante pruebas en escenas sintéticas:

- **Sustituciones de dibujo en jerarquías profundas:** cómo resolver la selección desde el Viewport hacia el elemento propietario cuando el nodo está dentro de múltiples grupos anidados y filtros de capa (*Line-Art* / *Colour-Art*).
- **Gizmos y propiedades de deformadores activos:** representación visual en Viewport de envolventes, cadenas de curvas, huesos y restricciones de dos puntos (*Two-Points Constraint*) mientras se arrastran en vivo.
- **Controladores maestros con selector gráfico (picker):** definición declarativa de regiones clicables sobre una silueta 2D vinculadas a múltiples canales simultáneos.
- **Reacoplamiento de ventanas flotantes:** validar el comportamiento de re-anclaje al arrastrar una ventana flotante de vuelta sobre un grupo de pestañas en `craft-ui`.

Ninguno de estos puntos bloquea las Fases 0 a 5: el contrato `StudioSnapshot` / `UiCommand` los contempla de forma extensible sin acoplarse a ningún motor.
