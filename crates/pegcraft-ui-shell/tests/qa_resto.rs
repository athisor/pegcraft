//! Lo que quedaba del QA de uso del 02-12 (hallazgos 16 y 22): menus que no ofrecen lo que el motor rechazaria siempre y
//! selector de color que se adapta a un panel angosto. Se miden rectangulos registrados y comandos emitidos.

mod comun;

use comun::{hay, Banco};
use egui::{Key, Modifiers, PointerButton, Pos2, Rect};
use pegcraft_ui_contract::{panels, CommandResult, StudioBackend, StudioSnapshot, UiCommand};
use pegcraft_ui_ir::SceneIrBackend;
use pegcraft_ui_mock::MockBackend;
use pegcraft_ui_shell::catalogo::{self, Accion, Linea};
use pegcraft_ui_shell::estado::{rect_de, registrados};
use std::path::PathBuf;

const OPCIONALES: [&str; 2] = ["WrapSelectionInGroup", "CreateBackdropForSelection"];

/// Un motor que, como `scene_ir`, no agrupa ni crea fondos: lo anuncia con `supports_command`.
struct SinAgrupar(MockBackend);

impl StudioBackend for SinAgrupar {
    fn snapshot(&self) -> &StudioSnapshot {
        self.0.snapshot()
    }
    fn dispatch(&mut self, cmd: UiCommand) -> CommandResult {
        if OPCIONALES.contains(&cmd.variant_name()) {
            return CommandResult::Rejected("no se admite".into());
        }
        self.0.dispatch(cmd)
    }
    fn supports_command(&self, v: &str) -> bool {
        !OPCIONALES.contains(&v)
    }
}

fn banco_con(be: Box<dyn StudioBackend>) -> Banco {
    let mut b = Banco::con(be);
    b.asentar(3);
    b.dispatch(UiCommand::SwitchWorkspace("Compositing".into()));
    b.asentar(6);
    let id = b.snap().node_graph.nodes[0].id.clone();
    b.dispatch(UiCommand::SelectNodes(vec![id]));
    b.asentar(3);
    b.tomar();
    b
}

fn punto_vacio() -> Pos2 {
    let l = rect_de("lienzo_nodos").unwrap();
    let nodos: Vec<Rect> = registrados("nodo:").into_iter().map(|(_, r)| r.expand(40.0)).collect();
    for fx in [0.1, 0.3, 0.5, 0.7, 0.9] {
        for fy in [0.15, 0.4, 0.6, 0.85] {
            let p = Pos2::new(l.left() + l.width() * fx, l.top() + l.height() * fy);
            if !nodos.iter().any(|r| r.contains(p)) && rect_de("minimapa").map(|m| !m.expand(10.0).contains(p)).unwrap_or(true) {
                return p;
            }
        }
    }
    panic!("no hay un punto vacio en el lienzo");
}

fn entrada_insertar(s: &StudioSnapshot, admitidas: &[&str], etiqueta: &str) -> catalogo::Entrada {
    catalogo::menu_con("Insertar", s, &[], admitidas)
        .into_iter()
        .find_map(|l| if let Linea::Entrada(e) = l { (e.etiqueta == etiqueta).then_some(e) } else { None })
        .unwrap_or_else(|| panic!("el menu Insertar no trae `{etiqueta}`"))
}

#[test]
fn un_motor_que_no_agrupa_no_ve_agrupar_ni_crear_fondo_en_ningun_sitio() {
    let mut b = banco_con(Box::new(SinAgrupar(MockBackend::new())));
    // el atajo no envia el comando
    b.tecla(Key::G, Modifiers::COMMAND);
    assert!(!hay(&b.todos, "WrapSelectionInGroup"), "Ctrl+G no debe enviar lo que el motor no admite: {:?}", b.todos);
    // el menu del lienzo, con la seleccion hecha, no lo ofrece
    b.clic_con(punto_vacio(), PointerButton::Secondary, Modifiers::NONE);
    b.asentar(2);
    assert!(rect_de("menu:lienzo:mostrar_todo").is_some(), "el menu del lienzo debe estar abierto");
    assert!(rect_de("menu:lienzo:agrupar").is_none(), "el motor no agrupa: no se ofrece");
    assert!(rect_de("menu:lienzo:crear_fondo").is_none(), "el motor no crea fondos: no se ofrece");
    // el menu Insertar los muestra deshabilitados y sin atajo
    let s = b.snap().clone();
    let (a, f) = (entrada_insertar(&s, &[], "Agrupar seleccion"), entrada_insertar(&s, &[], "Crear fondo para la seleccion"));
    assert!(!a.habilitada && !f.habilitada, "Insertar debe deshabilitar lo que el motor no admite");
    assert_eq!(a.atajo, "", "sin soporte no se anuncia Ctrl+G");
    assert!(matches!(a.accion, Accion::Cmd(UiCommand::WrapSelectionInGroup)));
}

#[test]
fn un_motor_que_agrupa_lo_sigue_ofreciendo() {
    let mut b = banco_con(Box::new(MockBackend::new()));
    b.tecla(Key::G, Modifiers::COMMAND);
    assert!(hay(&b.todos, "WrapSelectionInGroup"), "con soporte Ctrl+G agrupa: {:?}", b.todos);
    b.clic_con(punto_vacio(), PointerButton::Secondary, Modifiers::NONE);
    b.asentar(2);
    // tras agrupar la seleccion puede haber cambiado: la prueba solo exige que el menu del lienzo siga abierto y coherente
    assert!(rect_de("menu:lienzo:mostrar_todo").is_some());
    let s = b.snap().clone();
    let a = entrada_insertar(&s, &OPCIONALES, "Agrupar seleccion");
    assert_eq!(a.atajo, "Ctrl+G");
    assert_eq!(a.habilitada, !s.selection.selected_nodes.is_empty());
}

#[test]
fn scene_ir_anuncia_que_no_agrupa_y_lo_demas_si() {
    let ruta = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../pegcraft-ui-ir/ejemplos/escena_basica.json");
    let mut ir = SceneIrBackend::abrir(&ruta).unwrap();
    for v in OPCIONALES {
        assert!(!ir.supports_command(v), "{v}: scene_ir lo rechaza siempre y debe decirlo");
    }
    assert!(ir.supports_command("SelectNodes"));
    assert!(ir.dispatch(UiCommand::WrapSelectionInGroup).is_rejected(), "el anuncio debe coincidir con lo que dispatch hace");
    assert!(ir.dispatch(UiCommand::CreateBackdropForSelection).is_rejected());
}

/// Un motor cuyo primer nodo es un grupo de nombre largo con insignia de hijos.
struct GrupoLargo {
    dentro: MockBackend,
    snap: StudioSnapshot,
}

impl GrupoLargo {
    fn nuevo() -> Self {
        let dentro = MockBackend::new();
        let mut snap = dentro.snapshot().clone();
        Self::editar(&mut snap);
        GrupoLargo { dentro, snap }
    }
    fn editar(s: &mut StudioSnapshot) {
        let n = &mut s.node_graph.nodes[0];
        n.name = "Top/Un_grupo_con_un_nombre_larguisimo_de_prueba".into();
        n.group_child_count = Some(12);
    }
}

impl StudioBackend for GrupoLargo {
    fn snapshot(&self) -> &StudioSnapshot {
        &self.snap
    }
    fn dispatch(&mut self, cmd: UiCommand) -> CommandResult {
        let r = self.dentro.dispatch(cmd);
        self.snap = self.dentro.snapshot().clone();
        Self::editar(&mut self.snap);
        r
    }
}

#[test]
fn el_nombre_de_una_tarjeta_no_pisa_la_insignia_de_hijos() {
    let mut b = Banco::con(Box::new(GrupoLargo::nuevo()));
    b.asentar(3);
    b.dispatch(UiCommand::SwitchWorkspace("Compositing".into()));
    b.asentar(6);
    let id = b.snap().node_graph.nodes[0].id.clone();
    let tarjeta = rect_de(&format!("nodo:{id}")).expect("tarjeta visible");
    let insignia = rect_de(&format!("nodo_insignia:{id}")).expect("insignia dibujada");
    let texto = rect_de(&format!("nodo_texto:{id}")).expect("nombre dibujado");
    assert!(texto.right() <= insignia.left() - 1.0, "el nombre {texto:?} pisa la insignia {insignia:?}");
    assert!(texto.left() >= tarjeta.left() + 36.0 && texto.right() <= tarjeta.right(), "el nombre {texto:?} se sale de la tarjeta {tarjeta:?}");
}

#[test]
fn el_selector_de_color_no_necesita_desplazarse_en_un_panel_angosto() {
    for (w, h) in [(1280.0, 720.0), (1600.0, 900.0), (1024.0, 700.0)] {
        let mut b = Banco::nuevo();
        b.con_tam(w, h);
        let pal = b.snap().palettes.clone();
        let sw = pal.swatches.first().expect("hay muestras").id.clone();
        b.dispatch(UiCommand::SelectSwatch { palette_id: pal.active_palette.clone(), swatch_id: sw });
        b.asentar(4);
        let panel = rect_de(&format!("panel:{}", panels::COLOUR)).expect("panel de color");
        let ventana = rect_de("selector_color").expect("selector dibujado");
        let contenido = rect_de("selector_color_contenido").expect("contenido del selector registrado");
        assert!(ventana.right() <= panel.right() + 0.5, "{w}x{h}: selector {ventana:?} desborda el panel {panel:?}");
        assert!(
            contenido.width() <= ventana.width() + 0.5,
            "{w}x{h}: el selector mide {:.0} px y solo dispone de {:.0}: se recorta (R, G, B) en vez de adaptarse",
            contenido.width(),
            ventana.width()
        );
    }
}
