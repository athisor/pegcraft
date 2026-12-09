//! Interacciones basicas de la vista de nodos y de la camara contra los dos backends (sintetico y `scene_ir`), con gestos
//! inyectados sin ventana. Se mide posicion, caja y pixeles del visor, no los textos que el propio componente escribe.

mod comun;

use comun::{cuenta, hay, Banco};
use egui::{Key, Modifiers, Pos2, Vec2};
use pegcraft_ui_contract::{NodeKind, StudioBackend, UiCommand};
use pegcraft_ui_ir::SceneIrBackend;
use pegcraft_ui_mock::MockBackend;
use pegcraft_ui_shell::estado::rect_de;
use pegcraft_ui_shell::paneles::camara::{esquinas, Vista};
use pegcraft_ui_shell::paneles::nodos::{curva, puerto_pos, Camara};
use std::path::PathBuf;

fn ejemplo() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../pegcraft-ui-ir/ejemplos/escena_basica.json")
}

fn banco(backend: &str) -> Banco {
    let b: Box<dyn StudioBackend> = if backend == "mock" { Box::new(MockBackend::new()) } else { Box::new(SceneIrBackend::abrir(&ejemplo()).unwrap()) };
    let mut b = Banco::con(b);
    b.dispatch(UiCommand::SwitchWorkspace("Compositing".into()));
    // zoom 1 para que los puertos de los nodos se dibujen y se puedan apuntar
    b.shell.st.grafo.zoom_forzado = Some(1.0);
    b.shell.st.grafo.ajustar = true;
    b.asentar(5);
    b.tomar();
    b
}

fn huella(b: &Banco) -> u64 {
    b.snap().viewport.frame_image.pixels.iter().fold(1469598103934665603u64, |h, p| (h ^ *p as u64).wrapping_mul(1099511628211))
}

fn caja_sel(b: &Banco) -> pegcraft_ui_contract::OrientedBox {
    b.snap().viewport.gizmos.selection_box.clone().expect("hay caja de seleccion")
}

fn vista_camara(b: &Banco) -> Vista {
    let img = &b.snap().viewport.frame_image;
    Vista::nueva(rect_de("lienzo_camara").expect("camara abierta"), [img.width as f32, img.height as f32], &b.snap().viewport.view_toggles)
}

/// Elige una pieza chica con un clic en la camara y deja activa la herramienta Transformar.
fn elegir_chica(b: &mut Banco, backend: &str) -> String {
    b.dispatch(UiCommand::SelectTool("transform".into()));
    let ancho = b.snap().viewport.frame_image.width as f32;
    let _ = backend;
    for _ in 0..2 {
        // el unico cuadro valido: la pieza se elige con el gesto, no con un comando
        let caja = b.snap().viewport.gizmos.pick_boxes.iter().find(|p| p.bounds.half_size[0] < ancho / 5.0 && p.bounds.half_size[0] > 8.0).cloned();
        if let Some(p) = caja {
            let v = vista_camara(b);
            let punto = v.a_pantalla(p.bounds.center);
            b.clic(punto);
            assert_eq!(b.snap().selection.selected_layer.as_deref(), Some(p.layer_id.as_str()), "el clic en el centro de la pieza la elige");
            b.tomar();
            return p.layer_id;
        }
        b.asentar(2);
    }
    panic!("no hay piezas elegibles");
}

#[test]
fn un_clic_en_la_camara_elige_la_pieza_de_encima_y_un_clic_en_el_vacio_la_suelta() {
    for be in ["mock", "scene_ir"] {
        let mut b = banco(be);
        b.dispatch(UiCommand::SwitchWorkspace("Default".into()));
        b.tomar();
        let id = elegir_chica(&mut b, be);
        assert!(hay(&b.todos, "SelectLayer") || b.snap().selection.selected_layer.as_deref() == Some(id.as_str()), "{be}");
        // un clic en el borde del lienzo, fuera de toda caja chica, la suelta (o elige otra mayor, nunca la misma)
        let rc = rect_de("lienzo_camara").unwrap();
        b.tomar();
        b.clic(rc.min + Vec2::new(1.0, 1.0));
        assert_ne!(b.snap().selection.selected_layer.as_deref(), Some(id.as_str()), "{be}: el clic fuera de la pieza ya no la deja elegida");
    }
}

#[test]
fn arrastrar_una_pieza_sin_elegir_la_elige_y_la_mueve_en_un_solo_gesto() {
    for be in ["mock", "scene_ir"] {
        let mut b = banco(be);
        b.dispatch(UiCommand::SwitchWorkspace("Default".into()));
        b.dispatch(UiCommand::SelectTool("transform".into()));
        b.tomar();
        let ancho = b.snap().viewport.frame_image.width as f32;
        let p = b.snap().viewport.gizmos.pick_boxes.iter().find(|p| p.bounds.half_size[0] < ancho / 5.0 && p.bounds.half_size[0] > 8.0).cloned().expect("pieza chica");
        let v = vista_camara(&b);
        let c0 = v.a_pantalla(p.bounds.center);
        b.arrastrar(c0, c0 + Vec2::new(30.0, 20.0), 6);
        assert_eq!(b.snap().selection.selected_layer.as_deref(), Some(p.layer_id.as_str()), "{be}");
        let c1 = caja_sel(&b).center;
        let esperado = [p.bounds.center[0] + 30.0 / v.escala, p.bounds.center[1] + 20.0 / v.escala];
        assert!((c1[0] - esperado[0]).abs() < 2.0 && (c1[1] - esperado[1]).abs() < 2.0, "{be}: centro {c1:?}, esperado {esperado:?}");
        assert!(cuenta(&b.todos, "SelectLayer") >= 1 && hay(&b.todos, "TransformSelectionDraft"), "{be}: {:?}", b.todos.iter().map(|c| c.variant_name()).collect::<Vec<_>>());
    }
}

#[test]
fn mover_escalar_y_rotar_con_la_caja_cambian_la_pieza_y_cada_gesto_es_un_deshacer() {
    for be in ["mock", "scene_ir"] {
        let mut b = banco(be);
        b.dispatch(UiCommand::SwitchWorkspace("Default".into()));
        elegir_chica(&mut b, be);
        let (h0, c0) = (huella(&b), caja_sel(&b));
        let v = vista_camara(&b);
        // mover
        // dentro de la caja pero no sobre el pivote (el circulo del centro se arrastra aparte: ver `transformar.rs`)
        let p = v.a_pantalla([c0.center[0] + c0.half_size[0] * 0.5, c0.center[1]]);
        b.arrastrar(p, p + Vec2::new(30.0, 20.0), 6);
        let c1 = caja_sel(&b);
        assert!((c1.center[0] - c0.center[0] - 30.0 / v.escala).abs() < 2.0 && (c1.center[1] - c0.center[1] - 20.0 / v.escala).abs() < 2.0, "{be}: mover {c0:?} -> {c1:?}");
        assert_ne!(huella(&b), h0, "{be}: el visor cambia al mover");
        // un solo deshacer devuelve la pieza (el gesto mando varios borradores)
        assert!(cuenta(&b.todos, "TransformSelectionDraft") > 3, "{be}: hubo borradores");
        b.tomar();
        b.tecla(Key::Z, Modifiers::COMMAND);
        let c2 = caja_sel(&b);
        assert!((c2.center[0] - c0.center[0]).abs() < 0.01 && (c2.center[1] - c0.center[1]).abs() < 0.01, "{be}: deshacer {c2:?}");
        assert_eq!(huella(&b), h0, "{be}: la imagen vuelve al deshacer");
        b.tecla(Key::Y, Modifiers::COMMAND);
        assert!((caja_sel(&b).center[0] - c1.center[0]).abs() < 0.01, "{be}: rehacer");
        // escalar desde la esquina
        b.tomar();
        let e = esquinas(&caja_sel(&b));
        let esq = v.a_pantalla(e[2]);
        let antes = caja_sel(&b).half_size;
        b.arrastrar(esq, esq + Vec2::new(30.0, 30.0), 6);
        let despues = caja_sel(&b).half_size;
        assert!(despues[0] > antes[0] * 1.1 && despues[1] > antes[1] * 1.1, "{be}: escalar {antes:?} -> {despues:?}");
        // rotar con el asa
        b.tomar();
        let ca = caja_sel(&b);
        let e = esquinas(&ca);
        let (m, c) = (v.a_pantalla(e[0]).lerp(v.a_pantalla(e[1]), 0.5), v.a_pantalla(e[0]).lerp(v.a_pantalla(e[2]), 0.5));
        let asa = m + (m - c).normalized() * 18.0;
        b.arrastrar(asa, asa + Vec2::new(40.0, 10.0), 6);
        assert!(b.todos.iter().any(|c| matches!(c, UiCommand::TransformSelectionDraft { d_rot, .. } if *d_rot != 0.0)), "{be}: el asa manda un giro");
    }
}

#[test]
fn una_rotacion_exacta_gira_la_caja_de_un_rectangulo_en_scene_ir() {
    let mut b = banco("scene_ir");
    b.dispatch(UiCommand::CreateNode { template_id: "rect".into(), pos: [10.0, 10.0] });
    b.asentar(2);
    let antes = caja_sel(&b);
    assert!((antes.half_size[0] - 60.0).abs() < 0.01 && (antes.half_size[1] - 40.0).abs() < 0.01, "{antes:?}");
    let h0 = huella(&b);
    let r = b.shell.dispatch(UiCommand::TransformSelectionDraft { dx: 0.0, dy: 0.0, d_rot: 90.0, d_sx: 0.0, d_sy: 0.0, anchor: None, commit: true });
    assert!(r.is_applied(), "{r:?}");
    b.asentar(2);
    let despues = caja_sel(&b);
    assert!((despues.half_size[0] - 40.0).abs() < 0.01 && (despues.half_size[1] - 60.0).abs() < 0.01, "{despues:?}");
    assert!((despues.center[0] - antes.center[0]).abs() < 0.01 && (despues.center[1] - antes.center[1]).abs() < 0.01, "gira alrededor del centro");
    assert_ne!(huella(&b), h0);
}

#[test]
fn arrastrar_un_nodo_lo_mueve_en_el_grafo_y_un_deshacer_lo_devuelve() {
    for be in ["mock", "scene_ir"] {
        let mut b = banco(be);
        let id = b.snap().node_graph.nodes.iter().find(|n| !matches!(n.kind, NodeKind::Composite | NodeKind::Display | NodeKind::Cutter)).unwrap().id.clone();
        let antes = b.snap().node_graph.nodes.iter().find(|n| n.id == id).unwrap().pos;
        let c = b.centro(&format!("nodo:{id}"));
        let zoom = b.shell.st.grafo.zoom;
        b.arrastrar(c + Vec2::new(0.0, 6.0), c + Vec2::new(70.0, 46.0), 6);
        let despues = b.snap().node_graph.nodes.iter().find(|n| n.id == id).unwrap().pos;
        assert!((despues[0] - antes[0] - 70.0 / zoom).abs() < 1.5 && (despues[1] - antes[1] - 40.0 / zoom).abs() < 1.5, "{be}: {antes:?} -> {despues:?}");
        assert!(b.snap().selection.selected_nodes.contains(&id), "{be}: queda elegido");
        b.tomar();
        b.tecla(Key::Z, Modifiers::COMMAND);
        let tras = b.snap().node_graph.nodes.iter().find(|n| n.id == id).unwrap().pos;
        assert_eq!(tras, antes, "{be}: un solo deshacer");
    }
}

#[test]
fn la_banda_con_mayus_elige_varios_nodos() {
    for be in ["mock", "scene_ir"] {
        let mut b = banco(be);
        let r = rect_de("lienzo_nodos").unwrap();
        b.arrastrar_con(Pos2::new(r.max.x - 3.0, r.min.y + 100.0), Pos2::new(r.min.x + 3.0, r.min.y + 3.0), 6, Modifiers::SHIFT);
        assert!(b.snap().selection.selected_nodes.len() >= 2, "{be}: {:?}", b.snap().selection.selected_nodes);
        assert!(!b.todos.iter().any(|c| c.variant_name() == "MoveNodes"), "{be}: la banda no mueve nada");
    }
}

fn punto_del_cable(b: &Banco, i: usize) -> Pos2 {
    let g = b.snap().node_graph.clone();
    let r = rect_de("lienzo_nodos").unwrap();
    let cam = Camara { origen: r.min, zoom: b.shell.st.grafo.zoom, pan: b.shell.st.grafo.pan };
    let e = &g.edges[i];
    let (a, d) = (g.nodes.iter().find(|n| n.id == e.src_node).unwrap(), g.nodes.iter().find(|n| n.id == e.dst_node).unwrap());
    let pts = curva(puerto_pos(&cam, a, e.src_port, true), puerto_pos(&cam, d, e.dst_port, false), false, cam.zoom);
    pts[pts.len() / 2]
}

#[test]
fn en_scene_ir_cortar_y_volver_a_tirar_el_cable_de_una_capa_la_quita_y_la_devuelve_a_la_composicion() {
    let mut b = banco("scene_ir");
    let h0 = huella(&b);
    let cables0 = b.snap().node_graph.edges.len();
    let capa = b.snap().node_graph.edges[0].src_node.clone();
    // clic en el cable y Supr
    let p = punto_del_cable(&b, 0);
    b.clic(p);
    b.tecla(Key::Delete, Modifiers::NONE);
    assert_eq!(b.snap().node_graph.edges.len(), cables0 - 1, "el cable desaparece");
    assert_ne!(huella(&b), h0, "la capa deja de componerse");
    assert!(b.shell.st.ultimo_rechazo.is_none());
    // tirar un cable de la salida de la capa a la entrada de capas del composite
    b.tomar();
    let comp = b.snap().node_graph.nodes.iter().find(|n| n.kind == NodeKind::Composite).unwrap().id.clone();
    let (sal, ent) = (b.centro(&format!("pout:{capa}:0")), b.centro(&format!("pin:{comp}:0")));
    b.arrastrar(sal, ent, 8);
    assert!(hay(&b.todos, "ConnectPorts"), "{:?}", b.todos);
    assert_eq!(b.snap().node_graph.edges.len(), cables0, "el cable vuelve");
    assert_eq!(huella(&b), h0, "la imagen vuelve a ser la original");
    // y un cable que el documento no puede expresar se rechaza con motivo, sin cambiar nada
    b.tomar();
    let otro = b.snap().node_graph.nodes.iter().find(|n| n.id != capa && !n.outputs.is_empty() && !matches!(n.kind, NodeKind::Composite | NodeKind::Display | NodeKind::Cutter)).unwrap().id.clone();
    let (sal, ent) = (b.centro(&format!("pout:{capa}:0")), b.centro(&format!("pin:{}:0", b.snap().node_graph.nodes.iter().find(|n| n.kind == NodeKind::Display).unwrap().id)));
    let _ = otro;
    b.arrastrar(sal, ent, 8);
    assert!(b.shell.st.ultimo_rechazo.as_deref().is_some_and(|m| m.contains("scene_ir")), "{:?}", b.shell.st.ultimo_rechazo);
    assert_eq!(b.snap().node_graph.edges.len(), cables0);
}

#[test]
fn borrar_un_nodo_lo_quita_del_grafo_y_de_la_imagen_y_se_deshace() {
    for be in ["mock", "scene_ir"] {
        let mut b = banco(be);
        let n0 = b.snap().node_graph.nodes.len();
        let h0 = huella(&b);
        let id = b.snap().node_graph.nodes.iter().find(|n| !matches!(n.kind, NodeKind::Composite | NodeKind::Display | NodeKind::Cutter) && n.group_child_count.is_none() && n.inputs.is_empty()).unwrap().id.clone();
        b.clic_en(&format!("nodo:{id}"));
        b.tecla(Key::Delete, Modifiers::NONE);
        assert_eq!(b.snap().node_graph.nodes.len(), n0 - 1, "{be}");
        assert!(b.snap().node_graph.nodes.iter().all(|n| n.id != id));
        if be == "scene_ir" {
            assert_ne!(huella(&b), h0, "la capa borrada deja de verse");
        }
        b.tecla(Key::Z, Modifiers::COMMAND);
        assert_eq!(b.snap().node_graph.nodes.len(), n0, "{be}: deshacer");
        if be == "scene_ir" {
            assert_eq!(huella(&b), h0);
        }
    }
}

#[test]
fn la_insercion_rapida_crea_un_solo_nodo_y_no_con_el_intro_que_la_abre() {
    for be in ["mock", "scene_ir"] {
        let mut b = banco(be);
        let n0 = b.snap().node_graph.nodes.len();
        let r = rect_de("lienzo_nodos").unwrap();
        b.mover(r.center());
        b.tecla(Key::Enter, Modifiers::NONE);
        assert_eq!(cuenta(&b.todos, "CreateNode"), 0, "{be}: abrir la ventana no crea nada");
        let nombre = if be == "mock" { "Peg" } else { "Rect" };
        b.cuadro(vec![egui::Event::Text(nombre.into())]);
        b.tecla(Key::Enter, Modifiers::NONE);
        assert_eq!(cuenta(&b.todos, "CreateNode"), 1, "{be}");
        assert_eq!(b.snap().node_graph.nodes.len(), n0 + 1, "{be}");
    }
}

#[test]
fn en_scene_ir_un_nodo_creado_se_ve_en_la_imagen_se_elige_y_se_deshace() {
    let mut b = banco("scene_ir");
    let h0 = huella(&b);
    b.dispatch(UiCommand::CreateNode { template_id: "elipse".into(), pos: [0.0, 0.0] });
    assert_ne!(huella(&b), h0, "la elipse nueva se dibuja");
    assert_eq!(b.snap().selection.selected_nodes.len(), 1);
    assert!(b.snap().viewport.gizmos.selection_box.is_some(), "queda elegida y con caja");
    b.dispatch(UiCommand::Undo);
    assert_eq!(huella(&b), h0);
    assert!(b.snap().selection.selected_nodes.is_empty(), "la seleccion de un nodo que ya no existe se descarta");
    let r = b.shell.dispatch(UiCommand::CreateNode { template_id: "no_existe".into(), pos: [0.0, 0.0] });
    assert!(r.is_rejected());
}
