//! Los paneles del catalogo. Cada uno dibuja desde la instantanea y emite `UiCommand`; ninguno toca el motor.

pub mod camara;
pub mod contexto;
pub mod herramientas;
pub mod nodos;
pub mod tiempo;

use crate::estado::Cx;
use egui::Ui;
use pegcraft_ui_contract::panels::*;

/// Dibuja el panel `id` dentro de `ui`.
pub fn dibujar(ui: &mut Ui, cx: &mut Cx, id: &str) {
    match id {
        CAMERA => camara::mostrar(ui, cx),
        TOOLBAR => herramientas::barra(ui, cx),
        TOOL_PROPERTIES => herramientas::propiedades(ui, cx),
        NODE_VIEW => nodos::vista(ui, cx),
        NODE_LIBRARY => nodos::biblioteca(ui, cx),
        NODE_PROPERTIES => nodos::propiedades(ui, cx),
        TIMELINE => tiempo::linea_de_tiempo(ui, cx),
        XSHEET => tiempo::xsheet(ui, cx),
        CURVES => tiempo::curvas(ui, cx),
        SUBSTITUTIONS => contexto::sustituciones(ui, cx),
        COLOUR => contexto::color(ui, cx),
        CONTROLLERS => contexto::controladores(ui, cx),
        DRAWING_VIEW => contexto::vista_dibujo(ui, cx),
        TOP_VIEW => contexto::vista_cenital(ui, cx),
        MESSAGE_LOG => contexto::registro(ui, cx),
        CONSOLE => contexto::consola(ui, cx),
        otro => {
            ui.label(format!("Panel desconocido: {otro}"));
        }
    }
}
