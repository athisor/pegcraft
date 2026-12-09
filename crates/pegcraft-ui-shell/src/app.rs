//! `Shell`: el marco de la interfaz (menus, barras, dock, barra de estado) sobre un `StudioBackend` cualquiera.
//!
//! El shell nunca muta nada por su cuenta: dibuja `snapshot()` y manda `UiCommand` por `dispatch()`.

use crate::catalogo::{self, Accion, Linea, BARRAS, GRUPOS, NOMBRES_MENU};
use crate::dock::{self, Panel};
use crate::estado::{boton_icono, Cx, UiState};
use crate::paneles;
use crate::tema;
use egui::{Context, Key, Rect, Stroke, StrokeKind, Ui};
use egui_dock::tab_viewer::OnCloseResponse;
use egui_dock::{DockArea, DockState, NodePath, SurfaceIndex, TabViewer};
use pegcraft_ui_contract::{panels, BackendNotice, CommandResult, PlaybackState, StudioBackend, StudioSnapshot, UiCommand};
use std::collections::HashMap;

pub struct Shell {
    pub backend: Box<dyn StudioBackend>,
    pub st: UiState,
    docks: HashMap<String, DockState<Panel>>,
    pub avisos: Vec<BackendNotice>,
    tema_aplicado: bool,
    /// Todo lo enviado al backend en el ultimo `ui()` (lo usan las pruebas y el modo de capturas).
    pub enviados: Vec<UiCommand>,
}

struct Visor<'a> {
    s: &'a StudioSnapshot,
    st: &'a mut UiState,
    cmds: &'a mut Vec<UiCommand>,
    anadir: &'a mut Option<(NodePath, Panel)>,
}

impl TabViewer for Visor<'_> {
    type Tab = Panel;

    fn id(&mut self, tab: &mut Panel) -> egui::Id {
        egui::Id::unique(("panel", *tab))
    }

    fn title(&mut self, tab: &mut Panel) -> egui::WidgetText {
        // el espacio inicial deja sitio al icono, que se pinta en `on_tab_button`
        format!("      {}", catalogo::titulo_panel(tab)).into()
    }

    fn on_tab_button(&mut self, tab: &mut Panel, response: &egui::Response) {
        let r = Rect::from_min_size(response.rect.left_center() + egui::vec2(6.0, -7.0), egui::vec2(14.0, 14.0));
        let p = response.ctx.layer_painter(response.layer_id);
        crate::iconos::iconos().pintar(&p, r, catalogo::icono_panel(tab), tema::TEXTO);
    }

    fn ui(&mut self, ui: &mut Ui, tab: &mut Panel) {
        let rect = ui.max_rect();
        let id = *tab;
        crate::estado::registrar(format!("panel:{id}"), rect);
        {
            let mut cx = Cx { s: self.s, st: self.st, cmds: self.cmds };
            paneles::dibujar(ui, &mut cx, id);
        }
        // el panel enfocado es el ultimo donde se hizo clic; recibe los atajos y lleva un borde de acento
        if ui.input(|i| i.pointer.any_pressed()) && ui.rect_contains_pointer(rect) {
            self.st.enfocado = Some(id);
        }
        if self.st.enfocado == Some(id) {
            ui.painter().rect_stroke(rect.shrink(0.5), 0.0, Stroke::new(1.0, tema::ACENTO.gamma_multiply(0.8)), StrokeKind::Inside);
        }
    }

    fn on_close(&mut self, tab: &mut Panel) -> OnCloseResponse {
        self.cmds.push(UiCommand::SetPanelOpen { panel_id: (*tab).to_string(), open: false });
        OnCloseResponse::Close
    }

    fn add_popup(&mut self, ui: &mut Ui, path: NodePath) {
        ui.set_min_width(180.0);
        ui.label(egui::RichText::new("Agregar panel").color(tema::TEXTO_TENUE).small());
        for p in panels::ALL_PANELS {
            let abierto = self.s.workspaces.open_panels.iter().any(|o| o == p);
            if ui.add_enabled(!abierto, egui::Button::new(catalogo::titulo_panel(p))).clicked() {
                *self.anadir = Some((path, p));
                self.cmds.push(UiCommand::SetPanelOpen { panel_id: p.to_string(), open: true });
                ui.close();
            }
        }
    }

    fn scroll_bars(&self, _tab: &Panel) -> [bool; 2] {
        [false, false]
    }
}

impl Shell {
    pub fn new(backend: Box<dyn StudioBackend>) -> Shell {
        Shell { backend, st: UiState::default(), docks: HashMap::new(), avisos: Vec::new(), tema_aplicado: false, enviados: Vec::new() }
    }

    pub fn snapshot(&self) -> &StudioSnapshot {
        self.backend.snapshot()
    }

    /// Envia un comando al backend y anota el rechazo, si lo hay. Un `ResetWorkspace` rearma el dock.
    pub fn dispatch(&mut self, cmd: UiCommand) -> CommandResult {
        let reset = matches!(cmd, UiCommand::ResetWorkspace);
        let r = self.backend.dispatch(cmd.clone());
        self.enviados.push(cmd);
        match &r {
            CommandResult::Rejected(m) => self.st.ultimo_rechazo = Some(m.clone()),
            CommandResult::Applied => self.st.ultimo_rechazo = None,
            CommandResult::Unchanged => {}
        }
        if reset {
            let ws = self.backend.snapshot().workspaces.clone();
            self.docks.insert(ws.active.clone(), dock::construir(&ws.active, &ws.open_panels));
        }
        r
    }

    pub fn dock_activo(&mut self) -> &mut DockState<Panel> {
        let ws = self.backend.snapshot().workspaces.clone();
        self.docks.entry(ws.active.clone()).or_insert_with(|| dock::construir(&ws.active, &ws.open_panels))
    }

    /// Paneles que hay en el dock del espacio activo (incluidos los de ventanas flotantes).
    pub fn paneles_visibles(&mut self) -> Vec<Panel> {
        dock::paneles_en(self.dock_activo())
    }

    /// Cuantas ventanas flotantes hay en el espacio activo.
    pub fn ventanas_flotantes(&mut self) -> usize {
        self.dock_activo().surfaces_count().saturating_sub(1)
    }

    /// Desprende un panel a una ventana flotante.
    pub fn desacoplar(&mut self, panel: &str) -> bool {
        let dock = self.dock_activo();
        let Some(path) = dock.iter_all_tabs().find(|(_, p)| **p == panel).map(|(path, _)| path) else { return false };
        if path.surface != SurfaceIndex::main() {
            return true;
        }
        // las ventanas nuevas se escalonan para que no se tapen entre si
        let k = (dock.surfaces_count().saturating_sub(1) % 3) as f32;
        dock.detach_tab(path, Rect::from_min_size(egui::pos2(200.0 + 440.0 * k, 160.0 + 40.0 * k), egui::vec2(420.0, 320.0)));
        true
    }

    pub fn ui(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        let ctx = &ctx;
        if !self.tema_aplicado {
            tema::aplicar(ctx);
            self.tema_aplicado = true;
        }
        self.enviados.clear();
        crate::estado::limpiar_registro();
        self.st.sobre_nodos = false;
        let mut cmds: Vec<UiCommand> = Vec::new();
        // avisos y reloj del backend
        for n in self.backend.poll_events() {
            self.avisos.push(n);
            if self.avisos.len() > 20 {
                self.avisos.remove(0);
            }
        }
        {
            let s = self.backend.snapshot();
            if s.scene_meta.playback_state != PlaybackState::Stopped {
                ctx.request_repaint_after(std::time::Duration::from_millis(16));
            }
        }
        // asegura que el dock del espacio activo coincide con los paneles abiertos del contrato
        let ws = self.backend.snapshot().workspaces.clone();
        let dock = self.docks.entry(ws.active.clone()).or_insert_with(|| dock::construir(&ws.active, &ws.open_panels));
        dock::reconciliar(dock, &ws.open_panels);

        let s = self.backend.snapshot();
        let mut desacoplar = false;
        // ---- barras superiores
        egui::Panel::top("barra_menus").show(ui, |ui| {
            let mut cx = Cx { s, st: &mut self.st, cmds: &mut cmds };
            barra_menus(ui, &mut cx, &mut desacoplar);
        });
        let hay_barras = self.st.barras.iter().any(|b| *b);
        if hay_barras {
            egui::Panel::top("barras").show(ui, |ui| {
                let mut cx = Cx { s, st: &mut self.st, cmds: &mut cmds };
                barras_herramientas(ui, &mut cx);
            });
        }
        egui::Panel::bottom("estado").show(ui, |ui| {
            let mut cx = Cx { s, st: &mut self.st, cmds: &mut cmds };
            barra_estado(ui, &mut cx, &self.avisos);
        });
        // ---- dock
        let mut anadir: Option<(NodePath, Panel)> = None;
        let dock = self.docks.get_mut(&ws.active).expect("dock del espacio activo");
        egui::CentralPanel::default().frame(egui::Frame::NONE.fill(tema::FONDO)).show(ui, |ui| {
            let mut visor = Visor { s, st: &mut self.st, cmds: &mut cmds, anadir: &mut anadir };
            let mut estilo = egui_dock::Style::from_egui(ui.style().as_ref());
            estilo.tab_bar.bg_fill = tema::FONDO;
            estilo.tab.active.text_color = tema::TEXTO;
            estilo.tab.active.outline_color = tema::ACENTO;
            estilo.tab.focused.outline_color = tema::ACENTO;
            estilo.separator.color_idle = egui::Color32::from_rgb(0x3a, 0x3f, 0x47);
            DockArea::new(dock)
                .style(estilo)
                .show_add_buttons(true)
                .show_add_popup(true)
                .show_leaf_collapse_buttons(true)
                .show_tab_name_on_hover(false)
                .show_inside(ui, &mut visor);
        });
        if let Some((path, panel)) = anadir {
            dock.set_focused_node_and_surface(path);
            dock.push_to_focused_leaf(panel);
        }
        if desacoplar {
            if let Some(p) = self.st.enfocado {
                self.desacoplar(p);
            }
        }
        self.atajos(ctx, &mut cmds);
        // ventanas modales simples
        let mut cx_ayuda = (self.st.acerca, self.st.atajos);
        egui::Window::new("Acerca de").open(&mut cx_ayuda.0).collapsible(false).show(ctx, |ui| {
            ui.label("pegcraft - interfaz de estudio desacoplada");
            ui.label("Dibuja un StudioSnapshot y emite UiCommand; el motor es intercambiable.");
        });
        egui::Window::new("Atajos de teclado").open(&mut cx_ayuda.1).show(ctx, |ui| {
            for (a, b) in [("Espacio", "Reproducir / pausa"), ("Izquierda / Derecha", "Cuadro anterior / siguiente"), ("Inicio / Fin", "Ir al inicio / al final"), ("Ctrl+Z / Ctrl+Y", "Deshacer / rehacer"), ("Supr", "Borrar cable o nodos seleccionados"), ("Ctrl+Intro", "Entrar en el grupo"), ("Ctrl+Mayus+Intro", "Salir del grupo"), ("A / D / T", "Vista de nodos: activar, desactivar, miniatura"), ("Intro", "Vista de nodos: insercion rapida")] {
                ui.horizontal(|ui| {
                    ui.monospace(format!("{a:<22}"));
                    ui.label(b);
                });
            }
            ui.label("Cada herramienta muestra su atajo en el flyout de la barra lateral.");
        });
        self.st.acerca = cx_ayuda.0;
        self.st.atajos = cx_ayuda.1;
        // borrador en curso: se confirma al soltar el puntero
        if self.st.borrador.is_some() && !ctx.input(|i| i.pointer.any_down()) {
            if let Some(fin) = self.st.borrador.take() {
                cmds.push(fin);
            }
        }
        if self.st.salir {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            self.st.salir = false;
        }
        for c in cmds {
            self.dispatch(c);
        }
    }

    fn atajos(&mut self, ctx: &Context, cmds: &mut Vec<UiCommand>) {
        if ctx.egui_wants_keyboard_input() {
            return;
        }
        let s = self.backend.snapshot();
        let (cmd, shift) = ctx.input(|i| (i.modifiers.command, i.modifiers.shift));
        let alt = ctx.input(|i| i.modifiers.alt);
        let tecla = |k: Key| ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, k));
        if tecla(Key::Space) {
            cmds.push(UiCommand::PlayToggle);
        }
        if tecla(Key::ArrowLeft) {
            cmds.push(UiCommand::StepFrame(-1));
        }
        if tecla(Key::ArrowRight) {
            cmds.push(UiCommand::StepFrame(1));
        }
        if tecla(Key::Home) {
            cmds.push(UiCommand::JumpStart);
        }
        if tecla(Key::End) {
            cmds.push(UiCommand::JumpEnd);
        }
        if tecla(Key::Delete) || tecla(Key::Backspace) {
            if let Some(i) = self.st.grafo.cable_sel.take() {
                cmds.push(UiCommand::DisconnectEdge(i));
            } else if !s.selection.selected_nodes.is_empty() {
                cmds.push(UiCommand::DeleteSelectedNodes);
            }
        }
        let ctrl = |k: Key, mayus: bool| ctx.input_mut(|i| i.consume_key(if mayus { egui::Modifiers::COMMAND | egui::Modifiers::SHIFT } else { egui::Modifiers::COMMAND }, k));
        if ctrl(Key::Z, true) || ctrl(Key::Y, false) {
            cmds.push(UiCommand::Redo);
        } else if ctrl(Key::Z, false) {
            cmds.push(UiCommand::Undo);
        }
        if ctrl(Key::Enter, true) {
            cmds.push(UiCommand::ExitGroup);
        } else if ctrl(Key::Enter, false) {
            if let [id] = s.selection.selected_nodes.as_slice() {
                cmds.push(UiCommand::EnterGroup(id.clone()));
            }
        }
        // atajos de herramienta (no chocan con la vista de nodos si el puntero esta encima)
        if !cmd && !alt && !self.st.sobre_nodos {
            for g in GRUPOS.iter() {
                for t in g.herramientas {
                    let m = if t.mayus && shift { egui::Modifiers::SHIFT } else if !t.mayus && !shift { egui::Modifiers::NONE } else { continue };
                    if ctx.input_mut(|i| i.consume_key(m, t.tecla)) && s.active_tool.tool != t.id {
                        cmds.push(UiCommand::SelectTool(t.id.to_string()));
                    }
                }
            }
        }
    }
}

fn barra_menus(ui: &mut Ui, cx: &mut Cx, desacoplar: &mut bool) {
    let barras = cx.st.barras_estado();
    egui::MenuBar::new().ui(ui, |ui| {
        for nombre in NOMBRES_MENU {
            let lineas = catalogo::menu(nombre, cx.s, &barras);
            ui.menu_button(nombre, |ui| {
                ui.set_min_width(250.0);
                for l in &lineas {
                    match l {
                        Linea::Separador => {
                            ui.separator();
                        }
                        Linea::Entrada(e) => {
                            let mut b = egui::Button::new(&e.etiqueta).shortcut_text(e.atajo);
                            if let Some(m) = e.marca {
                                b = b.selected(m);
                            }
                            if ui.add_enabled(e.habilitada, b).clicked() {
                                match &e.accion {
                                    Accion::Cmd(c) => cx.cmd(c.clone()),
                                    Accion::Panel(p, abrir) => cx.cmd(UiCommand::SetPanelOpen { panel_id: (*p).to_string(), open: *abrir }),
                                    Accion::Barra(b) => {
                                        if let Some(i) = BARRAS.iter().position(|x| x == b) {
                                            cx.st.barras[i] = !cx.st.barras[i];
                                        }
                                    }
                                    Accion::Desacoplar => *desacoplar = true,
                                    Accion::Acerca => cx.st.acerca = true,
                                    Accion::Atajos => cx.st.atajos = true,
                                    Accion::Salir => cx.st.salir = true,
                                }
                                ui.close();
                            }
                        }
                    }
                }
            });
        }
    });
}

fn barras_herramientas(ui: &mut Ui, cx: &mut Cx) {
    let s = cx.s;
    let v = s.viewport.view_toggles.clone();
    ui.horizontal_wrapped(|ui| {
        if cx.st.barra_visible("Archivo") {
            for (i, a, c) in [("new", "Nuevo", "file.new"), ("open", "Abrir", "file.open"), ("save", "Guardar", "file.save")] {
                if boton_icono(ui, i, 22.0, false, a).clicked() {
                    cx.cmd(UiCommand::CustomAction(c.into()));
                }
            }
            ui.separator();
        }
        if cx.st.barra_visible("Edicion") {
            ui.add_enabled_ui(s.undo_state.can_undo, |ui| {
                let ayuda = format!("Deshacer {}", s.undo_state.undo_label.clone().unwrap_or_default());
                if boton_icono(ui, "undo", 22.0, false, &ayuda).clicked() {
                    cx.cmd(UiCommand::Undo);
                }
            });
            ui.add_enabled_ui(s.undo_state.can_redo, |ui| {
                let ayuda = format!("Rehacer {}", s.undo_state.redo_label.clone().unwrap_or_default());
                if boton_icono(ui, "redo", 22.0, false, &ayuda).clicked() {
                    cx.cmd(UiCommand::Redo);
                }
            });
            for (i, a, c) in [("cut", "Cortar", "edit.cut"), ("copy", "Copiar", "edit.copy"), ("paste", "Pegar", "edit.paste")] {
                if boton_icono(ui, i, 22.0, false, a).clicked() {
                    cx.cmd(UiCommand::CustomAction(c.into()));
                }
            }
            ui.separator();
        }
        if cx.st.barra_visible("Transporte") {
            let m = &s.scene_meta;
            let jugando = m.playback_state != PlaybackState::Stopped;
            for (i, a, c) in [("first", "Inicio", UiCommand::JumpStart), ("prev", "Anterior", UiCommand::StepFrame(-1))] {
                if boton_icono(ui, i, 22.0, false, a).clicked() {
                    cx.cmd(c);
                }
            }
            if boton_icono(ui, if jugando { "pause" } else { "play" }, 22.0, jugando, if jugando { "Pausa" } else { "Reproducir" }).clicked() {
                cx.cmd(UiCommand::PlayToggle);
            }
            for (i, a, c) in [("next", "Siguiente", UiCommand::StepFrame(1)), ("last", "Fin", UiCommand::JumpEnd)] {
                if boton_icono(ui, i, 22.0, false, a).clicked() {
                    cx.cmd(c);
                }
            }
            if boton_icono(ui, "loop", 22.0, m.playback_state == PlaybackState::Looping, "Bucle").clicked() {
                cx.cmd(UiCommand::ToggleLoop);
            }
            let mut fps = m.fps;
            ui.label("FPS");
            if ui.add(egui::DragValue::new(&mut fps).range(1.0..=120.0).speed(0.2)).changed() {
                cx.cmd(UiCommand::SetFps(fps));
            }
            ui.separator();
        }
        if cx.st.barra_visible("Espacio de trabajo") {
            ui.label("Espacio");
            egui::ComboBox::from_id_salt("espacio_trabajo").selected_text(&s.workspaces.active).show_ui(ui, |ui| {
                for w in &s.workspaces.available {
                    if ui.selectable_label(*w == s.workspaces.active, w).clicked() {
                        cx.cmd(UiCommand::SwitchWorkspace(w.clone()));
                    }
                }
            });
            if boton_icono(ui, "reset", 22.0, false, "Restablecer espacio de trabajo").clicked() {
                cx.cmd(UiCommand::ResetWorkspace);
            }
            ui.separator();
        }
        if cx.st.barra_visible("Vista") {
            for (clave, icono, valor, ayuda) in [("onion_skin", "onion", v.onion_skin, "Papel cebolla"), ("grid", "grid", v.grid, "Cuadricula"), ("light_table", "lighttable", v.light_table, "Mesa de luz")] {
                if boton_icono(ui, icono, 22.0, valor, ayuda).clicked() {
                    cx.cmd(UiCommand::SetViewportToggle { key: clave.into(), value: !valor });
                }
            }
            ui.label(egui::RichText::new(&v.color_space_label).color(tema::TEXTO_TENUE).small());
        }
    });
}

fn barra_estado(ui: &mut Ui, cx: &mut Cx, avisos: &[BackendNotice]) {
    let s = cx.s;
    ui.horizontal(|ui| {
        if let Some(r) = &cx.st.ultimo_rechazo {
            ui.label(egui::RichText::new(format!("Rechazado: {r}")).color(tema::CABEZAL));
        } else if let Some(a) = avisos.last() {
            ui.label(egui::RichText::new(&a.text).color(tema::TEXTO_TENUE));
        } else if let Some(u) = &s.undo_state.undo_label {
            ui.label(egui::RichText::new(format!("Ultima accion: {u}")).color(tema::TEXTO_TENUE));
        } else {
            ui.label(egui::RichText::new("Listo").color(tema::TEXTO_TENUE));
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(egui::RichText::new(format!("{}  |  {}x{}  |  {} fps", s.workspaces.active, s.scene_meta.resolution.0, s.scene_meta.resolution.1, s.scene_meta.fps)).monospace().small());
            ui.separator();
            ui.label(egui::RichText::new(&s.messages.extension_status).small().color(tema::TEXTO_TENUE));
        });
    });
}
