//! Modelo de datos de `scene_ir` v1, v1.1, v1.2 y v1.3 (ver `docs/formato/scene-ir.md`).

use crate::cache::CacheImagenes;
use crate::imagen::{self, Pixels};
use serde::Deserialize;
use std::path::Path;
use std::sync::Arc;

/// Version mas reciente del contrato que implementa este crate (se aceptan `1`, `1.1`, `1.2` y `1.3`).
pub const VERSION: f64 = 1.3;

/// Versiones aceptadas en el campo `scene_ir`.
const VERSIONES: [f64; 4] = [1.0, 1.1, 1.2, 1.3];

/// Que partes del contrato admite el documento segun su version.
#[derive(Clone, Copy)]
struct Ver {
    v1_1: bool,
    v1_2: bool,
    v1_3: bool,
}

const MAX_LADO: u32 = 16384;
const MAX_PIXELES: u64 = 1 << 28;
const MAX_PROFUNDIDAD: usize = 64;
const MAX_BLUR: f64 = 512.0;

/// Matriz afin `[a, b, c, d, e, f]`: `x' = a*x + c*y + e`, `y' = b*x + d*y + f`.
pub type Affine = [f64; 6];

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Scene {
    pub scene_ir: f64,
    pub canvas: Canvas,
    pub layers: Vec<Node>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Canvas {
    pub width: u32,
    pub height: u32,
    /// `#rrggbb` o `#rrggbbaa`; ausente = fondo transparente.
    #[serde(default)]
    pub background: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Blend {
    #[default]
    Normal,
    Multiply,
    Screen,
    Add,
    /// v1.1: suma de luz `Co = min(Cs + Cd, 1)`, `Ao = max(Ad, max Co)`.
    Light,
    /// v1.1: division por el color de la fuente, ponderada por su cobertura.
    Divide,
}

impl Blend {
    /// `true` si el modo solo existe desde `scene_ir` 1.1.
    pub fn es_de_v1_1(self) -> bool {
        matches!(self, Blend::Light | Blend::Divide)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MatteMode {
    /// El nodo queda donde el matte tiene alfa.
    Inside,
    /// El nodo queda donde el matte NO tiene alfa.
    Outside,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Matte {
    pub source: Box<Node>,
    pub mode: MatteMode,
}

/// v1.3: procedencia de un nodo. Ni el rasterizador ni el contrato la interpretan: identifica la pieza entre fotogramas
/// (`key`) y deja al productor recuperar por pieza sus series (matriz de origen, orden, profundidad y metadatos libres).
#[derive(Debug, Clone, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Piece {
    /// Identificador estable de la pieza entre fotogramas (no vacio).
    pub key: String,
    /// Etiqueta de origen (libre).
    #[serde(default)]
    pub source: Option<String>,
    /// Camino de puertos por el que la pieza entra a cada composicion (libre para el contrato).
    #[serde(default)]
    pub ports: Vec<u32>,
    /// Matriz de origen `[a, b, c, d, e, f]`, en las unidades que use el productor (no son pixeles del lienzo).
    #[serde(default)]
    pub matrix: Option<Affine>,
    /// Posicion de la pieza en el orden de pintado del documento.
    #[serde(default)]
    pub order: Option<u32>,
    /// Profundidad de origen (libre, finita).
    #[serde(default)]
    pub depth: Option<f64>,
    /// Metadatos libres del productor (un objeto JSON).
    #[serde(default)]
    pub extra: Option<serde_json::Value>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Node {
    Group(Group),
    Shape(Shape),
    /// v1.2: mapa de bits RGB opaco con filtrado por promedio de area exacto (BMP01, BMP02).
    Image(ImageNode),
}

/// Fuente de un nodo `image`: `path` (PNG relativo a la carpeta del documento) o `rgb` embebido en base64 con `width` y `height`.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ImageSource {
    #[serde(default)]
    pub path: Option<String>,
    /// RGB de 8 bits, `width * height * 3` bytes, filas de arriba hacia abajo, en base64 estandar con relleno.
    #[serde(default)]
    pub rgb: Option<String>,
    /// Aditivo (TX02): RGBA de 8 bits con alfa recto (sin premultiplicar), `width * height * 4` bytes, filas de arriba hacia abajo, en base64 estandar con relleno.
    #[serde(default)]
    pub rgba: Option<String>,
    #[serde(default)]
    pub width: Option<u32>,
    #[serde(default)]
    pub height: Option<u32>,
}

/// Filtro de un nodo `image` (docs/formato/scene-ir.md §3.3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ImageFilter {
    /// Promedio de area exacto (BMP02).
    #[default]
    Area,
    /// Bilineal afilado (TX02): `t' = clamp((t - 0,5) * s + 0,5, 0, 1)` con `s` pixeles por texel, sobre RGBA premultiplicado.
    SharpBilinear,
    /// Aditivo (TX04): filtro por eje. `s > 1` px por texel: el afilado de arriba; `s <= 1`: bilineal normal; con algun eje bajo 1 px por texel, promedio de caja del pixel.
    SharpBox,
}

/// Repeticion de un nodo `image` (aditivo, TX04): `none` (defecto) la dibuja una vez; `tile` la repite en mosaico fuera de su rectangulo con la misma transformacion.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ImageRepeat {
    #[default]
    None,
    Tile,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ImageNode {
    #[serde(default)]
    pub id: Option<String>,
    #[serde(default)]
    pub transform: Option<Affine>,
    #[serde(default = "uno")]
    pub opacity: f64,
    #[serde(default)]
    pub blend: Blend,
    #[serde(default)]
    pub blur: f64,
    /// Aditivo (BL07): sigma del eje perpendicular al de `blur`; ausente = el mismo sigma (desenfoque isotropico).
    #[serde(default)]
    pub blur_v: Option<f64>,
    /// Aditivo (BL07): angulo, en radianes, del eje de `blur` (x a la derecha, y hacia abajo). Sin efecto si el desenfoque es isotropico.
    #[serde(default)]
    pub blur_angle: f64,
    /// Aditivo (BL07): el nucleo del eje de `blur` es la mitad `u >= 0` del gaussiano y el contenido se corre hacia `+u`.
    #[serde(default)]
    pub blur_one_sided: bool,
    #[serde(default)]
    pub mattes: Vec<Matte>,
    /// v1.3: procedencia (ver `Piece`).
    #[serde(default)]
    pub piece: Option<Piece>,
    pub source: ImageSource,
    /// Aditivo (TX02): filtro de muestreo. Ausente = `area` (promedio de area exacto, BMP02).
    #[serde(default)]
    pub filter: ImageFilter,
    /// Aditivo (TX04): repeticion en mosaico. Ausente = `none`. `tile` exige un filtro distinto de `area`.
    #[serde(default)]
    pub repeat: ImageRepeat,
    /// Tamano de la imagen en unidades locales (px antes de la transformacion); ausente = el tamano de la fuente.
    #[serde(default)]
    pub width: Option<f64>,
    #[serde(default)]
    pub height: Option<f64>,
    /// Pixeles decodificados (se llenan con `Scene::resolve_images`; no forman parte del documento).
    #[serde(skip)]
    pub pixels: Option<Arc<Pixels>>,
}

impl ImageNode {
    /// Tamano local `(ancho, alto)` del rectangulo de la imagen; `None` si la fuente aun no esta resuelta y no lo declara.
    pub fn tamano(&self) -> Option<(f64, f64)> {
        let (sw, sh) = match &self.pixels {
            Some(p) => (p.w as f64, p.h as f64),
            None => (self.source.width? as f64, self.source.height? as f64),
        };
        Some((self.width.unwrap_or(sw), self.height.unwrap_or(sh)))
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Group {
    #[serde(default)]
    pub id: Option<String>,
    #[serde(default)]
    pub transform: Option<Affine>,
    #[serde(default = "uno")]
    pub opacity: f64,
    #[serde(default)]
    pub blend: Blend,
    #[serde(default)]
    pub blur: f64,
    /// Aditivo (BL07): sigma del eje perpendicular al de `blur`; ausente = el mismo sigma (desenfoque isotropico).
    #[serde(default)]
    pub blur_v: Option<f64>,
    /// Aditivo (BL07): angulo, en radianes, del eje de `blur` (x a la derecha, y hacia abajo). Sin efecto si el desenfoque es isotropico.
    #[serde(default)]
    pub blur_angle: f64,
    /// Aditivo (BL07): el nucleo del eje de `blur` es la mitad `u >= 0` del gaussiano y el contenido se corre hacia `+u`.
    #[serde(default)]
    pub blur_one_sided: bool,
    #[serde(default)]
    pub mattes: Vec<Matte>,
    /// v1.3: procedencia (ver `Piece`).
    #[serde(default)]
    pub piece: Option<Piece>,
    pub children: Vec<Node>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Shape {
    #[serde(default)]
    pub id: Option<String>,
    #[serde(default)]
    pub transform: Option<Affine>,
    #[serde(default = "uno")]
    pub opacity: f64,
    #[serde(default)]
    pub blend: Blend,
    #[serde(default)]
    pub blur: f64,
    /// Aditivo (BL07): sigma del eje perpendicular al de `blur`; ausente = el mismo sigma (desenfoque isotropico).
    #[serde(default)]
    pub blur_v: Option<f64>,
    /// Aditivo (BL07): angulo, en radianes, del eje de `blur` (x a la derecha, y hacia abajo). Sin efecto si el desenfoque es isotropico.
    #[serde(default)]
    pub blur_angle: f64,
    /// Aditivo (BL07): el nucleo del eje de `blur` es la mitad `u >= 0` del gaussiano y el contenido se corre hacia `+u`.
    #[serde(default)]
    pub blur_one_sided: bool,
    #[serde(default)]
    pub mattes: Vec<Matte>,
    /// v1.3: procedencia (ver `Piece`).
    #[serde(default)]
    pub piece: Option<Piece>,
    pub geometry: Geometry,
    #[serde(default)]
    pub fill: Option<Fill>,
    #[serde(default)]
    pub stroke: Option<Stroke>,
}

fn uno() -> f64 {
    1.0
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Geometry {
    /// Datos de ruta SVG (`d`), en coordenadas locales.
    Path(String),
    Rect(RectGeom),
    Ellipse(EllipseGeom),
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RectGeom {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    /// Radio de las esquinas (0 = esquinas vivas).
    #[serde(default)]
    pub radius: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EllipseGeom {
    pub cx: f64,
    pub cy: f64,
    pub rx: f64,
    pub ry: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum FillRule {
    #[default]
    Nonzero,
    Evenodd,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Fill {
    pub paint: Paint,
    #[serde(default)]
    pub rule: FillRule,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Paint {
    Solid { color: String },
    Linear { x1: f64, y1: f64, x2: f64, y2: f64, stops: Vec<Stop> },
    Radial { cx: f64, cy: f64, r: f64, stops: Vec<Stop> },
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Stop {
    pub offset: f64,
    pub color: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Cap {
    #[default]
    Butt,
    Round,
    Square,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Join {
    #[default]
    Miter,
    Round,
    Bevel,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Stroke {
    pub paint: Paint,
    /// Ancho en unidades locales (la transformacion del nodo lo escala).
    pub width: f64,
    #[serde(default)]
    pub cap: Cap,
    #[serde(default)]
    pub join: Join,
    #[serde(default = "cuatro")]
    pub miter_limit: f64,
    /// Perfil de borde del trazo (aditivo, LN01). Ausente = `area`: cobertura de area del rasterizador de formas.
    #[serde(default)]
    pub profile: StrokeProfile,
}

/// Perfil transversal del borde de un trazo.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum StrokeProfile {
    /// Cobertura de area del rasterizador de formas (defecto; lo que cae en la rejilla entera sale exacto).
    #[default]
    Area,
    /// Perfil de linea (LN01): la region del trazo convolucionada con un gaussiano de sigma fijo en pixeles de salida e integrada por pixel.
    Line,
}

fn cuatro() -> f64 {
    4.0
}

/// `#rrggbb` o `#rrggbbaa` -> RGBA sin premultiplicar en 0..1.
pub fn parse_color(s: &str) -> Result<[f32; 4], String> {
    let h = s.strip_prefix('#').ok_or_else(|| format!("color '{s}': debe empezar con '#'"))?;
    if (h.len() != 6 && h.len() != 8) || !h.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(format!("color '{s}': se espera #rrggbb o #rrggbbaa"));
    }
    let v = u32::from_str_radix(h, 16).map_err(|e| e.to_string())?;
    let (r, g, b, a) = if h.len() == 6 {
        ((v >> 16) & 255, (v >> 8) & 255, v & 255, 255)
    } else {
        ((v >> 24) & 255, (v >> 16) & 255, (v >> 8) & 255, v & 255)
    };
    Ok([r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0, a as f32 / 255.0])
}

impl Node {
    pub fn blend(&self) -> Blend {
        match self {
            Node::Group(g) => g.blend,
            Node::Shape(s) => s.blend,
            Node::Image(i) => i.blend,
        }
    }

    /// v1.3: procedencia del nodo, si la lleva.
    pub fn pieza(&self) -> Option<&Piece> {
        match self {
            Node::Group(g) => g.piece.as_ref(),
            Node::Shape(s) => s.piece.as_ref(),
            Node::Image(i) => i.piece.as_ref(),
        }
    }

    /// Desenfoque del nodo (BL07): sigma de cada eje, angulo y bandera unilateral.
    pub fn desenfoque(&self) -> Desenfoque {
        let (blur, v, a, u) = match self {
            Node::Group(g) => (g.blur, g.blur_v, g.blur_angle, g.blur_one_sided),
            Node::Shape(s) => (s.blur, s.blur_v, s.blur_angle, s.blur_one_sided),
            Node::Image(i) => (i.blur, i.blur_v, i.blur_angle, i.blur_one_sided),
        };
        Desenfoque { su: blur, sv: v.unwrap_or(blur), angulo: a, unilateral: u }
    }

    /// Campos comunes: `(transform, opacity, blur, mattes)`.
    pub fn comunes(&self) -> (&Option<Affine>, f64, f64, &Vec<Matte>) {
        match self {
            Node::Group(g) => (&g.transform, g.opacity, g.blur, &g.mattes),
            Node::Shape(s) => (&s.transform, s.opacity, s.blur, &s.mattes),
            Node::Image(i) => (&i.transform, i.opacity, i.blur, &i.mattes),
        }
    }
}

/// Desenfoque gaussiano de un nodo (BL07). `su` es el sigma del eje `u` (el de `blur`), que apunta a `(cos a, sin a)`
/// con x a la derecha e y hacia abajo; `sv` es el del eje perpendicular. Un eje con sigma `< 0.05` no desenfoca.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Desenfoque {
    pub su: f64,
    pub sv: f64,
    pub angulo: f64,
    pub unilateral: bool,
}

impl Desenfoque {
    /// Hay algo que desenfocar (algun eje con sigma `>= 0.05`).
    pub fn activo(&self) -> bool {
        self.su >= 0.05 || self.sv >= 0.05
    }

    /// Desenfoque gaussiano simetrico de un solo sigma (el de siempre: no depende del angulo).
    pub fn isotropico(&self) -> bool {
        !self.unilateral && self.su == self.sv
    }

    /// Margen por lado del lienzo ampliado: `ceil(3 sigma)` del eje mas ancho.
    pub fn margen(&self) -> i32 {
        let s = if self.su >= 0.05 { self.su } else { 0.0 }.max(if self.sv >= 0.05 { self.sv } else { 0.0 });
        if s >= 0.05 {
            (3.0 * s as f32).ceil() as i32
        } else {
            0
        }
    }
}

impl Scene {
    /// Comprueba todas las restricciones del contrato; devuelve el primer error con su ruta.
    pub fn validate(&self) -> Result<(), String> {
        if !VERSIONES.iter().any(|v| (*v - self.scene_ir).abs() < 1e-9) {
            return Err(format!("scene_ir: version {} no soportada (esta biblioteca implementa de 1 a {})", self.scene_ir, VERSION));
        }
        let v = Ver { v1_1: self.scene_ir > 1.05, v1_2: self.scene_ir > 1.15, v1_3: self.scene_ir > 1.25 };
        let c = &self.canvas;
        if c.width == 0 || c.height == 0 || c.width > MAX_LADO || c.height > MAX_LADO || (c.width as u64) * (c.height as u64) > MAX_PIXELES {
            return Err(format!("canvas: {}x{} fuera de rango (1..={} por lado, <= {} px)", c.width, c.height, MAX_LADO, MAX_PIXELES));
        }
        if let Some(bg) = &c.background {
            parse_color(bg).map_err(|e| format!("canvas.background: {e}"))?;
        }
        for (i, n) in self.layers.iter().enumerate() {
            valida_nodo(n, &format!("layers[{i}]"), 1, v)?;
        }
        Ok(())
    }
}

fn valida_comun(path: &str, t: &Option<Affine>, opacity: f64, blur: f64, blend: Blend, v: Ver) -> Result<(), String> {
    if blend.es_de_v1_1() && !v.v1_1 {
        return Err(format!("{path}.blend: {blend:?} requiere scene_ir 1.1"));
    }
    if let Some(m) = t {
        if m.iter().any(|v| !v.is_finite()) {
            return Err(format!("{path}.transform: todos los valores deben ser finitos"));
        }
    }
    if !(0.0..=1.0).contains(&opacity) {
        return Err(format!("{path}.opacity: {opacity} fuera de 0..=1"));
    }
    if !blur.is_finite() || !(0.0..=MAX_BLUR).contains(&blur) {
        return Err(format!("{path}.blur: {blur} fuera de 0..={MAX_BLUR}"));
    }
    Ok(())
}

fn valida_nodo(n: &Node, path: &str, prof: usize, v: Ver) -> Result<(), String> {
    if prof > MAX_PROFUNDIDAD {
        return Err(format!("{path}: anidamiento mayor que {MAX_PROFUNDIDAD}"));
    }
    if let Some(p) = n.pieza() {
        valida_pieza(p, path, v)?;
    }
    let d = n.desenfoque();
    if !d.sv.is_finite() || !(0.0..=MAX_BLUR).contains(&d.sv) {
        return Err(format!("{path}.blur_v: {} fuera de 0..={MAX_BLUR}", d.sv));
    }
    if !d.angulo.is_finite() {
        return Err(format!("{path}.blur_angle: debe ser finito"));
    }
    match n {
        Node::Group(g) => {
            valida_comun(path, &g.transform, g.opacity, g.blur, g.blend, v)?;
            valida_mattes(path, &g.mattes, prof, v)?;
            for (i, c) in g.children.iter().enumerate() {
                valida_nodo(c, &format!("{path}.children[{i}]"), prof + 1, v)?;
            }
        }
        Node::Image(i) => {
            if !v.v1_2 {
                return Err(format!("{path}: el nodo image requiere scene_ir 1.2"));
            }
            valida_comun(path, &i.transform, i.opacity, i.blur, i.blend, v)?;
            valida_mattes(path, &i.mattes, prof, v)?;
            valida_imagen(i, path)?;
        }
        Node::Shape(s) => {
            valida_comun(path, &s.transform, s.opacity, s.blur, s.blend, v)?;
            valida_mattes(path, &s.mattes, prof, v)?;
            match &s.geometry {
                Geometry::Path(d) => {
                    kurbo::BezPath::from_svg(d).map_err(|e| format!("{path}.geometry.path: {e}"))?;
                }
                Geometry::Rect(r) => {
                    if ![r.x, r.y, r.width, r.height, r.radius].iter().all(|v| v.is_finite()) || r.width < 0.0 || r.height < 0.0 || r.radius < 0.0 {
                        return Err(format!("{path}.geometry.rect: valores invalidos"));
                    }
                }
                Geometry::Ellipse(e) => {
                    if ![e.cx, e.cy, e.rx, e.ry].iter().all(|v| v.is_finite()) || e.rx < 0.0 || e.ry < 0.0 {
                        return Err(format!("{path}.geometry.ellipse: valores invalidos"));
                    }
                }
            }
            if let Some(f) = &s.fill {
                valida_paint(&f.paint, &format!("{path}.fill.paint"))?;
            }
            if let Some(st) = &s.stroke {
                valida_paint(&st.paint, &format!("{path}.stroke.paint"))?;
                if !st.width.is_finite() || st.width <= 0.0 || !st.miter_limit.is_finite() || st.miter_limit < 1.0 {
                    return Err(format!("{path}.stroke: width debe ser > 0 y miter_limit >= 1"));
                }
            }
        }
    }
    Ok(())
}

fn valida_pieza(p: &Piece, path: &str, v: Ver) -> Result<(), String> {
    if !v.v1_3 {
        return Err(format!("{path}.piece: requiere scene_ir 1.3"));
    }
    if p.key.is_empty() {
        return Err(format!("{path}.piece.key: no puede estar vacio"));
    }
    if let Some(m) = &p.matrix {
        if m.iter().any(|x| !x.is_finite()) {
            return Err(format!("{path}.piece.matrix: todos los valores deben ser finitos"));
        }
    }
    if let Some(d) = p.depth {
        if !d.is_finite() {
            return Err(format!("{path}.piece.depth: debe ser finito"));
        }
    }
    if let Some(e) = &p.extra {
        if !e.is_object() {
            return Err(format!("{path}.piece.extra: debe ser un objeto"));
        }
    }
    Ok(())
}

fn valida_mattes(path: &str, mattes: &[Matte], prof: usize, v: Ver) -> Result<(), String> {
    for (i, m) in mattes.iter().enumerate() {
        valida_nodo(&m.source, &format!("{path}.mattes[{i}].source"), prof + 1, v)?;
    }
    Ok(())
}

fn valida_imagen(i: &ImageNode, path: &str) -> Result<(), String> {
    let s = &i.source;
    match (&s.path, &s.rgb, &s.rgba) {
        (Some(_), None, None) => {
            if s.width.is_some() || s.height.is_some() {
                return Err(format!("{path}.source: `width` y `height` solo van con `rgb` o `rgba`"));
            }
            imagen::ruta_relativa_valida(s.path.as_deref().unwrap_or("")).map_err(|e| format!("{path}.source.{e}"))?;
        }
        (None, Some(b64), None) | (None, None, Some(b64)) => {
            let (campo, canales) = if s.rgba.is_some() { ("rgba", 4usize) } else { ("rgb", 3usize) };
            let (Some(w), Some(h)) = (s.width, s.height) else {
                return Err(format!("{path}.source: `{campo}` requiere `width` y `height`"));
            };
            if w == 0 || h == 0 || w > imagen::MAX_LADO_IMAGEN || h > imagen::MAX_LADO_IMAGEN || (w as u64) * (h as u64) > imagen::MAX_TEXELES {
                return Err(format!("{path}.source: {w}x{h} fuera de rango (1..={} por lado, <= {} texeles)", imagen::MAX_LADO_IMAGEN, imagen::MAX_TEXELES));
            }
            let n = imagen::base64_longitud(b64).map_err(|e| format!("{path}.source.{campo}: {e}"))?;
            let esperado = (w as usize) * (h as usize) * canales;
            if n != esperado {
                return Err(format!("{path}.source.{campo}: decodifica a {n} bytes y {w}x{h} necesita {esperado}"));
            }
        }
        _ => return Err(format!("{path}.source: se requiere exactamente uno de `path`, `rgb` o `rgba`")),
    }
    for (nombre, v) in [("width", i.width), ("height", i.height)] {
        if let Some(v) = v {
            if !v.is_finite() || v <= 0.0 {
                return Err(format!("{path}.{nombre}: debe ser finito y > 0"));
            }
        }
    }
    if i.repeat == ImageRepeat::Tile && i.filter != ImageFilter::SharpBox {
        return Err(format!("{path}.repeat: `tile` requiere `filter` `sharp_box`"));
    }
    Ok(())
}

fn valida_paint(p: &Paint, path: &str) -> Result<(), String> {
    match p {
        Paint::Solid { color } => {
            parse_color(color).map_err(|e| format!("{path}.color: {e}"))?;
        }
        Paint::Linear { x1, y1, x2, y2, stops } => {
            if ![x1, y1, x2, y2].iter().all(|v| v.is_finite()) {
                return Err(format!("{path}: coordenadas no finitas"));
            }
            valida_stops(stops, path)?;
        }
        Paint::Radial { cx, cy, r, stops } => {
            if ![cx, cy, r].iter().all(|v| v.is_finite()) || *r <= 0.0 {
                return Err(format!("{path}: centro no finito o r <= 0"));
            }
            valida_stops(stops, path)?;
        }
    }
    Ok(())
}

fn valida_stops(stops: &[Stop], path: &str) -> Result<(), String> {
    if stops.is_empty() {
        return Err(format!("{path}.stops: se requiere al menos una parada"));
    }
    let mut prev = 0.0;
    for (i, s) in stops.iter().enumerate() {
        if !(0.0..=1.0).contains(&s.offset) || s.offset < prev {
            return Err(format!("{path}.stops[{i}].offset: debe estar en 0..=1 y no decrecer"));
        }
        prev = s.offset;
        parse_color(&s.color).map_err(|e| format!("{path}.stops[{i}].color: {e}"))?;
    }
    Ok(())
}

impl Scene {
    /// Decodifica las fuentes de los nodos `image` (`rgb` embebido, o el PNG de `path` relativo a `base`). Es idempotente.
    /// Sin `base`, una fuente `path` es un error.
    pub fn resolve_images(&mut self, base: Option<&Path>) -> Result<(), String> {
        self.resolve_images_con(base, None)
    }

    /// Como `resolve_images`; con `cache`, una fuente repetida (en este documento o en otro del lote) se decodifica una sola vez.
    pub fn resolve_images_con(&mut self, base: Option<&Path>, cache: Option<&CacheImagenes>) -> Result<(), String> {
        for (k, n) in self.layers.iter_mut().enumerate() {
            resuelve_nodo(n, &format!("layers[{k}]"), base, cache)?;
        }
        Ok(())
    }
}

/// La imagen de una fuente: de la cache si hay una, si no decodificada ahora.
fn de_fuente(cache: Option<&CacheImagenes>, tipo: u8, w: u32, h: u32, contenido: &[u8], f: impl FnOnce() -> Result<Arc<Pixels>, String>) -> Result<Arc<Pixels>, String> {
    match cache {
        Some(c) => c.obtiene(c.clave(tipo, w, h, contenido), f),
        None => f(),
    }
}

fn resuelve_nodo(n: &mut Node, path: &str, base: Option<&Path>, cache: Option<&CacheImagenes>) -> Result<(), String> {
    let mattes = match n {
        Node::Group(g) => {
            for (k, c) in g.children.iter_mut().enumerate() {
                resuelve_nodo(c, &format!("{path}.children[{k}]"), base, cache)?;
            }
            &mut g.mattes
        }
        Node::Shape(s) => &mut s.mattes,
        Node::Image(i) => {
            if i.pixels.is_none() {
                let s = &i.source;
                i.pixels = Some(match (&s.path, &s.rgb, &s.rgba) {
                    (None, None, Some(b64)) => {
                        let (w, h) = (s.width.unwrap_or(0), s.height.unwrap_or(0));
                        de_fuente(cache, 2, w, h, b64.as_bytes(), || {
                            Pixels::nueva_rgba(w, h, &imagen::base64_decodifica(b64).map_err(|e| format!("{path}.source.rgba: {e}"))?).map_err(|e| format!("{path}.source: {e}"))
                        })?
                    }
                    (Some(p), None, None) => {
                        let b = base.ok_or_else(|| format!("{path}.source.path: sin carpeta base no se puede leer {p:?} (use parse_en o embeba `rgb`)"))?;
                        let bytes = imagen::lee_png(b, p).map_err(|e| format!("{path}.source: {e}"))?;
                        let decodifica = |bytes| imagen::decodifica_png(bytes, p).map_err(|e| format!("{path}.source: {e}"));
                        match cache {
                            Some(c) => c.obtiene(c.clave(3, 0, 0, &bytes), || decodifica(bytes.clone()))?,
                            None => decodifica(bytes)?,
                        }
                    }
                    (None, Some(b64), None) => {
                        let (w, h) = (s.width.unwrap_or(0), s.height.unwrap_or(0));
                        de_fuente(cache, 1, w, h, b64.as_bytes(), || {
                            Pixels::nueva(w, h, imagen::base64_decodifica(b64).map_err(|e| format!("{path}.source.rgb: {e}"))?).map_err(|e| format!("{path}.source: {e}"))
                        })?
                    }
                    _ => return Err(format!("{path}.source: se requiere exactamente uno de `path`, `rgb` o `rgba`")),
                });
            }
            &mut i.mattes
        }
    };
    for (k, m) in mattes.iter_mut().enumerate() {
        resuelve_nodo(&mut m.source, &format!("{path}.mattes[{k}].source"), base, cache)?;
    }
    Ok(())
}
