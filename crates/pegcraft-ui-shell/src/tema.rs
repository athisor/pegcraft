//! Tema oscuro y colores por familia de senal y por tipo de nodo.

use egui::{Color32, Context, CornerRadius, Stroke, Visuals};
use pegcraft_ui_contract::{NodeKind, SignalFamily};

pub const ACENTO: Color32 = Color32::from_rgb(0x2b, 0xb3, 0xa3);
pub const FONDO: Color32 = Color32::from_rgb(0x1e, 0x20, 0x24);
pub const PANEL: Color32 = Color32::from_rgb(0x26, 0x29, 0x2e);
pub const PANEL_ALTO: Color32 = Color32::from_rgb(0x30, 0x34, 0x3a);
pub const TEXTO: Color32 = Color32::from_rgb(0xdd, 0xe1, 0xe6);
pub const TEXTO_TENUE: Color32 = Color32::from_rgb(0x8b, 0x93, 0x9d);
pub const CABEZAL: Color32 = Color32::from_rgb(0xe5, 0x48, 0x48);
pub const AMARILLO: Color32 = Color32::from_rgb(0xe8, 0xc5, 0x3a);

pub fn aplicar(ctx: &Context) {
    let mut v = Visuals::dark();
    v.panel_fill = PANEL;
    v.window_fill = PANEL;
    v.extreme_bg_color = FONDO;
    v.faint_bg_color = PANEL_ALTO;
    v.override_text_color = Some(TEXTO);
    v.selection.bg_fill = ACENTO.gamma_multiply(0.45);
    v.selection.stroke = Stroke::new(1.0, ACENTO);
    v.hyperlink_color = ACENTO;
    let r = CornerRadius::same(3);
    v.widgets.noninteractive.corner_radius = r;
    v.widgets.inactive.corner_radius = r;
    v.widgets.hovered.corner_radius = r;
    v.widgets.active.corner_radius = r;
    v.widgets.inactive.bg_fill = Color32::from_rgb(0x38, 0x3d, 0x44);
    v.widgets.inactive.weak_bg_fill = Color32::from_rgb(0x32, 0x36, 0x3c);
    ctx.set_visuals(v);
    let mut s = (*ctx.global_style()).clone();
    s.spacing.item_spacing = egui::vec2(6.0, 4.0);
    s.spacing.button_padding = egui::vec2(6.0, 3.0);
    ctx.set_global_style(s);
}

pub fn senal(f: SignalFamily) -> Color32 {
    match f {
        SignalFamily::Transform => Color32::from_rgb(0x4c, 0xaf, 0x6a),
        SignalFamily::Image => Color32::from_rgb(0x4a, 0x8f, 0xe0),
        SignalFamily::Matte => Color32::from_rgb(0x9b, 0x6b, 0xd6),
        SignalFamily::Output => Color32::from_rgb(0xc8, 0xcb, 0xd0),
        SignalFamily::Control => Color32::from_rgb(0xe0, 0xa0, 0x40),
        SignalFamily::Mixed => Color32::from_rgb(0x5c, 0xc8, 0xd8),
    }
}

/// Forma de la tarjeta de un nodo: la forma depende del tipo, el color de la familia de senal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Forma {
    Pildora,
    Rectangulo,
    Trapecio,
    Capsula,
    Matte,
}

pub fn forma(k: NodeKind) -> Forma {
    match k {
        NodeKind::Peg | NodeKind::OffsetDeformer | NodeKind::PointConstraint | NodeKind::StaticConstraint | NodeKind::TransformationSwitch => Forma::Pildora,
        NodeKind::Composite => Forma::Trapecio,
        NodeKind::Group | NodeKind::MultiPortIn | NodeKind::MultiPortOut => Forma::Capsula,
        NodeKind::Cutter => Forma::Matte,
        _ => Forma::Rectangulo,
    }
}

/// Nombre del icono de un tipo de nodo.
pub fn icono_nodo(k: NodeKind) -> &'static str {
    match k {
        NodeKind::Peg => "node_peg",
        NodeKind::Group => "node_group",
        NodeKind::MultiPortIn => "node_port_in",
        NodeKind::MultiPortOut => "node_port_out",
        NodeKind::Read => "node_read",
        NodeKind::LineArt => "node_lineart",
        NodeKind::ColorArt => "node_colorart",
        NodeKind::Composite => "node_composite",
        NodeKind::Cutter => "node_cutter",
        NodeKind::AutoPatch => "node_autopatch",
        NodeKind::CurveDeformer => "node_curve_deformer",
        NodeKind::OffsetDeformer => "node_offset_deformer",
        NodeKind::PointConstraint => "node_point_constraint",
        NodeKind::StaticConstraint => "node_static_constraint",
        NodeKind::TransformationSwitch => "node_transformation_switch",
        NodeKind::Blur => "node_blur",
        NodeKind::Glow => "node_glow",
        NodeKind::MasterController => "node_master_controller",
        NodeKind::Display => "node_display",
        NodeKind::Write => "node_write",
    }
}

pub fn rgba(c: [u8; 4]) -> Color32 {
    Color32::from_rgba_unmultiplied(c[0], c[1], c[2], c[3])
}

/// Familia de senal por omision de un tipo de nodo (para las tarjetas de la biblioteca).
pub fn senal_de_plantilla(k: NodeKind) -> SignalFamily {
    match k {
        NodeKind::Peg | NodeKind::OffsetDeformer | NodeKind::PointConstraint | NodeKind::StaticConstraint | NodeKind::TransformationSwitch | NodeKind::CurveDeformer => SignalFamily::Transform,
        NodeKind::Cutter => SignalFamily::Matte,
        NodeKind::MasterController => SignalFamily::Control,
        NodeKind::Display | NodeKind::Write => SignalFamily::Output,
        NodeKind::Group | NodeKind::MultiPortIn | NodeKind::MultiPortOut | NodeKind::AutoPatch => SignalFamily::Mixed,
        _ => SignalFamily::Image,
    }
}
