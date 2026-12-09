//! Rasterizador CPU de `scene_ir` v1 / v1.1: formas con kurbo + tiny-skia, composicion propia en f32.

use crate::layer::Layer;
use crate::model::*;
use kurbo::{BezPath, PathEl, Shape as _};
use tiny_skia as sk;

/// Imagen final: RGBA de 8 bits **premultiplicado**, filas de arriba hacia abajo.
pub struct Image {
    pub width: u32,
    pub height: u32,
    pub data: Vec<u8>,
}

impl Image {
    /// Pixel premultiplicado `[r, g, b, a]`.
    pub fn pixel_premul(&self, x: u32, y: u32) -> [u8; 4] {
        let o = ((y * self.width + x) * 4) as usize;
        [self.data[o], self.data[o + 1], self.data[o + 2], self.data[o + 3]]
    }

    /// Pixel sin premultiplicar (redondeo al mas cercano); con alfa 0 devuelve `[0, 0, 0, 0]`.
    pub fn pixel(&self, x: u32, y: u32) -> [u8; 4] {
        let p = self.pixel_premul(x, y);
        if p[3] == 0 {
            return [0, 0, 0, 0];
        }
        let un = |c: u8| ((c as f32 * 255.0 / p[3] as f32).round()).clamp(0.0, 255.0) as u8;
        [un(p[0]), un(p[1]), un(p[2]), p[3]]
    }

    /// Escribe un PNG (sin premultiplicar, como exige el formato).
    pub fn save_png(&self, path: &str) -> Result<(), String> {
        let _png = crate::tiempos::etapa(crate::tiempos::Etapa::Png);
        let mut pm = sk::Pixmap::new(self.width, self.height).ok_or("lienzo de tamano invalido")?;
        pm.data_mut().copy_from_slice(&self.data);
        pm.save_png(path).map_err(|e| format!("png: {e}"))
    }
}

/// Rasteriza con la ruta lenta de referencia: una capa f32 del lienzo completo por nodo. Es la semantica normativa; el
/// rasterizador rapido (`fast.rs`) debe dar el mismo resultado y se compara contra esta en las pruebas.
pub fn render_slow(scene: &Scene) -> Result<Image, String> {
    scene.validate()?;
    let (w, h) = (scene.canvas.width as usize, scene.canvas.height as usize);
    let mut canvas = Layer::new(w, h);
    if let Some(bg) = &scene.canvas.background {
        canvas.fill(parse_color(bg)?);
    }
    for n in &scene.layers {
        let l = render_node(n, sk::Transform::identity(), w, h)?;
        canvas.composite(&l, n.blend());
    }
    Ok(Image { width: w as u32, height: h as u32, data: cuantiza(&canvas.d) })
}

pub(crate) fn affine(t: &Option<Affine>) -> sk::Transform {
    match t {
        Some(m) => sk::Transform::from_row(m[0] as f32, m[1] as f32, m[2] as f32, m[3] as f32, m[4] as f32, m[5] as f32),
        None => sk::Transform::identity(),
    }
}

/// Renderiza un nodo a una capa propia, ya con desenfoque, mattes y opacidad aplicados (en ese orden).
/// `parent` es la transformacion acumulada del padre; los mattes se evaluan en ese mismo espacio.
///
/// v1.1: con `blur > 0` el contenido se rasteriza en un lienzo ampliado `m = ceil(3 sigma)` px por lado, se desenfoca
/// y solo despues se recorta al lienzo: lo que cae fuera del lienzo contribuye al desenfoque.
fn render_node(n: &Node, parent: sk::Transform, w: usize, h: usize) -> Result<Layer, String> {
    let (t, opacity, blur, mattes) = n.comunes();
    let desenf = n.desenfoque();
    let m = if desenf.isotropico() {
        if blur >= 0.05 {
            (3.0 * blur as f32).ceil() as usize
        } else {
            0
        }
    } else {
        desenf.margen() as usize
    };
    let (cw, ch) = (w + 2 * m, h + 2 * m);
    let base = if m > 0 { sk::Transform::from_translate(m as f32, m as f32).pre_concat(parent) } else { parent };
    let world = base.pre_concat(affine(t));
    let mut layer = match n {
        Node::Group(g) => {
            let mut acc = Layer::new(cw, ch);
            for c in &g.children {
                let l = render_node(c, world, cw, ch)?;
                acc.composite(&l, c.blend());
            }
            acc
        }
        Node::Shape(s) => render_shape(s, world, cw, ch)?,
        Node::Image(i) => render_image(i, world, cw, ch)?,
    };
    if desenf.activo() {
        if desenf.isotropico() {
            layer.blur(blur as f32);
        } else {
            layer.blur_dir(desenf.su as f32, desenf.sv as f32, desenf.angulo, desenf.unilateral);
        }
        if m > 0 {
            layer = layer.crop(m, w, h);
        }
    }
    for mt in mattes {
        let src = render_node(&mt.source, parent, w, h)?;
        layer.mask(&src, mt.mode);
    }
    layer.scale(opacity as f32);
    Ok(layer)
}

fn to_path(bp: &BezPath) -> Option<sk::Path> {
    let mut pb = sk::PathBuilder::new();
    for el in bp.elements() {
        match *el {
            PathEl::MoveTo(p) => pb.move_to(p.x as f32, p.y as f32),
            PathEl::LineTo(p) => pb.line_to(p.x as f32, p.y as f32),
            PathEl::QuadTo(a, p) => pb.quad_to(a.x as f32, a.y as f32, p.x as f32, p.y as f32),
            PathEl::CurveTo(a, b, p) => pb.cubic_to(a.x as f32, a.y as f32, b.x as f32, b.y as f32, p.x as f32, p.y as f32),
            PathEl::ClosePath => pb.close(),
        }
    }
    pb.finish()
}

pub(crate) fn geometry_path(g: &Geometry) -> Result<Option<sk::Path>, String> {
    let bp = match g {
        Geometry::Path(d) => BezPath::from_svg(d).map_err(|e| format!("path: {e}"))?,
        Geometry::Rect(r) => {
            let rect = kurbo::Rect::new(r.x, r.y, r.x + r.width, r.y + r.height);
            if r.radius > 0.0 {
                kurbo::RoundedRect::from_rect(rect, r.radius).to_path(0.01)
            } else {
                rect.to_path(0.01)
            }
        }
        Geometry::Ellipse(e) => kurbo::Ellipse::new((e.cx, e.cy), (e.rx, e.ry), 0.0).to_path(0.01),
    };
    Ok(to_path(&bp))
}

fn stops_sk(stops: &[Stop]) -> Result<Vec<sk::GradientStop>, String> {
    stops
        .iter()
        .map(|s| {
            let c = parse_color(&s.color)?;
            Ok(sk::GradientStop::new(s.offset as f32, sk::Color::from_rgba(c[0], c[1], c[2], c[3]).ok_or("color invalido")?))
        })
        .collect()
}

pub(crate) fn paint_sk(p: &Paint) -> Result<sk::Paint<'static>, String> {
    let mut paint = sk::Paint::default();
    paint.anti_alias = true;
    match p {
        Paint::Solid { color } => {
            let c = parse_color(color)?;
            paint.set_color(sk::Color::from_rgba(c[0], c[1], c[2], c[3]).ok_or("color invalido")?);
        }
        Paint::Linear { x1, y1, x2, y2, stops } => {
            paint.shader = sk::LinearGradient::new(
                sk::Point::from_xy(*x1 as f32, *y1 as f32),
                sk::Point::from_xy(*x2 as f32, *y2 as f32),
                stops_sk(stops)?,
                sk::SpreadMode::Pad,
                sk::Transform::identity(),
            )
            .ok_or("degradado lineal degenerado")?;
        }
        Paint::Radial { cx, cy, r, stops } => {
            let c = sk::Point::from_xy(*cx as f32, *cy as f32);
            paint.shader = sk::RadialGradient::new(c, 0.0, c, *r as f32, stops_sk(stops)?, sk::SpreadMode::Pad, sk::Transform::identity())
                .ok_or("degradado radial degenerado")?;
        }
    }
    Ok(paint)
}

pub(crate) fn fill_rule_sk(r: FillRule) -> sk::FillRule {
    match r {
        FillRule::Nonzero => sk::FillRule::Winding,
        FillRule::Evenodd => sk::FillRule::EvenOdd,
    }
}

pub(crate) fn stroke_sk(st: &Stroke) -> sk::Stroke {
    let mut stroke = sk::Stroke::default();
    stroke.width = st.width as f32;
    stroke.miter_limit = st.miter_limit as f32;
    stroke.line_cap = match st.cap {
        Cap::Butt => sk::LineCap::Butt,
        Cap::Round => sk::LineCap::Round,
        Cap::Square => sk::LineCap::Square,
    };
    stroke.line_join = match st.join {
        Join::Miter => sk::LineJoin::Miter,
        Join::Round => sk::LineJoin::Round,
        Join::Bevel => sk::LineJoin::Bevel,
    };
    stroke
}

/// Pinta el trazo de una forma: con el perfil `area` el del rasterizador de formas; con `line` el perfil de linea (LN01). Compartido por la ruta lenta y la rapida.
pub(crate) fn pinta_trazo(pm: &mut sk::Pixmap, path: &sk::Path, st: &Stroke, world: sk::Transform) -> Result<(), String> {
    match st.profile {
        StrokeProfile::Area => {
            pm.stroke_path(path, &paint_sk(&st.paint)?, &stroke_sk(st), world, None);
            Ok(())
        }
        StrokeProfile::Line => crate::linea::traza_linea(pm, path, st, world),
    }
}

fn render_shape(s: &Shape, world: sk::Transform, w: usize, h: usize) -> Result<Layer, String> {
    let mut pm = sk::Pixmap::new(w as u32, h as u32).ok_or("lienzo de tamano invalido")?;
    if let Some(path) = geometry_path(&s.geometry)? {
        if let Some(f) = &s.fill {
            let rule = fill_rule_sk(f.rule);
            pm.fill_path(&path, &paint_sk(&f.paint)?, rule, world, None);
        }
        if let Some(st) = &s.stroke {
            pinta_trazo(&mut pm, &path, st, world)?;
        }
    }
    Ok(Layer::from_pixmap(&pm))
}

/// Imagen (v1.2): el rasterizado de area exacto de `imagen::rasteriza` volcado a una capa del lienzo completo.
fn render_image(i: &ImageNode, world: sk::Transform, w: usize, h: usize) -> Result<Layer, String> {
    let mut l = Layer::new(w, h);
    if let Some(r) = raster_imagen(i, world, (0, 0, w as i32, h as i32))? {
        let cw = (r.caja.2 - r.caja.0) as usize;
        for y in r.caja.1..r.caja.3 {
            let (o, s) = (((y as usize) * w + r.caja.0 as usize) * 4, ((y - r.caja.1) as usize) * cw * 4);
            l.d[o..o + cw * 4].copy_from_slice(&r.d[s..s + cw * 4]);
        }
    }
    Ok(l)
}

/// Rasteriza un nodo `image` con la transformacion `world` dentro de `ventana`. Compartido por la ruta lenta y la rapida.
pub(crate) fn raster_imagen(i: &ImageNode, world: sk::Transform, ventana: crate::imagen::Caja) -> Result<Option<crate::imagen::Raster>, String> {
    let pix = i.pixels.as_ref().ok_or("imagen sin resolver: use parse/parse_en o Scene::resolve_images antes de rasterizar")?;
    let (dw, dh) = i.tamano().ok_or("imagen sin tamano")?;
    let m = matriz_f64(world);
    Ok(match i.filter {
        crate::model::ImageFilter::Area => crate::imagen::rasteriza(pix, dw, dh, &m, ventana, false),
        crate::model::ImageFilter::SharpBilinear => crate::imagen::rasteriza_afilado(pix, dw, dh, &m, ventana),
        crate::model::ImageFilter::SharpBox => crate::imagen::rasteriza_muestreo(pix, dw, dh, &m, ventana, i.repeat == crate::model::ImageRepeat::Tile),
    })
}

/// `[a, b, c, d, e, f]` de scene_ir (`x' = a x + c y + e`) desde la transformacion de tiny-skia.
pub(crate) fn matriz_f64(t: sk::Transform) -> [f64; 6] {
    [t.sx as f64, t.ky as f64, t.kx as f64, t.sy as f64, t.tx as f64, t.ty as f64]
}

/// Cuantiza f32 premultiplicado a 8 bits (una sola vez, al emitir la imagen).
pub(crate) fn cuantiza(d: &[f32]) -> Vec<u8> {
    d.iter().map(|v| (v.clamp(0.0, 1.0) * 255.0 + 0.5).floor() as u8).collect()
}
