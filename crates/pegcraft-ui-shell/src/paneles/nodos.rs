//! Vista de nodos (lienzo infinito con LOD, cables, backdrops, minimapa), biblioteca de nodos y propiedades de capa/nodo.

use crate::estado::{boton_icono, editar_valor, seccion, Cx};
use crate::iconos::iconos;
use crate::tema::{self, forma, icono_nodo, senal, Forma};
use egui::{Align2, Color32, FontId, Id, Key, Pos2, Rect, Sense, Shape, Stroke, StrokeKind, Ui, Vec2};
use pegcraft_ui_contract::{EdgeStyle, NodeCard, NodeGraphState, PropertyValue, UiCommand};

pub const NODO_W: f32 = 150.0;
pub const NODO_H: f32 = 48.0;
/// Por debajo de este zoom las tarjetas son bloques de color; hasta `ZOOM_PUERTOS` solo muestran el nombre.
pub const ZOOM_NOMBRES: f32 = 0.45;
pub const ZOOM_PUERTOS: f32 = 0.8;

/// Nivel de detalle segun el zoom.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Detalle {
    Bloque,
    Nombre,
    Completo,
}

pub fn detalle(zoom: f32) -> Detalle {
    if zoom < ZOOM_NOMBRES {
        Detalle::Bloque
    } else if zoom < ZOOM_PUERTOS {
        Detalle::Nombre
    } else {
        Detalle::Completo
    }
}

/// Conversion entre el espacio del grafo y la pantalla.
#[derive(Debug, Clone, Copy)]
pub struct Camara {
    pub origen: Pos2,
    pub zoom: f32,
    pub pan: Vec2,
}

impl Camara {
    pub fn a_pantalla(&self, p: [f32; 2]) -> Pos2 {
        self.origen + self.pan + Vec2::new(p[0], p[1]) * self.zoom
    }
    pub fn a_grafo(&self, p: Pos2) -> [f32; 2] {
        let v = (p - self.origen - self.pan) / self.zoom;
        [v.x, v.y]
    }
    pub fn rect_nodo(&self, n: &NodeCard) -> Rect {
        Rect::from_min_size(self.a_pantalla(n.pos), Vec2::new(NODO_W, NODO_H) * self.zoom)
    }
}

/// Posicion de pantalla del puerto `i` de `n` (`salida` = abajo, si no arriba).
pub fn puerto_pos(cam: &Camara, n: &NodeCard, i: usize, salida: bool) -> Pos2 {
    let r = cam.rect_nodo(n);
    let total = if salida { n.outputs.len() } else { n.inputs.len() }.max(1);
    let x = r.left() + r.width() * (i as f32 + 1.0) / (total as f32 + 1.0);
    Pos2::new(x, if salida { r.bottom() } else { r.top() })
}

pub fn curva(p0: Pos2, p1: Pos2, angulado: bool, zoom: f32) -> Vec<Pos2> {
    if angulado {
        let ym = (p0.y + p1.y) / 2.0;
        return vec![p0, Pos2::new(p0.x, ym), Pos2::new(p1.x, ym), p1];
    }
    let d = ((p1.y - p0.y).abs() * 0.5).max(40.0 * zoom);
    let (c0, c1) = (Pos2::new(p0.x, p0.y + d), Pos2::new(p1.x, p1.y - d));
    (0..=24)
        .map(|k| {
            let t = k as f32 / 24.0;
            let u = 1.0 - t;
            let f = |a: f32, b: f32, c: f32, d: f32| u * u * u * a + 3.0 * u * u * t * b + 3.0 * u * t * t * c + t * t * t * d;
            Pos2::new(f(p0.x, c0.x, c1.x, p1.x), f(p0.y, c0.y, c1.y, p1.y))
        })
        .collect()
}

fn dist_segmento(p: Pos2, a: Pos2, b: Pos2) -> f32 {
    let ab = b - a;
    let l2 = ab.length_sq();
    if l2 < 1e-6 {
        return (p - a).length();
    }
    let t = ((p - a).dot(ab) / l2).clamp(0.0, 1.0);
    (p - (a + ab * t)).length()
}

pub fn dist_polilinea(p: Pos2, pts: &[Pos2]) -> f32 {
    pts.windows(2).map(|w| dist_segmento(p, w[0], w[1])).fold(f32::MAX, f32::min)
}

fn limites(g: &NodeGraphState) -> Option<Rect> {
    let mut it = g.nodes.iter();
    let n0 = it.next()?;
    let mut r = Rect::from_min_size(Pos2::new(n0.pos[0], n0.pos[1]), Vec2::new(NODO_W, NODO_H));
    for n in it {
        r = r.union(Rect::from_min_size(Pos2::new(n.pos[0], n.pos[1]), Vec2::new(NODO_W, NODO_H)));
    }
    for b in &g.backdrops {
        r = r.union(Rect::from_min_size(Pos2::new(b.rect[0], b.rect[1]), Vec2::new(b.rect[2], b.rect[3])));
    }
    Some(r)
}

/// Zoom y desplazamiento que encuadran `caja` dentro de `vista`.
pub fn encuadrar(caja: Rect, vista: Rect) -> (f32, Vec2) {
    let z = (vista.width() / caja.width().max(1.0)).min(vista.height() / caja.height().max(1.0)) * 0.9;
    let z = z.clamp(0.1, 1.5);
    let c = caja.center();
    (z, Vec2::new(vista.width() / 2.0 - c.x * z, vista.height() / 2.0 - c.y * z))
}

fn contiene(a: &str, b: &str) -> bool {
    a.to_lowercase().contains(&b.to_lowercase())
}

pub fn vista(ui: &mut Ui, cx: &mut Cx) {
    let g = cx.s.node_graph.clone();
    let seleccion = cx.s.selection.selected_nodes.clone();
    // ---- barra superior
    ui.horizontal(|ui| {
        if boton_icono(ui, "root", 22.0, false, "Raiz (Top)").clicked() {
            cx.cmd(UiCommand::JumpToScope(0));
        }
        if boton_icono(ui, "fit_all", 22.0, false, "Mostrar todo").clicked() {
            cx.st.grafo.ajustar = true;
        }
        if boton_icono(ui, "center", 22.0, false, "Centrar seleccion").clicked() {
            cx.st.grafo.ajustar = true;
            cx.st.grafo.inicializado = true;
            centrar_seleccion(cx, &g, &seleccion);
        }
        let ang = cx.st.grafo.angulado;
        if boton_icono(ui, "angled", 22.0, ang, "Cable angulado").clicked() {
            cx.st.grafo.angulado = !ang;
        }
    });
    let alto_barra = 26.0;
    let avail = ui.available_size();
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(avail.x, (avail.y - alto_barra).max(50.0)), Sense::click_and_drag());
    let pintor = ui.painter_at(rect);
    pintor.rect_filled(rect, 0.0, Color32::from_rgb(0x19, 0x1b, 0x1f));

    // ---- camara (con reencuadre al cambiar de ambito)
    if !cx.st.grafo.inicializado || cx.st.grafo.ambito != g.current_scope || cx.st.grafo.ajustar {
        if let Some(c) = limites(&g) {
            let (mut z, mut p) = encuadrar(c, Rect::from_min_size(Pos2::ZERO, rect.size()));
            if let Some(zf) = cx.st.grafo.zoom_forzado.take() {
                z = zf;
                p = Vec2::new(rect.width() / 2.0 - c.center().x * z, rect.height() / 2.0 - c.center().y * z);
            }
            if cx.st.grafo.ajustar || !cx.st.grafo.inicializado || cx.st.grafo.ambito != g.current_scope {
                cx.st.grafo.zoom = z;
                cx.st.grafo.pan = p;
            }
        } else {
            cx.st.grafo.zoom = 1.0;
        }
        cx.st.grafo.inicializado = true;
        cx.st.grafo.ambito = g.current_scope.clone();
        cx.st.grafo.ajustar = false;
    }
    crate::estado::registrar("lienzo_nodos", rect);
    let mut cam = Camara { origen: rect.min, zoom: cx.st.grafo.zoom.max(0.05), pan: cx.st.grafo.pan };
    let det = detalle(cam.zoom);
    cx.st.grafo.centro_vista = cam.a_grafo(rect.center());

    // zoom con la rueda, centrado en el puntero
    if resp.hovered() {
        let sc = ui.input(|i| i.smooth_scroll_delta.y);
        if sc.abs() > 0.1 {
            if let Some(p) = ui.input(|i| i.pointer.hover_pos()) {
                let antes = cam.a_grafo(p);
                cam.zoom = (cam.zoom * (sc * 0.0025).exp()).clamp(0.1, 3.0);
                let ahora = cam.a_pantalla(antes);
                cam.pan += p - ahora;
                cx.st.grafo.zoom = cam.zoom;
                cx.st.grafo.pan = cam.pan;
            }
        }
    }
    if resp.dragged_by(egui::PointerButton::Middle) || (resp.dragged_by(egui::PointerButton::Primary) && !ui.input(|i| i.modifiers.shift) && cx.st.grafo.arrastre.is_none() && cx.st.grafo.cable.is_none()) {
        cam.pan += resp.drag_delta();
        cx.st.grafo.pan = cam.pan;
    }
    // banda de seleccion con Mayus
    if resp.dragged_by(egui::PointerButton::Primary) && ui.input(|i| i.modifiers.shift) {
        if let Some(p) = resp.interact_pointer_pos() {
            let ini = cx.st.grafo.banda.map(|(a, _)| a).unwrap_or(p - resp.drag_delta());
            cx.st.grafo.banda = Some((ini, p));
        }
    }
    if resp.drag_stopped() {
        if let Some((a, b)) = cx.st.grafo.banda.take() {
            let r = Rect::from_two_pos(a, b);
            let ids: Vec<String> = g.nodes.iter().filter(|n| r.intersects(cam.rect_nodo(n))).map(|n| n.id.clone()).collect();
            cx.cmd(UiCommand::SelectNodes(ids));
        }
    }

    // ---- cuadricula de puntos
    let paso = 40.0 * cam.zoom;
    if paso > 8.0 {
        let (ox, oy) = ((rect.left() + cam.pan.x).rem_euclid(paso), (rect.top() + cam.pan.y).rem_euclid(paso));
        let mut x = rect.left() + ox;
        while x < rect.right() {
            let mut y = rect.top() + oy;
            while y < rect.bottom() {
                pintor.circle_filled(Pos2::new(x, y), 0.9, Color32::from_white_alpha(18));
                y += paso;
            }
            x += paso;
        }
    }

    // ---- backdrops
    for b in &g.backdrops {
        let r = Rect::from_min_size(cam.a_pantalla([b.rect[0], b.rect[1]]), Vec2::new(b.rect[2], b.rect[3]) * cam.zoom);
        pintor.rect_filled(r, 4.0, tema::rgba(b.color_rgba));
        pintor.rect_stroke(r, 4.0, Stroke::new(1.0, tema::rgba(b.color_rgba).gamma_multiply(2.5)), StrokeKind::Inside);
        if det != Detalle::Bloque {
            let barra = Rect::from_min_size(r.min, Vec2::new(r.width(), (20.0 * cam.zoom).max(12.0)));
            pintor.rect_filled(barra, 4.0, Color32::from_black_alpha(70));
            pintor.text(barra.left_center() + Vec2::new(6.0, 0.0), Align2::LEFT_CENTER, &b.title, FontId::proportional((12.0 * cam.zoom).clamp(9.0, 15.0)), tema::TEXTO);
        }
    }

    // ---- cables
    let sel = |id: &str| seleccion.iter().any(|s| s == id);
    let hay_sel = !seleccion.is_empty();
    let puntero = ui.input(|i| i.pointer.hover_pos());
    let mut cable_bajo: Option<usize> = None;
    let mut cables: Vec<Vec<Pos2>> = Vec::new();
    for (i, e) in g.edges.iter().enumerate() {
        let (Some(a), Some(b)) = (g.nodes.iter().find(|n| n.id == e.src_node), g.nodes.iter().find(|n| n.id == e.dst_node)) else {
            cables.push(vec![]);
            continue;
        };
        let pts = curva(puerto_pos(&cam, a, e.src_port, true), puerto_pos(&cam, b, e.dst_port, false), cx.st.grafo.angulado, cam.zoom);
        let mut alfa = if e.active { 1.0 } else { 0.35 };
        if hay_sel && !(sel(&e.src_node) || sel(&e.dst_node)) {
            alfa *= 0.4;
        }
        let elegido = cx.st.grafo.cable_sel == Some(i);
        let col = if elegido { Color32::WHITE } else { senal(e.signal).gamma_multiply(alfa) };
        let st = Stroke::new(if elegido { 3.0 } else { (1.6 * cam.zoom).clamp(1.0, 2.5) }, col);
        match e.style {
            EdgeStyle::Solid => {
                pintor.add(Shape::line(pts.clone(), st));
            }
            EdgeStyle::Dashed => {
                pintor.add(Shape::dashed_line(&pts, st, 6.0, 4.0));
            }
        }
        if let Some(p) = puntero {
            if rect.contains(p) && dist_polilinea(p, &pts) < 5.0 {
                cable_bajo = Some(i);
            }
        }
        cables.push(pts);
    }
    if let Some((nid, pi)) = &cx.st.grafo.cable {
        if let (Some(a), Some(p)) = (g.nodes.iter().find(|n| &n.id == nid), puntero) {
            let pts = curva(puerto_pos(&cam, a, *pi, true), p, false, cam.zoom);
            pintor.add(Shape::line(pts, Stroke::new(2.0, tema::AMARILLO)));
        }
    }

    // ---- nodos
    let busq = cx.st.grafo.busqueda.clone();
    let mut nodo_respondido = false;
    for n in &g.nodes {
        let r = cam.rect_nodo(n);
        if !rect.intersects(r) {
            continue;
        }
        crate::estado::registrar(format!("nodo:{}", n.id), r);
        pintar_nodo(&pintor, n, r, det, sel(&n.id), !busq.is_empty() && contiene(&n.name, &busq));
        if det == Detalle::Bloque {
            let rr = ui.interact(r.intersect(rect), Id::unique(("nodo", &n.id)), Sense::click_and_drag());
            interaccion_nodo(ui, cx, &g, n, &rr, r, &cam, &seleccion, det);
            nodo_respondido |= rr.hovered();
            continue;
        }
        let rr = ui.interact(r.intersect(rect), Id::unique(("nodo", &n.id)), Sense::click_and_drag());
        interaccion_nodo(ui, cx, &g, n, &rr, r, &cam, &seleccion, det);
        nodo_respondido |= rr.hovered();
        if det == Detalle::Completo {
            // puertos: salidas arrastrables, entradas como destino
            for i in 0..n.outputs.len() {
                let pp = puerto_pos(&cam, n, i, true);
                crate::estado::registrar(format!("pout:{}:{i}", n.id), Rect::from_center_size(pp, Vec2::splat(12.0)));
                let pr = ui.interact(Rect::from_center_size(pp, Vec2::splat(12.0)), Id::unique(("pout", &n.id, i)), Sense::drag());
                if pr.drag_started() {
                    cx.st.grafo.cable = Some((n.id.clone(), i));
                }
                if pr.drag_stopped() {
                    if let (Some((src, sp)), Some(p)) = (cx.st.grafo.cable.take(), ui.input(|i| i.pointer.interact_pos())) {
                        if let Some((dn, dp)) = puerto_cercano(&cam, &g, p, 12.0) {
                            cx.cmd(UiCommand::ConnectPorts { src_node: src, src_port: sp, dst_node: dn, dst_port: dp });
                        }
                    }
                }
                pr.on_hover_text(&n.outputs[i].name);
            }
            for (i, pt) in n.inputs.iter().enumerate() {
                let pp = puerto_pos(&cam, n, i, false);
                crate::estado::registrar(format!("pin:{}:{i}", n.id), Rect::from_center_size(pp, Vec2::splat(12.0)));
                let pr = ui.interact(Rect::from_center_size(pp, Vec2::splat(12.0)), Id::unique(("pin", &n.id, i)), Sense::hover());
                pr.on_hover_text(&pt.name);
            }
        }
    }
    // clic en un cable
    if resp.clicked() && !nodo_respondido {
        cx.st.grafo.cable_sel = cable_bajo;
        if cable_bajo.is_none() && !seleccion.is_empty() {
            cx.cmd(UiCommand::SelectNodes(vec![]));
        }
    }
    if resp.secondary_clicked() {
        cx.st.grafo.cable_sel = cable_bajo;
    }
    let cable_menu = cx.st.grafo.cable_sel;
    resp.context_menu(|ui| {
        if let Some(i) = cable_menu {
            if ui.button("Desconectar cable").clicked() {
                cx.cmd(UiCommand::DisconnectEdge(i));
                cx.st.grafo.cable_sel = None;
                ui.close();
            }
        }
        if ui.button("Mostrar todo").clicked() {
            cx.st.grafo.ajustar = true;
            ui.close();
        }
        if ui.button("Agrupar seleccion").clicked() {
            cx.cmd(UiCommand::WrapSelectionInGroup);
            ui.close();
        }
        if ui.button("Crear fondo para la seleccion").clicked() {
            cx.cmd(UiCommand::CreateBackdropForSelection);
            ui.close();
        }
    });
    if let Some((a, b)) = cx.st.grafo.banda {
        let r = Rect::from_two_pos(a, b);
        pintor.rect_filled(r, 0.0, tema::ACENTO.gamma_multiply(0.15));
        pintor.rect_stroke(r, 0.0, Stroke::new(1.0, tema::ACENTO), StrokeKind::Inside);
    }
    // soltar una plantilla de la biblioteca
    if let Some(id) = resp.dnd_release_payload::<String>() {
        if let Some(p) = ui.input(|i| i.pointer.interact_pos()) {
            cx.cmd(UiCommand::CreateNode { template_id: (*id).clone(), pos: cam.a_grafo(p) });
        }
    }
    if resp.dnd_hover_payload::<String>().is_some() {
        pintor.rect_stroke(rect, 0.0, Stroke::new(2.0, tema::ACENTO), StrokeKind::Inside);
    }
    // atajos locales de la vista (solo con el puntero encima y sin foco de texto)
    let sobre = resp.hovered() || nodo_respondido;
    if sobre && !ui.ctx().egui_wants_keyboard_input() {
        let tecla = |k: Key| ui.input(|i| i.key_pressed(k) && !i.modifiers.command);
        if tecla(Key::A) && !seleccion.is_empty() {
            let ids: Vec<String> = g.nodes.iter().filter(|n| sel(&n.id) && !n.enabled).map(|n| n.id.clone()).collect();
            if !ids.is_empty() {
                cx.cmd(UiCommand::ToggleNodeEnabled(ids));
            }
        }
        if tecla(Key::D) && !seleccion.is_empty() {
            let ids: Vec<String> = g.nodes.iter().filter(|n| sel(&n.id) && n.enabled).map(|n| n.id.clone()).collect();
            if !ids.is_empty() {
                cx.cmd(UiCommand::ToggleNodeEnabled(ids));
            }
        }
        if tecla(Key::T) && !seleccion.is_empty() {
            cx.cmd(UiCommand::ToggleNodeThumbnail(seleccion.clone()));
        }
        if tecla(Key::Enter) && cx.st.grafo.insercion_rapida.is_none() {
            cx.st.grafo.insercion_rapida = Some(String::new());
        }
    }
    cx.st.sobre_nodos = sobre;
    minimapa(ui, cx, &g, &cam, rect, &seleccion);
    insercion_rapida(ui, cx, &g, rect);

    // ---- barra inferior: migas de pan y busqueda
    ui.horizontal(|ui| {
        ui.set_height(alto_barra - 4.0);
        let n = g.current_scope.len();
        for (i, parte) in g.current_scope.iter().enumerate() {
            if i + 1 == n {
                ui.strong(parte);
            } else {
                if ui.link(parte).clicked() {
                    cx.cmd(UiCommand::JumpToScope(i));
                }
                ui.label(egui::RichText::new(">").color(tema::TEXTO_TENUE));
            }
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let r = ui.add(egui::TextEdit::singleline(&mut cx.st.grafo.busqueda).hint_text("Buscar nodo").desired_width(150.0));
            if r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                let b = cx.st.grafo.busqueda.clone();
                if let Some(n) = g.nodes.iter().find(|n| contiene(&n.name, &b)) {
                    cx.cmd(UiCommand::SelectNodes(vec![n.id.clone()]));
                    centrar_seleccion(cx, &g, &[n.id.clone()]);
                }
            }
            let hay = !cx.st.grafo.busqueda.is_empty();
            if hay {
                let b = cx.st.grafo.busqueda.clone();
                ui.label(egui::RichText::new(format!("{} coincidencias", g.nodes.iter().filter(|n| contiene(&n.name, &b)).count())).color(tema::TEXTO_TENUE).small());
            }
        });
    });
}

fn centrar_seleccion(cx: &mut Cx, g: &NodeGraphState, ids: &[String]) {
    let sel: Vec<&NodeCard> = g.nodes.iter().filter(|n| ids.iter().any(|i| *i == n.id)).collect();
    if sel.is_empty() {
        return;
    }
    let mut r = Rect::from_min_size(Pos2::new(sel[0].pos[0], sel[0].pos[1]), Vec2::new(NODO_W, NODO_H));
    for n in &sel {
        r = r.union(Rect::from_min_size(Pos2::new(n.pos[0], n.pos[1]), Vec2::new(NODO_W, NODO_H)));
    }
    let z = cx.st.grafo.zoom.max(0.8);
    cx.st.grafo.zoom = z;
    // el tamano del lienzo no se conoce aqui: se centra respecto del tamano guardado en la ultima vista
    let tam = cx.st.grafo.tam_vista;
    cx.st.grafo.pan = Vec2::new(tam.x / 2.0 - r.center().x * z, tam.y / 2.0 - r.center().y * z);
}

fn puerto_cercano(cam: &Camara, g: &NodeGraphState, p: Pos2, radio: f32) -> Option<(String, usize)> {
    let mut mejor: Option<(f32, String, usize)> = None;
    for n in &g.nodes {
        for i in 0..n.inputs.len() {
            let d = (puerto_pos(cam, n, i, false) - p).length();
            if d <= radio && mejor.as_ref().map(|m| d < m.0).unwrap_or(true) {
                mejor = Some((d, n.id.clone(), i));
            }
        }
    }
    mejor.map(|(_, n, i)| (n, i))
}

#[allow(clippy::too_many_arguments)]
fn interaccion_nodo(ui: &mut Ui, cx: &mut Cx, g: &NodeGraphState, n: &NodeCard, rr: &egui::Response, r: Rect, cam: &Camara, seleccion: &[String], det: Detalle) {
    if rr.clicked() {
        let p = rr.interact_pointer_pos().unwrap_or(r.center());
        let ctl = ui.input(|i| i.modifiers.shift || i.modifiers.command);
        let (sw, tri) = zonas(r);
        if det == Detalle::Completo && sw.contains(p) {
            cx.cmd(UiCommand::ToggleNodeEnabled(vec![n.id.clone()]));
        } else if det == Detalle::Completo && tri.contains(p) {
            cx.cmd(UiCommand::ToggleNodeThumbnail(vec![n.id.clone()]));
        } else if ctl {
            let mut v = seleccion.to_vec();
            if let Some(i) = v.iter().position(|s| *s == n.id) {
                v.remove(i);
            } else {
                v.push(n.id.clone());
            }
            cx.cmd(UiCommand::SelectNodes(v));
        } else {
            cx.cmd(UiCommand::SelectNodes(vec![n.id.clone()]));
        }
        cx.st.grafo.cable_sel = None;
    }
    if rr.double_clicked() && n.group_child_count.is_some() {
        cx.cmd(UiCommand::EnterGroup(n.id.clone()));
    }
    if rr.drag_started() && !rr.dragged_by(egui::PointerButton::Middle) {
        let ids: Vec<String> = if seleccion.iter().any(|s| *s == n.id) { seleccion.to_vec() } else { vec![n.id.clone()] };
        if !seleccion.iter().any(|s| *s == n.id) {
            cx.cmd(UiCommand::SelectNodes(vec![n.id.clone()]));
        }
        let origen: Vec<(String, [f32; 2])> = ids.iter().filter_map(|i| g.nodes.iter().find(|x| &x.id == i)).map(|x| (x.id.clone(), x.pos)).collect();
        cx.st.grafo.arrastre = Some((origen, Vec2::ZERO));
    }
    if rr.dragged() {
        if let Some((origen, acc)) = cx.st.grafo.arrastre.as_mut() {
            *acc += rr.drag_delta() / cam.zoom;
            let acc = *acc;
            let moves: Vec<(String, [f32; 2])> = origen.iter().map(|(i, p)| (i.clone(), [p[0] + acc.x, p[1] + acc.y])).collect();
            cx.borrador(UiCommand::MoveNodes { moves: moves.clone(), commit: false }, UiCommand::MoveNodes { moves, commit: true });
        }
    }
    if rr.drag_stopped() {
        cx.st.grafo.arrastre = None;
    }
}

/// Zonas pequenas dentro de la tarjeta: interruptor amarillo (izquierda) y triangulo de miniatura (derecha).
pub fn zonas(r: Rect) -> (Rect, Rect) {
    let sw = Rect::from_min_size(r.left_top() + Vec2::new(4.0, 4.0), Vec2::splat(12.0));
    let tri = Rect::from_min_size(Pos2::new(r.right() - 16.0, r.top() + 4.0), Vec2::splat(12.0));
    (sw, tri)
}

fn pintar_nodo(p: &egui::Painter, n: &NodeCard, r: Rect, det: Detalle, seleccionado: bool, resaltado: bool) {
    let col = senal(n.signal);
    let alfa = if n.enabled { 1.0 } else { 0.4 };
    let fondo = tema::PANEL_ALTO.lerp_to_gamma(col, 0.38).gamma_multiply(alfa);
    let borde = Stroke::new(if seleccionado { 2.5 } else { 1.3 }, if seleccionado { Color32::WHITE } else { col.gamma_multiply(alfa) });
    match forma(n.kind) {
        Forma::Pildora | Forma::Capsula => {
            let rad = (r.height() / 2.0) as u8;
            p.rect_filled(r, rad, fondo);
            p.rect_stroke(r, rad, borde, StrokeKind::Inside);
        }
        Forma::Rectangulo | Forma::Matte => {
            p.rect_filled(r, 4.0, fondo);
            p.rect_stroke(r, 4.0, borde, StrokeKind::Inside);
        }
        Forma::Trapecio => {
            let d = r.width() * 0.08;
            let pts = vec![Pos2::new(r.left() + d, r.top()), Pos2::new(r.right() - d, r.top()), r.right_bottom(), r.left_bottom()];
            p.add(Shape::convex_polygon(pts.clone(), fondo, Stroke::NONE));
            p.add(Shape::closed_line(pts, borde));
        }
    }
    if resaltado {
        p.rect_stroke(r.expand(4.0), 6.0, Stroke::new(2.0, tema::AMARILLO), StrokeKind::Outside);
    }
    if det == Detalle::Bloque {
        return;
    }
    let tam = (13.0 * (r.width() / NODO_W)).clamp(9.0, 15.0);
    let texto = if det == Detalle::Nombre { Align2::CENTER_CENTER } else { Align2::CENTER_CENTER };
    p.text(r.center() + Vec2::new(if det == Detalle::Completo { 10.0 } else { 0.0 }, 0.0), texto, &n.name, FontId::proportional(tam), tema::TEXTO.gamma_multiply(alfa));
    if det != Detalle::Completo {
        return;
    }
    // glifo del tipo (el de matte va fuera, a la izquierda)
    let lado = 16.0;
    let ic = icono_nodo(n.kind);
    if forma(n.kind) == Forma::Matte {
        iconos().pintar(p, Rect::from_center_size(r.left_center() - Vec2::new(14.0, 0.0), Vec2::splat(lado + 2.0)), ic, col);
    } else {
        iconos().pintar(p, Rect::from_min_size(Pos2::new(r.left() + 20.0, r.center().y - lado / 2.0), Vec2::splat(lado)), ic, tema::TEXTO.gamma_multiply(0.7 * alfa));
    }
    let (sw, tri) = zonas(r);
    if n.enabled {
        p.rect_filled(sw, 2.0, tema::AMARILLO);
    } else {
        p.rect_stroke(sw, 2.0, Stroke::new(1.5, tema::AMARILLO), StrokeKind::Inside);
    }
    let c = tri.center();
    let pts = if n.thumbnail_open {
        vec![c + Vec2::new(-4.0, -2.0), c + Vec2::new(4.0, -2.0), c + Vec2::new(0.0, 4.0)]
    } else {
        vec![c + Vec2::new(-2.0, -4.0), c + Vec2::new(-2.0, 4.0), c + Vec2::new(4.0, 0.0)]
    };
    p.add(Shape::convex_polygon(pts, tema::TEXTO, Stroke::NONE));
    if let Some(k) = n.group_child_count {
        let b = Rect::from_center_size(r.right_center() - Vec2::new(22.0, 0.0), Vec2::new(22.0, 16.0));
        p.rect_filled(b, 8.0, Color32::from_black_alpha(110));
        p.text(b.center(), Align2::CENTER_CENTER, k.to_string(), FontId::monospace(11.0), tema::TEXTO);
    }
    if let Some(t) = &n.badge_text {
        p.text(r.right_bottom() - Vec2::new(6.0, 4.0), Align2::RIGHT_BOTTOM, t, FontId::proportional(9.0), tema::TEXTO_TENUE);
    }
    if n.thumbnail_open {
        let m = Rect::from_min_size(r.left_bottom() + Vec2::new(0.0, 4.0), Vec2::new(r.width(), r.height() * 0.8));
        p.rect_filled(m, 3.0, Color32::from_rgb(0x12, 0x13, 0x15));
        p.rect_stroke(m, 3.0, Stroke::new(1.0, col.gamma_multiply(0.6)), StrokeKind::Inside);
        p.text(m.center(), Align2::CENTER_CENTER, "vista previa", FontId::proportional(10.0), tema::TEXTO_TENUE);
    }
    for (i, pt) in n.inputs.iter().enumerate() {
        let pp = puerto_pos(&Camara { origen: Pos2::ZERO, zoom: 1.0, pan: Vec2::ZERO }, n, i, false);
        let _ = pp;
        let total = n.inputs.len().max(1);
        let x = r.left() + r.width() * (i as f32 + 1.0) / (total as f32 + 1.0);
        p.rect_filled(Rect::from_center_size(Pos2::new(x, r.top()), Vec2::splat(7.0)), 1.0, senal(pt.signal));
    }
    for (i, pt) in n.outputs.iter().enumerate() {
        let total = n.outputs.len().max(1);
        let x = r.left() + r.width() * (i as f32 + 1.0) / (total as f32 + 1.0);
        p.rect_filled(Rect::from_center_size(Pos2::new(x, r.bottom()), Vec2::splat(7.0)), 1.0, senal(pt.signal));
    }
}

fn minimapa(ui: &mut Ui, cx: &mut Cx, g: &NodeGraphState, cam: &Camara, rect: Rect, seleccion: &[String]) {
    let Some(caja) = limites(g) else { return };
    cx.st.grafo.tam_vista = rect.size();
    let tam = Vec2::new(150.0, 96.0);
    let mm = Rect::from_min_size(rect.right_bottom() - tam - Vec2::splat(8.0), tam);
    let p = ui.painter_at(mm);
    p.rect_filled(mm, 3.0, Color32::from_black_alpha(150));
    p.rect_stroke(mm, 3.0, Stroke::new(1.0, tema::TEXTO_TENUE), StrokeKind::Inside);
    // la vista visible tambien debe caber
    let v0 = cam.a_grafo(rect.min);
    let v1 = cam.a_grafo(rect.max);
    let vista = Rect::from_two_pos(Pos2::new(v0[0], v0[1]), Pos2::new(v1[0], v1[1]));
    let todo = caja.union(vista).expand(20.0);
    let k = (mm.width() / todo.width()).min(mm.height() / todo.height());
    let a_mm = |q: Pos2| mm.center() + (q - todo.center()) * k;
    for n in &g.nodes {
        let r = Rect::from_min_size(a_mm(Pos2::new(n.pos[0], n.pos[1])), Vec2::new(NODO_W, NODO_H) * k);
        let c = if seleccion.iter().any(|s| *s == n.id) { Color32::WHITE } else { senal(n.signal) };
        p.rect_filled(r.expand(0.6), 1.0, c);
    }
    p.rect_stroke(Rect::from_two_pos(a_mm(vista.min), a_mm(vista.max)).intersect(mm), 0.0, Stroke::new(1.5, tema::AMARILLO), StrokeKind::Inside);
    let r = ui.interact(mm, Id::unique("minimapa"), Sense::click_and_drag());
    if r.clicked() || r.dragged() {
        if let Some(q) = r.interact_pointer_pos() {
            let objetivo = todo.center() + (q - mm.center()) / k;
            let c_ant = Vec2::new(rect.width() / 2.0, rect.height() / 2.0);
            cx.st.grafo.pan = c_ant - Vec2::new(objetivo.x, objetivo.y) * cam.zoom;
        }
    }
}

fn insercion_rapida(ui: &mut Ui, cx: &mut Cx, g: &NodeGraphState, rect: Rect) {
    let Some(mut texto) = cx.st.grafo.insercion_rapida.clone() else { return };
    let mut cerrar = false;
    egui::Window::new("Insertar nodo").collapsible(false).resizable(false).anchor(Align2::CENTER_CENTER, Vec2::ZERO).show(ui.ctx(), |ui| {
        let r = ui.add(egui::TextEdit::singleline(&mut texto).hint_text("Nombre del nodo").desired_width(220.0));
        r.request_focus();
        let candidatos: Vec<_> = cx.s.node_graph.node_library.templates.iter().filter(|t| texto.is_empty() || contiene(&t.name, &texto)).take(8).collect();
        for t in &candidatos {
            ui.label(format!("{}  ({})", t.name, t.category));
        }
        if ui.input(|i| i.key_pressed(Key::Enter)) {
            if let Some(t) = candidatos.first() {
                let c = cx.st.grafo.centro_vista;
                cx.cmd(UiCommand::CreateNode { template_id: t.id.clone(), pos: c });
            }
            cerrar = true;
        }
        if ui.input(|i| i.key_pressed(Key::Escape)) {
            cerrar = true;
        }
    });
    let _ = (g, rect);
    cx.st.grafo.insercion_rapida = if cerrar { None } else { Some(texto) };
}

// ---------------------------------------------------------------- biblioteca

pub fn biblioteca(ui: &mut Ui, cx: &mut Cx) {
    let lib = cx.s.node_graph.node_library.clone();
    ui.horizontal(|ui| {
        ui.add(egui::TextEdit::singleline(&mut cx.st.lib_busqueda).hint_text("Buscar").desired_width(160.0));
        if boton_icono(ui, "close", 18.0, false, "Limpiar").clicked() {
            cx.st.lib_busqueda.clear();
        }
    });
    let ancho_lista = 120.0;
    ui.horizontal_top(|ui| {
        ui.allocate_ui_with_layout(Vec2::new(ancho_lista, ui.available_height()), egui::Layout::top_down(egui::Align::LEFT), |ui| {
            ui.set_width(ancho_lista);
            let mut cats = vec!["Favoritos".to_string()];
            cats.extend(lib.categories.iter().cloned());
            for c in cats {
                let sel = cx.st.lib_categoria.as_deref().unwrap_or("Favoritos") == c;
                if ui.selectable_label(sel, &c).clicked() {
                    cx.st.lib_categoria = Some(c);
                }
            }
        });
        ui.separator();
        let cat = cx.st.lib_categoria.clone().unwrap_or_else(|| "Favoritos".into());
        let busq = cx.st.lib_busqueda.clone();
        let fav = cx.st.favoritos.clone();
        egui::ScrollArea::vertical().show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                for t in lib.templates.iter().filter(|t| {
                    (busq.is_empty() && ((cat == "Favoritos" && fav.contains(&t.id)) || t.category == cat)) || (!busq.is_empty() && contiene(&t.name, &busq))
                }) {
                    let id = Id::unique(("plantilla", &t.id));
                    let r = ui.dnd_drag_source(id, t.id.clone(), |ui| {
                        let (rect, _) = ui.allocate_exact_size(Vec2::new(78.0, 64.0), Sense::hover());
                        ui.painter().rect_filled(rect, 4.0, tema::PANEL_ALTO);
                        ui.painter().rect_stroke(rect, 4.0, Stroke::new(1.0, senal(crate::tema::senal_de_plantilla(t.kind))), StrokeKind::Inside);
                        iconos().pintar(ui.painter(), Rect::from_center_size(rect.center_top() + Vec2::new(0.0, 22.0), Vec2::splat(26.0)), icono_nodo(t.kind), tema::TEXTO);
                        ui.painter().text(rect.center_bottom() - Vec2::new(0.0, 9.0), Align2::CENTER_CENTER, recortar(&t.name, 11), FontId::proportional(10.5), tema::TEXTO);
                    });
                    let resp = r.response.on_hover_text(format!("{} ({})", t.name, t.category));
                    if resp.double_clicked() {
                        let c = cx.st.grafo.centro_vista;
                        cx.cmd(UiCommand::CreateNode { template_id: t.id.clone(), pos: c });
                    }
                    resp.context_menu(|ui| {
                        let es = cx.st.favoritos.contains(&t.id);
                        if ui.button(if es { "Quitar de favoritos" } else { "Agregar a favoritos" }).clicked() {
                            if es {
                                cx.st.favoritos.remove(&t.id);
                            } else {
                                cx.st.favoritos.insert(t.id.clone());
                            }
                            ui.close();
                        }
                        if ui.button("Crear en el centro de la vista").clicked() {
                            let c = cx.st.grafo.centro_vista;
                            cx.cmd(UiCommand::CreateNode { template_id: t.id.clone(), pos: c });
                            ui.close();
                        }
                    });
                }
            });
        });
    });
}

fn recortar(s: &str, n: usize) -> String {
    if s.chars().count() <= n {
        s.to_string()
    } else {
        format!("{}.", s.chars().take(n - 1).collect::<String>())
    }
}

// ---------------------------------------------------------------- propiedades

pub fn propiedades(ui: &mut Ui, cx: &mut Cx) {
    let Some(sch) = cx.s.node_properties.clone() else {
        ui.vertical_centered(|ui| {
            ui.add_space(20.0);
            seccion(ui, "Selecciona un nodo o una capa");
        });
        return;
    };
    ui.strong(&sch.title);
    ui.separator();
    egui::ScrollArea::vertical().show(ui, |ui| {
        for sec in &sch.sections {
            egui::CollapsingHeader::new(&sec.title).id_salt((&sch.node_id, &sec.id)).default_open(!sec.collapsed).show(ui, |ui| {
                egui::Grid::new(("grid_props", &sch.node_id, &sec.id)).num_columns(3).spacing([8.0, 6.0]).show(ui, |ui| {
                    for c in &sec.controls {
                        let clave = (sch.node_id.clone(), c.key.clone());
                        let inicial = cx.st.valor_inicial.entry(clave).or_insert_with(|| c.value.clone()).clone();
                        ui.label(&c.label);
                        if let Some((v, borrador)) = editar_valor(ui, &c.kind, &c.value) {
                            let mk = |commit: bool| UiCommand::SetNodeProperty { node_id: sch.node_id.clone(), key: c.key.clone(), value: v.clone(), commit };
                            if borrador {
                                cx.borrador(mk(false), mk(true));
                            } else {
                                cx.cmd(mk(true));
                            }
                        }
                        if inicial != c.value {
                            if boton_icono(ui, "reset", 18.0, false, "Restablecer").clicked() {
                                cx.cmd(UiCommand::SetNodeProperty { node_id: sch.node_id.clone(), key: c.key.clone(), value: inicial, commit: true });
                            }
                        } else {
                            ui.label("");
                        }
                        ui.end_row();
                    }
                });
            });
        }
    });
    let _ = PropertyValue::Bool(true);
}
