//! Camara: modificadores de Transformar (Mayus, Alt), Seleccionar solo elige, elegir la pieza de debajo, Escape, banda,
//! pivote que no tapa piezas chicas y Escape en un campo numerico. Se mide con comandos y posiciones del lienzo.

mod comun;

use comun::{cuenta, Banco};
use egui::{Event, Key, Modifiers, Pos2, Vec2};
use pegcraft_ui_contract::{OrientedBox, StudioBackend, UiCommand};
use pegcraft_ui_ir::SceneIrBackend;
use pegcraft_ui_mock::MockBackend;
use pegcraft_ui_shell::estado::rect_de;
use pegcraft_ui_shell::paneles::camara::{en_caja, esquinas, Vista};
use std::path::PathBuf;

fn ejemplo() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../pegcraft-ui-ir/ejemplos/escena_basica.json")
}

fn vista_camara(b: &Banco) -> Vista {
    let img = &b.snap().viewport.frame_image;
    Vista::nueva(rect_de("lienzo_camara").expect("camara abierta"), [img.width as f32, img.height as f32], &b.snap().viewport.view_toggles)
}

fn caja(b: &Banco) -> OrientedBox {
    b.snap().viewport.gizmos.selection_box.clone().expect("hay caja de seleccion")
}

fn dist(a: [f32; 2], b: [f32; 2]) -> f32 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2)).sqrt()
}

type Borrador = (f32, f32, f32, f32, f32, Option<[f32; 2]>);

fn borradores(b: &Banco) -> Vec<Borrador> {
    b.todos.iter().filter_map(|c| if let UiCommand::TransformSelectionDraft { dx, dy, d_rot, d_sx, d_sy, anchor, .. } = c { Some((*dx, *dy, *d_rot, *d_sx, *d_sy, *anchor)) } else { None }).collect()
}

/// Banco con la herramienta dada y una pieza chica elegida (mock) o una forma creada (scene_ir).
fn preparar(be: &str, tool: &str) -> Banco {
    let b: Box<dyn StudioBackend> = if be == "mock" { Box::new(MockBackend::new()) } else { Box::new(SceneIrBackend::abrir(&ejemplo()).unwrap()) };
    let mut b = Banco::con(b);
    if be == "mock" {
        b.dispatch(UiCommand::SwitchWorkspace("Default".into()));
        b.dispatch(UiCommand::SelectTool(tool.into()));
        let ancho = b.snap().viewport.frame_image.width as f32;
        let p = b.snap().viewport.gizmos.pick_boxes.iter().find(|p| p.bounds.half_size[0] < ancho / 5.0 && p.bounds.half_size[0] > 8.0).cloned().expect("pieza chica");
        let v = vista_camara(&b);
        b.clic(v.a_pantalla(p.bounds.center));
        assert_eq!(b.snap().selection.selected_layer.as_deref(), Some(p.layer_id.as_str()));
    } else {
        b.dispatch(UiCommand::SwitchWorkspace("Compositing".into()));
        b.dispatch(UiCommand::CreateNode { template_id: "rect".into(), pos: [10.0, 10.0] });
        b.dispatch(UiCommand::SwitchWorkspace("Default".into()));
        b.dispatch(UiCommand::SelectTool(tool.into()));
    }
    b.asentar(3);
    b.tomar();
    b
}

const MAYUS: Modifiers = Modifiers { alt: false, ctrl: false, shift: true, mac_cmd: false, command: false };
const ALT: Modifiers = Modifiers { alt: true, ctrl: false, shift: false, mac_cmd: false, command: false };

// ---- 11: Mayus y Alt al transformar

#[test]
fn con_mayus_la_esquina_escala_proporcional_y_sin_mayus_no() {
    for be in ["mock", "scene_ir"] {
        let mut b = preparar(be, "transform");
        let v = vista_camara(&b);
        let asa = v.a_pantalla(esquinas(&caja(&b))[2]);
        b.arrastrar(asa, asa + Vec2::new(40.0, 8.0), 6);
        let libres = borradores(&b);
        assert!(libres.iter().any(|d| (d.3 - d.4).abs() > 1e-4), "{be}: sin Mayus la escala es libre ({libres:?})");
        b.dispatch(UiCommand::Undo);
        b.tomar();
        let v = vista_camara(&b);
        let asa = v.a_pantalla(esquinas(&caja(&b))[2]);
        b.arrastrar_con(asa, asa + Vec2::new(40.0, 8.0), 6, MAYUS);
        let prop = borradores(&b);
        assert!(prop.iter().any(|d| d.3.abs() > 1e-4), "{be}: hubo escala");
        assert!(prop.iter().all(|d| (d.3 - d.4).abs() < 1e-6), "{be}: con Mayus d_sx == d_sy ({prop:?})");
    }
}

#[test]
fn con_alt_la_escala_es_desde_el_centro_y_la_esquina_sigue_al_puntero() {
    for be in ["mock", "scene_ir"] {
        let mut b = preparar(be, "transform");
        let v = vista_camara(&b);
        let c0 = caja(&b);
        let asa = v.a_pantalla(esquinas(&c0)[2]);
        b.arrastrar_con(asa, asa + Vec2::new(24.0, 24.0), 6, ALT);
        let d = borradores(&b);
        assert!(d.iter().filter(|x| x.3 > 0.0).count() >= 3, "{be}: hubo escala ({d:?})");
        assert!(d.iter().filter(|x| x.3 != 0.0).all(|x| x.5.is_some_and(|a| dist(a, c0.center) < 0.5)), "{be}: el ancla es el centro de la caja ({d:?})");
        if be == "scene_ir" {
            let c1 = caja(&b);
            assert!(dist(c1.center, c0.center) < 0.5, "{be}: el centro no se mueve: {:?} -> {:?}", c0.center, c1.center);
            let esp = v.a_pantalla(esquinas(&c1)[2]);
            assert!((esp - (asa + Vec2::new(24.0, 24.0))).length() < 6.0, "{be}: la esquina sigue al puntero (hasta el umbral de arrastre de egui) ({esp:?} contra {:?})", asa + Vec2::new(24.0, 24.0));
        }
    }
}

#[test]
fn con_mayus_y_alt_a_la_vez_escala_proporcional_desde_el_centro() {
    let mut b = preparar("scene_ir", "transform");
    let v = vista_camara(&b);
    let c0 = caja(&b);
    let asa = v.a_pantalla(esquinas(&c0)[2]);
    b.arrastrar_con(asa, asa + Vec2::new(30.0, 6.0), 6, Modifiers { alt: true, shift: true, ..Modifiers::NONE });
    let d = borradores(&b);
    assert!(d.iter().all(|x| (x.3 - x.4).abs() < 1e-6) && d.iter().any(|x| x.3 > 0.0), "{d:?}");
    assert!(dist(caja(&b).center, c0.center) < 0.5);
}

#[test]
fn mover_con_mayus_se_restringe_al_eje_dominante() {
    for be in ["mock", "scene_ir"] {
        let mut b = preparar(be, "transform");
        let v = vista_camara(&b);
        let c0 = caja(&b);
        // dentro de la caja, lejos de asas y del pivote
        let p = v.a_pantalla([c0.center[0] + c0.half_size[0] * 0.5, c0.center[1] + c0.half_size[1] * 0.5]);
        b.arrastrar_con(p, p + Vec2::new(40.0, 9.0), 8, MAYUS);
        let c1 = caja(&b);
        assert!((c1.center[1] - c0.center[1]).abs() < 0.05, "{be}: con Mayus no hay desplazamiento vertical ({:?} -> {:?})", c0.center, c1.center);
        assert!((c1.center[0] - c0.center[0]) > 5.0, "{be}: pero si horizontal");
        // sin Mayus se mueve en los dos ejes
        let mut b = preparar(be, "transform");
        let v = vista_camara(&b);
        let c0 = caja(&b);
        let p = v.a_pantalla([c0.center[0] + c0.half_size[0] * 0.5, c0.center[1] + c0.half_size[1] * 0.5]);
        b.arrastrar(p, p + Vec2::new(40.0, 9.0), 8);
        assert!((caja(&b).center[1] - c0.center[1]).abs() > 1.0, "{be}: sin Mayus tambien vertical");
    }
}

// ---- 18: Seleccionar solo elige y mueve

#[test]
fn seleccionar_no_escala_ni_gira_pero_transformar_si() {
    for be in ["mock", "scene_ir"] {
        let mut b = preparar(be, "select");
        let v = vista_camara(&b);
        let c0 = caja(&b);
        let e = esquinas(&c0);
        // una esquina (que en Transformar es un asa) y el anillo de giro fuera de ella
        let esq = v.a_pantalla(e[2]);
        b.arrastrar(esq, esq + Vec2::new(30.0, 30.0), 6);
        let c1 = caja(&b);
        assert!((c1.half_size[0] - c0.half_size[0]).abs() < 0.01 && (c1.rotation_deg - c0.rotation_deg).abs() < 0.01, "{be}: la caja conserva tamano y giro");
        let fuera = v.a_pantalla(esquinas(&c1)[2]) + (esq - v.a_pantalla(c0.center)).normalized() * 22.0;
        b.arrastrar(fuera, fuera + Vec2::new(0.0, 30.0), 6);
        let d = borradores(&b);
        assert!(d.iter().all(|x| x.2 == 0.0 && x.3 == 0.0 && x.4 == 0.0), "{be}: Seleccionar no gira ni escala ({d:?})");
        // el control: con Transformar la misma esquina escala
        let mut t = preparar(be, "transform");
        let v = vista_camara(&t);
        let asa = v.a_pantalla(esquinas(&caja(&t))[2]);
        t.arrastrar(asa, asa + Vec2::new(30.0, 30.0), 6);
        assert!(borradores(&t).iter().any(|x| x.3 != 0.0), "{be}: Transformar sigue escalando");
    }
}

// ---- 19: pieza de debajo y pivote que no tapa piezas chicas

#[test]
fn alt_clic_elige_la_pieza_de_debajo_y_cicla() {
    let mut b = preparar("mock", "select");
    let g = b.snap().viewport.gizmos.clone();
    // un punto cubierto por dos o mas piezas
    let mut punto = None;
    'o: for (i, a) in g.pick_boxes.iter().enumerate() {
        for c in g.pick_boxes.iter().skip(i + 1) {
            if en_caja(&c.bounds, a.bounds.center) && en_caja(&a.bounds, a.bounds.center) {
                punto = Some(a.bounds.center);
                break 'o;
            }
        }
    }
    let p = punto.expect("hay piezas superpuestas");
    let apiladas: Vec<String> = g.pick_boxes.iter().rev().filter(|x| en_caja(&x.bounds, p)).map(|x| x.layer_id.clone()).collect();
    assert!(apiladas.len() >= 2, "{apiladas:?}");
    let v = vista_camara(&b);
    let pt = v.a_pantalla(p);
    b.clic(pt);
    assert_eq!(b.snap().selection.selected_layer.as_deref(), Some(apiladas[0].as_str()), "un clic elige la de encima");
    b.clic_con(pt, egui::PointerButton::Primary, ALT);
    assert_eq!(b.snap().selection.selected_layer.as_deref(), Some(apiladas[1].as_str()), "Alt+clic elige la de debajo");
    for _ in 1..apiladas.len() {
        b.clic_con(pt, egui::PointerButton::Primary, ALT);
    }
    assert_eq!(b.snap().selection.selected_layer.as_deref(), Some(apiladas[0].as_str()), "Alt+clic da la vuelta a la pila");
}

#[test]
fn el_agarre_del_pivote_no_tapa_el_resto_de_una_pieza_chica() {
    let mut b = preparar("mock", "transform");
    let v = vista_camara(&b);
    let c0 = caja(&b);
    let pivote = b.snap().viewport.gizmos.pivot.expect("pivote");
    let centro = v.a_pantalla(pivote);
    let medio_ancho = c0.half_size[0] * v.escala;
    assert!(medio_ancho >= 9.0, "la pieza chica mide {medio_ancho} px de semiancho: la prueba no mide nada");
    // a 7 px del pivote sigue dentro de la pieza: mueve la pieza, no el pivote
    let p = centro + Vec2::new(7.0, 0.0);
    b.arrastrar(p, p + Vec2::new(0.0, 20.0), 6);
    assert_eq!(cuenta(&b.todos, "MovePivot"), 0, "a 7 px el arrastre no es del pivote: {:?}", b.todos.iter().map(|c| c.variant_name()).collect::<Vec<_>>());
    assert!(dist(caja(&b).center, c0.center) > 5.0, "la pieza se movio");
    // en el pivote mismo sigue moviendo el pivote
    b.tomar();
    let v = vista_camara(&b);
    let pv = v.a_pantalla(b.snap().viewport.gizmos.pivot.unwrap());
    b.arrastrar(pv, pv + Vec2::new(10.0, 0.0), 4);
    assert!(cuenta(&b.todos, "MovePivot") >= 2, "el pivote se agarra en su centro");
}

// ---- 20: Escape y banda

#[test]
fn escape_con_la_camara_enfocada_quita_la_seleccion() {
    for be in ["mock", "scene_ir"] {
        let mut b = preparar(be, "select");
        let v = vista_camara(&b);
        let c = v.a_pantalla(caja(&b).center);
        b.clic(c);
        let antes = b.snap().selection.clone();
        assert!(antes.selected_layer.is_some() || !antes.selected_nodes.is_empty(), "{be}: hay seleccion");
        b.tecla(Key::Escape, Modifiers::NONE);
        let ahora = &b.snap().selection;
        assert!(ahora.selected_layer.is_none() && ahora.selected_nodes.is_empty(), "{be}: Escape suelta ({ahora:?})");
    }
}

#[test]
fn una_banda_en_el_vacio_elige_la_pieza_que_toca_sin_transformar_nada() {
    let mut b = preparar("mock", "select");
    b.dispatch(UiCommand::SelectLayer(None));
    b.tomar();
    let v = vista_camara(&b);
    let r = rect_de("lienzo_camara").unwrap();
    let pieza = b.snap().viewport.gizmos.pick_boxes.iter().find(|p| p.bounds.half_size[0] > 8.0 && p.bounds.half_size[0] < 80.0).cloned().expect("pieza");
    let centro = v.a_pantalla(pieza.bounds.center);
    let origen = Pos2::new(r.left() + 3.0, r.top() + 3.0);
    // el origen esta fuera de toda pieza
    assert!(b.snap().viewport.gizmos.pick_boxes.iter().all(|p| !en_caja(&p.bounds, v.a_lienzo(origen))));
    b.arrastrar(origen, centro + Vec2::new(6.0, 6.0), 8);
    assert!(b.snap().selection.selected_layer.is_some(), "la banda eligio algo");
    assert_eq!(cuenta(&b.todos, "TransformSelectionDraft"), 0, "la banda no transforma");
    assert_eq!(cuenta(&b.todos, "SetViewTransform"), 0, "la banda no mueve la vista");
}

// ---- 21: Escape en un campo numerico

#[test]
fn escape_en_un_campo_numerico_cancela_y_conserva_el_valor() {
    let cambios = escribir_999_y_terminar(Key::Escape);
    assert!(cambios.is_empty(), "Escape cancela: no se aplica nada ({cambios:?})");
}

#[test]
fn intro_en_un_campo_numerico_aplica_lo_escrito_con_el_tope() {
    let cambios = escribir_999_y_terminar(Key::Enter);
    assert_eq!(cambios, vec![pegcraft_ui_contract::PropertyValue::Float(500.0)], "Intro confirma una sola vez, con el tope");
}

/// Hace clic en un campo numerico (100, tope 500), escribe 999 y termina con `tecla`; devuelve los valores aplicados.
fn escribir_999_y_terminar(tecla: Key) -> Vec<pegcraft_ui_contract::PropertyValue> {
    use egui::{Context, RawInput, Rect};
    use pegcraft_ui_contract::{ControlKind, PropertyValue};
    let ctx = Context::default();
    let kind = ControlKind::Number { min: 0.0, max: 500.0, step: 1.0 };
    let valor = PropertyValue::Float(100.0);
    let area = std::cell::Cell::new(Rect::NOTHING);
    let mut t = 0.0;
    let mut cuadro = |eventos: Vec<Event>| -> Vec<PropertyValue> {
        let mut raw = RawInput::default();
        raw.screen_rect = Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(400.0, 200.0)));
        t += 1.0 / 60.0;
        raw.time = Some(t);
        raw.events = eventos;
        let mut sal = Vec::new();
        let mut salida = ctx.run_ui(raw, |ui| {
            let ini = ui.cursor().min;
            if let Some((v, _)) = pegcraft_ui_shell::estado::editar_valor(ui, &kind, &valor) {
                sal.push(v);
            }
            area.set(Rect::from_min_max(ini, ui.min_rect().max));
        });
        salida.textures_delta.clear();
        sal
    };
    for _ in 0..3 {
        cuadro(vec![]);
    }
    let c = area.get().center();
    cuadro(vec![Event::PointerMoved(c)]);
    cuadro(vec![Event::PointerButton { pos: c, button: egui::PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE }]);
    cuadro(vec![Event::PointerButton { pos: c, button: egui::PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE }]);
    let mut cambios = Vec::new();
    cambios.extend(cuadro(vec![]));
    cambios.extend(cuadro(vec![Event::Text("999".into())]));
    cambios.extend(cuadro(vec![Event::Key { key: tecla, physical_key: Some(tecla), pressed: true, repeat: false, modifiers: Modifiers::NONE }]));
    cambios.extend(cuadro(vec![Event::Key { key: tecla, physical_key: Some(tecla), pressed: false, repeat: false, modifiers: Modifiers::NONE }]));
    for _ in 0..3 {
        cambios.extend(cuadro(vec![]));
    }
    cambios
}
