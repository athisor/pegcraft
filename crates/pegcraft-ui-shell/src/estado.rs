//! Estado local de la interfaz (lo que NO pertenece al motor: zoom del grafo, pestanas, texto de busqueda...) y utilidades
//! compartidas por los paneles.
//!
//! Regla: ningun panel muta la escena. Todo cambio del motor sale como `UiCommand` por `Cx::cmd`; el estado de aqui solo
//! guarda gestos en curso y preferencias de presentacion.

use crate::catalogo::BARRAS;
use crate::iconos::iconos;
use crate::tema;
use egui::{Color32, Rect, Response, Sense, TextureHandle, TextureOptions, Ui, Vec2};
use pegcraft_ui_contract::{FrameImage, PropertyValue, StudioSnapshot, UiCommand};
use std::collections::HashMap;

/// Gesto del grafo de nodos en curso.
#[derive(Debug, Clone, Default)]
pub struct GrafoUi {
    pub zoom: f32,
    pub pan: Vec2,
    pub angulado: bool,
    pub busqueda: String,
    pub inicializado: bool,
    pub ambito: Vec<String>,
    /// Nodo que se arrastra y desplazamiento acumulado en coordenadas del grafo.
    pub arrastre: Option<(Vec<(String, [f32; 2])>, Vec2)>,
    /// Cable que se esta tirando desde un puerto de salida: `(nodo, puerto)`.
    pub cable: Option<(String, usize)>,
    pub cable_sel: Option<usize>,
    pub insercion_rapida: Option<String>,
    pub ajustar: bool,
    pub banda: Option<(egui::Pos2, egui::Pos2)>,
    pub zoom_forzado: Option<f32>,
    pub centro_vista: [f32; 2],
    pub tam_vista: Vec2,
}

#[derive(Debug, Clone, Default)]
pub struct CamaraUi {
    /// Gesto de transformacion de la seleccion: acumulado (para decidir cuando es un arrastre real).
    pub arrastrando: bool,
}

pub struct UiState {
    pub enfocado: Option<&'static str>,
    pub barras: [bool; 5],
    pub grafo: GrafoUi,
    pub camara: CamaraUi,
    pub lib_categoria: Option<String>,
    pub lib_busqueda: String,
    pub subs_busqueda: String,
    pub color_vista: u8,
    pub xsheet_vista: u8,
    pub consola: String,
    pub consola_hist: Vec<String>,
    pub log_niveles: [bool; 3],
    pub flyout: Option<&'static str>,
    pub expandidas: HashMap<String, bool>,
    pub valor_inicial: HashMap<(String, String), PropertyValue>,
    pub ancho_cuadro: f32,
    pub texturas: HashMap<String, (usize, TextureHandle)>,
    pub acerca: bool,
    pub atajos: bool,
    pub ultimo_rechazo: Option<String>,
    pub salir: bool,
    /// Ultima orden de un borrador en curso, en su version `commit = true`: se envia al soltar el puntero.
    pub borrador: Option<UiCommand>,
    pub desacoplar: bool,
    pub curva_canal: Option<String>,
    pub celda_popup: Option<(String, u32)>,
    pub hoja_iconos: bool,
    pub favoritos: std::collections::BTreeSet<String>,
    pub ctrl_filtro: String,
    /// El puntero esta sobre la vista de nodos (sus teclas A, D y T tienen prioridad sobre los atajos de herramienta).
    pub sobre_nodos: bool,
}

impl Default for UiState {
    fn default() -> Self {
        UiState {
            enfocado: None,
            barras: [true; 5],
            grafo: GrafoUi::default(),
            camara: CamaraUi::default(),
            lib_categoria: None,
            lib_busqueda: String::new(),
            subs_busqueda: String::new(),
            color_vista: 0,
            xsheet_vista: 0,
            consola: String::new(),
            consola_hist: Vec::new(),
            log_niveles: [true; 3],
            flyout: None,
            expandidas: HashMap::new(),
            valor_inicial: HashMap::new(),
            ancho_cuadro: 14.0,
            texturas: HashMap::new(),
            acerca: false,
            atajos: false,
            ultimo_rechazo: None,
            salir: false,
            borrador: None,
            desacoplar: false,
            curva_canal: None,
            celda_popup: None,
            hoja_iconos: false,
            favoritos: std::collections::BTreeSet::new(),
            ctrl_filtro: String::new(),
            sobre_nodos: false,
        }
    }
}

impl UiState {
    pub fn barra_visible(&self, nombre: &str) -> bool {
        BARRAS.iter().position(|b| *b == nombre).map(|i| self.barras[i]).unwrap_or(true)
    }
    pub fn barras_estado(&self) -> Vec<(&'static str, bool)> {
        BARRAS.iter().enumerate().map(|(i, b)| (*b, self.barras[i])).collect()
    }

    /// Textura de una imagen del contrato; se vuelve a subir solo si cambiaron los pixeles.
    pub fn textura(&mut self, ctx: &egui::Context, clave: &str, img: &FrameImage, opciones: TextureOptions) -> egui::TextureId {
        let ptr = img.pixels.as_ptr() as usize ^ ((img.width as usize) << 40) ^ img.pixels.len();
        if let Some((p, t)) = self.texturas.get(clave) {
            if *p == ptr {
                return t.id();
            }
        }
        let ci = egui::ColorImage::from_rgba_unmultiplied([img.width as usize, img.height as usize], &img.pixels);
        let h = ctx.load_texture(clave, ci, opciones);
        let id = h.id();
        self.texturas.insert(clave.to_string(), (ptr, h));
        id
    }
}

/// Contexto que reciben los paneles: instantanea de solo lectura, estado local y cola de comandos.
pub struct Cx<'a> {
    pub s: &'a StudioSnapshot,
    pub st: &'a mut UiState,
    pub cmds: &'a mut Vec<UiCommand>,
}

impl Cx<'_> {
    pub fn cmd(&mut self, c: UiCommand) {
        self.cmds.push(c);
    }
    /// Envia un borrador (`commit = false`) y recuerda su version final para soltar el puntero.
    pub fn borrador(&mut self, draft: UiCommand, fin: UiCommand) {
        self.cmds.push(draft);
        self.st.borrador = Some(fin);
    }
}

// ---------------------------------------------------------------- widgets

thread_local! {
    static REGISTRO: std::cell::RefCell<Vec<(String, Rect)>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// Anota el rectangulo en pantalla de un elemento interactivo de este cuadro (lo usan las pruebas para apuntarle gestos).
pub fn registrar(nombre: impl Into<String>, rect: Rect) {
    REGISTRO.with(|r| r.borrow_mut().push((nombre.into(), rect)));
}

pub fn limpiar_registro() {
    REGISTRO.with(|r| r.borrow_mut().clear());
}

/// Rectangulo registrado con ese nombre en el ultimo cuadro.
pub fn rect_de(nombre: &str) -> Option<Rect> {
    REGISTRO.with(|r| r.borrow().iter().rev().find(|(n, _)| n == nombre).map(|(_, r)| *r))
}

/// Nombres registrados que empiezan por `prefijo`.
pub fn registrados(prefijo: &str) -> Vec<(String, Rect)> {
    REGISTRO.with(|r| r.borrow().iter().filter(|(n, _)| n.starts_with(prefijo)).cloned().collect())
}

/// Boton cuadrado con icono. `marcado` lo pinta como activo.
pub fn boton_icono(ui: &mut Ui, icono: &str, lado: f32, marcado: bool, ayuda: &str) -> Response {
    let (rect, r) = ui.allocate_exact_size(Vec2::splat(lado), Sense::click());
    registrar(format!("btn:{ayuda}"), rect);
    pintar_boton(ui, &r, rect, icono, marcado);
    r.on_hover_text(ayuda)
}

pub fn pintar_boton(ui: &Ui, r: &Response, rect: Rect, icono: &str, marcado: bool) {
    let fondo = if marcado {
        tema::ACENTO.gamma_multiply(0.45)
    } else if r.hovered() {
        tema::PANEL_ALTO
    } else {
        Color32::TRANSPARENT
    };
    ui.painter().rect_filled(rect, 3.0, fondo);
    if marcado {
        ui.painter().rect_stroke(rect, 3.0, egui::Stroke::new(1.0, tema::ACENTO), egui::StrokeKind::Inside);
    }
    let color = if ui.is_enabled() { tema::TEXTO } else { tema::TEXTO_TENUE };
    iconos().pintar(ui.painter(), rect.shrink(rect.width() * 0.2), icono, color);
}

/// Etiqueta tenue de seccion.
pub fn seccion(ui: &mut Ui, texto: &str) {
    ui.label(egui::RichText::new(texto).color(tema::TEXTO_TENUE).small());
}

/// Edita un `PropertyValue` segun el tipo de control. Devuelve `(nuevo valor, es_borrador)` si cambio.
pub fn editar_valor(ui: &mut Ui, kind: &pegcraft_ui_contract::ControlKind, valor: &PropertyValue) -> Option<(PropertyValue, bool)> {
    use pegcraft_ui_contract::ControlKind as K;
    match (kind, valor) {
        (K::Toggle, PropertyValue::Bool(b)) => {
            let mut v = *b;
            if ui.checkbox(&mut v, "").changed() {
                return Some((PropertyValue::Bool(v), false));
            }
        }
        (K::Slider { min, max, step }, PropertyValue::Float(f)) => {
            let mut v = *f;
            let r = ui.add(egui::Slider::new(&mut v, *min..=*max).step_by(*step));
            if r.changed() {
                return Some((PropertyValue::Float(v), r.dragged()));
            }
        }
        (K::Slider { min, max, step }, PropertyValue::Int(i)) => {
            let mut v = *i;
            let r = ui.add(egui::Slider::new(&mut v, (*min as i64)..=(*max as i64)).step_by(step.max(1.0)));
            if r.changed() {
                return Some((PropertyValue::Int(v), r.dragged()));
            }
        }
        (K::Number { min, max, step }, PropertyValue::Float(f)) => {
            let mut v = *f;
            let r = ui.add(egui::DragValue::new(&mut v).range(*min..=*max).speed(*step));
            if r.changed() {
                return Some((PropertyValue::Float(v), r.dragged()));
            }
        }
        (K::Number { min, max, step }, PropertyValue::Int(i)) => {
            let mut v = *i;
            let r = ui.add(egui::DragValue::new(&mut v).range(*min as i64..=*max as i64).speed(step.max(1.0)));
            if r.changed() {
                return Some((PropertyValue::Int(v), r.dragged()));
            }
        }
        (K::Combo { options }, PropertyValue::Text(t)) | (K::Preset { options }, PropertyValue::Text(t)) => {
            let mut nuevo = None;
            egui::ComboBox::from_id_salt(ui.next_auto_id()).selected_text(t).show_ui(ui, |ui| {
                for o in options {
                    if ui.selectable_label(o == t, o).clicked() {
                        nuevo = Some(o.clone());
                    }
                }
            });
            if let Some(n) = nuevo {
                return Some((PropertyValue::Text(n), false));
            }
        }
        (K::Preset { options }, PropertyValue::Float(f)) => {
            let mut nuevo = None;
            ui.horizontal_wrapped(|ui| {
                for o in options {
                    let v: f64 = o.parse().unwrap_or(0.0);
                    if ui.selectable_label((v - f).abs() < 1e-9, o).clicked() {
                        nuevo = Some(v);
                    }
                }
            });
            if let Some(n) = nuevo {
                return Some((PropertyValue::Float(n), false));
            }
        }
        (K::Preset { options }, PropertyValue::Int(f)) => {
            let mut nuevo = None;
            ui.horizontal_wrapped(|ui| {
                for o in options {
                    let v: i64 = o.parse().unwrap_or(0);
                    if ui.selectable_label(v == *f, o).clicked() {
                        nuevo = Some(v);
                    }
                }
            });
            if let Some(n) = nuevo {
                return Some((PropertyValue::Int(n), false));
            }
        }
        (K::Color, PropertyValue::Rgba(c)) => {
            let mut v = Color32::from_rgba_unmultiplied(c[0], c[1], c[2], c[3]);
            let r = ui.color_edit_button_srgba(&mut v);
            if r.changed() {
                let [r8, g8, b8, a8] = v.to_srgba_unmultiplied();
                return Some((PropertyValue::Rgba([r8, g8, b8, a8]), false));
            }
        }
        (_, PropertyValue::Point(p)) => {
            let mut v = *p;
            let mut ch = false;
            ui.horizontal(|ui| {
                ch |= ui.add(egui::DragValue::new(&mut v[0]).speed(0.5)).changed();
                ch |= ui.add(egui::DragValue::new(&mut v[1]).speed(0.5)).changed();
            });
            if ch {
                return Some((PropertyValue::Point(v), true));
            }
        }
        (_, PropertyValue::Text(t)) => {
            let mut v = t.clone();
            let r = ui.text_edit_singleline(&mut v);
            if r.lost_focus() && v != *t {
                return Some((PropertyValue::Text(v), false));
            }
        }
        (_, v) => {
            ui.label(format!("{v:?}"));
        }
    }
    None
}
