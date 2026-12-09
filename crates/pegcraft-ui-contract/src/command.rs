//! Intenciones del usuario (`UiCommand`) y respuestas del backend.

use crate::snapshot::{CurveHandles, LogLevel, NodeId, PropertyValue, ToolId};
use serde::{Deserialize, Serialize};

/// Toda mutacion de la escena o del estado de edicion pasa por uno de estos comandos.
///
/// Los campos `commit` distinguen un borrador (arrastre en curso, no entra en la pila de
/// deshacer) de la confirmacion final (un unico paso de deshacer para todo el gesto).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum UiCommand {
    // Tiempo y transporte
    SetFrame(u32),
    PlayToggle,
    StepFrame(i32),
    JumpStart,
    JumpEnd,
    ToggleLoop,
    SetFps(f32),
    SetRange(u32, u32),

    // Herramientas y viewport
    SelectTool(ToolId),
    SetToolProperty {
        key: String,
        value: PropertyValue,
    },
    SetViewportToggle {
        key: String,
        value: bool,
    },
    ResetViewportView,
    /// Anadido al esquema base: fija zoom, desplazamiento y giro de la vista (herramientas mano, zoom y rotar).
    SetViewTransform {
        zoom: f32,
        pan: [f32; 2],
        rotation_deg: f32,
    },
    TransformSelectionDraft {
        dx: f32,
        dy: f32,
        d_rot: f32,
        d_sx: f32,
        d_sy: f32,
        /// Punto del lienzo que no se mueve al escalar (la esquina opuesta a la asa que se arrastra). `None` = el
        /// pivote de la seleccion (el comportamiento anterior). Anadido despues del esquema base.
        #[serde(default)]
        anchor: Option<[f32; 2]>,
        commit: bool,
    },
    /// Anadido al esquema base: mueve el pivote de la seleccion (centro de giro y de escala) a un punto del lienzo.
    /// El pivote es estado de edicion, no de la escena: no entra en la pila de deshacer y se descarta al cambiar la seleccion.
    MovePivot {
        pos: [f32; 2],
        commit: bool,
    },

    // Grafo de nodos
    SelectNodes(Vec<NodeId>),
    MoveNodes {
        moves: Vec<(NodeId, [f32; 2])>,
        commit: bool,
    },
    ToggleNodeEnabled(Vec<NodeId>),
    ToggleNodeThumbnail(Vec<NodeId>),
    EnterGroup(NodeId),
    ExitGroup,
    JumpToScope(usize),
    CreateNode {
        template_id: String,
        pos: [f32; 2],
    },
    DeleteSelectedNodes,
    ConnectPorts {
        src_node: NodeId,
        src_port: usize,
        dst_node: NodeId,
        dst_port: usize,
    },
    DisconnectEdge(usize),
    WrapSelectionInGroup,
    CreateBackdropForSelection,

    /// Anadido al esquema base: selecciona una capa (pieza) desde el lienzo, la linea de tiempo o la carta de rodaje.
    SelectLayer(Option<String>),
    /// Anadido al esquema base (aditivo): selecciona varias capas a la vez (Mayus+clic en la camara). La ultima es la principal;
    /// una lista vacia suelta la seleccion. Un motor que no la admite la rechaza con motivo.
    SelectLayers(Vec<String>),
    /// Anadido al esquema base: selecciona celdas `(columna, fotograma)` de la carta de rodaje.
    SelectCells(Vec<(String, u32)>),

    // Propiedades, sustituciones y animacion
    SetNodeProperty {
        node_id: NodeId,
        key: String,
        value: PropertyValue,
        commit: bool,
    },
    SetLayerVisibility {
        layer_id: String,
        visible: bool,
    },
    SetLayerLocked {
        layer_id: String,
        locked: bool,
    },
    SetDrawingSubstitution {
        element_id: String,
        frame: u32,
        drawing_name: String,
    },
    InsertKeyframe {
        channel_id: String,
        frame: u32,
    },
    DeleteKeyframe {
        channel_id: String,
        frame: u32,
    },
    UpdateCurveHandle {
        channel_id: String,
        key_index: usize,
        handle: CurveHandles,
        commit: bool,
    },

    // Paletas y controladores
    SelectSwatch {
        palette_id: String,
        swatch_id: String,
    },
    UpdateSwatchRgba {
        palette_id: String,
        swatch_id: String,
        rgba: [u8; 4],
        commit: bool,
    },
    TriggerController {
        id: String,
        value: PropertyValue,
    },

    // Edicion general y ventanas
    Undo,
    Redo,
    SwitchWorkspace(String),
    ResetWorkspace,
    /// Anadido al esquema base: abre o cierra un panel del espacio de trabajo activo (menu Ventanas).
    SetPanelOpen {
        panel_id: String,
        open: bool,
    },
    RunConsoleScript(String),
    CustomAction(String),

    // Sesion (anadidos despues del esquema base)
    /// Retoma la sesion que dejo una caida (la que ofrece `SessionState::recovery`): lo ultimo guardado mas el diario.
    RecoverSession,
    /// Descarta (borra) la sesion que dejo una caida y sigue con la sesion nueva.
    DiscardRecovery,
}

impl UiCommand {
    /// Nombres de variante, en el orden de declaracion.
    pub const VARIANT_NAMES: [&'static str; 50] = [
        "SetFrame",
        "PlayToggle",
        "StepFrame",
        "JumpStart",
        "JumpEnd",
        "ToggleLoop",
        "SetFps",
        "SetRange",
        "SelectTool",
        "SetToolProperty",
        "SetViewportToggle",
        "ResetViewportView",
        "SetViewTransform",
        "TransformSelectionDraft",
        "MovePivot",
        "SelectNodes",
        "MoveNodes",
        "ToggleNodeEnabled",
        "ToggleNodeThumbnail",
        "EnterGroup",
        "ExitGroup",
        "JumpToScope",
        "CreateNode",
        "DeleteSelectedNodes",
        "ConnectPorts",
        "DisconnectEdge",
        "WrapSelectionInGroup",
        "CreateBackdropForSelection",
        "SelectLayer",
        "SelectLayers",
        "SelectCells",
        "SetNodeProperty",
        "SetLayerVisibility",
        "SetLayerLocked",
        "SetDrawingSubstitution",
        "InsertKeyframe",
        "DeleteKeyframe",
        "UpdateCurveHandle",
        "SelectSwatch",
        "UpdateSwatchRgba",
        "TriggerController",
        "Undo",
        "Redo",
        "SwitchWorkspace",
        "ResetWorkspace",
        "SetPanelOpen",
        "RunConsoleScript",
        "CustomAction",
        "RecoverSession",
        "DiscardRecovery",
    ];

    /// Nombre de la variante. El `match` es exhaustivo a proposito: anadir una variante sin
    /// registrarla aqui no compila.
    pub fn variant_name(&self) -> &'static str {
        match self {
            UiCommand::SetFrame(_) => "SetFrame",
            UiCommand::PlayToggle => "PlayToggle",
            UiCommand::StepFrame(_) => "StepFrame",
            UiCommand::JumpStart => "JumpStart",
            UiCommand::JumpEnd => "JumpEnd",
            UiCommand::ToggleLoop => "ToggleLoop",
            UiCommand::SetFps(_) => "SetFps",
            UiCommand::SetRange(..) => "SetRange",
            UiCommand::SelectTool(_) => "SelectTool",
            UiCommand::SetToolProperty { .. } => "SetToolProperty",
            UiCommand::SetViewportToggle { .. } => "SetViewportToggle",
            UiCommand::ResetViewportView => "ResetViewportView",
            UiCommand::SetViewTransform { .. } => "SetViewTransform",
            UiCommand::TransformSelectionDraft { .. } => "TransformSelectionDraft",
            UiCommand::MovePivot { .. } => "MovePivot",
            UiCommand::SelectNodes(_) => "SelectNodes",
            UiCommand::MoveNodes { .. } => "MoveNodes",
            UiCommand::ToggleNodeEnabled(_) => "ToggleNodeEnabled",
            UiCommand::ToggleNodeThumbnail(_) => "ToggleNodeThumbnail",
            UiCommand::EnterGroup(_) => "EnterGroup",
            UiCommand::ExitGroup => "ExitGroup",
            UiCommand::JumpToScope(_) => "JumpToScope",
            UiCommand::CreateNode { .. } => "CreateNode",
            UiCommand::DeleteSelectedNodes => "DeleteSelectedNodes",
            UiCommand::ConnectPorts { .. } => "ConnectPorts",
            UiCommand::DisconnectEdge(_) => "DisconnectEdge",
            UiCommand::WrapSelectionInGroup => "WrapSelectionInGroup",
            UiCommand::CreateBackdropForSelection => "CreateBackdropForSelection",
            UiCommand::SelectLayer(_) => "SelectLayer",
            UiCommand::SelectLayers(_) => "SelectLayers",
            UiCommand::SelectCells(_) => "SelectCells",
            UiCommand::SetNodeProperty { .. } => "SetNodeProperty",
            UiCommand::SetLayerVisibility { .. } => "SetLayerVisibility",
            UiCommand::SetLayerLocked { .. } => "SetLayerLocked",
            UiCommand::SetDrawingSubstitution { .. } => "SetDrawingSubstitution",
            UiCommand::InsertKeyframe { .. } => "InsertKeyframe",
            UiCommand::DeleteKeyframe { .. } => "DeleteKeyframe",
            UiCommand::UpdateCurveHandle { .. } => "UpdateCurveHandle",
            UiCommand::SelectSwatch { .. } => "SelectSwatch",
            UiCommand::UpdateSwatchRgba { .. } => "UpdateSwatchRgba",
            UiCommand::TriggerController { .. } => "TriggerController",
            UiCommand::Undo => "Undo",
            UiCommand::Redo => "Redo",
            UiCommand::SwitchWorkspace(_) => "SwitchWorkspace",
            UiCommand::ResetWorkspace => "ResetWorkspace",
            UiCommand::SetPanelOpen { .. } => "SetPanelOpen",
            UiCommand::RunConsoleScript(_) => "RunConsoleScript",
            UiCommand::CustomAction(_) => "CustomAction",
            UiCommand::RecoverSession => "RecoverSession",
            UiCommand::DiscardRecovery => "DiscardRecovery",
        }
    }
}

/// Resultado de despachar un comando.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum CommandResult {
    /// El comando cambio el estado.
    Applied,
    /// El comando era valido pero no cambio nada (por ejemplo, pedir el valor que ya tiene).
    Unchanged,
    /// El comando se rechazo y el estado no cambio; el texto explica la razon.
    Rejected(String),
}

impl CommandResult {
    pub fn is_applied(&self) -> bool {
        matches!(self, CommandResult::Applied)
    }
    pub fn is_rejected(&self) -> bool {
        matches!(self, CommandResult::Rejected(_))
    }
}

/// Aviso asincrono del backend a la interfaz.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BackendNotice {
    pub level: LogLevel,
    pub text: String,
}
