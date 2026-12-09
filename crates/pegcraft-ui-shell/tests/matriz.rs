//! Sonda de la matriz de interaccion: ejecuta cada gesto basico contra el backend sintetico y contra el de `scene_ir`
//! y escribe una fila por gesto (comandos emitidos, rechazo, cambio observado). No afirma nada: es la medicion que
//! sustenta `docs/informes/ui-interaccion-matriz.md`. Se corre con `cargo test -p pegcraft-ui-shell --test matriz -- --nocapture --test-threads=1`.

mod comun;

use comun::Banco;
use egui::{Key, Modifiers, Pos2, Vec2};
use pegcraft_ui_contract::{StudioBackend, UiCommand};
use pegcraft_ui_ir::SceneIrBackend;
use pegcraft_ui_mock::MockBackend;
use pegcraft_ui_shell::estado::rect_de;
use pegcraft_ui_shell::paneles::camara::{esquinas, Vista};
use pegcraft_ui_shell::paneles::nodos::{curva, puerto_pos, Camara};
use std::path::PathBuf;

fn ejemplo() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../pegcraft-ui-ir/ejemplos/escena_basica.json")
}

fn banco(nombre: &str) -> Banco {
    let b: Box<dyn StudioBackend> = if nombre == "mock" { Box::new(MockBackend::new()) } else { Box::new(SceneIrBackend::abrir(&ejemplo()).unwrap()) };
    let mut b = Banco::con(b);
    b.dispatch(UiCommand::SwitchWorkspace("Compositing".into()));
    b.shell.st.grafo.zoom_forzado = Some(1.0);
    b.shell.st.grafo.ajustar = true;
    b.asentar(5);
    b.tomar();
    b
}

fn nombres(b: &Banco) -> String {
    let mut v: Vec<&str> = b.todos.iter().map(|c| c.variant_name()).collect();
    v.dedup();
    v.join(",")
}

fn fila(gesto: &str, backend: &str, b: &Banco, efecto: &str) {
    println!("FILA | {gesto} | {backend} | emite: {} | rechazo: {} | {efecto}", nombres(b), b.shell.st.ultimo_rechazo.clone().unwrap_or_else(|| "-".into()));
}

fn posiciones(b: &Banco) -> Vec<(String, [f32; 2])> {
    b.snap().node_graph.nodes.iter().map(|n| (n.id.clone(), n.pos)).collect()
}

fn cam_nodos(b: &Banco) -> Camara {
    let r = rect_de("lienzo_nodos").unwrap();
    Camara { origen: r.min, zoom: b.shell.st.grafo.zoom, pan: b.shell.st.grafo.pan }
}

fn primer_hijo(b: &Banco) -> String {
    b.snap().node_graph.nodes.iter().find(|n| n.kind != pegcraft_ui_contract::NodeKind::Composite && n.kind != pegcraft_ui_contract::NodeKind::Display && !n.id.contains(".cut")).unwrap().id.clone()
}

#[test]
fn sonda() {
    for be in ["mock", "scene_ir"] {
        // seleccionar nodo por clic
        let mut b = banco(be);
        let id = primer_hijo(&b);
        b.clic_en(&format!("nodo:{id}"));
        fila("seleccionar nodo (clic)", be, &b, &format!("seleccion={:?}", b.snap().selection.selected_nodes));

        // banda con Mayus
        let mut b = banco(be);
        let r = rect_de("lienzo_nodos").unwrap();
        b.arrastrar_con(Pos2::new(r.max.x - 3.0, r.min.y + 100.0), Pos2::new(r.min.x + 3.0, r.min.y + 3.0), 6, Modifiers::SHIFT);
        fila("seleccionar con banda (Mayus)", be, &b, &format!("seleccion={}", b.snap().selection.selected_nodes.len()));
        println!("DEBUG lienzo {:?}; nodos {:?}", r, pegcraft_ui_shell::estado::registrados("nodo:").iter().map(|(n, rc)| format!("{n}{rc:?}")).collect::<Vec<_>>());

        // mover nodo + deshacer
        let mut b = banco(be);
        let id = primer_hijo(&b);
        let antes = posiciones(&b);
        let c = b.centro(&format!("nodo:{id}"));
        b.arrastrar(c + Vec2::new(0.0, 6.0), c + Vec2::new(70.0, 46.0), 6);
        let despues = posiciones(&b);
        let movido = antes.iter().zip(&despues).filter(|(a, d)| a.1 != d.1).count();
        let n_mov = b.todos.iter().filter(|c| c.variant_name() == "MoveNodes").count();
        fila("mover nodo arrastrando", be, &b, &format!("nodos movidos={movido} comandos MoveNodes={n_mov} deshacer_posible={}", b.snap().undo_state.can_undo));
        b.tomar();
        b.tecla(Key::Z, Modifiers::COMMAND);
        let tras = posiciones(&b);
        println!("FILA | deshacer el movimiento | {be} | vuelve={}", tras == antes);

        // conectar salida -> entrada
        let mut b = banco(be);
        let g = b.snap().node_graph.clone();
        let mut hecho = false;
        'o: for a in g.nodes.iter().filter(|n| !n.outputs.is_empty()) {
            for d in g.nodes.iter().filter(|n| n.id != a.id && !n.inputs.is_empty()) {
                if g.edges.iter().any(|e| e.src_node == a.id && e.dst_node == d.id) {
                    continue;
                }
                let (Some(ra), Some(rd)) = (rect_de(&format!("pout:{}:0", a.id)), rect_de(&format!("pin:{}:0", d.id))) else { continue };
                let n_antes = g.edges.len();
                println!("DEBUG pout {:?} nodo {:?} pin {:?} nodo {:?}", ra, rect_de(&format!("nodo:{}", a.id)), rd, rect_de(&format!("nodo:{}", d.id)));
                b.mover(ra.center());
                b.asentar(1);
                b.cuadro(vec![egui::Event::PointerButton { pos: ra.center(), button: egui::PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE }]);
                b.mover(ra.center() + Vec2::new(10.0, 10.0));
                b.mover(ra.center() + Vec2::new(40.0, 40.0));
                println!("DEBUG cable en curso: {:?}; arrastre: {:?}", b.shell.st.grafo.cable, b.shell.st.grafo.arrastre.is_some());
                b.cuadro(vec![egui::Event::PointerButton { pos: rd.center(), button: egui::PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE }]);
                b.asentar(2);
                fila("conectar salida->entrada (arrastrar)", be, &b, &format!("{} -> {}; cables {}->{}", a.name, d.name, n_antes, b.snap().node_graph.edges.len()));
                hecho = true;
                break 'o;
            }
        }
        if !hecho {
            println!("FILA | conectar salida->entrada | {be} | sin pares visibles");
        }

        // desconectar: clic en un cable + Supr
        let mut b = banco(be);
        let g = b.snap().node_graph.clone();
        let cam = cam_nodos(&b);
        let e = &g.edges[0];
        let (a, d) = (g.nodes.iter().find(|n| n.id == e.src_node).unwrap(), g.nodes.iter().find(|n| n.id == e.dst_node).unwrap());
        let pts = curva(puerto_pos(&cam, a, e.src_port, true), puerto_pos(&cam, d, e.dst_port, false), false, cam.zoom);
        let medio: Pos2 = pts[pts.len() / 2];
        let n_antes = g.edges.len();
        b.clic(medio);
        b.tecla(Key::Delete, Modifiers::NONE);
        fila("borrar cable (clic + Supr)", be, &b, &format!("cables {}->{}", n_antes, b.snap().node_graph.edges.len()));

        // borrar nodo
        let mut b = banco(be);
        let id = primer_hijo(&b);
        let n_antes = b.snap().node_graph.nodes.len();
        b.clic_en(&format!("nodo:{id}"));
        b.tecla(Key::Delete, Modifiers::NONE);
        fila("borrar nodo (clic + Supr)", be, &b, &format!("nodos {}->{}", n_antes, b.snap().node_graph.nodes.len()));

        // insertar nodo: insercion rapida (Intro, texto, Intro)
        let mut b = banco(be);
        let n_antes = b.snap().node_graph.nodes.len();
        let lib = b.snap().node_graph.node_library.templates.len();
        let r = rect_de("lienzo_nodos").unwrap();
        b.mover(r.center());
        b.tecla(Key::Enter, Modifiers::NONE);
        b.cuadro(vec![egui::Event::Text("comp".into())]);
        b.tecla(Key::Enter, Modifiers::NONE);
        fila("insertar nodo (Intro, nombre, Intro)", be, &b, &format!("plantillas en biblioteca={lib}; CreateNode x{}; nodos {}->{}", comun::cuenta(&b.todos, "CreateNode"), n_antes, b.snap().node_graph.nodes.len()));

        // camara: clic sobre la imagen para elegir pieza
        let mut b = banco(be);
        b.dispatch(UiCommand::SwitchWorkspace("Default".into()));
        b.asentar(4);
        b.tomar();
        let rc = rect_de("lienzo_camara").unwrap();
        let img = b.snap().viewport.frame_image.clone();
        let v = Vista::nueva(rc, [img.width as f32, img.height as f32], &b.snap().viewport.view_toggles);
        let punto = v.a_pantalla([img.width as f32 * 0.55, img.height as f32 * 0.55]);
        b.clic(punto);
        fila("elegir pieza con clic en la camara", be, &b, &format!("capa={:?} nodos={:?}", b.snap().selection.selected_layer, b.snap().selection.selected_nodes));

        // transformar: con una pieza elegida, mover/escalar/rotar con la caja
        let mut b = banco(be);
        b.dispatch(UiCommand::SwitchWorkspace("Default".into()));
        let ancho = b.snap().viewport.frame_image.width as f32;
        let ids: Vec<String> = b.snap().node_graph.nodes.iter().map(|n| n.id.clone()).chain(b.snap().timeline.layers.iter().map(|l| l.id.clone())).collect();
        for p in ids {
            b.dispatch(UiCommand::SelectNodes(vec![p.clone()]));
            if b.snap().viewport.gizmos.selection_box.as_ref().is_some_and(|c| c.half_size[0] < ancho / 5.0) {
                break;
            }
            b.dispatch(UiCommand::SelectLayer(Some(p.clone())));
            if b.snap().viewport.gizmos.selection_box.as_ref().is_some_and(|c| c.half_size[0] < ancho / 5.0) {
                break;
            }
        }
        b.asentar(3);
        b.tomar();
        match b.snap().viewport.gizmos.selection_box.clone() {
            None => println!("FILA | caja de seleccion | {be} | sin caja para la seleccion {:?}", b.snap().selection),
            Some(caja) => {
                let rc = rect_de("lienzo_camara").unwrap();
                let img = b.snap().viewport.frame_image.clone();
                let dim = [img.width as f32, img.height as f32];
                let t = b.snap().viewport.view_toggles.clone();
                let v = Vista::nueva(rc, dim, &t);
                b.dispatch(UiCommand::SelectTool("transform".into()));
                b.tomar();
                let c0 = v.a_pantalla(caja.center);
                b.arrastrar(c0, c0 + Vec2::new(30.0, 20.0), 6);
                let caja1 = b.snap().viewport.gizmos.selection_box.clone().unwrap();
                fila("mover pieza (arrastrar caja)", be, &b, &format!("centro {:?}->{:?}", caja.center.map(|x| x.round()), caja1.center.map(|x| x.round())));
                b.tomar();
                let e = esquinas(&caja1);
                let esq = v.a_pantalla(e[2]);
                b.arrastrar(esq, esq + Vec2::new(30.0, 30.0), 6);
                let caja2 = b.snap().viewport.gizmos.selection_box.clone().unwrap();
                fila("escalar pieza (asa de esquina)", be, &b, &format!("mitad {:?}->{:?}", caja1.half_size.map(|x| x.round()), caja2.half_size.map(|x| x.round())));
                b.tomar();
                let e = esquinas(&caja2);
                let (m, c) = (v.a_pantalla(e[0]).lerp(v.a_pantalla(e[1]), 0.5), v.a_pantalla(e[0]).lerp(v.a_pantalla(e[2]), 0.5));
                let asa = m + (m - c).normalized() * 18.0;
                b.arrastrar(asa, asa + Vec2::new(40.0, 10.0), 6);
                let caja3 = b.snap().viewport.gizmos.selection_box.clone().unwrap();
                fila("rotar pieza (asa)", be, &b, &format!("rotacion {:.1}->{:.1}", caja2.rotation_deg, caja3.rotation_deg));
                b.tomar();
                if let Some(pv) = b.snap().viewport.gizmos.pivot {
                    let p = v.a_pantalla(pv);
                    let antes = b.snap().viewport.gizmos.pivot;
                    b.arrastrar(p, p + Vec2::new(25.0, 0.0), 5);
                    fila("mover pivote (arrastrar)", be, &b, &format!("pivote {:?}->{:?}", antes, b.snap().viewport.gizmos.pivot));
                }
                b.tomar();
                b.tecla(Key::Z, Modifiers::COMMAND);
                println!("FILA | deshacer transformacion | {be} | emite: {} | caja {:?}", nombres(&b), b.snap().viewport.gizmos.selection_box.as_ref().map(|c| c.center.map(|x| x.round())));
            }
        }

        // propiedad: opacidad del primer nodo por backend
        let mut b = banco(be);
        let id = primer_hijo(&b);
        b.clic_en(&format!("nodo:{id}"));
        let sch = b.snap().node_properties.clone();
        match sch.and_then(|s| s.sections.first().and_then(|x| x.controls.first().map(|c| (c.key.clone(), c.value.clone())))) {
            None => println!("FILA | editar propiedad | {be} | sin esquema de propiedades"),
            Some((k, v)) => {
                let r = b.shell.dispatch(UiCommand::SetNodeProperty { node_id: id.clone(), key: k.clone(), value: v, commit: true });
                println!("FILA | editar propiedad ({k}) | {be} | resultado {:?}", r);
            }
        }
    }
}
