//! Linea de comandos del shell: abrir la ventana o capturar un estado a PNG (`--screenshot`) sin intervencion manual.
//!
//! El shell no sabe de que motor viene el backend: quien lo arma (un binario) le pasa un `Shell` y los argumentos ya
//! interpretados. Los escenarios de captura solo usan `UiCommand`, como lo haria un usuario.

use crate::iconos::{atribucion_md, iconos, manifiesto};
use crate::tema;
use crate::Shell;
use egui::{Align2, FontId, Pos2, Rect, Vec2};
use pegcraft_ui_contract::{StudioSnapshot, UiCommand};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

#[derive(Debug, Clone, Default)]
pub struct Args {
    pub screenshot: Option<PathBuf>,
    pub workspace: Option<String>,
    pub select: Vec<String>,
    pub tool: Option<String>,
    pub frame: Option<u32>,
    pub enter: Option<String>,
    pub flotantes: Vec<String>,
    pub zoom_grafo: Option<f32>,
    pub flyout: Option<String>,
    pub capa: Option<String>,
    pub tamano: Option<(u32, u32)>,
    pub hoja_iconos: Option<PathBuf>,
    pub atribucion_iconos: Option<PathBuf>,
    pub paneles_extra: Vec<String>,
    pub ayuda: bool,
    /// Abre la ventana de propiedades de capa; `props_tab` elige su pestana (id de seccion).
    pub propiedades: bool,
    pub props_tab: Option<String>,
    /// Argumentos que el shell no conoce (los interpreta el binario: por ejemplo `--abrir`).
    pub resto: Vec<String>,
}

pub const AYUDA: &str = "\
Opciones del shell:
  --screenshot <ruta.png>    captura la ventana a PNG y sale
  --workspace <nombre>       Default, Animating, Compositing, Hand-Drawn o Scripting
  --select <nodo>            selecciona un nodo (id o nombre); se puede repetir
  --enter <grupo>            entra en un grupo del grafo antes de seleccionar
  --tool <id>                herramienta activa (por ejemplo brush, transform)
  --frame <n>                fotograma actual
  --capa <id>                selecciona una capa
  --float <panel>            desprende un panel a una ventana flotante; se puede repetir
  --open-panel <panel>       abre un panel del catalogo (SetPanelOpen)
  --flyout <grupo>           muestra el flyout de un grupo de herramientas (grp_brush...)
  --zoom-grafo <z>           zoom inicial de la vista de nodos
  --propiedades              abre la ventana de propiedades de capa (con --props-tab <id> elige la pestana)
  --size <ancho>x<alto>     tamano de la ventana (por omision 1600x900)
  --hoja-iconos <ruta.png>   captura la hoja de contacto de los iconos
  --atribucion-iconos <md>   escribe ATRIBUCION.md de los iconos desde el manifiesto y sale
  --help                     esta ayuda
";

pub fn parsear(args: &[String]) -> Result<Args, String> {
    let mut a = Args::default();
    let mut i = 0;
    let val = |i: &mut usize, nombre: &str| -> Result<String, String> {
        *i += 1;
        args.get(*i).cloned().ok_or_else(|| format!("{nombre} necesita un valor"))
    };
    while i < args.len() {
        let k = args[i].as_str();
        match k {
            "--screenshot" => a.screenshot = Some(PathBuf::from(val(&mut i, k)?)),
            "--workspace" => a.workspace = Some(val(&mut i, k)?),
            "--select" => a.select.push(val(&mut i, k)?),
            "--enter" => a.enter = Some(val(&mut i, k)?),
            "--tool" => a.tool = Some(val(&mut i, k)?),
            "--frame" => a.frame = Some(val(&mut i, k)?.parse().map_err(|_| "--frame: entero esperado".to_string())?),
            "--capa" => a.capa = Some(val(&mut i, k)?),
            "--float" => a.flotantes.push(val(&mut i, k)?),
            "--open-panel" => a.paneles_extra.push(val(&mut i, k)?),
            "--flyout" => a.flyout = Some(val(&mut i, k)?),
            "--zoom-grafo" => a.zoom_grafo = Some(val(&mut i, k)?.parse().map_err(|_| "--zoom-grafo: numero esperado".to_string())?),
            "--size" => {
                let v = val(&mut i, k)?;
                let (w, h) = v.split_once('x').ok_or("--size: use ANCHOxALTO")?;
                a.tamano = Some((w.parse().map_err(|_| "--size: ancho invalido")?, h.parse().map_err(|_| "--size: alto invalido")?));
            }
            "--hoja-iconos" => a.hoja_iconos = Some(PathBuf::from(val(&mut i, k)?)),
            "--atribucion-iconos" => a.atribucion_iconos = Some(PathBuf::from(val(&mut i, k)?)),
            "--propiedades" => a.propiedades = true,
            "--props-tab" => a.props_tab = Some(val(&mut i, k)?),
            "--help" | "-h" => a.ayuda = true,
            otro => {
                a.resto.push(otro.to_string());
            }
        }
        i += 1;
    }
    Ok(a)
}

fn buscar_nodo(s: &StudioSnapshot, clave: &str) -> Option<String> {
    s.node_graph.nodes.iter().find(|n| n.id == clave || n.name == clave).map(|n| n.id.clone())
}

/// Lleva el shell al estado pedido por los argumentos usando solo `UiCommand`.
pub fn aplicar_escenario(shell: &mut Shell, a: &Args) -> Vec<String> {
    let mut avisos = Vec::new();
    let cmd = |shell: &mut Shell, c: UiCommand, avisos: &mut Vec<String>| {
        let r = shell.dispatch(c.clone());
        if r.is_rejected() {
            avisos.push(format!("{} rechazado: {r:?}", c.variant_name()));
        }
    };
    if let Some(w) = &a.workspace {
        cmd(shell, UiCommand::SwitchWorkspace(w.clone()), &mut avisos);
    }
    for p in &a.paneles_extra {
        cmd(shell, UiCommand::SetPanelOpen { panel_id: p.clone(), open: true }, &mut avisos);
    }
    if let Some(g) = &a.enter {
        match buscar_nodo(shell.snapshot(), g) {
            Some(id) => cmd(shell, UiCommand::EnterGroup(id), &mut avisos),
            None => avisos.push(format!("grupo {g} no encontrado")),
        }
    }
    if !a.select.is_empty() {
        let ids: Vec<String> = a.select.iter().filter_map(|c| buscar_nodo(shell.snapshot(), c)).collect();
        if ids.len() != a.select.len() {
            avisos.push("algun nodo de --select no existe en el ambito visible".into());
        }
        cmd(shell, UiCommand::SelectNodes(ids), &mut avisos);
    }
    if let Some(c) = &a.capa {
        cmd(shell, UiCommand::SelectLayer(Some(c.clone())), &mut avisos);
    }
    if let Some(t) = &a.tool {
        cmd(shell, UiCommand::SelectTool(t.clone()), &mut avisos);
    }
    if let Some(f) = a.frame {
        cmd(shell, UiCommand::SetFrame(f), &mut avisos);
    }
    for p in &a.flotantes {
        if !shell.desacoplar(p) {
            avisos.push(format!("el panel {p} no esta abierto en este espacio"));
        }
    }
    if let Some(z) = a.zoom_grafo {
        shell.st.grafo.zoom_forzado = Some(z);
    }
    if a.propiedades {
        shell.st.props_abierta = true;
        shell.st.props_tab = a.props_tab.clone();
    }
    if let Some(g) = &a.flyout {
        shell.st.flyout = crate::catalogo::GRUPOS.iter().find(|x| x.id == g).map(|x| x.id);
    }
    avisos
}

/// Guarda una imagen RGBA en PNG.
pub fn guardar_png(ruta: &Path, img: &egui::ColorImage) -> Result<(), String> {
    if let Some(d) = ruta.parent() {
        if !d.as_os_str().is_empty() {
            std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
        }
    }
    let f = std::fs::File::create(ruta).map_err(|e| format!("{}: {e}", ruta.display()))?;
    let mut enc = png::Encoder::new(std::io::BufWriter::new(f), img.width() as u32, img.height() as u32);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    let mut w = enc.write_header().map_err(|e| e.to_string())?;
    let bytes: Vec<u8> = img.pixels.iter().flat_map(|c| c.to_srgba_unmultiplied()).collect();
    w.write_image_data(&bytes).map_err(|e| e.to_string())?;
    Ok(())
}

/// Dibuja la hoja de contacto de los iconos (todos, agrupados por categoria, con su nombre).
pub fn dibujar_hoja_iconos(ui: &mut egui::Ui) {
    let m = manifiesto();
    let mut cats: Vec<String> = m.iter().map(|e| e.categoria.clone()).collect();
    cats.sort();
    cats.dedup();
    egui::CentralPanel::default().frame(egui::Frame::NONE.fill(tema::FONDO)).show(ui, |ui| {
        let ancho = ui.available_width();
        let mut y = 16.0;
        let rect = ui.max_rect();
        let p = ui.painter().clone();
        for c in cats {
            p.text(Pos2::new(rect.left() + 16.0, rect.top() + y), Align2::LEFT_TOP, &c, FontId::proportional(14.0), tema::ACENTO);
            y += 22.0;
            let mut x = 16.0;
            for e in m.iter().filter(|e| e.categoria == c) {
                if x + 96.0 > ancho {
                    x = 16.0;
                    y += 76.0;
                }
                let r = Rect::from_min_size(Pos2::new(rect.left() + x, rect.top() + y), Vec2::new(90.0, 68.0));
                p.rect_filled(r, 4.0, tema::PANEL_ALTO);
                iconos().pintar(&p, Rect::from_center_size(r.center_top() + Vec2::new(0.0, 22.0), Vec2::splat(30.0)), &e.nombre, tema::TEXTO);
                p.text(r.center_bottom() - Vec2::new(0.0, 7.0), Align2::CENTER_CENTER, recortar(&e.nombre, 15), FontId::proportional(9.5), tema::TEXTO_TENUE);
                x += 96.0;
            }
            y += 88.0;
        }
    });
}

fn recortar(s: &str, n: usize) -> String {
    if s.chars().count() <= n {
        s.to_string()
    } else {
        format!("{}.", s.chars().take(n - 1).collect::<String>())
    }
}

enum Modo {
    Shell(Box<Shell>),
    Hoja,
}

struct Ejecucion {
    modo: Modo,
    destino: Option<PathBuf>,
    cuadros: u32,
    pedida: bool,
    lista: Arc<AtomicBool>,
    resultado: Arc<Mutex<Option<Result<(), String>>>>,
}

impl eframe::App for Ejecucion {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        match &mut self.modo {
            Modo::Shell(s) => s.ui(ui),
            Modo::Hoja => {
                tema::aplicar(ui.ctx());
                dibujar_hoja_iconos(ui)
            }
        }
        self.cuadros += 1;
        let ctx = ui.ctx().clone();
        if let Some(ruta) = self.destino.clone() {
            // unos cuadros para que el layout se asiente (las ventanas y los menus tardan un cuadro en medirse)
            if self.cuadros == 8 && !self.pedida {
                self.pedida = true;
                let (lista, res) = (self.lista.clone(), self.resultado.clone());
                ctx.request_screenshot(move |img| {
                    *res.lock().unwrap() = Some(guardar_png(&ruta, &img));
                    lista.store(true, Ordering::SeqCst);
                });
            }
            if self.lista.load(Ordering::SeqCst) {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            } else if self.cuadros > 400 {
                *self.resultado.lock().unwrap() = Some(Err("la captura no llego en 400 cuadros".into()));
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            ctx.request_repaint();
        }
    }
}

/// Abre la ventana (o captura a PNG si hay `--screenshot` / `--hoja-iconos`). Bloquea hasta que se cierra.
pub fn ejecutar(mut shell: Shell, a: &Args) -> Result<(), String> {
    if let Some(md) = &a.atribucion_iconos {
        std::fs::write(md, atribucion_md()).map_err(|e| e.to_string())?;
        return Ok(());
    }
    let avisos = aplicar_escenario(&mut shell, a);
    for av in avisos {
        eprintln!("aviso: {av}");
    }
    let (w, h) = a.tamano.unwrap_or((1600, 900));
    let (modo, destino) = match &a.hoja_iconos {
        Some(r) => (Modo::Hoja, Some(r.clone())),
        None => (Modo::Shell(Box::new(shell)), a.screenshot.clone()),
    };
    let resultado = Arc::new(Mutex::new(None));
    let app = Ejecucion { modo, destino, cuadros: 0, pedida: false, lista: Arc::new(AtomicBool::new(false)), resultado: resultado.clone() };
    let opciones = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([w as f32, h as f32]).with_title("pegcraft - estudio"),
        ..Default::default()
    };
    eframe::run_native("pegcraft-estudio", opciones, Box::new(move |_cc| Ok(Box::new(app)))).map_err(|e| e.to_string())?;
    let r = resultado.lock().unwrap().take();
    match r {
        Some(r) => r,
        None => Ok(()),
    }
}
