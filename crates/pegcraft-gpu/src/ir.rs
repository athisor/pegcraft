//! Rasteriza un `scene_ir` (v1, v1.1 y v1.2, ver `docs/formato/scene-ir.md`) con vello sobre la GPU.
//!
//! El modelo, la lectura y la validacion son los de `pegcraft-scene-ir`; aqui solo se traduce el arbol de nodos a una
//! escena de vello. Lo que vello no puede expresar con la misma semantica no se aproxima en silencio:
//!
//! * `Politica::Estricta` (por omision) devuelve `Error::NoSoportado` con la ruta y el motivo de cada nodo.
//! * `Politica::FallbackCpu` rasteriza en CPU (con `pegcraft-scene-ir`) el nodo afectado y lo incrusta en la escena de vello como imagen
//!   premultiplicada; cada caso queda en `Informe::avisos`.
//!
//! Soporte (el detalle y las tolerancias de paridad estan en `docs/informes/paso-5-gpu.md`):
//!
//! | caracteristica | GPU | si no |
//! |---|---|---|
//! | formas, rutas, rectangulos, elipses, relleno `nonzero`/`evenodd`, trazos (cap, join, miter) | si | |
//! | trazo con `profile: "line"` (LN01: caja (*) gaussiano de sigma fijo en px) | no (vello da cobertura de area, sin ese nucleo) | la forma se rasteriza en CPU |
//! | transformaciones, orden, grupos aislados, `opacity` | si | |
//! | degradados lineal y radial (interpolacion sin premultiplicar, *pad*) | si | |
//! | mezclas `multiply` y `screen` | si | |
//! | mezclas `add` y `light` | solo sobre un destino opaco (nivel superior con fondo opaco) | el nodo padre pasa a CPU |
//! | mezcla `divide` | no (vello no tiene division por el color de la fuente) | el nodo padre pasa a CPU |
//! | mattes `inside` / `outside` (anidados, con sus propios nodos) | si | |
//! | `blur` | no (vello no trae desenfoque de nodo) | el nodo con `blur` se rasteriza en CPU |
//! | nodo `image` (v1.2) | no (vello no filtra por promedio de area exacto, BMP02) | el nodo se rasteriza en CPU |

use crate::contexto::{Blanco, Contexto};
use pegcraft_scene_ir as ir;
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Instant;
use vello::kurbo::{self, Affine, BezPath, Rect, Shape as _};
use vello::peniko::{
    BlendMode, Blob, Brush, Color, Compose, Fill, Gradient, ImageAlphaType, ImageBrush, ImageData, ImageFormat, ImageQuality,
    InterpolationAlphaSpace, Mix,
};

/// Que hacer con lo que vello no puede dibujar con la semantica del contrato.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Politica {
    /// Error con la lista de nodos no soportados.
    #[default]
    Estricta,
    /// Rasterizar en CPU el nodo afectado (o toda la escena si el nodo es del nivel superior) y avisarlo.
    FallbackCpu,
}

/// Que parte se rasterizo en CPU.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Destino {
    /// Ese nodo (con todo su subarbol) se rasterizo en CPU y se incrusto como imagen.
    Nodo,
    /// Toda la escena se rasterizo en CPU.
    Escena,
}

#[derive(Debug, Clone)]
pub struct Aviso {
    /// Ruta del nodo en el documento (`layers[2].children[0]`).
    pub ruta: String,
    pub motivo: String,
    pub destino: Destino,
}

impl std::fmt::Display for Aviso {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {} ({})", self.ruta, self.motivo, if self.destino == Destino::Escena { "toda la escena en CPU" } else { "nodo en CPU" })
    }
}

#[derive(Debug)]
pub enum Error {
    /// El documento no es un `scene_ir` valido.
    Invalida(String),
    /// Hay nodos que vello no puede dibujar y la politica es estricta.
    NoSoportado(Vec<Aviso>),
    /// Fallo del dispositivo o de la lectura de vuelta.
    Gpu(String),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::Invalida(m) => write!(f, "scene_ir invalido: {m}"),
            Error::Gpu(m) => write!(f, "gpu: {m}"),
            Error::NoSoportado(v) => {
                write!(f, "la GPU no soporta {} nodo(s) (use --fallback-cpu para rasterizarlos en CPU):", v.len())?;
                for a in v {
                    write!(f, "\n  - {}: {}", a.ruta, a.motivo)?;
                }
                Ok(())
            }
        }
    }
}

impl std::error::Error for Error {}

#[derive(Debug, Default, Clone)]
pub struct Informe {
    pub avisos: Vec<Aviso>,
    /// Nodos dibujados por vello.
    pub nodos_gpu: usize,
    /// Nodos (raices de subarbol) rasterizados en CPU.
    pub nodos_cpu: usize,
    /// `true` si toda la escena salio de la CPU.
    pub escena_cpu: bool,
    pub ms_traduccion: f64,
    pub ms_cpu: f64,
    /// Render de vello mas lectura de vuelta.
    pub ms_gpu: f64,
    /// Pasadas de vello (1 salvo que la escena agote la memoria dinamica de vello en una sola).
    pub lotes: usize,
    /// Pixeles de imagen (cajas recortadas de los nodos rasterizados en CPU) subidos al atlas de imagenes de vello.
    pub px_cpu: u64,
}

pub struct Salida {
    /// RGBA8 premultiplicado, igual que la imagen del rasterizador CPU.
    pub imagen: ir::Image,
    pub informe: Informe,
}

// ---------------------------------------------------------------- plan

struct Plan {
    /// `Some(motivo)`: este nodo (con su subarbol) se rasteriza en CPU.
    cpu: Option<String>,
    /// `Some(motivo)`: la mezcla del nodo no se puede dibujar en vello; el padre debe pasar a CPU.
    necesita_padre: Option<String>,
    hijos: Vec<Plan>,
    mattes: Vec<Plan>,
}

fn comunes(n: &ir::Node) -> (&Option<ir::Affine>, f64, ir::Blend, f64, &Vec<ir::Matte>) {
    match n {
        ir::Node::Group(g) => (&g.transform, g.opacity, g.blend, g.blur, &g.mattes),
        ir::Node::Shape(s) => (&s.transform, s.opacity, s.blend, s.blur, &s.mattes),
        ir::Node::Image(i) => (&i.transform, i.opacity, i.blend, i.blur, &i.mattes),
    }
}

const SRC_OVER: BlendMode = BlendMode { mix: Mix::Normal, compose: Compose::SrcOver };

fn blend_gpu(b: ir::Blend, destino_opaco: bool) -> Result<BlendMode, String> {
    match b {
        ir::Blend::Normal => Ok(SRC_OVER),
        ir::Blend::Multiply => Ok(BlendMode::new(Mix::Multiply, Compose::SrcOver)),
        ir::Blend::Screen => Ok(BlendMode::new(Mix::Screen, Compose::SrcOver)),
        // Con destino opaco (Ad = 1) `add` y `light` valen min(Cs + Cd, 1) y el alfa queda en 1: es `Compose::Plus`.
        ir::Blend::Add | ir::Blend::Light if destino_opaco => Ok(BlendMode::new(Mix::Normal, Compose::Plus)),
        ir::Blend::Add | ir::Blend::Light => Err("el destino puede ser translucido y Compose::Plus acota el alfa a 1 en vez de As + Ad - As*Ad".into()),
        ir::Blend::Divide => Err("vello no tiene division por el color de la fuente".into()),
    }
}

fn plan(n: &ir::Node, ruta: &str, destino_opaco: bool, es_matte: bool) -> Plan {
    let (_, _, blend, blur, mattes) = comunes(n);
    let blur = if n.desenfoque().activo() { blur.max(0.05) } else { blur };
    // la mezcla de la fuente de un matte no se usa (solo su alfa)
    let necesita_padre = if es_matte { None } else { blend_gpu(blend, destino_opaco).err().map(|m| format!("mezcla {blend:?}: {m}")) };
    if blur >= 0.05 {
        return Plan { cpu: Some("desenfoque (blur): vello no trae desenfoque gaussiano de nodo".into()), necesita_padre, hijos: vec![], mattes: vec![] };
    }
    let mut cpu = None;
    let mut hijos = Vec::new();
    if matches!(n, ir::Node::Image(_)) {
        // BMP02: el valor de un pixel es el promedio de area exacto de los texeles bajo la transformacion; vello solo filtra por vecino
        // mas cercano, bilineal o bicubico (y su atlas descarta sin aviso lo que no le cabe), asi que un nodo `image` no se dibuja con vello
        cpu = Some("imagen (image): vello no filtra por promedio de area exacto (BMP02: ni vecino mas cercano ni bilineal)".to_string());
    }
    if let ir::Node::Shape(s) = n {
        if s.stroke.as_ref().is_some_and(|st| st.profile == ir::StrokeProfile::Line) {
            // LN01: el borde del trazo es la region convolucionada con un gaussiano de sigma fijo en pixeles de salida; vello solo da cobertura de area
            cpu = Some("trazo con perfil de linea (profile: line): vello no tiene el nucleo gaussiano de LN01".to_string());
        }
    }
    if let ir::Node::Group(g) = n {
        for (i, c) in g.children.iter().enumerate() {
            let r = format!("{ruta}.children[{i}]");
            let p = plan(c, &r, false, false);
            if cpu.is_none() {
                if let Some(m) = &p.necesita_padre {
                    cpu = Some(format!("el hijo {r} tiene {m}"));
                }
            }
            hijos.push(p);
        }
    }
    let mattes = mattes.iter().enumerate().map(|(i, m)| plan(&m.source, &format!("{ruta}.mattes[{i}].source"), false, true)).collect();
    Plan { cpu, necesita_padre, hijos, mattes }
}

fn recoge(p: &Plan, ruta: &str, v: &mut Vec<Aviso>) {
    if let Some(m) = &p.cpu {
        v.push(Aviso { ruta: ruta.to_string(), motivo: m.clone(), destino: Destino::Nodo });
        return;
    }
    for (i, h) in p.hijos.iter().enumerate() {
        recoge(h, &format!("{ruta}.children[{i}]"), v);
    }
    for (i, h) in p.mattes.iter().enumerate() {
        recoge(h, &format!("{ruta}.mattes[{i}].source"), v);
    }
}

// ---------------------------------------------------------------- traduccion

fn afin(t: &Option<ir::Affine>) -> Affine {
    match t {
        Some(m) => Affine::new(*m),
        None => Affine::IDENTITY,
    }
}

fn q8(x: f32) -> u8 {
    (x * 255.0).round() as u8
}

fn color8(c: &str) -> Color {
    let v = ir::parse_color(c).unwrap_or([0.0; 4]);
    Color::from_rgba8(q8(v[0]), q8(v[1]), q8(v[2]), q8(v[3]))
}

fn pintura(p: &ir::Paint) -> Brush {
    let stops = |s: &[ir::Stop]| -> Vec<(f32, Color)> {
        let mut v: Vec<(f32, Color)> = s.iter().map(|x| (x.offset as f32, color8(&x.color))).collect();
        // extension *pad* explicita: una parada en 0 y otra en 1
        if let Some(&(o, c)) = v.first() {
            if o > 0.0 {
                v.insert(0, (0.0, c));
            }
        }
        if let Some(&(o, c)) = v.last() {
            if o < 1.0 {
                v.push((1.0, c));
            }
        }
        v
    };
    match p {
        ir::Paint::Solid { color } => Brush::Solid(color8(color)),
        ir::Paint::Linear { x1, y1, x2, y2, stops: s } => Brush::Gradient(
            Gradient::new_linear((*x1, *y1), (*x2, *y2)).with_stops(stops(s).as_slice()).with_interpolation_alpha_space(InterpolationAlphaSpace::Unpremultiplied),
        ),
        ir::Paint::Radial { cx, cy, r, stops: s } => Brush::Gradient(
            Gradient::new_radial((*cx, *cy), *r as f32).with_stops(stops(s).as_slice()).with_interpolation_alpha_space(InterpolationAlphaSpace::Unpremultiplied),
        ),
    }
}

/// El contrato evalua un degradado en el CENTRO del pixel (§3, Paints); vello lo evalua en la esquina del pixel (medido: medio pixel
/// de desfase, hasta 5 niveles en un degradado de 56 px). Se compensa moviendo medio pixel el pincel en el espacio del dispositivo:
/// `transform * B = T(-0,5) * transform`, de donde `B = transform^-1 * T(-0,5) * transform`.
fn desfase_degradado(p: &ir::Paint, mundo: Affine) -> Option<Affine> {
    match p {
        ir::Paint::Solid { .. } => None,
        _ => Some(mundo.inverse() * Affine::translate((-0.5, -0.5)) * mundo),
    }
}

fn camino(g: &ir::Geometry) -> BezPath {
    match g {
        ir::Geometry::Path(d) => BezPath::from_svg(d).unwrap_or_default(),
        ir::Geometry::Rect(r) => {
            let rc = kurbo::Rect::new(r.x, r.y, r.x + r.width, r.y + r.height);
            if r.radius > 0.0 {
                kurbo::RoundedRect::from_rect(rc, r.radius).to_path(0.01)
            } else {
                rc.to_path(0.01)
            }
        }
        ir::Geometry::Ellipse(e) => kurbo::Ellipse::new((e.cx, e.cy), (e.rx, e.ry), 0.0).to_path(0.01),
    }
}

fn trazo(st: &ir::Stroke) -> kurbo::Stroke {
    kurbo::Stroke::new(st.width)
        .with_caps(match st.cap {
            ir::Cap::Butt => kurbo::Cap::Butt,
            ir::Cap::Round => kurbo::Cap::Round,
            ir::Cap::Square => kurbo::Cap::Square,
        })
        .with_join(match st.join {
            ir::Join::Miter => kurbo::Join::Miter,
            ir::Join::Round => kurbo::Join::Round,
            ir::Join::Bevel => kurbo::Join::Bevel,
        })
        .with_miter_limit(st.miter_limit)
}

fn invisible(m: Affine) -> bool {
    let c = m.as_coeffs();
    !c.iter().all(|v| v.is_finite()) || m.determinant().abs() < 1e-12
}

type CpuFn<'a> = dyn FnMut(&ir::Node, Affine) -> Result<ir::Image, String> + 'a;

struct Em<'a> {
    sc: vello::Scene,
    w: u32,
    h: u32,
    lienzo: Rect,
    /// El destino del nivel superior es opaco (fondo con alfa 255).
    fondo_opaco: bool,
    informe: &'a mut Informe,
    /// Cajas ya rasterizadas en CPU, por nodo (direccion del nodo en el documento): un lote que se reintenta no repite la CPU, y como el
    /// `Arc` da el mismo `Blob`, vello tampoco vuelve a subir la imagen a su atlas.
    cache: &'a mut HashMap<usize, Option<Recorte>>,
}

/// Caja con contenido de un nodo rasterizado en CPU: `(x0, y0, ancho, alto, RGBA8 premultiplicado)`.
type Recorte = (u32, u32, u32, u32, Arc<Vec<u8>>);

impl Em<'_> {
    /// Caja del nodo en pixeles del lienzo, redondeada hacia afuera y recortada; `None` si no hay nada que dibujar.
    fn limites(&self, n: &ir::Node, p: &Plan, padre: Affine) -> Option<Rect> {
        let r = self.limites_f(n, p, padre)?;
        let r = Rect::new((r.x0 - 2.0).floor().max(0.0), (r.y0 - 2.0).floor().max(0.0), (r.x1 + 2.0).ceil().min(self.w as f64), (r.y1 + 2.0).ceil().min(self.h as f64));
        (r.width() > 0.0 && r.height() > 0.0).then_some(r)
    }

    fn limites_f(&self, n: &ir::Node, p: &Plan, padre: Affine) -> Option<Rect> {
        let (t, ..) = comunes(n);
        let mundo = padre * afin(t);
        if invisible(mundo) {
            return None;
        }
        if p.cpu.is_some() {
            return Some(self.lienzo);
        }
        match n {
            // un nodo `image` siempre pasa a CPU (plan), asi que `p.cpu` ya devolvio el lienzo antes de llegar aqui
            ir::Node::Image(_) => Some(self.lienzo),
            ir::Node::Shape(s) => {
                if s.fill.is_none() && s.stroke.is_none() {
                    return None;
                }
                let bez = camino(&s.geometry);
                if bez.elements().is_empty() {
                    return None;
                }
                let mut bb = bez.bounding_box();
                if let Some(st) = &s.stroke {
                    let m = st.width / 2.0 * st.miter_limit.max(1.5);
                    bb = bb.inflate(m, m);
                }
                Some(mundo.transform_rect_bbox(bb))
            }
            ir::Node::Group(g) => {
                let mut u: Option<Rect> = None;
                for (c, pc) in g.children.iter().zip(&p.hijos) {
                    if let Some(r) = self.limites_f(c, pc, mundo) {
                        u = Some(u.map_or(r, |a| a.union(r)));
                    }
                }
                u
            }
        }
    }

    fn nodo(&mut self, n: &ir::Node, p: &Plan, ruta: &str, padre: Affine, es_matte: bool, superior: bool, cpu_imagen: &mut CpuFn<'_>) -> Result<(), String> {
        let (t, opacity, blend, _, mattes) = comunes(n);
        let mundo = padre * afin(t);
        if invisible(mundo) {
            return Ok(());
        }
        let bm = if es_matte { SRC_OVER } else { blend_gpu(blend, superior && self.fondo_opaco).map_err(|e| format!("{ruta}: {e}"))? };
        let normal = bm == SRC_OVER;
        if let Some(motivo) = &p.cpu {
            // subarbol completo en CPU, ya con su opacidad y sus mattes; solo falta la mezcla
            let clave = n as *const ir::Node as usize;
            let recorte = match self.cache.get(&clave) {
                Some(r) => r.clone(),
                None => {
                    // solo se sube la caja con contenido (una imagen del lienzo completo por nodo agotaria la memoria con muchos nodos)
                    let r = recorta(&cpu_imagen(n, padre)?).map(|(x0, y0, a, h, d)| (x0, y0, a, h, Arc::new(d)));
                    self.cache.insert(clave, r.clone());
                    r
                }
            };
            self.informe.nodos_cpu += 1;
            self.informe.avisos.push(Aviso { ruta: ruta.to_string(), motivo: motivo.clone(), destino: Destino::Nodo });
            let Some((x0, y0, ancho, alto, datos)) = recorte else { return Ok(()) };
            self.informe.px_cpu += ancho as u64 * alto as u64;
            let datos = ImageData { data: Blob::new(datos), format: ImageFormat::Rgba8, alpha_type: ImageAlphaType::AlphaPremultiplied, width: ancho, height: alto };
            let brush = ImageBrush::new(datos).with_quality(ImageQuality::Low);
            let pos = Affine::translate((x0 as f64, y0 as f64));
            if normal {
                self.sc.draw_image(&brush, pos);
            } else {
                let caja = Rect::new(x0 as f64, y0 as f64, (x0 + ancho) as f64, (y0 + alto) as f64);
                self.sc.push_layer(Fill::NonZero, bm, 1.0, Affine::IDENTITY, &caja);
                self.sc.draw_image(&brush, pos);
                self.sc.pop_layer();
            }
            return Ok(());
        }
        self.informe.nodos_gpu += 1;
        let hijo_no_normal = match n {
            ir::Node::Group(g) => g.children.iter().any(|c| c.blend() != ir::Blend::Normal),
            ir::Node::Shape(_) | ir::Node::Image(_) => false,
        };
        let capa = opacity < 1.0 || !normal || !mattes.is_empty() || hijo_no_normal;
        if !capa {
            return self.contenido(n, p, ruta, mundo, cpu_imagen);
        }
        let Some(caja) = self.limites(n, p, padre) else { return Ok(()) };
        self.sc.push_layer(Fill::NonZero, bm, opacity as f32, Affine::IDENTITY, &caja);
        self.contenido(n, p, ruta, mundo, cpu_imagen)?;
        for (i, m) in mattes.iter().enumerate() {
            // un matte se evalua en el espacio del padre del nodo recortado; su alfa recorta (dentro) o perfora (fuera)
            let comp = match m.mode {
                ir::MatteMode::Inside => Compose::DestIn,
                ir::MatteMode::Outside => Compose::DestOut,
            };
            self.sc.push_layer(Fill::NonZero, BlendMode::new(Mix::Normal, comp), 1.0, Affine::IDENTITY, &caja);
            self.nodo(&m.source, &p.mattes[i], &format!("{ruta}.mattes[{i}].source"), padre, true, false, cpu_imagen)?;
            self.sc.pop_layer();
        }
        self.sc.pop_layer();
        Ok(())
    }

    fn contenido(&mut self, n: &ir::Node, p: &Plan, ruta: &str, mundo: Affine, cpu_imagen: &mut CpuFn<'_>) -> Result<(), String> {
        match n {
            ir::Node::Group(g) => {
                for (i, c) in g.children.iter().enumerate() {
                    self.nodo(c, &p.hijos[i], &format!("{ruta}.children[{i}]"), mundo, false, false, cpu_imagen)?;
                }
            }
            ir::Node::Image(_) => return Err(format!("{ruta}: un nodo image no se dibuja con vello (debio pasar a CPU)")),
            ir::Node::Shape(s) => {
                let bez = camino(&s.geometry);
                if let Some(f) = &s.fill {
                    let regla = match f.rule {
                        ir::FillRule::Nonzero => Fill::NonZero,
                        ir::FillRule::Evenodd => Fill::EvenOdd,
                    };
                    self.sc.fill(regla, mundo, &pintura(&f.paint), desfase_degradado(&f.paint, mundo), &bez);
                }
                if let Some(st) = &s.stroke {
                    self.sc.stroke(&trazo(st), mundo, &pintura(&st.paint), desfase_degradado(&st.paint, mundo), &bez);
                }
            }
        }
        Ok(())
    }
}

/// Rasteriza en CPU un nodo con su mezcla en `normal`, en el espacio de su padre (`padre`).
fn nodo_en_cpu(n: &ir::Node, padre: Affine, w: u32, h: u32) -> Result<ir::Image, String> {
    let mut nodo = n.clone();
    match &mut nodo {
        ir::Node::Group(g) => g.blend = ir::Blend::Normal,
        ir::Node::Shape(s) => s.blend = ir::Blend::Normal,
        ir::Node::Image(i) => i.blend = ir::Blend::Normal,
    }
    // el grupo envoltorio solo lleva la transformacion del padre: los mattes del nodo se evaluan en su espacio, igual que en el original
    let envoltorio = ir::Node::Group(ir::Group { id: None, transform: Some(padre.as_coeffs()), opacity: 1.0, blend: ir::Blend::Normal, blur: 0.0, blur_v: None, blur_angle: 0.0, blur_one_sided: false, mattes: vec![], piece: None, children: vec![nodo] });
    let escena = ir::Scene { scene_ir: ir::VERSION, canvas: ir::Canvas { width: w, height: h, background: None }, layers: vec![envoltorio] };
    ir::render(&escena)
}

/// Caja de los pixeles no transparentes de una imagen premultiplicada: `(x0, y0, ancho, alto, datos recortados)`; `None` si es toda transparente.
fn recorta(img: &ir::Image) -> Option<(u32, u32, u32, u32, Vec<u8>)> {
    let (w, h) = (img.width as usize, img.height as usize);
    let (mut x0, mut y0, mut x1, mut y1) = (w, h, 0usize, 0usize);
    for y in 0..h {
        let fila = &img.data[y * w * 4..(y + 1) * w * 4];
        if let Some(a) = fila.chunks_exact(4).position(|p| p[3] != 0) {
            let b = fila.chunks_exact(4).rposition(|p| p[3] != 0).unwrap_or(a);
            x0 = x0.min(a);
            x1 = x1.max(b + 1);
            y0 = y0.min(y);
            y1 = y1.max(y + 1);
        }
    }
    if x1 <= x0 || y1 <= y0 {
        return None;
    }
    let mut datos = Vec::with_capacity((x1 - x0) * (y1 - y0) * 4);
    for y in y0..y1 {
        datos.extend_from_slice(&img.data[(y * w + x0) * 4..(y * w + x1) * 4]);
    }
    Some((x0 as u32, y0 as u32, (x1 - x0) as u32, (y1 - y0) as u32, datos))
}

fn ms(t: Instant) -> f64 {
    t.elapsed().as_secs_f64() * 1000.0
}

/// Convierte la salida de vello (RGBA8, color SIN premultiplicar) a la imagen premultiplicada del contrato.
fn a_premultiplicado(raw: &[u8]) -> Vec<u8> {
    let mut out = raw.to_vec();
    for p in out.chunks_exact_mut(4) {
        let a = p[3] as u32;
        for c in &mut p[..3] {
            *c = ((*c as u32 * a + 127) / 255) as u8;
        }
    }
    out
}

/// Pixeles de imagen (nodos en CPU mas la imagen del lote anterior) por pasada que caben con seguridad en el atlas de imagenes de vello.
/// El atlas llega a 8192x8192 (67 M px), pero conserva las imagenes de las pasadas anteriores hasta que llevan 2 generaciones sin usarse
/// y solo las desaloja cuando una nueva no cabe; si despues de eso sigue sin caber, vello la omite SIN aviso (medido: huecos intermitentes
/// de decenas de miles de pixeles con 12 y con 18 M px por pasada, que dependian del historial del atlas). Con 8 M, tres pasadas
/// (36 M con holgura de fragmentacion) caben en 67 M.
const PX_ATLAS_MAX: u64 = 8_000_000;

/// Rasteriza un `scene_ir` con vello.
pub fn renderizar(ctx: &mut Contexto, escena: &ir::Scene, politica: Politica) -> Result<Salida, Error> {
    escena.validate().map_err(Error::Invalida)?;
    let (w, h) = (escena.canvas.width, escena.canvas.height);
    let t0 = Instant::now();
    let fondo = match &escena.canvas.background {
        Some(b) => Some(ir::parse_color(b).map_err(Error::Invalida)?),
        None => None,
    };
    let fondo_opaco = fondo.is_some_and(|c| c[3] >= 1.0);
    let mut planes: Vec<Plan> = escena.layers.iter().enumerate().map(|(i, n)| plan(n, &format!("layers[{i}]"), fondo_opaco, false)).collect();

    // un nodo del nivel superior con una mezcla imposible no tiene padre al que pasar a CPU: se rasteriza toda la escena
    let mut avisos = Vec::new();
    for (i, p) in planes.iter().enumerate() {
        if let Some(m) = &p.necesita_padre {
            avisos.push(Aviso { ruta: format!("layers[{i}]"), motivo: m.clone(), destino: Destino::Escena });
        }
    }
    if avisos.is_empty() {
        for (i, p) in planes.iter().enumerate() {
            recoge(p, &format!("layers[{i}]"), &mut avisos);
        }
    }
    if politica == Politica::Estricta && !avisos.is_empty() {
        return Err(Error::NoSoportado(avisos));
    }
    if avisos.iter().any(|a| a.destino == Destino::Escena) {
        let t = Instant::now();
        let imagen = ir::render(escena).map_err(Error::Invalida)?;
        let informe = Informe { avisos, escena_cpu: true, ms_cpu: ms(t), ..Default::default() };
        return Ok(Salida { imagen, informe });
    }

    // vello no reserva memoria dinamica de forma robusta: si un nodo agota sus buffers (p. ej. la pila de mezclas: 4 096 baldosas con mas de
    // 4 capas anidadas) deja la textura en blanco SIN error (medido: ~3 000 formas a 1920x1080). Se detecta con los contadores de vello y se
    // reparte el nivel superior en lotes de nodos, cada uno sobre el resultado del anterior; un nodo que falla solo se rasteriza en CPU
    // (politica de reserva) o es un error (estricta). Nunca se devuelve la textura en blanco.
    let (raw, informe) = pasadas(ctx, escena, &mut planes, fondo, fondo_opaco, politica, t0)?;
    Ok(Salida { imagen: ir::Image { width: w, height: h, data: a_premultiplicado(&raw) }, informe })
}

/// Los nodos del nivel superior en lotes que se adaptan: un lote que agota la memoria de vello se parte por la mitad; un nodo solo que la
/// agota pasa a CPU (o es un error). Devuelve el RGBA8 SIN premultiplicar de la ultima pasada.
fn pasadas(ctx: &mut Contexto, escena: &ir::Scene, planes: &mut [Plan], fondo: Option<[f32; 4]>, fondo_opaco: bool, politica: Politica, t0: Instant) -> Result<(Vec<u8>, Informe), Error> {
    let (w, h) = (escena.canvas.width, escena.canvas.height);
    let n = planes.len();
    let mut informe = Informe::default();
    let (mut ms_cpu, mut ms_gpu) = (0.0, 0.0);
    let mut previo: Option<Vec<u8>> = None;
    let mut cache: HashMap<usize, Option<Recorte>> = HashMap::new();
    let mut raw: Vec<u8>;
    let (mut s, mut lote) = (0usize, n.max(1));
    loop {
        let e = (s + lote).min(n);
        let rango = s..e;
        let mut parcial = Informe::default();
        let mut em = Em { sc: vello::Scene::new(), w, h, lienzo: Rect::new(0.0, 0.0, w as f64, h as f64), fondo_opaco, informe: &mut parcial, cache: &mut cache };
        match (&previo, fondo) {
            (Some(p), _) => {
                // el lote anterior (con el fondo ya dentro) pasa a ser el destino opaco o translucido de este
                let datos = ImageData { data: Blob::from(p.clone()), format: ImageFormat::Rgba8, alpha_type: ImageAlphaType::AlphaPremultiplied, width: w, height: h };
                em.sc.draw_image(&ImageBrush::new(datos).with_quality(ImageQuality::Low), Affine::IDENTITY);
            }
            (None, Some(c)) => {
                let lienzo = em.lienzo;
                em.sc.fill(Fill::NonZero, Affine::IDENTITY, Color::from_rgba8(q8(c[0]), q8(c[1]), q8(c[2]), q8(c[3])), None, &lienzo);
            }
            (None, None) => {}
        }
        let mut cpu = |n: &ir::Node, padre: Affine| -> Result<ir::Image, String> {
            let t = Instant::now();
            let r = nodo_en_cpu(n, padre, w, h);
            ms_cpu += ms(t);
            r
        };
        for i in rango {
            em.nodo(&escena.layers[i], &planes[i], &format!("layers[{i}]"), Affine::IDENTITY, false, true, &mut cpu).map_err(Error::Invalida)?;
        }
        let sc = em.sc;
        // el atlas de imagenes de vello (8192x8192 como mucho) descarta SIN aviso las imagenes que no le caben: se mide y se evita
        let px_total = parcial.px_cpu + if previo.is_some() { w as u64 * h as u64 } else { 0 };
        let atlas_agotado = px_total > PX_ATLAS_MAX && !(e - s == 1 && planes[s].cpu.is_some());

        let t = Instant::now();
        let Contexto { device, queue, renderer, blanco, etapas_cpu, .. } = &mut *ctx;
        if blanco.as_ref().map(|b| (b.w, b.h)) != Some((w, h)) {
            *blanco = Some(Blanco::nuevo(device, w, h));
        }
        let b = blanco.as_ref().expect("blanco recien creado");
        let params = vello::RenderParams { base_color: Color::from_rgba8(0, 0, 0, 0), width: w, height: h, antialiasing_method: vello::AaConfig::Area };
        let bump = if atlas_agotado {
            None
        } else if *etapas_cpu {
            // con las etapas de vello en CPU no se pueden descargar los contadores: no hay deteccion de memoria agotada
            renderer.render_to_texture(device, queue, &sc, &b.view, &params).map_err(|e| Error::Gpu(format!("render: {e}")))?;
            None
        } else {
            // la variante asincrona espera la descarga de los contadores y nadie sondea el dispositivo si no lo hace otro hilo
            let parar = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
            let sondeo = {
                let (dev, parar) = (device.clone(), parar.clone());
                std::thread::spawn(move || {
                    while !parar.load(std::sync::atomic::Ordering::Acquire) {
                        let _ = dev.poll(vello::wgpu::PollType::Poll);
                        std::thread::sleep(std::time::Duration::from_micros(200));
                    }
                })
            };
            #[allow(deprecated)]
            let r = pollster::block_on(renderer.render_to_texture_async(device, queue, &sc, &b.view, &params, vello::low_level::DebugLayers::none()));
            parar.store(true, std::sync::atomic::Ordering::Release);
            let _ = sondeo.join();
            r.map_err(|e| Error::Gpu(format!("render: {e}")))?
        };
        if std::env::var_os("PEGCRAFT_GPU_TRAZA").is_some() {
            eprintln!("pasada layers[{s}..{e}] previo={} nodos_cpu={} px_cpu={} bump={:?}", previo.is_some(), parcial.nodos_cpu, parcial.px_cpu, bump);
        }
        let fallo = if atlas_agotado {
            Some(format!("atlas de imagenes: {px_total} px de imagen en una pasada, maximo seguro {PX_ATLAS_MAX}"))
        } else {
            bump.filter(|b| b.failed != 0).map(|bp| format!("failed={:#x} binning={} ptcl={} tile={} seg_counts={} segments={} blend={} lines={}", bp.failed, bp.binning, bp.ptcl, bp.tile, bp.seg_counts, bp.segments, bp.blend, bp.lines))
        };
        if let Some(detalle) = fallo {
            ms_gpu += ms(t);
            if e - s > 1 {
                lote = (e - s).div_ceil(2);
                continue;
            }
            // un solo nodo del nivel superior agota la memoria de vello
            let ruta = format!("layers[{s}]");
            if politica == Politica::FallbackCpu && planes[s].cpu.is_none() {
                planes[s].cpu = Some(format!("vello agoto su memoria dinamica con este nodo ({detalle})"));
                continue;
            }
            return Err(Error::NoSoportado(vec![Aviso { ruta, motivo: format!("vello agoto su memoria dinamica con este nodo ({detalle})"), destino: Destino::Nodo }]));
        }
        raw = b.leer(device, queue);
        ms_gpu += ms(t);
        if std::env::var_os("PEGCRAFT_GPU_TRAZA").is_some() {
            let transparentes = raw.chunks_exact(4).filter(|p| p[3] == 0).count();
            eprintln!("  -> pixeles transparentes tras la pasada: {transparentes} de {}", raw.len() / 4);
        }
        informe.nodos_gpu += parcial.nodos_gpu;
        informe.nodos_cpu += parcial.nodos_cpu;
        informe.px_cpu += parcial.px_cpu;
        informe.avisos.extend(parcial.avisos);
        informe.lotes += 1;
        s = e;
        if s >= n {
            break;
        }
        previo = Some(a_premultiplicado(&raw));
        lote = (lote * 2).min(n - s);
    }
    informe.ms_cpu = ms_cpu;
    informe.ms_gpu = ms_gpu;
    informe.ms_traduccion = ms(t0) - ms_cpu - ms_gpu;
    Ok((raw, informe))
}

/// Lee un `scene_ir` desde JSON, lo valida y lo rasteriza con vello.
pub fn renderizar_json(ctx: &mut Contexto, json: &str, politica: Politica) -> Result<Salida, Error> {
    renderizar_json_en(ctx, json, None, politica)
}

/// Igual que `renderizar_json`, con la carpeta del documento para resolver las fuentes `source.path` de los nodos `image`.
pub fn renderizar_json_en(ctx: &mut Contexto, json: &str, base: Option<&std::path::Path>, politica: Politica) -> Result<Salida, Error> {
    let escena = ir::parse_en(json, base).map_err(Error::Invalida)?;
    renderizar(ctx, &escena, politica)
}
