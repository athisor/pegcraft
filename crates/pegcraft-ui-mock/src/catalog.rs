//! Catalogos fijos del mock: puertos por tipo de nodo, plantillas, herramientas y espacios de trabajo.

use pegcraft_ui_contract::panels::*;
use pegcraft_ui_contract::*;
use std::collections::BTreeMap;

/// Tamano nominal de una tarjeta de nodo en coordenadas del grafo (para fondos y cajas).
pub const NODE_W: f32 = 150.0;
pub const NODE_H: f32 = 48.0;

fn port(name: &str, signal: SignalFamily, multi: bool) -> PortSpec {
    PortSpec {
        name: name.to_string(),
        signal,
        multi,
    }
}

/// Puertos de entrada y salida de cada tipo de nodo.
pub fn ports(kind: NodeKind) -> (Vec<PortSpec>, Vec<PortSpec>) {
    use NodeKind::*;
    use SignalFamily::*;
    match kind {
        Peg => (
            vec![port("parent", Transform, false)],
            vec![port("out", Transform, true)],
        ),
        Group => (
            vec![port("in", Mixed, true)],
            vec![port("out", Mixed, true)],
        ),
        MultiPortIn => (vec![], vec![port("out", Mixed, true)]),
        MultiPortOut => (vec![port("in", Mixed, true)], vec![]),
        Read => (
            vec![port("transform", Transform, false)],
            vec![port("image", Image, true)],
        ),
        LineArt | ColorArt | AutoPatch | Blur | Glow => (
            vec![port("image", Image, false)],
            vec![port("image", Image, true)],
        ),
        Composite => (
            vec![port("in", Image, true)],
            vec![port("out", Image, true)],
        ),
        Cutter => (
            vec![port("image", Image, false), port("matte", Matte, false)],
            vec![port("image", Image, true)],
        ),
        CurveDeformer => (
            vec![
                port("transform", Transform, false),
                port("curve", Transform, false),
            ],
            vec![port("out", Transform, true)],
        ),
        OffsetDeformer | StaticConstraint => (
            vec![port("transform", Transform, false)],
            vec![port("out", Transform, true)],
        ),
        PointConstraint => (
            vec![
                port("transform", Transform, false),
                port("target", Transform, false),
            ],
            vec![port("out", Transform, true)],
        ),
        TransformationSwitch => (
            vec![port("a", Transform, false), port("b", Transform, false)],
            vec![port("out", Transform, true)],
        ),
        MasterController => (vec![], vec![port("control", Control, true)]),
        Display | Write => (vec![port("in", Image, false)], vec![]),
    }
}

/// Familia de senal que identifica la tarjeta de cada tipo.
pub fn card_signal(kind: NodeKind) -> SignalFamily {
    use NodeKind::*;
    match kind {
        Peg | OffsetDeformer | CurveDeformer | PointConstraint | StaticConstraint
        | TransformationSwitch => SignalFamily::Transform,
        Read | LineArt | ColorArt | AutoPatch | Blur | Glow | Composite => SignalFamily::Image,
        Cutter => SignalFamily::Matte,
        Group | MultiPortIn | MultiPortOut => SignalFamily::Mixed,
        MasterController => SignalFamily::Control,
        Display | Write => SignalFamily::Output,
    }
}

/// Un puerto secundario (recortes, objetivos) se dibuja con cable punteado.
pub fn port_is_secondary(kind: NodeKind, input_port: usize) -> bool {
    matches!(
        (kind, input_port),
        (NodeKind::Cutter, 1) | (NodeKind::PointConstraint, 1) | (NodeKind::CurveDeformer, 1)
    )
}

pub fn kind_slug(kind: NodeKind) -> &'static str {
    use NodeKind::*;
    match kind {
        Peg => "peg",
        Group => "group",
        MultiPortIn => "multi_port_in",
        MultiPortOut => "multi_port_out",
        Read => "read",
        LineArt => "line_art",
        ColorArt => "colour_art",
        Composite => "composite",
        Cutter => "cutter",
        AutoPatch => "auto_patch",
        CurveDeformer => "curve_deformer",
        OffsetDeformer => "offset_deformer",
        PointConstraint => "point_constraint",
        StaticConstraint => "static_constraint",
        TransformationSwitch => "transformation_switch",
        Blur => "blur",
        Glow => "glow",
        MasterController => "master_controller",
        Display => "display",
        Write => "write",
    }
}

pub fn kind_title(kind: NodeKind) -> &'static str {
    use NodeKind::*;
    match kind {
        Peg => "Peg",
        Group => "Group",
        MultiPortIn => "Multi-Port In",
        MultiPortOut => "Multi-Port Out",
        Read => "Read",
        LineArt => "Line Art",
        ColorArt => "Colour Art",
        Composite => "Composite",
        Cutter => "Cutter",
        AutoPatch => "Auto-Patch",
        CurveDeformer => "Curve Deformer",
        OffsetDeformer => "Offset Deformer",
        PointConstraint => "Point Constraint",
        StaticConstraint => "Static Constraint",
        TransformationSwitch => "Transformation Switch",
        Blur => "Blur",
        Glow => "Glow",
        MasterController => "Master Controller",
        Display => "Display",
        Write => "Write",
    }
}

fn category_of(kind: NodeKind) -> &'static str {
    use NodeKind::*;
    match kind {
        Composite | Cutter => "Combinar",
        CurveDeformer | AutoPatch => "Deformación",
        Blur | Glow | LineArt | ColorArt => "Filtro",
        Read => "Generador",
        Group | MultiPortIn | MultiPortOut => "Grupo",
        Peg | OffsetDeformer => "Mover",
        PointConstraint | StaticConstraint => "Restricción",
        Display | Write => "Salida",
        TransformationSwitch => "Tiempo",
        MasterController => "Varios",
    }
}

/// Biblioteca de nodos: una plantilla por tipo. `Favoritos` lo gestiona la interfaz (el contrato no tiene marca de favorito).
pub fn node_library() -> NodeLibrary {
    let categories = [
        "Combinar",
        "Deformación",
        "Filtro",
        "Generador",
        "Grupo",
        "Mover",
        "Restricción",
        "Salida",
        "Tiempo",
        "Varios",
    ];
    NodeLibrary {
        categories: categories.iter().map(|s| s.to_string()).collect(),
        templates: NodeKind::ALL
            .iter()
            .map(|&k| NodeTemplate {
                id: kind_slug(k).to_string(),
                name: kind_title(k).to_string(),
                category: category_of(k).to_string(),
                kind: k,
            })
            .collect(),
    }
}

pub fn kind_from_template(template_id: &str) -> Option<NodeKind> {
    NodeKind::ALL
        .iter()
        .copied()
        .find(|&k| kind_slug(k) == template_id)
}

/// Propiedades por defecto (no ligadas a una pieza) de cada tipo de nodo.
pub fn default_props(kind: NodeKind) -> BTreeMap<String, PropertyValue> {
    use NodeKind::*;
    let mut m = BTreeMap::new();
    let mut put = |k: &str, v: PropertyValue| {
        m.insert(k.to_string(), v);
    };
    match kind {
        Cutter => put("invert", PropertyValue::Bool(false)),
        Blur => put("radius", PropertyValue::Float(2.0)),
        Glow => {
            put("gain", PropertyValue::Float(0.35));
            put("radius", PropertyValue::Float(2.0));
        }
        Composite => put("blend", PropertyValue::Text("normal".into())),
        PointConstraint => put("strength", PropertyValue::Float(1.0)),
        CurveDeformer => put("smoothing", PropertyValue::Float(0.5)),
        OffsetDeformer => {
            put("offset_x", PropertyValue::Float(0.0));
            put("offset_y", PropertyValue::Float(0.0));
        }
        TransformationSwitch => put("active_input", PropertyValue::Int(0)),
        AutoPatch => put("margin", PropertyValue::Float(1.0)),
        Write => put("format", PropertyValue::Text("png".into())),
        _ => {}
    }
    m
}

/// Control declarativo de una propiedad de nodo no ligada a una pieza.
pub fn prop_control(kind: NodeKind, key: &str, value: &PropertyValue) -> PropertyControl {
    use NodeKind::*;
    let (label, ck): (&str, ControlKind) = match (kind, key) {
        (Cutter, "invert") => ("Invert", ControlKind::Toggle),
        (Blur, "radius") | (Glow, "radius") => (
            "Radius",
            ControlKind::Slider {
                min: 0.0,
                max: 20.0,
                step: 0.5,
            },
        ),
        (Glow, "gain") => (
            "Gain",
            ControlKind::Slider {
                min: 0.0,
                max: 1.0,
                step: 0.05,
            },
        ),
        (Composite, "blend") => (
            "Blend",
            ControlKind::Combo {
                options: vec!["normal".into(), "multiply".into(), "add".into()],
            },
        ),
        (PointConstraint, "strength") => (
            "Strength",
            ControlKind::Slider {
                min: 0.0,
                max: 1.0,
                step: 0.05,
            },
        ),
        (CurveDeformer, "smoothing") => (
            "Smoothing",
            ControlKind::Slider {
                min: 0.0,
                max: 1.0,
                step: 0.05,
            },
        ),
        (OffsetDeformer, _) => (
            if key == "offset_x" {
                "Offset X"
            } else {
                "Offset Y"
            },
            ControlKind::Number {
                min: -200.0,
                max: 200.0,
                step: 1.0,
            },
        ),
        (TransformationSwitch, "active_input") => (
            "Active input",
            ControlKind::Number {
                min: 0.0,
                max: 1.0,
                step: 1.0,
            },
        ),
        (AutoPatch, "margin") => (
            "Margin",
            ControlKind::Slider {
                min: 0.0,
                max: 10.0,
                step: 0.25,
            },
        ),
        (Write, "format") => (
            "Format",
            ControlKind::Combo {
                options: vec!["png".into(), "jpg".into()],
            },
        ),
        _ => (
            key,
            ControlKind::Number {
                min: -1000.0,
                max: 1000.0,
                step: 1.0,
            },
        ),
    };
    PropertyControl {
        key: key.to_string(),
        label: label.to_string(),
        kind: ck,
        value: value.clone(),
    }
}

// ---------------------------------------------------------------- herramientas

/// Los 16 grupos de herramientas de la barra lateral: `(id de grupo, variantes)`.
pub const TOOL_GROUPS: [(&str, &[&str]); 16] = [
    (
        "grp_select",
        &["select", "lasso", "knife", "reposition_all"],
    ),
    (
        "grp_contour",
        &[
            "contour_editor",
            "centerline_editor",
            "pencil_editor",
            "smooth",
            "perspective",
            "envelope",
            "gradient",
        ],
    ),
    ("grp_brush", &["brush", "pattern_brush"]),
    ("grp_pencil", &["pencil"]),
    ("grp_stamp", &["stamp"]),
    ("grp_eraser", &["eraser"]),
    ("grp_text", &["text"]),
    ("grp_shapes", &["rectangle", "ellipse", "line", "polyline"]),
    (
        "grp_paint",
        &[
            "paint",
            "ink",
            "paint_unpainted",
            "repaint",
            "unpaint",
            "invisible_line",
            "close_gap",
        ],
    ),
    ("grp_dropper", &["dropper"]),
    ("grp_drawing_pivot", &["drawing_pivot"]),
    ("grp_morphing", &["morphing"]),
    ("grp_navigate", &["hand", "zoom", "rotate_view"]),
    (
        "grp_animate",
        &["animate_current", "animate_range", "animate_off"],
    ),
    ("grp_transform", &["transform"]),
    ("grp_ik", &["inverse_kinematics"]),
];

pub fn group_of_tool(tool: &str) -> Option<&'static str> {
    TOOL_GROUPS
        .iter()
        .find(|(_, v)| v.contains(&tool))
        .map(|(g, _)| *g)
}

pub fn default_last_variants() -> BTreeMap<ToolGroupId, ToolId> {
    TOOL_GROUPS
        .iter()
        .map(|(g, v)| (g.to_string(), v[0].to_string()))
        .collect()
}

fn ctl(key: &str, label: &str, kind: ControlKind, value: PropertyValue) -> PropertyControl {
    PropertyControl {
        key: key.to_string(),
        label: label.to_string(),
        kind,
        value,
    }
}

/// Esquema declarativo de propiedades de una herramienta, con sus valores por omision.
pub fn tool_schema(tool: &str) -> Vec<PropertyControl> {
    let group = group_of_tool(tool).unwrap_or("");
    match group {
        "grp_select" | "grp_transform" | "grp_ik" => vec![
            ctl(
                "snap",
                "Snap",
                ControlKind::Toggle,
                PropertyValue::Bool(false),
            ),
            ctl(
                "keep_ratio",
                "Keep ratio",
                ControlKind::Toggle,
                PropertyValue::Bool(true),
            ),
            ctl(
                "x",
                "X",
                ControlKind::Number {
                    min: -1000.0,
                    max: 1000.0,
                    step: 1.0,
                },
                PropertyValue::Float(0.0),
            ),
            ctl(
                "y",
                "Y",
                ControlKind::Number {
                    min: -1000.0,
                    max: 1000.0,
                    step: 1.0,
                },
                PropertyValue::Float(0.0),
            ),
            ctl(
                "width",
                "Width",
                ControlKind::Number {
                    min: 1.0,
                    max: 2000.0,
                    step: 1.0,
                },
                PropertyValue::Float(100.0),
            ),
            ctl(
                "height",
                "Height",
                ControlKind::Number {
                    min: 1.0,
                    max: 2000.0,
                    step: 1.0,
                },
                PropertyValue::Float(100.0),
            ),
        ],
        "grp_brush" | "grp_pencil" | "grp_eraser" | "grp_stamp" | "grp_shapes" | "grp_contour" => {
            vec![
                ctl(
                    "pressure",
                    "Pressure",
                    ControlKind::Toggle,
                    PropertyValue::Bool(true),
                ),
                ctl(
                    "size",
                    "Size",
                    ControlKind::Preset {
                        options: ["1", "2", "4", "8", "16", "32"]
                            .iter()
                            .map(|s| s.to_string())
                            .collect(),
                    },
                    PropertyValue::Text("4".into()),
                ),
                ctl(
                    "smoothing",
                    "Smoothing",
                    ControlKind::Slider {
                        min: 0.0,
                        max: 100.0,
                        step: 1.0,
                    },
                    PropertyValue::Float(30.0),
                ),
                ctl(
                    "cap",
                    "Line end",
                    ControlKind::Combo {
                        options: vec!["round".into(), "flat".into(), "square".into()],
                    },
                    PropertyValue::Text("round".into()),
                ),
            ]
        }
        "grp_paint" | "grp_dropper" => vec![
            ctl(
                "tolerance",
                "Tolerance",
                ControlKind::Slider {
                    min: 0.0,
                    max: 255.0,
                    step: 1.0,
                },
                PropertyValue::Float(16.0),
            ),
            ctl(
                "mode",
                "Mode",
                ControlKind::Combo {
                    options: vec!["selected".into(), "all layers".into()],
                },
                PropertyValue::Text("selected".into()),
            ),
        ],
        "grp_navigate" => vec![ctl(
            "step",
            "Step",
            ControlKind::Slider {
                min: 0.1,
                max: 4.0,
                step: 0.1,
            },
            PropertyValue::Float(1.0),
        )],
        _ => vec![ctl(
            "opacity",
            "Opacity",
            ControlKind::Slider {
                min: 0.0,
                max: 1.0,
                step: 0.05,
            },
            PropertyValue::Float(1.0),
        )],
    }
}

/// Un valor es valido para un control si su variante corresponde y, en listas, esta entre las opciones.
pub fn value_fits(kind: &ControlKind, v: &PropertyValue) -> bool {
    match (kind, v) {
        (ControlKind::Toggle, PropertyValue::Bool(_)) => true,
        (ControlKind::Preset { options }, PropertyValue::Text(t))
        | (ControlKind::Combo { options }, PropertyValue::Text(t)) => options.contains(t),
        (ControlKind::Slider { min, max, .. }, PropertyValue::Float(f))
        | (ControlKind::Number { min, max, .. }, PropertyValue::Float(f)) => f >= min && f <= max,
        (ControlKind::Slider { min, max, .. }, PropertyValue::Int(i))
        | (ControlKind::Number { min, max, .. }, PropertyValue::Int(i)) => {
            (*i as f64) >= *min && (*i as f64) <= *max
        }
        (ControlKind::Color, PropertyValue::Rgba(_)) => true,
        _ => false,
    }
}

// ---------------------------------------------------------------- espacios de trabajo

pub fn workspace_layout(name: &str) -> Vec<String> {
    let v: &[&str] = match name {
        "Default" => &[
            CAMERA,
            TOOLBAR,
            TOOL_PROPERTIES,
            TIMELINE,
            NODE_LIBRARY,
            CONTROLLERS,
            SUBSTITUTIONS,
            CURVES,
            COLOUR,
            MESSAGE_LOG,
        ],
        "Animating" => &[
            TIMELINE,
            CAMERA,
            TOOLBAR,
            TOOL_PROPERTIES,
            COLOUR,
            NODE_VIEW,
            CURVES,
        ],
        "Compositing" => &[
            CAMERA,
            NODE_VIEW,
            NODE_PROPERTIES,
            NODE_LIBRARY,
            TIMELINE,
            TOP_VIEW,
        ],
        "Hand-Drawn" => &[
            CAMERA,
            TOOLBAR,
            XSHEET,
            TOOL_PROPERTIES,
            DRAWING_VIEW,
            COLOUR,
            TIMELINE,
        ],
        "Scripting" => &[CONSOLE, MESSAGE_LOG, CAMERA, TIMELINE],
        _ => &[],
    };
    v.iter().map(|s| s.to_string()).collect()
}
