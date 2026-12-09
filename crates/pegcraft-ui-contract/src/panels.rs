//! Identificadores de panel y de espacio de trabajo que el contrato reconoce.
//!
//! Son cadenas opacas: el contrato solo fija los nombres para que `UiCommand::SetPanelOpen`
//! y `WorkspaceState::open_panels` hablen el mismo idioma entre interfaz y backend.

pub const CAMERA: &str = "camera";
pub const TOOLBAR: &str = "toolbar";
pub const TOOL_PROPERTIES: &str = "tool_properties";
pub const NODE_VIEW: &str = "node_view";
pub const NODE_LIBRARY: &str = "node_library";
pub const TIMELINE: &str = "timeline";
pub const XSHEET: &str = "xsheet";
pub const SUBSTITUTIONS: &str = "substitutions";
pub const COLOUR: &str = "colour";
pub const NODE_PROPERTIES: &str = "node_properties";
pub const CURVES: &str = "curves";
pub const CONTROLLERS: &str = "controllers";
pub const DRAWING_VIEW: &str = "drawing_view";
pub const TOP_VIEW: &str = "top_view";
pub const MESSAGE_LOG: &str = "message_log";
pub const CONSOLE: &str = "console";

/// Todos los paneles del catalogo.
pub const ALL_PANELS: [&str; 16] = [
    CAMERA,
    TOOLBAR,
    TOOL_PROPERTIES,
    NODE_VIEW,
    NODE_LIBRARY,
    TIMELINE,
    XSHEET,
    SUBSTITUTIONS,
    COLOUR,
    NODE_PROPERTIES,
    CURVES,
    CONTROLLERS,
    DRAWING_VIEW,
    TOP_VIEW,
    MESSAGE_LOG,
    CONSOLE,
];

/// Los cinco espacios de trabajo predefinidos.
pub const WORKSPACES: [&str; 5] = [
    "Default",
    "Animating",
    "Compositing",
    "Hand-Drawn",
    "Scripting",
];
