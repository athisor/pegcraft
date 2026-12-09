//! Barra lateral de herramientas (16 grupos con flyouts) y panel de propiedades de herramienta.

use crate::catalogo::{atajo_texto, grupo_de, GRUPOS};
use crate::estado::{boton_icono, editar_valor, pintar_boton, seccion, Cx};
use crate::iconos::iconos;
use crate::tema;
use egui::{Align2, Area, Color32, Frame, Id, Order, Pos2, Rect, Sense, Stroke, Ui, Vec2};
use pegcraft_ui_contract::{ControlKind, PropertyValue, UiCommand};

const LADO: f32 = 32.0;
/// Lado minimo de un boton de la barra cuando la ventana es baja (por debajo se desplaza con la rueda).
const LADO_MIN: f32 = 22.0;
const PULSACION_LARGA: f64 = 0.45;

/// Variante que muestra el boton principal de un grupo: la ultima usada o la primera.
pub fn variante_de<'a>(cx: &'a Cx, grupo_id: &str, por_omision: &'a str) -> &'a str {
    cx.s.active_tool.last_variant_per_group.get(grupo_id).map(|s| s.as_str()).unwrap_or(por_omision)
}

pub fn barra(ui: &mut Ui, cx: &mut Cx) {
    let activa = cx.s.active_tool.tool.clone();
    let grupo_activo = grupo_de(&activa).map(|g| g.id);
    // el alto del panel se mide fuera del area de desplazamiento, donde el alto disponible no tiene limite
    let alto_panel = ui.available_height();
    // una sola columna de ancho fijo; si no cabe en alto, se desplaza
    // la barra de desplazamiento queda oculta (rueda del raton): si no, tapa la esquina de los botones
    egui::ScrollArea::vertical().auto_shrink([true, false]).scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden).show(ui, |ui| {
        ui.vertical_centered(|ui| {
            ui.spacing_mut().item_spacing = Vec2::splat(3.0);
            // en una ventana baja los botones se achican hasta que caben todos (16 grupos y el papel cebolla)
            let n = GRUPOS.len() as f32 + 1.0;
            let lado = ((alto_panel - (n - 1.0) * 3.0 - 2.0) / n).clamp(LADO_MIN, LADO);
            for g in GRUPOS.iter() {
                let var = variante_de(cx, g.id, g.herramientas[0].id).to_string();
                let (rect, r) = ui.allocate_exact_size(Vec2::splat(lado), Sense::click());
                let marcado = grupo_activo == Some(g.id);
                pintar_boton(ui, &r, rect, &var, marcado);
                crate::estado::registrar(format!("grupo:{}", g.id), rect);
                let con_variantes = g.herramientas.len() > 1;
                let esq = Rect::from_min_max(rect.right_bottom() - Vec2::splat(11.0), rect.right_bottom());
                if con_variantes {
                    // triangulo pequeno en la esquina inferior derecha
                    let p = rect.right_bottom();
                    ui.painter().add(egui::Shape::convex_polygon(
                        vec![p - Vec2::new(8.0, 2.0), p - Vec2::new(2.0, 2.0), p - Vec2::new(2.0, 8.0)],
                        tema::TEXTO_TENUE,
                        Stroke::NONE,
                    ));
                }
                let nombre = crate::catalogo::herramienta(&var).map(|h| h.nombre).unwrap_or(&var);
                let atajo = crate::catalogo::herramienta(&var).map(atajo_texto).unwrap_or_default();
                let r = r.on_hover_text(format!("{nombre} ({atajo})"));
                let pos = r.interact_pointer_pos();
                if r.clicked() {
                    let en_esquina = pos.map(|p| esq.contains(p)).unwrap_or(false);
                    if con_variantes && en_esquina {
                        cx.st.flyout = Some(g.id);
                    } else {
                        cx.cmd(UiCommand::SelectTool(var.clone()));
                    }
                }
                if con_variantes {
                    if r.secondary_clicked() {
                        cx.st.flyout = Some(g.id);
                    }
                    // pulsacion larga
                    if r.is_pointer_button_down_on() {
                        let t0 = ui.input(|i| i.pointer.press_start_time());
                        let ahora = ui.input(|i| i.time);
                        if let Some(t0) = t0 {
                            if ahora - t0 > PULSACION_LARGA && cx.st.flyout.is_none() {
                                cx.st.flyout = Some(g.id);
                            }
                        }
                        ui.ctx().request_repaint();
                    }
                }
                if cx.st.flyout == Some(g.id) {
                    flyout(ui, cx, g.id, rect);
                }
            }
            let cebolla = cx.s.viewport.view_toggles.onion_skin;
            if boton_icono(ui, "onion", lado, cebolla, "Papel cebolla").clicked() {
                cx.cmd(UiCommand::SetViewportToggle { key: "onion_skin".into(), value: !cebolla });
            }
        });
    });
}

fn flyout(ui: &mut Ui, cx: &mut Cx, grupo_id: &'static str, ancla: Rect) {
    let g = GRUPOS.iter().find(|g| g.id == grupo_id).unwrap();
    let activa = cx.s.active_tool.tool.clone();
    let area = Area::new(Id::unique(("flyout", grupo_id))).order(Order::Foreground).fixed_pos(Pos2::new(ancla.right() + 4.0, ancla.top()));
    let r = area.show(ui.ctx(), |ui| {
        Frame::popup(ui.style()).show(ui, |ui| {
            ui.set_min_width(240.0);
            for t in g.herramientas {
                let (rect, resp) = ui.allocate_exact_size(Vec2::new(240.0, 26.0), Sense::click());
                if resp.hovered() || t.id == activa {
                    ui.painter().rect_filled(rect, 3.0, if t.id == activa { tema::ACENTO.gamma_multiply(0.4) } else { tema::PANEL_ALTO });
                }
                iconos().pintar(ui.painter(), Rect::from_min_size(rect.min + Vec2::new(4.0, 3.0), Vec2::splat(20.0)), t.id, tema::TEXTO);
                ui.painter().text(rect.min + Vec2::new(32.0, 13.0), Align2::LEFT_CENTER, t.nombre, egui::FontId::proportional(13.0), tema::TEXTO);
                ui.painter().text(rect.right_center() - Vec2::new(6.0, 0.0), Align2::RIGHT_CENTER, atajo_texto(t), egui::FontId::monospace(11.0), tema::TEXTO_TENUE);
                crate::estado::registrar(format!("flyout:{}", t.id), rect);
                if resp.clicked() {
                    cx.cmd(UiCommand::SelectTool(t.id.to_string()));
                    cx.st.flyout = None;
                }
            }
        });
    });
    // cierra al hacer clic fuera
    if ui.input(|i| i.pointer.any_pressed()) && !r.response.rect.expand(2.0).contains(ui.input(|i| i.pointer.interact_pos().unwrap_or_default())) && !ancla.contains(ui.input(|i| i.pointer.interact_pos().unwrap_or_default())) {
        cx.st.flyout = None;
    }
    if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
        cx.st.flyout = None;
    }
}

pub fn propiedades(ui: &mut Ui, cx: &mut Cx) {
    let sch = cx.s.tool_properties.clone();
    let nombre = crate::catalogo::herramienta(&sch.tool).map(|h| h.nombre).unwrap_or(&sch.tool);
    ui.horizontal(|ui| {
        iconos().pintar(ui.painter(), Rect::from_min_size(ui.cursor().min, Vec2::splat(18.0)), &sch.tool, tema::TEXTO);
        ui.add_space(22.0);
        ui.strong(nombre);
    });
    ui.separator();
    // barra de conmutadores por icono
    let (toggles, resto): (Vec<_>, Vec<_>) = sch.controls.iter().partition(|c| matches!(c.kind, ControlKind::Toggle));
    if !toggles.is_empty() {
        ui.horizontal_wrapped(|ui| {
            for c in &toggles {
                if let PropertyValue::Bool(b) = c.value {
                    let clic = if iconos().existe(&c.key) {
                        boton_icono(ui, c.key.as_str(), 26.0, b, &c.label).clicked()
                    } else {
                        // sin icono propio, uno generico no distingue un conmutador de otro: el boton lleva su nombre
                        let r = ui.add(egui::Button::selectable(b, c.label.as_str()).min_size(Vec2::new(0.0, 26.0)));
                        crate::estado::registrar(format!("btn:{}", c.label), r.rect);
                        r.clicked()
                    };
                    if clic {
                        cx.cmd(UiCommand::SetToolProperty { key: c.key.clone(), value: PropertyValue::Bool(!b) });
                    }
                }
            }
        });
        ui.add_space(4.0);
    }
    egui::Grid::new("props_herramienta").num_columns(2).spacing([8.0, 6.0]).show(ui, |ui| {
        for c in resto {
            ui.label(&c.label);
            if let Some((v, _)) = editar_valor(ui, &c.kind, &c.value) {
                cx.cmd(UiCommand::SetToolProperty { key: c.key.clone(), value: v });
            }
            ui.end_row();
        }
    });
    if sch.controls.is_empty() {
        seccion(ui, "Sin propiedades");
    }
    let _ = Color32::WHITE;
}
