//! Restos del QA del 02-12 (hallazgos 17, 20, 22 y repintado del motor ocupado): repintado mientras el motor trabaja, rechazos en el
//! registro de mensajes, pestanas con tope de ancho y menu de las que no caben, y seleccion multiple en camara y nodos.
//! Se miden rectangulos registrados, comandos emitidos y estado del contrato, no textos que el componente escribe.

mod comun;

use comun::{cuenta, hay, Banco};
use egui::{Modifiers, Rect};
use pegcraft_ui_contract::{panels, CommandResult, StudioBackend, StudioSnapshot, UiCommand};
use pegcraft_ui_mock::MockBackend;
use pegcraft_ui_shell::app::TAB_ANCHO_MAX;
use pegcraft_ui_shell::estado::{rect_de, registrados};
use pegcraft_ui_shell::paneles::camara::{pieza_en, Vista};
use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

const MAYUS: Modifiers = Modifiers { alt: false, ctrl: false, shift: true, mac_cmd: false, command: false };

/// Un motor que dice si esta ocupado segun un interruptor compartido con la prueba.
struct Ocupable {
    dentro: MockBackend,
    ocupado: Rc<Cell<bool>>,
}

impl StudioBackend for Ocupable {
    fn snapshot(&self) -> &StudioSnapshot {
        self.dentro.snapshot()
    }
    fn dispatch(&mut self, cmd: UiCommand) -> CommandResult {
        self.dentro.dispatch(cmd)
    }
    fn ocupado(&self) -> bool {
        self.ocupado.get()
    }
}

// ---- repintado mientras el motor trabaja

#[test]
fn mientras_el_motor_esta_ocupado_la_interfaz_pide_repintar_pronto_y_en_reposo_no() {
    let interruptor = Rc::new(Cell::new(false));
    let mut b = Banco::con(Box::new(Ocupable { dentro: MockBackend::new(), ocupado: interruptor.clone() }));
    b.asentar(10);
    assert!(b.ultimo_repinte > Duration::from_secs(1), "en reposo no hay repintado constante: {:?}", b.ultimo_repinte);
    interruptor.set(true);
    b.asentar(2);
    assert!(b.ultimo_repinte <= Duration::from_millis(100), "ocupado: pide repintar en <= 100 ms para recoger el resultado, pidio {:?}", b.ultimo_repinte);
    interruptor.set(false);
    b.asentar(2);
    assert!(b.ultimo_repinte > Duration::from_secs(1), "al terminar vuelve al reposo: {:?}", b.ultimo_repinte);
}

// ---- 17: los rechazos quedan en el registro de mensajes

/// Banco con la pestana del registro de mensajes al frente (en Default comparte grupo con las paletas).
fn banco_con_registro() -> Banco {
    let mut b = Banco::nuevo();
    assert!(b.shell.paneles_visibles().contains(&panels::MESSAGE_LOG), "el espacio Default trae el registro de mensajes");
    assert!(b.shell.activar_pestana(panels::MESSAGE_LOG));
    b.asentar(3);
    assert!(rect_de(&format!("panel:{}", panels::MESSAGE_LOG)).is_some(), "el registro quedo a la vista");
    b
}

#[test]
fn un_rechazo_queda_en_el_registro_de_mensajes_aunque_la_barra_de_estado_ya_lo_retiro() {
    let mut b = banco_con_registro();
    assert!(registrados("registro:rechazo:").is_empty(), "sin rechazos no hay filas de rechazo");
    b.shell.dispatch(UiCommand::CustomAction("file.save".into()));
    b.asentar(3);
    let filas = registrados("registro:rechazo:");
    assert_eq!(filas.len(), 1, "{filas:?}");
    let panel = rect_de(&format!("panel:{}", panels::MESSAGE_LOG)).expect("registro abierto");
    assert!(panel.contains_rect(filas[0].1) || panel.intersects(filas[0].1), "la fila {:?} cae en el panel {panel:?}", filas[0].1);
    // la barra de estado lo retira a los segundos; el registro lo conserva
    b.asentar(60 * 10);
    assert!(b.shell.st.ultimo_rechazo.is_none());
    assert_eq!(registrados("registro:rechazo:").len(), 1, "el registro sigue mostrando el rechazo");
    // un segundo rechazo suma una fila, no pisa la primera
    b.shell.dispatch(UiCommand::CustomAction("file.open".into()));
    b.asentar(3);
    assert_eq!(registrados("registro:rechazo:").len(), 2);
}

#[test]
fn otra_accion_aplicada_retira_el_rechazo_de_la_barra_pero_no_del_registro() {
    let mut b = banco_con_registro();
    b.shell.dispatch(UiCommand::CustomAction("file.save".into()));
    b.asentar(2);
    assert!(b.shell.st.ultimo_rechazo.is_some());
    assert_eq!(b.shell.dispatch(UiCommand::SelectTool("ink".into())), CommandResult::Applied);
    b.asentar(2);
    assert!(b.shell.st.ultimo_rechazo.is_none());
    assert_eq!(registrados("registro:rechazo:").len(), 1);
}

// ---- 22: pestanas con tope de ancho y menu de las que no caben

fn pestanas() -> Vec<(String, Rect)> {
    registrados("tab:")
}

#[test]
fn ninguna_pestana_pasa_del_tope_de_ancho() {
    for (w, h) in [(1280.0, 720.0), (1920.0, 1080.0)] {
        let mut b = Banco::nuevo();
        b.con_tam(w, h);
        let tabs = pestanas();
        assert!(tabs.len() >= 8, "se registran las pestanas de todos los grupos: {}", tabs.len());
        for (n, r) in &tabs {
            assert!(r.width() <= TAB_ANCHO_MAX + 0.5, "{w}x{h}: {n} mide {} > {TAB_ANCHO_MAX}", r.width());
        }
    }
}

#[test]
fn las_pestanas_que_no_caben_van_al_menu_y_las_que_caben_no() {
    let mut b = Banco::nuevo();
    b.con_tam(1280.0, 720.0);
    let ocultas = b.shell.pestanas_ocultas();
    assert!(!ocultas.is_empty(), "a 1280x720 el grupo de la derecha no cabe entero");
    for (n, r) in pestanas() {
        let panel = n.trim_start_matches("tab:");
        let hoja = b.shell.hoja_de(panel).expect("la pestana esta en una hoja");
        let cabe = r.left() >= hoja.left() - 0.5 && r.right() <= hoja.right() - pegcraft_ui_shell::app::RESERVA_BOTONES_PESTANAS;
        assert_eq!(!cabe, ocultas.contains(&panel), "{panel}: pestana {r:?} en hoja {hoja:?}, oculta={}", ocultas.contains(&panel));
    }
}

#[test]
fn elegir_una_pestana_oculta_la_trae_a_la_vista_y_la_activa() {
    let mut b = Banco::nuevo();
    b.con_tam(1280.0, 720.0);
    let ocultas = b.shell.pestanas_ocultas();
    let oculta = *ocultas.iter().find(|p| rect_de(&format!("panel:{p}")).is_none()).unwrap_or_else(|| panic!("alguna oculta no es la activa: {ocultas:?}"));
    assert!(b.shell.activar_pestana(oculta));
    b.asentar(4);
    assert!(rect_de(&format!("panel:{oculta}")).is_some(), "{oculta}: activa tras elegirla");
    assert!(!b.shell.pestanas_ocultas().contains(&oculta), "{oculta}: ya no esta oculta");
}

// ---- 20: seleccion multiple

fn dos_piezas(b: &Banco) -> (String, String) {
    let v = vista(b);
    let ancho = b.snap().viewport.frame_image.width as f32;
    let cajas: Vec<_> = b.snap().viewport.gizmos.pick_boxes.iter().filter(|p| p.bounds.half_size[0] < ancho / 5.0 && p.bounds.half_size[0] > 8.0).cloned().collect();
    // solo piezas que quedan encima en su propio centro: ahi es donde el clic las elige
    let g = &b.snap().viewport.gizmos;
    let cajas: Vec<_> = cajas.into_iter().filter(|p| pieza_en(g, p.bounds.center).as_deref() == Some(p.layer_id.as_str())).collect();
    for a in &cajas {
        for c in &cajas {
            if a.layer_id != c.layer_id {
                let (pa, pc) = (v.a_pantalla(a.bounds.center), v.a_pantalla(c.bounds.center));
                if pa.distance(pc) > 30.0 {
                    return (a.layer_id.clone(), c.layer_id.clone());
                }
            }
        }
    }
    panic!("no hay dos piezas separadas");
}

fn vista(b: &Banco) -> Vista {
    let img = &b.snap().viewport.frame_image;
    Vista::nueva(rect_de("lienzo_camara").expect("camara abierta"), [img.width as f32, img.height as f32], &b.snap().viewport.view_toggles)
}

fn centro_pieza(b: &Banco, id: &str) -> egui::Pos2 {
    let p = b.snap().viewport.gizmos.pick_boxes.iter().find(|p| p.layer_id == id).expect("pieza").bounds.center;
    vista(b).a_pantalla(p)
}

#[test]
fn mayus_clic_en_la_camara_suma_y_quita_piezas_de_la_seleccion() {
    let mut b = Banco::nuevo();
    b.dispatch(UiCommand::SwitchWorkspace("Default".into()));
    b.dispatch(UiCommand::SelectTool("select".into()));
    let (a, c) = dos_piezas(&b);
    b.clic(centro_pieza(&b, &a));
    assert_eq!(b.snap().selection.layers(), vec![a.clone()]);
    b.tomar();
    let pc = centro_pieza(&b, &c);
    b.clic_con(pc, egui::PointerButton::Primary, MAYUS);
    assert_eq!(b.snap().selection.layers(), vec![a.clone(), c.clone()], "Mayus+clic suma");
    assert_eq!(b.snap().selection.selected_layer.as_deref(), Some(c.as_str()), "la ultima elegida es la principal");
    // Mayus+clic sobre una ya elegida la quita
    b.clic_con(pc, egui::PointerButton::Primary, MAYUS);
    assert_eq!(b.snap().selection.layers(), vec![a.clone()], "Mayus+clic sobre una elegida la quita");
    // un clic sin Mayus vuelve a la seleccion unica
    b.clic_con(pc, egui::PointerButton::Primary, MAYUS);
    b.clic(pc);
    assert_eq!(b.snap().selection.layers(), vec![c.clone()]);
}

#[test]
fn la_seleccion_unica_de_siempre_sigue_igual_y_el_campo_nuevo_tiene_valor_por_omision() {
    let mut b = Banco::nuevo();
    b.dispatch(UiCommand::SwitchWorkspace("Default".into()));
    b.dispatch(UiCommand::SelectTool("select".into()));
    let (a, _) = dos_piezas(&b);
    b.tomar();
    b.clic(centro_pieza(&b, &a));
    assert!(hay(&b.tomar(), "SelectLayer"), "el clic simple sigue emitiendo SelectLayer");
    assert_eq!(b.snap().selection.selected_layer.as_deref(), Some(a.as_str()));
    // un snapshot viejo (sin el campo) se lee con la lista vacia y `layers()` cae en la capa unica
    let mut sel = b.snap().selection.clone();
    sel.selected_layers.clear();
    assert_eq!(sel.layers(), vec![a]);
    let json = serde_json::to_string(&pegcraft_ui_contract::Selection::default()).unwrap().replace(",\"selected_layers\":[]", "");
    let leida: pegcraft_ui_contract::Selection = serde_json::from_str(&json).expect("un Selection sin selected_layers se lee");
    assert!(leida.selected_layers.is_empty());
}

#[test]
fn mayus_clic_en_nodos_suma_y_quita_de_la_seleccion() {
    let mut b = Banco::nuevo();
    b.dispatch(UiCommand::SwitchWorkspace("Compositing".into()));
    b.asentar(6);
    let ids: Vec<String> = b.snap().node_graph.nodes.iter().map(|n| n.id.clone()).filter(|i| rect_de(&format!("nodo:{i}")).is_some()).take(2).collect();
    assert_eq!(ids.len(), 2, "dos nodos visibles");
    b.clic_en(&format!("nodo:{}", ids[0]));
    b.tomar();
    let c = b.centro(&format!("nodo:{}", ids[1]));
    b.clic_con(c, egui::PointerButton::Primary, MAYUS);
    assert_eq!(cuenta(&b.tomar(), "SelectNodes"), 1);
    let mut sel = b.snap().selection.selected_nodes.clone();
    sel.sort();
    let mut esperados = ids.clone();
    esperados.sort();
    assert_eq!(sel, esperados, "Mayus+clic suma el nodo");
    b.clic_con(c, egui::PointerButton::Primary, MAYUS);
    assert_eq!(b.snap().selection.selected_nodes, vec![ids[0].clone()], "Mayus+clic sobre uno elegido lo quita");
}
