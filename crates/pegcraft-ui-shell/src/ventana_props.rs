//! Ventana flotante de propiedades de capa/nodo, con pestanas.
//!
//! Disposicion y funcion tomadas de lo observado en el programa de referencia (ventana flotante con pestanas por tipo de
//! propiedad; los valores se escriben y se confirman al salir del campo), con textos e iconos propios. Las pestanas salen de
//! las secciones del esquema `NodePropertySchema` del backend: un nodo solo muestra las que tiene.
//!
//! Regla de edicion: escribir en un campo no envia nada; al salir del campo (clic fuera, Tab o Intro) se envia UN
//! `SetNodeProperty { commit: true }`, o sea un paso de deshacer por campo confirmado. Escape descarta lo escrito.

use crate::estado::{editar_valor, registrar, seccion, Cx};
use crate::tema;
use egui::{Context, Id, Key, Pos2, TextEdit, Ui};
use pegcraft_ui_contract::{ControlKind, PropertyControl, PropertySection, PropertyValue, UiCommand};

/// Rotulo de una pestana a partir del id de la seccion que manda el backend (sin id conocido, el titulo tal cual).
pub fn titulo_pestana(sec: &PropertySection) -> String {
    match sec.id.as_str() {
        "transform" => "Transformacion".into(),
        "aspecto" | "appearance" => "Dibujo".into(),
        "avanzado" | "advanced" => "Avanzado".into(),
        "parameters" => "Parametros".into(),
        _ => sec.title.clone(),
    }
}

/// Texto de un numero para un campo: hasta 4 decimales, sin ceros de sobra.
fn formatear(v: &PropertyValue) -> String {
    match v {
        PropertyValue::Float(f) => {
            let t = format!("{f:.4}");
            let t = t.trim_end_matches('0').trim_end_matches('.');
            if t.is_empty() || t == "-" || t == "-0" {
                "0".into()
            } else {
                t.to_string()
            }
        }
        PropertyValue::Int(i) => i.to_string(),
        _ => String::new(),
    }
}

/// Lo escrito como valor del mismo tipo que el actual (coma o punto decimal).
fn interpretar(texto: &str, actual: &PropertyValue) -> Option<PropertyValue> {
    let t = texto.trim().replace(',', ".");
    match actual {
        PropertyValue::Float(_) => t.parse::<f64>().ok().filter(|v| v.is_finite()).map(PropertyValue::Float),
        PropertyValue::Int(_) => t.parse::<f64>().ok().filter(|v| v.is_finite()).map(|v| PropertyValue::Int(v.round() as i64)),
        _ => None,
    }
}

fn es_numerico(c: &PropertyControl) -> bool {
    matches!((&c.kind, &c.value), (ControlKind::Number { .. } | ControlKind::Slider { .. }, PropertyValue::Float(_) | PropertyValue::Int(_)))
}

/// Un campo numerico que confirma al salir. Devuelve el valor nuevo si hay que enviarlo.
fn campo_numerico(ui: &mut Ui, cx: &mut Cx, nodo: &str, c: &PropertyControl) -> Option<PropertyValue> {
    let id = Id::unique(("props_campo", nodo, &c.key));
    let clave = format!("{nodo}\u{1}{}", c.key);
    let en_edicion = cx.st.props_buffers.get(&clave).cloned();
    let mut texto = en_edicion.clone().unwrap_or_else(|| formatear(&c.value));
    let r = ui.add(TextEdit::singleline(&mut texto).id(id).desired_width(78.0));
    registrar(format!("props:campo:{}", c.key), r.rect);
    if r.changed() {
        cx.st.props_buffers.insert(clave.clone(), texto);
    }
    if !r.has_focus() && !r.lost_focus() {
        // un texto a medio escribir de un campo que ya no tiene el foco (cambio de pestana o de nodo) se descarta
        cx.st.props_buffers.remove(&clave);
    }
    if r.lost_focus() {
        let descartar = ui.input(|i| i.key_pressed(Key::Escape));
        if let Some(escrito) = cx.st.props_buffers.remove(&clave) {
            if descartar {
                return None;
            }
            return match interpretar(&escrito, &c.value) {
                Some(v) if v != c.value => Some(v),
                Some(_) => None,
                None => {
                    cx.st.ultimo_rechazo = Some(format!("{}: '{}' no es un numero", c.label, escrito.trim()));
                    None
                }
            };
        }
    }
    None
}

/// Dibuja la ventana si esta abierta. Los cambios salen como comandos por `cx`.
pub fn ventana(ctx: &Context, cx: &mut Cx) {
    if !cx.st.props_abierta {
        return;
    }
    let sch = cx.s.node_properties.clone();
    let titulo = match &sch {
        Some(s) => format!("Propiedades de capa : {}", s.title),
        None => "Propiedades de capa".to_string(),
    };
    let mut cerrar = false;
    let resp = egui::Window::new(titulo).id(Id::unique("ventana_propiedades")).default_pos(Pos2::new(380.0, 120.0)).default_width(300.0).resizable(true).collapsible(false).show(ctx, |ui| {
        let Some(sch) = &sch else {
            seccion(ui, "Selecciona un nodo o una capa");
            let r = ui.button("Cerrar");
            registrar("props:cerrar", r.rect);
            if r.clicked() {
                cerrar = true;
            }
            return;
        };
        cabecera(ui, cx, sch.node_id.as_str());
        ui.separator();
        // pestana activa: la elegida si el nodo la tiene; si no, la primera
        let activa = cx.st.props_tab.clone().filter(|t| sch.sections.iter().any(|s| &s.id == t)).or_else(|| sch.sections.first().map(|s| s.id.clone()));
        ui.horizontal(|ui| {
            for sec in &sch.sections {
                let marcada = activa.as_deref() == Some(sec.id.as_str());
                let r = ui.selectable_label(marcada, titulo_pestana(sec));
                registrar(format!("props:tab:{}", sec.id), r.rect);
                if r.clicked() {
                    cx.st.props_tab = Some(sec.id.clone());
                }
            }
        });
        ui.separator();
        if let Some(sec) = sch.sections.iter().find(|s| Some(&s.id) == activa.as_ref()) {
            egui::Grid::new(("props_grid", &sch.node_id, &sec.id)).num_columns(3).spacing([8.0, 6.0]).show(ui, |ui| {
                for c in &sec.controls {
                    ui.label(&c.label);
                    let mk = |v: PropertyValue| UiCommand::SetNodeProperty { node_id: sch.node_id.clone(), key: c.key.clone(), value: v, commit: true };
                    if es_numerico(c) {
                        if let Some(v) = campo_numerico(ui, cx, &sch.node_id, c) {
                            cx.cmd(mk(v));
                        }
                    } else if let Some((v, _)) = editar_valor(ui, &c.kind, &c.value) {
                        cx.cmd(mk(v));
                    }
                    match sch.defaults.get(&c.key) {
                        Some(d) if *d != c.value => {
                            let r = ui.small_button("Restablecer");
                            registrar(format!("props:reset:{}", c.key), r.rect);
                            if r.clicked() {
                                cx.cmd(mk(d.clone()));
                            }
                        }
                        _ => {
                            ui.label("");
                        }
                    }
                    ui.end_row();
                }
            });
        }
        ui.separator();
        let r = ui.button("Cerrar");
        registrar("props:cerrar", r.rect);
        if r.clicked() {
            cerrar = true;
        }
    });
    if let Some(r) = &resp {
        registrar("ventana_propiedades", r.response.rect);
    }
    if cerrar {
        cx.st.props_abierta = false;
    }
}

/// Fila superior: habilitar el nodo y mostrar/ocultar su capa.
fn cabecera(ui: &mut Ui, cx: &mut Cx, nodo: &str) {
    ui.horizontal(|ui| {
        if let Some(n) = cx.s.node_graph.nodes.iter().find(|n| n.id == nodo) {
            let mut on = n.enabled;
            let r = ui.checkbox(&mut on, "Habilitar");
            registrar("props:habilitar", r.rect);
            if r.changed() {
                cx.cmd(UiCommand::ToggleNodeEnabled(vec![nodo.to_string()]));
            }
        }
        if let Some(l) = cx.s.selection.selected_layer.as_deref().and_then(|id| cx.s.timeline.layers.iter().find(|l| l.id == id)) {
            let mut v = l.visible;
            let r = ui.checkbox(&mut v, "Visible");
            registrar("props:visible", r.rect);
            if r.changed() {
                cx.cmd(UiCommand::SetLayerVisibility { layer_id: l.id.clone(), visible: v });
            }
            if l.locked {
                ui.label(egui::RichText::new("bloqueada").color(tema::TEXTO_TENUE).small());
            }
        }
    });
}
