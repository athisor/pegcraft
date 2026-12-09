//! Banco de pruebas sin ventana: ejecuta el shell cuadro a cuadro con `Context::run_ui` y le inyecta eventos de egui.
#![allow(dead_code)]

use egui::{Context, Event, Key, Modifiers, PointerButton, Pos2, RawInput, Rect, Vec2};
use pegcraft_ui_contract::{StudioBackend, UiCommand};
use pegcraft_ui_mock::MockBackend;
use pegcraft_ui_shell::estado::{rect_de, registrados};
use pegcraft_ui_shell::Shell;

pub struct Banco {
    pub ctx: Context,
    pub shell: Shell,
    pub t: f64,
    pub todos: Vec<UiCommand>,
    pub pos: Pos2,
    pub mods: Modifiers,
    /// Cuantas veces la interfaz pidio cerrar la ventana.
    pub cierres: usize,
    mods_enviados: Modifiers,
    /// Tamano de la ventana simulada (1600x900 por omision).
    pub tam: Vec2,
    /// Lo que la interfaz pidio esperar hasta el proximo repintado en el ultimo cuadro (`Duration::MAX` si no pidio nada).
    pub ultimo_repinte: std::time::Duration,
    /// Titulos de ventana que la interfaz pidio (`ViewportCommand::Title`), en orden.
    pub titulos: Vec<String>,
    /// Cuantas veces la interfaz cancelo un cierre pedido por el sistema (`ViewportCommand::CancelClose`).
    pub cancelaciones: usize,
    /// El proximo cuadro lleva un pedido de cierre de la ventana (la X o Alt+F4).
    cierre_pedido: bool,
}

impl Banco {
    pub fn nuevo() -> Banco {
        Banco::con(Box::new(MockBackend::new()))
    }

    pub fn con(b: Box<dyn StudioBackend>) -> Banco {
        let mut banco = Banco { ctx: Context::default(), shell: Shell::new(b), t: 0.0, todos: Vec::new(), pos: Pos2::ZERO, mods: Modifiers::NONE, cierres: 0, mods_enviados: Modifiers::NONE, tam: Vec2::new(1600.0, 900.0), ultimo_repinte: std::time::Duration::MAX, titulos: Vec::new(), cancelaciones: 0, cierre_pedido: false };
        banco.asentar(4);
        banco
    }

    /// El sistema pide cerrar la ventana (la X): el proximo cuadro lo recibe como `ViewportEvent::Close`.
    pub fn pedir_cierre(&mut self) {
        self.cierre_pedido = true;
        self.asentar(1);
    }

    /// Cambia el tamano de la ventana simulada y deja que la interfaz se acomode.
    pub fn con_tam(&mut self, ancho: f32, alto: f32) {
        self.tam = Vec2::new(ancho, alto);
        self.asentar(4);
    }

    pub fn cuadro(&mut self, eventos: Vec<Event>) {
        let mut raw = RawInput::default();
        raw.screen_rect = Some(Rect::from_min_size(Pos2::ZERO, self.tam));
        self.t += 1.0 / 60.0;
        raw.time = Some(self.t);
        raw.events = eventos;
        if self.mods != self.mods_enviados {
            raw.events.insert(0, Event::ModifiersChanged(self.mods));
            self.mods_enviados = self.mods;
        }
        if std::mem::take(&mut self.cierre_pedido) {
            raw.viewports.entry(raw.viewport_id).or_default().events.push(egui::ViewportEvent::Close);
        }
        let shell = &mut self.shell;
        let mut salida = self.ctx.run_ui(raw, |ui| shell.ui(ui));
        self.cierres += salida.viewport_output.values().flat_map(|v| v.commands.iter()).filter(|c| matches!(c, egui::ViewportCommand::Close)).count();
        self.cancelaciones += salida.viewport_output.values().flat_map(|v| v.commands.iter()).filter(|c| matches!(c, egui::ViewportCommand::CancelClose)).count();
        self.titulos.extend(salida.viewport_output.values().flat_map(|v| v.commands.iter()).filter_map(|c| if let egui::ViewportCommand::Title(t) = c { Some(t.clone()) } else { None }));
        self.ultimo_repinte = salida.viewport_output.values().map(|v| v.repaint_delay).min().unwrap_or(std::time::Duration::MAX);
        salida.textures_delta.clear();
        self.todos.extend(self.shell.enviados.iter().cloned());
    }

    pub fn asentar(&mut self, n: usize) {
        for _ in 0..n {
            self.cuadro(vec![]);
        }
    }

    pub fn tomar(&mut self) -> Vec<UiCommand> {
        std::mem::take(&mut self.todos)
    }

    pub fn mover(&mut self, p: Pos2) {
        self.pos = p;
        self.cuadro(vec![Event::PointerMoved(p)]);
    }

    fn boton(&mut self, pressed: bool, b: PointerButton, mods: Modifiers) {
        self.mods = mods;
        self.cuadro(vec![Event::PointerButton { pos: self.pos, button: b, pressed, modifiers: mods }]);
    }

    pub fn clic(&mut self, p: Pos2) {
        self.clic_con(p, PointerButton::Primary, Modifiers::NONE);
    }

    pub fn clic_con(&mut self, p: Pos2, b: PointerButton, mods: Modifiers) {
        self.mover(p);
        self.asentar(1);
        self.boton(true, b, mods);
        self.boton(false, b, mods);
        self.mods = Modifiers::NONE;
        self.asentar(1);
    }

    pub fn doble_clic(&mut self, p: Pos2) {
        self.clic(p);
        self.mover(p);
        self.boton(true, PointerButton::Primary, Modifiers::NONE);
        self.boton(false, PointerButton::Primary, Modifiers::NONE);
        self.asentar(1);
    }

    /// Arrastra con el boton primario desde `a` hasta `b` en `pasos` movimientos.
    pub fn arrastrar(&mut self, a: Pos2, b: Pos2, pasos: usize) {
        self.arrastrar_con(a, b, pasos, Modifiers::NONE);
    }

    pub fn arrastrar_con(&mut self, a: Pos2, b: Pos2, pasos: usize, mods: Modifiers) {
        self.mover(a);
        self.asentar(1);
        self.boton(true, PointerButton::Primary, mods);
        for k in 1..=pasos {
            let p = a + (b - a) * (k as f32 / pasos as f32);
            self.mover(p);
        }
        self.boton(false, PointerButton::Primary, mods);
        self.mods = Modifiers::NONE;
        self.asentar(2);
    }

    pub fn tecla(&mut self, k: Key, mods: Modifiers) {
        self.mods = mods;
        self.cuadro(vec![Event::Key { key: k, physical_key: Some(k), pressed: true, repeat: false, modifiers: mods }]);
        self.cuadro(vec![Event::Key { key: k, physical_key: Some(k), pressed: false, repeat: false, modifiers: mods }]);
        self.mods = Modifiers::NONE;
        self.asentar(1);
    }

    pub fn centro(&self, nombre: &str) -> Pos2 {
        rect_de(nombre).unwrap_or_else(|| panic!("no hay elemento registrado '{nombre}'; hay: {:?}", registrados("").iter().map(|(n, _)| n.clone()).collect::<Vec<_>>())).center()
    }

    pub fn clic_en(&mut self, nombre: &str) {
        let c = self.centro(nombre);
        self.clic(c);
    }

    pub fn snap(&self) -> &pegcraft_ui_contract::StudioSnapshot {
        self.shell.snapshot()
    }

    pub fn dispatch(&mut self, c: UiCommand) {
        self.shell.dispatch(c);
        self.asentar(2);
    }
}

pub fn hay(cmds: &[UiCommand], nombre: &str) -> bool {
    cmds.iter().any(|c| c.variant_name() == nombre)
}

pub fn cuenta(cmds: &[UiCommand], nombre: &str) -> usize {
    cmds.iter().filter(|c| c.variant_name() == nombre).count()
}
