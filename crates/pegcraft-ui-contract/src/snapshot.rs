//! Estado completo que un backend ofrece a la interfaz (`StudioSnapshot`).
//!
//! Todo es dato plano: `Serialize`/`Deserialize`, `Clone` y `PartialEq`. No hay referencias a
//! ventanas, texturas de GPU ni rutas de disco. Los mapas usan `BTreeMap` para que la
//! serializacion sea determinista (comparable en pruebas y apta para IPC).

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::Arc;

/// Identificador de herramienta (por ejemplo `"select"`, `"brush"`). Opaco para el contrato.
pub type ToolId = String;
/// Identificador de grupo de herramientas (los 16 grupos de la barra lateral).
pub type ToolGroupId = String;
/// Identificador estable de nodo, unico en toda la escena.
pub type NodeId = String;

// ---------------------------------------------------------------- valores

/// Valor tipado de una propiedad editable.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum PropertyValue {
    Bool(bool),
    Int(i64),
    Float(f64),
    Text(String),
    Point([f32; 2]),
    Rgba([u8; 4]),
}

// ---------------------------------------------------------------- escena

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PlaybackState {
    Stopped,
    Playing,
    Looping,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SceneMeta {
    pub name: String,
    /// Resolucion del lienzo `(ancho, alto)` en pixeles.
    pub resolution: (u32, u32),
    pub fps: f32,
    pub start_frame: u32,
    pub stop_frame: u32,
    pub current_frame: u32,
    pub playback_state: PlaybackState,
}

// ---------------------------------------------------------------- viewport

/// Imagen RGBA8 (4 bytes por pixel, fila a fila, origen arriba a la izquierda) ya evaluada.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FrameImage {
    pub width: u32,
    pub height: u32,
    pub pixels: Arc<[u8]>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ViewToggles {
    pub onion_skin: bool,
    pub grid: bool,
    pub light_table: bool,
    pub lock_guides: bool,
    /// Etiqueta informativa del espacio de color, por ejemplo `"sRGB"`.
    pub color_space_label: String,
    pub zoom: f32,
    pub pan: [f32; 2],
    pub rotation_deg: f32,
    pub mirrored: bool,
}

/// Caja orientable en coordenadas del lienzo (pixeles de `FrameImage`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OrientedBox {
    pub center: [f32; 2],
    pub half_size: [f32; 2],
    pub rotation_deg: f32,
}

/// Ayudas para dibujar sobre el lienzo la seleccion actual.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Gizmos {
    pub selection_box: Option<OrientedBox>,
    /// Pivote `(px, py)` en coordenadas del lienzo.
    pub pivot: Option<[f32; 2]>,
    /// Articulaciones de la cadena jerarquica de la seleccion, de la raiz a la pieza.
    pub ik_chain: Vec<[f32; 2]>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ViewportState {
    pub frame_image: FrameImage,
    pub view_toggles: ViewToggles,
    pub gizmos: Gizmos,
}

// ---------------------------------------------------------------- grafo

/// Tipo visual de nodo. Determina forma y glifo de la tarjeta.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum NodeKind {
    Peg,
    Group,
    MultiPortIn,
    MultiPortOut,
    Read,
    LineArt,
    ColorArt,
    Composite,
    Cutter,
    AutoPatch,
    CurveDeformer,
    OffsetDeformer,
    PointConstraint,
    StaticConstraint,
    TransformationSwitch,
    Blur,
    Glow,
    MasterController,
    Display,
    Write,
}

impl NodeKind {
    /// Todos los tipos, en orden estable.
    pub const ALL: [NodeKind; 20] = [
        NodeKind::Peg,
        NodeKind::Group,
        NodeKind::MultiPortIn,
        NodeKind::MultiPortOut,
        NodeKind::Read,
        NodeKind::LineArt,
        NodeKind::ColorArt,
        NodeKind::Composite,
        NodeKind::Cutter,
        NodeKind::AutoPatch,
        NodeKind::CurveDeformer,
        NodeKind::OffsetDeformer,
        NodeKind::PointConstraint,
        NodeKind::StaticConstraint,
        NodeKind::TransformationSwitch,
        NodeKind::Blur,
        NodeKind::Glow,
        NodeKind::MasterController,
        NodeKind::Display,
        NodeKind::Write,
    ];
}

/// Familia de senal: decide el color de cables y puertos.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SignalFamily {
    /// Transformaciones (posicion, rotacion, escala).
    Transform,
    /// Imagen.
    Image,
    /// Mascara o recorte.
    Matte,
    /// Salida final (visor, escritura).
    Output,
    /// Control (controladores maestros).
    Control,
    /// Admite cualquier familia (puertos de grupo).
    Mixed,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PortSpec {
    pub name: String,
    pub signal: SignalFamily,
    /// Si admite varios cables a la vez.
    pub multi: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NodeCard {
    pub id: NodeId,
    pub name: String,
    pub kind: NodeKind,
    pub signal: SignalFamily,
    pub pos: [f32; 2],
    pub enabled: bool,
    pub thumbnail_open: bool,
    pub inputs: Vec<PortSpec>,
    pub outputs: Vec<PortSpec>,
    /// Solo para grupos: cuantos nodos hay dentro.
    pub group_child_count: Option<usize>,
    pub badge_text: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum EdgeStyle {
    Solid,
    Dashed,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EdgeLink {
    pub src_node: NodeId,
    pub src_port: usize,
    pub dst_node: NodeId,
    pub dst_port: usize,
    pub signal: SignalFamily,
    pub style: EdgeStyle,
    /// `false` cuando algun extremo esta desactivado.
    pub active: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BackdropBox {
    pub id: String,
    pub title: String,
    pub color_rgba: [u8; 4],
    /// `[x, y, ancho, alto]` en coordenadas del grafo.
    pub rect: [f32; 4],
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NodeTemplate {
    pub id: String,
    pub name: String,
    pub category: String,
    pub kind: NodeKind,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct NodeLibrary {
    pub categories: Vec<String>,
    pub templates: Vec<NodeTemplate>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NodeGraphState {
    /// Ruta jerarquica del ambito visible, por ejemplo `["Top", "Bot_Rig"]`.
    pub current_scope: Vec<String>,
    pub nodes: Vec<NodeCard>,
    /// Cables del ambito visible. `UiCommand::DisconnectEdge` indexa esta lista.
    pub edges: Vec<EdgeLink>,
    pub backdrops: Vec<BackdropBox>,
    pub node_library: NodeLibrary,
}

// ---------------------------------------------------------------- linea de tiempo

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum KeyInterp {
    Hold,
    Linear,
    Bezier,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Keyframe {
    pub frame: u32,
    /// Como se llega desde esta clave hasta la siguiente.
    pub interp: KeyInterp,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ChannelTrack {
    pub id: String,
    pub name: String,
    pub keys: Vec<Keyframe>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ExposureSpan {
    pub drawing: String,
    pub start_frame: u32,
    pub length: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum LayerKind {
    Backdrop,
    Drawing,
    Effect,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LayerTrack {
    pub id: String,
    pub name: String,
    pub kind: LayerKind,
    /// Profundidad en el arbol de pistas (0 = raiz).
    pub depth: u32,
    pub expanded: bool,
    pub visible: bool,
    pub locked: bool,
    pub color_tag: [u8; 3],
    pub channels: Vec<ChannelTrack>,
    pub exposures: Vec<ExposureSpan>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct TimelineState {
    pub layers: Vec<LayerTrack>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct XsheetColumn {
    pub id: String,
    pub name: String,
    /// `(fotograma, dibujo expuesto)`.
    pub cells: Vec<(u32, String)>,
    pub active_frame: Option<u32>,
}

// ---------------------------------------------------------------- sustituciones y paletas

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DrawingThumb {
    pub name: String,
    pub image: FrameImage,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SubstitutionContext {
    pub element_id: String,
    pub element_name: String,
    pub active_drawing: String,
    pub variants: Vec<DrawingThumb>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SwatchKind {
    Solid,
    Gradient,
    Texture,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GradientStop {
    /// Posicion en `0.0..=1.0`.
    pub position: f32,
    pub rgba: [u8; 4],
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ColorSwatch {
    pub id: String,
    pub name: String,
    pub kind: SwatchKind,
    /// Color representativo (el de la primera parada en degradados y texturas).
    pub rgba: [u8; 4],
    pub stops: Vec<GradientStop>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PaletteInfo {
    pub id: String,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PaletteState {
    pub palettes: Vec<PaletteInfo>,
    pub active_palette: String,
    pub swatches: Vec<ColorSwatch>,
    pub selected_swatch: Option<String>,
}

// ---------------------------------------------------------------- seleccion y herramientas

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Selection {
    pub selected_nodes: Vec<NodeId>,
    pub selected_layer: Option<String>,
    /// `(columna, fotograma)`.
    pub selected_cells: Vec<(String, u32)>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ActiveTool {
    pub tool: ToolId,
    pub last_variant_per_group: BTreeMap<ToolGroupId, ToolId>,
}

/// Tipo de control declarativo de un esquema de propiedades.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum ControlKind {
    Toggle,
    Preset { options: Vec<String> },
    Slider { min: f64, max: f64, step: f64 },
    Number { min: f64, max: f64, step: f64 },
    Combo { options: Vec<String> },
    Color,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PropertyControl {
    pub key: String,
    pub label: String,
    pub kind: ControlKind,
    pub value: PropertyValue,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ToolPropertySchema {
    pub tool: ToolId,
    pub controls: Vec<PropertyControl>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PropertySection {
    pub id: String,
    pub title: String,
    pub collapsed: bool,
    pub controls: Vec<PropertyControl>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NodePropertySchema {
    pub node_id: NodeId,
    pub title: String,
    pub sections: Vec<PropertySection>,
}

// ---------------------------------------------------------------- curvas y controladores

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TangentKind {
    Smooth,
    Broken,
    Flat,
}

/// Manijas de una clave: desplazamientos `(dx, dy)` izquierdo y derecho respecto de la clave.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct CurveHandles {
    pub lx: f32,
    pub ly: f32,
    pub rx: f32,
    pub ry: f32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CurvePoint {
    pub frame: u32,
    pub value: f32,
    pub interp: KeyInterp,
    pub tangent: TangentKind,
    pub handles: CurveHandles,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CurveData {
    pub channel_id: String,
    pub points: Vec<CurvePoint>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CurveChannelInfo {
    pub id: String,
    pub name: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct CurveState {
    pub channels: Vec<CurveChannelInfo>,
    /// Curva del canal de la seleccion (o del primer canal si no hay seleccion animada).
    pub active: Option<CurveData>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum ControllerKind {
    Slider { min: f64, max: f64 },
    Point2D { min: [f32; 2], max: [f32; 2] },
    Toggle,
    ActionButton,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ControllerSpec {
    pub id: String,
    /// Ruta jerarquica de presentacion, por ejemplo `"Top/Bot_Rig/Left Arm"`.
    pub path: String,
    pub label: String,
    pub kind: ControllerKind,
    pub value: PropertyValue,
}

// ---------------------------------------------------------------- mensajes y espacios de trabajo

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum LogLevel {
    Info,
    Warning,
    Error,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LogEntry {
    /// Marca de orden del backend (no es hora de reloj: el mock usa un contador).
    pub timestamp: u64,
    pub level: LogLevel,
    pub text: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct MessageState {
    pub log: Vec<LogEntry>,
    /// Estado de la ranura extensible, por ejemplo `"Plugin bridge: idle"`.
    pub extension_status: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WorkspaceState {
    pub available: Vec<String>,
    pub active: String,
    /// Identificadores de panel abiertos (ver [`crate::panels`]).
    pub open_panels: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct UndoState {
    pub can_undo: bool,
    pub can_redo: bool,
    pub undo_label: Option<String>,
    pub redo_label: Option<String>,
}

// ---------------------------------------------------------------- instantanea

/// Todo lo que la interfaz necesita para dibujar un cuadro.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StudioSnapshot {
    pub scene_meta: SceneMeta,
    pub viewport: ViewportState,
    pub node_graph: NodeGraphState,
    pub timeline: TimelineState,
    pub xsheet: Vec<XsheetColumn>,
    /// `None` cuando la seleccion no tiene dibujos intercambiables.
    pub substitutions: Option<SubstitutionContext>,
    pub palettes: PaletteState,
    pub selection: Selection,
    pub active_tool: ActiveTool,
    pub tool_properties: ToolPropertySchema,
    /// `None` cuando no hay nodo o capa seleccionados.
    pub node_properties: Option<NodePropertySchema>,
    pub curves: CurveState,
    pub controllers: Vec<ControllerSpec>,
    pub messages: MessageState,
    pub workspaces: WorkspaceState,
    pub undo_state: UndoState,
}

impl StudioSnapshot {
    /// Instantanea valida y vacia (sin nodos, capas, paletas ni curvas) de un lienzo `w` x `h`: punto de partida para un backend nuevo.
    pub fn empty(name: &str, w: u32, h: u32) -> StudioSnapshot {
        StudioSnapshot {
            scene_meta: SceneMeta { name: name.to_string(), resolution: (w, h), fps: 24.0, start_frame: 1, stop_frame: 1, current_frame: 1, playback_state: PlaybackState::Stopped },
            viewport: ViewportState {
                frame_image: FrameImage { width: w, height: h, pixels: Arc::from(vec![0u8; (w * h * 4) as usize]) },
                view_toggles: ViewToggles {
                    onion_skin: false,
                    grid: false,
                    light_table: false,
                    lock_guides: false,
                    color_space_label: "sRGB".into(),
                    zoom: 1.0,
                    pan: [0.0, 0.0],
                    rotation_deg: 0.0,
                    mirrored: false,
                },
                gizmos: Gizmos::default(),
            },
            node_graph: NodeGraphState { current_scope: vec!["Top".into()], nodes: vec![], edges: vec![], backdrops: vec![], node_library: NodeLibrary::default() },
            timeline: TimelineState::default(),
            xsheet: vec![],
            substitutions: None,
            palettes: PaletteState { palettes: vec![], active_palette: String::new(), swatches: vec![], selected_swatch: None },
            selection: Selection::default(),
            active_tool: ActiveTool { tool: "select".into(), last_variant_per_group: BTreeMap::new() },
            tool_properties: ToolPropertySchema { tool: "select".into(), controls: vec![] },
            node_properties: None,
            curves: CurveState::default(),
            controllers: vec![],
            messages: MessageState::default(),
            workspaces: WorkspaceState {
                available: crate::panels::WORKSPACES.iter().map(|s| s.to_string()).collect(),
                active: "Default".into(),
                open_panels: vec![crate::panels::CAMERA.into(), crate::panels::TIMELINE.into(), crate::panels::MESSAGE_LOG.into()],
            },
            undo_state: UndoState::default(),
        }
    }
}
