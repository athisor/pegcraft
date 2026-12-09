//! Geometria pura (vista, grafo, LOD), linea de comandos y los cinco espacios de trabajo dibujados sin ventana.

mod comun;

use comun::Banco;
use egui::{Pos2, Rect, Vec2};
use pegcraft_ui_contract::{panels, UiCommand, ViewToggles};
use pegcraft_ui_shell::cli::{aplicar_escenario, guardar_png, parsear};
use pegcraft_ui_shell::estado::{rect_de, registrados};
use pegcraft_ui_shell::paneles::camara::{en_caja, esquinas, Vista};
use pegcraft_ui_shell::paneles::nodos::{curva, detalle, dist_polilinea, encuadrar, Camara, Detalle};

fn toggles(zoom: f32, pan: [f32; 2], rot: f32, espejo: bool) -> ViewToggles {
    ViewToggles { onion_skin: false, grid: false, light_table: false, lock_guides: false, color_space_label: "sRGB".into(), zoom, pan, rotation_deg: rot, mirrored: espejo }
}

#[test]
fn la_vista_de_camara_es_invertible_con_giro_espejo_pan_y_zoom() {
    let rect = Rect::from_min_size(Pos2::new(30.0, 40.0), Vec2::new(800.0, 500.0));
    for (z, pan, rot, esp) in [(1.0, [0.0, 0.0], 0.0, false), (2.5, [12.0, -7.0], 33.0, false), (0.4, [-30.0, 9.0], -70.0, true), (8.0, [1.0, 1.0], 180.0, true)] {
        let v = Vista::nueva(rect, [320.0, 180.0], &toggles(z, pan, rot, esp));
        for p in [[0.0, 0.0], [320.0, 180.0], [100.5, 20.25], [160.0, 90.0]] {
            let q = v.a_lienzo(v.a_pantalla(p));
            assert!((q[0] - p[0]).abs() < 1e-2 && (q[1] - p[1]).abs() < 1e-2, "{p:?} -> {q:?} (z={z}, rot={rot}, espejo={esp})");
        }
    }
}

#[test]
fn sin_giro_el_lienzo_queda_centrado_y_el_espejo_lo_voltea() {
    let rect = Rect::from_min_size(Pos2::ZERO, Vec2::new(640.0, 360.0));
    let v = Vista::nueva(rect, [320.0, 180.0], &toggles(1.0, [0.0, 0.0], 0.0, false));
    let c = v.a_pantalla([160.0, 90.0]);
    assert!((c - rect.center()).length() < 1e-3);
    let izq = v.a_pantalla([0.0, 90.0]);
    let vm = Vista::nueva(rect, [320.0, 180.0], &toggles(1.0, [0.0, 0.0], 0.0, true));
    let izq_m = vm.a_pantalla([0.0, 90.0]);
    assert!(izq.x < rect.center().x && izq_m.x > rect.center().x);
}

#[test]
fn la_caja_orientable_se_calcula_y_se_prueba_con_su_giro() {
    let b = pegcraft_ui_contract::OrientedBox { center: [100.0, 50.0], half_size: [20.0, 10.0], rotation_deg: 90.0 };
    let e = esquinas(&b);
    // girada 90 grados la caja es alta: la esquina (-20,-10) pasa a (+10,-20)
    assert!((e[0][0] - 110.0).abs() < 1e-3 && (e[0][1] - 30.0).abs() < 1e-3, "{e:?}");
    assert!(en_caja(&b, [100.0, 69.0]) && !en_caja(&b, [119.0, 50.0]));
}

#[test]
fn la_camara_del_grafo_convierte_en_los_dos_sentidos_y_el_lod_cambia_con_el_zoom() {
    let c = Camara { origen: Pos2::new(10.0, 20.0), zoom: 1.7, pan: Vec2::new(-30.0, 15.0) };
    let g = c.a_grafo(c.a_pantalla([123.0, -45.0]));
    assert!((g[0] - 123.0).abs() < 1e-3 && (g[1] + 45.0).abs() < 1e-3);
    assert_eq!(detalle(0.2), Detalle::Bloque);
    assert_eq!(detalle(0.6), Detalle::Nombre);
    assert_eq!(detalle(1.0), Detalle::Completo);
}

#[test]
fn encuadrar_pone_la_caja_dentro_de_la_vista() {
    let caja = Rect::from_min_size(Pos2::new(100.0, 100.0), Vec2::new(2000.0, 900.0));
    let vista = Rect::from_min_size(Pos2::ZERO, Vec2::new(600.0, 400.0));
    let (z, pan) = encuadrar(caja, vista);
    let a = Pos2::new(caja.left() * z + pan.x, caja.top() * z + pan.y);
    let b = Pos2::new(caja.right() * z + pan.x, caja.bottom() * z + pan.y);
    assert!(vista.contains(a) && vista.contains(b), "{a:?} {b:?}");
}

#[test]
fn los_cables_nacen_en_el_origen_llegan_al_destino_y_se_pueden_tocar() {
    let (p0, p1) = (Pos2::new(10.0, 10.0), Pos2::new(210.0, 190.0));
    for ang in [false, true] {
        let c = curva(p0, p1, ang, 1.0);
        assert_eq!(c.first(), Some(&p0));
        assert_eq!(c.last(), Some(&p1));
    }
    let c = curva(p0, p1, false, 1.0);
    let medio = c[c.len() / 2];
    assert!(dist_polilinea(medio, &c) < 0.5);
    assert!(dist_polilinea(Pos2::new(500.0, 500.0), &c) > 100.0);
}

#[test]
fn la_linea_de_comandos_se_interpreta_y_rechaza_valores_malos() {
    let a = parsear(&["--workspace".into(), "Scripting".into(), "--select".into(), "A".into(), "--select".into(), "B".into(), "--frame".into(), "9".into(), "--size".into(), "800x600".into(), "--float".into(), "camera".into(), "--abrir".into(), "x.json".into()]).unwrap();
    assert_eq!(a.workspace.as_deref(), Some("Scripting"));
    assert_eq!(a.select, vec!["A", "B"]);
    assert_eq!(a.frame, Some(9));
    assert_eq!(a.tamano, Some((800, 600)));
    assert_eq!(a.flotantes, vec!["camera"]);
    assert_eq!(a.resto, vec!["--abrir", "x.json"], "lo que el shell no conoce se lo deja al binario");
    assert!(parsear(&["--frame".into(), "x".into()]).is_err());
    assert!(parsear(&["--size".into(), "800".into()]).is_err());
    assert!(parsear(&["--workspace".into()]).is_err());
}

#[test]
fn el_escenario_de_captura_usa_solo_comandos() {
    let mut b = Banco::nuevo();
    let hijo = {
        let mut m = Banco::nuevo();
        let g = m.snap().node_graph.nodes.iter().find(|n| n.name == "Bot_Rig").unwrap().id.clone();
        m.dispatch(UiCommand::EnterGroup(g));
        m.snap().node_graph.nodes[0].name.clone()
    };
    let a = parsear(&["--workspace".into(), "Compositing".into(), "--enter".into(), "Bot_Rig".into(), "--select".into(), "__PRIMERO__".into(), "--tool".into(), "transform".into(), "--frame".into(), "7".into()]).unwrap();
    let mut a = a;
    a.select = vec![hijo];
    let avisos = aplicar_escenario(&mut b.shell, &a);
    assert!(avisos.is_empty(), "{avisos:?}");
    let s = b.snap();
    assert_eq!(s.workspaces.active, "Compositing");
    assert_eq!(s.node_graph.current_scope.len(), 2);
    assert_eq!(s.active_tool.tool, "transform");
    assert_eq!(s.scene_meta.current_frame, 7);
    assert_eq!(s.selection.selected_nodes.len(), 1);
    let mal = parsear(&["--select".into(), "NoExiste".into(), "--float".into(), "xsheet".into()]).unwrap();
    assert_eq!(aplicar_escenario(&mut b.shell, &mal).len(), 2);
}

#[test]
fn guardar_png_escribe_un_png_valido() {
    let dir = std::env::temp_dir().join(format!("pegcraft_ui_png_{}", std::process::id()));
    let ruta = dir.join("x.png");
    let img = egui::ColorImage::filled([4, 3], egui::Color32::from_rgb(10, 20, 30));
    guardar_png(&ruta, &img).unwrap();
    let bytes = std::fs::read(&ruta).unwrap();
    assert_eq!(&bytes[1..4], b"PNG");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn los_cinco_espacios_dibujan_todos_sus_paneles_con_tamano_visible() {
    for w in panels::WORKSPACES {
        let mut b = Banco::nuevo();
        b.dispatch(UiCommand::SwitchWorkspace(w.to_string()));
        b.asentar(6);
        let abiertos = b.snap().workspaces.open_panels.clone();
        let mut visibles = b.shell.paneles_visibles();
        visibles.sort_unstable();
        let mut esperados: Vec<&str> = abiertos.iter().map(|s| s.as_str()).collect();
        esperados.sort_unstable();
        assert_eq!(visibles, esperados, "{w}");
        let rects = registrados("panel:");
        let hojas = b.shell.dock_activo().iter_leaves().count();
        assert_eq!(rects.len(), hojas, "{w}: cada grupo de pestanas dibuja su pestana activa");
        assert!(hojas >= 2 && hojas <= abiertos.len(), "{w}");
        for (n, r) in rects {
            // la barra lateral de herramientas es una columna de botones de 32 px: basta con que se vea entera
            let ancho_min = if n == "panel:toolbar" { 34.0 } else { 60.0 };
            assert!(r.width() >= ancho_min && r.height() >= 40.0, "{w}: {n} es demasiado pequeno: {r:?}");
        }
    }
}

#[test]
fn con_zoom_bajo_el_grafo_pasa_a_bloques_y_sigue_siendo_seleccionable() {
    let mut b = Banco::nuevo();
    b.dispatch(UiCommand::SwitchWorkspace("Compositing".into()));
    b.asentar(4);
    b.shell.st.grafo.zoom = 0.25;
    b.asentar(3);
    assert!((b.shell.st.grafo.zoom - 0.25).abs() < 1e-6);
    let id = b.snap().node_graph.nodes[3].id.clone();
    b.tomar();
    b.clic_en(&format!("nodo:{id}"));
    assert!(b.todos.contains(&UiCommand::SelectNodes(vec![id])));
    assert!(rect_de("pout:nada:0").is_none(), "en LOD de bloques no hay puertos");
}
