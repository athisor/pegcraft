//! Abrir un `.xstage` desde el backend: hornea el fotograma con `python -m pegcraft hornear` (sin duplicar el horneador en
//! Rust), abre el `scene_ir` resultante en una carpeta temporal propia y vuelve a hornear si cambia el fotograma.
//!
//! Estas pruebas llaman al Python de verdad: usan `PEGCRAFT_PYTHON` (o `python` del PATH) con la raiz del repositorio.

use pegcraft_ui_contract::{CommandResult, StudioBackend, UiCommand};
use pegcraft_ui_ir::xstage::Horneador;
use pegcraft_ui_ir::SceneIrBackend;
use std::path::{Path, PathBuf};

fn raiz() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn escena() -> PathBuf {
    raiz().join("ejemplos/escena_minima/escena.xstage")
}

fn horneador() -> Horneador {
    Horneador { python: std::env::var("PEGCRAFT_PYTHON").unwrap_or_else(|_| "python".into()), raiz: Some(raiz()) }
}

fn huella(b: &SceneIrBackend) -> u64 {
    b.snapshot().viewport.frame_image.pixels.iter().fold(1469598103934665603u64, |h, p| (h ^ *p as u64).wrapping_mul(1099511628211))
}

fn listar(dir: &Path) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect();
    v.sort();
    v
}

#[test]
fn abrir_un_xstage_hornea_el_fotograma_y_muestra_el_lienzo_de_la_escena() {
    let b = SceneIrBackend::abrir_xstage(&escena(), 1, horneador()).expect("abre la escena de ejemplo");
    let s = b.snapshot();
    assert_eq!(s.scene_meta.resolution, (1920, 1080), "el lienzo viene de la escena horneada");
    assert_eq!(s.scene_meta.current_frame, 1);
    assert_eq!((s.viewport.frame_image.width, s.viewport.frame_image.height), (1920, 1080));
    assert!(!s.node_graph.nodes.is_empty(), "el grafo trae las piezas de la escena");
    assert!(s.viewport.frame_image.pixels.iter().any(|p| *p != 0), "el visor no esta vacio");
}

#[test]
fn la_salida_horneada_va_a_una_carpeta_temporal_propia_y_se_borra_al_cerrar() {
    let origen = escena();
    let junto_a_la_escena = listar(origen.parent().unwrap());
    let b = SceneIrBackend::abrir_xstage(&origen, 1, horneador()).unwrap();
    let tmp = b.carpeta_temporal().expect("hay carpeta temporal").to_path_buf();
    assert!(tmp.join("f0001").join("scene_ir.json").exists() || tmp.read_dir().unwrap().count() > 0, "el horneado esta en la carpeta temporal");
    assert!(!tmp.starts_with(origen.parent().unwrap()), "nunca junto a la escena");
    assert_eq!(listar(origen.parent().unwrap()), junto_a_la_escena, "la carpeta de la escena queda intacta");
    drop(b);
    assert!(!tmp.exists(), "la carpeta temporal se quita al cerrar");
}

#[test]
fn cambiar_de_fotograma_vuelve_a_hornear_y_volver_al_primero_da_la_misma_imagen() {
    let mut b = SceneIrBackend::abrir_xstage(&escena(), 1, horneador()).unwrap();
    let h1 = huella(&b);
    let r = b.dispatch(UiCommand::SetFrame(2));
    assert!(r.is_applied(), "{r:?}");
    b.esperar_horneado();
    assert_eq!(b.snapshot().scene_meta.current_frame, 2);
    assert!(b.snapshot().scene_meta.stop_frame >= 2, "el rango alcanza el fotograma pedido");
    assert!(b.carpeta_temporal().unwrap().join("f0002").join("scene_ir.json").exists(), "el fotograma 2 se horneo de nuevo");
    assert_eq!(b.dispatch(UiCommand::SetFrame(2)), CommandResult::Unchanged, "pedir el mismo fotograma no vuelve a hornear");
    let r = b.dispatch(UiCommand::SetFrame(1));
    assert!(r.is_applied(), "{r:?}");
    b.esperar_horneado();
    assert_eq!(huella(&b), h1, "el fotograma 1 vuelve igual");
    assert!(b.dispatch(UiCommand::SetFrame(0)).is_rejected(), "el fotograma 0 no existe");
}

#[test]
fn cambiar_de_fotograma_conserva_el_espacio_de_trabajo_y_la_herramienta() {
    let mut b = SceneIrBackend::abrir_xstage(&escena(), 1, horneador()).unwrap();
    b.dispatch(UiCommand::SwitchWorkspace("Compositing".into()));
    b.dispatch(UiCommand::SelectTool("transform".into()));
    assert!(b.dispatch(UiCommand::SetFrame(2)).is_applied());
    b.esperar_horneado();
    assert_eq!(b.snapshot().workspaces.active, "Compositing");
    assert_eq!(b.snapshot().active_tool.tool, "transform");
}

#[test]
fn si_falta_la_escena_python_o_pegcraft_el_error_dice_el_motivo() {
    let e = SceneIrBackend::abrir_xstage(Path::new("no/existe/escena.xstage"), 1, horneador()).err().expect("error");
    assert!(e.contains("no existe") && e.contains("escena.xstage"), "{e}");
    let sin_python = Horneador { python: "python_que_no_existe_pegcraft".into(), raiz: Some(raiz()) };
    let e = SceneIrBackend::abrir_xstage(&escena(), 1, sin_python).err().expect("error");
    assert!(e.contains("python_que_no_existe_pegcraft") && e.contains("PEGCRAFT_PYTHON"), "{e}");
    let sin_pegcraft = Horneador { python: horneador().python, raiz: Some(std::env::temp_dir()) };
    let e = SceneIrBackend::abrir_xstage(&escena(), 1, sin_pegcraft).err().expect("error");
    assert!(e.to_lowercase().contains("pegcraft"), "el error trae la salida de Python: {e}");
    // el fotograma que no se puede hornear no rompe la escena abierta
    let mut b = SceneIrBackend::abrir_xstage(&escena(), 1, horneador()).unwrap();
    let h1 = huella(&b);
    let r = b.dispatch(UiCommand::SetFrame(99999));
    match &r {
        CommandResult::Rejected(m) => assert!(m.contains("99999") && m.contains("fuera de"), "{m}"),
        otro => panic!("un fotograma fuera de la escena se rechaza: {otro:?}"),
    }
    assert_eq!(b.snapshot().scene_meta.current_frame, 1, "sigue en el fotograma anterior");
    assert_eq!(huella(&b), h1, "y con la misma imagen");
}
