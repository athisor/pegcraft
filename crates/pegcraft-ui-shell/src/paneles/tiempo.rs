//! Linea de tiempo / dope sheet, carta de rodaje (xsheet) y editor de curvas.

use crate::estado::{boton_icono, Cx};
use crate::tema;
use egui::{Align2, Color32, FontId, Id, Pos2, Rect, Sense, Shape, Stroke, StrokeKind, Ui, Vec2};
use pegcraft_ui_contract::{CurveHandles, KeyInterp, PlaybackState, UiCommand};

const ALTO_FILA: f32 = 20.0;
const ANCHO_ARBOL: f32 = 190.0;

pub fn transporte(ui: &mut Ui, cx: &mut Cx) {
    let m = cx.s.scene_meta.clone();
    ui.horizontal(|ui| {
        for (icono, ayuda, cmd) in [("first", "Inicio", UiCommand::JumpStart), ("prev", "Cuadro anterior", UiCommand::StepFrame(-1))] {
            if boton_icono(ui, icono, 22.0, false, ayuda).clicked() {
                cx.cmd(cmd);
            }
        }
        let jugando = m.playback_state != PlaybackState::Stopped;
        if boton_icono(ui, if jugando { "pause" } else { "play" }, 22.0, jugando, if jugando { "Pausa" } else { "Reproducir" }).clicked() {
            cx.cmd(UiCommand::PlayToggle);
        }
        for (icono, ayuda, cmd) in [("next", "Cuadro siguiente", UiCommand::StepFrame(1)), ("last", "Fin", UiCommand::JumpEnd)] {
            if boton_icono(ui, icono, 22.0, false, ayuda).clicked() {
                cx.cmd(cmd);
            }
        }
        if boton_icono(ui, "loop", 22.0, m.playback_state == PlaybackState::Looping, "Bucle").clicked() {
            cx.cmd(UiCommand::ToggleLoop);
        }
        ui.separator();
        ui.label("Cuadro");
        let mut f = m.current_frame;
        if ui.add(egui::DragValue::new(&mut f).range(m.start_frame..=m.stop_frame)).changed() {
            cx.cmd(UiCommand::SetFrame(f));
        }
        ui.label("Inicio");
        let mut a = m.start_frame;
        let r1 = ui.add(egui::DragValue::new(&mut a).range(1..=m.stop_frame));
        ui.label("Fin");
        let mut b = m.stop_frame;
        let r2 = ui.add(egui::DragValue::new(&mut b).range(m.start_frame..=9999));
        if r1.changed() || r2.changed() {
            cx.cmd(UiCommand::SetRange(a, b));
        }
        ui.label("FPS");
        let mut fps = m.fps;
        if ui.add(egui::DragValue::new(&mut fps).range(1.0..=120.0).speed(0.2)).changed() {
            cx.cmd(UiCommand::SetFps(fps));
        }
    });
}

/// Glifo de clave: cuadrado = Hold, circulo = Linear, rombo = Bezier.
pub fn glifo_clave(p: &egui::Painter, c: Pos2, interp: KeyInterp, color: Color32, r: f32) {
    match interp {
        KeyInterp::Hold => {
            p.rect_filled(Rect::from_center_size(c, Vec2::splat(r * 1.6)), 1.0, color);
        }
        KeyInterp::Linear => {
            p.circle_filled(c, r, color);
        }
        KeyInterp::Bezier => {
            p.add(Shape::convex_polygon(vec![c + Vec2::new(0.0, -r * 1.2), c + Vec2::new(r * 1.2, 0.0), c + Vec2::new(0.0, r * 1.2), c + Vec2::new(-r * 1.2, 0.0)], color, Stroke::NONE));
        }
    }
}

pub fn linea_de_tiempo(ui: &mut Ui, cx: &mut Cx) {
    transporte(ui, cx);
    let m = cx.s.scene_meta.clone();
    let capas = cx.s.timeline.layers.clone();
    let n_cuadros = (m.stop_frame + 1).saturating_sub(m.start_frame).max(1);
    // `ancho_cuadro` es el minimo: la regla llena el ancho del panel y solo se desplaza cuando no caben a ese ancho
    let cw = ((ui.available_width() - ANCHO_ARBOL - 14.0) / n_cuadros as f32).max(cx.st.ancho_cuadro);
    // filas visibles segun el arbol y los canales expandidos
    struct Fila {
        capa: usize,
        canal: Option<usize>,
    }
    let mut filas = Vec::new();
    for (i, l) in capas.iter().enumerate() {
        filas.push(Fila { capa: i, canal: None });
        let abierta = *cx.st.expandidas.get(&l.id).unwrap_or(&l.expanded);
        if abierta {
            for c in 0..l.channels.len() {
                filas.push(Fila { capa: i, canal: Some(c) });
            }
        }
    }
    let alto = ui.available_height();
    egui::ScrollArea::both().auto_shrink([false, false]).max_height(alto).show(ui, |ui| {
        let ancho_total = ANCHO_ARBOL + n_cuadros as f32 * cw + 12.0;
        let alto_total = ALTO_FILA * (filas.len() as f32 + 1.0) + 4.0;
        let (rect, _) = ui.allocate_exact_size(Vec2::new(ancho_total.max(ui.available_width()), alto_total), Sense::hover());
        let p = ui.painter_at(rect);
        let x0 = rect.left() + ANCHO_ARBOL;
        let fx = |f: u32| x0 + (f.saturating_sub(m.start_frame)) as f32 * cw;
        // regla
        let regla = Rect::from_min_size(Pos2::new(x0, rect.top()), Vec2::new(n_cuadros as f32 * cw, ALTO_FILA));
        p.rect_filled(Rect::from_min_size(rect.min, Vec2::new(rect.width(), ALTO_FILA)), 0.0, tema::PANEL_ALTO);
        for f in m.start_frame..=m.stop_frame {
            let x = fx(f);
            let marca = f % 5 == 0 || f == m.start_frame;
            p.line_segment([Pos2::new(x, regla.bottom() - if marca { 8.0 } else { 4.0 }), Pos2::new(x, regla.bottom())], Stroke::new(1.0, tema::TEXTO_TENUE));
            if marca && cw >= 8.0 {
                p.text(Pos2::new(x + 2.0, regla.top() + 1.0), Align2::LEFT_TOP, f.to_string(), FontId::monospace(9.5), tema::TEXTO_TENUE);
            }
        }
        // cabezal arrastrable (regla completa)
        crate::estado::registrar("regla", regla);
        let r = ui.interact(regla, Id::unique("regla_timeline"), Sense::click_and_drag());
        if r.clicked() || r.dragged() {
            if let Some(pos) = r.interact_pointer_pos() {
                let f = (((pos.x - x0) / cw).floor() as i64 + m.start_frame as i64).clamp(m.start_frame as i64, m.stop_frame as i64) as u32;
                if f != m.current_frame {
                    cx.cmd(UiCommand::SetFrame(f));
                }
            }
        }
        // filas
        for (k, fila) in filas.iter().enumerate() {
            let y = rect.top() + ALTO_FILA * (k as f32 + 1.0);
            let l = &capas[fila.capa];
            let fr = Rect::from_min_size(Pos2::new(rect.left(), y), Vec2::new(ancho_total, ALTO_FILA));
            if k % 2 == 1 {
                p.rect_filled(fr, 0.0, Color32::from_white_alpha(5));
            }
            let sangria = 6.0 + l.depth as f32 * 12.0;
            let seleccionada = cx.s.selection.selected_layer.as_deref() == Some(l.id.as_str());
            if seleccionada && fila.canal.is_none() {
                p.rect_filled(Rect::from_min_size(fr.min, Vec2::new(ANCHO_ARBOL, ALTO_FILA)), 0.0, tema::ACENTO.gamma_multiply(0.3));
            }
            match fila.canal {
                None => {
                    // expansor, ojo, candado, etiqueta de color y nombre
                    let abierta = *cx.st.expandidas.get(&l.id).unwrap_or(&l.expanded);
                    if !l.channels.is_empty() {
                        let b = ui.interact(Rect::from_min_size(Pos2::new(rect.left() + sangria - 4.0, y), Vec2::splat(ALTO_FILA)), Id::unique(("exp", &l.id)), Sense::click());
                        let c = b.rect.center();
                        let pts = if abierta { vec![c + Vec2::new(-4.0, -2.0), c + Vec2::new(4.0, -2.0), c + Vec2::new(0.0, 3.0)] } else { vec![c + Vec2::new(-2.0, -4.0), c + Vec2::new(-2.0, 4.0), c + Vec2::new(3.0, 0.0)] };
                        p.add(Shape::convex_polygon(pts, tema::TEXTO, Stroke::NONE));
                        if b.clicked() {
                            cx.st.expandidas.insert(l.id.clone(), !abierta);
                        }
                    }
                    let col = Color32::from_rgb(l.color_tag[0], l.color_tag[1], l.color_tag[2]);
                    p.rect_filled(Rect::from_min_size(Pos2::new(rect.left() + sangria + 12.0, y + 4.0), Vec2::new(4.0, ALTO_FILA - 8.0)), 1.0, col);
                    let nombre = ui.interact(Rect::from_min_size(Pos2::new(rect.left() + sangria + 18.0, y), Vec2::new(ANCHO_ARBOL - sangria - 60.0, ALTO_FILA)), Id::unique(("capa", &l.id)), Sense::click());
                    p.text(Pos2::new(rect.left() + sangria + 20.0, y + ALTO_FILA / 2.0), Align2::LEFT_CENTER, &l.name, FontId::proportional(12.0), if l.visible { tema::TEXTO } else { tema::TEXTO_TENUE });
                    if nombre.clicked() {
                        cx.cmd(UiCommand::SelectLayer(Some(l.id.clone())));
                    }
                    nombre.context_menu(|ui| {
                        let b = ui.add(egui::Button::new("Propiedades de capa...").shortcut_text("Mayus+E"));
                        crate::estado::registrar("menu:propiedades_capa", b.rect);
                        if b.clicked() {
                            cx.cmd(UiCommand::SelectLayer(Some(l.id.clone())));
                            cx.st.props_abierta = true;
                            ui.close();
                        }
                    });
                    let ojo = Rect::from_min_size(Pos2::new(rect.left() + ANCHO_ARBOL - 44.0, y + 1.0), Vec2::splat(ALTO_FILA - 2.0));
                    let cand = Rect::from_min_size(Pos2::new(rect.left() + ANCHO_ARBOL - 22.0, y + 1.0), Vec2::splat(ALTO_FILA - 2.0));
                    let ro = ui.interact(ojo, Id::unique(("ojo", &l.id)), Sense::click());
                    let rc = ui.interact(cand, Id::unique(("cand", &l.id)), Sense::click());
                    crate::iconos::iconos().pintar(&p, ojo.shrink(2.0), if l.visible { "eye" } else { "eye_off" }, if ro.hovered() { Color32::WHITE } else { tema::TEXTO });
                    crate::iconos::iconos().pintar(&p, cand.shrink(2.0), if l.locked { "lock" } else { "unlock" }, if rc.hovered() { Color32::WHITE } else { tema::TEXTO_TENUE });
                    if ro.clicked() {
                        cx.cmd(UiCommand::SetLayerVisibility { layer_id: l.id.clone(), visible: !l.visible });
                    }
                    if rc.clicked() {
                        cx.cmd(UiCommand::SetLayerLocked { layer_id: l.id.clone(), locked: !l.locked });
                    }
                    // exposiciones
                    for e in &l.exposures {
                        let r = Rect::from_min_size(Pos2::new(fx(e.start_frame), y + 3.0), Vec2::new(e.length as f32 * cw - 1.0, ALTO_FILA - 6.0));
                        p.rect_filled(r, 2.0, col.gamma_multiply(0.45));
                        p.rect_stroke(r, 2.0, Stroke::new(1.0, col), StrokeKind::Inside);
                        if r.width() > 22.0 {
                            p.with_clip_rect(r).text(r.left_center() + Vec2::new(3.0, 0.0), Align2::LEFT_CENTER, &e.drawing, FontId::proportional(10.0), tema::TEXTO);
                        }
                    }
                }
                Some(ci) => {
                    let canal = &l.channels[ci];
                    p.text(Pos2::new(rect.left() + sangria + 26.0, y + ALTO_FILA / 2.0), Align2::LEFT_CENTER, &canal.name, FontId::proportional(11.0), tema::TEXTO_TENUE);
                    let fila_r = Rect::from_min_size(Pos2::new(x0, y), Vec2::new(n_cuadros as f32 * cw, ALTO_FILA));
                    let rr = ui.interact(fila_r, Id::unique(("canal", &canal.id)), Sense::click());
                    if rr.double_clicked() {
                        if let Some(pos) = rr.interact_pointer_pos() {
                            let f = (((pos.x - x0) / cw).floor() as i64 + m.start_frame as i64).clamp(m.start_frame as i64, m.stop_frame as i64) as u32;
                            cx.cmd(UiCommand::InsertKeyframe { channel_id: canal.id.clone(), frame: f });
                        }
                    }
                    let (cid, ptr) = (canal.id.clone(), rr.hover_pos());
                    rr.context_menu(|ui| {
                        if let Some(pos) = ptr {
                            let f = (((pos.x - x0) / cw).floor() as i64 + m.start_frame as i64).clamp(m.start_frame as i64, m.stop_frame as i64) as u32;
                            if ui.button(format!("Insertar clave en {f}")).clicked() {
                                cx.cmd(UiCommand::InsertKeyframe { channel_id: cid.clone(), frame: f });
                                ui.close();
                            }
                            if ui.button(format!("Borrar clave en {f}")).clicked() {
                                cx.cmd(UiCommand::DeleteKeyframe { channel_id: cid.clone(), frame: f });
                                ui.close();
                            }
                        }
                    });
                    for k in &canal.keys {
                        glifo_clave(&p, Pos2::new(fx(k.frame) + cw / 2.0, y + ALTO_FILA / 2.0), k.interp, tema::AMARILLO, 4.0);
                    }
                }
            }
        }
        // rejilla vertical suave y cabezal rojo
        let xh = fx(m.current_frame);
        p.rect_filled(Rect::from_min_size(Pos2::new(xh, rect.top() + ALTO_FILA), Vec2::new(cw, rect.height() - ALTO_FILA)), 0.0, tema::CABEZAL.gamma_multiply(0.15));
        p.line_segment([Pos2::new(xh + cw / 2.0, rect.top()), Pos2::new(xh + cw / 2.0, rect.bottom())], Stroke::new(1.5, tema::CABEZAL));
        p.add(Shape::convex_polygon(vec![Pos2::new(xh, rect.top()), Pos2::new(xh + cw, rect.top()), Pos2::new(xh + cw / 2.0, rect.top() + 9.0)], tema::CABEZAL, Stroke::NONE));
    });
}

pub fn xsheet(ui: &mut Ui, cx: &mut Cx) {
    let cols = cx.s.xsheet.clone();
    let m = cx.s.scene_meta.clone();
    let vista = cx.st.xsheet_vista;
    ui.horizontal(|ui| {
        ui.label(egui::RichText::new(if vista == 0 { "Vista: columnas" } else { "Vista: exposicion" }).color(tema::TEXTO_TENUE).small());
    });
    let ancho_col = 82.0;
    let ancho_num = 34.0;
    egui::ScrollArea::both().auto_shrink([false, false]).show(ui, |ui| {
        let n = (m.stop_frame + 1).saturating_sub(m.start_frame) as usize;
        let (rect, _) = ui.allocate_exact_size(Vec2::new(ancho_num + ancho_col * cols.len() as f32, ALTO_FILA * (n as f32 + 1.0)), Sense::hover());
        let p = ui.painter_at(rect);
        p.rect_filled(Rect::from_min_size(rect.min, Vec2::new(rect.width(), ALTO_FILA)), 0.0, tema::PANEL_ALTO);
        for (ci, c) in cols.iter().enumerate() {
            p.text(Pos2::new(rect.left() + ancho_num + ancho_col * (ci as f32 + 0.5), rect.top() + ALTO_FILA / 2.0), Align2::CENTER_CENTER, &c.name, FontId::proportional(11.5), tema::TEXTO);
        }
        for i in 0..n {
            let f = m.start_frame + i as u32;
            let y = rect.top() + ALTO_FILA * (i as f32 + 1.0);
            if f == m.current_frame {
                p.rect_filled(Rect::from_min_size(Pos2::new(rect.left(), y), Vec2::new(rect.width(), ALTO_FILA)), 0.0, tema::CABEZAL.gamma_multiply(0.22));
            }
            p.text(Pos2::new(rect.left() + ancho_num - 6.0, y + ALTO_FILA / 2.0), Align2::RIGHT_CENTER, f.to_string(), FontId::monospace(10.5), tema::TEXTO_TENUE);
            for (ci, c) in cols.iter().enumerate() {
                let r = Rect::from_min_size(Pos2::new(rect.left() + ancho_num + ancho_col * ci as f32, y), Vec2::new(ancho_col, ALTO_FILA));
                let celda = c.cells.iter().find(|(cf, _)| *cf == f).map(|(_, d)| d.as_str());
                let previo = c.cells.iter().find(|(cf, _)| *cf + 1 == f).map(|(_, d)| d.as_str());
                let sel = cx.s.selection.selected_cells.iter().any(|(cc, cf)| *cc == c.id && *cf == f);
                if sel {
                    p.rect_filled(r, 0.0, tema::ACENTO.gamma_multiply(0.4));
                }
                p.rect_stroke(r, 0.0, Stroke::new(1.0, Color32::from_white_alpha(14)), StrokeKind::Inside);
                if let Some(d) = celda {
                    if previo == Some(d) {
                        p.line_segment([r.center_top() + Vec2::new(0.0, 2.0), r.center_bottom() - Vec2::new(0.0, 2.0)], Stroke::new(1.0, tema::TEXTO_TENUE));
                    } else {
                        p.text(r.center(), Align2::CENTER_CENTER, d, FontId::proportional(11.0), tema::TEXTO);
                    }
                }
                let rr = ui.interact(r, Id::unique(("celda", &c.id, f)), Sense::click());
                if rr.clicked() {
                    cx.cmd(UiCommand::SelectCells(vec![(c.id.clone(), f)]));
                    cx.cmd(UiCommand::SetFrame(f));
                }
                if rr.double_clicked() {
                    cx.st.celda_popup = Some((c.id.clone(), f));
                }
            }
        }
    });
    if let Some((col, f)) = cx.st.celda_popup.clone() {
        let mut abierto = true;
        let variantes: Vec<String> = cx.s.substitutions.as_ref().map(|s| s.variants.iter().map(|v| v.name.clone()).collect()).unwrap_or_default();
        egui::Window::new(format!("Cambiar dibujo ({col}, cuadro {f})")).open(&mut abierto).collapsible(false).show(ui.ctx(), |ui| {
            if variantes.is_empty() {
                ui.label("Selecciona primero la pieza para ver sus variantes.");
            }
            for v in &variantes {
                if ui.button(v).clicked() {
                    cx.cmd(UiCommand::SetDrawingSubstitution { element_id: col.clone(), frame: f, drawing_name: v.clone() });
                    cx.st.celda_popup = None;
                }
            }
        });
        if !abierto {
            cx.st.celda_popup = None;
        }
    }
}

pub fn curvas(ui: &mut Ui, cx: &mut Cx) {
    let curvas = cx.s.curves.clone();
    ui.horizontal_top(|ui| {
        ui.allocate_ui_with_layout(Vec2::new(150.0, ui.available_height()), egui::Layout::top_down(egui::Align::LEFT), |ui| {
            ui.set_width(150.0);
            egui::ScrollArea::vertical().id_salt("canales").show(ui, |ui| {
                let activo = curvas.active.as_ref().map(|a| a.channel_id.clone());
                for c in &curvas.channels {
                    if ui.selectable_label(activo.as_deref() == Some(c.id.as_str()), &c.name).clicked() {
                        // el contrato no tiene "elegir canal": se elige la capa dueña (id antes del punto)
                        if let Some((capa, _)) = c.id.split_once('.') {
                            cx.cmd(UiCommand::SelectLayer(Some(capa.to_string())));
                        }
                    }
                }
            });
        });
        ui.separator();
        let Some(act) = curvas.active.clone() else {
            ui.label("Sin curva activa");
            return;
        };
        let avail = ui.available_size();
        let (rect, _) = ui.allocate_exact_size(avail, Sense::hover());
        let p = ui.painter_at(rect);
        p.rect_filled(rect, 0.0, Color32::from_rgb(0x19, 0x1b, 0x1f));
        if act.points.is_empty() {
            return;
        }
        let m = cx.s.scene_meta.clone();
        let (vmin, vmax) = act.points.iter().fold((f32::MAX, f32::MIN), |(a, b), q| (a.min(q.value + q.handles.ly.min(q.handles.ry).min(0.0)), b.max(q.value + q.handles.ly.max(q.handles.ry).max(0.0))));
        let (vmin, vmax) = if (vmax - vmin).abs() < 1e-3 { (vmin - 1.0, vmax + 1.0) } else { (vmin - (vmax - vmin) * 0.1, vmax + (vmax - vmin) * 0.1) };
        let inner = rect.shrink2(Vec2::new(24.0, 14.0));
        let span_f = (m.stop_frame.saturating_sub(m.start_frame)).max(1) as f32;
        let ax = |f: f32| inner.left() + (f - m.start_frame as f32) / span_f * inner.width();
        let ay = |v: f32| inner.bottom() - (v - vmin) / (vmax - vmin) * inner.height();
        // rejilla
        for f in (m.start_frame..=m.stop_frame).step_by(4) {
            p.line_segment([Pos2::new(ax(f as f32), inner.top()), Pos2::new(ax(f as f32), inner.bottom())], Stroke::new(1.0, Color32::from_white_alpha(14)));
            p.text(Pos2::new(ax(f as f32), inner.bottom() + 2.0), Align2::CENTER_TOP, f.to_string(), FontId::monospace(9.0), tema::TEXTO_TENUE);
        }
        for k in 0..=4 {
            let v = vmin + (vmax - vmin) * k as f32 / 4.0;
            p.line_segment([Pos2::new(inner.left(), ay(v)), Pos2::new(inner.right(), ay(v))], Stroke::new(1.0, Color32::from_white_alpha(14)));
            p.text(Pos2::new(inner.left() - 3.0, ay(v)), Align2::RIGHT_CENTER, format!("{v:.0}"), FontId::monospace(9.0), tema::TEXTO_TENUE);
        }
        p.line_segment([Pos2::new(ax(m.current_frame as f32), inner.top()), Pos2::new(ax(m.current_frame as f32), inner.bottom())], Stroke::new(1.0, tema::CABEZAL));
        // curva por tramos segun la interpolacion de cada clave
        let mut pts: Vec<Pos2> = Vec::new();
        for w in act.points.windows(2) {
            let (a, b) = (&w[0], &w[1]);
            let (xa, xb) = (ax(a.frame as f32), ax(b.frame as f32));
            match a.interp {
                KeyInterp::Hold => {
                    pts.push(Pos2::new(xa, ay(a.value)));
                    pts.push(Pos2::new(xb, ay(a.value)));
                }
                KeyInterp::Linear => {
                    pts.push(Pos2::new(xa, ay(a.value)));
                    pts.push(Pos2::new(xb, ay(b.value)));
                }
                KeyInterp::Bezier => {
                    let c0 = Pos2::new(ax(a.frame as f32 + a.handles.rx), ay(a.value + a.handles.ry));
                    let c1 = Pos2::new(ax(b.frame as f32 + b.handles.lx), ay(b.value + b.handles.ly));
                    let (p0, p3) = (Pos2::new(xa, ay(a.value)), Pos2::new(xb, ay(b.value)));
                    for k in 0..=20 {
                        let t = k as f32 / 20.0;
                        let u = 1.0 - t;
                        pts.push(Pos2::new(
                            u * u * u * p0.x + 3.0 * u * u * t * c0.x + 3.0 * u * t * t * c1.x + t * t * t * p3.x,
                            u * u * u * p0.y + 3.0 * u * u * t * c0.y + 3.0 * u * t * t * c1.y + t * t * t * p3.y,
                        ));
                    }
                }
            }
        }
        if pts.len() > 1 {
            p.add(Shape::line(pts, Stroke::new(2.0, tema::ACENTO)));
        }
        // llaves y manijas
        for (i, q) in act.points.iter().enumerate() {
            let c = Pos2::new(ax(q.frame as f32), ay(q.value));
            glifo_clave(&p, c, q.interp, tema::AMARILLO, 4.5);
            if q.interp != KeyInterp::Bezier {
                continue;
            }
            let hl = Pos2::new(ax(q.frame as f32 + q.handles.lx), ay(q.value + q.handles.ly));
            let hr = Pos2::new(ax(q.frame as f32 + q.handles.rx), ay(q.value + q.handles.ry));
            for (pos, izq) in [(hl, true), (hr, false)] {
                p.line_segment([c, pos], Stroke::new(1.0, tema::TEXTO_TENUE));
                let r = ui.interact(Rect::from_center_size(pos, Vec2::splat(12.0)), Id::unique(("manija", &act.channel_id, i, izq)), Sense::drag());
                let col = if r.hovered() || r.dragged() { Color32::WHITE } else { tema::TEXTO };
                p.circle_filled(pos, 4.0, col);
                if r.dragged() {
                    let d = r.drag_delta();
                    let df = d.x / inner.width() * span_f;
                    let dv = -d.y / inner.height() * (vmax - vmin);
                    let mut h: CurveHandles = q.handles;
                    if izq {
                        h.lx += df;
                        h.ly += dv;
                    } else {
                        h.rx += df;
                        h.ry += dv;
                    }
                    cx.borrador(
                        UiCommand::UpdateCurveHandle { channel_id: act.channel_id.clone(), key_index: i, handle: h, commit: false },
                        UiCommand::UpdateCurveHandle { channel_id: act.channel_id.clone(), key_index: i, handle: h, commit: true },
                    );
                }
            }
        }
        // doble clic sobre el lienzo: insertar clave en ese cuadro
        let r = ui.interact(inner, Id::unique(("curva_lienzo", &act.channel_id)), Sense::click());
        if r.double_clicked() {
            if let Some(pos) = r.interact_pointer_pos() {
                let f = (((pos.x - inner.left()) / inner.width() * span_f).round() as i64 + m.start_frame as i64).clamp(m.start_frame as i64, m.stop_frame as i64) as u32;
                cx.cmd(UiCommand::InsertKeyframe { channel_id: act.channel_id.clone(), frame: f });
            }
        }
        let (cid, ptr) = (act.channel_id.clone(), r.hover_pos());
        r.context_menu(|ui| {
            if let Some(pos) = ptr {
                let f = (((pos.x - inner.left()) / inner.width() * span_f).round() as i64 + m.start_frame as i64).clamp(m.start_frame as i64, m.stop_frame as i64) as u32;
                if ui.button(format!("Borrar clave en {f}")).clicked() {
                    cx.cmd(UiCommand::DeleteKeyframe { channel_id: cid.clone(), frame: f });
                    ui.close();
                }
            }
        });
    });
}
