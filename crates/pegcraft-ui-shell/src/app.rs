//! `Shell`: el marco de la interfaz (menus, barras, dock, barra de estado) sobre un `StudioBackend` cualquiera.
//!
//! El shell nunca muta nada por su cuenta: dibuja `snapshot()` y manda `UiCommand` por `dispatch()`.

use crate::catalogo::{self, Accion, Linea, BARRAS, GRUPOS, NOMBRES_MENU};
use crate::dock::{self, Panel};
use crate::estado::{boton_icono, Cx, UiState};
use crate::paneles;
use crate::tema;
use egui::{Context, Event, Key, Rect, Stroke, StrokeKind, Ui};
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
    /// Historial de rechazos del backend (los mas recientes al final), para un registro que sobreviva a la barra de estado.
    pub rechazos: Vec<String>,
    reloj: f64,
    rechazo_en: f64,
    /// Ultimo titulo de ventana pedido (solo se vuelve a pedir si cambia).
    titulo_enviado: String,
    /// El dialogo «hay cambios sin guardar» esta abierto (se pidio cerrar con cambios).
    cerrando: bool,
    /// El usuario ya decidio cerrar (Guardar o Descartar): el cierre que sigue no vuelve a preguntar.
    cierre_confirmado: bool,
}

/// El texto de la sesion para la barra de estado: su nombre, la version y si hay cambios sin guardar; o por que no hay sesion.
pub fn texto_de_sesion_de(s: &StudioSnapshot) -> String {
    let se = &s.session;
    if let Some(m) = &se.rejected {
        return format!("Sin sesion: {m}");
    }
    if !se.active {
        return String::new();
    }
    let version = if se.version == 0 { "sin versiones".to_string() } else { format!("v{}", se.version) };
    format!("Sesion {} - {}{}", se.location, version, if se.dirty { " - sin guardar" } else { "" })
}

/// Segundos que el ultimo rechazo se queda en la barra de estado.
const RECHAZO_SEGUNDOS: f64 = 6.0;

/// Ancho maximo de una pestana de panel (el titulo largo se acorta con puntos suspensivos).
pub const TAB_ANCHO_MAX: f32 = 130.0;
/// Ancho que se reserva a la derecha de cada grupo de pestanas para los botones de agregar y de colapsar.
pub const RESERVA_BOTONES_PESTANAS: f32 = 56.0;

struct Visor<'a> {
    s: &'a StudioSnapshot,
    st: &'a mut UiState,
    cmds: &'a mut Vec<UiCommand>,
    anadir: &'a mut Option<(NodePath, Panel)>,
    ctx: &'a Context,
    /// Pestanas que no caben en la barra de cada grupo, para el menu de «+».
    ocultas: &'a [(NodePath, Vec<Panel>)],
    /// Pestana oculta elegida en el menu (se trae al frente despues de dibujar el dock).
    traer: &'a mut Option<Panel>,
}

/// Espacio inicial del titulo de una pestana: deja sitio al icono, que se pinta en `on_tab_button`.
const ICONO_TAB: &str = "      ";
/// Lo que egui_dock suma al ancho del texto de una pestana: margenes a los lados (2 x 8) y el boton de cerrar.
const EXTRA_TAB: f32 = 16.0 + 24.0;

/// Acorta el titulo de una pestana con puntos suspensivos hasta que la pestana entera mida como maximo `TAB_ANCHO_MAX`.
fn titulo_acortado(ctx: &Context, completo: &str) -> String {
    let fuente = ctx.global_style().text_styles[&egui::TextStyle::Button].clone();
    let ancho = |t: &str| ctx.fonts_mut(|f| f.layout_no_wrap(t.to_owned(), fuente.clone(), egui::Color32::WHITE).size().x);
    let cabe = |t: &str| ancho(&format!("{ICONO_TAB}{t}")) + EXTRA_TAB <= TAB_ANCHO_MAX - 1.0;
    if cabe(completo) {
        return format!("{ICONO_TAB}{completo}");
    }
    let mut v: Vec<char> = completo.chars().collect();
    while !v.is_empty() {
        v.pop();
        let t: String = v.iter().collect::<String>().trim_end().to_owned() + "…";
        if cabe(&t) {
            return format!("{ICONO_TAB}{t}");
        }
    }
    format!("{ICONO_TAB}…")
}

impl TabViewer for Visor<'_> {
    type Tab = Panel;

    fn id(&mut self, tab: &mut Panel) -> egui::Id {
        egui::Id::unique(("panel", *tab))
    }

    fn title(&mut self, tab: &mut Panel) -> egui::WidgetText {
        // el espacio inicial deja sitio al icono, que se pinta en `on_tab_button`
        if *tab == pegcraft_ui_contract::panels::TOOLBAR {
            // la barra lateral es una columna estrecha: su pestana lleva solo el icono (el nombre sale en la ayuda)
            return "     ".into();
        }
        titulo_acortado(self.ctx, catalogo::titulo_panel(tab)).into()
    }

    fn on_tab_button(&mut self, tab: &mut Panel, response: &egui::Response) {
        crate::estado::registrar(format!("tab:{tab}"), response.rect);
        self.st.rect_pestanas.insert(*tab, response.rect);
        // el titulo puede ir acortado: el nombre entero sale al pasar el puntero
        if *tab != pegcraft_ui_contract::panels::TOOLBAR {
            response.clone().on_hover_text(catalogo::titulo_panel(tab));
        }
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
        // las pestanas de este grupo que no caben en su barra, para traerlas al frente
        if let Some((_, ocultas)) = self.ocultas.iter().find(|(p, _)| *p == path) {
            ui.label(egui::RichText::new("» Pestanas que no caben").color(tema::TEXTO_TENUE).small());
            for p in ocultas {
                let r = ui.button(catalogo::titulo_panel(p));
                crate::estado::registrar(format!("oculta:{p}"), r.rect);
                if r.clicked() {
                    *self.traer = Some(p);
                    ui.close();
                }
            }
            ui.separator();
        }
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

/// `true` si la pestana (su ultimo rectangulo) cabe entera en la barra de su hoja, dejando sitio a los botones de la derecha.
pub fn pestana_cabe(pestana: Rect, hoja: Rect) -> bool {
    pestana.left() >= hoja.left() - 0.5 && pestana.right() <= hoja.right() - RESERVA_BOTONES_PESTANAS
}

impl Shell {
    pub fn new(backend: Box<dyn StudioBackend>) -> Shell {
        Shell { backend, st: UiState::default(), docks: HashMap::new(), avisos: Vec::new(), tema_aplicado: false, enviados: Vec::new(), rechazos: Vec::new(), reloj: 0.0, rechazo_en: 0.0, titulo_enviado: String::new(), cerrando: false, cierre_confirmado: false }
    }

    /// El titulo de la ventana: el nombre de la escena, con `*` si la sesion tiene cambios sin guardar.
    pub fn titulo(&self) -> String {
        let s = self.backend.snapshot();
        let sucio = s.session.active && s.session.dirty;
        format!("{}{} - pegcraft estudio", s.scene_meta.name, if sucio { "*" } else { "" })
    }

    /// Lo que la barra de estado dice de la sesion (vacio si el motor no tiene sesion ni motivo para no tenerla).
    pub fn texto_de_sesion(&self) -> String {
        texto_de_sesion_de(self.backend.snapshot())
    }

    /// El dialogo modal abierto, si hay uno: `"recuperar"` (una caida dejo una sesion y hay que decidir) o `"cerrar"` (se pidio
    /// cerrar con cambios sin guardar).
    pub fn dialogo(&self) -> Option<&'static str> {
        if self.backend.snapshot().session.recovery.is_some() {
            Some("recuperar")
        } else if self.cerrando {
            Some("cerrar")
        } else {
            None
        }
    }

    /// El texto que explica el dialogo abierto.
    pub fn texto_del_dialogo(&self) -> Option<String> {
        let s = &self.backend.snapshot().session;
        match self.dialogo()? {
            "recuperar" => {
                let o = s.recovery.as_ref()?;
                Some(format!("Una caida del programa dejo {} pasos sin guardar en la sesion {}. Recuperar los vuelve a poner; Descartar borra esa sesion.", o.steps, o.location))
            }
            _ => Some(format!("La sesion {} tiene cambios que ninguna version guardada tiene. Guardar crea una version nueva; Descartar cierra y los pierde.", s.location)),
        }
    }

    /// Los dialogos modales: recuperar tras una caida y cerrar con cambios. Cada boton se registra como `dlg:<nombre>`.
    fn dialogos(&mut self, ctx: &Context) {
        enum Eleccion {
            Recuperar,
            DescartarCaida,
            GuardarYCerrar,
            Descartar,
            Cancelar,
        }
        let Some(cual) = self.dialogo() else { return };
        let Some(texto) = self.texto_del_dialogo() else { return };
        let mut eleccion: Option<Eleccion> = None;
        let titulo = if cual == "recuperar" { "Se encontro una sesion sin guardar" } else { "Hay cambios sin guardar" };
        let r = egui::Modal::new(egui::Id::unique(("dlg", cual))).show(ctx, |ui| {
            ui.set_width(400.0);
            ui.heading(titulo);
            ui.add_space(6.0);
            ui.label(texto);
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                let nombres: [&str; 3] = if cual == "recuperar" { ["Recuperar", "Descartar", ""] } else { ["Guardar", "Descartar", "Cancelar"] };
                for n in nombres.into_iter().filter(|n| !n.is_empty()) {
                    let b = ui.button(n);
                    crate::estado::registrar(format!("dlg:{n}"), b.rect);
                    if b.clicked() {
                        eleccion = Some(match (cual, n) {
                            ("recuperar", "Recuperar") => Eleccion::Recuperar,
                            ("recuperar", _) => Eleccion::DescartarCaida,
                            (_, "Guardar") => Eleccion::GuardarYCerrar,
                            (_, "Descartar") => Eleccion::Descartar,
                            _ => Eleccion::Cancelar,
                        });
                    }
                }
            });
        });
        // Esc o un clic fuera cancelan el cierre; la pregunta de recuperar solo se contesta con sus botones
        if eleccion.is_none() && cual == "cerrar" && r.should_close() {
            eleccion = Some(Eleccion::Cancelar);
        }
        match eleccion {
            None => {}
            Some(Eleccion::Recuperar) => {
                self.dispatch(UiCommand::RecoverSession);
            }
            Some(Eleccion::DescartarCaida) => {
                self.dispatch(UiCommand::DiscardRecovery);
            }
            Some(Eleccion::Cancelar) => self.cerrando = false,
            Some(Eleccion::Descartar) => {
                self.cerrando = false;
                self.cierre_confirmado = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            Some(Eleccion::GuardarYCerrar) => {
                // solo se cierra si se guardo: con el trabajo sin guardar y un error, el dialogo sigue y el motivo sale en la barra
                if !self.dispatch(UiCommand::CustomAction("file.save".into())).is_rejected() {
                    self.cerrando = false;
                    self.cierre_confirmado = true;
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            }
        }
    }

    /// Acciones personalizadas y comandos opcionales del catalogo que el motor atiende.
    fn acciones_admitidas(&self) -> Vec<&'static str> {
        let acciones = catalogo::ACCIONES_PERSONALIZADAS.iter().copied().filter(|a| self.backend.supports_custom_action(a));
        let comandos = catalogo::COMANDOS_OPCIONALES.iter().copied().filter(|c| self.backend.supports_command(c));
        acciones.chain(comandos).collect()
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
            CommandResult::Rejected(m) => {
                self.st.ultimo_rechazo = Some(m.clone());
                self.rechazo_en = self.reloj;
                self.rechazos.push(m.clone());
                if self.rechazos.len() > 50 {
                    self.rechazos.remove(0);
                }
                self.st.rechazos_log = self.rechazos.clone();
            }
            CommandResult::Applied => self.st.ultimo_rechazo = None,
            CommandResult::Unchanged => {}
        }
        if reset {
            let ws = self.backend.snapshot().workspaces.clone();
            self.docks.insert(ws.active.clone(), dock::construir(&ws.active, &ws.open_panels));
        }
        r
    }

    /// Mientras el motor esta ocupado pide un repintado cada ~50 ms para recoger el resultado de `poll_events`.
    fn repintar_si_ocupado(&self, ctx: &Context) {
        if self.backend.ocupado() {
            ctx.request_repaint_after(std::time::Duration::from_millis(50));
        }
    }

    /// Pestanas del espacio activo que no caben en la barra de su grupo (van al menu de «+»).
    pub fn pestanas_ocultas(&mut self) -> Vec<Panel> {
        self.ocultas_por_hoja().into_iter().flat_map(|(_, v)| v).collect()
    }

    /// Pestanas que no caben en la barra de cada hoja del dock activo (con sus ventanas flotantes), segun la ultima vez que se dibujaron.
    fn ocultas_por_hoja(&mut self) -> Vec<(NodePath, Vec<Panel>)> {
        let ws = self.backend.snapshot().workspaces.active.clone();
        let Some(dock) = self.docks.get(&ws) else { return Vec::new() };
        let mut v = Vec::new();
        for (path, nodo) in dock.iter_all_nodes() {
            let (Some(hoja), Some(tabs)) = (nodo.rect(), nodo.tabs()) else { continue };
            let ocultas: Vec<Panel> = tabs
                .iter()
                .copied()
                .filter(|p| self.st.rect_pestanas.get(p).is_some_and(|r| !pestana_cabe(*r, hoja)))
                .collect();
            if !ocultas.is_empty() {
                v.push((path, ocultas));
            }
        }
        v
    }

    /// Rectangulo de la hoja (grupo de pestanas y su cuerpo) que contiene el panel.
    pub fn hoja_de(&mut self, panel: &str) -> Option<Rect> {
        let dock = self.dock_activo();
        dock.iter_all_nodes().find(|(_, n)| n.tabs().is_some_and(|t| t.contains(&panel))).and_then(|(_, n)| n.rect())
    }

    /// Trae la pestana al frente de su grupo y la activa.
    pub fn activar_pestana(&mut self, panel: &str) -> bool {
        let dock = self.dock_activo();
        let Some(path) = dock.find_tab_from(|p| *p == panel) else { return false };
        let nodo = path.node_path();
        dock.move_tab(path, (nodo, egui_dock::TabInsert::Insert(egui_dock::TabIndex(0))));
        if let Ok(hoja) = dock.leaf_mut(nodo) {
            hoja.scroll = 0.0;
        }
        match dock.find_tab_from(|p| *p == panel) {
            Some(p) => dock.set_active_tab(p).is_ok(),
            None => false,
        }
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
        self.reloj = ctx.input(|i| i.time);
        // el rechazo se queda unos segundos (no hasta el siguiente comando aplicado) y luego se retira solo
        if self.st.ultimo_rechazo.is_some() {
            let resta = RECHAZO_SEGUNDOS - (self.reloj - self.rechazo_en);
            if resta <= 0.0 {
                self.st.ultimo_rechazo = None;
            } else {
                ctx.request_repaint_after(std::time::Duration::from_secs_f64(resta.min(1.0)));
            }
        }
        let admitidas = self.acciones_admitidas();
        self.st.comandos_no_admitidos = catalogo::COMANDOS_OPCIONALES.iter().copied().filter(|c| !admitidas.contains(c)).collect();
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
        // un motor que trabaja en segundo plano entrega su resultado por `poll_events`: sin esto solo se veria al mover el raton
        self.repintar_si_ocupado(ctx);
        // asegura que el dock del espacio activo coincide con los paneles abiertos del contrato
        let ws = self.backend.snapshot().workspaces.clone();
        let dock = self.docks.entry(ws.active.clone()).or_insert_with(|| dock::construir(&ws.active, &ws.open_panels));
        dock::reconciliar(dock, &ws.open_panels);
        let ocultas = self.ocultas_por_hoja();
        let mut traer: Option<Panel> = None;

        let s = self.backend.snapshot();
        let mut desacoplar = false;
        // ---- barras superiores
        egui::Panel::top("barra_menus").show(ui, |ui| {
            let mut cx = Cx { s, st: &mut self.st, cmds: &mut cmds };
            barra_menus(ui, &mut cx, &mut desacoplar, &admitidas);
        });
        let hay_barras = self.st.barras.iter().any(|b| *b);
        if hay_barras {
            egui::Panel::top("barras").show(ui, |ui| {
                let mut cx = Cx { s, st: &mut self.st, cmds: &mut cmds };
                barras_herramientas(ui, &mut cx, &admitidas);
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
            let mut visor = Visor { s, st: &mut self.st, cmds: &mut cmds, anadir: &mut anadir, ctx, ocultas: &ocultas, traer: &mut traer };
            let mut estilo = egui_dock::Style::from_egui(ui.style().as_ref());
            estilo.tab_bar.bg_fill = tema::FONDO;
            estilo.tab.active.text_color = tema::TEXTO;
            estilo.tab.active.outline_color = tema::ACENTO;
            estilo.tab.focused.outline_color = tema::ACENTO;
            // tamano minimo de un grupo de pestanas: 175 por omision impide una barra lateral estrecha
            estilo.separator.extra = 48.0;
            estilo.separator.color_idle = egui::Color32::from_rgb(0x3a, 0x3f, 0x47);
            DockArea::new(dock)
                .style(estilo)
                .show_add_buttons(true)
                .show_add_popup(true)
                .show_leaf_collapse_buttons(true)
                .show_tab_name_on_hover(false)
                .show_inside(ui, &mut visor);
        });
        {
            let mut cx = Cx { s, st: &mut self.st, cmds: &mut cmds };
            crate::ventana_props::ventana(ctx, &mut cx);
        }
        if let Some((path, panel)) = anadir {
            dock.set_focused_node_and_surface(path);
            dock.push_to_focused_leaf(panel);
        }
        if let Some(p) = traer {
            self.activar_pestana(p);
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
            for (a, b) in [("Espacio", "Reproducir / pausa"), ("Izquierda / Derecha", "Cuadro anterior / siguiente"), ("Inicio / Fin", "Ir al inicio / al final"), ("Ctrl+Z / Ctrl+Y", "Deshacer / rehacer"), ("Ctrl+G", "Agrupar la seleccion de nodos"), ("Ctrl+Q", "Salir"), ("Ctrl+N / O / S", "Nuevo / abrir / guardar (si el motor lo admite)"), ("Ctrl+X / C / V", "Cortar / copiar / pegar (si el motor lo admite)"),("Supr", "Borrar cable o nodos seleccionados"), ("Ctrl+Intro", "Entrar en el grupo"), ("Ctrl+Mayus+Intro", "Salir del grupo"), ("A / D / T", "Vista de nodos: activar, desactivar, miniatura"), ("Intro", "Vista de nodos: insercion rapida"), ("Mayus+E", "Vista de nodos: propiedades de capa")] {
                if a == "Ctrl+G" && !self.backend.supports_command("WrapSelectionInGroup") {
                    continue; // el motor no agrupa: no se anuncia un atajo que no hace nada
                }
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
        // cerrar (la X del sistema o Archivo > Salir): con cambios sin guardar se pregunta antes (Guardar / Descartar / Cancelar)
        let pide_cierre = ctx.input(|i| i.viewport().close_requested());
        if self.st.salir || pide_cierre {
            let s = &self.backend.snapshot().session;
            if s.active && s.dirty && !self.cierre_confirmado {
                if pide_cierre {
                    ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                }
                self.cerrando = true;
            } else if self.st.salir {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            self.st.salir = false;
        }
        for c in cmds {
            self.dispatch(c);
        }
        // el titulo lleva la marca de «sin guardar»; solo se pide a la ventana cuando cambia
        let titulo = self.titulo();
        if titulo != self.titulo_enviado {
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(titulo.clone()));
            self.titulo_enviado = titulo;
        }
        self.dialogos(ctx);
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
        // como el menu y la barra: solo si hay un paso que deshacer o rehacer (la tecla se consume igual)
        if ctrl(Key::Z, true) || ctrl(Key::Y, false) {
            if s.undo_state.can_redo {
                cmds.push(UiCommand::Redo);
            }
        } else if ctrl(Key::Z, false) && s.undo_state.can_undo {
            cmds.push(UiCommand::Undo);
        }
        // archivo y edicion: solo actuan si el motor los atiende (si no, el menu los muestra deshabilitados y sin atajo)
        let (copiar, cortar, pegar) = ctx.input(|i| (i.events.iter().any(|e| matches!(e, Event::Copy)), i.events.iter().any(|e| matches!(e, Event::Cut)), i.events.iter().any(|e| matches!(e, Event::Paste(_)))));
        for (k, extra, accion) in [(Key::N, false, "file.new"), (Key::O, false, "file.open"), (Key::S, false, "file.save"), (Key::X, cortar, "edit.cut"), (Key::C, copiar, "edit.copy"), (Key::V, pegar, "edit.paste")] {
            if (ctrl(k, false) || extra) && self.backend.supports_custom_action(accion) {
                cmds.push(UiCommand::CustomAction(accion.into()));
            }
        }
        if ctrl(Key::G, false) && !s.selection.selected_nodes.is_empty() && self.backend.supports_command("WrapSelectionInGroup") {
            cmds.push(UiCommand::WrapSelectionInGroup);
        }
        if ctrl(Key::Enter, true) {
            cmds.push(UiCommand::ExitGroup);
        } else if ctrl(Key::Enter, false) {
            if let [id] = s.selection.selected_nodes.as_slice() {
                cmds.push(UiCommand::EnterGroup(id.clone()));
            }
        }
        // Mayus+E con el puntero sobre la vista de nodos: propiedades de capa (fuera de ella sigue siendo la herramienta de suavizado)
        if self.st.sobre_nodos && !cmd && !alt && ctx.input_mut(|i| i.consume_key(egui::Modifiers::SHIFT, Key::E)) && (!s.selection.selected_nodes.is_empty() || s.selection.selected_layer.is_some()) {
            self.st.props_abierta = true;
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

fn barra_menus(ui: &mut Ui, cx: &mut Cx, desacoplar: &mut bool, admitidas: &[&str]) {
    let barras = cx.st.barras_estado();
    egui::MenuBar::new().ui(ui, |ui| {
        for nombre in NOMBRES_MENU {
            let lineas = catalogo::menu_con(nombre, cx.s, &barras, admitidas);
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
                            let r = ui.add_enabled(e.habilitada, b);
                            let r = if matches!(&e.accion, Accion::Cmd(UiCommand::CustomAction(_))) && !e.habilitada { r.on_disabled_hover_text("El motor actual no admite esta accion") } else { r };
                            if r.clicked() {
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

/// Boton de una accion personalizada: deshabilitado (y sin enviar nada) si el motor no la admite.
fn boton_accion(ui: &mut Ui, cx: &mut Cx, admitidas: &[&str], icono: &str, ayuda: &str, accion: &str) {
    let ok = admitidas.contains(&accion);
    ui.add_enabled_ui(ok, |ui| {
        let r = boton_icono(ui, icono, 22.0, false, ayuda);
        if r.clicked() {
            cx.cmd(UiCommand::CustomAction(accion.into()));
        }
    });
}

fn barras_herramientas(ui: &mut Ui, cx: &mut Cx, admitidas: &[&str]) {
    let s = cx.s;
    let v = s.viewport.view_toggles.clone();
    ui.horizontal_wrapped(|ui| {
        if cx.st.barra_visible("Archivo") {
            for (i, a, c) in [("new", "Nuevo", "file.new"), ("open", "Abrir", "file.open"), ("save", "Guardar", "file.save")] {
                boton_accion(ui, cx, admitidas, i, a, c);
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
                boton_accion(ui, cx, admitidas, i, a, c);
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
            // un motor que devuelve un traceback largo no debe desbordar la barra: se corta y el texto entero sale al pasar el puntero
            let ultima = r.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or(r.as_str());
            ui.add(egui::Label::new(egui::RichText::new(format!("Rechazado: {ultima}")).color(tema::CABEZAL)).truncate()).on_hover_text(r.as_str());
        } else if let Some(a) = avisos.last() {
            ui.label(egui::RichText::new(&a.text).color(tema::TEXTO_TENUE));
        } else if let Some(u) = &s.undo_state.undo_label {
            ui.label(egui::RichText::new(format!("Ultima accion: {u}")).color(tema::TEXTO_TENUE));
        } else {
            ui.label(egui::RichText::new("Listo").color(tema::TEXTO_TENUE));
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            // la sesion: nombre, version y si hay cambios sin guardar (o por que no hay sesion); no es un aviso que se retire solo
            let sesion = texto_de_sesion_de(s);
            if !sesion.is_empty() {
                let color = if s.session.dirty || s.session.rejected.is_some() { tema::CABEZAL } else { tema::TEXTO_TENUE };
                let l = ui.add(egui::Label::new(egui::RichText::new(&sesion).small().color(color)).truncate()).on_hover_text(sesion.as_str());
                crate::estado::registrar("barra:sesion", l.rect);
                ui.separator();
            }
            ui.label(egui::RichText::new(format!("{}  |  {}x{}  |  {} fps", s.workspaces.active, s.scene_meta.resolution.0, s.scene_meta.resolution.1, s.scene_meta.fps)).monospace().small());
            ui.separator();
            ui.label(egui::RichText::new(&s.messages.extension_status).small().color(tema::TEXTO_TENUE));
        });
    });
}
