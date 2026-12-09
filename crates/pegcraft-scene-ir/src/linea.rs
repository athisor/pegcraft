//! Perfil de linea (regla LN01): el trazo con `profile: "line"`.
//!
//! La region del trazo (la envolvente del trazo, con sus remates y uniones) se convoluciona con un gaussiano de
//! `SIGMA` px fijos en pixeles de salida y se integra sobre cada pixel. Es un calculo directo, no un desenfoque de la
//! imagen ya rasterizada: la cobertura del trazo se evalua a `K x K` celdas por pixel (cobertura de area del rasterizador
//! de formas en cada celda) y el pixel es la suma de esas celdas ponderadas por la integral exacta, sobre cada celda,
//! del nucleo `caja de pixel (*) gaussiano` (separable). El ancho del trazo escala con la transformacion del nodo porque
//! el contorno se calcula en el espacio local y despues se transforma; solo el nucleo es fijo en pixeles.
//!
//! Lo comparten el rasterizador lento y el rapido: dan el mismo resultado byte a byte.

use crate::model::Stroke;
use crate::raster::{paint_sk, stroke_sk};
use tiny_skia as sk;

/// Desviacion del nucleo, en pixeles de salida (LN01: varianza 0,13 px^2).
pub(crate) const SIGMA: f64 = 0.36;
/// Celdas por lado y pixel con que se evalua la cobertura.
const K: usize = 16;
/// Celdas de cola a cada lado del pixel (3,5 sigma).
const M: usize = 21;
/// Filas de pixel por banda: acota la memoria de la cobertura de alta resolucion.
const BANDA: i32 = 16;
/// Margen en pixeles alrededor de la caja del trazo (mas que la cola del nucleo).
const MARGEN: i32 = 2;

fn phi(z: f64) -> f64 {
    // Abramowitz-Stegun 7.1.26 sobre erf (error absoluto < 1,5e-7)
    let x = z.abs() / std::f64::consts::SQRT_2;
    let t = 1.0 / (1.0 + 0.327_591_1 * x);
    let poli = t * (0.254_829_592 + t * (-0.284_496_736 + t * (1.421_413_741 + t * (-1.453_152_027 + t * 1.061_405_429))));
    let erf = 1.0 - poli * (-x * x).exp();
    0.5 * (1.0 + if z < 0.0 { -erf } else { erf })
}

/// Antiderivada de `phi`.
fn g(z: f64) -> f64 {
    z * phi(z) + (-z * z / 2.0).exp() / (2.0 * std::f64::consts::PI).sqrt()
}

/// Peso de cada celda (de `-M` a `K + M - 1`, relativo al borde del pixel) en el alfa del pixel: integral sobre la celda de
/// `caja[0,1] (*) gaussiano`, normalizada a suma 1 (cobertura plena = alfa 1).
pub(crate) fn pesos() -> Vec<f32> {
    let s = SIGMA;
    let k = K as f64;
    let mut w: Vec<f64> = (0..K + 2 * M)
        .map(|i| {
            let c = i as f64 - M as f64;
            let (u0, u1) = (c / k, (c + 1.0) / k);
            s * (g(u1 / s) - g(u0 / s) - g((u1 - 1.0) / s) + g((u0 - 1.0) / s))
        })
        .collect();
    let suma: f64 = w.iter().sum();
    w.iter_mut().for_each(|x| *x /= suma);
    w.into_iter().map(|x| x as f32).collect()
}

/// Alfa (0..=1) del perfil de linea para la region `region` (contorno ya en pixeles del lienzo) en la caja `[x0,x1) x [y0,y1)`.
/// Devuelve `(ancho, alfa por pixel)` fila a fila.
fn alfa_region(region: &sk::Path, x0: i32, y0: i32, x1: i32, y1: i32) -> Result<Vec<f32>, String> {
    let w = pesos();
    let ancho = (x1 - x0) as usize;
    let alto = (y1 - y0) as usize;
    let mut salida = vec![0.0f32; ancho * alto];
    let mut pintura = sk::Paint::default();
    pintura.set_color_rgba8(0, 0, 0, 255);
    pintura.anti_alias = true;
    let hw = ancho + 2 * MARGEN as usize;
    let mut ya = y0;
    while ya < y1 {
        let yb = (ya + BANDA).min(y1);
        let filas = (yb - ya) as usize;
        let hh = filas + 2 * MARGEN as usize;
        let mut hr = sk::Pixmap::new((hw * K) as u32, (hh * K) as u32).ok_or("perfil de linea: lienzo de alta resolucion invalido")?;
        let kf = K as f32;
        let ts = sk::Transform::from_row(kf, 0.0, 0.0, kf, -((x0 - MARGEN) as f32) * kf, -((ya - MARGEN) as f32) * kf);
        hr.fill_path(region, &pintura, sk::FillRule::Winding, ts, None);
        let datos = hr.data();
        let hrw = hw * K;
        // pasada horizontal: por cada fila de alta resolucion, una columna de salida
        let mut medio = vec![0.0f32; hh * K * ancho];
        let mut fila = vec![0u8; hrw];
        for r in 0..hh * K {
            let mut hay = false;
            for (x, f) in fila.iter_mut().enumerate() {
                *f = datos[(r * hrw + x) * 4 + 3];
                hay |= *f != 0;
            }
            if !hay {
                continue;
            }
            let dst = &mut medio[r * ancho..(r + 1) * ancho];
            for (ci, d) in dst.iter_mut().enumerate() {
                let o = (ci + MARGEN as usize) * K - M;
                let mut s = 0.0f32;
                for (k, wk) in w.iter().enumerate() {
                    s += wk * fila[o + k] as f32;
                }
                *d = s / 255.0;
            }
        }
        // pasada vertical
        for yi in 0..filas {
            let o = (yi + MARGEN as usize) * K - M;
            let dst = &mut salida[(ya - y0) as usize * ancho + yi * ancho..][..ancho];
            for (k, wk) in w.iter().enumerate() {
                let src = &medio[(o + k) * ancho..(o + k + 1) * ancho];
                for (d, v) in dst.iter_mut().zip(src) {
                    *d += wk * v;
                }
            }
        }
        ya = yb;
    }
    Ok(salida)
}

/// Pinta el trazo de `path` (geometria local) con perfil de linea sobre `pm`, con la transformacion `world` del nodo.
pub(crate) fn traza_linea(pm: &mut sk::Pixmap, path: &sk::Path, st: &Stroke, world: sk::Transform) -> Result<(), String> {
    let res = sk::PathStroker::compute_resolution_scale(&world);
    let Some(contorno) = path.stroke(&stroke_sk(st), res) else { return Ok(()) };
    let Some(region) = contorno.transform(world) else { return Ok(()) };
    let b = region.bounds();
    let (pw, ph) = (pm.width() as i32, pm.height() as i32);
    let x0 = ((b.left() - MARGEN as f32).floor() as i32).max(0);
    let y0 = ((b.top() - MARGEN as f32).floor() as i32).max(0);
    let x1 = ((b.right() + MARGEN as f32).ceil() as i32).min(pw);
    let y1 = ((b.bottom() + MARGEN as f32).ceil() as i32).min(ph);
    if x1 <= x0 || y1 <= y0 {
        return Ok(());
    }
    let alfa = alfa_region(&region, x0, y0, x1, y1)?;
    let (bw, bh) = ((x1 - x0) as u32, (y1 - y0) as u32);
    // la pintura (color o degradado) en una caja propia, con el degradado en el espacio local del nodo
    let mut color = sk::Pixmap::new(bw, bh).ok_or("perfil de linea: caja invalida")?;
    let mut paint = paint_sk(&st.paint)?;
    paint.shader.transform(world.post_translate(-(x0 as f32), -(y0 as f32)));
    let r = sk::Rect::from_xywh(0.0, 0.0, bw as f32, bh as f32).ok_or("perfil de linea: caja degenerada")?;
    color.fill_rect(r, &paint, sk::Transform::identity(), None);
    let cd = color.data();
    let dd = pm.data_mut();
    for y in 0..bh as usize {
        for x in 0..bw as usize {
            let a = alfa[y * bw as usize + x];
            if a <= 0.0 {
                continue;
            }
            let s = (y * bw as usize + x) * 4;
            let d = (((y0 as usize + y) * pw as usize) + x0 as usize + x) * 4;
            let sa = cd[s + 3] as f32 / 255.0 * a;
            for c in 0..4 {
                let sc = cd[s + c] as f32 / 255.0 * a;
                let v = sc + dd[d + c] as f32 / 255.0 * (1.0 - sa);
                dd[d + c] = (v.clamp(0.0, 1.0) * 255.0 + 0.5).floor() as u8;
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn los_pesos_suman_uno_y_son_simetricos_respecto_del_pixel() {
        let w = pesos();
        let s: f32 = w.iter().sum();
        assert!((s - 1.0).abs() < 1e-5, "{s}");
        // el pixel [0,1] es simetrico respecto de 0,5: la celda c y la K-1-c pesan igual
        for c in 0..K {
            let (a, b) = (w[M + c], w[M + K - 1 - c]);
            assert!((a - b).abs() < 1e-6);
        }
    }
}
