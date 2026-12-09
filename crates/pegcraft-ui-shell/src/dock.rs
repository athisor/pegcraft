//! Disposicion de los espacios de trabajo sobre `egui_dock` (pestanas, divisores, ventanas flotantes).
//!
//! El contrato solo dice QUE paneles estan abiertos en cada espacio (`WorkspaceState::open_panels`); donde van lo decide la
//! interfaz con las disposiciones de aqui. El usuario puede reacomodar y desprender pestanas: eso se conserva por espacio
//! hasta `ResetWorkspace`.

use egui_dock::{DockState, NodeIndex, Split};
use pegcraft_ui_contract::panels::*;

pub type Panel = &'static str;

#[derive(Debug, Clone, PartialEq)]
pub enum Spec {
    Hoja(Vec<Panel>),
    /// `horizontal`: `a` a la izquierda y `b` a la derecha; si no, `a` arriba y `b` abajo. `fraccion` es la parte de `a`.
    Dividir { horizontal: bool, fraccion: f32, a: Box<Spec>, b: Box<Spec> },
}

fn t(p: &[Panel]) -> Spec {
    Spec::Hoja(p.to_vec())
}
fn h(fraccion: f32, a: Spec, b: Spec) -> Spec {
    Spec::Dividir { horizontal: true, fraccion, a: Box::new(a), b: Box::new(b) }
}
fn v(fraccion: f32, a: Spec, b: Spec) -> Spec {
    Spec::Dividir { horizontal: false, fraccion, a: Box::new(a), b: Box::new(b) }
}

/// Disposicion de un espacio de trabajo predefinido.
pub fn disposicion(espacio: &str) -> Spec {
    match espacio {
        // Visor grande al centro; derecha arriba controlador/sustituciones/curvas y abajo paletas/registro; abajo linea de tiempo y biblioteca.
        "Default" => h(
            0.78,
            v(0.68, h(0.06, t(&[TOOLBAR]), t(&[CAMERA])), t(&[TIMELINE, NODE_LIBRARY])),
            v(0.5, t(&[TOOL_PROPERTIES, CONTROLLERS, SUBSTITUTIONS, CURVES]), t(&[COLOUR, MESSAGE_LOG])),
        ),
        // Linea de tiempo dominante arriba, visor debajo, columna derecha con propiedades de herramienta, paletas y vista de nodos.
        "Animating" => h(
            0.74,
            v(0.40, t(&[TIMELINE, CURVES]), h(0.07, t(&[TOOLBAR]), t(&[CAMERA]))),
            v(0.3, t(&[TOOL_PROPERTIES]), v(0.4, t(&[COLOUR]), t(&[NODE_VIEW]))),
        ),
        // Visor y vista de nodos lado a lado, propiedades a la derecha.
        "Compositing" => h(0.78, v(0.66, h(0.5, t(&[CAMERA]), t(&[NODE_VIEW])), t(&[TIMELINE, NODE_LIBRARY, TOP_VIEW])), t(&[NODE_PROPERTIES])),
        // Visor amplio con la carta de rodaje y propiedades de herramienta a la derecha.
        "Hand-Drawn" => h(
            0.74,
            v(0.74, h(0.07, t(&[TOOLBAR]), t(&[CAMERA, DRAWING_VIEW])), t(&[TIMELINE])),
            v(0.45, t(&[XSHEET]), v(0.5, t(&[TOOL_PROPERTIES]), t(&[COLOUR]))),
        ),
        // Consola dominante, visor compacto y registro de mensajes.
        "Scripting" => v(0.8, h(0.6, t(&[CONSOLE]), v(0.55, t(&[CAMERA]), t(&[MESSAGE_LOG]))), t(&[TIMELINE])),
        _ => t(&ALL_PANELS),
    }
}

/// Quita de la disposicion lo que no esta abierto; descarta las ramas que quedan vacias.
pub fn podar(spec: &Spec, abiertos: &[String]) -> Option<Spec> {
    match spec {
        Spec::Hoja(ps) => {
            let v: Vec<Panel> = ps.iter().copied().filter(|p| abiertos.iter().any(|a| a == p)).collect();
            if v.is_empty() {
                None
            } else {
                Some(Spec::Hoja(v))
            }
        }
        Spec::Dividir { horizontal, fraccion, a, b } => match (podar(a, abiertos), podar(b, abiertos)) {
            (Some(a), Some(b)) => Some(Spec::Dividir { horizontal: *horizontal, fraccion: *fraccion, a: Box::new(a), b: Box::new(b) }),
            (Some(x), None) | (None, Some(x)) => Some(x),
            (None, None) => None,
        },
    }
}

fn primeras(spec: &Spec) -> Vec<Panel> {
    match spec {
        Spec::Hoja(p) => p.clone(),
        Spec::Dividir { a, .. } => primeras(a),
    }
}

fn crecer(dock: &mut DockState<Panel>, nodo: NodeIndex, spec: &Spec) {
    if let Spec::Dividir { horizontal, fraccion, a, b } = spec {
        let dir = if *horizontal { Split::Right } else { Split::Below };
        let [viejo, nuevo] = dock.main_surface_mut().split_tabs(nodo, dir, *fraccion, primeras(b));
        crecer(dock, viejo, a);
        crecer(dock, nuevo, b);
    }
}

/// Arma el `DockState` de un espacio con los paneles abiertos. Los abiertos que la disposicion no nombra van a la primera hoja.
pub fn construir(espacio: &str, abiertos: &[String]) -> DockState<Panel> {
    let spec = podar(&disposicion(espacio), abiertos);
    let mut dock = match &spec {
        Some(s) => DockState::new(primeras(s)),
        None => DockState::new(vec![]),
    };
    if let Some(s) = &spec {
        crecer(&mut dock, NodeIndex::root(), s);
    }
    reconciliar(&mut dock, abiertos);
    dock
}

pub fn paneles_en(dock: &DockState<Panel>) -> Vec<Panel> {
    dock.iter_all_tabs().map(|(_, p)| *p).collect()
}

/// Deja en el dock exactamente los paneles abiertos del contrato: quita los cerrados y agrega los que faltan.
pub fn reconciliar(dock: &mut DockState<Panel>, abiertos: &[String]) {
    dock.retain_tabs(|p| abiertos.iter().any(|a| a == p));
    let presentes = paneles_en(dock);
    for a in abiertos {
        if let Some(p) = ALL_PANELS.iter().copied().find(|p| p == a) {
            if !presentes.contains(&p) {
                dock.push_to_first_leaf(p);
            }
        }
    }
}
