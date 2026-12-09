//! Nodo `image` de `scene_ir` 1.2 (docs/formato/scene-ir.md §3.3): mapa de bits RGB opaco con filtrado por promedio de area exacto.
//!
//! Reglas BMP01 y BMP02 del contrato: la imagen es una funcion constante por texel (`rgb`, sin alfa) sobre el rectangulo local
//! `[0, width] x [0, height]`; el pixel de salida es el promedio de area (filtro de caja exacto) de esa funcion bajo la transformacion
//! acumulada del nodo: ni vecino mas cercano, ni bilineal. Para una matriz sin giro ni sesgo el area de cruce es el producto de dos
//! solapes de intervalos; para una matriz general es el area del texel (un paralelogramo) recortado contra el cuadrado del pixel.

use std::path::{Component, Path};
use std::sync::Arc;

/// Lado maximo de una imagen y numero maximo de texeles.
pub const MAX_LADO_IMAGEN: u32 = 16384;
pub const MAX_TEXELES: u64 = 1 << 26;

/// Imagen decodificada: RGB de 8 bits, filas de arriba hacia abajo (origen arriba a la izquierda). `alpha` (aditivo, TX02): el alfa **recto** de cada
/// texel, o `None` si la imagen es opaca (las fuentes `rgb` y `path`).
#[derive(Debug)]
pub struct Pixels {
    pub w: u32,
    pub h: u32,
    pub rgb: Vec<u8>,
    pub alpha: Option<Vec<u8>>,
}

fn lado_valido(w: u32, h: u32) -> Result<(), String> {
    if w == 0 || h == 0 || w > MAX_LADO_IMAGEN || h > MAX_LADO_IMAGEN || (w as u64) * (h as u64) > MAX_TEXELES {
        return Err(format!("imagen de {w}x{h} fuera de rango (1..={MAX_LADO_IMAGEN} por lado, <= {MAX_TEXELES} texeles)"));
    }
    Ok(())
}

impl Pixels {
    pub fn nueva(w: u32, h: u32, rgb: Vec<u8>) -> Result<Arc<Pixels>, String> {
        lado_valido(w, h)?;
        if rgb.len() != (w as usize) * (h as usize) * 3 {
            return Err(format!("imagen de {w}x{h}: se esperaban {} bytes RGB y hay {}", (w as usize) * (h as usize) * 3, rgb.len()));
        }
        Ok(Arc::new(Pixels { w, h, rgb, alpha: None }))
    }

    /// Imagen RGBA de 8 bits con alfa recto (sin premultiplicar), filas de arriba hacia abajo.
    pub fn nueva_rgba(w: u32, h: u32, rgba: &[u8]) -> Result<Arc<Pixels>, String> {
        lado_valido(w, h)?;
        let n = (w as usize) * (h as usize);
        if rgba.len() != n * 4 {
            return Err(format!("imagen de {w}x{h}: se esperaban {} bytes RGBA y hay {}", n * 4, rgba.len()));
        }
        let (mut rgb, mut alpha) = (Vec::with_capacity(n * 3), Vec::with_capacity(n));
        for p in rgba.chunks_exact(4) {
            rgb.extend_from_slice(&p[..3]);
            alpha.push(p[3]);
        }
        Ok(Arc::new(Pixels { w, h, rgb, alpha: Some(alpha) }))
    }

    /// Color premultiplicado y alfa del texel `(i, j)` (ya dentro de la imagen), en `0..=1`.
    #[inline]
    fn texel(&self, i: usize, j: usize) -> [f32; 4] {
        let k = j * self.w as usize + i;
        let a = self.alpha.as_ref().map_or(1.0, |al| al[k] as f32 / 255.0);
        let o = k * 3;
        [self.rgb[o] as f32 / 255.0 * a, self.rgb[o + 1] as f32 / 255.0 * a, self.rgb[o + 2] as f32 / 255.0 * a, a]
    }
}

// ---------------------------------------------------------------------------------------------------- base64
fn val_b64(c: u8) -> Option<u32> {
    match c {
        b'A'..=b'Z' => Some((c - b'A') as u32),
        b'a'..=b'z' => Some((c - b'a') as u32 + 26),
        b'0'..=b'9' => Some((c - b'0') as u32 + 52),
        b'+' => Some(62),
        b'/' => Some(63),
        _ => None,
    }
}

/// Longitud en bytes de lo que decodifica una cadena base64 estandar con relleno `=` (sin decodificar).
pub fn base64_longitud(s: &str) -> Result<usize, String> {
    let n = s.len();
    if n == 0 || n % 4 != 0 {
        return Err("base64: la longitud debe ser un multiplo de 4 y no vacia".into());
    }
    let b = s.as_bytes();
    let pad = b.iter().rev().take_while(|&&c| c == b'=').count();
    if pad > 2 {
        return Err("base64: demasiado relleno".into());
    }
    Ok(n / 4 * 3 - pad)
}

/// Decodifica base64 estandar (alfabeto `A-Za-z0-9+/`, relleno `=` obligatorio, sin espacios).
pub fn base64_decodifica(s: &str) -> Result<Vec<u8>, String> {
    let total = base64_longitud(s)?;
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(total + 3);
    for (k, trozo) in b.chunks(4).enumerate() {
        let ultimo = (k + 1) * 4 == b.len();
        let mut v = [0u32; 4];
        let mut pad = 0;
        for (i, &c) in trozo.iter().enumerate() {
            if c == b'=' {
                if !ultimo || i < 2 {
                    return Err("base64: relleno fuera de lugar".into());
                }
                pad += 1;
            } else if pad > 0 {
                return Err("base64: caracter despues del relleno".into());
            } else {
                v[i] = val_b64(c).ok_or_else(|| format!("base64: caracter invalido {:?}", c as char))?;
            }
        }
        let n = (v[0] << 18) | (v[1] << 12) | (v[2] << 6) | v[3];
        out.push((n >> 16) as u8);
        if pad < 2 {
            out.push((n >> 8) as u8);
        }
        if pad < 1 {
            out.push(n as u8);
        }
    }
    debug_assert_eq!(out.len(), total);
    Ok(out)
}

// ---------------------------------------------------------------------------------------------------- fuentes
/// `source.path` debe ser relativa, sin `..` ni letra de unidad ni raiz: una escena no puede leer fuera de su carpeta.
pub fn ruta_relativa_valida(p: &str) -> Result<(), String> {
    if p.is_empty() {
        return Err("path vacio".into());
    }
    if p.contains('\\') || p.contains(':') {
        return Err(format!("path {p:?}: use '/' como separador y una ruta relativa (sin ':' ni '\\')"));
    }
    for c in Path::new(p).components() {
        match c {
            Component::Normal(_) | Component::CurDir => {}
            _ => return Err(format!("path {p:?}: debe ser relativa y no salir de la carpeta del documento")),
        }
    }
    Ok(())
}

/// Los bytes del PNG de `rel` dentro de `base` (ruta ya comprobada).
pub(crate) fn lee_png(base: &Path, rel: &str) -> Result<Vec<u8>, String> {
    ruta_relativa_valida(rel)?;
    std::fs::read(base.join(rel)).map_err(|e| format!("no se pudo leer {rel}: {e}"))
}

/// Un PNG como RGB opaco: el alfa del archivo no se lee (se descarta el canal; el color de un pixel transparente se conserva). `rel` solo se usa en los errores.
pub(crate) fn decodifica_png(bytes: Vec<u8>, rel: &str) -> Result<Arc<Pixels>, String> {
    let mut dec = png::Decoder::new(std::io::Cursor::new(bytes));
    dec.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut lector = dec.read_info().map_err(|e| format!("png {rel}: {e}"))?;
    let (w, h) = (lector.info().width, lector.info().height);
    if w == 0 || h == 0 || w > MAX_LADO_IMAGEN || h > MAX_LADO_IMAGEN || (w as u64) * (h as u64) > MAX_TEXELES {
        return Err(format!("png {rel}: {w}x{h} fuera de rango"));
    }
    let mut buf = vec![0u8; lector.output_buffer_size().ok_or_else(|| format!("png {rel}: tamano de salida desbordado"))?];
    let info = lector.next_frame(&mut buf).map_err(|e| format!("png {rel}: {e}"))?;
    let datos = &buf[..info.buffer_size()];
    let n = (w as usize) * (h as usize);
    let rgb: Vec<u8> = match info.color_type {
        png::ColorType::Rgb => datos.to_vec(),
        png::ColorType::Rgba => datos.chunks_exact(4).flat_map(|p| [p[0], p[1], p[2]]).collect(),
        png::ColorType::Grayscale => datos.iter().flat_map(|&g| [g, g, g]).collect(),
        png::ColorType::GrayscaleAlpha => datos.chunks_exact(2).flat_map(|p| [p[0], p[0], p[0]]).collect(),
        png::ColorType::Indexed => return Err(format!("png {rel}: paleta sin expandir")),
    };
    debug_assert_eq!(rgb.len(), n * 3);
    Pixels::nueva(w, h, rgb).map_err(|e| format!("png {rel}: {e}"))
}

// ---------------------------------------------------------------------------------------------------- rasterizado
/// Caja entera `[x0, x1) x [y0, y1)` en pixeles absolutos del lienzo.
pub type Caja = (i32, i32, i32, i32);

/// Resultado: la caja donde hay algo y la capa RGBA **premultiplicada** (f32, filas de arriba hacia abajo) de esa caja.
pub struct Raster {
    pub caja: Caja,
    pub d: Vec<f32>,
}

fn a_i32(v: f64) -> i32 {
    v.clamp(-1.0e9, 1.0e9) as i32
}

/// Caja entera (conservadora) de la imagen de `dw x dh` colocada con `m = [a, b, c, d, e, f]` (`x' = a x + c y + e`, `y' = b x + d y + f`).
pub fn caja_de(dw: f64, dh: f64, m: &[f64; 6]) -> Option<Caja> {
    let pts = [(0.0, 0.0), (dw, 0.0), (0.0, dh), (dw, dh)];
    let (mut x0, mut y0, mut x1, mut y1) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
    for (x, y) in pts {
        let (px, py) = (m[0] * x + m[2] * y + m[4], m[1] * x + m[3] * y + m[5]);
        if !(px.is_finite() && py.is_finite()) {
            return None;
        }
        x0 = x0.min(px);
        y0 = y0.min(py);
        x1 = x1.max(px);
        y1 = y1.max(py);
    }
    Some((a_i32(x0.floor()), a_i32(y0.floor()), a_i32(x1.ceil()), a_i32(y1.ceil())))
}

fn inter(a: Caja, b: Caja) -> Option<Caja> {
    let r = (a.0.max(b.0), a.1.max(b.1), a.2.min(b.2), a.3.min(b.3));
    if r.2 <= r.0 || r.3 <= r.1 {
        None
    } else {
        Some(r)
    }
}

/// Recorta el poligono `p` contra el semiplano `n . q >= k` (Sutherland-Hodgman).
fn recorta(p: &[(f64, f64)], nx: f64, ny: f64, k: f64, out: &mut Vec<(f64, f64)>) {
    out.clear();
    let n = p.len();
    for i in 0..n {
        let (a, b) = (p[i], p[(i + 1) % n]);
        let (da, db) = (nx * a.0 + ny * a.1 - k, nx * b.0 + ny * b.1 - k);
        if da >= 0.0 {
            out.push(a);
        }
        if (da >= 0.0) != (db >= 0.0) {
            let t = da / (da - db);
            out.push((a.0 + t * (b.0 - a.0), a.1 + t * (b.1 - a.1)));
        }
    }
}

/// Area de la interseccion del cuadrado `[px, px+1] x [py, py+1]` con el cuadrilatero convexo `quad`.
fn area_cruce(quad: &[(f64, f64); 4], px: f64, py: f64, a: &mut Vec<(f64, f64)>, b: &mut Vec<(f64, f64)>) -> f64 {
    a.clear();
    a.extend_from_slice(quad);
    recorta(a, 1.0, 0.0, px, b);
    if b.len() < 3 {
        return 0.0;
    }
    recorta(b, -1.0, 0.0, -(px + 1.0), a);
    if a.len() < 3 {
        return 0.0;
    }
    recorta(a, 0.0, 1.0, py, b);
    if b.len() < 3 {
        return 0.0;
    }
    recorta(b, 0.0, -1.0, -(py + 1.0), a);
    if a.len() < 3 {
        return 0.0;
    }
    let mut s = 0.0;
    for i in 0..a.len() {
        let (p, q) = (a[i], a[(i + 1) % a.len()]);
        s += p.0 * q.1 - q.0 * p.1;
    }
    s.abs() * 0.5
}

/// Rasteriza la imagen dentro de la ventana `vent` (pixeles absolutos del lienzo). `None` si no cae nada en ella o la matriz es singular.
/// `forzar_general` obliga a usar el recorte poligonal aunque la matriz no gire (para compararlo con la ruta de intervalos en las pruebas).
///
/// El valor de un pixel solo depende de los texeles que lo tocan, sumados siempre en el mismo orden (fila de texeles, luego columna):
/// por eso el resultado no depende de la ventana pedida (la ruta lenta y la rapida dan el mismo byte).
pub fn rasteriza(p: &Pixels, dw: f64, dh: f64, m: &[f64; 6], vent: Caja, forzar_general: bool) -> Option<Raster> {
    let det = m[0] * m[3] - m[1] * m[2];
    if !det.is_finite() || det.abs() < 1e-12 || !(dw > 0.0 && dh > 0.0) {
        return None;
    }
    let caja = inter(caja_de(dw, dh, m)?, vent)?;
    let (cw, ch) = ((caja.2 - caja.0) as usize, (caja.3 - caja.1) as usize);
    let mut d = vec![0f32; cw * ch * 4];
    let (sx, sy) = (dw / p.w as f64, dh / p.h as f64);
    // rango de texeles que pueden tocar la caja: la caja pasada al espacio local con la inversa
    let inv = [m[3] / det, -m[1] / det, -m[2] / det, m[0] / det];
    let (cx0, cy0, cx1, cy1) = (caja.0 as f64, caja.1 as f64, caja.2 as f64, caja.3 as f64);
    let (mut lx0, mut ly0, mut lx1, mut ly1) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
    for (x, y) in [(cx0, cy0), (cx1, cy0), (cx0, cy1), (cx1, cy1)] {
        let (u, v) = (x - m[4], y - m[5]);
        let (lx, ly) = (inv[0] * u + inv[2] * v, inv[1] * u + inv[3] * v);
        lx0 = lx0.min(lx);
        ly0 = ly0.min(ly);
        lx1 = lx1.max(lx);
        ly1 = ly1.max(ly);
    }
    let i0 = ((lx0 / sx).floor() as i64 - 1).clamp(0, p.w as i64) as usize;
    let i1 = ((lx1 / sx).ceil() as i64 + 1).clamp(0, p.w as i64) as usize;
    let j0 = ((ly0 / sy).floor() as i64 - 1).clamp(0, p.h as i64) as usize;
    let j1 = ((ly1 / sy).ceil() as i64 + 1).clamp(0, p.h as i64) as usize;
    let alineada = m[1] == 0.0 && m[2] == 0.0 && !forzar_general;
    let (mut ba, mut bb) = (Vec::with_capacity(8), Vec::with_capacity(8));
    for j in j0..j1 {
        for i in i0..i1 {
            let t = p.texel(i, j);
            let (col, alfa) = ([t[0], t[1], t[2]], t[3]);
            if alfa <= 0.0 {
                continue;
            }
            let (lx0, lx1) = (i as f64 * sx, (i + 1) as f64 * sx);
            let (ly0, ly1) = (j as f64 * sy, (j + 1) as f64 * sy);
            if alineada {
                let (xa, xb) = (m[0] * lx0 + m[4], m[0] * lx1 + m[4]);
                let (ya, yb) = (m[3] * ly0 + m[5], m[3] * ly1 + m[5]);
                let (xmin, xmax, ymin, ymax) = (xa.min(xb), xa.max(xb), ya.min(yb), ya.max(yb));
                let Some(r) = inter((a_i32(xmin.floor()), a_i32(ymin.floor()), a_i32(xmax.ceil()), a_i32(ymax.ceil())), caja) else { continue };
                for py in r.1..r.3 {
                    let oy = (ymax.min(py as f64 + 1.0) - ymin.max(py as f64)).max(0.0);
                    if oy <= 1e-12 {
                        continue;
                    }
                    for px in r.0..r.2 {
                        let ox = (xmax.min(px as f64 + 1.0) - xmin.max(px as f64)).max(0.0);
                        let area = ox * oy;
                        if area <= 1e-12 {
                            continue;
                        }
                        acumula(&mut d, ((py - caja.1) as usize * cw + (px - caja.0) as usize) * 4, area as f32, &col, alfa);
                    }
                }
            } else {
                let q = [(lx0, ly0), (lx1, ly0), (lx1, ly1), (lx0, ly1)].map(|(x, y)| (m[0] * x + m[2] * y + m[4], m[1] * x + m[3] * y + m[5]));
                let (mut xmin, mut ymin, mut xmax, mut ymax) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
                for (x, y) in q {
                    xmin = xmin.min(x);
                    xmax = xmax.max(x);
                    ymin = ymin.min(y);
                    ymax = ymax.max(y);
                }
                let Some(r) = inter((a_i32(xmin.floor()), a_i32(ymin.floor()), a_i32(xmax.ceil()), a_i32(ymax.ceil())), caja) else { continue };
                for py in r.1..r.3 {
                    for px in r.0..r.2 {
                        let area = area_cruce(&q, px as f64, py as f64, &mut ba, &mut bb);
                        if area <= 1e-12 {
                            continue;
                        }
                        acumula(&mut d, ((py - caja.1) as usize * cw + (px - caja.0) as usize) * 4, area as f32, &col, alfa);
                    }
                }
            }
        }
    }
    // la suma de areas puede pasar de 1 por redondeo (juntas de texeles): se acota y el color nunca supera al alfa
    for px in d.chunks_exact_mut(4) {
        let a = px[3].min(1.0);
        px[3] = a;
        for c in 0..3 {
            px[c] = px[c].min(a);
        }
    }
    Some(Raster { caja, d })
}

#[inline]
fn acumula(d: &mut [f32], o: usize, area: f32, col: &[f32; 3], alfa: f32) {
    d[o] += area * col[0];
    d[o + 1] += area * col[1];
    d[o + 2] += area * col[2];
    d[o + 3] += area * alfa;
}

// ---------------------------------------------------------------------------------------------------- bilineal afilado (TX02)
/// `t' = clamp((t - 0,5) * s + 0,5, 0, 1)`: el peso fraccional de un eje con `s` pixeles de lienzo por texel (la transicion entre dos texeles dura
/// exactamente un pixel de pantalla; con `s = 1` es el bilineal normal, con `s` grande se acerca al vecino mas cercano).
#[inline]
fn peso_afilado(t: f64, s: f64) -> f32 {
    ((t - 0.5) * s + 0.5).clamp(0.0, 1.0) as f32
}

/// Peso del filtro por eje de TX04: afilado si el eje mide mas de 1 px por texel, bilineal normal si no (con `s = 1` los dos son iguales).
#[inline]
fn peso_eje(t: f64, s: f64) -> f32 {
    if s > 1.0 {
        peso_afilado(t, s)
    } else {
        t as f32
    }
}

/// Rasteriza la imagen con el filtro bilineal afilado de TX02 dentro de la ventana `vent`: cada pixel del lienzo muestrea la imagen en su centro
/// (`+0,5`; los centros de texel estan en `i + 0,5`), mezcla los cuatro texeles vecinos **premultiplicados** con los pesos de `peso_afilado` (uno por
/// eje, con `s` = largo en pixeles de lo que mide un texel en ese eje: `|M (sx, 0)|` y `|M (0, sy)|`) y repite el borde (los vecinos de un texel de
/// borde son el propio texel). Un pixel cuyo centro cae fuera del rectangulo `[0, dw] x [0, dh]` queda transparente (el borde es duro).
/// El resultado de un pixel no depende de la ventana ni de la ruta: no hay acumulacion entre pixeles.
pub fn rasteriza_afilado(p: &Pixels, dw: f64, dh: f64, m: &[f64; 6], vent: Caja) -> Option<Raster> {
    let det = m[0] * m[3] - m[1] * m[2];
    if !det.is_finite() || det.abs() < 1e-12 || !(dw > 0.0 && dh > 0.0) {
        return None;
    }
    let caja = inter(caja_de(dw, dh, m)?, vent)?;
    let (cw, ch) = ((caja.2 - caja.0) as usize, (caja.3 - caja.1) as usize);
    let mut d = vec![0f32; cw * ch * 4];
    let (sx, sy) = (dw / p.w as f64, dh / p.h as f64);
    let (esx, esy) = (m[0].hypot(m[1]) * sx, m[2].hypot(m[3]) * sy);
    let inv = [m[3] / det, -m[1] / det, -m[2] / det, m[0] / det];
    let (wmax, hmax) = (p.w as i64 - 1, p.h as i64 - 1);
    for py in caja.1..caja.3 {
        for px in caja.0..caja.2 {
            let (u, v) = (px as f64 + 0.5 - m[4], py as f64 + 0.5 - m[5]);
            let (lx, ly) = (inv[0] * u + inv[2] * v, inv[1] * u + inv[3] * v);
            if !(lx >= 0.0 && lx < dw && ly >= 0.0 && ly < dh) {
                continue;
            }
            let (tx, ty) = (lx / sx - 0.5, ly / sy - 0.5);
            let (fx, fy) = (tx.floor(), ty.floor());
            let (wx, wy) = (peso_afilado(tx - fx, esx), peso_afilado(ty - fy, esy));
            let (i0, j0) = (fx as i64, fy as i64);
            let (ia, ib) = (i0.clamp(0, wmax) as usize, (i0 + 1).clamp(0, wmax) as usize);
            let (ja, jb) = (j0.clamp(0, hmax) as usize, (j0 + 1).clamp(0, hmax) as usize);
            let (t00, t10, t01, t11) = (p.texel(ia, ja), p.texel(ib, ja), p.texel(ia, jb), p.texel(ib, jb));
            let o = ((py - caja.1) as usize * cw + (px - caja.0) as usize) * 4;
            for c in 0..4 {
                let arriba = t00[c] * (1.0 - wx) + t10[c] * wx;
                let abajo = t01[c] * (1.0 - wx) + t11[c] * wx;
                d[o + c] = arriba * (1.0 - wy) + abajo * wy;
            }
        }
    }
    Some(Raster { caja, d })
}

// ---------------------------------------------------------------------------------------------------- filtro por eje y mosaico (TX04)
/// Muestras por eje del promedio de caja de la reduccion (`NCAJA x NCAJA` por pixel).
pub const NCAJA: usize = 8;

/// Una muestra bilineal de la imagen en el punto local `(lx, ly)` (unidades locales; texel `(i, j)` ocupa `[i sx, (i+1) sx] x [j sy, (j+1) sy]`) con
/// el peso por eje `peso_eje` de `(esx, esy)`. Con `repetir` los indices dan la vuelta (mosaico: el vecino de la ultima columna es la primera); sin el
/// se repite el borde. Premultiplicado.
#[inline]
fn muestra_eje(p: &Pixels, lx: f64, ly: f64, sx: f64, sy: f64, esx: f64, esy: f64, repetir: bool) -> [f32; 4] {
    let (tx, ty) = (lx / sx - 0.5, ly / sy - 0.5);
    let (fx, fy) = (tx.floor(), ty.floor());
    let (wx, wy) = (peso_eje(tx - fx, esx), peso_eje(ty - fy, esy));
    let (i0, j0) = (fx as i64, fy as i64);
    let (w, h) = (p.w as i64, p.h as i64);
    let idx = |i: i64, n: i64| -> usize {
        if repetir {
            i.rem_euclid(n) as usize
        } else {
            i.clamp(0, n - 1) as usize
        }
    };
    let (ia, ib, ja, jb) = (idx(i0, w), idx(i0 + 1, w), idx(j0, h), idx(j0 + 1, h));
    let (t00, t10, t01, t11) = (p.texel(ia, ja), p.texel(ib, ja), p.texel(ia, jb), p.texel(ib, jb));
    let mut o = [0f32; 4];
    for c in 0..4 {
        let arriba = t00[c] * (1.0 - wx) + t10[c] * wx;
        let abajo = t01[c] * (1.0 - wx) + t11[c] * wx;
        o[c] = arriba * (1.0 - wy) + abajo * wy;
    }
    o
}

/// Rasteriza la imagen con el filtro de TX04 (`sharp_box`) y, si `repetir`, en mosaico: la imagen se repite con la misma matriz fuera de su rectangulo
/// (sin espejo alterno ni estirado) y no hay borde. Por eje de la imagen, con `s` px de lienzo por texel (`|M (sx, 0)|` y `|M (0, sy)|`): `s > 1` es el
/// bilineal afilado de TX02 y `s <= 1` el bilineal normal. Si algun eje mide menos de 1 px por texel, el pixel es el **promedio de caja** de
/// `NCAJA x NCAJA` muestras repartidas en su cuadrado (cada una con el filtro por eje); si no, una sola muestra en el centro. Sin `repetir`, una muestra
/// fuera de `[0, dw] x [0, dh]` es transparente (una sola muestra: borde duro; varias: cobertura parcial).
/// Con `repetir` el resultado cubre toda la ventana; sin el, la caja de la imagen. No hay acumulacion entre pixeles.
pub fn rasteriza_muestreo(p: &Pixels, dw: f64, dh: f64, m: &[f64; 6], vent: Caja, repetir: bool) -> Option<Raster> {
    let det = m[0] * m[3] - m[1] * m[2];
    if !det.is_finite() || det.abs() < 1e-12 || !(dw > 0.0 && dh > 0.0) {
        return None;
    }
    let caja = if repetir { inter(vent, vent)? } else { inter(caja_de(dw, dh, m)?, vent)? };
    let (cw, ch) = ((caja.2 - caja.0) as usize, (caja.3 - caja.1) as usize);
    let mut d = vec![0f32; cw * ch * 4];
    let (sx, sy) = (dw / p.w as f64, dh / p.h as f64);
    let (esx, esy) = (m[0].hypot(m[1]) * sx, m[2].hypot(m[3]) * sy);
    let caja_px = esx < 1.0 || esy < 1.0;
    let inv = [m[3] / det, -m[1] / det, -m[2] / det, m[0] / det];
    let n = if caja_px { NCAJA } else { 1 };
    let peso = 1.0 / (n * n) as f32;
    for py in caja.1..caja.3 {
        for px in caja.0..caja.2 {
            let o = ((py - caja.1) as usize * cw + (px - caja.0) as usize) * 4;
            for j in 0..n {
                for i in 0..n {
                    let (ox, oy) = if n == 1 { (0.5, 0.5) } else { ((i as f64 + 0.5) / n as f64, (j as f64 + 0.5) / n as f64) };
                    let (u, v) = (px as f64 + ox - m[4], py as f64 + oy - m[5]);
                    let (lx, ly) = (inv[0] * u + inv[2] * v, inv[1] * u + inv[3] * v);
                    if !repetir && !(lx >= 0.0 && lx < dw && ly >= 0.0 && ly < dh) {
                        continue;
                    }
                    let s = muestra_eje(p, lx, ly, sx, sy, esx, esy, repetir);
                    for c in 0..4 {
                        d[o + c] += s[c] * peso;
                    }
                }
            }
        }
    }
    Some(Raster { caja, d })
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn tablero() -> Pixels {
        // 3x2: blanco/rojo/azul arriba, verde/negro/gris abajo
        let c = [[255, 255, 255], [255, 0, 0], [0, 0, 255], [0, 255, 0], [0, 0, 0], [128, 128, 128]];
        Pixels { w: 3, h: 2, rgb: c.iter().flatten().copied().collect(), alpha: None }
    }

    #[test]
    fn base64_ida_y_vuelta() {
        assert_eq!(base64_decodifica("TWFu").unwrap(), b"Man");
        assert_eq!(base64_decodifica("TWE=").unwrap(), b"Ma");
        assert_eq!(base64_decodifica("TQ==").unwrap(), b"M");
        assert!(base64_decodifica("TQ=").is_err());
        assert!(base64_decodifica("T=Q=").is_err());
        assert!(base64_decodifica("TQ==TQ==").is_err());
        assert!(base64_decodifica("TW Fu").is_err());
        assert_eq!(base64_longitud("TWFuTQ==").unwrap(), 4);
    }

    #[test]
    fn rutas_relativas() {
        assert!(ruta_relativa_valida("a/b.png").is_ok());
        let con_unidad = format!("{}:/a.png", 'Z'); // una letra de unidad con ':' no es relativa (armada aqui: sin ruta de disco literal)
        for mala in ["", "/a.png", "../a.png", "a/../../b.png", con_unidad.as_str(), "a\\b.png"] {
            assert!(ruta_relativa_valida(mala).is_err(), "{mala}");
        }
    }

    #[test]
    fn la_ruta_poligonal_da_lo_mismo_que_la_de_intervalos_sin_giro() {
        let p = tablero();
        for m in [[10.0f64, 0.0, 0.0, 10.0, 3.0, 4.0], [10.37, 0.0, 0.0, 9.51, 3.3, 4.7], [-7.3, 0.0, 0.0, 6.1, 40.2, 2.9], [0.4, 0.0, 0.0, 0.6, 1.1, 1.3]] {
            let a = rasteriza(&p, 3.0, 2.0, &m, (-100, -100, 200, 200), false).unwrap();
            let b = rasteriza(&p, 3.0, 2.0, &m, (-100, -100, 200, 200), true).unwrap();
            assert_eq!(a.caja, b.caja);
            let peor = a.d.iter().zip(&b.d).map(|(x, y)| (x - y).abs()).fold(0.0f32, f32::max);
            assert!(peor < 1e-4, "{m:?}: diferencia maxima {peor}");
        }
    }

    #[test]
    fn el_resultado_no_depende_de_la_ventana() {
        let p = tablero();
        let m = [9.3, 2.1, -1.7, 8.9, 5.5, 3.25];
        let todo = rasteriza(&p, 3.0, 2.0, &m, (-50, -50, 200, 200), false).unwrap();
        let mitad = rasteriza(&p, 3.0, 2.0, &m, (10, 8, 22, 19), false).unwrap();
        let cw = (todo.caja.2 - todo.caja.0) as usize;
        let mw = (mitad.caja.2 - mitad.caja.0) as usize;
        for y in mitad.caja.1..mitad.caja.3 {
            for x in mitad.caja.0..mitad.caja.2 {
                let a = (((y - todo.caja.1) as usize) * cw + (x - todo.caja.0) as usize) * 4;
                let b = (((y - mitad.caja.1) as usize) * mw + (x - mitad.caja.0) as usize) * 4;
                assert_eq!(todo.d[a..a + 4], mitad.d[b..b + 4], "pixel {x},{y}");
            }
        }
    }
}
