//! `scene_ir` v1.3: contrato del lienzo 2D ya resuelto y su rasterizador CPU.
//!
//! La especificacion normativa esta en `docs/formato/scene-ir.md`; cada operacion de este
//! crate sale de ese documento y no de ninguna heuristica externa. El crate no sabe nada del
//! origen de la escena: solo compone formas, grupos, mattes, mezclas, desenfoque y degradados.
//!
//! Hay dos rasterizadores con la misma semantica: el rapido (capas acotadas, el de uso normal) y el lento de
//! referencia (una capa del lienzo completo por nodo), que se conserva para compararlos.

mod cache;
pub mod tiempos;
mod desenfoque;
mod fast;
mod imagen;
mod layer;
mod linea;
mod model;
mod raster;
pub mod sintetica;

pub use cache::CacheImagenes;
pub use fast::{fija_hilos, limpia_hilo, render_fast};
pub use imagen::{base64_decodifica, Pixels};
pub use model::{
    parse_color, Affine, Blend, Canvas, Cap, Desenfoque, EllipseGeom, Fill, FillRule, Geometry, Group, ImageFilter, ImageNode, ImageRepeat, ImageSource, Join, Matte, MatteMode,
    Node, Paint, Piece, RectGeom, Scene, Shape, Stop, Stroke, StrokeProfile, VERSION,
};
pub use raster::{render_slow, Image};

/// Rasterizador a usar. `Rapido` (capas acotadas) es el de uso normal; `Lento` es la referencia de lienzo completo.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Motor {
    #[default]
    Rapido,
    Lento,
}

/// Rasteriza una escena con el rasterizador rapido.
pub fn render(scene: &Scene) -> Result<Image, String> {
    render_con(scene, Motor::Rapido)
}

/// Rasteriza una escena con el motor indicado.
pub fn render_con(scene: &Scene, motor: Motor) -> Result<Image, String> {
    match motor {
        Motor::Rapido => render_fast(scene),
        Motor::Lento => render_slow(scene),
    }
}

/// Lee un `scene_ir` desde texto JSON y lo valida. Un nodo `image` con fuente `path` necesita una carpeta base: ver `parse_en`.
pub fn parse(json: &str) -> Result<Scene, String> {
    parse_en(json, None)
}

/// Como `parse`, resolviendo las fuentes `path` de los nodos `image` (PNG) relativas a `base`.
pub fn parse_en(json: &str, base: Option<&std::path::Path>) -> Result<Scene, String> {
    parse_con(json, base, None)
}

/// Como `parse_en`; con `cache`, las imagenes repetidas entre documentos se decodifican una sola vez.
pub fn parse_con(json: &str, base: Option<&std::path::Path>, cache: Option<&CacheImagenes>) -> Result<Scene, String> {
    let _lectura = tiempos::etapa(tiempos::Etapa::Lectura);
    let mut scene: Scene = serde_json::from_str(json).map_err(|e| format!("scene_ir: JSON invalido: {e}"))?;
    scene.validate()?;
    {
        let _imagenes = tiempos::etapa(tiempos::Etapa::Imagenes);
        scene.resolve_images_con(base, cache)?;
    }
    Ok(scene)
}

/// Lee, valida y rasteriza un `scene_ir` dado como texto JSON.
pub fn render_json(json: &str) -> Result<Image, String> {
    render(&parse(json)?)
}

/// Igual que `render_json`, eligiendo el motor.
pub fn render_json_con(json: &str, motor: Motor) -> Result<Image, String> {
    render_con(&parse(json)?, motor)
}

/// Igual que `render_json_con`, con la carpeta base de las imagenes `path`.
pub fn render_json_en(json: &str, motor: Motor, base: Option<&std::path::Path>) -> Result<Image, String> {
    render_con(&parse_en(json, base)?, motor)
}
