//! Ventana de propiedades de capa/nodo con pestanas: se abre con el menu del nodo, Mayus+E o doble clic; edita escribiendo y
//! confirma al salir del campo (un paso de deshacer por campo). Se mide el valor aplicado en el backend y los rectangulos
//! de la ventana, no los textos que el propio componente escribe.

mod comun;

use comun::{cuenta, Banco};
use egui::{Event, Key, Modifiers, PointerButton};
use pegcraft_ui_contract::{NodeKind, PropertyValue, StudioBackend, UiCommand};
use pegcraft_ui_ir::SceneIrBackend;
use pegcraft_ui_mock::MockBackend;
use pegcraft_ui_shell::estado::rect_de;
use std::path::PathBuf;

fn ejemplo() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../pegcraft-ui-ir/ejemplos/escena_basica.json")
}

/// Banco en el espacio con vista de nodos; devuelve el id del nodo de trabajo (un peg en el mock, la capa `sol` en scene_ir).
fn preparar(be: &str) -> (Banco, String) {
    let b: Box<dyn StudioBackend> = if be == "mock" { Box::new(MockBackend::new()) } else { Box::new(SceneIrBackend::abrir(&ejemplo()).unwrap()) };
    let mut b = Banco::con(b);
    b.dispatch(UiCommand::SwitchWorkspace("Compositing".into()));
    b.asentar(4);
    let g = &b.snap().node_graph;
    let id = if be == "mock" { g.nodes.iter().find(|n| n.kind == NodeKind::Peg).expect("hay un peg").id.clone() } else { g.nodes.iter().find(|n| n.name == "sol").expect("hay sol").id.clone() };
    b.tomar();
    (b, id)
}

fn abrir_ventana(b: &mut Banco, id: &str) {
    b.clic_en(&format!("nodo:{id}"));
    b.mover(b.centro(&format!("nodo:{id}")));
    b.tecla(Key::E, Modifiers::SHIFT);
    b.asentar(3);
    assert!(rect_de("ventana_propiedades").is_some(), "Mayus+E sobre la vista de nodos debe abrir la ventana");
}

fn valor(b: &Banco, clave: &str) -> PropertyValue {
    let p = b.snap().node_properties.as_ref().expect("hay propiedades");
    p.sections.iter().flat_map(|s| s.controls.iter()).find(|c| c.key == clave).unwrap_or_else(|| panic!("sin propiedad {clave}")).value.clone()
}

fn num(b: &Banco, clave: &str) -> f64 {
    match valor(b, clave) {
        PropertyValue::Float(f) => f,
        otro => panic!("{clave}: {otro:?}"),
    }
}

/// Escribe `texto` en el campo (clic, seleccionar todo, teclear) sin confirmar.
fn escribir(b: &mut Banco, clave: &str, texto: &str) {
    b.clic_en(&format!("props:campo:{clave}"));
    b.tecla(Key::A, Modifiers::COMMAND);
    b.cuadro(vec![Event::Text(texto.into())]);
    b.asentar(1);
}

fn pestanas(_b: &Banco) -> Vec<String> {
    pegcraft_ui_shell::estado::registrados("props:tab:").into_iter().map(|(n, _)| n.trim_start_matches("props:tab:").to_string()).collect::<Vec<_>>().tap_ordenar()
}

trait Ordenar {
    fn tap_ordenar(self) -> Self;
}
impl Ordenar for Vec<String> {
    fn tap_ordenar(mut self) -> Self {
        self.sort();
        self.dedup();
        self
    }
}

#[test]
fn mayus_e_abre_la_ventana_y_la_pestana_activa_muestra_los_campos_del_nodo() {
    for (be, clave) in [("mock", "pos_x"), ("scene_ir", "opacity")] {
        let (mut b, id) = preparar(be);
        assert!(rect_de("ventana_propiedades").is_none(), "{be}: cerrada al empezar");
        abrir_ventana(&mut b, &id);
        let v = rect_de("ventana_propiedades").unwrap();
        assert!(v.width() > 150.0 && v.height() > 80.0, "{be}: ventana de tamano real: {v:?}");
        let campo = rect_de(&format!("props:campo:{clave}")).unwrap_or_else(|| panic!("{be}: sin campo {clave}; hay {:?}", pestanas(&b)));
        assert!(v.contains_rect(campo), "{be}: el campo {campo:?} queda dentro de la ventana {v:?}");
        assert!(!pestanas(&b).is_empty(), "{be}: hay pestanas");
    }
}

#[test]
fn las_pestanas_dependen_de_lo_que_el_nodo_tiene_y_cambiar_de_pestana_cambia_los_campos() {
    let (mut b, id) = preparar("mock");
    abrir_ventana(&mut b, &id);
    assert_eq!(pestanas(&b), vec!["transform".to_string()], "un peg solo tiene Transformacion");
    assert!(rect_de("props:campo:rotation").is_some() && rect_de("props:campo:scale_y").is_some());

    let (mut b, id) = preparar("scene_ir");
    abrir_ventana(&mut b, &id);
    assert_eq!(pestanas(&b), vec!["aspecto".to_string(), "avanzado".to_string()]);
    assert!(rect_de("props:campo:opacity").is_some());
    assert!(rect_de("props:campo:blur").is_none(), "el desenfoque esta en la otra pestana");
    b.clic_en("props:tab:avanzado");
    b.asentar(2);
    assert!(rect_de("props:campo:blur").is_some(), "tras elegir Avanzado se ve el desenfoque");
    assert!(rect_de("props:campo:opacity").is_none(), "y ya no la opacidad");
}

#[test]
fn escribir_no_envia_nada_hasta_salir_del_campo_y_entonces_es_un_unico_paso_de_deshacer() {
    for be in ["mock", "scene_ir"] {
        let (mut b, id) = preparar(be);
        let (clave, otro, nuevo) = if be == "mock" { ("pos_x", "pos_y", 37.0) } else { ("opacity", "opacity", 0.4) };
        abrir_ventana(&mut b, &id);
        let antes = num(&b, clave);
        let historia = (b.snap().undo_state.can_undo, b.snap().undo_state.undo_label.clone());
        b.tomar();
        escribir(&mut b, clave, &nuevo.to_string());
        assert_eq!(cuenta(&b.todos, "SetNodeProperty"), 0, "{be}: escribir no confirma: {:?}", b.todos);
        assert_eq!(num(&b, clave), antes, "{be}: el backend aun no cambio");
        assert_eq!((b.snap().undo_state.can_undo, b.snap().undo_state.undo_label.clone()), historia, "{be}: escribir no toca la pila de deshacer");
        // salir del campo: otro campo (mock) o clic en el titulo de la ventana (scene_ir, que tiene un solo campo visible)
        if be == "mock" {
            b.clic_en(&format!("props:campo:{otro}"));
        } else {
            let v = rect_de("ventana_propiedades").unwrap();
            b.clic(v.left_top() + egui::vec2(10.0, 8.0));
        }
        b.asentar(2);
        // se mide en el backend (el banco puede perder los comandos de un cuadro que egui repite): valor aplicado y un solo paso
        assert!((num(&b, clave) - nuevo).abs() < 1e-6, "{be}: el backend aplico {nuevo}: {} (rechazo {:?})", num(&b, clave), b.shell.st.ultimo_rechazo);
        assert!(b.snap().undo_state.can_undo, "{be}: la edicion entra en la pila de deshacer");
        b.dispatch(UiCommand::Undo);
        assert!((num(&b, clave) - antes).abs() < 1e-6, "{be}: un solo Deshacer restituye {antes}: {}", num(&b, clave));
        assert_eq!((b.snap().undo_state.can_undo, b.snap().undo_state.undo_label.clone()), historia, "{be}: un solo paso de deshacer por campo confirmado");
    }
}

#[test]
fn escape_descarta_lo_escrito() {
    let (mut b, id) = preparar("mock");
    abrir_ventana(&mut b, &id);
    let antes = num(&b, "pos_x");
    b.tomar();
    escribir(&mut b, "pos_x", "99");
    b.tecla(Key::Escape, Modifiers::NONE);
    b.clic_en("props:campo:pos_y");
    b.asentar(2);
    assert_eq!(cuenta(&b.todos, "SetNodeProperty"), 0, "{:?}", b.todos);
    assert_eq!(num(&b, "pos_x"), antes);
}

#[test]
fn el_valor_fuera_de_rango_se_rechaza_con_motivo_y_no_cambia_el_backend() {
    let (mut b, id) = preparar("scene_ir");
    abrir_ventana(&mut b, &id);
    let antes = num(&b, "opacity");
    escribir(&mut b, "opacity", "7");
    let v = rect_de("ventana_propiedades").unwrap();
    b.clic(v.left_top() + egui::vec2(10.0, 8.0));
    b.asentar(2);
    assert_eq!(num(&b, "opacity"), antes);
    let motivo = b.shell.st.ultimo_rechazo.clone().expect("hay motivo del rechazo");
    assert!(motivo.contains("fuera de rango"), "{motivo}");
}

#[test]
fn restablecer_devuelve_el_valor_por_omision_y_solo_aparece_si_difiere() {
    for be in ["mock", "scene_ir"] {
        let (mut b, id) = preparar(be);
        let (clave, otro, nuevo, def) = if be == "mock" { ("scale_x", "scale_y", 2.5, 1.0) } else { ("opacity", "opacity", 0.3, 1.0) };
        abrir_ventana(&mut b, &id);
        assert!(rect_de(&format!("props:reset:{clave}")).is_none(), "{be}: sin cambios no hay boton");
        escribir(&mut b, clave, &nuevo.to_string());
        if be == "mock" {
            b.clic_en(&format!("props:campo:{otro}"));
        } else {
            let v = rect_de("ventana_propiedades").unwrap();
            b.clic(v.left_top() + egui::vec2(10.0, 8.0));
        }
        b.asentar(2);
        assert!((num(&b, clave) - nuevo).abs() < 1e-6, "{be}");
        b.clic_en(&format!("props:reset:{clave}"));
        b.asentar(2);
        assert!((num(&b, clave) - def).abs() < 1e-6, "{be}: restablecido a {def}: {}", num(&b, clave));
        assert!(rect_de(&format!("props:reset:{clave}")).is_none(), "{be}: ya no difiere");
    }
}

#[test]
fn editar_la_posicion_en_la_ventana_mueve_la_pieza_en_el_lienzo() {
    let (mut b, id) = preparar("mock");
    // la caja de la pieza en la camara cambia cuando cambia pos_x del peg
    abrir_ventana(&mut b, &id);
    let antes = b.snap().viewport.gizmos.selection_box.clone().map(|c| c.center);
    escribir(&mut b, "pos_x", "120");
    b.clic_en("props:campo:pos_y");
    b.asentar(2);
    let despues = b.snap().viewport.gizmos.selection_box.clone().map(|c| c.center);
    assert!(antes.is_some() && despues.is_some(), "hay caja de seleccion");
    assert_ne!(antes, despues, "la caja de seleccion se movio con la propiedad");
}

#[test]
fn el_menu_del_nodo_y_el_doble_clic_abren_la_ventana_y_el_menu_trae_el_atajo() {
    let (mut b, id) = preparar("mock");
    let c = b.centro(&format!("nodo:{id}"));
    b.clic_con(c, PointerButton::Secondary, Modifiers::NONE);
    b.asentar(2);
    let item = rect_de("menu:propiedades_capa").expect("el menu del nodo ofrece Propiedades de capa");
    b.clic(item.center());
    b.asentar(3);
    assert!(rect_de("ventana_propiedades").is_some(), "el menu abre la ventana");
    assert!(b.snap().selection.selected_nodes.contains(&id), "y deja elegido el nodo");

    // cerrar y reabrir con doble clic en un nodo que no es grupo
    b.clic_en("props:cerrar");
    b.asentar(3);
    assert!(rect_de("ventana_propiedades").is_none(), "se cierra con su boton");
    b.t += 2.0; // que el clic en Cerrar no cuente como parte del doble clic
    b.doble_clic(b.centro(&format!("nodo:{id}")));
    b.asentar(3);
    assert!(rect_de("ventana_propiedades").is_some(), "el doble clic abre la ventana");
}

#[test]
fn el_atajo_con_el_puntero_fuera_de_la_vista_de_nodos_sigue_siendo_de_herramienta() {
    let (mut b, id) = preparar("mock");
    b.clic_en(&format!("nodo:{id}"));
    b.mover(egui::pos2(4.0, 4.0));
    b.tomar();
    b.tecla(Key::E, Modifiers::SHIFT);
    assert!(rect_de("ventana_propiedades").is_none(), "fuera de la vista de nodos Mayus+E es la herramienta Suavizado");
    assert!(b.todos.contains(&UiCommand::SelectTool("smooth".into())), "{:?}", b.todos);
}

#[test]
fn scene_ir_rechaza_con_motivo_lo_que_el_formato_no_expresa() {
    let mut b = SceneIrBackend::abrir(&ejemplo()).unwrap();
    let sol = b.nodos().into_iter().find(|(_, n)| n == "sol").unwrap().0;
    b.dispatch(UiCommand::SelectNodes(vec![sol.clone()]));
    for clave in ["pos_x", "rotation", "scale_x"] {
        let r = b.dispatch(UiCommand::SetNodeProperty { node_id: sol.clone(), key: clave.into(), value: PropertyValue::Float(5.0), commit: true });
        match r {
            pegcraft_ui_contract::CommandResult::Rejected(m) => assert!(m.contains("matriz") && m.contains(clave), "{clave}: motivo poco claro: {m}"),
            otro => panic!("{clave}: {otro:?}"),
        }
    }
    let p = b.snapshot().node_properties.clone().unwrap();
    assert_eq!(p.defaults.get("opacity"), Some(&PropertyValue::Float(1.0)), "el formato da su valor original como omision");
}
