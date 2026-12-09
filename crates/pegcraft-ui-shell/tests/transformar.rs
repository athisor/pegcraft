//! Transformar con la caja de la camara: escalar anclado en la esquina opuesta, girar fuera de la esquina y mover el pivote.
//! Se mide con rectangulos y posiciones del lienzo (esquinas de la caja, pivote, centro), contra los dos backends.

mod comun;

use comun::{cuenta, Banco};
use egui::Vec2;
use pegcraft_ui_contract::{OrientedBox, StudioBackend, UiCommand};
use pegcraft_ui_ir::SceneIrBackend;
use pegcraft_ui_mock::MockBackend;
use pegcraft_ui_shell::estado::rect_de;
use pegcraft_ui_shell::paneles::camara::{esquinas, Vista};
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

fn pivote(b: &Banco) -> [f32; 2] {
    b.snap().viewport.gizmos.pivot.expect("hay pivote")
}

fn dist(a: [f32; 2], b: [f32; 2]) -> f32 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2)).sqrt()
}

fn huella(b: &Banco) -> u64 {
    b.snap().viewport.frame_image.pixels.iter().fold(1469598103934665603u64, |h, p| (h ^ *p as u64).wrapping_mul(1099511628211))
}

/// Deja una pieza simetrica elegida, la herramienta Transformar activa y la camara a la vista.
fn preparar(be: &str) -> Banco {
    let b: Box<dyn StudioBackend> = if be == "mock" { Box::new(MockBackend::new()) } else { Box::new(SceneIrBackend::abrir(&ejemplo()).unwrap()) };
    let mut b = Banco::con(b);
    if be == "mock" {
        b.dispatch(UiCommand::SwitchWorkspace("Default".into()));
        b.dispatch(UiCommand::SelectTool("transform".into()));
        let ancho = b.snap().viewport.frame_image.width as f32;
        let p = b.snap().viewport.gizmos.pick_boxes.iter().find(|p| p.bounds.half_size[0] < ancho / 5.0 && p.bounds.half_size[0] > 8.0).cloned().expect("pieza chica");
        let v = vista_camara(&b);
        b.clic(v.a_pantalla(p.bounds.center));
        assert_eq!(b.snap().selection.selected_layer.as_deref(), Some(p.layer_id.as_str()));
    } else {
        b.dispatch(UiCommand::SwitchWorkspace("Compositing".into()));
        b.dispatch(UiCommand::CreateNode { template_id: "rect".into(), pos: [10.0, 10.0] });
        b.dispatch(UiCommand::SwitchWorkspace("Default".into()));
        b.dispatch(UiCommand::SelectTool("transform".into()));
    }
    b.asentar(3);
    b.tomar();
    b
}

fn borradores(b: &Banco) -> Vec<(f32, f32, f32, f32, f32, Option<[f32; 2]>)> {
    b.todos.iter().filter_map(|c| if let UiCommand::TransformSelectionDraft { dx, dy, d_rot, d_sx, d_sy, anchor, .. } = c { Some((*dx, *dy, *d_rot, *d_sx, *d_sy, *anchor)) } else { None }).collect()
}

#[test]
fn escalar_con_una_esquina_deja_quieta_la_esquina_opuesta() {
    for be in ["mock", "scene_ir"] {
        let mut b = preparar(be);
        let v = vista_camara(&b);
        for (i, delta) in [(2usize, Vec2::new(30.0, 30.0)), (0, Vec2::new(-20.0, -20.0)), (1, Vec2::new(25.0, -25.0))] {
            let c_ini = caja(&b);
            let e_ini = esquinas(&c_ini);
            let opuesta = e_ini[(i + 2) % 4];
            let asa = v.a_pantalla(e_ini[i]);
            b.tomar();
            b.arrastrar(asa, asa + delta, 6);
            let e_fin = esquinas(&caja(&b));
            assert!(dist(e_fin[(i + 2) % 4], opuesta) < 1.0, "{be}: la esquina {} no debe moverse: {:?} -> {:?}", (i + 2) % 4, opuesta, e_fin[(i + 2) % 4]);
            let c_fin = caja(&b);
            assert!(c_fin.half_size[0] * c_fin.half_size[1] > c_ini.half_size[0] * c_ini.half_size[1] * 1.05, "{be}: la caja crece {:?} -> {:?}", c_ini.half_size, c_fin.half_size);
            let con_ancla = borradores(&b).iter().filter(|d| d.5.is_some_and(|a| dist(a, opuesta) < 1.0)).count();
            assert!(con_ancla >= 3, "{be}: los borradores llevan la esquina opuesta como ancla ({con_ancla})");
        }
        // el contrato viejo (sin ancla) sigue escalando desde el pivote: no se movio nada del comportamiento anterior
        let e = esquinas(&caja(&b));
        let p = pivote(&b);
        b.dispatch(UiCommand::TransformSelectionDraft { dx: 0.0, dy: 0.0, d_rot: 0.0, d_sx: 0.5, d_sy: 0.5, anchor: None, commit: true });
        assert!(dist(pivote(&b), p) < 0.5, "{be}: sin ancla el pivote sigue quieto");
        assert!(dist(esquinas(&caja(&b))[0], e[0]) > 1.0, "{be}: sin ancla la esquina se aleja");
    }
}

#[test]
fn arrastrar_fuera_de_la_esquina_gira_alrededor_del_pivote_sin_escalar() {
    for be in ["mock", "scene_ir"] {
        let mut b = preparar(be);
        let c0 = caja(&b);
        let p0 = pivote(&b);
        let v = vista_camara(&b);
        let esq = v.a_pantalla(esquinas(&c0)[2]);
        let centro = v.a_pantalla(p0);
        let fuera = esq + (esq - v.a_pantalla(c0.center)).normalized() * 22.0;
        // arco de unos 40 grados alrededor del pivote
        let r = fuera - centro;
        let (s, c) = 40f32.to_radians().sin_cos();
        let fin = centro + Vec2::new(r.x * c - r.y * s, r.x * s + r.y * c);
        b.tomar();
        b.arrastrar(fuera, fin, 8);
        let d = borradores(&b);
        assert!(d.iter().any(|x| x.2.abs() > 0.1), "{be}: hubo giro ({} borradores)", d.len());
        assert!(d.iter().all(|x| x.3 == 0.0 && x.4 == 0.0), "{be}: girar no escala");
        let total: f32 = d.iter().map(|x| x.2).sum();
        assert!((total.abs() - 40.0).abs() < 6.0, "{be}: giro total {total} cerca de 40");
        assert!(dist(pivote(&b), p0) < 0.5, "{be}: el pivote no se mueve al girar");
        let c1 = caja(&b);
        assert!(dist(esquinas(&c1)[2], esquinas(&c0)[2]) > 5.0, "{be}: la esquina dio la vuelta alrededor del pivote");
    }
}

#[test]
fn arrastrar_el_pivote_lo_mueve_sin_tocar_la_pieza_ni_la_pila_de_deshacer() {
    for be in ["mock", "scene_ir"] {
        let mut b = preparar(be);
        let c0 = caja(&b);
        let p0 = pivote(&b);
        let h0 = huella(&b);
        let undo0 = b.snap().undo_state.clone();
        let v = vista_camara(&b);
        let origen = v.a_pantalla(p0);
        b.tomar();
        b.arrastrar(origen, origen + Vec2::new(25.0, 15.0), 6);
        let p1 = pivote(&b);
        let esperado = [p0[0] + 25.0 / v.escala, p0[1] + 15.0 / v.escala];
        assert!(dist(p1, esperado) < 1.5, "{be}: pivote {p0:?} -> {p1:?}, esperado {esperado:?}");
        assert!(cuenta(&b.todos, "MovePivot") >= 3, "{be}: el gesto manda MovePivot");
        assert!(borradores(&b).is_empty(), "{be}: mover el pivote no transforma la pieza");
        let c1 = caja(&b);
        assert!(dist(c1.center, c0.center) < 0.01 && (c1.half_size[0] - c0.half_size[0]).abs() < 0.01, "{be}: la caja queda igual");
        assert_eq!(huella(&b), h0, "{be}: el visor no cambia");
        assert_eq!(b.snap().undo_state, undo0, "{be}: el pivote no es un paso de deshacer");
    }
}

#[test]
fn el_pivote_movido_es_el_centro_del_giro_y_de_la_escala() {
    for be in ["mock", "scene_ir"] {
        let mut b = preparar(be);
        let c0 = caja(&b);
        let nuevo = [c0.center[0] + 90.0, c0.center[1] - 50.0];
        let r = b.shell.dispatch(UiCommand::MovePivot { pos: nuevo, commit: true });
        assert!(r.is_applied(), "{be}: {r:?}");
        b.asentar(2);
        assert!(dist(pivote(&b), nuevo) < 0.01, "{be}: el pivote queda donde se pidio");
        // giro de 30 grados: el centro de la caja da la vuelta alrededor del pivote (misma distancia, 30 grados de angulo)
        let ant = [c0.center[0] - nuevo[0], c0.center[1] - nuevo[1]];
        b.dispatch(UiCommand::TransformSelectionDraft { dx: 0.0, dy: 0.0, d_rot: 30.0, d_sx: 0.0, d_sy: 0.0, anchor: None, commit: true });
        let c1 = caja(&b);
        let ahora = [c1.center[0] - nuevo[0], c1.center[1] - nuevo[1]];
        let (l0, l1) = ((ant[0].powi(2) + ant[1].powi(2)).sqrt(), (ahora[0].powi(2) + ahora[1].powi(2)).sqrt());
        assert!((l0 - l1).abs() < 0.5, "{be}: el centro conserva su distancia al pivote ({l0} -> {l1})");
        let ang = (ant[0] * ahora[1] - ant[1] * ahora[0]).atan2(ant[0] * ahora[0] + ant[1] * ahora[1]).to_degrees();
        assert!((ang.abs() - 30.0).abs() < 0.5, "{be}: giro de 30 grados alrededor del pivote, fue {ang}");
        assert!(dist(pivote(&b), nuevo) < 0.01, "{be}: girar no mueve el pivote");
        // escala 1.5 desde el pivote movido: el centro se aleja un 50 %
        let antes = [c1.center[0] - nuevo[0], c1.center[1] - nuevo[1]];
        b.dispatch(UiCommand::TransformSelectionDraft { dx: 0.0, dy: 0.0, d_rot: 0.0, d_sx: 0.5, d_sy: 0.5, anchor: None, commit: true });
        let c2 = caja(&b);
        let despues = [c2.center[0] - nuevo[0], c2.center[1] - nuevo[1]];
        let (m0, m1) = ((antes[0].powi(2) + antes[1].powi(2)).sqrt(), (despues[0].powi(2) + despues[1].powi(2)).sqrt());
        assert!(m1 > m0 * 1.3, "{be}: la escala se hace desde el pivote ({m0} -> {m1})");
    }
}

#[test]
fn escalar_con_ancla_deja_quieto_ese_punto_y_cambiar_de_seleccion_suelta_el_pivote() {
    for be in ["mock", "scene_ir"] {
        let mut b = preparar(be);
        let c0 = caja(&b);
        let e0 = esquinas(&c0);
        let p_inicial = pivote(&b);
        b.dispatch(UiCommand::TransformSelectionDraft { dx: 0.0, dy: 0.0, d_rot: 0.0, d_sx: 0.5, d_sy: 0.5, anchor: Some(e0[0]), commit: true });
        let c1 = caja(&b);
        assert!(dist(esquinas(&c1)[0], e0[0]) < 0.5, "{be}: el ancla no se mueve");
        assert!(c1.half_size[0] > c0.half_size[0] * 1.3, "{be}: la caja crece");
        // un pivote movido se pierde al elegir otra cosa y volver
        let r = b.shell.dispatch(UiCommand::MovePivot { pos: [e0[2][0] + 7.0, e0[2][1] + 7.0], commit: true });
        assert!(r.is_applied(), "{be}: {r:?}");
        let id = b.snap().selection.selected_layer.clone().or_else(|| b.snap().selection.selected_nodes.first().cloned()).expect("seleccion");
        b.dispatch(UiCommand::SelectLayer(None));
        b.dispatch(UiCommand::SelectLayer(Some(id)));
        let p = pivote(&b);
        assert!(dist(p, [e0[2][0] + 7.0, e0[2][1] + 7.0]) > 1.0, "{be}: el pivote movido se descarta al cambiar la seleccion");
        let _ = p_inicial;
    }
}

#[test]
fn mover_el_pivote_sin_nada_elegido_se_rechaza_y_sin_mover_nada() {
    for be in ["mock", "scene_ir"] {
        let mut b = preparar(be);
        b.dispatch(UiCommand::SelectLayer(None));
        let r = b.shell.dispatch(UiCommand::MovePivot { pos: [1.0, 1.0], commit: true });
        assert!(r.is_rejected(), "{be}: {r:?}");
        assert!(b.snap().viewport.gizmos.pivot.is_none(), "{be}: sin seleccion no hay pivote");
    }
}
