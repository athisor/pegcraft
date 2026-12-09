//! Guardado en el shell (G7): marca de «sin guardar» en el titulo y la barra, dialogo al cerrar con cambios (Guardar / Descartar /
//! Cancelar), dialogo de recuperacion tras una caida (Recuperar / Descartar) en vez de recuperar sin preguntar, el motivo de una
//! escena sin sesion, y Deshacer / Rehacer segun `UndoState`. Sin ventana: el banco ejecuta el shell cuadro a cuadro.
//!
//! El backend es un doble que cumple el contrato (no el mock con sesion: el mock no tiene sesion en disco).

mod comun;

use comun::{hay, Banco};
use pegcraft_ui_contract::{CommandResult, RecoveryOffer, StudioBackend, StudioSnapshot, UiCommand};
use pegcraft_ui_mock::MockBackend;
use pegcraft_ui_shell::catalogo::{self, Linea};
use pegcraft_ui_shell::estado::{rect_de, registrados};

/// Un motor con sesion: `test.ensuciar` simula una edicion; Guardar la limpia (o falla si `guardar_falla`).
struct Sesionado {
    snap: StudioSnapshot,
    guardar_falla: bool,
    recibidos: std::rc::Rc<std::cell::RefCell<Vec<UiCommand>>>,
}

impl Sesionado {
    fn nuevo(f: impl FnOnce(&mut StudioSnapshot)) -> (Box<dyn StudioBackend>, std::rc::Rc<std::cell::RefCell<Vec<UiCommand>>>) {
        Self::con(false, f)
    }
    fn con(guardar_falla: bool, f: impl FnOnce(&mut StudioSnapshot)) -> (Box<dyn StudioBackend>, std::rc::Rc<std::cell::RefCell<Vec<UiCommand>>>) {
        let mut snap = MockBackend::new().snapshot().clone();
        snap.scene_meta.name = "escena".into();
        snap.session.active = true;
        snap.session.location = "escena.sesion-0001".into();
        f(&mut snap);
        let recibidos = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
        (Box::new(Sesionado { snap, guardar_falla, recibidos: recibidos.clone() }), recibidos)
    }
}

impl StudioBackend for Sesionado {
    fn snapshot(&self) -> &StudioSnapshot {
        &self.snap
    }
    fn dispatch(&mut self, cmd: UiCommand) -> CommandResult {
        self.recibidos.borrow_mut().push(cmd.clone());
        match cmd {
            UiCommand::CustomAction(a) if a == "test.ensuciar" => {
                self.snap.session.dirty = true;
                CommandResult::Applied
            }
            UiCommand::CustomAction(a) if a == "file.save" => {
                if self.guardar_falla {
                    return CommandResult::Rejected("no se pudo guardar: disco lleno".into());
                }
                self.snap.session.dirty = false;
                self.snap.session.version += 1;
                CommandResult::Applied
            }
            UiCommand::RecoverSession => {
                self.snap.session.recovery = None;
                self.snap.session.dirty = true;
                CommandResult::Applied
            }
            UiCommand::DiscardRecovery => {
                self.snap.session.recovery = None;
                CommandResult::Applied
            }
            _ => CommandResult::Unchanged,
        }
    }
    fn supports_custom_action(&self, id: &str) -> bool {
        id == "file.save" && self.snap.session.active
    }
}

fn guardados(r: &std::rc::Rc<std::cell::RefCell<Vec<UiCommand>>>) -> usize {
    r.borrow().iter().filter(|c| matches!(c, UiCommand::CustomAction(a) if a == "file.save")).count()
}

fn ensuciar(b: &mut Banco) {
    b.dispatch(UiCommand::CustomAction("test.ensuciar".into()));
    b.asentar(2);
}

// ---------------------------------------------------------------- marca de sucio

#[test]
fn el_titulo_de_la_ventana_marca_lo_que_no_se_ha_guardado() {
    let (be, _) = Sesionado::nuevo(|_| {});
    let mut b = Banco::con(be);
    assert_eq!(b.titulos.last().map(String::as_str), Some("escena - pegcraft estudio"), "{:?}", b.titulos);
    let n = b.titulos.len();
    b.asentar(10);
    assert_eq!(b.titulos.len(), n, "el titulo solo se pide cuando cambia, no en cada cuadro");
    ensuciar(&mut b);
    assert_eq!(b.titulos.last().map(String::as_str), Some("escena* - pegcraft estudio"), "{:?}", b.titulos);
    assert_eq!(b.shell.titulo(), "escena* - pegcraft estudio");
    b.dispatch(UiCommand::CustomAction("file.save".into()));
    assert_eq!(b.titulos.last().map(String::as_str), Some("escena - pegcraft estudio"), "guardar quita la marca");
}

#[test]
fn la_barra_de_estado_dice_la_sesion_su_version_y_si_hay_cambios() {
    let (be, _) = Sesionado::nuevo(|s| s.session.version = 2);
    let mut b = Banco::con(be);
    let t = b.shell.texto_de_sesion();
    assert!(t.contains("escena.sesion-0001") && t.contains("v2") && !t.contains("sin guardar"), "{t}");
    assert!(rect_de("barra:sesion").is_some_and(|r| r.width() > 20.0), "la barra de estado lo muestra");
    ensuciar(&mut b);
    let t = b.shell.texto_de_sesion();
    assert!(t.contains("sin guardar"), "{t}");
}

#[test]
fn una_escena_sin_sesion_muestra_el_motivo_en_la_barra_y_no_solo_unos_segundos() {
    let motivo = "la escena esta en una ubicacion protegida: no se crea la sesion ahi; indique otra ubicacion";
    let (be, _) = Sesionado::nuevo(|s| {
        s.session.active = false;
        s.session.location.clear();
        s.session.rejected = Some(motivo.into());
    });
    let mut b = Banco::con(be);
    b.asentar(900); // 15 segundos simulados: el rechazo de un comando ya se habria retirado
    let t = b.shell.texto_de_sesion();
    assert!(t.contains("protegida"), "{t}");
    assert!(rect_de("barra:sesion").is_some(), "sigue en la barra");
    // sin sesion no hay Guardar ni marca de sucio
    assert!(!b.shell.titulo().contains('*'));
    let es = catalogo::menu_con("Archivo", b.snap(), &[], &[]).into_iter().filter_map(|l| if let Linea::Entrada(e) = l { Some(e) } else { None }).find(|e| e.etiqueta == "Guardar").expect("el menu tiene Guardar");
    assert!(!es.habilitada, "sin sesion Guardar esta deshabilitado");
}

// ---------------------------------------------------------------- cerrar con cambios

fn boton(b: &Banco, nombre: &str) -> egui::Pos2 {
    b.centro(&format!("dlg:{nombre}"))
}

#[test]
fn cerrar_con_cambios_pregunta_y_no_cierra_hasta_que_se_decide() {
    let (be, rec) = Sesionado::nuevo(|_| {});
    let mut b = Banco::con(be);
    ensuciar(&mut b);
    b.pedir_cierre();
    b.asentar(3);
    assert_eq!(b.cancelaciones, 1, "el cierre del sistema se cancela para preguntar");
    assert_eq!(b.cierres, 0);
    assert_eq!(b.shell.dialogo(), Some("cerrar"));
    for n in ["Guardar", "Descartar", "Cancelar"] {
        assert!(rect_de(&format!("dlg:{n}")).is_some(), "falta el boton {n}: {:?}", registrados("dlg:"));
    }
    // Cancelar: sigue abierto, nada se guarda ni se cierra
    let c = boton(&b, "Cancelar");
    b.clic(c);
    assert_eq!(b.shell.dialogo(), None);
    assert_eq!((b.cierres, guardados(&rec)), (0, 0));
    assert!(b.snap().session.dirty, "los cambios siguen ahi");
}

#[test]
fn descartar_cierra_sin_guardar() {
    let (be, rec) = Sesionado::nuevo(|_| {});
    let mut b = Banco::con(be);
    ensuciar(&mut b);
    b.pedir_cierre();
    b.asentar(3);
    let c = boton(&b, "Descartar");
    b.clic(c);
    b.asentar(2);
    assert_eq!(b.cierres, 1, "se cierra");
    assert_eq!(guardados(&rec), 0, "sin guardar nada: cerrar sin guardar descarta");
}

#[test]
fn guardar_y_cerrar_guarda_una_version_y_luego_cierra() {
    let (be, rec) = Sesionado::nuevo(|_| {});
    let mut b = Banco::con(be);
    ensuciar(&mut b);
    b.pedir_cierre();
    b.asentar(3);
    let c = boton(&b, "Guardar");
    b.clic(c);
    b.asentar(2);
    assert_eq!(guardados(&rec), 1);
    assert!(!b.snap().session.dirty && b.snap().session.version == 1);
    assert_eq!(b.cierres, 1);
}

#[test]
fn si_guardar_falla_no_se_cierra_y_se_dice_por_que() {
    let (be, rec) = Sesionado::con(true, |_| {});
    let mut b = Banco::con(be);
    ensuciar(&mut b);
    b.pedir_cierre();
    b.asentar(3);
    let c = boton(&b, "Guardar");
    b.clic(c);
    b.asentar(2);
    assert_eq!(guardados(&rec), 1, "se intento");
    assert_eq!(b.cierres, 0, "no se cierra con el trabajo sin guardar");
    assert_eq!(b.shell.dialogo(), Some("cerrar"), "el dialogo sigue para decidir otra cosa");
    assert!(b.shell.rechazos.iter().any(|r| r.contains("disco lleno")), "{:?}", b.shell.rechazos);
}

#[test]
fn salir_del_menu_con_cambios_pregunta_igual_que_la_x() {
    let (be, _) = Sesionado::nuevo(|_| {});
    let mut b = Banco::con(be);
    ensuciar(&mut b);
    b.shell.st.salir = true;
    b.asentar(3);
    assert_eq!(b.cierres, 0);
    assert_eq!(b.shell.dialogo(), Some("cerrar"));
}

#[test]
fn sin_cambios_cerrar_no_pregunta() {
    let (be, _) = Sesionado::nuevo(|_| {});
    let mut b = Banco::con(be);
    b.pedir_cierre();
    b.asentar(2);
    assert_eq!((b.cancelaciones, b.shell.dialogo()), (0, None), "el cierre del sistema sigue su curso");
    b.shell.st.salir = true;
    b.asentar(2);
    assert_eq!(b.cierres, 1, "Salir del menu cierra sin preguntar");
}

#[test]
fn un_motor_sin_sesion_cierra_sin_preguntar() {
    let mut b = Banco::nuevo(); // el mock: sin sesion en disco
    b.shell.st.salir = true;
    b.asentar(2);
    assert_eq!((b.cierres, b.shell.dialogo()), (1, None));
}

// ---------------------------------------------------------------- recuperar tras una caida

fn con_oferta() -> (Banco, std::rc::Rc<std::cell::RefCell<Vec<UiCommand>>>) {
    let (be, rec) = Sesionado::nuevo(|s| s.session.recovery = Some(RecoveryOffer { location: "escena.sesion-0007".into(), steps: 12 }));
    (Banco::con(be), rec)
}

#[test]
fn tras_una_caida_se_pregunta_antes_de_recuperar_y_no_se_manda_nada_solo() {
    let (mut b, rec) = con_oferta();
    b.asentar(5);
    assert_eq!(b.shell.dialogo(), Some("recuperar"));
    assert!(rect_de("dlg:Recuperar").is_some() && rect_de("dlg:Descartar").is_some(), "{:?}", registrados("dlg:"));
    assert!(rec.borrow().iter().all(|c| !matches!(c, UiCommand::RecoverSession | UiCommand::DiscardRecovery)), "no recupera sin preguntar");
    let t = b.shell.texto_del_dialogo().expect("texto");
    assert!(t.contains("12") && t.contains("escena.sesion-0007"), "dice cuantos pasos y de que sesion: {t}");
}

#[test]
fn recuperar_manda_el_comando_y_cierra_el_dialogo() {
    let (mut b, rec) = con_oferta();
    b.asentar(3);
    let c = boton(&b, "Recuperar");
    b.clic(c);
    b.asentar(2);
    assert!(rec.borrow().iter().any(|c| matches!(c, UiCommand::RecoverSession)));
    assert_eq!(b.shell.dialogo(), None);
    assert!(b.snap().session.dirty, "lo recuperado esta sin guardar");
}

#[test]
fn descartar_la_recuperacion_manda_el_comando() {
    let (mut b, rec) = con_oferta();
    b.asentar(3);
    let c = boton(&b, "Descartar");
    b.clic(c);
    b.asentar(2);
    assert!(rec.borrow().iter().any(|c| matches!(c, UiCommand::DiscardRecovery)));
    assert!(!rec.borrow().iter().any(|c| matches!(c, UiCommand::RecoverSession)));
    assert_eq!(b.shell.dialogo(), None);
}

#[test]
fn mientras_se_pregunta_lo_de_abajo_no_responde() {
    let (mut b, rec) = con_oferta();
    b.asentar(3);
    // el boton Guardar de la barra esta debajo del dialogo: el clic no debe llegar
    let g = b.centro("btn:Guardar");
    b.clic(g);
    b.asentar(2);
    assert_eq!(guardados(&rec), 0);
    assert!(!hay(&b.tomar(), "CustomAction") || guardados(&rec) == 0);
}

// ---------------------------------------------------------------- deshacer y rehacer segun UndoState

fn entrada(s: &StudioSnapshot, nombre: &str) -> catalogo::Entrada {
    catalogo::menu_con("Editar", s, &[], &[]).into_iter().filter_map(|l| if let Linea::Entrada(e) = l { Some(e) } else { None }).find(|e| e.etiqueta == nombre).unwrap_or_else(|| panic!("el menu Editar no tiene {nombre}"))
}

#[test]
fn deshacer_y_rehacer_del_menu_siguen_al_estado_de_deshacer() {
    let mut s = MockBackend::new().snapshot().clone();
    s.undo_state.can_undo = false;
    s.undo_state.can_redo = false;
    assert!(!entrada(&s, "Deshacer").habilitada && !entrada(&s, "Rehacer").habilitada);
    s.undo_state.can_undo = true;
    s.undo_state.undo_depth = 3;
    assert!(entrada(&s, "Deshacer").habilitada && !entrada(&s, "Rehacer").habilitada);
    s.undo_state.can_redo = true;
    assert!(entrada(&s, "Rehacer").habilitada);
}

#[test]
fn los_botones_de_deshacer_y_rehacer_de_la_barra_solo_envian_si_hay_algo() {
    let (be, rec) = Sesionado::nuevo(|s| {
        s.undo_state.can_undo = false;
        s.undo_state.can_redo = false;
    });
    let mut b = Banco::con(be);
    let (u, r) = (b.centro(&registrados("btn:Deshacer")[0].0), b.centro(&registrados("btn:Rehacer")[0].0));
    b.clic(u);
    b.clic(r);
    assert!(rec.borrow().iter().all(|c| !matches!(c, UiCommand::Undo | UiCommand::Redo)), "deshabilitados: no envian");
    // con algo que deshacer, el boton envia Undo
    let (be, rec) = Sesionado::nuevo(|s| {
        s.undo_state.can_undo = true;
        s.undo_state.undo_label = Some("Opacidad".into());
        s.undo_state.undo_depth = 1;
    });
    let mut b = Banco::con(be);
    let u = b.centro(&registrados("btn:Deshacer")[0].0);
    b.clic(u);
    assert!(rec.borrow().iter().any(|c| matches!(c, UiCommand::Undo)));
}
