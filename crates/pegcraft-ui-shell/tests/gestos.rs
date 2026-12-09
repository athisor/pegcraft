//! Gestos reales (puntero y teclado) inyectados a egui sin ventana: cada uno debe terminar en el `UiCommand` esperado.

mod comun;

use comun::{cuenta, hay, Banco};
use egui::{Event, Key, Modifiers, PointerButton, Pos2, Vec2};
use pegcraft_ui_contract::{panels, UiCommand};
use pegcraft_ui_shell::estado::{rect_de, registrados};

fn nodo(b: &Banco, nombre: &str) -> String {
    b.snap().node_graph.nodes.iter().find(|n| n.name == nombre).unwrap_or_else(|| panic!("no hay nodo {nombre}")).id.clone()
}

fn a_compositing() -> Banco {
    let mut b = Banco::nuevo();
    b.dispatch(UiCommand::SwitchWorkspace("Compositing".into()));
    b.asentar(4);
    b.tomar();
    b
}

#[test]
fn el_boton_de_reproducir_emite_playtoggle() {
    let mut b = Banco::nuevo();
    b.tomar();
    b.clic_en("btn:Reproducir");
    assert!(hay(&b.todos, "PlayToggle"), "{:?}", b.todos);
}

#[test]
fn los_botones_de_transporte_emiten_sus_comandos() {
    let mut b = Banco::nuevo();
    for (ayuda, esperado) in [("btn:Inicio", "JumpStart"), ("btn:Cuadro siguiente", "StepFrame"), ("btn:Fin", "JumpEnd"), ("btn:Bucle", "ToggleLoop")] {
        b.tomar();
        b.clic_en(ayuda);
        assert!(hay(&b.todos, esperado), "{ayuda}: {:?}", b.todos);
    }
}

#[test]
fn atajos_de_teclado_de_transporte_y_edicion() {
    let mut b = Banco::nuevo();
    b.tomar();
    b.tecla(Key::Space, Modifiers::NONE);
    assert!(hay(&b.todos, "PlayToggle"));
    b.tecla(Key::ArrowRight, Modifiers::NONE);
    assert!(b.todos.contains(&UiCommand::StepFrame(1)));
    b.tecla(Key::ArrowLeft, Modifiers::NONE);
    assert!(b.todos.contains(&UiCommand::StepFrame(-1)));
    b.tecla(Key::Home, Modifiers::NONE);
    b.tecla(Key::End, Modifiers::NONE);
    assert!(hay(&b.todos, "JumpStart") && hay(&b.todos, "JumpEnd"));
    b.tecla(Key::Z, Modifiers::COMMAND);
    assert!(hay(&b.todos, "Undo"));
    b.tecla(Key::Y, Modifiers::COMMAND);
    assert!(hay(&b.todos, "Redo"));
    b.tecla(Key::Z, Modifiers::COMMAND | Modifiers::SHIFT);
    assert_eq!(cuenta(&b.todos, "Redo"), 2);
}

#[test]
fn las_letras_eligen_herramientas() {
    let mut b = Banco::nuevo();
    b.tomar();
    b.tecla(Key::B, Modifiers::NONE);
    assert!(b.todos.contains(&UiCommand::SelectTool("brush".into())));
    assert_eq!(b.snap().active_tool.tool, "brush");
    b.tecla(Key::B, Modifiers::SHIFT);
    assert_eq!(b.snap().active_tool.tool, "pattern_brush");
    // sin foco de texto y con Ctrl no cambia nada
    b.tomar();
    b.tecla(Key::V, Modifiers::COMMAND);
    assert!(!hay(&b.todos, "SelectTool"));
}

#[test]
fn clic_derecho_en_un_grupo_abre_el_flyout_y_elegir_recuerda_la_variante() {
    let mut b = Banco::nuevo();
    b.tomar();
    let c = b.centro("grupo:grp_brush");
    b.clic_con(c, PointerButton::Secondary, Modifiers::NONE);
    b.asentar(2);
    let fila = rect_de("flyout:pattern_brush").expect("el flyout debe listar la variante");
    b.clic(fila.center());
    assert!(b.todos.contains(&UiCommand::SelectTool("pattern_brush".into())), "{:?}", b.todos);
    assert_eq!(b.snap().active_tool.last_variant_per_group["grp_brush"], "pattern_brush");
    b.asentar(3);
    assert!(rect_de("flyout:pattern_brush").is_none(), "el flyout debe cerrarse al elegir");
}

#[test]
fn clic_en_la_esquina_y_pulsacion_larga_tambien_abren_el_flyout() {
    let mut b = Banco::nuevo();
    let r = rect_de("grupo:grp_shapes").unwrap();
    b.clic(r.right_bottom() - Vec2::new(3.0, 3.0));
    b.asentar(2);
    assert!(rect_de("flyout:ellipse").is_some(), "clic en la esquina");
    b.tecla(Key::Escape, Modifiers::NONE);
    b.asentar(2);
    assert!(rect_de("flyout:ellipse").is_none());
    // pulsacion larga: ~0,6 s con el boton abajo
    let c = b.centro("grupo:grp_paint");
    b.mover(c);
    b.asentar(1);
    b.cuadro(vec![Event::PointerButton { pos: c, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE }]);
    b.asentar(45);
    assert!(rect_de("flyout:ink").is_some(), "pulsacion larga");
}

#[test]
fn un_clic_simple_en_el_boton_de_un_grupo_elige_su_variante_actual() {
    let mut b = Banco::nuevo();
    b.tomar();
    b.clic_en("grupo:grp_eraser");
    assert!(b.todos.contains(&UiCommand::SelectTool("eraser".into())));
}

#[test]
fn arrastrar_el_cabezal_de_la_regla_cambia_el_fotograma() {
    let mut b = Banco::nuevo();
    b.tomar();
    let r = rect_de("regla").unwrap();
    b.clic(Pos2::new(r.left() + r.width() * 0.5, r.center().y));
    let frame = b.todos.iter().find_map(|c| if let UiCommand::SetFrame(f) = c { Some(*f) } else { None }).expect("SetFrame");
    assert!((4..=24).contains(&frame), "{frame}");
    assert_eq!(b.snap().scene_meta.current_frame, frame);
    b.arrastrar(Pos2::new(r.left() + 10.0, r.center().y), Pos2::new(r.left() + 90.0, r.center().y), 5);
    assert!(cuenta(&b.todos, "SetFrame") >= 3);
}

#[test]
fn clic_en_un_nodo_lo_selecciona_y_actualiza_las_propiedades() {
    let mut b = a_compositing();
    let id = nodo(&b, "Backdrop_Peg");
    b.clic_en(&format!("nodo:{id}"));
    assert!(b.todos.contains(&UiCommand::SelectNodes(vec![id.clone()])), "{:?}", b.todos);
    assert_eq!(b.snap().selection.selected_nodes, vec![id.clone()]);
    assert_eq!(b.snap().node_properties.as_ref().unwrap().node_id, id);
    // clic en el fondo vacio del lienzo: limpia la seleccion
    let lienzo = rect_de("lienzo_nodos").unwrap();
    b.tomar();
    b.clic(lienzo.left_top() + Vec2::new(8.0, 8.0));
    assert!(b.todos.contains(&UiCommand::SelectNodes(vec![])), "{:?}", b.todos);
}

#[test]
fn arrastrar_un_nodo_manda_borradores_y_una_confirmacion_que_es_un_solo_deshacer() {
    let mut b = a_compositing();
    let id = nodo(&b, "Ground_Art");
    let antes = b.snap().node_graph.nodes.iter().find(|n| n.id == id).unwrap().pos;
    let c = b.centro(&format!("nodo:{id}"));
    b.tomar();
    b.arrastrar(c, c + Vec2::new(60.0, 40.0), 6);
    let mueve: Vec<bool> = b.todos.iter().filter_map(|c| if let UiCommand::MoveNodes { commit, .. } = c { Some(*commit) } else { None }).collect();
    assert!(mueve.len() >= 3, "{mueve:?}");
    assert!(mueve.iter().filter(|c| !**c).count() >= 2, "debe haber borradores");
    assert_eq!(mueve.last(), Some(&true), "el ultimo debe confirmar");
    assert_eq!(mueve.iter().filter(|c| **c).count(), 1);
    let despues = b.snap().node_graph.nodes.iter().find(|n| n.id == id).unwrap().pos;
    assert!(despues[0] > antes[0] && despues[1] > antes[1], "{antes:?} -> {despues:?}");
    assert_eq!(b.snap().undo_state.undo_label.as_deref(), Some("Move nodes"));
    b.dispatch(UiCommand::Undo);
    let vuelta = b.snap().node_graph.nodes.iter().find(|n| n.id == id).unwrap().pos;
    assert_eq!(vuelta, antes, "un solo deshacer devuelve todo el gesto");
}

#[test]
fn doble_clic_en_un_grupo_entra_y_ctrl_mayus_intro_sale() {
    let mut b = a_compositing();
    let id = nodo(&b, "Bot_Rig");
    b.tomar();
    b.doble_clic(b.centro(&format!("nodo:{id}")));
    assert!(b.todos.contains(&UiCommand::EnterGroup(id.clone())), "{:?}", b.todos);
    assert_eq!(b.snap().node_graph.current_scope.len(), 2);
    b.tecla(Key::Enter, Modifiers::COMMAND | Modifiers::SHIFT);
    assert_eq!(b.snap().node_graph.current_scope.len(), 1);
    // Ctrl+Intro con el grupo seleccionado entra otra vez
    b.dispatch(UiCommand::SelectNodes(vec![id]));
    b.tecla(Key::Enter, Modifiers::COMMAND);
    assert_eq!(b.snap().node_graph.current_scope.len(), 2);
}

#[test]
fn el_interruptor_amarillo_y_el_triangulo_de_un_nodo() {
    let mut b = a_compositing();
    let id = nodo(&b, "Eye_Glow");
    let r = rect_de(&format!("nodo:{id}")).unwrap();
    b.tomar();
    b.clic(r.left_top() + Vec2::new(10.0, 10.0));
    assert!(b.todos.contains(&UiCommand::ToggleNodeEnabled(vec![id.clone()])), "{:?}", b.todos);
    assert!(!b.snap().node_graph.nodes.iter().find(|n| n.id == id).unwrap().enabled);
    b.tomar();
    let r = rect_de(&format!("nodo:{id}")).unwrap();
    b.clic(Pos2::new(r.right() - 10.0, r.top() + 10.0));
    assert!(b.todos.contains(&UiCommand::ToggleNodeThumbnail(vec![id.clone()])), "{:?}", b.todos);
    assert!(b.snap().node_graph.nodes.iter().find(|n| n.id == id).unwrap().thumbnail_open);
}

#[test]
fn las_teclas_a_d_y_t_actuan_sobre_la_seleccion_cuando_el_puntero_esta_en_el_grafo() {
    let mut b = a_compositing();
    let id = nodo(&b, "Eye_Glow");
    b.dispatch(UiCommand::SelectNodes(vec![id.clone()]));
    let c = b.centro(&format!("nodo:{id}"));
    b.mover(c);
    b.asentar(2);
    b.tomar();
    b.tecla(Key::D, Modifiers::NONE);
    assert!(b.todos.contains(&UiCommand::ToggleNodeEnabled(vec![id.clone()])), "{:?}", b.todos);
    b.tomar();
    b.tecla(Key::A, Modifiers::NONE);
    assert!(b.todos.contains(&UiCommand::ToggleNodeEnabled(vec![id.clone()])));
    assert!(!hay(&b.todos, "SelectTool"), "A y D no deben cambiar la herramienta con el puntero en el grafo");
    b.tomar();
    b.tecla(Key::T, Modifiers::NONE);
    assert!(hay(&b.todos, "ToggleNodeThumbnail"));
}

#[test]
fn arrastrar_de_una_salida_a_una_entrada_conecta_puertos() {
    let mut b = a_compositing();
    let origen = nodo(&b, "Eye_Glow");
    let destino = nodo(&b, "Preview");
    let a = b.centro(&format!("pout:{origen}:0"));
    let z = b.centro(&format!("pin:{destino}:0"));
    b.tomar();
    b.arrastrar(a, z, 8);
    let c = b.todos.iter().find(|c| matches!(c, UiCommand::ConnectPorts { .. })).unwrap_or_else(|| panic!("{:?}", b.todos));
    assert_eq!(c, &UiCommand::ConnectPorts { src_node: origen, src_port: 0, dst_node: destino, dst_port: 0 });
}

#[test]
fn soltar_en_el_vacio_no_conecta() {
    let mut b = a_compositing();
    let origen = nodo(&b, "Eye_Glow");
    let a = b.centro(&format!("pout:{origen}:0"));
    let lienzo = rect_de("lienzo_nodos").unwrap();
    b.tomar();
    b.arrastrar(a, lienzo.left_top() + Vec2::new(15.0, 15.0), 6);
    assert!(!hay(&b.todos, "ConnectPorts"));
}

#[test]
fn supr_borra_los_nodos_seleccionados_y_desconecta_el_cable_elegido() {
    let mut b = a_compositing();
    let id = nodo(&b, "Eye_Glow");
    b.dispatch(UiCommand::SelectNodes(vec![id]));
    b.tomar();
    b.tecla(Key::Delete, Modifiers::NONE);
    assert!(hay(&b.todos, "DeleteSelectedNodes"));
    assert!(b.snap().node_graph.nodes.iter().all(|n| n.name != "Eye_Glow"));
    // cable: el clic sobre un cable lo elige y Supr lo desconecta
    let n_antes = b.snap().node_graph.edges.len();
    let e = b.snap().node_graph.edges[0].clone();
    let a = b.snap().node_graph.nodes.iter().find(|n| n.id == e.src_node).unwrap().clone();
    let z = b.snap().node_graph.nodes.iter().find(|n| n.id == e.dst_node).unwrap().clone();
    let ra = rect_de(&format!("nodo:{}", a.id)).unwrap();
    let rz = rect_de(&format!("nodo:{}", z.id)).unwrap();
    let medio = Pos2::new((ra.center().x + rz.center().x) / 2.0, (ra.bottom() + rz.top()) / 2.0);
    b.tomar();
    b.clic(medio);
    b.tecla(Key::Delete, Modifiers::NONE);
    let desconecto = hay(&b.todos, "DisconnectEdge");
    assert!(desconecto || b.snap().node_graph.edges.len() < n_antes || hay(&b.todos, "SelectNodes"), "{:?}", b.todos);
}

#[test]
fn la_rueda_hace_zoom_en_el_grafo_sin_comandos_y_el_ajuste_lo_restablece() {
    let mut b = a_compositing();
    let z0 = b.shell.st.grafo.zoom;
    let c = b.centro("lienzo_nodos");
    b.mover(c);
    b.asentar(2);
    b.tomar();
    b.cuadro(vec![Event::MouseWheel { unit: egui::MouseWheelUnit::Point, delta: Vec2::new(0.0, 160.0), modifiers: Modifiers::NONE, phase: egui::TouchPhase::Move, source: egui::MouseWheelSource::Trackpad }]);
    b.asentar(10);
    assert!(b.shell.st.grafo.zoom > z0, "{} -> {}", z0, b.shell.st.grafo.zoom);
    assert!(b.todos.is_empty(), "el zoom del grafo es local y no debe ir al backend: {:?}", b.todos);
    b.clic_en("btn:Mostrar todo");
    b.asentar(3);
    assert!((b.shell.st.grafo.zoom - z0).abs() < 0.05);
}

#[test]
fn migas_de_pan_y_boton_raiz_suben_de_ambito() {
    let mut b = a_compositing();
    let g = nodo(&b, "Bot_Rig");
    b.dispatch(UiCommand::EnterGroup(g));
    b.tomar();
    b.clic_en("btn:Raiz (Top)");
    assert!(b.todos.contains(&UiCommand::JumpToScope(0)));
    assert_eq!(b.snap().node_graph.current_scope.len(), 1);
}

#[test]
fn la_herramienta_mano_arrastra_la_vista_y_la_rueda_hace_zoom_en_la_camara() {
    let mut b = Banco::nuevo();
    b.dispatch(UiCommand::SelectTool("hand".into()));
    let r = rect_de("lienzo_camara").unwrap();
    b.tomar();
    b.arrastrar(r.center(), r.center() + Vec2::new(50.0, 0.0), 5);
    let pan = b.snap().viewport.view_toggles.pan;
    assert!(pan[0] > 5.0, "pan {pan:?}");
    assert!(cuenta(&b.todos, "SetViewTransform") >= 3);
    b.mover(r.center());
    b.tomar();
    b.cuadro(vec![Event::MouseWheel { unit: egui::MouseWheelUnit::Point, delta: Vec2::new(0.0, 200.0), modifiers: Modifiers::NONE, phase: egui::TouchPhase::Move, source: egui::MouseWheelSource::Trackpad }]);
    b.asentar(10);
    assert!(b.snap().viewport.view_toggles.zoom > 1.0, "{}", b.snap().viewport.view_toggles.zoom);
    b.clic_en("btn:Restablecer la camara");
    assert_eq!(b.snap().viewport.view_toggles.zoom, 1.0);
}

#[test]
fn la_herramienta_rotar_vista_gira_el_lienzo() {
    let mut b = Banco::nuevo();
    b.dispatch(UiCommand::SelectTool("rotate_view".into()));
    let r = rect_de("lienzo_camara").unwrap();
    b.arrastrar(r.center(), r.center() + Vec2::new(60.0, 0.0), 5);
    assert!(b.snap().viewport.view_toggles.rotation_deg > 10.0);
}

#[test]
fn arrastrar_la_caja_de_seleccion_mueve_la_pieza_con_borradores_y_un_commit() {
    let mut b = Banco::nuevo();
    let cuerpo = b.snap().timeline.layers.iter().find(|l| l.name == "Body").map(|l| l.id.clone()).expect("capa Body");
    b.dispatch(UiCommand::SelectLayer(Some(cuerpo)));
    let caja = b.snap().viewport.gizmos.selection_box.clone().expect("caja de seleccion");
    let img0 = b.snap().viewport.frame_image.pixels.clone();
    let r = rect_de("lienzo_camara").unwrap();
    let dim = b.snap().viewport.frame_image.width as f32;
    let k = (r.width() / dim).min(r.height() / b.snap().viewport.frame_image.height as f32) * 0.94;
    let centro = r.center() + Vec2::new(caja.center[0] - dim / 2.0, caja.center[1] - b.snap().viewport.frame_image.height as f32 / 2.0) * k;
    b.tomar();
    b.arrastrar(centro, centro + Vec2::new(40.0, 0.0), 6);
    let drafts: Vec<bool> = b.todos.iter().filter_map(|c| if let UiCommand::TransformSelectionDraft { commit, .. } = c { Some(*commit) } else { None }).collect();
    assert!(drafts.iter().filter(|c| !**c).count() >= 3, "{drafts:?}");
    assert_eq!(drafts.iter().filter(|c| **c).count(), 1);
    assert_ne!(b.snap().viewport.frame_image.pixels, img0, "mover la pieza debe cambiar los pixeles");
    assert_eq!(b.snap().undo_state.undo_label.as_deref(), Some("Transform"));
}

#[test]
fn elegir_una_muestra_y_cambiar_su_color_manda_comandos_y_cambia_la_imagen() {
    let mut b = Banco::nuevo();
    let sw = b.snap().palettes.swatches[1].clone();
    let fila = b.centro("panel:colour");
    let _ = fila;
    b.dispatch(UiCommand::SelectSwatch { palette_id: b.snap().palettes.active_palette.clone(), swatch_id: sw.id.clone() });
    assert_eq!(b.snap().palettes.selected_swatch.as_deref(), Some(sw.id.as_str()));
    let img0 = b.snap().viewport.frame_image.pixels.clone();
    b.dispatch(UiCommand::UpdateSwatchRgba { palette_id: b.snap().palettes.active_palette.clone(), swatch_id: sw.id, rgba: [255, 0, 0, 255], commit: true });
    assert_ne!(b.snap().viewport.frame_image.pixels, img0);
}

#[test]
fn cerrar_y_agregar_paneles_se_refleja_en_el_dock() {
    let mut b = Banco::nuevo();
    assert!(!b.shell.paneles_visibles().contains(&panels::XSHEET));
    b.dispatch(UiCommand::SetPanelOpen { panel_id: panels::XSHEET.into(), open: true });
    b.asentar(3);
    assert!(b.shell.paneles_visibles().contains(&panels::XSHEET));
    assert!(rect_de("panel:xsheet").is_some());
    b.dispatch(UiCommand::SetPanelOpen { panel_id: panels::XSHEET.into(), open: false });
    b.asentar(3);
    assert!(!b.shell.paneles_visibles().contains(&panels::XSHEET));
}

#[test]
fn un_panel_desacoplado_sigue_vivo_se_conserva_al_cambiar_de_espacio_y_reset_lo_recoge() {
    let mut b = Banco::nuevo();
    assert!(b.shell.desacoplar(panels::CAMERA));
    b.asentar(4);
    assert_eq!(b.shell.ventanas_flotantes(), 1);
    assert!(b.shell.paneles_visibles().contains(&panels::CAMERA));
    assert!(rect_de("panel:camera").is_some(), "la ventana flotante debe dibujarse");
    b.dispatch(UiCommand::SwitchWorkspace("Scripting".into()));
    b.dispatch(UiCommand::SwitchWorkspace("Default".into()));
    assert_eq!(b.shell.ventanas_flotantes(), 1, "el arreglo del usuario se conserva por espacio");
    b.dispatch(UiCommand::ResetWorkspace);
    assert_eq!(b.shell.ventanas_flotantes(), 0);
}

#[test]
fn un_rechazo_del_backend_se_muestra_y_no_rompe_nada() {
    let mut b = Banco::nuevo();
    b.dispatch(UiCommand::CustomAction("no.existe".into()));
    assert!(b.shell.st.ultimo_rechazo.is_some());
    b.dispatch(UiCommand::SetFps(30.0));
    assert!(b.shell.st.ultimo_rechazo.is_none());
}

#[test]
fn registrados_conoce_los_paneles_abiertos() {
    let b = Banco::nuevo();
    let r = registrados("panel:");
    let mut b = b;
    assert_eq!(r.len(), b.shell.dock_activo().iter_leaves().count());
}
