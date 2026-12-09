//! Lo que el estudio le dice a la interfaz por el contrato: el estado de la sesion (`SessionState`), la oferta de recuperar la
//! sesion que dejo una caida (sin recuperarla sola), y la escena que no puede tener sesion por estar en una ubicacion protegida.
//!
//! Llama al Python de verdad sobre una escena SINTETICA generada en una carpeta temporal (igual que `guardado.rs`).

use pegcraft_ui_contract::{CommandResult, PropertyValue, StudioBackend, UiCommand};
use pegcraft_ui_ir::sesion::{self, OpcionesSesion};
use pegcraft_ui_ir::xstage::Horneador;
use pegcraft_ui_ir::SceneIrBackend;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};

fn raiz() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn python() -> String {
    std::env::var("PEGCRAFT_PYTHON").unwrap_or_else(|_| "python".into())
}

fn horneador() -> Horneador {
    Horneador { python: python(), raiz: Some(raiz()) }
}

struct Tmp(PathBuf);

static N: AtomicU32 = AtomicU32::new(0);

impl Tmp {
    fn nueva() -> Tmp {
        let n = N.fetch_add(1, Ordering::SeqCst);
        let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
        let d = std::env::temp_dir().join(format!("pegcraft_estudio_{}_{n}_{nanos}", std::process::id()));
        std::fs::create_dir(&d).unwrap();
        let ok = std::process::Command::new(python()).arg("-I").arg(raiz().join("ejemplos/escena_minima/generar.py")).arg("--variante").arg(d.join("escena")).output().unwrap();
        assert!(ok.status.success(), "no se pudo generar la escena sintetica: {}", String::from_utf8_lossy(&ok.stderr));
        Tmp(d)
    }
    fn xstage(&self) -> PathBuf {
        self.0.join("escena").join("escena.xstage")
    }
    fn contenedor(&self) -> Vec<String> {
        let mut v: Vec<String> = std::fs::read_dir(&self.0).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect();
        v.sort();
        v
    }
    /// Opciones que no leen ningun archivo de configuracion real del usuario.
    fn op(&self) -> OpcionesSesion {
        OpcionesSesion { config: Some(self.0.join("sin_configuracion")), ..Default::default() }
    }
}

impl Drop for Tmp {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn pos(b: &SceneIrBackend, id: &str) -> String {
    b.nodos().into_iter().find(|(_, n)| n == id).unwrap_or_else(|| panic!("no hay un nodo {id}")).0
}

fn poner_opacidad(b: &mut SceneIrBackend, id: &str, v: f64) {
    let p = pos(b, id);
    let r = b.dispatch(UiCommand::SetNodeProperty { node_id: p, key: "opacity".into(), value: PropertyValue::Float(v), commit: true });
    assert!(r.is_applied(), "{r:?}");
}

fn opacidad(b: &mut SceneIrBackend, id: &str) -> f64 {
    let p = pos(b, id);
    b.dispatch(UiCommand::SelectNodes(vec![p]));
    let np = b.snapshot().node_properties.as_ref().expect("propiedades");
    np.sections.iter().flat_map(|s| s.controls.iter()).find_map(|c| if c.key == "opacity" { if let PropertyValue::Float(v) = c.value { Some(v) } else { None } } else { None }).expect("opacidad")
}

#[test]
fn el_estado_de_la_sesion_sigue_las_ediciones_el_guardado_y_el_deshacer() {
    let t = Tmp::nueva();
    let mut b = SceneIrBackend::abrir_estudio(&t.xstage(), 1, horneador(), &t.op()).expect("abre");
    let s = b.snapshot().session.clone();
    assert!(s.active && !s.dirty && s.version == 0 && s.recovery.is_none() && s.rejected.is_none(), "{s:?}");
    assert_eq!(s.location, "escena.sesion-0001");
    assert!(!s.location.contains('/') && !s.location.contains('\\'), "el nombre de la carpeta, no una ruta: {}", s.location);
    assert!(!b.snapshot().undo_state.can_undo);
    // editar ensucia
    poner_opacidad(&mut b, "Top/Cuadrado", 0.4);
    assert!(b.snapshot().session.dirty);
    assert!(b.snapshot().undo_state.can_undo && b.snapshot().undo_state.undo_depth == 1);
    // guardar limpia y numera la version
    assert!(b.dispatch(UiCommand::CustomAction("file.save".into())).is_applied());
    let s = &b.snapshot().session;
    assert!(!s.dirty && s.version == 1, "{s:?}");
    // deshacer vuelve a ensuciar (la sesion guardada tenia la edicion); rehacer, a dejarla limpia
    assert!(b.dispatch(UiCommand::Undo).is_applied());
    assert!(b.snapshot().session.dirty);
    assert!(b.snapshot().undo_state.can_redo);
    assert!(b.dispatch(UiCommand::Redo).is_applied());
    assert!(!b.snapshot().session.dirty, "volver al estado guardado es no tener cambios");
    // guardar sin cambios no crea una version
    assert_eq!(b.dispatch(UiCommand::CustomAction("file.save".into())), CommandResult::Unchanged);
    assert_eq!(b.snapshot().session.version, 1);
}

#[test]
fn una_caida_se_ofrece_para_recuperar_y_no_se_recupera_sola() {
    let t = Tmp::nueva();
    let mut b = SceneIrBackend::abrir_estudio(&t.xstage(), 1, horneador(), &t.op()).expect("abre");
    let orfana = b.carpeta_de_sesion().unwrap().to_path_buf();
    poner_opacidad(&mut b, "Top/Cuadrado", 0.4);
    poner_opacidad(&mut b, "Top/Triangulo", 0.25);
    b.esperar_diario();
    b.simular_caida();
    sesion::marcar_bloqueo_de(&orfana, 0).unwrap();

    // al volver a abrir: se OFRECE, el estado es el de una sesion nueva y limpia
    let mut b = SceneIrBackend::abrir_estudio(&t.xstage(), 1, horneador(), &t.op()).expect("abre");
    let s = b.snapshot().session.clone();
    let oferta = s.recovery.clone().expect("hay una oferta de recuperacion");
    assert_eq!(oferta.steps, 2);
    assert_eq!(oferta.location, orfana.file_name().unwrap().to_string_lossy());
    assert_ne!(s.location, oferta.location, "la sesion activa es una nueva, no la huerfana");
    assert!(!s.dirty);
    assert!((opacidad(&mut b, "Top/Cuadrado") - 1.0).abs() < 1e-9, "no se recupero sola");
    assert!(orfana.exists(), "la huerfana sigue en disco hasta que el usuario decida");

    // recuperar: las ediciones vuelven, la sesion nueva vacia se borra, queda la huerfana como sesion
    assert!(b.dispatch(UiCommand::RecoverSession).is_applied());
    assert!((opacidad(&mut b, "Top/Cuadrado") - 0.4).abs() < 1e-9);
    assert!((opacidad(&mut b, "Top/Triangulo") - 0.25).abs() < 1e-9);
    let s = &b.snapshot().session;
    assert!(s.recovery.is_none() && s.dirty && s.active, "{s:?}");
    assert_eq!(s.location, orfana.file_name().unwrap().to_string_lossy());
    assert_eq!(t.contenedor(), vec!["escena".to_string(), orfana.file_name().unwrap().to_string_lossy().into_owned()], "la sesion vacia de esta apertura no queda");
    // ya no hay nada que recuperar
    assert!(b.dispatch(UiCommand::RecoverSession).is_rejected());
}

#[test]
fn descartar_la_caida_borra_la_sesion_y_sigue_con_la_nueva() {
    let t = Tmp::nueva();
    let mut b = SceneIrBackend::abrir_estudio(&t.xstage(), 1, horneador(), &t.op()).expect("abre");
    let orfana = b.carpeta_de_sesion().unwrap().to_path_buf();
    poner_opacidad(&mut b, "Top/Cuadrado", 0.4);
    b.esperar_diario();
    b.simular_caida();
    sesion::marcar_bloqueo_de(&orfana, 0).unwrap();

    let mut b = SceneIrBackend::abrir_estudio(&t.xstage(), 1, horneador(), &t.op()).expect("abre");
    assert!(b.snapshot().session.recovery.is_some());
    assert!(b.dispatch(UiCommand::DiscardRecovery).is_applied());
    assert!(b.snapshot().session.recovery.is_none());
    assert!(!orfana.exists(), "las sesiones descartadas se borran");
    assert!(b.snapshot().session.active, "la sesion nueva sigue");
    assert!((opacidad(&mut b, "Top/Cuadrado") - 1.0).abs() < 1e-9);
    assert!(b.dispatch(UiCommand::DiscardRecovery).is_rejected(), "ya no hay nada que descartar");
}

#[test]
fn no_se_recupera_encima_de_cambios_sin_guardar() {
    let t = Tmp::nueva();
    let mut b = SceneIrBackend::abrir_estudio(&t.xstage(), 1, horneador(), &t.op()).expect("abre");
    let orfana = b.carpeta_de_sesion().unwrap().to_path_buf();
    poner_opacidad(&mut b, "Top/Cuadrado", 0.4);
    b.esperar_diario();
    b.simular_caida();
    sesion::marcar_bloqueo_de(&orfana, 0).unwrap();
    let mut b = SceneIrBackend::abrir_estudio(&t.xstage(), 1, horneador(), &t.op()).expect("abre");
    poner_opacidad(&mut b, "Top/Triangulo", 0.1);
    match b.dispatch(UiCommand::RecoverSession) {
        CommandResult::Rejected(m) => assert!(m.contains("cambios"), "{m}"),
        otro => panic!("debia rechazarse: {otro:?}"),
    }
    assert!((opacidad(&mut b, "Top/Triangulo") - 0.1).abs() < 1e-9, "el trabajo de ahora no se pierde");
    assert!(orfana.exists());
}

#[test]
fn una_escena_en_ubicacion_protegida_se_abre_sin_sesion_con_el_motivo_y_sin_escribir_nada() {
    let t = Tmp::nueva();
    let antes = t.contenedor();
    let op = OpcionesSesion { protegidas: vec![t.0.clone()], ..t.op() };
    let mut b = SceneIrBackend::abrir_estudio(&t.xstage(), 1, horneador(), &op).expect("la escena se abre para verla");
    let s = b.snapshot().session.clone();
    assert!(!s.active && s.recovery.is_none(), "{s:?}");
    let motivo = s.rejected.expect("el motivo para que el shell lo muestre");
    assert!(motivo.contains("protegida") && motivo.contains("otra ubicacion"), "{motivo}");
    assert!(!b.supports_custom_action("file.save"), "sin sesion no hay Guardar");
    assert!(b.dispatch(UiCommand::CustomAction("file.save".into())).is_rejected());
    // se puede ver y editar en memoria, pero nada llega a disco
    poner_opacidad(&mut b, "Top/Cuadrado", 0.4);
    assert!(!b.snapshot().session.active);
    assert_eq!(t.contenedor(), antes, "no se escribio nada en la ubicacion protegida");
}
