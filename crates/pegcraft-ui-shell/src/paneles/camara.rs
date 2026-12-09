//! Panel Camara/Viewport: lienzo con pan, zoom y rotacion de vista, gizmos de la seleccion y barra de estado.

use crate::catalogo::herramienta;
use crate::estado::{boton_icono, Cx};
use crate::tema;
use egui::{Color32, Mesh, Pos2, Rect, Sense, Shape, Stroke, Ui, Vec2};
use pegcraft_ui_contract::{Gizmos, OrientedBox, UiCommand, ViewToggles};

/// Transformacion entre el lienzo del motor (pixeles de `FrameImage`) y la pantalla.
#[derive(Debug, Clone, Copy)]
pub struct Vista {
    pub centro: Pos2,
    pub escala: f32,
    pub rot: f32,
    pub espejo: bool,
    pub pan: [f32; 2],
    pub dim: [f32; 2],
}

impl Vista {
    /// Vista que ajusta el lienzo al rectangulo y aplica el zoom, pan y giro del contrato.
    pub fn nueva(rect: Rect, dim: [f32; 2], t: &ViewToggles) -> Vista {
        let ajuste = (rect.width() / dim[0].max(1.0)).min(rect.height() / dim[1].max(1.0)) * 0.94;
        Vista { centro: rect.center(), escala: ajuste * t.zoom, rot: t.rotation_deg.to_radians(), espejo: t.mirrored, pan: t.pan, dim }
    }
    pub fn a_pantalla(&self, p: [f32; 2]) -> Pos2 {
        let mut x = p[0] - self.dim[0] / 2.0 + self.pan[0];
        let y = p[1] - self.dim[1] / 2.0 + self.pan[1];
        if self.espejo {
            x = -x;
        }
        let (s, c) = self.rot.sin_cos();
        Pos2::new(self.centro.x + (x * c - y * s) * self.escala, self.centro.y + (x * s + y * c) * self.escala)
    }
    pub fn a_lienzo(&self, p: Pos2) -> [f32; 2] {
        let dx = (p.x - self.centro.x) / self.escala;
        let dy = (p.y - self.centro.y) / self.escala;
        let (s, c) = self.rot.sin_cos();
        let mut x = dx * c + dy * s;
        let y = -dx * s + dy * c;
        if self.espejo {
            x = -x;
        }
        [x - self.pan[0] + self.dim[0] / 2.0, y - self.pan[1] + self.dim[1] / 2.0]
    }
    /// Desplazamiento de pantalla a desplazamiento en el lienzo (sin traslacion).
    pub fn delta_lienzo(&self, d: Vec2) -> [f32; 2] {
        let a = self.a_lienzo(self.centro);
        let b = self.a_lienzo(self.centro + d);
        [b[0] - a[0], b[1] - a[1]]
    }
}

/// Esquinas de una caja orientable en coordenadas del lienzo, en orden (arriba-izq, arriba-der, abajo-der, abajo-izq).
pub fn esquinas(b: &OrientedBox) -> [[f32; 2]; 4] {
    let (s, c) = b.rotation_deg.to_radians().sin_cos();
    let loc = [[-b.half_size[0], -b.half_size[1]], [b.half_size[0], -b.half_size[1]], [b.half_size[0], b.half_size[1]], [-b.half_size[0], b.half_size[1]]];
    loc.map(|p| [b.center[0] + p[0] * c - p[1] * s, b.center[1] + p[0] * s + p[1] * c])
}

/// Pieza elegible que queda encima en el punto `p` del lienzo (la ultima de la lista esta delante).
pub fn pieza_en(g: &Gizmos, p: [f32; 2]) -> Option<String> {
    g.pick_boxes.iter().rev().find(|b| en_caja(&b.bounds, p)).map(|b| b.layer_id.clone())
}

/// Todas las piezas elegibles en el punto `p`, de la de encima a la de debajo.
pub fn piezas_en(g: &Gizmos, p: [f32; 2]) -> Vec<String> {
    g.pick_boxes.iter().rev().filter(|b| en_caja(&b.bounds, p)).map(|b| b.layer_id.clone()).collect()
}

/// Mayus+clic: la seleccion que resulta de sumar la pieza clicada (o quitarla si ya estaba). `None` si no hay nada que cambiar
/// (clic en el vacio) o si el resultado seria igual.
pub fn alternar_capa(actuales: &[String], clicada: Option<&str>) -> Option<Vec<String>> {
    let id = clicada?;
    let mut v = actuales.to_vec();
    match v.iter().position(|l| l == id) {
        Some(i) => {
            v.remove(i);
        }
        None => v.push(id.to_string()),
    }
    Some(v)
}

/// Con Alt+clic: la pieza que sigue a la elegida en la pila bajo el punto (da la vuelta); sin elegida en la pila, la de encima.
pub fn pieza_siguiente(g: &Gizmos, p: [f32; 2], actual: Option<&str>) -> Option<String> {
    let pila = piezas_en(g, p);
    match actual.and_then(|a| pila.iter().position(|x| x == a)) {
        Some(i) => Some(pila[(i + 1) % pila.len()].clone()),
        None => pila.into_iter().next(),
    }
}

/// Punto de la pantalla dentro de la caja? (en el espacio local de la caja).
pub fn en_caja(b: &OrientedBox, p: [f32; 2]) -> bool {
    let (s, c) = b.rotation_deg.to_radians().sin_cos();
    let (dx, dy) = (p[0] - b.center[0], p[1] - b.center[1]);
    let (lx, ly) = (dx * c + dy * s, -dx * s + dy * c);
    lx.abs() <= b.half_size[0] && ly.abs() <= b.half_size[1]
}

#[derive(Clone, Copy, PartialEq)]
enum Asa {
    Mover,
    Esquina(usize),
    Rotar,
    /// El circulo del pivote: arrastrarlo mueve el centro de giro y de escala, no la pieza.
    Pivote,
}

/// Distancia (en pixeles de pantalla) hasta la que un arrastre que empieza fuera de una esquina de la caja gira la pieza.
const RADIO_GIRO_ESQUINA: f32 = 28.0;
/// Radio de agarre de las asas de esquina y de giro.
const RADIO_ASA: f32 = 8.0;
/// Radio de agarre del pivote: menor que el resto para no tapar una pieza chica que lo lleva en el centro.
const RADIO_PIVOTE: f32 = 5.0;

fn radio_de(a: Asa) -> f32 {
    if a == Asa::Pivote {
        RADIO_PIVOTE
    } else {
        RADIO_ASA
    }
}

/// Asa que se agarra en `p`: la primera de la lista (el pivote va primero) cuyo radio de agarre contiene el punto.
fn asa_en(asas: &[(Asa, Pos2)], p: Pos2) -> Option<Asa> {
    asas.iter().find(|(a, c)| c.distance(p) < radio_de(*a)).map(|(a, _)| *a)
}

pub fn mostrar(ui: &mut Ui, cx: &mut Cx) {
    let s = cx.s;
    let t = s.viewport.view_toggles.clone();
    ui.horizontal(|ui| {
        for (clave, icono, valor, ayuda) in [
            ("onion_skin", "onion", t.onion_skin, "Papel cebolla"),
            ("grid", "grid", t.grid, "Cuadricula"),
            ("light_table", "lighttable", t.light_table, "Mesa de luz"),
            ("lock_guides", "lock", t.lock_guides, "Bloquear guias"),
            ("mirrored", "mirror", t.mirrored, "Vista espejo"),
        ] {
            if boton_icono(ui, icono, 22.0, valor, ayuda).clicked() {
                cx.cmd(UiCommand::SetViewportToggle { key: clave.into(), value: !valor });
            }
        }
        ui.separator();
        if boton_icono(ui, "reset_view", 22.0, false, "Restablecer la camara").clicked() {
            cx.cmd(UiCommand::ResetViewportView);
        }
    });
    let alto_estado = 20.0;
    let avail = ui.available_size();
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(avail.x, (avail.y - alto_estado).max(40.0)), Sense::click_and_drag());
    crate::estado::registrar("lienzo_camara", rect);
    let pintor = ui.painter_at(rect);
    pintor.rect_filled(rect, 0.0, Color32::from_rgb(0x14, 0x15, 0x18));
    let img = &s.viewport.frame_image;
    let dim = [img.width as f32, img.height as f32];
    let vista = Vista::nueva(rect, dim, &t);
    let tex = cx.st.textura(ui.ctx(), "viewport", img, egui::TextureOptions::LINEAR);
    // lienzo texturizado (cuadrilatero: admite giro y espejo)
    let mut malla = Mesh::with_texture(tex);
    let esq = [[0.0, 0.0], [dim[0], 0.0], [dim[0], dim[1]], [0.0, dim[1]]];
    let uv = [Pos2::new(0.0, 0.0), Pos2::new(1.0, 0.0), Pos2::new(1.0, 1.0), Pos2::new(0.0, 1.0)];
    for i in 0..4 {
        malla.vertices.push(egui::epaint::Vertex { pos: vista.a_pantalla(esq[i]), uv: uv[i], color: Color32::WHITE });
    }
    malla.indices.extend_from_slice(&[0, 1, 2, 0, 2, 3]);
    pintor.add(Shape::mesh(malla));
    pintor.add(Shape::closed_line(esq.iter().map(|p| vista.a_pantalla(*p)).collect(), Stroke::new(1.0, tema::TEXTO_TENUE)));
    if t.grid {
        let paso = 20.0;
        let mut x = 0.0;
        while x <= dim[0] {
            pintor.line_segment([vista.a_pantalla([x, 0.0]), vista.a_pantalla([x, dim[1]])], Stroke::new(1.0, Color32::from_white_alpha(22)));
            x += paso;
        }
        let mut y = 0.0;
        while y <= dim[1] {
            pintor.line_segment([vista.a_pantalla([0.0, y]), vista.a_pantalla([dim[0], y])], Stroke::new(1.0, Color32::from_white_alpha(22)));
            y += paso;
        }
    }
    let activa = cx.s.active_tool.tool.as_str();
    let g = &s.viewport.gizmos;
    let asas = pintar_gizmos(&pintor, &vista, g, activa);

    // ---- interaccion
    let tool = activa.to_string();
    let ptr = resp.interact_pointer_pos();
    if resp.hovered() {
        let scroll = ui.input(|i| i.smooth_scroll_delta.y);
        if scroll.abs() > 0.1 {
            if let Some(p) = ui.input(|i| i.pointer.hover_pos()) {
                zoom_en(cx, &vista, &t, p, (scroll * 0.0025).exp());
            }
        }
    }
    match tool.as_str() {
        "hand" if resp.dragged() => {
            let d = vista.delta_lienzo(resp.drag_delta());
            cx.cmd(UiCommand::SetViewTransform { zoom: t.zoom, pan: [t.pan[0] + d[0], t.pan[1] + d[1]], rotation_deg: t.rotation_deg });
        }
        "zoom" if resp.dragged() => {
            let f = (-resp.drag_delta().y * 0.01).exp();
            if let Some(p) = ptr {
                zoom_en(cx, &vista, &t, p, f);
            }
        }
        "rotate_view" if resp.dragged() => {
            let r = t.rotation_deg + resp.drag_delta().x * 0.5;
            cx.cmd(UiCommand::SetViewTransform { zoom: t.zoom, pan: t.pan, rotation_deg: r });
        }
        _ => {
            let herramienta_de_seleccion = matches!(tool.as_str(), "select" | "transform");
            // clic: elegir la pieza que queda encima en ese punto (o ninguna)
            if herramienta_de_seleccion && resp.clicked() {
                if let Some(p) = ptr {
                    // Alt+clic baja por la pila de piezas que cubren el punto
                    let elegida = if ui.input(|i| i.modifiers.alt) { pieza_siguiente(g, vista.a_lienzo(p), cx.s.selection.selected_layer.as_deref()) } else { pieza_en(g, vista.a_lienzo(p)) };
                    if ui.input(|i| i.modifiers.shift) {
                        // Mayus+clic: suma la pieza a la seleccion o la quita si ya estaba (en el vacio no hace nada)
                        if let Some(nueva) = alternar_capa(&cx.s.selection.layers(), elegida.as_deref()) {
                            cx.cmd(UiCommand::SelectLayers(nueva));
                        }
                    } else if elegida != cx.s.selection.selected_layer || cx.s.selection.layers().len() > 1 {
                        cx.cmd(UiCommand::SelectLayer(elegida));
                    }
                }
            }
            if resp.drag_started() {
                // el agarre se decide donde se pulso, no donde esta el puntero cuando egui da por iniciado el arrastre
                let ptr = ui.input(|i| i.pointer.press_origin()).or(ptr);
                // arrastrar una pieza que aun no esta elegida la elige y la mueve en el mismo gesto
                let mut caja_destino = g.selection_box.clone();
                let mut cambio_de_pieza = false;
                let es_transformar = tool == "transform";
                if herramienta_de_seleccion {
                    if let Some(p) = ptr {
                        let sobre_asa = asa_en(&asas, p).is_some();
                        let dentro_de_la_actual = g.selection_box.as_ref().is_some_and(|b| en_caja(b, vista.a_lienzo(p)));
                        // el anillo fuera de una esquina de la caja de la seleccion es de giro, aunque debajo haya otra pieza
                        let anillo_de_giro = es_transformar && !dentro_de_la_actual &&g.selection_box.as_ref().is_some_and(|b| esquinas(b).iter().any(|e| vista.a_pantalla(*e).distance(p) < RADIO_GIRO_ESQUINA));
                        if !sobre_asa && !dentro_de_la_actual && !anillo_de_giro {
                            if let Some(id) = pieza_en(g, vista.a_lienzo(p)) {
                                caja_destino = g.pick_boxes.iter().find(|b| b.layer_id == id).map(|b| b.bounds.clone());
                                cx.cmd(UiCommand::SelectLayer(Some(id)));
                                cambio_de_pieza = true;
                            }
                        }
                    }
                }
                cx.st.camara.caja_gesto = caja_destino.clone();
                // un arrastre sin agarre (vacio, o fuera de la caja de la seleccion) dibuja una banda
                let mut hay_asa = false;
                let id_banda = resp.id.with("banda");
                if let (Some(p), Some(b)) = (ptr, &caja_destino) {
                    cx.st.camara.arrastrando = true;
                    let asa = if cambio_de_pieza {
                        Some(Asa::Mover)
                    } else {
                        asa_en(&asas, p).or_else(|| {
                            if en_caja(b, vista.a_lienzo(p)) {
                                Some(Asa::Mover)
                            } else if es_transformar && esquinas(b).iter().any(|e| vista.a_pantalla(*e).distance(p) < RADIO_GIRO_ESQUINA) {
                                // fuera de la caja y cerca de una esquina: gira alrededor del pivote (convencion habitual de los editores)
                                Some(Asa::Rotar)
                            } else {
                                None
                            }
                        })
                    };
                    hay_asa = asa.is_some();
                    let id = resp.id.with("asa");
                    ui.data_mut(|d| d.insert_temp(id, asa.map(|a| match a {
                        Asa::Mover => 0u8,
                        Asa::Esquina(i) => 10 + i as u8,
                        Asa::Rotar => 1,
                        Asa::Pivote => 2,
                    })));
                    ui.data_mut(|d| d.insert_temp(resp.id.with("mov"), (p, [0.0f32, 0.0f32])));
                }
                if !hay_asa && herramienta_de_seleccion {
                    cx.st.camara.arrastrando = false;
                    ui.data_mut(|d| d.insert_temp(id_banda, ptr));
                } else {
                    ui.data_mut(|d| d.insert_temp::<Option<Pos2>>(id_banda, None));
                }
            }
            if resp.dragged() && cx.st.camara.arrastrando {
                let id = resp.id.with("asa");
                let codigo: Option<Option<u8>> = ui.data(|d| d.get_temp(id));
                let asa = codigo.flatten().map(|c| match c {
                    0 => Asa::Mover,
                    1 => Asa::Rotar,
                    2 => Asa::Pivote,
                    n => Asa::Esquina((n - 10) as usize),
                });
                // en el cuadro en que se elige la pieza arrastrada aun no hay caja en la instantanea: se usa la del gesto
                let caja_actual = g.selection_box.clone().or_else(|| cx.st.camara.caja_gesto.clone());
                if let (Some(a), Some(b), Some(p)) = (asa, &caja_actual, ptr) {
                    let (mut dx, mut dy, mut dr, mut dsx, mut dsy) = (0.0, 0.0, 0.0, 0.0, 0.0);
                    let mut ancla = None;
                    let mut solo_pivote = false;
                    let mods = ui.input(|i| i.modifiers);
                    let mut d = vista.delta_lienzo(resp.drag_delta());
                    match a {
                        Asa::Pivote => {
                            // el pivote sigue al puntero; la pieza no se toca
                            let pos = vista.a_lienzo(p);
                            cx.borrador(UiCommand::MovePivot { pos, commit: false }, UiCommand::MovePivot { pos, commit: true });
                            solo_pivote = true;
                        }
                        Asa::Mover => {
                            let id_mov = resp.id.with("mov");
                            let (origen, aplicado): (Pos2, [f32; 2]) = ui.data(|x| x.get_temp(id_mov)).unwrap_or((p, [0.0, 0.0]));
                            if mods.shift {
                                // Mayus: el desplazamiento total desde donde se pulso se restringe al eje dominante
                                let tot = p - origen;
                                let eje = if tot.x.abs() >= tot.y.abs() { Vec2::new(tot.x, 0.0) } else { Vec2::new(0.0, tot.y) };
                                let objetivo = vista.delta_lienzo(eje);
                                d = [objetivo[0] - aplicado[0], objetivo[1] - aplicado[1]];
                            }
                            dx = d[0];
                            dy = d[1];
                            ui.data_mut(|x| x.insert_temp(id_mov, (origen, [aplicado[0] + dx, aplicado[1] + dy])));
                        }
                        Asa::Rotar => {
                            // gira alrededor del pivote (el centro de la caja salvo que el usuario lo haya movido)
                            let c = vista.a_pantalla(g.pivot.unwrap_or(b.center));
                            let ant = p - resp.drag_delta() - c;
                            let ahora = p - c;
                            let mut da = (ahora.y.atan2(ahora.x) - ant.y.atan2(ant.x)).to_degrees();
                            if t.mirrored {
                                da = -da;
                            }
                            dr = da;
                        }
                        Asa::Esquina(i) => {
                            let (s_, c_) = b.rotation_deg.to_radians().sin_cos();
                            let lx = d[0] * c_ + d[1] * s_;
                            let ly = -d[0] * s_ + d[1] * c_;
                            let signo = [[-1.0, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0]][i];
                            dsx = lx * signo[0] / (2.0 * b.half_size[0]).max(1.0);
                            dsy = ly * signo[1] / (2.0 * b.half_size[1]).max(1.0);
                            // la esquina opuesta se queda donde esta
                            ancla = Some(esquinas(b)[(i + 2) % 4]);
                            if mods.shift {
                                // Mayus: proporcional, con el cambio relativo mayor de los dos ejes
                                let m = if dsx.abs() >= dsy.abs() { dsx } else { dsy };
                                dsx = m;
                                dsy = m;
                            }
                            if mods.alt {
                                // Alt: desde el centro; la esquina sigue al puntero porque el lado opuesto se mueve igual
                                dsx *= 2.0;
                                dsy *= 2.0;
                                ancla = Some(b.center);
                            }
                        }
                    }
                    if !solo_pivote {
                        cx.borrador(
                            UiCommand::TransformSelectionDraft { dx, dy, d_rot: dr, d_sx: dsx, d_sy: dsy, anchor: ancla, commit: false },
                            UiCommand::TransformSelectionDraft { dx: 0.0, dy: 0.0, d_rot: 0.0, d_sx: 0.0, d_sy: 0.0, anchor: None, commit: true },
                        );
                    }
                }
            }
            // banda: se dibuja mientras dura el arrastre y al soltar elige la pieza de encima que toca
            let id_banda = resp.id.with("banda");
            let origen_banda: Option<Option<Pos2>> = ui.data(|d| d.get_temp(id_banda));
            if let (Some(Some(o)), Some(p)) = (origen_banda, ptr.or_else(|| ui.input(|i| i.pointer.latest_pos()))) {
                let banda = Rect::from_two_pos(o, p);
                if resp.dragged() {
                    pintor.rect_filled(banda, 0.0, tema::ACENTO.gamma_multiply(0.15));
                    pintor.rect_stroke(banda, 0.0, Stroke::new(1.0, tema::ACENTO), egui::StrokeKind::Inside);
                }
                if resp.drag_stopped() {
                    let elegida = g.pick_boxes.iter().rev().find(|c| {
                        let pts = esquinas(&c.bounds).map(|e| vista.a_pantalla(e));
                        Rect::from_points(&pts).intersects(banda)
                    });
                    let id = elegida.map(|c| c.layer_id.clone());
                    if id != cx.s.selection.selected_layer {
                        cx.cmd(UiCommand::SelectLayer(id));
                    }
                }
            }
            if resp.drag_stopped() {
                cx.st.camara.arrastrando = false;
                ui.data_mut(|d| d.insert_temp::<Option<Pos2>>(id_banda, None));
            }
            // las demas piezas de una seleccion multiple se marcan con un contorno (la principal lleva la caja con asas)
            for id in cx.s.selection.layers().iter().filter(|l| Some(*l) != cx.s.selection.selected_layer.as_ref()) {
                if let Some(c) = g.pick_boxes.iter().find(|c| &c.layer_id == id) {
                    let pts = esquinas(&c.bounds).map(|e| vista.a_pantalla(e));
                    pintor.add(egui::Shape::closed_line(pts.to_vec(), Stroke::new(1.5, tema::ACENTO)));
                }
            }
            // Escape con la camara enfocada suelta la seleccion
            let con_seleccion = cx.s.selection.selected_layer.is_some() || !cx.s.selection.selected_nodes.is_empty();
            if con_seleccion && cx.st.flyout.is_none() && cx.st.enfocado == Some(pegcraft_ui_contract::panels::CAMERA) && !ui.ctx().egui_wants_keyboard_input() && ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                cx.cmd(UiCommand::SelectLayer(None));
            }
        }
    }
    // ---- barra de estado
    ui.horizontal(|ui| {
        ui.set_height(alto_estado);
        ui.label(egui::RichText::new(format!("{:.0} %", t.zoom * 100.0)).monospace());
        ui.separator();
        ui.label(&t.color_space_label);
        ui.separator();
        let nombre = herramienta(activa).map(|h| h.nombre).unwrap_or(activa);
        ui.label(nombre);
        ui.separator();
        ui.label(egui::RichText::new(format!("Fr {}", s.scene_meta.current_frame)).monospace());
    });
}

fn zoom_en(cx: &mut Cx, vista: &Vista, t: &ViewToggles, p: Pos2, factor: f32) {
    let nuevo = (t.zoom * factor).clamp(0.05, 64.0);
    let antes = vista.a_lienzo(p);
    let mut v2 = *vista;
    v2.escala = vista.escala / t.zoom * nuevo;
    let despues = v2.a_lienzo(p);
    let pan = [t.pan[0] + (despues[0] - antes[0]), t.pan[1] + (despues[1] - antes[1])];
    cx.cmd(UiCommand::SetViewTransform { zoom: nuevo, pan, rotation_deg: t.rotation_deg });
}

fn pintar_gizmos(pintor: &egui::Painter, vista: &Vista, g: &Gizmos, tool: &str) -> Vec<(Asa, Pos2)> {
    let mut asas = Vec::new();
    let color = tema::ACENTO;
    if let Some(b) = &g.selection_box {
        // el pivote va primero: si cae sobre una esquina o el centro, manda el pivote
        if tool == "transform" {
            if let Some(pv) = g.pivot {
                asas.push((Asa::Pivote, vista.a_pantalla(pv)));
            }
        }
        let e = esquinas(b);
        let pts: Vec<Pos2> = e.iter().map(|p| vista.a_pantalla(*p)).collect();
        pintor.add(Shape::closed_line(pts.clone(), Stroke::new(1.5, color)));
        // solo Transformar lleva asas: Seleccionar elige y mueve
        if tool == "transform" {
            for (i, p) in pts.iter().enumerate() {
                pintor.rect_filled(Rect::from_center_size(*p, Vec2::splat(8.0)), 1.0, color);
                asas.push((Asa::Esquina(i), *p));
            }
            // asa de rotacion: sobre el borde superior
            let m = pts[0].lerp(pts[1], 0.5);
            let c = pts[0].lerp(pts[2], 0.5);
            let dir = (m - c).normalized();
            let r = m + dir * 18.0;
            pintor.line_segment([m, r], Stroke::new(1.0, color));
            pintor.circle_filled(r, 4.5, color);
            asas.push((Asa::Rotar, r));
        }
    }
    if g.ik_chain.len() > 1 {
        let pts: Vec<Pos2> = g.ik_chain.iter().map(|p| vista.a_pantalla(*p)).collect();
        pintor.add(Shape::line(pts.clone(), Stroke::new(2.0, tema::AMARILLO)));
        for p in pts {
            pintor.circle_filled(p, 3.5, tema::AMARILLO);
        }
    }
    if let Some(pv) = g.pivot {
        let p = vista.a_pantalla(pv);
        pintor.circle_stroke(p, 6.0, Stroke::new(1.5, tema::CABEZAL));
        pintor.line_segment([p - Vec2::new(9.0, 0.0), p + Vec2::new(9.0, 0.0)], Stroke::new(1.0, tema::CABEZAL));
        pintor.line_segment([p - Vec2::new(0.0, 9.0), p + Vec2::new(0.0, 9.0)], Stroke::new(1.0, tema::CABEZAL));
    }
    asas
}
