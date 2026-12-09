//! Vista y biblioteca de nodos (zona C del QA del 02-12): ajuste inicial, minimapa, cables desde entradas y sobre el cuerpo,
//! biblioteca, inserciones y menus de clic derecho. Se miden rectangulos registrados, comandos emitidos y estado aplicado.

mod comun;

use comun::{cuenta, hay, Banco};
use egui::{Modifiers, PointerButton, Pos2, Rect, Vec2};
use pegcraft_ui_contract::{StudioBackend, UiCommand};
use pegcraft_ui_ir::SceneIrBackend;
use pegcraft_ui_mock::MockBackend;
use pegcraft_ui_shell::estado::{rect_de, registrados};
use pegcraft_ui_shell::paneles::nodos::ZOOM_PUERTOS;
use std::path::PathBuf;

fn ejemplo() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../pegcraft-ui-ir/ejemplos/escena_basica.json")
}

fn banco_nodos(be: &str, ws: &str) -> Banco {
    banco_nodos_en(be, ws, Vec2::new(1600.0, 900.0))
}

fn banco_nodos_en(be: &str, ws: &str, pantalla: Vec2) -> Banco {
    let backend: Box<dyn StudioBackend> = if be == "mock" { Box::new(MockBackend::new()) } else { Box::new(SceneIrBackend::abrir(&ejemplo()).unwrap()) };
    let mut b = Banco::con(backend);
    b.tam = pantalla;
    b.asentar(3);
    b.dispatch(UiCommand::SwitchWorkspace(ws.into()));
    b.asentar(6);
    b.tomar();
    b
}

#[test]
fn el_ajuste_inicial_deja_los_puertos_dibujados_y_agarrables() {
    for be in ["mock", "scene_ir"] {
        let b = banco_nodos(be, "Compositing");
        assert!(b.shell.st.grafo.zoom >= ZOOM_PUERTOS, "{be}: zoom inicial {} bajo el umbral {ZOOM_PUERTOS}", b.shell.st.grafo.zoom);
        assert!(!registrados("pout:").is_empty(), "{be}: sin puertos de salida registrados a zoom {}", b.shell.st.grafo.zoom);
        assert!(!registrados("pin:").is_empty(), "{be}: sin puertos de entrada registrados");
    }
}

#[test]
fn el_minimapa_no_tapa_el_grafo_en_ningun_espacio() {
    let mut vistos = 0;
    for (be, pantalla) in [("mock", (1600.0, 900.0)), ("mock", (1280.0, 720.0)), ("scene_ir", (1280.0, 720.0)), ("scene_ir", (1024.0, 600.0))] {
        for ws in ["Default", "Animating", "Compositing", "Scripting", "Rigging"] {
            let _b = banco_nodos_en(be, ws, Vec2::new(pantalla.0, pantalla.1));
            let Some(lienzo) = rect_de("lienzo_nodos") else { continue };
            let Some(mm) = rect_de("minimapa") else { continue };
            vistos += 1;
            println!("minimapa {be}/{ws}: lienzo {:?} minimapa {:?} ({:.0} %)", lienzo.size(), mm.size(), 100.0 * mm.area() / lienzo.area());
            assert!(mm.area() <= 0.15 * lienzo.area(), "{be}/{ws}: minimapa {:?} ocupa mas del 15 % del lienzo {:?}", mm.size(), lienzo.size());
            assert!(lienzo.contains_rect(mm), "{be}/{ws}: el minimapa se sale del lienzo");
        }
    }
    assert!(vistos >= 2, "la prueba debe medir minimapas reales, no saltarlos: {vistos}");
}

#[test]
fn el_minimapa_se_puede_esconder_y_se_encoge_con_el_panel() {
    let mut b = banco_nodos("mock", "Compositing");
    assert!(rect_de("minimapa").is_some(), "visible al abrir");
    b.clic_en("btn:Minimapa");
    b.asentar(2);
    assert!(rect_de("minimapa").is_none(), "el boton lo esconde");
    b.clic_en("btn:Minimapa");
    b.asentar(2);
    assert!(rect_de("minimapa").is_some(), "y lo vuelve a mostrar");
    let t = pegcraft_ui_shell::paneles::nodos::tam_minimapa(Vec2::new(200.0, 120.0));
    assert!(t.x <= 0.4 * 200.0 && t.y <= 0.4 * 120.0, "proporcional al panel: {t:?}");
}

/// Arista con ambos puertos visibles: `(indice, nodo_origen, puerto_origen, nodo_destino, puerto_destino)`.
fn arista_visible(b: &Banco) -> (usize, String, usize, String, usize) {
    let g = &b.snap().node_graph;
    for (i, e) in g.edges.iter().enumerate() {
        if rect_de(&format!("pin:{}:{}", e.dst_node, e.dst_port)).is_some() && rect_de(&format!("pout:{}:{}", e.src_node, e.src_port)).is_some() {
            return (i, e.src_node.clone(), e.src_port, e.dst_node.clone(), e.dst_port);
        }
    }
    panic!("ninguna arista con los dos puertos visibles; aristas {}", g.edges.len());
}

fn punto_vacio() -> Pos2 {
    let l = rect_de("lienzo_nodos").unwrap();
    let nodos: Vec<Rect> = registrados("nodo:").into_iter().map(|(_, r)| r.expand(40.0)).collect();
    for fx in [0.1, 0.3, 0.5, 0.7, 0.9] {
        for fy in [0.15, 0.4, 0.6, 0.85] {
            let p = Pos2::new(l.left() + l.width() * fx, l.top() + l.height() * fy);
            if !nodos.iter().any(|r| r.contains(p)) && rect_de("minimapa").map(|m| !m.expand(10.0).contains(p)).unwrap_or(true) {
                return p;
            }
        }
    }
    panic!("no hay un punto vacio en el lienzo");
}

#[test]
fn arrastrar_desde_una_entrada_cableada_desconecta_en_vez_de_mover_el_nodo() {
    for be in ["mock", "scene_ir"] {
        let mut b = banco_nodos(be, "Compositing");
        let (_, _, _, dn, dp) = arista_visible(&b);
        let antes = b.snap().node_graph.edges.len();
        let pos_antes: Vec<[f32; 2]> = b.snap().node_graph.nodes.iter().map(|n| n.pos).collect();
        let desde = b.centro(&format!("pin:{dn}:{dp}"));
        let hasta = punto_vacio();
        b.arrastrar(desde, hasta, 8);
        assert_eq!(cuenta(&b.todos, "MoveNodes"), 0, "{be}: arrastrar una entrada no debe mover el nodo: {:?}", b.todos);
        assert!(hay(&b.todos, "DisconnectEdge"), "{be}: debe pedir desconectar: {:?}", b.todos);
        let pos_despues: Vec<[f32; 2]> = b.snap().node_graph.nodes.iter().map(|n| n.pos).collect();
        assert_eq!(pos_antes, pos_despues, "{be}: ningun nodo se movio");
        if be == "mock" {
            assert_eq!(b.snap().node_graph.edges.len(), antes - 1, "el cable se quito");
        }
    }
}

#[test]
fn arrastrar_una_entrada_cableada_hasta_otra_entrada_re_cablea_el_extremo() {
    let mut b = banco_nodos("mock", "Compositing");
    let g = b.snap().node_graph.clone();
    let (_, sn, sp, dn, dp) = arista_visible(&b);
    // otra entrada libre y visible, de un nodo distinto del origen
    let libre = g
        .nodes
        .iter()
        .filter(|n| n.id != sn && n.id != dn)
        .flat_map(|n| (0..n.inputs.len()).map(move |i| (n.id.clone(), i)))
        .find(|(n, i)| rect_de(&format!("pin:{n}:{i}")).is_some() && !g.edges.iter().any(|e| &e.dst_node == n && e.dst_port == *i));
    let Some((ln, lp)) = libre else { panic!("el grafo de prueba no tiene una entrada libre visible") };
    let desde = b.centro(&format!("pin:{dn}:{dp}"));
    let hasta = b.centro(&format!("pin:{ln}:{lp}"));
    b.arrastrar(desde, hasta, 8);
    assert!(hay(&b.todos, "DisconnectEdge") && hay(&b.todos, "ConnectPorts"), "{:?}", b.todos);
    let e = &b.snap().node_graph.edges;
    assert!(e.iter().any(|x| x.src_node == sn && x.src_port == sp && x.dst_node == ln && x.dst_port == lp), "el cable llega a la nueva entrada");
    assert!(!e.iter().any(|x| x.src_node == sn && x.src_port == sp && x.dst_node == dn && x.dst_port == dp), "y ya no a la vieja");
}

#[test]
fn soltar_un_cable_sobre_el_cuerpo_del_nodo_conecta_al_puerto_libre_mas_cercano() {
    let mut b = banco_nodos("mock", "Compositing");
    let g = b.snap().node_graph.clone();
    // origen visible; destino: nodo con una entrada libre y visible
    let mut caso = None;
    'a: for a in g.nodes.iter().filter(|n| !n.outputs.is_empty() && rect_de(&format!("pout:{}:0", n.id)).is_some()) {
        for d in g.nodes.iter().filter(|n| n.id != a.id) {
            let libre = (0..d.inputs.len()).find(|i| !g.edges.iter().any(|e| e.dst_node == d.id && e.dst_port == *i));
            if let (Some(i), Some(_)) = (libre, rect_de(&format!("nodo:{}", d.id))) {
                caso = Some((a.id.clone(), d.id.clone(), i));
                break 'a;
            }
        }
    }
    let (an, dn, libre) = caso.expect("hay un par origen/destino");
    let cuerpo = b.centro(&format!("nodo:{dn}"));
    let pin = b.centro(&format!("pin:{dn}:{libre}"));
    assert!((cuerpo - pin).length() > 14.0, "el centro del cuerpo no esta sobre el puerto");
    let desde = b.centro(&format!("pout:{an}:0"));
    b.arrastrar(desde, cuerpo, 8);
    assert_eq!(cuenta(&b.todos, "ConnectPorts"), 1, "soltar sobre el cuerpo conecta: {:?}", b.todos);
    assert!(b.snap().node_graph.edges.iter().any(|e| e.src_node == an && e.dst_node == dn), "el cable existe en el backend");
}

/// Trae al frente la pestana de la biblioteca de nodos (en Compositing comparte grupo con la linea de tiempo).
fn mostrar_biblioteca(b: &mut Banco) {
    let dock = b.shell.dock_activo();
    let path = dock.iter_all_tabs().find(|(_, p)| **p == pegcraft_ui_contract::panels::NODE_LIBRARY).map(|(path, _)| path).expect("la biblioteca esta en el dock");
    let _ = dock.set_active_tab(path);
    b.asentar(3);
}

#[test]
fn la_biblioteca_muestra_plantillas_al_abrirse() {
    let mut b = banco_nodos("mock", "Compositing");
    mostrar_biblioteca(&mut b);
    assert!(!registrados("plantilla:").is_empty(), "la categoria inicial no debe estar vacia");
}

#[test]
fn insertar_varios_nodos_seguidos_no_los_apila() {
    let mut b = banco_nodos("mock", "Compositing");
    mostrar_biblioteca(&mut b);
    let n0 = b.snap().node_graph.nodes.len();
    for _ in 0..3 {
        let (_, r) = registrados("plantilla:").into_iter().next().expect("hay plantillas");
        b.doble_clic(r.center());
        // pasa el tiempo suficiente para que el siguiente doble clic no se cuente como triple
        b.asentar(40);
    }
    let nuevos: Vec<[f32; 2]> = b.snap().node_graph.nodes.iter().skip(n0).map(|n| n.pos).collect();
    assert_eq!(nuevos.len(), 3, "se crearon tres nodos: {nuevos:?}");
    for i in 0..3 {
        for j in i + 1..3 {
            let d = Vec2::new(nuevos[i][0] - nuevos[j][0], nuevos[i][1] - nuevos[j][1]).length();
            assert!(d >= 20.0, "nodos {i} y {j} apilados a {d:.1}: {nuevos:?}");
        }
    }
}

#[test]
fn el_clic_derecho_en_un_nodo_lo_elige_y_abre_el_menu_del_nodo_no_el_del_lienzo() {
    let mut b = banco_nodos("mock", "Compositing");
    let id = b.snap().node_graph.nodes.iter().find(|n| rect_de(&format!("nodo:{}", n.id)).is_some()).expect("nodo visible").id.clone();
    let c = b.centro(&format!("nodo:{id}"));
    b.clic_con(c, PointerButton::Secondary, Modifiers::NONE);
    b.asentar(2);
    assert_eq!(b.snap().selection.selected_nodes, vec![id.clone()], "el clic derecho elige el nodo");
    assert!(rect_de("menu:propiedades_capa").is_some(), "menu del nodo");
    assert!(rect_de("menu:nodo:borrar").is_some(), "el menu del nodo ofrece borrar");
    assert!(rect_de("menu:lienzo:mostrar_todo").is_none(), "no debe salir tambien el menu del lienzo");
}

#[test]
fn el_menu_del_lienzo_no_ofrece_agrupar_ni_crear_fondo_sin_seleccion() {
    let mut b = banco_nodos("mock", "Compositing");
    let p = punto_vacio();
    b.clic_con(p, PointerButton::Secondary, Modifiers::NONE);
    b.asentar(2);
    assert!(rect_de("menu:lienzo:mostrar_todo").is_some(), "menu del lienzo abierto");
    assert!(rect_de("menu:lienzo:agrupar").is_none(), "sin seleccion no se ofrece agrupar");
    assert!(rect_de("menu:lienzo:crear_fondo").is_none(), "sin seleccion no se ofrece crear fondo");
}
