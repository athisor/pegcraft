//! El tiempo de una escena abierta desde un `.xstage`: el rango real, moverse con las flechas, Inicio, Fin y reproducir, el
//! horneado fuera del hilo de la interfaz (con indicador) y la raiz con una sola pieza. Llaman al Python de verdad.

use pegcraft_ui_contract::{CommandResult, PlaybackState, StudioBackend, UiCommand};
use pegcraft_ui_ir::xstage::Horneador;
use pegcraft_ui_ir::SceneIrBackend;
use std::path::PathBuf;
use std::time::Duration;

fn raiz() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn escena() -> PathBuf {
    raiz().join("ejemplos/escena_minima/escena.xstage")
}

fn horneador() -> Horneador {
    Horneador { python: std::env::var("PEGCRAFT_PYTHON").unwrap_or_else(|_| "python".into()), raiz: Some(raiz()) }
}

fn abrir() -> SceneIrBackend {
    SceneIrBackend::abrir_xstage(&escena(), 1, horneador()).expect("abre la escena de ejemplo")
}

fn frame(b: &SceneIrBackend) -> u32 {
    b.snapshot().scene_meta.current_frame
}

fn huella(b: &SceneIrBackend) -> u64 {
    b.snapshot().viewport.frame_image.pixels.iter().fold(1469598103934665603u64, |h, p| (h ^ *p as u64).wrapping_mul(1099511628211))
}

#[test]
fn el_rango_real_se_conoce_al_abrir_sin_haber_fallado_antes() {
    let b = abrir();
    let m = &b.snapshot().scene_meta;
    assert_eq!((m.start_frame, m.stop_frame), (1, 24), "la escena tiene 24 fotogramas y se sabe desde el primer cuadro");
    let capa = &b.snapshot().timeline.layers[0];
    assert_eq!(capa.exposures[0].length, 24, "la regla del tiempo tiene donde moverse");
}

#[test]
fn flechas_inicio_y_fin_cambian_de_fotograma_dentro_del_rango() {
    let mut b = abrir();
    assert_eq!(b.dispatch(UiCommand::StepFrame(-1)), CommandResult::Unchanged, "antes del 1 no hay nada");
    assert!(b.dispatch(UiCommand::StepFrame(1)).is_applied());
    assert_eq!(frame(&b), 2, "la cabeza de reproduccion se mueve al instante");
    assert!(b.dispatch(UiCommand::StepFrame(1)).is_applied());
    assert_eq!(frame(&b), 3, "pulsaciones seguidas se acumulan sobre el cuadro pedido");
    b.esperar_horneado();
    assert_eq!(frame(&b), 3);
    assert!(b.carpeta_temporal().unwrap().join("f0003").join("scene_ir.json").exists(), "se horneo el 3");
    assert!(b.dispatch(UiCommand::JumpEnd).is_applied());
    assert_eq!(frame(&b), 24);
    assert_eq!(b.dispatch(UiCommand::StepFrame(1)), CommandResult::Unchanged, "pasado el ultimo no hay nada");
    assert!(b.dispatch(UiCommand::JumpStart).is_applied());
    assert_eq!(frame(&b), 1);
    b.esperar_horneado();
    assert_eq!(frame(&b), 1);
    assert_eq!(b.dispatch(UiCommand::StepFrame(-1)), CommandResult::Unchanged);
}

#[test]
fn un_fotograma_fuera_de_rango_se_rechaza_con_un_mensaje_corto_y_sin_traceback() {
    let mut b = abrir();
    let r = b.dispatch(UiCommand::SetFrame(25));
    match &r {
        CommandResult::Rejected(m) => {
            assert!(m.contains("25") && m.contains("1..24"), "{m}");
            assert!(!m.contains("Traceback") && !m.contains("File ") && !m.contains(" | "), "sin el traceback de Python pegado: {m}");
        }
        otro => panic!("{otro:?}"),
    }
    assert_eq!(frame(&b), 1);
    // abrir directo en un fotograma que no existe: el mismo mensaje claro, sin lanzar Python
    let e = SceneIrBackend::abrir_xstage(&escena(), 99, horneador()).err().expect("error");
    assert!(e.contains("99") && e.contains("1..24"), "{e}");
    assert!(!e.contains("Traceback") && !e.contains("File ") && !e.contains(" | "), "{e}");
}

#[test]
fn hornear_no_congela_la_interfaz_y_dice_que_esta_horneando() {
    let mut b = abrir();
    let h1 = huella(&b);
    assert_eq!(b.horneando(), None);
    assert!(b.dispatch(UiCommand::SetFrame(2)).is_applied());
    assert_eq!(b.horneando(), Some(2), "el horneado va en un hilo aparte: dispatch ya volvio");
    assert!(b.snapshot().messages.extension_status.contains("Horneando") && b.snapshot().messages.extension_status.contains('2'), "{}", b.snapshot().messages.extension_status);
    assert_eq!(huella(&b), h1, "mientras tanto sigue la imagen anterior");
    b.esperar_horneado();
    assert_eq!(b.horneando(), None);
    assert!(!b.snapshot().messages.extension_status.contains("Horneando"));
    assert_eq!(frame(&b), 2);
}

#[test]
fn si_llegan_varios_pedidos_gana_el_ultimo_y_no_se_hornea_el_del_medio() {
    let mut b = abrir();
    assert!(b.dispatch(UiCommand::SetFrame(2)).is_applied());
    assert!(b.dispatch(UiCommand::SetFrame(5)).is_applied());
    assert!(b.dispatch(UiCommand::SetFrame(7)).is_applied());
    b.esperar_horneado();
    assert_eq!(frame(&b), 7);
    let tmp = b.carpeta_temporal().unwrap().to_path_buf();
    assert!(tmp.join("f0007").join("scene_ir.json").exists());
    assert!(!tmp.join("f0005").exists(), "el 5 quedo atrasado y no se horneo");
}

#[test]
fn un_cuadro_ya_horneado_no_se_hornea_de_nuevo() {
    let mut b = abrir();
    assert!(b.dispatch(UiCommand::SetFrame(2)).is_applied());
    b.esperar_horneado();
    let json = b.carpeta_temporal().unwrap().join("f0002").join("scene_ir.json");
    let t0 = std::fs::metadata(&json).unwrap().modified().unwrap();
    assert!(b.dispatch(UiCommand::SetFrame(1)).is_applied());
    b.esperar_horneado();
    assert!(b.dispatch(UiCommand::SetFrame(2)).is_applied());
    b.esperar_horneado();
    assert_eq!(std::fs::metadata(&json).unwrap().modified().unwrap(), t0, "el 2 se reutilizo");
}

#[test]
fn reproducir_avanza_con_el_reloj_se_detiene_al_final_y_vuelve_con_bucle() {
    let mut b = abrir();
    assert!(b.dispatch(UiCommand::SetRange(1, 3)).is_applied());
    assert_eq!(b.snapshot().scene_meta.stop_frame, 3);
    assert!(b.dispatch(UiCommand::SetFps(120.0)).is_applied());
    assert_eq!(b.snapshot().scene_meta.fps, 120.0);
    assert!(b.dispatch(UiCommand::PlayToggle).is_applied());
    assert_eq!(b.snapshot().scene_meta.playback_state, PlaybackState::Playing);
    let mut vistos = vec![frame(&b)];
    for _ in 0..40 {
        std::thread::sleep(Duration::from_millis(15));
        b.poll_events();
        if b.horneando().is_some() {
            b.esperar_horneado();
        }
        if *vistos.last().unwrap() != frame(&b) {
            vistos.push(frame(&b));
        }
        if b.snapshot().scene_meta.playback_state == PlaybackState::Stopped {
            break;
        }
    }
    assert_eq!(vistos, vec![1, 2, 3], "avanza de uno en uno hasta el final del rango");
    assert_eq!(b.snapshot().scene_meta.playback_state, PlaybackState::Stopped, "sin bucle se detiene al llegar al final");
    // con bucle: al llegar al final vuelve al principio y sigue
    assert!(b.dispatch(UiCommand::ToggleLoop).is_applied());
    assert!(b.dispatch(UiCommand::PlayToggle).is_applied());
    assert_eq!(b.snapshot().scene_meta.playback_state, PlaybackState::Looping);
    assert_eq!(frame(&b), 1, "al reproducir desde el final arranca del principio del rango");
    let mut volvio = false;
    let mut llego_al_3 = false;
    for _ in 0..80 {
        std::thread::sleep(Duration::from_millis(15));
        b.poll_events();
        if b.horneando().is_some() {
            b.esperar_horneado();
        }
        llego_al_3 |= frame(&b) == 3;
        if llego_al_3 && frame(&b) == 1 {
            volvio = true;
            break;
        }
    }
    assert!(volvio, "con bucle vuelve al 1 despues del 3");
    assert!(b.dispatch(UiCommand::PlayToggle).is_applied());
    assert_eq!(b.snapshot().scene_meta.playback_state, PlaybackState::Stopped);
}

#[test]
fn el_rango_de_reproduccion_acota_las_flechas_y_se_valida() {
    let mut b = abrir();
    assert!(b.dispatch(UiCommand::SetRange(2, 5)).is_applied());
    assert_eq!(frame(&b), 2, "el cuadro actual se lleva al rango");
    b.esperar_horneado();
    assert!(b.dispatch(UiCommand::JumpEnd).is_applied());
    assert_eq!(frame(&b), 5);
    assert_eq!(b.dispatch(UiCommand::StepFrame(1)), CommandResult::Unchanged);
    assert!(b.dispatch(UiCommand::SetRange(0, 5)).is_rejected());
    assert!(b.dispatch(UiCommand::SetRange(4, 3)).is_rejected());
    assert!(b.dispatch(UiCommand::SetRange(1, 25)).is_rejected());
}

#[test]
fn la_raiz_con_un_solo_grupo_se_abre_por_dentro_y_las_piezas_se_pueden_elegir() {
    let b = abrir();
    let s = b.snapshot();
    assert_eq!(s.node_graph.current_scope.len(), 2, "se abre dentro del grupo de salida: {:?}", s.node_graph.current_scope);
    assert!(s.viewport.gizmos.pick_boxes.len() >= 4, "las piezas se eligen en la camara sin entrar a mano: {}", s.viewport.gizmos.pick_boxes.len());
    assert!(s.messages.log.iter().any(|l| l.text.contains("por dentro")), "se dice en el registro por que se abrio ahi");
}

#[test]
fn al_cambiar_de_fotograma_se_sigue_dentro_del_grupo() {
    let mut b = abrir();
    assert!(b.dispatch(UiCommand::SetFrame(2)).is_applied());
    b.esperar_horneado();
    assert_eq!(b.snapshot().node_graph.current_scope.len(), 2);
    assert!(b.snapshot().viewport.gizmos.pick_boxes.len() >= 4);
}
