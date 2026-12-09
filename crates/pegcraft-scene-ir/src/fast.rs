//! Rasterizador rapido de `scene_ir`: la misma semantica que `raster::render_slow`, con capas acotadas.
//!
//! La ruta lenta crea por nodo una capa f32 del lienzo completo (33 MB a 1920x1080). Aqui cada nodo produce un `Tile`:
//! una ventana rectangular de pixeles (en las coordenadas del lienzo del propio nodo, que un desenfoque amplia) y todo
//! lo que queda fuera de la ventana es transparente. La equivalencia se apoya en tres hechos del contrato: (1) un pixel
//! fuente de alfa 0 no cambia el destino; (2) matte y opacidad multiplican, y 0 por cualquier k sigue siendo 0;
//! (3) el desenfoque suma terminos `k * 0 = 0` fuera del contenido. Las formulas de mezcla son las mismas
//! (`layer::blend_px`), el desenfoque suma en el mismo orden y las formas se pintan con la misma transformacion que en
//! la ruta lenta, asi que el resultado es identico byte a byte (ver `docs/informes/rendimiento-scene-ir.md`).

use crate::layer::{blend_px, Layer};
use crate::model::*;
use crate::raster::{affine, cuantiza, fill_rule_sk, geometry_path, matriz_f64, paint_sk, pinta_trazo, raster_imagen, Image};
use crate::tiempos::{etapa, fuente_de_matte, Etapa};
use std::sync::atomic::{AtomicUsize, Ordering};
use tiny_skia as sk;

/// Rectangulo `[x0, x1) x [y0, y1)` en pixeles absolutos del lienzo.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Rect {
    x0: i32,
    y0: i32,
    x1: i32,
    y1: i32,
}

impl Rect {
    const VACIO: Rect = Rect { x0: 0, y0: 0, x1: 0, y1: 0 };
    fn es_vacio(&self) -> bool {
        self.x1 <= self.x0 || self.y1 <= self.y0
    }
    fn w(&self) -> usize {
        (self.x1 - self.x0).max(0) as usize
    }
    fn h(&self) -> usize {
        (self.y1 - self.y0).max(0) as usize
    }
    fn inter(&self, o: &Rect) -> Rect {
        let r = Rect { x0: self.x0.max(o.x0), y0: self.y0.max(o.y0), x1: self.x1.min(o.x1), y1: self.y1.min(o.y1) };
        if r.es_vacio() {
            Rect::VACIO
        } else {
            r
        }
    }
    fn union(&self, o: &Rect) -> Rect {
        if self.es_vacio() {
            return *o;
        }
        if o.es_vacio() {
            return *self;
        }
        Rect { x0: self.x0.min(o.x0), y0: self.y0.min(o.y0), x1: self.x1.max(o.x1), y1: self.y1.max(o.y1) }
    }
    fn desplaza(&self, dx: i32, dy: i32) -> Rect {
        Rect { x0: self.x0 + dx, y0: self.y0 + dy, x1: self.x1 + dx, y1: self.y1 + dy }
    }
    fn amplia(&self, m: i32) -> Rect {
        Rect { x0: self.x0 - m, y0: self.y0 - m, x1: self.x1 + m, y1: self.y1 + m }
    }
}

/// Capa RGBA premultiplicada f32 que solo guarda la ventana `r`; fuera de ella es transparente.
struct Tile {
    r: Rect,
    d: Vec<f32>,
}

impl Tile {
    fn nuevo(r: Rect) -> Tile {
        Tile { r, d: vec![0.0; r.w() * r.h() * 4] }
    }

    fn vacio() -> Tile {
        Tile { r: Rect::VACIO, d: Vec::new() }
    }

    fn idx(&self, x: i32, y: i32) -> usize {
        (((y - self.r.y0) as usize) * self.r.w() + (x - self.r.x0) as usize) * 4
    }

    fn fill(&mut self, c: [f32; 4]) {
        let p = [c[0] * c[3], c[1] * c[3], c[2] * c[3], c[3]];
        for px in self.d.chunks_exact_mut(4) {
            px.copy_from_slice(&p);
        }
    }

    /// Ventana `r` de un `Pixmap` del lienzo completo (RGBA8 premultiplicado).
    fn de_pixmap(pm: &sk::Pixmap, r: Rect) -> Tile {
        let mut t = Tile::nuevo(r);
        let (pw, n) = (pm.width() as usize, r.w() * 4);
        for y in r.y0..r.y1 {
            let si = (y as usize * pw + r.x0 as usize) * 4;
            let di = t.idx(r.x0, y);
            for (o, &v) in t.d[di..di + n].iter_mut().zip(&pm.data()[si..si + n]) {
                *o = v as f32 / 255.0;
            }
        }
        t
    }

    /// Mueve la ventana `dx, dy` pixeles (los datos no cambian).
    fn desplaza(mut self, dx: i32, dy: i32) -> Tile {
        self.r = self.r.desplaza(dx, dy);
        self
    }

    /// Compone `src` (otro tile) encima de `self` solo donde se solapan; fuera de `src` no hay nada que componer.
    fn compone(&mut self, src: &Tile, blend: Blend) {
        let r = self.r.inter(&src.r);
        if r.es_vacio() {
            return;
        }
        let n = r.w() * 4;
        for y in r.y0..r.y1 {
            let (di, si) = (self.idx(r.x0, y), src.idx(r.x0, y));
            for (dp, sp) in self.d[di..di + n].chunks_exact_mut(4).zip(src.d[si..si + n].chunks_exact(4)) {
                blend_px(dp, sp, blend);
            }
        }
    }

    /// Compone directamente la ventana `r` de un `Pixmap` del lienzo completo, sin pasar por un tile intermedio.
    fn compone_pixmap(&mut self, pm: &sk::Pixmap, r: Rect, blend: Blend) {
        let rr = self.r.inter(&r);
        if rr.es_vacio() {
            return;
        }
        let pw = pm.width() as usize;
        let data = pm.data();
        for y in rr.y0..rr.y1 {
            let di = self.idx(rr.x0, y);
            let si = (y as usize * pw + rr.x0 as usize) * 4;
            for i in 0..rr.w() {
                let s = &data[si + i * 4..si + i * 4 + 4];
                if s[3] == 0 {
                    continue; // alfa 0: no cambia el destino
                }
                let sp = [s[0] as f32 / 255.0, s[1] as f32 / 255.0, s[2] as f32 / 255.0, s[3] as f32 / 255.0];
                blend_px(&mut self.d[di + i * 4..di + i * 4 + 4], &sp, blend);
            }
        }
    }

    fn recorta(self, r: Rect) -> Tile {
        let rr = self.r.inter(&r);
        if rr.es_vacio() {
            return Tile::vacio();
        }
        if rr == self.r {
            return self;
        }
        let mut out = Tile::nuevo(rr);
        let n = rr.w() * 4;
        for y in rr.y0..rr.y1 {
            let (si, oi) = (self.idx(rr.x0, y), out.idx(rr.x0, y));
            out.d[oi..oi + n].copy_from_slice(&self.d[si..si + n]);
        }
        out
    }

    fn escala(&mut self, k: f32) {
        if k == 1.0 {
            return;
        }
        for v in self.d.iter_mut() {
            *v *= k;
        }
    }

    /// Matte: `Inside` deja solo donde el matte tiene alfa (fuera de su ventana el alfa es 0: se descarta);
    /// `Outside` multiplica por `1 - alfa` solo donde hay matte (fuera de su ventana el factor es 1).
    fn mascara(self, matte: &Tile, modo: MatteMode) -> Tile {
        let mut t = match modo {
            MatteMode::Inside => self.recorta(matte.r),
            MatteMode::Outside => self,
        };
        let r = t.r.inter(&matte.r);
        if r.es_vacio() {
            return t;
        }
        for y in r.y0..r.y1 {
            let (ti, mi) = (t.idx(r.x0, y), matte.idx(r.x0, y));
            for i in 0..r.w() {
                let a = matte.d[mi + i * 4 + 3];
                let k = match modo {
                    MatteMode::Inside => a,
                    MatteMode::Outside => 1.0 - a,
                };
                for v in t.d[ti + i * 4..ti + i * 4 + 4].iter_mut() {
                    *v *= k;
                }
            }
        }
        t
    }

    /// BL07: desenfoque con un sigma por eje, angulo y/o nucleo unilateral. Pasa por la misma `Layer::blur_dir` que la ruta lenta
    /// (el resultado es identico por construccion): el tile se vuelca en una capa del lienzo `ctx` y se devuelve la capa entera.
    fn desenfoca_dir(&self, d: &Desenfoque, ctx: Rect) -> Tile {
        if !d.activo() || self.r.es_vacio() {
            return Tile { r: self.r, d: self.d.clone() };
        }
        let (lw, lh) = (ctx.x1.max(0) as usize, ctx.y1.max(0) as usize);
        let mut capa = Layer::new(lw, lh);
        let r = self.r.inter(&Rect { x0: 0, y0: 0, x1: lw as i32, y1: lh as i32 });
        if r.es_vacio() {
            return Tile::vacio();
        }
        for y in r.y0..r.y1 {
            let n = r.w() * 4;
            let so = self.idx(r.x0, y);
            let dof = ((y as usize) * lw + r.x0 as usize) * 4;
            capa.d[dof..dof + n].copy_from_slice(&self.d[so..so + n]);
        }
        capa.blur_dir(d.su as f32, d.sv as f32, d.angulo, d.unilateral);
        Tile { r: Rect { x0: 0, y0: 0, x1: lw as i32, y1: lh as i32 }, d: capa.d }
    }

    /// Desenfoque gaussiano separable (mismo nucleo y mismo orden de suma que `Layer::blur`) dentro del lienzo `ctx`.
    /// Devuelve la ventana ampliada por el radio, acotada a `ctx` y a `visible` (lo unico que se va a usar). Con `solo_alfa` (fuente de un matte, de la que
    /// solo se lee el alfa) los canales de color quedan en cero. Las pasadas estan en `desenfoque.rs`.
    fn desenfoca(&self, sigma: f32, ctx: Rect, visible: Rect, solo_alfa: bool) -> Tile {
        if sigma < 0.05 || self.r.es_vacio() {
            return Tile { r: self.r, d: self.d.clone() };
        }
        let r = (3.0 * sigma).ceil() as i32;
        let mut k: Vec<f32> = (-r..=r).map(|i| (-((i * i) as f32) / (2.0 * sigma * sigma)).exp()).collect();
        let total: f32 = k.iter().sum();
        k.iter_mut().for_each(|v| *v /= total);
        let caja = self.r.amplia(r).inter(&ctx).inter(&visible);
        if caja.es_vacio() {
            return Tile::vacio();
        }
        let a_caja = |c: Rect| crate::desenfoque::Caja { x0: c.x0, y0: c.y0, x1: c.x1, y1: c.y1 };
        // filas de contenido fuera de `ctx` no cuentan (como siempre)
        Tile { r: caja, d: crate::desenfoque::separable(&self.d, a_caja(self.r), a_caja(caja), (ctx.y0, ctx.y1), &k, solo_alfa) }
    }
}

static HILOS: AtomicUsize = AtomicUsize::new(0);

/// Fija cuantos hilos usa el rasterizador rapido (0 = todos los disponibles). El resultado no depende de este valor.
pub fn fija_hilos(n: usize) {
    HILOS.store(n, Ordering::Relaxed);
}

/// Reparte las filas de `d` (de `ancho` valores cada una) entre los hilos disponibles y llama `f(indice_de_fila, fila)`.
/// Cada fila se calcula de forma independiente, asi que el resultado no depende del numero de hilos.
pub(crate) fn par_filas<F: Fn(usize, &mut [f32]) + Sync>(d: &mut [f32], ancho: usize, f: F) {
    par_trozos(d, ancho, |primera, trozo| {
        for (i, fila) in trozo.chunks_exact_mut(ancho.max(1)).enumerate() {
            f(primera + i, fila);
        }
    });
}

/// Como `par_filas`, pero cada hilo recibe sus filas contiguas juntas: `f(indice_de_la_primera, filas)`. Con un solo hilo se llama una vez, sin crear hilos.
pub(crate) fn par_trozos<F: Fn(usize, &mut [f32]) + Sync>(d: &mut [f32], ancho: usize, f: F) {
    let filas = if ancho == 0 { 0 } else { d.len() / ancho };
    let hilos = match HILOS.load(Ordering::Relaxed) {
        0 => std::thread::available_parallelism().map_or(1, |n| n.get()),
        n => n,
    }
    .min(filas);
    if hilos <= 1 || d.len() < 200_000 {
        if filas > 0 {
            f(0, d);
        }
        return;
    }
    let por_hilo = filas.div_ceil(hilos);
    std::thread::scope(|s| {
        for (t, trozo) in d.chunks_mut(por_hilo * ancho).enumerate() {
            let f = &f;
            s.spawn(move || f(t * por_hilo, trozo));
        }
    });
}

/// Rasteriza una escena con capas acotadas. Mismo contrato que `render_slow`.
pub fn render_fast(scene: &Scene) -> Result<Image, String> {
    {
        let _lectura = etapa(Etapa::Lectura);
        scene.validate()?;
    }
    let _composicion = etapa(Etapa::Composicion);
    let (w, h) = (scene.canvas.width as i32, scene.canvas.height as i32);
    let lienzo = Rect { x0: 0, y0: 0, x1: w, y1: h };
    let mut canvas = Tile::nuevo(lienzo);
    if let Some(bg) = &scene.canvas.background {
        canvas.fill(parse_color(bg)?);
    }
    for n in &scene.layers {
        componer_en(&mut canvas, n, sk::Transform::identity(), lienzo)?;
    }
    Ok(Image { width: w as u32, height: h as u32, data: cuantiza(&canvas.d) })
}

fn campos(n: &Node) -> (&Option<Affine>, f64, f64, &Vec<Matte>) {
    n.comunes()
}

/// Hoja que se puede componer directamente sobre el padre: forma normal, opaca, sin matte ni desenfoque efectivo.
fn hoja_simple(n: &Node) -> Option<&Shape> {
    match n {
        Node::Shape(s) if s.blend == Blend::Normal && s.opacity == 1.0 && s.mattes.is_empty() && !n.desenfoque().activo() => Some(s),
        _ => None,
    }
}

/// Compone el nodo `n` sobre `acc` (cuya ventana ya cubre el nodo) con su modo de mezcla. `ctx` es el lienzo del nodo
/// (origen 0, como en la ruta lenta: cada desenfoque abre un lienzo ampliado y las transformaciones lo absorben).
fn componer_en(acc: &mut Tile, n: &Node, parent: sk::Transform, ctx: Rect) -> Result<(), String> {
    if let Some(s) = hoja_simple(n) {
        let world = parent.pre_concat(affine(&s.transform));
        if let Some(d) = dibuja_forma(s, world, ctx)? {
            acc.compone_pixmap(d.pm(), d.r, Blend::Normal);
        }
        return Ok(());
    }
    let t = tile_nodo(n, parent, ctx, false)?;
    acc.compone(&t, n.blend());
    Ok(())
}

/// Transformacion base de un nodo con desenfoque efectivo `m`: el lienzo ampliado desplaza el contenido `m` px.
fn base_de(parent: sk::Transform, m: i32) -> sk::Transform {
    if m > 0 {
        sk::Transform::from_translate(m as f32, m as f32).pre_concat(parent)
    } else {
        parent
    }
}

/// Ventana del lienzo `ctx` dentro del lienzo ampliado `ctx2` (que lo rodea `m` px por lado).
fn ventana(ctx: Rect, m: i32) -> Rect {
    Rect { x0: m, y0: m, x1: m + ctx.w() as i32, y1: m + ctx.h() as i32 }
}

/// Caja conservadora (en pixeles de `ctx`, ya acotada a el) de lo que puede pintar el nodo.
fn limites(n: &Node, parent: sk::Transform, ctx: Rect) -> Result<Rect, String> {
    let (t, _, blur, _) = campos(n);
    let m = margen_de(&n.desenfoque(), blur);
    let ctx2 = Rect { x0: 0, y0: 0, x1: ctx.x1 + 2 * m, y1: ctx.y1 + 2 * m };
    let world = base_de(parent, m).pre_concat(affine(t));
    let r = match n {
        Node::Group(g) => {
            let mut u = Rect::VACIO;
            for c in &g.children {
                u = u.union(&limites(c, world, ctx2)?);
            }
            u
        }
        Node::Shape(s) => match geometry_path(&s.geometry)? {
            Some(p) => caja_forma(s, &p, world).inter(&ctx2),
            None => Rect::VACIO,
        },
        Node::Image(i) => caja_imagen(i, world).inter(&ctx2),
    };
    if m == 0 {
        return Ok(r.inter(&ctx));
    }
    let r = r.amplia(m).inter(&ctx2).inter(&ventana(ctx, m));
    Ok(if r.es_vacio() { r } else { r.desplaza(-m, -m) })
}

/// Margen del lienzo ampliado: el de `blur` si el desenfoque es isotropico (como siempre) y `Desenfoque::margen` si no.
fn margen_de(d: &Desenfoque, blur: f64) -> i32 {
    if d.isotropico() {
        margen(blur)
    } else {
        d.margen()
    }
}

fn margen(blur: f64) -> i32 {
    if blur >= 0.05 {
        (3.0 * blur as f32).ceil() as i32
    } else {
        0
    }
}

/// Caja (px del lienzo, con 2 px de holgura por el antialias) de la forma ya transformada, incluido el trazo.
fn caja_forma(s: &Shape, p: &sk::Path, world: sk::Transform) -> Rect {
    let b = p.bounds();
    let mut ex = 0.0f32;
    if let Some(st) = &s.stroke {
        // un vertice en punta (ingleta) llega a `miter_limit * w/2`; el remate cuadrado, a `w/2 * sqrt 2`
        ex = (st.width as f32) * 0.5 * (st.miter_limit as f32).max(1.5);
    }
    let (l, t, r, bo) = (b.left() - ex, b.top() - ex, b.right() + ex, b.bottom() + ex);
    let mut pts = [sk::Point::from_xy(l, t), sk::Point::from_xy(r, t), sk::Point::from_xy(r, bo), sk::Point::from_xy(l, bo)];
    world.map_points(&mut pts);
    let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
    for p in &pts {
        x0 = x0.min(p.x);
        y0 = y0.min(p.y);
        x1 = x1.max(p.x);
        y1 = y1.max(p.y);
    }
    if !(x0.is_finite() && y0.is_finite() && x1.is_finite() && y1.is_finite()) {
        return Rect { x0: i32::MIN / 4, y0: i32::MIN / 4, x1: i32::MAX / 4, y1: i32::MAX / 4 };
    }
    let c = |v: f32| v.clamp(-1.0e9, 1.0e9);
    Rect { x0: c((x0 - 2.0).floor()) as i32, y0: c((y0 - 2.0).floor()) as i32, x1: c((x1 + 2.0).ceil()) as i32, y1: c((y1 + 2.0).ceil()) as i32 }
}

/// Caja entera de una imagen ya colocada (vacia si la matriz es singular o la fuente no esta resuelta).
fn caja_imagen(i: &ImageNode, world: sk::Transform) -> Rect {
    let Some((dw, dh)) = i.tamano() else { return Rect::VACIO };
    if i.repeat == crate::model::ImageRepeat::Tile {
        // TX04: el mosaico cubre todo el plano; la caja la acota quien intersecta con la ventana. Una matriz singular o no finita no pinta nada.
        let m = matriz_f64(world);
        let det = m[0] * m[3] - m[1] * m[2];
        return if det.is_finite() && det.abs() >= 1e-12 { Rect { x0: i32::MIN / 4, y0: i32::MIN / 4, x1: i32::MAX / 4, y1: i32::MAX / 4 } } else { Rect::VACIO };
    }
    match crate::imagen::caja_de(dw, dh, &matriz_f64(world)) {
        Some((x0, y0, x1, y1)) => Rect { x0, y0, x1, y1 },
        None => Rect::VACIO,
    }
}

// Pixmaps de trabajo reutilizables (uno por hilo y tamano). Siempre vuelven limpios: `Dibujo` borra su caja al soltarse.
thread_local! {
    static POOL: std::cell::RefCell<Vec<sk::Pixmap>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// Deja el estado propio de este hilo como recien creado. Para quien sigue renderizando en un hilo despues de atrapar un panico (el lote).
pub fn limpia_hilo() {
    POOL.with(|p| p.borrow_mut().clear());
}

fn toma_pixmap(w: u32, h: u32) -> Result<sk::Pixmap, String> {
    let del_pool = POOL.with(|p| {
        let mut p = p.borrow_mut();
        p.iter().position(|pm| pm.width() == w && pm.height() == h).map(|i| p.swap_remove(i))
    });
    match del_pool {
        Some(pm) => Ok(pm),
        None => sk::Pixmap::new(w, h).ok_or_else(|| "lienzo de tamano invalido".to_string()),
    }
}

/// Resultado de pintar una forma: el pixmap del lienzo (solo la caja `r` tiene algo) y esa caja.
struct Dibujo {
    pm: Option<sk::Pixmap>,
    r: Rect,
}

impl Dibujo {
    fn pm(&self) -> &sk::Pixmap {
        self.pm.as_ref().expect("pixmap presente hasta soltarse")
    }
}

impl Drop for Dibujo {
    fn drop(&mut self) {
        if let Some(mut pm) = self.pm.take() {
            let (pw, r) = (pm.width() as usize, self.r);
            let data = pm.data_mut();
            for y in r.y0..r.y1 {
                let o = (y as usize * pw + r.x0 as usize) * 4;
                data[o..o + r.w() * 4].fill(0);
            }
            POOL.with(|p| {
                let mut p = p.borrow_mut();
                if p.len() < 8 {
                    p.push(pm);
                }
            });
        }
    }
}

/// Pinta una forma con la MISMA transformacion que la ruta lenta, sobre un `Pixmap` del lienzo `ctx`, y devuelve la
/// caja de la forma. La reserva de memoria es perezosa (paginas a cero): solo cuestan las paginas de la caja.
/// Pintar con la misma transformacion y sin origen desplazado es lo que da el mismo resultado byte a byte.
fn dibuja_forma(s: &Shape, world: sk::Transform, ctx: Rect) -> Result<Option<Dibujo>, String> {
    let _formas = etapa(Etapa::Formas);
    let Some(path) = geometry_path(&s.geometry)? else { return Ok(None) };
    let r = caja_forma(s, &path, world).inter(&ctx);
    if r.es_vacio() {
        return Ok(None);
    }
    let mut pm = toma_pixmap(ctx.w() as u32, ctx.h() as u32)?;
    if let Some(f) = &s.fill {
        pm.fill_path(&path, &paint_sk(&f.paint)?, fill_rule_sk(f.rule), world, None);
    }
    if let Some(st) = &s.stroke {
        pinta_trazo(&mut pm, &path, st, world)?;
    }
    Ok(Some(Dibujo { pm: Some(pm), r }))
}

/// Renderiza un nodo a un tile propio, con desenfoque, mattes y opacidad aplicados en ese orden (como la ruta lenta).
/// `solo_alfa`: el tile es la fuente de un matte y de el solo se va a leer el alfa (el desenfoque no calcula color).
fn tile_nodo(n: &Node, parent: sk::Transform, ctx: Rect, solo_alfa: bool) -> Result<Tile, String> {
    let (t, opacity, blur, mattes) = campos(n);
    let desenf = n.desenfoque();
    let m = margen_de(&desenf, blur);
    let ctx2 = Rect { x0: 0, y0: 0, x1: ctx.x1 + 2 * m, y1: ctx.y1 + 2 * m };
    let world = base_de(parent, m).pre_concat(affine(t));
    let mut tile = match n {
        Node::Group(g) => {
            let mut u = Rect::VACIO;
            for c in &g.children {
                u = u.union(&limites(c, world, ctx2)?);
            }
            let mut acc = Tile::nuevo(u.inter(&ctx2));
            if !acc.r.es_vacio() {
                for c in &g.children {
                    componer_en(&mut acc, c, world, ctx2)?;
                }
            }
            acc
        }
        Node::Shape(s) => match dibuja_forma(s, world, ctx2)? {
            Some(d) => Tile::de_pixmap(d.pm(), d.r),
            None => Tile::vacio(),
        },
        Node::Image(i) => {
            let _imagenes = etapa(Etapa::Imagenes);
            match raster_imagen(i, world, (ctx2.x0, ctx2.y0, ctx2.x1, ctx2.y1))? {
                Some(r) => Tile { r: Rect { x0: r.caja.0, y0: r.caja.1, x1: r.caja.2, y1: r.caja.3 }, d: r.d },
                None => Tile::vacio(),
            }
        }
    };
    if desenf.activo() {
        let _desenfoque = etapa(Etapa::Desenfoque);
        // despues del desenfoque solo se usa la ventana del lienzo del padre
        let visible = if m > 0 { ventana(ctx, m) } else { ctx2 };
        tile = if desenf.isotropico() { tile.desenfoca(blur as f32, ctx2, visible, solo_alfa) } else { tile.desenfoca_dir(&desenf, ctx2) };
        if m > 0 {
            tile = tile.recorta(ventana(ctx, m)).desplaza(-m, -m);
        }
    }
    for mt in mattes {
        let src = {
            let _fuente = fuente_de_matte();
            tile_nodo(&mt.source, parent, ctx, true)?
        };
        let _mattes = etapa(Etapa::Mattes);
        tile = tile.mascara(&src, mt.mode);
    }
    tile.escala(opacity as f32);
    Ok(tile)
}
