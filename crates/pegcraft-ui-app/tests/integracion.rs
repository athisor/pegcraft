//! Paso 6.3: el shell dibujando un documento `scene_ir` real (backend `pegcraft-ui-ir`), sin ventana.

use egui::{Context, Event, Modifiers, PointerButton, Pos2, RawInput, Rect, Vec2};
use pegcraft_ui_contract::UiCommand;
use pegcraft_ui_ir::SceneIrBackend;
use pegcraft_ui_shell::estado::{rect_de, registrados};
use pegcraft_ui_shell::Shell;
use std::path::PathBuf;

fn ejemplo() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..").join("pegcraft-ui-ir").join("ejemplos").join("escena_basica.json")
}

struct Banco {
    ctx: Context,
    shell: Shell,
    t: f64,
    pos: Pos2,
}

impl Banco {
    fn nuevo() -> Banco {
        let b = SceneIrBackend::abrir(&ejemplo()).unwrap();
        let mut banco = Banco { ctx: Context::default(), shell: Shell::new(Box::new(b)), t: 0.0, pos: Pos2::ZERO };
        banco.cuadros(5, vec![]);
        banco
    }
    fn cuadros(&mut self, n: usize, mut ev: Vec<Event>) {
        for _ in 0..n {
            let mut raw = RawInput::default();
            raw.screen_rect = Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1600.0, 900.0)));
            self.t += 1.0 / 60.0;
            raw.time = Some(self.t);
            raw.events = std::mem::take(&mut ev);
            let shell = &mut self.shell;
            let mut out = self.ctx.run_ui(raw, |ui| shell.ui(ui));
            out.textures_delta.clear();
        }
    }
    fn clic(&mut self, p: Pos2) {
        self.pos = p;
        self.cuadros(2, vec![Event::PointerMoved(p)]);
        self.cuadros(1, vec![Event::PointerButton { pos: p, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE }]);
        self.cuadros(1, vec![Event::PointerButton { pos: p, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE }]);
        self.cuadros(2, vec![]);
    }
}

#[test]
fn el_shell_muestra_la_escena_abierta_y_sus_paneles() {
    let mut b = Banco::nuevo();
    assert_eq!(b.shell.snapshot().scene_meta.name, "escena_basica");
    assert_eq!(b.shell.snapshot().viewport.frame_image.width, 640);
    assert!(rect_de("lienzo_camara").is_some());
    let r = rect_de("lienzo_camara").unwrap();
    assert!(r.width() > 200.0 && r.height() > 100.0);
    // todos los espacios dibujan sin panico con este backend
    for w in ["Animating", "Compositing", "Hand-Drawn", "Scripting", "Default"] {
        b.shell.dispatch(UiCommand::SwitchWorkspace(w.into()));
        b.cuadros(5, vec![]);
        assert!(!registrados("panel:").is_empty(), "{w}");
    }
}

#[test]
fn un_clic_en_un_nodo_de_la_escena_lo_selecciona_y_muestra_sus_propiedades() {
    let mut b = Banco::nuevo();
    b.shell.dispatch(UiCommand::SwitchWorkspace("Compositing".into()));
    b.cuadros(6, vec![]);
    let sol = b.shell.snapshot().node_graph.nodes.iter().find(|n| n.name == "sol").unwrap().id.clone();
    let c = rect_de(&format!("nodo:{sol}")).expect("el nodo sol esta en el grafo").center();
    b.clic(c);
    assert_eq!(b.shell.snapshot().selection.selected_nodes, vec![sol.clone()]);
    let props = b.shell.snapshot().node_properties.clone().expect("propiedades");
    assert_eq!(props.title, "sol");
    // y el cambio de opacidad que sale del shell (misma via que el slider) cambia la imagen del visor
    let antes = b.shell.snapshot().viewport.frame_image.pixels.clone();
    b.shell.dispatch(UiCommand::SetNodeProperty { node_id: sol, key: "opacity".into(), value: pegcraft_ui_contract::PropertyValue::Float(0.2), commit: true });
    b.cuadros(3, vec![]);
    assert_ne!(b.shell.snapshot().viewport.frame_image.pixels, antes);
}
