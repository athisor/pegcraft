//! El backend de scene_ir: la imagen del visor ES la del rasterizador compartido, y cada edicion la vuelve a calcular.

use pegcraft_scene_ir::render_json;
use pegcraft_ui_contract::*;
use pegcraft_ui_ir::SceneIrBackend;
use std::path::PathBuf;

fn ruta_ejemplo() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("ejemplos").join("escena_basica.json")
}

fn abrir() -> SceneIrBackend {
    SceneIrBackend::abrir(&ruta_ejemplo()).expect("el ejemplo abre")
}

fn id(b: &SceneIrBackend, nombre: &str) -> String {
    b.nodos().into_iter().find(|(_, n)| n == nombre).unwrap_or_else(|| panic!("sin nodo {nombre}")).0
}

fn px(b: &SceneIrBackend, x: u32, y: u32) -> [u8; 4] {
    let f = &b.snapshot().viewport.frame_image;
    let o = ((y * f.width + x) * 4) as usize;
    [f.pixels[o], f.pixels[o + 1], f.pixels[o + 2], f.pixels[o + 3]]
}

#[test]
fn la_imagen_del_visor_es_la_del_rasterizador_compartido_pixel_a_pixel() {
    let b = abrir();
    let texto = std::fs::read_to_string(ruta_ejemplo()).unwrap();
    let ref_img = render_json(&texto).unwrap();
    let f = &b.snapshot().viewport.frame_image;
    assert_eq!((f.width, f.height), (640, 360));
    assert_eq!((ref_img.width, ref_img.height), (640, 360));
    let mut distintos = 0;
    for y in 0..ref_img.height {
        for x in 0..ref_img.width {
            if px(&b, x, y) != ref_img.pixel(x, y) {
                distintos += 1;
            }
        }
    }
    assert_eq!(distintos, 0, "pixeles distintos del rasterizador compartido");
    assert_eq!(b.snapshot().scene_meta.resolution, (640, 360));
}

#[test]
fn el_arbol_de_la_escena_es_el_grafo_con_composite_display_y_recorte_punteado() {
    let b = abrir();
    let g = &b.snapshot().node_graph;
    for n in ["cielo", "sol", "colinas", "figura", "reflejo"] {
        assert!(g.nodes.iter().any(|x| x.name == n), "falta {n}");
    }
    assert_eq!(g.nodes.iter().filter(|n| n.kind == NodeKind::Composite).count(), 1);
    assert_eq!(g.nodes.iter().filter(|n| n.kind == NodeKind::Display).count(), 1);
    let corte = g.nodes.iter().find(|n| n.kind == NodeKind::Cutter).expect("el matte del reflejo es un nodo cutter");
    assert_eq!(corte.name, "recorte");
    assert!(g.edges.iter().any(|e| e.src_node == corte.id && e.style == EdgeStyle::Dashed));
    let grupo = g.nodes.iter().find(|n| n.name == "colinas").unwrap();
    assert_eq!(grupo.group_child_count, Some(2));
    // cada cable apunta a nodos que existen
    for e in &g.edges {
        assert!(g.nodes.iter().any(|n| n.id == e.src_node) && g.nodes.iter().any(|n| n.id == e.dst_node), "cable huerfano {e:?}");
    }
}

#[test]
fn desactivar_un_nodo_vuelve_a_rasterizar_y_deshacer_restaura_los_pixeles_exactos() {
    let mut b = abrir();
    let antes = b.snapshot().viewport.frame_image.pixels.clone();
    let cielo = id(&b, "cielo");
    assert!(b.dispatch(UiCommand::ToggleNodeEnabled(vec![cielo.clone()])).is_applied());
    assert_ne!(b.snapshot().viewport.frame_image.pixels, antes);
    assert!(!b.snapshot().node_graph.nodes.iter().find(|n| n.id == cielo).unwrap().enabled);
    assert!(!b.snapshot().timeline.layers.iter().find(|l| l.id == cielo).unwrap().visible);
    // sin el cielo, el fondo del lienzo (#20242c) asoma en la esquina
    assert_eq!(px(&b, 2, 2), [0x20, 0x24, 0x2c, 255]);
    assert!(b.dispatch(UiCommand::Undo).is_applied());
    assert_eq!(b.snapshot().viewport.frame_image.pixels, antes);
    assert!(b.dispatch(UiCommand::Redo).is_applied());
    assert_eq!(px(&b, 2, 2), [0x20, 0x24, 0x2c, 255]);
}

#[test]
fn la_visibilidad_de_capa_y_el_interruptor_del_nodo_son_lo_mismo() {
    let mut b = abrir();
    let sol = id(&b, "sol");
    let antes = px(&b, 500, 90);
    assert!(b.dispatch(UiCommand::SetLayerVisibility { layer_id: sol.clone(), visible: false }).is_applied());
    assert_ne!(px(&b, 500, 90), antes);
    assert!(!b.snapshot().node_graph.nodes.iter().find(|n| n.id == sol).unwrap().enabled);
    assert!(b.dispatch(UiCommand::SetLayerVisibility { layer_id: sol, visible: true }).is_applied());
    assert_eq!(px(&b, 500, 90), antes);
}

#[test]
fn la_opacidad_se_edita_en_vivo_con_borradores_y_un_solo_paso_de_deshacer() {
    let mut b = abrir();
    let sol = id(&b, "sol");
    b.dispatch(UiCommand::SelectNodes(vec![sol.clone()]));
    let props = b.snapshot().node_properties.clone().expect("propiedades del nodo");
    assert_eq!(props.node_id, sol);
    let op = props.sections[0].controls.iter().find(|c| c.key == "opacity").unwrap();
    assert_eq!(op.value, PropertyValue::Float(1.0));
    let antes = px(&b, 500, 90);
    for v in [0.9, 0.6, 0.3] {
        assert!(b.dispatch(UiCommand::SetNodeProperty { node_id: sol.clone(), key: "opacity".into(), value: PropertyValue::Float(v), commit: false }).is_applied());
    }
    assert!(!b.snapshot().undo_state.can_undo, "un borrador aun no es un paso de deshacer");
    b.dispatch(UiCommand::SetNodeProperty { node_id: sol.clone(), key: "opacity".into(), value: PropertyValue::Float(0.3), commit: true });
    assert_eq!(b.snapshot().undo_state.undo_label.as_deref(), Some("Opacidad"));
    let con = px(&b, 500, 90);
    assert_ne!(con, antes);
    b.dispatch(UiCommand::Undo);
    assert_eq!(px(&b, 500, 90), antes, "un solo deshacer revierte todo el gesto");
    assert!(!b.snapshot().undo_state.can_undo);
}

#[test]
fn entrar_en_un_grupo_cambia_el_ambito_y_salir_lo_devuelve() {
    let mut b = abrir();
    let g = id(&b, "colinas");
    assert!(b.dispatch(UiCommand::EnterGroup(g)).is_applied());
    let s = &b.snapshot().node_graph;
    assert_eq!(s.current_scope.len(), 2);
    assert_eq!(s.current_scope[1], "colinas");
    assert!(s.nodes.iter().any(|n| n.name == "colina_lejana") && s.nodes.iter().any(|n| n.name == "colina_cercana"));
    assert!(!s.nodes.iter().any(|n| n.name == "cielo"));
    assert!(b.dispatch(UiCommand::ExitGroup).is_applied());
    assert_eq!(b.snapshot().node_graph.current_scope.len(), 1);
    // no se puede entrar en lo que no es un grupo
    let sol = id(&b, "sol");
    assert!(b.dispatch(UiCommand::EnterGroup(sol)).is_rejected());
}

#[test]
fn lo_que_el_formato_no_puede_expresar_se_rechaza_con_motivo() {
    let mut b = abrir();
    for c in [
        UiCommand::CreateNode { template_id: "x".into(), pos: [0.0, 0.0] },
        UiCommand::DeleteSelectedNodes,
        UiCommand::InsertKeyframe { channel_id: "a.b".into(), frame: 1 },
        UiCommand::SetFrame(5),
        UiCommand::TransformSelectionDraft { dx: 1.0, dy: 0.0, d_rot: 0.0, d_sx: 0.0, d_sy: 0.0, anchor: None, commit: true },
        UiCommand::UpdateSwatchRgba { palette_id: "p".into(), swatch_id: "c0".into(), rgba: [1, 2, 3, 4], commit: true },
        UiCommand::CustomAction("no.existe".into()),
    ] {
        match b.dispatch(c.clone()) {
            CommandResult::Rejected(m) => assert!(!m.is_empty(), "{c:?}"),
            otro => panic!("{c:?} debia rechazarse y dio {otro:?}"),
        }
    }
    let sol = id(&b, "sol");
    assert!(b.dispatch(UiCommand::SetNodeProperty { node_id: sol.clone(), key: "opacity".into(), value: PropertyValue::Float(7.0), commit: true }).is_rejected());
    assert!(b.dispatch(UiCommand::SetNodeProperty { node_id: sol, key: "color".into(), value: PropertyValue::Float(1.0), commit: true }).is_rejected());
    assert!(!b.snapshot().undo_state.can_undo, "un rechazo no deja rastro");
}

#[test]
fn la_vista_los_espacios_y_los_paneles_funcionan_como_en_cualquier_backend() {
    let mut b = abrir();
    assert!(b.dispatch(UiCommand::SetViewTransform { zoom: 2.0, pan: [5.0, 6.0], rotation_deg: 10.0 }).is_applied());
    assert_eq!(b.snapshot().viewport.view_toggles.zoom, 2.0);
    assert!(b.dispatch(UiCommand::SetViewTransform { zoom: 1000.0, pan: [0.0, 0.0], rotation_deg: 0.0 }).is_rejected());
    assert!(b.dispatch(UiCommand::ResetViewportView).is_applied());
    assert!(b.dispatch(UiCommand::SwitchWorkspace("Scripting".into())).is_applied());
    assert!(b.snapshot().workspaces.open_panels.iter().any(|p| p == panels::CONSOLE));
    assert!(b.dispatch(UiCommand::SetPanelOpen { panel_id: panels::XSHEET.into(), open: true }).is_applied());
    assert!(b.snapshot().workspaces.open_panels.iter().any(|p| p == panels::XSHEET));
    assert!(b.dispatch(UiCommand::SwitchWorkspace("Nope".into())).is_rejected());
}

#[test]
fn la_paleta_sale_de_los_rellenos_solidos_y_la_caja_de_seleccion_de_la_geometria() {
    let mut b = abrir();
    let p = &b.snapshot().palettes;
    assert!(p.swatches.len() >= 5);
    assert!(p.swatches.iter().any(|s| s.name == "#e0653a"));
    let sol = id(&b, "sol");
    b.dispatch(UiCommand::SelectNodes(vec![sol]));
    let g = &b.snapshot().viewport.gizmos;
    let caja = g.selection_box.as_ref().expect("el sol es una elipse");
    assert_eq!(caja.center, [500.0, 90.0]);
    assert_eq!(caja.half_size, [46.0, 46.0]);
}

#[test]
fn abrir_desde_otra_carpeta_de_trabajo_no_depende_del_directorio_actual() {
    let tmp = std::env::temp_dir().join(format!("pegcraft_ui_ir_{}", std::process::id()));
    std::fs::create_dir_all(&tmp).unwrap();
    let prev = std::env::current_dir().unwrap();
    std::env::set_current_dir(&tmp).unwrap();
    let r = SceneIrBackend::abrir(&ruta_ejemplo());
    std::env::set_current_dir(prev).unwrap();
    let _ = std::fs::remove_dir_all(&tmp);
    assert!(r.is_ok(), "{:?}", r.err());
}

#[test]
fn un_documento_invalido_falla_con_un_mensaje_y_sin_panico() {
    assert!(SceneIrBackend::desde_texto("{", None, "x").err().unwrap().contains("JSON"));
    let e = SceneIrBackend::desde_texto("{\"scene_ir\": 9, \"canvas\": {\"width\": 4, \"height\": 4}, \"layers\": []}", None, "x").err().unwrap();
    assert!(e.contains("version"), "{e}");
    assert!(SceneIrBackend::abrir(&PathBuf::from("no_existe.json")).is_err());
}

#[test]
fn una_escena_vacia_tambien_se_abre() {
    let b = SceneIrBackend::desde_texto("{\"scene_ir\": 1, \"canvas\": {\"width\": 8, \"height\": 8}, \"layers\": []}", None, "vacia").unwrap();
    assert_eq!(b.snapshot().node_graph.nodes.len(), 2, "solo composite y display");
    assert!(b.snapshot().timeline.layers.is_empty());
}

#[test]
fn los_pixeles_translucidos_salen_sin_premultiplicar_como_pide_el_contrato() {
    let json = r##"{"scene_ir":1,"canvas":{"width":8,"height":8},"layers":[{"type":"shape","geometry":{"rect":{"x":0,"y":0,"width":8,"height":8}},"fill":{"paint":{"type":"solid","color":"#ff800080"}}}]}"##;
    let b = SceneIrBackend::desde_texto(json, None, "t").unwrap();
    let r = render_json(json).unwrap();
    assert_eq!(px(&b, 3, 3), r.pixel(3, 3));
    assert_eq!(px(&b, 3, 3), [255, 128, 0, 128], "sin premultiplicar");
}
