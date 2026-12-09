//! Paneles contextuales: sustituciones, color, controlador maestro, vista de dibujo, vista cenital, registro y consola.

use crate::estado::{boton_icono, seccion, Cx};
use crate::tema;
use egui::{Align2, Color32, FontId, Id, Pos2, Rect, Sense, Shape, Stroke, StrokeKind, TextureOptions, Ui, Vec2};
use pegcraft_ui_contract::{ControllerKind, LogLevel, PropertyValue, SwatchKind, UiCommand};

fn contiene(a: &str, b: &str) -> bool {
    a.to_lowercase().contains(&b.to_lowercase())
}

/// Boton de menu de vista (la "hamburguesa" a la izquierda de cada panel). Devuelve la opcion elegida.
fn menu_vista(ui: &mut Ui, opciones: &[&str]) -> Option<usize> {
    let r = boton_icono(ui, "menu", 20.0, false, "Opciones de vista");
    let mut elegido = None;
    egui::Popup::menu(&r).show(|ui| {
        for (i, o) in opciones.iter().enumerate() {
            if ui.button(*o).clicked() {
                elegido = Some(i);
            }
        }
    });
    elegido
}

pub fn sustituciones(ui: &mut Ui, cx: &mut Cx) {
    let Some(ctxs) = cx.s.substitutions.clone() else {
        seccion(ui, "La seleccion no tiene dibujos intercambiables");
        return;
    };
    ui.horizontal(|ui| {
        ui.strong(&ctxs.element_name);
        ui.label(egui::RichText::new(format!("activo: {}", ctxs.active_drawing)).color(tema::TEXTO_TENUE));
    });
    ui.add(egui::TextEdit::singleline(&mut cx.st.subs_busqueda).hint_text("Buscar dibujo"));
    let busq = cx.st.subs_busqueda.clone();
    let frame = cx.s.scene_meta.current_frame;
    egui::ScrollArea::vertical().show(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            for v in ctxs.variants.iter().filter(|v| busq.is_empty() || contiene(&v.name, &busq)) {
                let activo = v.name == ctxs.active_drawing;
                let tex = cx.st.textura(ui.ctx(), &format!("sub/{}/{}", ctxs.element_id, v.name), &v.image, TextureOptions::NEAREST);
                let (rect, r) = ui.allocate_exact_size(Vec2::new(86.0, 74.0), Sense::click());
                ui.painter().rect_filled(rect, 3.0, tema::PANEL_ALTO);
                let img = Rect::from_min_size(rect.min + Vec2::new(3.0, 3.0), Vec2::new(80.0, 52.0));
                ui.painter().image(tex, img, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
                ui.painter().text(rect.center_bottom() - Vec2::new(0.0, 8.0), Align2::CENTER_CENTER, &v.name, FontId::proportional(10.5), tema::TEXTO);
                if activo {
                    ui.painter().rect_stroke(rect, 3.0, Stroke::new(2.0, tema::ACENTO), StrokeKind::Inside);
                } else if r.hovered() {
                    ui.painter().rect_stroke(rect, 3.0, Stroke::new(1.0, tema::TEXTO_TENUE), StrokeKind::Inside);
                }
                if r.clicked() && !activo {
                    cx.cmd(UiCommand::SetDrawingSubstitution { element_id: ctxs.element_id.clone(), frame, drawing_name: v.name.clone() });
                }
            }
        });
    });
}

pub fn color(ui: &mut Ui, cx: &mut Cx) {
    let pal = cx.s.palettes.clone();
    ui.horizontal(|ui| {
        if let Some(i) = menu_vista(ui, &["Paletas", "Colores"]) {
            cx.st.color_vista = i as u8;
        }
        ui.label(egui::RichText::new(if cx.st.color_vista == 0 { "Paletas" } else { "Colores" }).color(tema::TEXTO_TENUE).small());
        if cx.st.color_vista == 0 {
            egui::ComboBox::from_id_salt("paleta").selected_text(pal.palettes.iter().find(|p| p.id == pal.active_palette).map(|p| p.name.as_str()).unwrap_or("-")).show_ui(ui, |ui| {
                for p in &pal.palettes {
                    if ui.selectable_label(p.id == pal.active_palette, &p.name).clicked() {
                        if let Some(sw) = pal.swatches.first() {
                            cx.cmd(UiCommand::SelectSwatch { palette_id: p.id.clone(), swatch_id: sw.id.clone() });
                        }
                    }
                }
            });
        }
    });
    ui.separator();
    let alto = ui.available_height();
    let ancho_panel = ui.available_width();
    if ancho_panel < ANCHO_LADO_A_LADO {
        // panel angosto: la lista y el selector se apilan, cada uno con todo el ancho (lado a lado el selector se recortaba)
        egui::ScrollArea::vertical().id_salt("color_apilado").auto_shrink([false, false]).show(ui, |ui| {
            lista_muestras(ui, cx, &pal, ancho_panel - 14.0, 132.0);
            ui.separator();
            detalle_muestra(ui, cx, &pal, ancho_panel - 14.0);
        });
        return;
    }
    // ancho: la lista de muestras y el selector se reparten el ancho del panel
    let ancho_lista = (ancho_panel * 0.42).clamp(110.0, 210.0);
    let ancho_selector = (ancho_panel - ancho_lista - 24.0).max(60.0);
    ui.horizontal_top(|ui| {
        ui.allocate_ui_with_layout(Vec2::new(ancho_lista, alto), egui::Layout::top_down(egui::Align::LEFT), |ui| {
            ui.set_width(ancho_lista);
            lista_muestras(ui, cx, &pal, ancho_lista, f32::INFINITY);
        });
        ui.separator();
        ui.vertical(|ui| detalle_muestra(ui, cx, &pal, ancho_selector));
    });
}

/// Por debajo de este ancho el panel de color apila la lista y el selector en vez de ponerlos lado a lado.
pub const ANCHO_LADO_A_LADO: f32 = 420.0;

/// Lista de muestras de la paleta activa, de `ancho` y con a lo sumo `alto_max` de alto (desplazable).
fn lista_muestras(ui: &mut Ui, cx: &mut Cx, pal: &pegcraft_ui_contract::PaletteState, ancho: f32, alto_max: f32) {
    egui::ScrollArea::vertical().id_salt("muestras").max_height(alto_max).show(ui, |ui| {
        for sw in &pal.swatches {
            let sel = pal.selected_swatch.as_deref() == Some(sw.id.as_str());
            let (rect, r) = ui.allocate_exact_size(Vec2::new(ancho - 10.0, 34.0), Sense::click());
            if sel {
                ui.painter().rect_filled(rect, 3.0, tema::ACENTO.gamma_multiply(0.35));
            } else if r.hovered() {
                ui.painter().rect_filled(rect, 3.0, tema::PANEL_ALTO);
            }
            let chip = Rect::from_min_size(rect.min + Vec2::new(4.0, 5.0), Vec2::new(30.0, 24.0));
            pintar_muestra(ui, chip, sw);
            let tipo = match sw.kind {
                SwatchKind::Solid => "solido",
                SwatchKind::Gradient => "degradado",
                SwatchKind::Texture => "textura",
            };
            ui.painter().text(rect.min + Vec2::new(42.0, 10.0), Align2::LEFT_CENTER, &sw.name, FontId::proportional(12.0), tema::TEXTO);
            ui.painter().text(rect.min + Vec2::new(42.0, 24.0), Align2::LEFT_CENTER, format!("{tipo} - {}", sw.id), FontId::monospace(9.5), tema::TEXTO_TENUE);
            if r.clicked() {
                cx.cmd(UiCommand::SelectSwatch { palette_id: pal.active_palette.clone(), swatch_id: sw.id.clone() });
            }
        }
    });
}

/// Nombre, selector de color y paradas de la muestra elegida, en `ancho` px.
fn detalle_muestra(ui: &mut Ui, cx: &mut Cx, pal: &pegcraft_ui_contract::PaletteState, ancho: f32) {
    let Some(sw) = pal.selected_swatch.as_ref().and_then(|id| pal.swatches.iter().find(|s| &s.id == id)) else {
        seccion(ui, "Selecciona una muestra");
        return;
    };
    ui.strong(&sw.name);
    let mut c = Color32::from_rgba_unmultiplied(sw.rgba[0], sw.rgba[1], sw.rgba[2], sw.rgba[3]);
    // el selector tiene un ancho propio (~250 px): si ni asi cabe, se desplaza en horizontal en vez de salirse
    ui.spacing_mut().slider_width = (ancho - 40.0).clamp(40.0, 200.0);
    if ancho < 270.0 {
        // la fila U8 / R / G / B del selector mide ~250 px con los margenes de siempre: se compactan para que quepa
        ui.spacing_mut().interact_size.x = 30.0;
        ui.spacing_mut().item_spacing.x = 3.0;
        ui.spacing_mut().button_padding.x = 3.0;
    }
    let salida = egui::ScrollArea::horizontal().id_salt("selector_color").max_width(ancho).auto_shrink([true, true]).show(ui, |ui| {
        egui::color_picker::color_picker_color32(ui, &mut c, egui::color_picker::Alpha::OnlyBlend)
    });
    crate::estado::registrar("selector_color", salida.inner_rect);
    crate::estado::registrar("selector_color_contenido", Rect::from_min_size(salida.inner_rect.min, salida.content_size));
    if salida.inner {
        let [r, g, b, a] = c.to_srgba_unmultiplied();
        let mk = |commit: bool| UiCommand::UpdateSwatchRgba { palette_id: pal.active_palette.clone(), swatch_id: sw.id.clone(), rgba: [r, g, b, a], commit };
        cx.borrador(mk(false), mk(true));
    }
    if !sw.stops.is_empty() {
        seccion(ui, "Paradas");
        let (rect, _) = ui.allocate_exact_size(Vec2::new(200.0_f32.min(ancho), 16.0), Sense::hover());
        for (i, s) in sw.stops.iter().enumerate() {
            let x0 = rect.left() + rect.width() * s.position;
            let x1 = sw.stops.get(i + 1).map(|q| rect.left() + rect.width() * q.position).unwrap_or(rect.right());
            ui.painter().rect_filled(Rect::from_x_y_ranges(x0..=x1, rect.y_range()), 0.0, tema::rgba(s.rgba));
        }
        ui.label(egui::RichText::new(format!("{} paradas (solo lectura en el contrato)", sw.stops.len())).color(tema::TEXTO_TENUE).small());
    }
}

fn pintar_muestra(ui: &Ui, r: Rect, sw: &pegcraft_ui_contract::ColorSwatch) {
    let p = ui.painter();
    match sw.kind {
        SwatchKind::Solid => {
            p.rect_filled(r, 2.0, tema::rgba(sw.rgba));
        }
        SwatchKind::Gradient => {
            let (a, b) = (sw.stops.first().map(|s| s.rgba).unwrap_or(sw.rgba), sw.stops.last().map(|s| s.rgba).unwrap_or(sw.rgba));
            let n = 12;
            for i in 0..n {
                let t = i as f32 / (n - 1) as f32;
                let c: Vec<u8> = (0..4).map(|k| (a[k] as f32 + (b[k] as f32 - a[k] as f32) * t) as u8).collect();
                let x0 = r.left() + r.width() * i as f32 / n as f32;
                p.rect_filled(Rect::from_x_y_ranges(x0..=x0 + r.width() / n as f32 + 0.5, r.y_range()), 0.0, tema::rgba([c[0], c[1], c[2], c[3]]));
            }
        }
        SwatchKind::Texture => {
            let (a, b) = (sw.stops.first().map(|s| s.rgba).unwrap_or(sw.rgba), sw.stops.get(1).map(|s| s.rgba).unwrap_or(sw.rgba));
            for i in 0..5 {
                for j in 0..3 {
                    let col = if (i + j) % 2 == 0 { a } else { b };
                    let (w, h) = (r.width() / 5.0, r.height() / 3.0);
                    p.rect_filled(Rect::from_min_size(r.min + Vec2::new(i as f32 * w, j as f32 * h), Vec2::new(w, h)), 0.0, tema::rgba(col));
                }
            }
        }
    }
    p.rect_stroke(r, 2.0, Stroke::new(1.0, Color32::from_white_alpha(60)), StrokeKind::Inside);
}

pub fn controladores(ui: &mut Ui, cx: &mut Cx) {
    let lista = cx.s.controllers.clone();
    ui.add(egui::TextEdit::singleline(&mut cx.st.ctrl_filtro).hint_text("Filtrar controladores"));
    let filtro = cx.st.ctrl_filtro.clone();
    egui::ScrollArea::vertical().show(ui, |ui| {
        let mut ultimo = String::new();
        for c in lista.iter().filter(|c| filtro.is_empty() || contiene(&c.label, &filtro) || contiene(&c.path, &filtro)) {
            let grupo = c.path.rsplit_once('/').map(|(g, _)| g.to_string()).unwrap_or_default();
            if grupo != ultimo {
                seccion(ui, &grupo);
                ultimo = grupo;
            }
            ui.horizontal(|ui| {
                ui.label(&c.label);
                match (&c.kind, &c.value) {
                    (ControllerKind::Slider { min, max }, PropertyValue::Float(v)) => {
                        let mut x = *v;
                        if ui.add(egui::Slider::new(&mut x, *min..=*max)).changed() {
                            cx.cmd(UiCommand::TriggerController { id: c.id.clone(), value: PropertyValue::Float(x) });
                        }
                    }
                    (ControllerKind::Toggle, PropertyValue::Bool(b)) => {
                        let mut x = *b;
                        if ui.checkbox(&mut x, "").changed() {
                            cx.cmd(UiCommand::TriggerController { id: c.id.clone(), value: PropertyValue::Bool(x) });
                        }
                    }
                    (ControllerKind::ActionButton, _) => {
                        if ui.button("Disparar").clicked() {
                            cx.cmd(UiCommand::TriggerController { id: c.id.clone(), value: PropertyValue::Bool(true) });
                        }
                    }
                    (ControllerKind::Point2D { min, max }, PropertyValue::Point(pv)) => {
                        let (rect, r) = ui.allocate_exact_size(Vec2::new(110.0, 80.0), Sense::click_and_drag());
                        ui.painter().rect_filled(rect, 3.0, Color32::from_rgb(0x19, 0x1b, 0x1f));
                        ui.painter().rect_stroke(rect, 3.0, Stroke::new(1.0, tema::TEXTO_TENUE), StrokeKind::Inside);
                        let fx = (pv[0] - min[0]) / (max[0] - min[0]).max(1e-6);
                        let fy = (pv[1] - min[1]) / (max[1] - min[1]).max(1e-6);
                        let punto = Pos2::new(rect.left() + rect.width() * fx.clamp(0.0, 1.0), rect.bottom() - rect.height() * fy.clamp(0.0, 1.0));
                        ui.painter().circle_filled(punto, 5.0, tema::ACENTO);
                        if r.dragged() || r.clicked() {
                            if let Some(p) = r.interact_pointer_pos() {
                                let nx = ((p.x - rect.left()) / rect.width()).clamp(0.0, 1.0);
                                let ny = ((rect.bottom() - p.y) / rect.height()).clamp(0.0, 1.0);
                                cx.cmd(UiCommand::TriggerController { id: c.id.clone(), value: PropertyValue::Point([min[0] + nx * (max[0] - min[0]), min[1] + ny * (max[1] - min[1])]) });
                            }
                        }
                    }
                    _ => {
                        ui.label(format!("{:?}", c.value));
                    }
                }
            });
        }
        if lista.is_empty() {
            seccion(ui, "Sin controladores");
        }
    });
}

pub fn vista_dibujo(ui: &mut Ui, cx: &mut Cx) {
    let avail = ui.available_size();
    let (rect, _) = ui.allocate_exact_size(avail, Sense::hover());
    ui.painter().rect_filled(rect, 0.0, Color32::from_rgb(0xec, 0xec, 0xe6));
    let Some(s) = cx.s.substitutions.clone() else {
        ui.painter().text(rect.center(), Align2::CENTER_CENTER, "Selecciona una pieza para ver su dibujo", FontId::proportional(13.0), Color32::from_gray(90));
        return;
    };
    let Some(v) = s.variants.iter().find(|v| v.name == s.active_drawing).or(s.variants.first()) else { return };
    let tex = cx.st.textura(ui.ctx(), &format!("dv/{}/{}", s.element_id, v.name), &v.image, TextureOptions::NEAREST);
    let (w, h) = (v.image.width as f32, v.image.height as f32);
    let k = ((rect.width() - 20.0) / w).min((rect.height() - 40.0) / h).max(0.1);
    let r = Rect::from_center_size(rect.center(), Vec2::new(w, h) * k);
    ui.painter().image(tex, r, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
    ui.painter().rect_stroke(r, 0.0, Stroke::new(1.0, Color32::from_gray(150)), StrokeKind::Outside);
    ui.painter().text(rect.center_bottom() - Vec2::new(0.0, 12.0), Align2::CENTER_CENTER, format!("{}  -  {}", s.element_name, v.name), FontId::proportional(12.0), Color32::from_gray(60));
}

/// Vista cenital esquematica. El contrato no entrega Z de las capas: los planos usan el orden de la linea de tiempo.
pub fn vista_cenital(ui: &mut Ui, cx: &mut Cx) {
    let capas = cx.s.timeline.layers.clone();
    let avail = ui.available_size();
    let (rect, _) = ui.allocate_exact_size(avail, Sense::hover());
    let p = ui.painter_at(rect);
    p.rect_filled(rect, 0.0, Color32::from_rgb(0x19, 0x1b, 0x1f));
    let cam = Pos2::new(rect.center().x, rect.bottom() - 26.0);
    let ancho_cono = rect.width() * 0.42;
    let alto_cono = rect.height() - 60.0;
    p.add(Shape::convex_polygon(vec![cam, Pos2::new(cam.x - ancho_cono, cam.y - alto_cono), Pos2::new(cam.x + ancho_cono, cam.y - alto_cono)], tema::ACENTO.gamma_multiply(0.12), Stroke::new(1.0, tema::ACENTO.gamma_multiply(0.6))));
    p.rect_filled(Rect::from_center_size(cam, Vec2::new(26.0, 14.0)), 3.0, tema::TEXTO);
    p.text(cam + Vec2::new(0.0, 14.0), Align2::CENTER_TOP, "camara", FontId::proportional(10.0), tema::TEXTO_TENUE);
    let n = capas.len().max(1);
    let sel = cx.s.selection.selected_layer.clone();
    for (i, l) in capas.iter().enumerate() {
        let t = (i as f32 + 0.5) / n as f32;
        let y = cam.y - 22.0 - t * (alto_cono - 30.0);
        let semi = ancho_cono * (cam.y - y) / alto_cono * 0.8;
        let col = Color32::from_rgb(l.color_tag[0], l.color_tag[1], l.color_tag[2]);
        let r = Rect::from_center_size(Pos2::new(cam.x, y), Vec2::new(semi * 1.6, 7.0));
        p.rect_filled(r, 2.0, if l.visible { col } else { col.gamma_multiply(0.25) });
        if sel.as_deref() == Some(l.id.as_str()) {
            p.rect_stroke(r.expand(2.0), 2.0, Stroke::new(1.5, Color32::WHITE), StrokeKind::Outside);
        }
        p.text(Pos2::new(r.right() + 8.0, y), Align2::LEFT_CENTER, &l.name, FontId::proportional(10.5), tema::TEXTO);
    }
    p.text(rect.left_top() + Vec2::new(8.0, 6.0), Align2::LEFT_TOP, "Z: orden de capas (el contrato no entrega profundidad)", FontId::proportional(10.0), tema::TEXTO_TENUE);
}

pub fn registro(ui: &mut Ui, cx: &mut Cx) {
    ui.horizontal(|ui| {
        for (i, (n, c)) in [("Info", tema::TEXTO), ("Aviso", tema::AMARILLO), ("Error", tema::CABEZAL)].iter().enumerate() {
            let mut v = cx.st.log_niveles[i];
            if ui.checkbox(&mut v, egui::RichText::new(*n).color(*c)).changed() {
                cx.st.log_niveles[i] = v;
            }
        }
        ui.separator();
        ui.label(egui::RichText::new(&cx.s.messages.extension_status).color(tema::TEXTO_TENUE).small());
    });
    ui.separator();
    egui::ScrollArea::vertical().stick_to_bottom(true).auto_shrink([false, false]).show(ui, |ui| {
        for e in &cx.s.messages.log {
            let (i, col) = match e.level {
                LogLevel::Info => (0, tema::TEXTO),
                LogLevel::Warning => (1, tema::AMARILLO),
                LogLevel::Error => (2, tema::CABEZAL),
            };
            if !cx.st.log_niveles[i] {
                continue;
            }
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new(format!("{:>4}", e.timestamp)).monospace().color(tema::TEXTO_TENUE));
                ui.label(egui::RichText::new(&e.text).color(col));
            });
        }
        // los comandos que el motor rechazo (la barra de estado solo muestra el ultimo unos segundos)
        if cx.st.log_niveles[2] {
            for (i, m) in cx.st.rechazos_log.iter().enumerate() {
                let ultima = m.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or(m.as_str());
                let fila = ui.horizontal(|ui| {
                    ui.label(egui::RichText::new("   !").monospace().color(tema::TEXTO_TENUE));
                    ui.add(egui::Label::new(egui::RichText::new(format!("Rechazado: {ultima}")).color(tema::CABEZAL)).truncate()).on_hover_text(m.as_str());
                });
                crate::estado::registrar(format!("registro:rechazo:{i}"), fila.response.rect);
            }
        }
    });
}

pub fn consola(ui: &mut Ui, cx: &mut Cx) {
    ui.horizontal(|ui| {
        if boton_icono(ui, "play", 22.0, false, "Ejecutar (Ctrl+Intro)").clicked() {
            ejecutar(cx);
        }
        if ui.button("Ping de extension").clicked() {
            cx.cmd(UiCommand::CustomAction("ext.ping".into()));
        }
        if ui.button("Reiniciar extension").clicked() {
            cx.cmd(UiCommand::CustomAction("ext.reset".into()));
        }
        ui.label(egui::RichText::new(&cx.s.messages.extension_status).color(tema::TEXTO_TENUE).small());
    });
    let alto = (ui.available_height() * 0.55).max(60.0);
    let r = ui.add_sized([ui.available_width(), alto], egui::TextEdit::multiline(&mut cx.st.consola).code_editor().hint_text("Un comando por linea"));
    if r.has_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter) && i.modifiers.command) {
        ejecutar(cx);
    }
    ui.separator();
    seccion(ui, "Historial");
    egui::ScrollArea::vertical().id_salt("hist").stick_to_bottom(true).show(ui, |ui| {
        for h in &cx.st.consola_hist {
            ui.label(egui::RichText::new(format!("> {h}")).monospace().color(tema::TEXTO_TENUE));
        }
    });
    let _ = Id::unique(0);
}

fn ejecutar(cx: &mut Cx) {
    let t = cx.st.consola.trim().to_string();
    if t.is_empty() {
        return;
    }
    for l in t.lines() {
        cx.st.consola_hist.push(l.to_string());
    }
    cx.cmd(UiCommand::RunConsoleScript(t));
    cx.st.consola.clear();
}
