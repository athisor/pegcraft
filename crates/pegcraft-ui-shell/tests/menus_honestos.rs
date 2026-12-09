//! Menus, barras y atajos honestos (zona B del QA del 02-12): lo que el motor no admite sale deshabilitado y sin atajo en vez de
//! quedar habilitado y rechazarse. Se miden entradas del catalogo, comandos emitidos y estado, no textos que el componente escribe.

mod comun;

use comun::{cuenta, hay, Banco};
use egui::{Key, Modifiers};
use pegcraft_ui_contract::{CommandResult, StudioBackend, StudioSnapshot, UiCommand};
use pegcraft_ui_mock::MockBackend;
use pegcraft_ui_shell::catalogo::{self, Accion, Linea};
use std::cell::RefCell;
use std::rc::Rc;

const ACCIONES: [&str; 6] = ["file.new", "file.open", "file.save", "edit.cut", "edit.copy", "edit.paste"];

/// Un motor que admite las acciones personalizadas de archivo y edicion (el mock no admite ninguna).
struct Admite {
    dentro: MockBackend,
    recibidas: Rc<RefCell<Vec<String>>>,
}

impl StudioBackend for Admite {
    fn snapshot(&self) -> &StudioSnapshot {
        self.dentro.snapshot()
    }
    fn dispatch(&mut self, cmd: UiCommand) -> CommandResult {
        if let UiCommand::CustomAction(id) = &cmd {
            if ACCIONES.contains(&id.as_str()) {
                self.recibidas.borrow_mut().push(id.clone());
                return CommandResult::Applied;
            }
        }
        self.dentro.dispatch(cmd)
    }
    fn supports_custom_action(&self, id: &str) -> bool {
        ACCIONES.contains(&id)
    }
}

fn banco_admite() -> (Banco, Rc<RefCell<Vec<String>>>) {
    let recibidas = Rc::new(RefCell::new(Vec::new()));
    let mut b = Banco::con(Box::new(Admite { dentro: MockBackend::new(), recibidas: recibidas.clone() }));
    b.shell.st.barras = [true; 5];
    b.asentar(3);
    (b, recibidas)
}

fn entradas(nombre: &str, s: &StudioSnapshot, admitidas: &[&str]) -> Vec<catalogo::Entrada> {
    catalogo::menu_con(nombre, s, &[], admitidas).into_iter().filter_map(|l| if let Linea::Entrada(e) = l { Some(e) } else { None }).collect()
}

fn es_personalizada(e: &catalogo::Entrada) -> bool {
    matches!(&e.accion, Accion::Cmd(UiCommand::CustomAction(_)))
}

#[test]
fn el_menu_deshabilita_y_no_anuncia_atajo_para_lo_que_el_motor_no_admite() {
    let b = MockBackend::new();
    for m in ["Archivo", "Editar"] {
        let sin = entradas(m, b.snapshot(), &[]);
        let personalizadas: Vec<_> = sin.iter().filter(|e| es_personalizada(e)).collect();
        assert!(!personalizadas.is_empty(), "{m} debe traer entradas personalizadas");
        for e in &personalizadas {
            assert!(!e.habilitada, "{m}/{}: el motor no la admite y debe salir deshabilitada", e.etiqueta);
            assert_eq!(e.atajo, "", "{m}/{}: sin soporte no se anuncia atajo", e.etiqueta);
        }
        let con = entradas(m, b.snapshot(), &ACCIONES);
        for e in con.iter().filter(|e| es_personalizada(e)) {
            assert!(e.habilitada, "{m}/{}: el motor la admite", e.etiqueta);
        }
    }
}

#[test]
fn la_barra_de_herramientas_no_envia_acciones_que_el_motor_no_admite() {
    let mut b = Banco::nuevo();
    b.shell.st.barras = [true; 5];
    b.asentar(3);
    b.tomar();
    for nombre in ["Nuevo", "Abrir", "Guardar", "Cortar", "Copiar", "Pegar"] {
        b.clic_en(&format!("btn:{nombre}"));
    }
    assert_eq!(cuenta(&b.todos, "CustomAction"), 0, "ningun boton sin soporte debe emitir comando: {:?}", b.todos);
    assert!(b.shell.st.ultimo_rechazo.is_none(), "no hay rechazo que mostrar si no se envio nada");
}

#[test]
fn la_barra_envia_la_accion_cuando_el_motor_la_admite() {
    let (mut b, recibidas) = banco_admite();
    b.clic_en("btn:Guardar");
    b.clic_en("btn:Copiar");
    assert_eq!(*recibidas.borrow(), vec!["file.save".to_string(), "edit.copy".to_string()]);
}

#[test]
fn los_atajos_de_archivo_y_edicion_solo_actuan_si_el_motor_los_admite() {
    let mut b = Banco::nuevo();
    for k in [Key::N, Key::O, Key::S, Key::X, Key::C, Key::V] {
        b.tecla(k, Modifiers::COMMAND);
    }
    assert!(b.todos.is_empty(), "sin soporte los atajos no hacen nada ni se rechazan: {:?}", b.todos);
    let (mut b, recibidas) = banco_admite();
    for k in [Key::N, Key::O, Key::S, Key::X, Key::C, Key::V] {
        b.tecla(k, Modifiers::COMMAND);
    }
    assert_eq!(*recibidas.borrow(), ACCIONES.iter().map(|s| s.to_string()).collect::<Vec<_>>());
}

#[test]
fn ctrl_g_agrupa_la_seleccion_y_sin_seleccion_no_hace_nada() {
    let mut b = Banco::nuevo();
    b.tecla(Key::G, Modifiers::COMMAND);
    assert!(!hay(&b.todos, "WrapSelectionInGroup"), "sin seleccion no hay que agrupar");
    let id = b.snap().node_graph.nodes[0].id.clone();
    b.dispatch(UiCommand::SelectNodes(vec![id]));
    b.tomar();
    b.tecla(Key::G, Modifiers::COMMAND);
    assert!(hay(&b.todos, "WrapSelectionInGroup"), "Ctrl+G con seleccion debe agrupar: {:?}", b.todos);
}

#[test]
fn ctrl_q_cierra_la_ventana() {
    let mut b = Banco::nuevo();
    let antes = b.cierres;
    b.tecla(Key::Q, Modifiers::COMMAND);
    assert_eq!(b.cierres, antes + 1, "Ctrl+Q debe pedir el cierre de la ventana");
}

#[test]
fn insertar_clave_no_anuncia_la_i_porque_esa_tecla_es_entintar() {
    let b = MockBackend::new();
    for m in ["Insertar", "Animacion"] {
        let e = entradas(m, b.snapshot(), &[]);
        let clave = e.iter().find(|e| e.etiqueta == "Insertar clave").expect("entrada Insertar clave");
        assert_eq!(clave.atajo, "", "{m}: la tecla I selecciona Entintar, no inserta clave");
    }
    let mut b = Banco::nuevo();
    b.tecla(Key::I, Modifiers::NONE);
    assert!(b.todos.iter().any(|c| matches!(c, UiCommand::SelectTool(t) if t == "ink")), "I sigue siendo Entintar");
    assert!(!hay(&b.todos, "InsertKeyframe"));
}

#[test]
fn un_rechazo_persiste_unos_segundos_aunque_otras_acciones_no_cambien_nada() {
    let mut b = Banco::nuevo();
    b.shell.dispatch(UiCommand::CustomAction("file.save".into()));
    b.asentar(1);
    assert!(b.shell.st.ultimo_rechazo.is_some());
    // un segundo despues y con comandos que no cambian nada, sigue a la vista
    b.asentar(60);
    b.shell.dispatch(UiCommand::StepFrame(0));
    b.asentar(5);
    assert!(b.shell.st.ultimo_rechazo.is_some(), "el rechazo no debe desaparecer al segundo");
    // y no se queda para siempre
    b.asentar(60 * 10);
    assert!(b.shell.st.ultimo_rechazo.is_none(), "pasados unos segundos el rechazo se retira");
    assert!(b.shell.rechazos.iter().any(|a| a.contains("file.save")), "queda en el historial de rechazos: {:?}", b.shell.rechazos);
}
