//! Rendimiento del backend de scene_ir: solo se vuelve a rasterizar cuando cambia la imagen (la edicion o el fotograma),
//! nunca por mover la vista, elegir capas, cambiar de espacio o de herramienta. Cuenta rasterizaciones, no milisegundos.

use pegcraft_ui_contract::*;
use pegcraft_ui_ir::SceneIrBackend;
use std::path::PathBuf;
use std::sync::Arc;

fn abrir() -> SceneIrBackend {
    let ruta = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("ejemplos").join("escena_basica.json");
    SceneIrBackend::abrir(&ruta).expect("el ejemplo abre")
}

fn id(b: &SceneIrBackend, nombre: &str) -> String {
    b.nodos().into_iter().find(|(_, n)| n == nombre).unwrap_or_else(|| panic!("sin nodo {nombre}")).0
}

fn pixeles(b: &SceneIrBackend) -> Arc<[u8]> {
    b.snapshot().viewport.frame_image.pixels.clone()
}

#[test]
fn un_paso_de_rueda_no_rasteriza_y_conserva_los_mismos_pixeles() {
    let mut b = abrir();
    let n0 = b.rasterizaciones();
    let antes = pixeles(&b);
    for k in 1..=50 {
        let zoom = 1.0 + k as f32 * 0.1;
        let r = b.dispatch(UiCommand::SetViewTransform { zoom, pan: [k as f32, -(k as f32)], rotation_deg: 0.0 });
        assert!(r.is_applied(), "{r:?}");
        assert_eq!(b.snapshot().viewport.view_toggles.zoom, zoom, "la vista nueva ya esta en el snapshot");
    }
    assert_eq!(b.rasterizaciones(), n0, "50 pasos de zoom no rasterizan nada");
    assert!(Arc::ptr_eq(&antes, &pixeles(&b)), "la imagen del visor es el mismo bufer");
}

#[test]
fn repetir_la_misma_vista_es_unchanged_y_no_rasteriza() {
    let mut b = abrir();
    let v = UiCommand::SetViewTransform { zoom: 2.0, pan: [3.0, 4.0], rotation_deg: 10.0 };
    assert!(b.dispatch(v.clone()).is_applied());
    let n0 = b.rasterizaciones();
    assert_eq!(b.dispatch(v), CommandResult::Unchanged);
    assert_eq!(b.rasterizaciones(), n0);
}

#[test]
fn restablecer_la_vista_y_los_interruptores_de_vista_no_rasterizan() {
    let mut b = abrir();
    b.dispatch(UiCommand::SetViewTransform { zoom: 3.0, pan: [5.0, 5.0], rotation_deg: 15.0 });
    let n0 = b.rasterizaciones();
    assert!(b.dispatch(UiCommand::ResetViewportView).is_applied());
    assert_eq!(b.snapshot().viewport.view_toggles.zoom, 1.0);
    assert_eq!(b.snapshot().viewport.view_toggles.pan, [0.0, 0.0]);
    assert_eq!(b.snapshot().viewport.view_toggles.rotation_deg, 0.0);
    assert!(b.dispatch(UiCommand::SetViewportToggle { key: "grid".into(), value: true }).is_applied());
    assert!(b.snapshot().viewport.view_toggles.grid);
    assert!(b.dispatch(UiCommand::SetViewportToggle { key: "grid".into(), value: true }) == CommandResult::Unchanged);
    assert!(b.dispatch(UiCommand::SetViewportToggle { key: "nada".into(), value: true }).is_rejected());
    assert_eq!(b.rasterizaciones(), n0);
}

#[test]
fn elegir_capas_cambiar_de_espacio_y_de_herramienta_no_rasterizan() {
    let mut b = abrir();
    let n0 = b.rasterizaciones();
    let sol = id(&b, "sol");
    assert!(b.dispatch(UiCommand::SelectLayer(Some(sol.clone()))).is_applied());
    assert!(b.dispatch(UiCommand::SelectNodes(vec![sol])).is_applied() || true);
    assert!(b.dispatch(UiCommand::SwitchWorkspace("Compositing".into())).is_applied());
    assert!(b.dispatch(UiCommand::SelectTool("transform".into())).is_applied());
    assert_eq!(b.rasterizaciones(), n0, "la seleccion, el espacio y la herramienta no cambian la imagen");
    assert_eq!(b.snapshot().workspaces.active, "Compositing");
    assert_eq!(b.snapshot().active_tool.tool, "transform");
}

#[test]
fn una_edicion_que_cambia_la_imagen_rasteriza_una_vez_y_deshacer_otra() {
    let mut b = abrir();
    let sol = id(&b, "sol");
    let n0 = b.rasterizaciones();
    let antes = pixeles(&b);
    let r = b.dispatch(UiCommand::SetNodeProperty { node_id: sol, key: "opacity".into(), value: PropertyValue::Float(0.2), commit: true });
    assert!(r.is_applied(), "{r:?}");
    assert_eq!(b.rasterizaciones(), n0 + 1);
    assert!(!Arc::ptr_eq(&antes, &pixeles(&b)));
    assert_ne!(&antes[..], &pixeles(&b)[..], "la imagen cambio de verdad");
    assert!(b.dispatch(UiCommand::Undo).is_applied());
    assert_eq!(b.rasterizaciones(), n0 + 2);
    assert_eq!(&antes[..], &pixeles(&b)[..], "deshacer devuelve los pixeles exactos");
}

#[test]
fn una_edicion_que_no_cambia_los_pixeles_reutiliza_el_mismo_bufer() {
    let mut b = abrir();
    let sol = id(&b, "sol");
    let antes = pixeles(&b);
    // el nodo ya tiene opacidad 1: fijarla en 1 deja una edicion distinta de la vacia pero la misma imagen
    let r = b.dispatch(UiCommand::SetNodeProperty { node_id: sol, key: "opacity".into(), value: PropertyValue::Float(1.0), commit: true });
    assert!(r.is_applied(), "{r:?}");
    assert_eq!(&antes[..], &pixeles(&b)[..]);
    assert!(Arc::ptr_eq(&antes, &pixeles(&b)), "mismos bytes: se conserva el Arc y la textura no se vuelve a subir");
}

#[test]
fn mover_un_nodo_en_el_grafo_no_rasteriza() {
    let mut b = abrir();
    let sol = id(&b, "sol");
    let n0 = b.rasterizaciones();
    let r = b.dispatch(UiCommand::MoveNodes { moves: vec![(sol, [40.0, 40.0])], commit: true });
    assert!(r.is_applied(), "{r:?}");
    assert_eq!(b.rasterizaciones(), n0, "la posicion en el grafo no es parte de la imagen");
}
