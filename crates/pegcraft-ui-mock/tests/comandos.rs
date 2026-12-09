//! Pruebas del `MockBackend` a traves del contrato: cada comando, la pila Undo/Redo y el viewport.

use pegcraft_ui_contract::*;
use pegcraft_ui_mock::MockBackend;
use std::collections::BTreeSet;

fn d(b: &mut MockBackend, c: UiCommand) -> CommandResult {
    b.dispatch(c)
}

fn ok(b: &mut MockBackend, c: UiCommand) {
    let name = c.variant_name();
    let r = b.dispatch(c);
    assert_eq!(r, CommandResult::Applied, "{name} deberia aplicarse");
}

fn pixels(b: &MockBackend) -> Vec<u8> {
    b.snapshot().viewport.frame_image.pixels.to_vec()
}

fn px(b: &MockBackend, x: u32, y: u32) -> [u8; 4] {
    let img = &b.snapshot().viewport.frame_image;
    let i = ((y * img.width + x) * 4) as usize;
    [
        img.pixels[i],
        img.pixels[i + 1],
        img.pixels[i + 2],
        img.pixels[i + 3],
    ]
}

fn enter_rig(b: &mut MockBackend) {
    ok(b, UiCommand::EnterGroup("n_rig".into()));
}

fn node_names(b: &MockBackend) -> Vec<String> {
    b.snapshot()
        .node_graph
        .nodes
        .iter()
        .map(|n| n.name.clone())
        .collect()
}

fn channel_keys(b: &MockBackend, channel: &str) -> Vec<(u32, KeyInterp)> {
    for l in &b.snapshot().timeline.layers {
        for c in &l.channels {
            if c.id == channel {
                return c.keys.iter().map(|k| (k.frame, k.interp)).collect();
            }
        }
    }
    Vec::new()
}

fn prop(b: &MockBackend, key: &str) -> Option<PropertyValue> {
    let np = b.snapshot().node_properties.as_ref()?;
    np.sections
        .iter()
        .flat_map(|s| s.controls.iter())
        .find(|c| c.key == key)
        .map(|c| c.value.clone())
}

const BODY_PX: (u32, u32) = (160, 110);
const BODY_BLUE: [u8; 4] = [60, 110, 200, 255];

// ------------------------------------------------------------------ escena inicial

#[test]
fn escena_inicial_cumple_el_plan() {
    let mut b = MockBackend::new();
    let s = b.snapshot().clone();
    assert_eq!(s.scene_meta.name, "Geometric_Bot");
    assert_eq!(
        (
            s.scene_meta.start_frame,
            s.scene_meta.stop_frame,
            s.scene_meta.current_frame
        ),
        (1, 24, 1)
    );
    assert_eq!(
        s.viewport.frame_image.pixels.len(),
        (s.viewport.frame_image.width * s.viewport.frame_image.height * 4) as usize
    );
    assert_eq!(s.viewport.view_toggles.color_space_label, "sRGB");

    // Grafo: raiz + grupo = ~30 nodos, 20 tipos, 2 backdrops de colores distintos.
    let mut kinds: BTreeSet<String> = s
        .node_graph
        .nodes
        .iter()
        .map(|n| format!("{:?}", n.kind))
        .collect();
    let mut total = s.node_graph.nodes.len();
    let mut backdrops = s.node_graph.backdrops.clone();
    assert_eq!(s.node_graph.current_scope, vec!["Top"]);
    let rig = s
        .node_graph
        .nodes
        .iter()
        .find(|n| n.kind == NodeKind::Group)
        .unwrap();
    assert_eq!(rig.name, "Bot_Rig");
    let inner = rig.group_child_count.unwrap();
    enter_rig(&mut b);
    let s2 = b.snapshot();
    assert_eq!(s2.node_graph.current_scope, vec!["Top", "Bot_Rig"]);
    assert_eq!(s2.node_graph.nodes.len(), inner);
    total += s2.node_graph.nodes.len();
    kinds.extend(s2.node_graph.nodes.iter().map(|n| format!("{:?}", n.kind)));
    backdrops.extend(s2.node_graph.backdrops.clone());
    assert!((28..=40).contains(&total), "total de nodos {total}");
    assert_eq!(kinds.len(), 20, "tipos presentes: {kinds:?}");
    assert_eq!(backdrops.len(), 2);
    assert_ne!(backdrops[0].color_rgba, backdrops[1].color_rgba);
    assert_eq!(s2.node_graph.node_library.templates.len(), 20);

    // Linea de tiempo: claves Hold, Linear y Bezier; xsheet; 3 sustituciones.
    let b = MockBackend::new();
    let s = b.snapshot();
    let interps: BTreeSet<String> = s
        .timeline
        .layers
        .iter()
        .flat_map(|l| l.channels.iter())
        .flat_map(|c| c.keys.iter())
        .map(|k| format!("{:?}", k.interp))
        .collect();
    assert_eq!(
        interps,
        ["Bezier", "Hold", "Linear"]
            .iter()
            .map(|s| s.to_string())
            .collect()
    );
    let hand = s.xsheet.iter().find(|c| c.id == "hand_r").unwrap();
    assert_eq!(hand.cells.len(), 24);
    let drawings: BTreeSet<&str> = hand.cells.iter().map(|(_, n)| n.as_str()).collect();
    assert_eq!(drawings.len(), 3);

    // Paleta: 6 colores (4 solidos, 1 degradado, 1 textura).
    let kinds: Vec<SwatchKind> = s.palettes.swatches.iter().map(|w| w.kind).collect();
    assert_eq!(kinds.len(), 6);
    assert_eq!(kinds.iter().filter(|k| **k == SwatchKind::Solid).count(), 4);
    assert_eq!(
        kinds.iter().filter(|k| **k == SwatchKind::Gradient).count(),
        1
    );
    assert_eq!(
        kinds.iter().filter(|k| **k == SwatchKind::Texture).count(),
        1
    );

    // Controladores, herramientas y espacios de trabajo.
    assert_eq!(s.controllers.len(), 4);
    assert_eq!(s.active_tool.last_variant_per_group.len(), 16);
    assert_eq!(s.workspaces.available.len(), 5);
    assert!(!s.undo_state.can_undo && !s.undo_state.can_redo);
}

#[test]
fn el_mock_es_determinista() {
    let (mut a, mut b) = (MockBackend::new(), MockBackend::new());
    assert_eq!(a.snapshot(), b.snapshot());
    for c in [
        UiCommand::SetFrame(7),
        UiCommand::SelectLayer(Some("head".into())),
        UiCommand::SelectTool("lasso".into()),
    ] {
        d(&mut a, c.clone());
        d(&mut b, c);
    }
    assert_eq!(a.snapshot(), b.snapshot());
}

#[test]
fn la_instantanea_del_mock_ida_y_vuelta_json() {
    let mut b = MockBackend::new();
    let fresh = b.snapshot().clone();
    let back: StudioSnapshot =
        serde_json::from_str(&serde_json::to_string(&fresh).unwrap()).unwrap();
    assert_eq!(fresh, back);

    // Despues de un poco de uso (seleccion con propiedades, sustituciones, registro).
    enter_rig(&mut b);
    ok(&mut b, UiCommand::SelectNodes(vec!["n_handr_read".into()]));
    d(&mut b, UiCommand::SetFrame(99));
    let used = b.snapshot().clone();
    assert!(
        used.substitutions.is_some()
            && used.node_properties.is_some()
            && !used.messages.log.is_empty()
    );
    let back: StudioSnapshot =
        serde_json::from_str(&serde_json::to_string(&used).unwrap()).unwrap();
    assert_eq!(used, back);
}

#[test]
fn se_puede_usar_como_objeto_de_contrato() {
    fn frame_of(b: &mut dyn StudioBackend) -> u32 {
        b.dispatch(UiCommand::SetFrame(5));
        b.snapshot().scene_meta.current_frame
    }
    assert_eq!(frame_of(&mut MockBackend::new()), 5);
}

// ------------------------------------------------------------------ tiempo y transporte

#[test]
fn transporte_y_rango() {
    let mut b = MockBackend::new();
    ok(&mut b, UiCommand::SetFrame(10));
    assert_eq!(d(&mut b, UiCommand::SetFrame(10)), CommandResult::Unchanged);
    assert!(d(&mut b, UiCommand::SetFrame(25)).is_rejected());
    assert!(d(&mut b, UiCommand::SetFrame(0)).is_rejected());
    ok(&mut b, UiCommand::StepFrame(-3));
    assert_eq!(b.snapshot().scene_meta.current_frame, 7);
    ok(&mut b, UiCommand::JumpEnd);
    assert_eq!(b.snapshot().scene_meta.current_frame, 24);
    assert_eq!(d(&mut b, UiCommand::StepFrame(5)), CommandResult::Unchanged);
    ok(&mut b, UiCommand::JumpStart);
    assert_eq!(b.snapshot().scene_meta.current_frame, 1);
    ok(&mut b, UiCommand::SetFps(12.0));
    assert_eq!(b.snapshot().scene_meta.fps, 12.0);
    assert!(d(&mut b, UiCommand::SetFps(0.0)).is_rejected());
    ok(&mut b, UiCommand::SetRange(5, 12));
    assert_eq!(
        b.snapshot().scene_meta.current_frame,
        5,
        "el fotograma se acota al rango"
    );
    assert!(d(&mut b, UiCommand::SetRange(12, 5)).is_rejected());
    assert!(d(&mut b, UiCommand::SetRange(1, 99)).is_rejected());
    assert!(
        d(&mut b, UiCommand::SetFrame(3)).is_rejected(),
        "fuera del rango nuevo"
    );
}

#[test]
fn reproduccion_con_y_sin_bucle() {
    let mut b = MockBackend::new();
    ok(&mut b, UiCommand::SetRange(1, 3));
    ok(&mut b, UiCommand::PlayToggle);
    assert_eq!(
        b.snapshot().scene_meta.playback_state,
        PlaybackState::Playing
    );
    assert!(b.advance_playback());
    assert!(b.advance_playback());
    assert_eq!(b.snapshot().scene_meta.current_frame, 3);
    assert!(b.advance_playback());
    assert_eq!(
        b.snapshot().scene_meta.playback_state,
        PlaybackState::Stopped
    );
    assert!(!b.advance_playback());

    ok(&mut b, UiCommand::ToggleLoop);
    ok(&mut b, UiCommand::PlayToggle);
    assert_eq!(
        b.snapshot().scene_meta.playback_state,
        PlaybackState::Looping
    );
    assert_eq!(
        b.snapshot().scene_meta.current_frame,
        1,
        "reproducir desde el final reinicia"
    );
    b.advance_playback();
    b.advance_playback();
    assert_eq!(b.snapshot().scene_meta.current_frame, 3);
    b.advance_playback();
    assert_eq!(
        b.snapshot().scene_meta.current_frame,
        1,
        "al pasar el final vuelve al inicio"
    );
    ok(&mut b, UiCommand::ToggleLoop);
    assert_eq!(
        b.snapshot().scene_meta.playback_state,
        PlaybackState::Playing
    );
    ok(&mut b, UiCommand::PlayToggle);
    assert_eq!(
        b.snapshot().scene_meta.playback_state,
        PlaybackState::Stopped
    );
}

#[test]
fn el_fotograma_cambia_el_buffer_del_viewport() {
    let mut b = MockBackend::new();
    let f1 = pixels(&b);
    ok(&mut b, UiCommand::SetFrame(12));
    assert_ne!(pixels(&b), f1, "la animacion mueve piezas");
    ok(&mut b, UiCommand::SetFrame(1));
    assert_eq!(pixels(&b), f1, "volver al fotograma 1 repite la imagen");
}

// ------------------------------------------------------------------ viewport: color, capa, sustitucion, nodo

#[test]
fn editar_un_color_cambia_el_buffer_y_se_deshace() {
    let mut b = MockBackend::new();
    let before = pixels(&b);
    assert_eq!(px(&b, BODY_PX.0, BODY_PX.1), BODY_BLUE);
    assert_eq!(
        b.snapshot().palettes.selected_swatch.as_deref(),
        Some("sw_body")
    );
    assert_eq!(
        d(
            &mut b,
            UiCommand::SelectSwatch {
                palette_id: "pal_main".into(),
                swatch_id: "sw_body".into()
            }
        ),
        CommandResult::Unchanged
    );
    ok(
        &mut b,
        UiCommand::SelectSwatch {
            palette_id: "pal_main".into(),
            swatch_id: "sw_head".into(),
        },
    );
    assert_eq!(
        b.snapshot().palettes.selected_swatch.as_deref(),
        Some("sw_head")
    );
    assert!(d(
        &mut b,
        UiCommand::SelectSwatch {
            palette_id: "pal_main".into(),
            swatch_id: "zzz".into()
        }
    )
    .is_rejected());
    ok(
        &mut b,
        UiCommand::UpdateSwatchRgba {
            palette_id: "pal_main".into(),
            swatch_id: "sw_body".into(),
            rgba: [255, 0, 0, 255],
            commit: true,
        },
    );
    assert_eq!(px(&b, BODY_PX.0, BODY_PX.1), [255, 0, 0, 255]);
    assert_eq!(
        b.snapshot()
            .palettes
            .swatches
            .iter()
            .find(|s| s.id == "sw_body")
            .unwrap()
            .rgba,
        [255, 0, 0, 255]
    );
    assert_eq!(
        b.snapshot().undo_state.undo_label.as_deref(),
        Some("Edit colour")
    );
    ok(&mut b, UiCommand::Undo);
    assert_eq!(pixels(&b), before);
    ok(&mut b, UiCommand::Redo);
    assert_eq!(px(&b, BODY_PX.0, BODY_PX.1), [255, 0, 0, 255]);
    assert_eq!(
        d(
            &mut b,
            UiCommand::UpdateSwatchRgba {
                palette_id: "pal_main".into(),
                swatch_id: "sw_body".into(),
                rgba: [255, 0, 0, 255],
                commit: true
            }
        ),
        CommandResult::Unchanged
    );
    assert!(d(
        &mut b,
        UiCommand::UpdateSwatchRgba {
            palette_id: "pal_main".into(),
            swatch_id: "nope".into(),
            rgba: [0, 0, 0, 255],
            commit: true
        }
    )
    .is_rejected());
    assert!(d(
        &mut b,
        UiCommand::UpdateSwatchRgba {
            palette_id: "otra".into(),
            swatch_id: "sw_body".into(),
            rgba: [0, 0, 0, 255],
            commit: true
        }
    )
    .is_rejected());
}

#[test]
fn degradado_y_textura_responden_a_la_paleta() {
    let mut b = MockBackend::new();
    let before = pixels(&b);
    for id in ["sw_sky", "sw_floor"] {
        ok(
            &mut b,
            UiCommand::UpdateSwatchRgba {
                palette_id: "pal_main".into(),
                swatch_id: id.into(),
                rgba: [10, 200, 10, 255],
                commit: true,
            },
        );
        let sw = b
            .snapshot()
            .palettes
            .swatches
            .iter()
            .find(|s| s.id == id)
            .unwrap()
            .clone();
        assert_eq!(
            sw.stops[0].rgba,
            [10, 200, 10, 255],
            "la primera parada sigue al color"
        );
        assert_ne!(pixels(&b), before);
    }
}

#[test]
fn apagar_una_capa_cambia_el_buffer() {
    let mut b = MockBackend::new();
    let before = pixels(&b);
    ok(
        &mut b,
        UiCommand::SetLayerVisibility {
            layer_id: "body".into(),
            visible: false,
        },
    );
    assert_ne!(px(&b, BODY_PX.0, BODY_PX.1), BODY_BLUE);
    assert!(
        !b.snapshot()
            .timeline
            .layers
            .iter()
            .find(|l| l.id == "body")
            .unwrap()
            .visible
    );
    assert_eq!(
        d(
            &mut b,
            UiCommand::SetLayerVisibility {
                layer_id: "body".into(),
                visible: false
            }
        ),
        CommandResult::Unchanged
    );
    assert!(d(
        &mut b,
        UiCommand::SetLayerVisibility {
            layer_id: "zzz".into(),
            visible: true
        }
    )
    .is_rejected());
    ok(&mut b, UiCommand::Undo);
    assert_eq!(pixels(&b), before);
}

#[test]
fn cambiar_una_sustitucion_cambia_el_buffer() {
    let mut b = MockBackend::new();
    let before = pixels(&b);
    ok(
        &mut b,
        UiCommand::SetDrawingSubstitution {
            element_id: "hand_r".into(),
            frame: 1,
            drawing_name: "Hand_Fist".into(),
        },
    );
    assert_ne!(pixels(&b), before);
    let col = b
        .snapshot()
        .xsheet
        .iter()
        .find(|c| c.id == "hand_r")
        .unwrap()
        .clone();
    assert_eq!(col.cells[0], (1, "Hand_Fist".into()));
    assert_eq!(col.cells[1], (2, "Hand_Open".into()));
    let exp = &b
        .snapshot()
        .timeline
        .layers
        .iter()
        .find(|l| l.id == "hand_r")
        .unwrap()
        .exposures;
    assert_eq!(
        exp[0],
        ExposureSpan {
            drawing: "Hand_Fist".into(),
            start_frame: 1,
            length: 1
        }
    );
    // Un fotograma lejano no cambia el actual.
    ok(&mut b, UiCommand::Undo);
    let before_far = pixels(&b);
    ok(
        &mut b,
        UiCommand::SetDrawingSubstitution {
            element_id: "hand_r".into(),
            frame: 20,
            drawing_name: "Hand_Open".into(),
        },
    );
    assert_eq!(pixels(&b), before_far);
    assert!(d(
        &mut b,
        UiCommand::SetDrawingSubstitution {
            element_id: "hand_r".into(),
            frame: 1,
            drawing_name: "Nope".into()
        }
    )
    .is_rejected());
    assert!(d(
        &mut b,
        UiCommand::SetDrawingSubstitution {
            element_id: "hand_r".into(),
            frame: 30,
            drawing_name: "Hand_Open".into()
        }
    )
    .is_rejected());
    assert!(d(
        &mut b,
        UiCommand::SetDrawingSubstitution {
            element_id: "nope".into(),
            frame: 1,
            drawing_name: "Hand_Open".into()
        }
    )
    .is_rejected());
}

#[test]
fn desactivar_un_nodo_cambia_el_buffer() {
    let mut b = MockBackend::new();
    let before = pixels(&b);
    enter_rig(&mut b);
    ok(
        &mut b,
        UiCommand::ToggleNodeEnabled(vec!["n_body_read".into()]),
    );
    assert_ne!(px(&b, BODY_PX.0, BODY_PX.1), BODY_BLUE);
    assert!(
        !b.snapshot()
            .node_graph
            .nodes
            .iter()
            .find(|n| n.id == "n_body_read")
            .unwrap()
            .enabled
    );
    ok(
        &mut b,
        UiCommand::ToggleNodeEnabled(vec!["n_body_read".into()]),
    );
    assert_eq!(pixels(&b), before);
    // Apagar el grupo entero oculta todo lo que contiene.
    ok(&mut b, UiCommand::ExitGroup);
    ok(&mut b, UiCommand::ToggleNodeEnabled(vec!["n_rig".into()]));
    assert_ne!(px(&b, BODY_PX.0, BODY_PX.1), BODY_BLUE);
    ok(&mut b, UiCommand::Undo);
    assert_eq!(pixels(&b), before);
    // El brillo de los ojos es un nodo del ambito raiz.
    ok(&mut b, UiCommand::ToggleNodeEnabled(vec!["n_glow".into()]));
    assert_ne!(pixels(&b), before);
}

#[test]
fn borrar_el_read_de_una_pieza_la_hace_desaparecer() {
    let mut b = MockBackend::new();
    let before = pixels(&b);
    enter_rig(&mut b);
    ok(&mut b, UiCommand::SelectNodes(vec!["n_body_read".into()]));
    ok(&mut b, UiCommand::DeleteSelectedNodes);
    assert_ne!(px(&b, BODY_PX.0, BODY_PX.1), BODY_BLUE);
    assert!(b.snapshot().selection.selected_nodes.is_empty());
    ok(&mut b, UiCommand::Undo);
    assert_eq!(pixels(&b), before);
}

#[test]
fn opacidad_de_un_read_mezcla_con_el_fondo() {
    let mut b = MockBackend::new();
    enter_rig(&mut b);
    ok(
        &mut b,
        UiCommand::SetNodeProperty {
            node_id: "n_body_read".into(),
            key: "opacity".into(),
            value: PropertyValue::Float(0.5),
            commit: true,
        },
    );
    let p = px(&b, BODY_PX.0, BODY_PX.1);
    assert_ne!(p, BODY_BLUE);
    assert!(
        p[0] > 60 && p[0] < 235,
        "mezcla entre el azul y el fondo: {p:?}"
    );
    assert!(d(
        &mut b,
        UiCommand::SetNodeProperty {
            node_id: "n_body_read".into(),
            key: "opacity".into(),
            value: PropertyValue::Float(2.0),
            commit: true
        }
    )
    .is_rejected());
}

// ------------------------------------------------------------------ transformar

#[test]
fn transformar_la_seleccion_es_un_unico_paso_de_deshacer() {
    let mut b = MockBackend::new();
    let before = pixels(&b);
    ok(&mut b, UiCommand::SelectLayer(Some("body".into())));
    for _ in 0..2 {
        ok(
            &mut b,
            UiCommand::TransformSelectionDraft {
                dx: 5.0,
                dy: 0.0,
                d_rot: 0.0,
                d_sx: 0.0,
                d_sy: 0.0,
                anchor: None,
                commit: false,
            },
        );
    }
    assert!(
        !b.snapshot().undo_state.can_undo,
        "un borrador no entra en la pila"
    );
    assert_ne!(pixels(&b), before);
    ok(
        &mut b,
        UiCommand::TransformSelectionDraft {
            dx: 5.0,
            dy: 0.0,
            d_rot: 0.0,
            d_sx: 0.0,
            d_sy: 0.0,
            anchor: None,
            commit: true,
        },
    );
    assert_eq!(
        b.snapshot().undo_state.undo_label.as_deref(),
        Some("Transform")
    );
    let gz = b.snapshot().viewport.gizmos.clone();
    assert!(
        (gz.pivot.unwrap()[0] - 175.0).abs() < 1e-3,
        "tres pasos de 5 px"
    );
    ok(&mut b, UiCommand::Undo);
    assert_eq!(pixels(&b), before, "un solo Undo revierte todo el gesto");
    assert_eq!(d(&mut b, UiCommand::Undo), CommandResult::Unchanged);
}

#[test]
fn transformar_rota_y_escala_y_respeta_los_bloqueos() {
    let mut b = MockBackend::new();
    ok(&mut b, UiCommand::SelectLayer(Some("head".into())));
    let before = pixels(&b);
    ok(
        &mut b,
        UiCommand::TransformSelectionDraft {
            dx: 0.0,
            dy: 0.0,
            d_rot: 0.0,
            d_sx: 0.5,
            d_sy: 0.5,
            anchor: None,
            commit: true,
        },
    );
    assert_ne!(pixels(&b), before, "escalar agranda la cabeza");
    let boxed = b.snapshot().viewport.gizmos.selection_box.clone().unwrap();
    assert!(
        (boxed.half_size[0] - 30.0).abs() < 1e-3,
        "20 px de semieje por escala 1.5, es {}",
        boxed.half_size[0]
    );
    ok(
        &mut b,
        UiCommand::SetLayerLocked {
            layer_id: "head".into(),
            locked: true,
        },
    );
    let r = d(
        &mut b,
        UiCommand::TransformSelectionDraft {
            dx: 5.0,
            dy: 0.0,
            d_rot: 0.0,
            d_sx: 0.0,
            d_sy: 0.0,
            anchor: None,
            commit: true,
        },
    );
    assert!(r.is_rejected(), "{r:?}");
    ok(&mut b, UiCommand::SelectLayer(None));
    assert!(d(
        &mut b,
        UiCommand::TransformSelectionDraft {
            dx: 5.0,
            dy: 0.0,
            d_rot: 0.0,
            d_sx: 0.0,
            d_sy: 0.0,
            anchor: None,
            commit: true
        }
    )
    .is_rejected());
}

#[test]
fn deshacer_a_mitad_de_un_gesto_lo_cancela() {
    let mut b = MockBackend::new();
    let before = pixels(&b);
    ok(&mut b, UiCommand::SelectLayer(Some("body".into())));
    ok(
        &mut b,
        UiCommand::TransformSelectionDraft {
            dx: 9.0,
            dy: 0.0,
            d_rot: 0.0,
            d_sx: 0.0,
            d_sy: 0.0,
            anchor: None,
            commit: false,
        },
    );
    ok(&mut b, UiCommand::Undo);
    assert_eq!(pixels(&b), before);
    assert!(!b.snapshot().undo_state.can_undo && !b.snapshot().undo_state.can_redo);
}

// ------------------------------------------------------------------ pila undo/redo

#[test]
fn pila_undo_redo_con_etiquetas() {
    let mut b = MockBackend::new();
    ok(
        &mut b,
        UiCommand::SetLayerVisibility {
            layer_id: "head".into(),
            visible: false,
        },
    );
    ok(
        &mut b,
        UiCommand::SetLayerLocked {
            layer_id: "body".into(),
            locked: true,
        },
    );
    let u = &b.snapshot().undo_state;
    assert!(u.can_undo && !u.can_redo);
    assert_eq!(u.undo_label.as_deref(), Some("Layer lock"));
    ok(&mut b, UiCommand::Undo);
    let u = &b.snapshot().undo_state;
    assert_eq!(
        (u.undo_label.as_deref(), u.redo_label.as_deref()),
        (Some("Layer visibility"), Some("Layer lock"))
    );
    assert!(
        !b.snapshot()
            .timeline
            .layers
            .iter()
            .find(|l| l.id == "body")
            .unwrap()
            .locked
    );
    // Una edicion nueva vacia la pila de rehacer.
    ok(
        &mut b,
        UiCommand::SetLayerVisibility {
            layer_id: "eyes".into(),
            visible: false,
        },
    );
    assert_eq!(d(&mut b, UiCommand::Redo), CommandResult::Unchanged);
    ok(&mut b, UiCommand::Undo);
    ok(&mut b, UiCommand::Undo);
    assert!(b.snapshot().timeline.layers.iter().all(|l| l.visible));
    assert_eq!(d(&mut b, UiCommand::Undo), CommandResult::Unchanged);
    ok(&mut b, UiCommand::Redo);
    ok(&mut b, UiCommand::Redo);
    assert!(
        !b.snapshot()
            .timeline
            .layers
            .iter()
            .find(|l| l.id == "head")
            .unwrap()
            .visible
    );
    assert!(
        !b.snapshot()
            .timeline
            .layers
            .iter()
            .find(|l| l.id == "eyes")
            .unwrap()
            .visible
    );
}

#[test]
fn la_seleccion_y_el_tiempo_no_entran_en_la_pila() {
    let mut b = MockBackend::new();
    ok(&mut b, UiCommand::SetFrame(5));
    ok(&mut b, UiCommand::SelectLayer(Some("body".into())));
    ok(&mut b, UiCommand::SelectTool("lasso".into()));
    ok(
        &mut b,
        UiCommand::SetViewportToggle {
            key: "grid".into(),
            value: true,
        },
    );
    assert!(!b.snapshot().undo_state.can_undo);
}

// ------------------------------------------------------------------ grafo

#[test]
fn seleccion_ambitos_y_navegacion() {
    let mut b = MockBackend::new();
    assert!(
        d(&mut b, UiCommand::SelectNodes(vec!["n_body_peg".into()])).is_rejected(),
        "esta dentro del grupo"
    );
    assert!(d(&mut b, UiCommand::SelectNodes(vec!["zzz".into()])).is_rejected());
    ok(
        &mut b,
        UiCommand::SelectNodes(vec!["n_blur".into(), "n_glow".into()]),
    );
    assert_eq!(
        b.snapshot().selection.selected_nodes,
        vec!["n_blur", "n_glow"]
    );
    assert_eq!(
        d(
            &mut b,
            UiCommand::SelectNodes(vec!["n_blur".into(), "n_glow".into()])
        ),
        CommandResult::Unchanged
    );
    assert!(
        d(&mut b, UiCommand::EnterGroup("n_blur".into())).is_rejected(),
        "no es un grupo"
    );
    assert_eq!(d(&mut b, UiCommand::ExitGroup), CommandResult::Unchanged);
    enter_rig(&mut b);
    assert!(
        b.snapshot().selection.selected_nodes.is_empty(),
        "al cambiar de ambito se limpia la seleccion"
    );
    assert_eq!(
        b.snapshot().node_graph.current_scope,
        vec!["Top", "Bot_Rig"]
    );
    assert!(d(&mut b, UiCommand::JumpToScope(5)).is_rejected());
    assert_eq!(
        d(&mut b, UiCommand::JumpToScope(1)),
        CommandResult::Unchanged
    );
    ok(&mut b, UiCommand::JumpToScope(0));
    assert_eq!(b.snapshot().node_graph.current_scope, vec!["Top"]);
    enter_rig(&mut b);
    ok(&mut b, UiCommand::ExitGroup);
    assert_eq!(b.snapshot().node_graph.current_scope, vec!["Top"]);
}

#[test]
fn mover_nodos_con_borrador_y_confirmacion() {
    let mut b = MockBackend::new();
    let pos = |b: &MockBackend| {
        b.snapshot()
            .node_graph
            .nodes
            .iter()
            .find(|n| n.id == "n_blur")
            .unwrap()
            .pos
    };
    let start = pos(&b);
    ok(
        &mut b,
        UiCommand::MoveNodes {
            moves: vec![("n_blur".into(), [50.0, 60.0])],
            commit: false,
        },
    );
    ok(
        &mut b,
        UiCommand::MoveNodes {
            moves: vec![("n_blur".into(), [70.0, 80.0])],
            commit: true,
        },
    );
    assert_eq!(pos(&b), [70.0, 80.0]);
    assert_eq!(
        d(
            &mut b,
            UiCommand::MoveNodes {
                moves: vec![("n_blur".into(), [70.0, 80.0])],
                commit: true
            }
        ),
        CommandResult::Unchanged
    );
    assert!(d(
        &mut b,
        UiCommand::MoveNodes {
            moves: vec![("n_body_peg".into(), [0.0, 0.0])],
            commit: true
        }
    )
    .is_rejected());
    ok(&mut b, UiCommand::Undo);
    assert_eq!(pos(&b), start, "un solo paso para el arrastre completo");
    assert!(!b.snapshot().undo_state.can_undo);
}

#[test]
fn miniaturas_de_nodo_y_estado_de_cables() {
    let mut b = MockBackend::new();
    ok(
        &mut b,
        UiCommand::ToggleNodeThumbnail(vec!["n_blur".into()]),
    );
    assert!(
        b.snapshot()
            .node_graph
            .nodes
            .iter()
            .find(|n| n.id == "n_blur")
            .unwrap()
            .thumbnail_open
    );
    ok(
        &mut b,
        UiCommand::ToggleNodeThumbnail(vec!["n_blur".into()]),
    );
    assert!(
        !b.snapshot()
            .node_graph
            .nodes
            .iter()
            .find(|n| n.id == "n_blur")
            .unwrap()
            .thumbnail_open
    );
    assert!(d(&mut b, UiCommand::ToggleNodeThumbnail(vec!["zzz".into()])).is_rejected());
    // Un cable deja de estar activo cuando se apaga uno de sus extremos.
    let active = |b: &MockBackend| {
        b.snapshot()
            .node_graph
            .edges
            .iter()
            .filter(|e| e.src_node == "n_blur" || e.dst_node == "n_blur")
            .map(|e| e.active)
            .collect::<Vec<_>>()
    };
    assert!(active(&b).iter().all(|a| *a));
    ok(&mut b, UiCommand::ToggleNodeEnabled(vec!["n_blur".into()]));
    assert!(active(&b).iter().all(|a| !*a));
}

#[test]
fn cables_secundarios_van_punteados_y_cada_senal_tiene_familia() {
    let mut b = MockBackend::new();
    enter_rig(&mut b);
    let g = &b.snapshot().node_graph;
    let matte = g
        .edges
        .iter()
        .find(|e| e.src_node == "n_eyes_read" && e.dst_node == "n_head_cutter")
        .unwrap();
    assert_eq!(matte.style, EdgeStyle::Dashed);
    assert!(
        g.edges
            .iter()
            .filter(|e| e.style == EdgeStyle::Dashed)
            .count()
            >= 2
    );
    assert!(g.edges.iter().any(|e| e.signal == SignalFamily::Transform));
    assert!(g.edges.iter().any(|e| e.signal == SignalFamily::Image));
    let card = g.nodes.iter().find(|n| n.id == "n_head_cutter").unwrap();
    assert_eq!(
        (card.inputs.len(), card.outputs.len(), card.signal),
        (2, 1, SignalFamily::Matte)
    );
    let peg = g.nodes.iter().find(|n| n.id == "n_body_peg").unwrap();
    assert_eq!(peg.badge_text.as_deref(), Some("anim"));
}

#[test]
fn crear_y_borrar_nodos() {
    let mut b = MockBackend::new();
    let n0 = b.snapshot().node_graph.nodes.len();
    ok(
        &mut b,
        UiCommand::CreateNode {
            template_id: "blur".into(),
            pos: [5.0, 6.0],
        },
    );
    assert_eq!(b.snapshot().node_graph.nodes.len(), n0 + 1);
    let new = b.snapshot().node_graph.nodes.last().unwrap().clone();
    assert_eq!(
        (new.name.as_str(), new.pos, new.kind),
        ("Blur", [5.0, 6.0], NodeKind::Blur)
    );
    assert_eq!(b.snapshot().selection.selected_nodes, vec![new.id.clone()]);
    ok(&mut b, UiCommand::DeleteSelectedNodes);
    assert_eq!(b.snapshot().node_graph.nodes.len(), n0);
    assert!(
        d(&mut b, UiCommand::DeleteSelectedNodes).is_rejected(),
        "seleccion vacia"
    );
    assert!(d(
        &mut b,
        UiCommand::CreateNode {
            template_id: "no_existe".into(),
            pos: [0.0, 0.0]
        }
    )
    .is_rejected());
    ok(&mut b, UiCommand::Undo);
    ok(&mut b, UiCommand::Undo);
    assert_eq!(b.snapshot().node_graph.nodes.len(), n0);
    assert!(!b.snapshot().undo_state.can_undo);
}

#[test]
fn borrar_un_grupo_borra_su_contenido() {
    let mut b = MockBackend::new();
    let before = b.snapshot().node_graph.clone();
    ok(&mut b, UiCommand::SelectNodes(vec!["n_rig".into()]));
    ok(&mut b, UiCommand::DeleteSelectedNodes);
    assert!(b
        .snapshot()
        .node_graph
        .nodes
        .iter()
        .all(|n| n.id != "n_rig"));
    assert_ne!(px(&b, BODY_PX.0, BODY_PX.1), BODY_BLUE);
    ok(&mut b, UiCommand::Undo);
    assert_eq!(b.snapshot().node_graph, before);
    enter_rig(&mut b);
    assert_eq!(b.snapshot().node_graph.nodes.len(), 24);
}

#[test]
fn conectar_y_desconectar_valida_senal_puertos_ciclos() {
    let mut b = MockBackend::new();
    enter_rig(&mut b);
    let edges0 = b.snapshot().node_graph.edges.len();
    let conn = |s: &str, sp, dn: &str, dp| UiCommand::ConnectPorts {
        src_node: s.into(),
        src_port: sp,
        dst_node: dn.into(),
        dst_port: dp,
    };

    assert!(
        d(&mut b, conn("n_head_cutter", 0, "n_arml_peg", 0)).is_rejected(),
        "imagen no alimenta transformacion"
    );
    assert!(
        d(&mut b, conn("n_head_peg", 0, "n_body_read", 0)).is_rejected(),
        "puerto de un solo cable ocupado"
    );
    assert!(
        d(&mut b, conn("n_body_peg", 0, "n_body_peg", 0)).is_rejected(),
        "consigo mismo"
    );
    assert!(
        d(&mut b, conn("n_body_peg", 3, "n_head_read", 0)).is_rejected(),
        "puerto de salida inexistente"
    );
    assert!(
        d(&mut b, conn("n_body_peg", 0, "n_head_read", 9)).is_rejected(),
        "puerto de entrada inexistente"
    );
    assert!(d(&mut b, conn("n_body_peg", 0, "zzz", 0)).is_rejected());
    assert!(
        d(&mut b, conn("n_body_color", 0, "n_rig_comp", 0)).is_rejected(),
        "cable repetido"
    );
    assert_eq!(b.snapshot().node_graph.edges.len(), edges0);

    ok(
        &mut b,
        UiCommand::CreateNode {
            template_id: "composite".into(),
            pos: [0.0, 0.0],
        },
    );
    let c1 = b.snapshot().node_graph.nodes.last().unwrap().id.clone();
    ok(
        &mut b,
        UiCommand::CreateNode {
            template_id: "composite".into(),
            pos: [10.0, 0.0],
        },
    );
    let c2 = b.snapshot().node_graph.nodes.last().unwrap().id.clone();
    ok(&mut b, conn(&c1, 0, &c2, 0));
    assert!(
        d(&mut b, conn(&c2, 0, &c1, 0)).is_rejected(),
        "cerraria un ciclo"
    );
    ok(&mut b, conn("n_arml_read", 0, &c1, 0));
    let n = b.snapshot().node_graph.edges.len();
    assert_eq!(n, edges0 + 2);
    ok(&mut b, UiCommand::DisconnectEdge(n - 1));
    assert_eq!(b.snapshot().node_graph.edges.len(), n - 1);
    assert!(d(&mut b, UiCommand::DisconnectEdge(999)).is_rejected());
    ok(&mut b, UiCommand::Undo);
    assert_eq!(b.snapshot().node_graph.edges.len(), n);
}

#[test]
fn agrupar_la_seleccion_reconecta_la_frontera_y_se_deshace() {
    let mut b = MockBackend::new();
    let before_px = pixels(&b);
    enter_rig(&mut b);
    let graph_before = b.snapshot().node_graph.clone();
    assert!(
        d(&mut b, UiCommand::WrapSelectionInGroup).is_rejected(),
        "sin seleccion"
    );
    ok(
        &mut b,
        UiCommand::SelectNodes(vec!["n_body_line".into(), "n_body_color".into()]),
    );
    ok(&mut b, UiCommand::WrapSelectionInGroup);
    let g = &b.snapshot().node_graph;
    assert!(g
        .nodes
        .iter()
        .all(|n| n.id != "n_body_line" && n.id != "n_body_color"));
    let grp = g
        .nodes
        .iter()
        .find(|n| n.name == "Group")
        .expect("grupo nuevo")
        .clone();
    assert_eq!(grp.kind, NodeKind::Group);
    // 2 nodos movidos + puerto de entrada y de salida.
    assert_eq!(grp.group_child_count, Some(4));
    assert!(
        g.edges
            .iter()
            .any(|e| e.src_node == "n_body_read" && e.dst_node == grp.id),
        "entra por el grupo"
    );
    assert!(
        g.edges
            .iter()
            .any(|e| e.src_node == grp.id && e.dst_node == "n_rig_comp"),
        "sale por el grupo"
    );
    assert_eq!(b.snapshot().selection.selected_nodes, vec![grp.id.clone()]);
    assert_eq!(pixels(&b), before_px, "agrupar no cambia la imagen");

    ok(&mut b, UiCommand::EnterGroup(grp.id.clone()));
    let inner = b.snapshot().node_graph.clone();
    assert_eq!(inner.current_scope, vec!["Top", "Bot_Rig", "Group"]);
    assert!(
        inner
            .edges
            .iter()
            .any(|e| e.src_node == "n_body_line" && e.dst_node == "n_body_color"),
        "el cable interno sobrevive"
    );
    assert!(
        inner.nodes.iter().any(|n| n.kind == NodeKind::MultiPortIn)
            && inner.nodes.iter().any(|n| n.kind == NodeKind::MultiPortOut)
    );

    // Deshacer desde dentro del grupo recoloca el ambito en uno que exista.
    ok(&mut b, UiCommand::Undo);
    assert_eq!(b.snapshot().node_graph.current_scope, vec!["Top"]);
    enter_rig(&mut b);
    assert_eq!(b.snapshot().node_graph, graph_before);
}

#[test]
fn backdrop_para_la_seleccion() {
    let mut b = MockBackend::new();
    assert!(d(&mut b, UiCommand::CreateBackdropForSelection).is_rejected());
    ok(
        &mut b,
        UiCommand::SelectNodes(vec!["n_blur".into(), "n_glow".into()]),
    );
    ok(&mut b, UiCommand::CreateBackdropForSelection);
    let bd = &b.snapshot().node_graph.backdrops;
    assert_eq!(bd.len(), 2);
    let new = bd.last().unwrap();
    assert!(new.rect[2] > 0.0 && new.rect[3] > 0.0);
    ok(&mut b, UiCommand::Undo);
    assert_eq!(b.snapshot().node_graph.backdrops.len(), 1);
}

// ------------------------------------------------------------------ propiedades y animacion

#[test]
fn seleccionar_una_pieza_actualiza_sustituciones_y_propiedades() {
    let mut b = MockBackend::new();
    assert!(b.snapshot().substitutions.is_none() && b.snapshot().node_properties.is_none());
    enter_rig(&mut b);
    ok(&mut b, UiCommand::SelectNodes(vec!["n_handr_read".into()]));
    let s = b.snapshot();
    let sub = s
        .substitutions
        .as_ref()
        .expect("la mano tiene dibujos intercambiables");
    assert_eq!(
        (
            sub.element_id.as_str(),
            sub.active_drawing.as_str(),
            sub.variants.len()
        ),
        ("hand_r", "Hand_Open", 3)
    );
    assert!(sub
        .variants
        .iter()
        .all(|v| v.image.width == 32 && v.image.height == 32));
    assert_ne!(
        sub.variants[0].image, sub.variants[2].image,
        "miniaturas distintas"
    );
    assert_eq!(s.selection.selected_layer.as_deref(), Some("hand_r"));
    assert_eq!(s.node_properties.as_ref().unwrap().node_id, "n_handr_read");

    ok(&mut b, UiCommand::SelectNodes(vec!["n_body_peg".into()]));
    let s = b.snapshot();
    assert!(s.substitutions.is_none(), "el cuerpo tiene un solo dibujo");
    assert_eq!(
        s.node_properties.as_ref().unwrap().sections[0].id,
        "transform"
    );

    ok(&mut b, UiCommand::SelectNodes(vec!["n_head_cutter".into()]));
    assert_eq!(
        b.snapshot().node_properties.as_ref().unwrap().sections[0].controls[0].key,
        "invert"
    );
    ok(&mut b, UiCommand::SelectNodes(vec![]));
    assert!(b.snapshot().node_properties.is_none());

    // Seleccionar la capa desde la carta de rodaje equivale a seleccionar la pieza.
    ok(&mut b, UiCommand::SelectCells(vec![("hand_r".into(), 9)]));
    assert_eq!(
        b.snapshot().substitutions.as_ref().unwrap().element_id,
        "hand_r"
    );
    assert!(
        d(&mut b, UiCommand::SelectCells(vec![("bg".into(), 1)])).is_rejected(),
        "el fondo no tiene columna"
    );
    assert!(d(&mut b, UiCommand::SelectCells(vec![("hand_r".into(), 99)])).is_rejected());
    assert!(d(&mut b, UiCommand::SelectLayer(Some("zzz".into()))).is_rejected());
}

#[test]
fn editar_propiedades_de_nodo() {
    let mut b = MockBackend::new();
    enter_rig(&mut b);
    ok(&mut b, UiCommand::SelectNodes(vec!["n_body_peg".into()]));
    assert_eq!(prop(&b, "pos_x"), Some(PropertyValue::Float(160.0)));
    ok(
        &mut b,
        UiCommand::SetNodeProperty {
            node_id: "n_body_peg".into(),
            key: "pos_x".into(),
            value: PropertyValue::Float(170.0),
            commit: true,
        },
    );
    assert_eq!(prop(&b, "pos_x"), Some(PropertyValue::Float(170.0)));
    assert_eq!(px(&MockBackend::new(), 142, 110), BODY_BLUE);
    assert_ne!(
        px(&b, 142, 110),
        BODY_BLUE,
        "el cuerpo ya no cubre ese pixel"
    );
    assert!(d(
        &mut b,
        UiCommand::SetNodeProperty {
            node_id: "n_body_peg".into(),
            key: "pos_x".into(),
            value: PropertyValue::Text("x".into()),
            commit: true
        }
    )
    .is_rejected());
    assert!(d(
        &mut b,
        UiCommand::SetNodeProperty {
            node_id: "n_body_peg".into(),
            key: "scale_x".into(),
            value: PropertyValue::Float(0.0),
            commit: true
        }
    )
    .is_rejected());
    assert!(d(
        &mut b,
        UiCommand::SetNodeProperty {
            node_id: "n_body_peg".into(),
            key: "no_existe".into(),
            value: PropertyValue::Float(1.0),
            commit: true
        }
    )
    .is_rejected());
    assert!(d(
        &mut b,
        UiCommand::SetNodeProperty {
            node_id: "zzz".into(),
            key: "pos_x".into(),
            value: PropertyValue::Float(1.0),
            commit: true
        }
    )
    .is_rejected());

    // Propiedades de nodos que no gobiernan una pieza.
    ok(
        &mut b,
        UiCommand::SetNodeProperty {
            node_id: "n_head_cutter".into(),
            key: "invert".into(),
            value: PropertyValue::Bool(true),
            commit: true,
        },
    );
    ok(&mut b, UiCommand::SelectNodes(vec!["n_head_cutter".into()]));
    assert_eq!(prop(&b, "invert"), Some(PropertyValue::Bool(true)));
    assert!(d(
        &mut b,
        UiCommand::SetNodeProperty {
            node_id: "n_head_cutter".into(),
            key: "invert".into(),
            value: PropertyValue::Float(1.0),
            commit: true
        }
    )
    .is_rejected());
    assert!(d(
        &mut b,
        UiCommand::SetNodeProperty {
            node_id: "n_rig_comp".into(),
            key: "blend".into(),
            value: PropertyValue::Text("burn".into()),
            commit: true
        }
    )
    .is_rejected());
    ok(
        &mut b,
        UiCommand::SetNodeProperty {
            node_id: "n_rig_comp".into(),
            key: "blend".into(),
            value: PropertyValue::Text("multiply".into()),
            commit: true,
        },
    );
}

#[test]
fn editar_un_parametro_animado_escribe_una_clave() {
    let mut b = MockBackend::new();
    enter_rig(&mut b);
    assert_eq!(channel_keys(&b, "body.pos_y").len(), 3);
    ok(
        &mut b,
        UiCommand::SetNodeProperty {
            node_id: "n_body_peg".into(),
            key: "pos_y".into(),
            value: PropertyValue::Float(100.0),
            commit: true,
        },
    );
    assert_eq!(
        channel_keys(&b, "body.pos_y").len(),
        3,
        "en un fotograma con clave se actualiza esa clave"
    );
    ok(&mut b, UiCommand::SetFrame(5));
    ok(
        &mut b,
        UiCommand::SetNodeProperty {
            node_id: "n_body_peg".into(),
            key: "pos_y".into(),
            value: PropertyValue::Float(95.0),
            commit: true,
        },
    );
    assert_eq!(
        channel_keys(&b, "body.pos_y")
            .iter()
            .map(|k| k.0)
            .collect::<Vec<_>>(),
        vec![1, 5, 12, 24]
    );
    ok(&mut b, UiCommand::Undo);
    assert_eq!(channel_keys(&b, "body.pos_y").len(), 3);
}

#[test]
fn interpolacion_de_claves() {
    let mut b = MockBackend::new();
    enter_rig(&mut b);
    ok(&mut b, UiCommand::SelectNodes(vec!["n_arml_peg".into()]));
    let rot = |b: &mut MockBackend, f: u32| {
        d(b, UiCommand::SetFrame(f));
        match prop(b, "rotation") {
            Some(PropertyValue::Float(v)) => v,
            other => panic!("rotacion: {other:?}"),
        }
    };
    assert_eq!(rot(&mut b, 1), 10.0);
    // 1 -> 12 es Linear: 10 + (-45) * 5/11.
    assert!((rot(&mut b, 6) - (10.0 - 45.0 * 5.0 / 11.0)).abs() < 1e-3);
    assert_eq!(rot(&mut b, 12), -35.0);
    // 12 -> 24 es Bezier con manijas planas: simetrica en el punto medio y mas lenta que la recta al salir.
    assert!((rot(&mut b, 18) - (-12.5)).abs() < 0.05);
    let v13 = rot(&mut b, 13);
    assert!(v13 < -31.25 && v13 > -35.0, "entrada suave, es {v13}");
    assert_eq!(rot(&mut b, 24), 10.0);
    // Hold: la mano derecha mantiene -70 entre las claves 16 y 24.
    ok(&mut b, UiCommand::SelectNodes(vec!["n_armr_peg".into()]));
    assert_eq!(rot(&mut b, 20), -70.0);
}

#[test]
fn insertar_y_borrar_claves() {
    let mut b = MockBackend::new();
    let keys = |b: &MockBackend| {
        channel_keys(b, "arm_r.rotation")
            .iter()
            .map(|k| k.0)
            .collect::<Vec<_>>()
    };
    ok(
        &mut b,
        UiCommand::InsertKeyframe {
            channel_id: "arm_r.rotation".into(),
            frame: 12,
        },
    );
    assert_eq!(keys(&b), vec![1, 9, 12, 16, 24]);
    assert_eq!(
        d(
            &mut b,
            UiCommand::InsertKeyframe {
                channel_id: "arm_r.rotation".into(),
                frame: 12
            }
        ),
        CommandResult::Unchanged
    );
    ok(
        &mut b,
        UiCommand::DeleteKeyframe {
            channel_id: "arm_r.rotation".into(),
            frame: 12,
        },
    );
    assert_eq!(keys(&b), vec![1, 9, 16, 24]);
    assert!(d(
        &mut b,
        UiCommand::DeleteKeyframe {
            channel_id: "arm_r.rotation".into(),
            frame: 3
        }
    )
    .is_rejected());
    assert!(d(
        &mut b,
        UiCommand::DeleteKeyframe {
            channel_id: "zzz.rotation".into(),
            frame: 3
        }
    )
    .is_rejected());
    assert!(d(
        &mut b,
        UiCommand::InsertKeyframe {
            channel_id: "arm_r.nope".into(),
            frame: 3
        }
    )
    .is_rejected());
    assert!(d(
        &mut b,
        UiCommand::InsertKeyframe {
            channel_id: "arm_r.rotation".into(),
            frame: 40
        }
    )
    .is_rejected());

    // Animar un parametro nuevo crea el canal; quitar su ultima clave lo deja con ese valor fijo.
    let n = b.snapshot().curves.channels.len();
    ok(
        &mut b,
        UiCommand::InsertKeyframe {
            channel_id: "eyes.pos_x".into(),
            frame: 4,
        },
    );
    assert_eq!(b.snapshot().curves.channels.len(), n + 1);
    ok(
        &mut b,
        UiCommand::DeleteKeyframe {
            channel_id: "eyes.pos_x".into(),
            frame: 4,
        },
    );
    assert_eq!(b.snapshot().curves.channels.len(), n);
}

#[test]
fn manijas_de_curva() {
    let mut b = MockBackend::new();
    ok(&mut b, UiCommand::SetFrame(14));
    let before = pixels(&b);
    let active = b.snapshot().curves.active.clone().unwrap();
    assert_eq!(active.channel_id, "arm_l.rotation");
    assert_eq!(active.points[1].tangent, TangentKind::Flat);
    let h = CurveHandles {
        lx: -4.0,
        ly: 6.0,
        rx: 4.0,
        ry: -6.0,
    };
    ok(
        &mut b,
        UiCommand::UpdateCurveHandle {
            channel_id: "arm_l.rotation".into(),
            key_index: 1,
            handle: h,
            commit: true,
        },
    );
    let p = &b.snapshot().curves.active.as_ref().unwrap().points[1];
    assert_eq!((p.handles, p.tangent), (h, TangentKind::Smooth));
    assert_ne!(pixels(&b), before, "cambiar la curva cambia la pose");
    let broken = CurveHandles {
        lx: -4.0,
        ly: 6.0,
        rx: 2.0,
        ry: 1.0,
    };
    ok(
        &mut b,
        UiCommand::UpdateCurveHandle {
            channel_id: "arm_l.rotation".into(),
            key_index: 1,
            handle: broken,
            commit: true,
        },
    );
    assert_eq!(
        b.snapshot().curves.active.as_ref().unwrap().points[1].tangent,
        TangentKind::Broken
    );
    assert!(d(
        &mut b,
        UiCommand::UpdateCurveHandle {
            channel_id: "arm_l.rotation".into(),
            key_index: 1,
            handle: CurveHandles {
                lx: 1.0,
                ly: 0.0,
                rx: 1.0,
                ry: 0.0
            },
            commit: true
        }
    )
    .is_rejected());
    assert!(d(
        &mut b,
        UiCommand::UpdateCurveHandle {
            channel_id: "arm_l.rotation".into(),
            key_index: 9,
            handle: h,
            commit: true
        }
    )
    .is_rejected());
    ok(&mut b, UiCommand::Undo);
    ok(&mut b, UiCommand::Undo);
    assert_eq!(pixels(&b), before);
}

// ------------------------------------------------------------------ controladores

#[test]
fn controladores_maestros() {
    let mut b = MockBackend::new();
    let before = pixels(&b);
    let ctl = |b: &MockBackend, id: &str| {
        b.snapshot()
            .controllers
            .iter()
            .find(|c| c.id == id)
            .unwrap()
            .value
            .clone()
    };
    ok(
        &mut b,
        UiCommand::TriggerController {
            id: "ctl_eye_glow".into(),
            value: PropertyValue::Bool(false),
        },
    );
    assert_eq!(ctl(&b, "ctl_eye_glow"), PropertyValue::Bool(false));
    assert_ne!(pixels(&b), before);
    ok(
        &mut b,
        UiCommand::TriggerController {
            id: "ctl_look".into(),
            value: PropertyValue::Point([1.0, 0.0]),
        },
    );
    assert_eq!(ctl(&b, "ctl_look"), PropertyValue::Point([1.0, 0.0]));
    ok(
        &mut b,
        UiCommand::TriggerController {
            id: "ctl_arm_l".into(),
            value: PropertyValue::Float(45.0),
        },
    );
    assert_eq!(ctl(&b, "ctl_arm_l"), PropertyValue::Float(45.0));
    assert!(d(
        &mut b,
        UiCommand::TriggerController {
            id: "ctl_arm_l".into(),
            value: PropertyValue::Float(200.0)
        }
    )
    .is_rejected());
    assert!(d(
        &mut b,
        UiCommand::TriggerController {
            id: "ctl_look".into(),
            value: PropertyValue::Float(0.0)
        }
    )
    .is_rejected());
    assert!(d(
        &mut b,
        UiCommand::TriggerController {
            id: "zzz".into(),
            value: PropertyValue::Bool(true)
        }
    )
    .is_rejected());
    ok(
        &mut b,
        UiCommand::TriggerController {
            id: "ctl_reset_face".into(),
            value: PropertyValue::Bool(true),
        },
    );
    assert_eq!(ctl(&b, "ctl_look"), PropertyValue::Point([0.0, 0.0]));
    assert_eq!(ctl(&b, "ctl_eye_glow"), PropertyValue::Bool(true));
}

// ------------------------------------------------------------------ herramientas, vista, espacios, consola

#[test]
fn herramientas_y_propiedades_de_herramienta() {
    let mut b = MockBackend::new();
    let keys = |b: &MockBackend| {
        b.snapshot()
            .tool_properties
            .controls
            .iter()
            .map(|c| c.key.clone())
            .collect::<Vec<_>>()
    };
    let select_keys = keys(&b);
    ok(&mut b, UiCommand::SelectTool("lasso".into()));
    assert_eq!(
        b.snapshot().active_tool.last_variant_per_group["grp_select"],
        "lasso"
    );
    assert_eq!(
        d(&mut b, UiCommand::SelectTool("lasso".into())),
        CommandResult::Unchanged
    );
    ok(&mut b, UiCommand::SelectTool("brush".into()));
    assert_ne!(
        keys(&b),
        select_keys,
        "cada familia de herramienta tiene su esquema"
    );
    assert_eq!(b.snapshot().tool_properties.tool, "brush");
    ok(
        &mut b,
        UiCommand::SetToolProperty {
            key: "size".into(),
            value: PropertyValue::Text("16".into()),
        },
    );
    assert!(d(
        &mut b,
        UiCommand::SetToolProperty {
            key: "size".into(),
            value: PropertyValue::Text("7".into())
        }
    )
    .is_rejected());
    assert!(d(
        &mut b,
        UiCommand::SetToolProperty {
            key: "smoothing".into(),
            value: PropertyValue::Float(500.0)
        }
    )
    .is_rejected());
    assert!(d(
        &mut b,
        UiCommand::SetToolProperty {
            key: "nada".into(),
            value: PropertyValue::Bool(true)
        }
    )
    .is_rejected());
    assert_eq!(
        d(
            &mut b,
            UiCommand::SetToolProperty {
                key: "size".into(),
                value: PropertyValue::Text("16".into())
            }
        ),
        CommandResult::Unchanged
    );
    ok(&mut b, UiCommand::SelectTool("select".into()));
    ok(&mut b, UiCommand::SelectTool("brush".into()));
    let size = b
        .snapshot()
        .tool_properties
        .controls
        .iter()
        .find(|c| c.key == "size")
        .unwrap()
        .value
        .clone();
    assert_eq!(
        size,
        PropertyValue::Text("16".into()),
        "el valor se recuerda por herramienta"
    );
    assert!(d(&mut b, UiCommand::SelectTool("martillo".into())).is_rejected());
}

#[test]
fn vista_del_viewport() {
    let mut b = MockBackend::new();
    for key in [
        "onion_skin",
        "grid",
        "light_table",
        "lock_guides",
        "mirrored",
    ] {
        ok(
            &mut b,
            UiCommand::SetViewportToggle {
                key: key.into(),
                value: true,
            },
        );
        assert_eq!(
            d(
                &mut b,
                UiCommand::SetViewportToggle {
                    key: key.into(),
                    value: true
                }
            ),
            CommandResult::Unchanged
        );
    }
    let v = &b.snapshot().viewport.view_toggles;
    assert!(v.onion_skin && v.grid && v.light_table && v.lock_guides && v.mirrored);
    assert!(d(
        &mut b,
        UiCommand::SetViewportToggle {
            key: "nada".into(),
            value: true
        }
    )
    .is_rejected());
    ok(
        &mut b,
        UiCommand::SetViewTransform {
            zoom: 2.0,
            pan: [10.0, 5.0],
            rotation_deg: 30.0,
        },
    );
    assert_eq!(b.snapshot().viewport.view_toggles.zoom, 2.0);
    assert!(d(
        &mut b,
        UiCommand::SetViewTransform {
            zoom: 0.0,
            pan: [0.0, 0.0],
            rotation_deg: 0.0
        }
    )
    .is_rejected());
    ok(&mut b, UiCommand::ResetViewportView);
    let v = &b.snapshot().viewport.view_toggles;
    assert_eq!((v.zoom, v.pan, v.rotation_deg), (1.0, [0.0, 0.0], 0.0));
    assert_eq!(
        d(&mut b, UiCommand::ResetViewportView),
        CommandResult::Unchanged
    );
}

#[test]
fn espacios_de_trabajo_y_paneles() {
    let mut b = MockBackend::new();
    let default_panels = b.snapshot().workspaces.open_panels.clone();
    assert!(default_panels.contains(&"camera".to_string()));
    ok(&mut b, UiCommand::SwitchWorkspace("Scripting".into()));
    assert!(b
        .snapshot()
        .workspaces
        .open_panels
        .contains(&"console".to_string()));
    assert_ne!(b.snapshot().workspaces.open_panels, default_panels);
    assert!(d(&mut b, UiCommand::SwitchWorkspace("Inexistente".into())).is_rejected());
    assert_eq!(
        d(&mut b, UiCommand::SwitchWorkspace("Scripting".into())),
        CommandResult::Unchanged
    );
    ok(
        &mut b,
        UiCommand::SetPanelOpen {
            panel_id: "curves".into(),
            open: true,
        },
    );
    assert!(b
        .snapshot()
        .workspaces
        .open_panels
        .contains(&"curves".to_string()));
    assert_eq!(
        d(
            &mut b,
            UiCommand::SetPanelOpen {
                panel_id: "curves".into(),
                open: true
            }
        ),
        CommandResult::Unchanged
    );
    assert!(d(
        &mut b,
        UiCommand::SetPanelOpen {
            panel_id: "nada".into(),
            open: true
        }
    )
    .is_rejected());
    ok(
        &mut b,
        UiCommand::SetPanelOpen {
            panel_id: "console".into(),
            open: false,
        },
    );
    ok(&mut b, UiCommand::ResetWorkspace);
    assert!(b
        .snapshot()
        .workspaces
        .open_panels
        .contains(&"console".to_string()));
    assert!(!b
        .snapshot()
        .workspaces
        .open_panels
        .contains(&"curves".to_string()));
    ok(&mut b, UiCommand::SwitchWorkspace("Default".into()));
    assert_eq!(
        b.snapshot().workspaces.open_panels,
        default_panels,
        "cada espacio conserva su propio diseno"
    );
}

#[test]
fn consola_acciones_y_avisos() {
    let mut b = MockBackend::new();
    let n0 = b.snapshot().messages.log.len();
    ok(&mut b, UiCommand::RunConsoleScript("echo hola".into()));
    assert_eq!(b.snapshot().messages.log.last().unwrap().text, "hola");
    ok(&mut b, UiCommand::RunConsoleScript("goto 9".into()));
    assert_eq!(b.snapshot().scene_meta.current_frame, 9);
    ok(
        &mut b,
        UiCommand::RunConsoleScript("workspace Animating".into()),
    );
    assert_eq!(b.snapshot().workspaces.active, "Animating");
    assert!(d(&mut b, UiCommand::RunConsoleScript("goto x".into())).is_rejected());
    assert!(d(&mut b, UiCommand::RunConsoleScript("rm -rf".into())).is_rejected());
    assert_eq!(
        d(&mut b, UiCommand::RunConsoleScript("   ".into())),
        CommandResult::Unchanged
    );

    // Los rechazos quedan en el registro como avisos y llegan por poll_events una sola vez.
    let log = &b.snapshot().messages.log;
    assert!(log.len() > n0);
    assert!(log
        .iter()
        .any(|e| e.level == LogLevel::Warning && e.text.contains("goto needs")));
    let ev = b.poll_events();
    assert_eq!(ev.len(), 2);
    assert!(ev.iter().all(|e| e.level == LogLevel::Warning));
    assert!(b.poll_events().is_empty());

    assert_eq!(
        b.snapshot().messages.extension_status,
        "Plugin bridge: idle"
    );
    ok(&mut b, UiCommand::CustomAction("ext.ping".into()));
    assert!(b.snapshot().messages.extension_status.contains("connected"));
    ok(&mut b, UiCommand::CustomAction("ext.reset".into()));
    assert!(d(&mut b, UiCommand::CustomAction("otra".into())).is_rejected());
}

#[test]
fn una_orden_rechazada_no_cambia_nada_salvo_el_registro() {
    let mut b = MockBackend::new();
    let before = b.snapshot().clone();
    assert!(d(&mut b, UiCommand::SetFrame(99)).is_rejected());
    let mut after = b.snapshot().clone();
    assert_eq!(after.messages.log.len(), before.messages.log.len() + 1);
    after.messages = before.messages.clone();
    assert_eq!(after, before);
}

#[test]
fn los_nombres_de_nodo_son_unicos_por_ambito() {
    let mut b = MockBackend::new();
    for _ in 0..3 {
        ok(
            &mut b,
            UiCommand::CreateNode {
                template_id: "peg".into(),
                pos: [0.0, 0.0],
            },
        );
    }
    let names = node_names(&b);
    let unique: BTreeSet<&String> = names.iter().collect();
    assert_eq!(names.len(), unique.len());
}

/// `d_sx`/`d_sy` son un incremento relativo al tamano actual de la caja (lo que manda el arrastre de una esquina cuadro a
/// cuadro): la escala es multiplicativa, asi que la esquina arrastrada sigue al puntero en pasos sucesivos.
fn escalar_en_pasos(paso: f32, pasos: usize) {
    let mut b = MockBackend::new();
    ok(&mut b, UiCommand::SelectLayer(Some("head".into())));
    let c0 = b.snapshot().viewport.gizmos.selection_box.clone().unwrap();
    assert_eq!(c0.rotation_deg, 0.0);
    let fijo = [c0.center[0] - c0.half_size[0], c0.center[1] - c0.half_size[1]];
    let mut esperado = c0.half_size;
    for k in 1..=pasos {
        ok(&mut b, UiCommand::TransformSelectionDraft { dx: 0.0, dy: 0.0, d_rot: 0.0, d_sx: paso, d_sy: paso, anchor: Some(fijo), commit: false });
        esperado = [esperado[0] * (1.0 + paso), esperado[1] * (1.0 + paso)];
        let c = b.snapshot().viewport.gizmos.selection_box.clone().unwrap();
        assert!((c.half_size[0] - esperado[0]).abs() < 1e-2 && (c.half_size[1] - esperado[1]).abs() < 1e-2, "paso {k}: semieje {:?}, esperado {esperado:?}", c.half_size);
        let esquina = [c.center[0] - c.half_size[0], c.center[1] - c.half_size[1]];
        assert!((esquina[0] - fijo[0]).abs() < 1e-2 && (esquina[1] - fijo[1]).abs() < 1e-2, "paso {k}: la esquina fija se movio a {esquina:?}, debia quedar en {fijo:?}");
        // la esquina opuesta (la que se arrastra) queda donde la pone el incremento acumulado
        let opuesta = [c.center[0] + c.half_size[0], c.center[1] + c.half_size[1]];
        let debe = [fijo[0] + 2.0 * esperado[0], fijo[1] + 2.0 * esperado[1]];
        assert!((opuesta[0] - debe[0]).abs() < 1e-2 && (opuesta[1] - debe[1]).abs() < 1e-2, "paso {k}: la esquina arrastrada esta en {opuesta:?}, debia estar en {debe:?}");
    }
}

#[test]
fn escalar_con_ancla_encogiendo_en_pasos_sucesivos_deja_la_esquina_en_su_sitio() {
    escalar_en_pasos(-0.2, 4);
}

#[test]
fn escalar_con_ancla_creciendo_en_pasos_sucesivos_deja_la_esquina_en_su_sitio() {
    escalar_en_pasos(0.25, 4);
}
