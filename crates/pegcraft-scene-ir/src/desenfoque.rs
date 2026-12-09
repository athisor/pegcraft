//! Las dos pasadas del desenfoque gaussiano separable del rasterizador rapido.
//!
//! Cada valor de salida es `suma k[j] * fuente[j]` con `j` ascendente desde cero: la misma suma, en el mismo orden, que la ruta lenta (`Layer::blur`).
//! Para ir rapido sin cambiar un bit: (1) solo se calcula la ventana de salida; (2) en la fuente de un matte, solo el canal alfa (es el unico que se lee);
//! (3) los sumandos fuera del contenido se suman como `k * 0` (no cambian nada) para que todos los pixeles tengan el mismo bucle; (4) los acumuladores van
//! por bloques que caben en registros; (5) la pasada vertical recorre columnas de bloques (cabe en cache); (6) con AVX2 el mismo codigo se compila con
//! vectores de 8, **sin FMA** (producto y suma redondean por separado, igual que sin AVX2).

use crate::fast::par_trozos;

/// Valores por bloque.
const B: usize = 32;

/// `[x0, x1) x [y0, y1)` en pixeles.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Caja {
    pub x0: i32,
    pub y0: i32,
    pub x1: i32,
    pub y1: i32,
}

impl Caja {
    fn w(&self) -> usize {
        (self.x1 - self.x0).max(0) as usize
    }
    fn h(&self) -> usize {
        (self.y1 - self.y0).max(0) as usize
    }
}

/// `B` salidas contiguas: `acc[i] = suma_j k[j] * src[desde + j * paso + i]`.
#[inline(always)]
fn suma_bloque(src: &[f32], desde: usize, paso: usize, k: &[f32]) -> [f32; B] {
    let mut acc = [0.0f32; B];
    for (j, &kv) in k.iter().enumerate() {
        let o = desde + j * paso;
        let s: &[f32; B] = src[o..o + B].try_into().expect("bloque de B valores");
        for i in 0..B {
            acc[i] += kv * s[i];
        }
    }
    acc
}

#[inline(always)]
fn suma_uno(src: &[f32], desde: usize, paso: usize, k: &[f32]) -> f32 {
    let mut acc = 0.0f32;
    for (j, &kv) in k.iter().enumerate() {
        acc += kv * src[desde + j * paso];
    }
    acc
}

/// Pasada horizontal de una fila: `fila[e] = suma_j k[j] * relleno[e + j * c]` (`c` = canales intercalados).
#[inline(always)]
fn horizontal_generico(fila: &mut [f32], relleno: &[f32], c: usize, k: &[f32]) {
    let n = fila.len();
    let mut e = 0;
    while e + B <= n {
        fila[e..e + B].copy_from_slice(&suma_bloque(relleno, e, c, k));
        e += B;
    }
    for (e, v) in fila.iter_mut().enumerate().skip(e) {
        *v = suma_uno(relleno, e, c, k);
    }
}

/// Pasada vertical de las filas de salida contiguas `trozo` (la primera es la `primera`), por columnas de bloques.
/// La fila de salida `i` lee las filas `i + desfase + j` de `tmp` (`j` en `0..k.len()`), solo las que existen.
#[inline(always)]
fn vertical_generico(trozo: &mut [f32], primera: usize, tmp: &[f32], ancho: usize, desfase: isize, k: &[f32]) {
    let filas_tmp = (tmp.len() / ancho) as isize;
    // rango de `j` valido de la fila de salida `i`
    let rango = |i: usize| {
        let base = i as isize + desfase;
        let a = (-base).max(0);
        let b = (filas_tmp - base).min(k.len() as isize);
        (a < b).then(|| (a as usize, b as usize, (base + a) as usize))
    };
    let mut x = 0;
    while x + B <= ancho {
        for (i, fila) in trozo.chunks_exact_mut(ancho).enumerate() {
            if let Some((a, b, t)) = rango(primera + i) {
                fila[x..x + B].copy_from_slice(&suma_bloque(tmp, t * ancho + x, ancho, &k[a..b]));
            }
        }
        x += B;
    }
    for (i, fila) in trozo.chunks_exact_mut(ancho).enumerate() {
        if let Some((a, b, t)) = rango(primera + i) {
            for (x, v) in fila.iter_mut().enumerate().skip(x) {
                *v = suma_uno(tmp, t * ancho + x, ancho, &k[a..b]);
            }
        }
    }
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
unsafe fn horizontal_avx2(fila: &mut [f32], relleno: &[f32], c: usize, k: &[f32]) {
    horizontal_generico(fila, relleno, c, k)
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
unsafe fn vertical_avx2(trozo: &mut [f32], primera: usize, tmp: &[f32], ancho: usize, desfase: isize, k: &[f32]) {
    vertical_generico(trozo, primera, tmp, ancho, desfase, k)
}

fn hay_avx2() -> bool {
    #[cfg(target_arch = "x86_64")]
    {
        std::arch::is_x86_feature_detected!("avx2")
    }
    #[cfg(not(target_arch = "x86_64"))]
    {
        false
    }
}

fn horizontal(fila: &mut [f32], relleno: &[f32], c: usize, k: &[f32], avx2: bool) {
    #[cfg(target_arch = "x86_64")]
    if avx2 {
        // SAFETY: `avx2` solo es verdadero si la CPU lo tiene (`hay_avx2`).
        return unsafe { horizontal_avx2(fila, relleno, c, k) };
    }
    let _ = avx2;
    horizontal_generico(fila, relleno, c, k)
}

fn vertical(trozo: &mut [f32], primera: usize, tmp: &[f32], ancho: usize, desfase: isize, k: &[f32], avx2: bool) {
    #[cfg(target_arch = "x86_64")]
    if avx2 {
        // SAFETY: igual que en `horizontal`.
        return unsafe { vertical_avx2(trozo, primera, tmp, ancho, desfase, k) };
    }
    let _ = avx2;
    vertical_generico(trozo, primera, tmp, ancho, desfase, k)
}

/// Desenfoca el contenido `src` (RGBA f32 de la caja `de`; fuera de ella es cero) con el nucleo `k` (impar, centrado) y devuelve el RGBA de la caja `salida`.
/// Solo cuentan las filas de contenido de `[fy0, fy1)`. Con `solo_alfa` los canales de color de la salida quedan en cero y no se calculan.
pub(crate) fn separable(src: &[f32], de: Caja, salida: Caja, (fy0, fy1): (i32, i32), k: &[f32], solo_alfa: bool) -> Vec<f32> {
    separable_con(src, de, salida, (fy0, fy1), k, solo_alfa, hay_avx2())
}

fn separable_con(src: &[f32], de: Caja, salida: Caja, (fy0, fy1): (i32, i32), k: &[f32], solo_alfa: bool, avx2: bool) -> Vec<f32> {
    let r = (k.len() / 2) as i32;
    let (sw, bw, bh) = (de.w(), salida.w(), salida.h());
    let mut out = vec![0f32; bw * bh * 4];
    // filas de contenido que alcanzan a la ventana de salida
    let (a, b) = (fy0.max(de.y0).max(salida.y0 - r), fy1.min(de.y1).min(salida.y1 + r));
    if bw == 0 || bh == 0 || b <= a {
        return out;
    }
    let c = if solo_alfa { 1 } else { 4 };
    let ancho = bw * c;
    // columnas de la fuente que alcanzan a la ventana, y su lugar en la fila rellenada con ceros (columna `salida.x0 - r` en la posicion 0)
    let (xa, xb) = (de.x0.max(salida.x0 - r), de.x1.min(salida.x1 + r));
    let mut tmp = vec![0f32; ancho * (b - a) as usize];
    if xb > xa {
        par_trozos(&mut tmp, ancho, |primera, trozo| {
            let mut relleno = vec![0f32; (bw + 2 * r as usize) * c];
            let lugar = (xa - (salida.x0 - r)) as usize * c;
            let n = (xb - xa) as usize;
            for (i, fila) in trozo.chunks_exact_mut(ancho).enumerate() {
                let y = a + (primera + i) as i32;
                let o = ((y - de.y0) as usize * sw + (xa - de.x0) as usize) * 4;
                let origen = &src[o..o + n * 4];
                if solo_alfa {
                    for (d, p) in relleno[lugar..lugar + n].iter_mut().zip(origen.chunks_exact(4)) {
                        *d = p[3];
                    }
                } else {
                    relleno[lugar..lugar + n * 4].copy_from_slice(origen);
                }
                horizontal(fila, &relleno, c, k, avx2);
            }
        });
    }
    // la fila de salida `i` (y = salida.y0 + i) lee la fila de `tmp` `y + j - r - a`
    let desfase = (salida.y0 - r - a) as isize;
    if solo_alfa {
        let mut plano = vec![0f32; ancho * bh];
        par_trozos(&mut plano, ancho, |primera, trozo| vertical(trozo, primera, &tmp, ancho, desfase, k, avx2));
        for (p, v) in out.chunks_exact_mut(4).zip(&plano) {
            p[3] = *v;
        }
    } else {
        par_trozos(&mut out, ancho, |primera, trozo| vertical(trozo, primera, &tmp, ancho, desfase, k, avx2));
    }
    out
}

#[cfg(test)]
mod pruebas {
    use super::*;

    /// La definicion: suma directa, pixel a pixel y canal a canal, saltando lo que queda fuera del contenido.
    fn referencia(src: &[f32], de: Caja, salida: Caja, (fy0, fy1): (i32, i32), k: &[f32]) -> Vec<f32> {
        let r = (k.len() / 2) as i32;
        let (a, b) = (fy0.max(de.y0), fy1.min(de.y1));
        let h = |x: i32, y: i32, c: usize| {
            let mut v = 0.0f32;
            for j in 0..=2 * r {
                let xx = x + j - r;
                if xx >= de.x0 && xx < de.x1 {
                    v += k[j as usize] * src[((y - de.y0) as usize * de.w() + (xx - de.x0) as usize) * 4 + c];
                }
            }
            v
        };
        let mut out = vec![0f32; salida.w() * salida.h() * 4];
        for y in salida.y0..salida.y1 {
            for x in salida.x0..salida.x1 {
                for c in 0..4 {
                    let mut v = 0.0f32;
                    for j in 0..=2 * r {
                        let yy = y + j - r;
                        if yy >= a && yy < b {
                            v += k[j as usize] * h(x, yy, c);
                        }
                    }
                    out[((y - salida.y0) as usize * salida.w() + (x - salida.x0) as usize) * 4 + c] = v;
                }
            }
        }
        out
    }

    fn nucleo(sigma: f32) -> Vec<f32> {
        let r = (3.0 * sigma).ceil() as i32;
        let mut k: Vec<f32> = (-r..=r).map(|i| (-((i * i) as f32) / (2.0 * sigma * sigma)).exp()).collect();
        let total: f32 = k.iter().sum();
        k.iter_mut().for_each(|v| *v /= total);
        k
    }

    #[test]
    fn con_un_hilo_fijado_no_se_crean_hilos() {
        // por encima del tamano en que si se reparte
        let mut d = vec![0f32; 400_000];
        let yo = std::thread::current().id();
        let ids = std::sync::Mutex::new(Vec::new());
        crate::fija_hilos(1);
        par_trozos(&mut d, 1000, |_, _| ids.lock().unwrap().push(std::thread::current().id()));
        crate::fija_hilos(0);
        assert_eq!(*ids.lock().unwrap(), vec![yo], "un solo trozo, en el hilo que llama");
    }

    #[test]
    fn bit_a_bit_como_la_suma_directa_con_y_sin_avx2_y_solo_alfa() {
        let mut semilla = 12345u32;
        let mut azar = move || {
            semilla = semilla.wrapping_mul(1664525).wrapping_add(1013904223);
            (semilla >> 8) as f32 / (1u32 << 24) as f32
        };
        let de = Caja { x0: 7, y0: 3, x1: 7 + 53, y1: 3 + 29 };
        let src: Vec<f32> = (0..de.w() * de.h() * 4).map(|_| azar()).collect();
        // ventanas: mas chica, mas grande, desplazada, de un pixel; filas de contenido recortadas
        let salidas = [(0, 0, 90, 50), (20, 10, 41, 22), (-5, -9, 12, 8), (58, 30, 99, 61), (30, 15, 31, 16), (200, 200, 230, 210)];
        for sigma in [0.3f32, 1.0, 4.5, 21.0] {
            let k = nucleo(sigma);
            for (x0, y0, x1, y1) in salidas {
                let s = Caja { x0, y0, x1, y1 };
                for filas in [(0, 1000), (9, 20)] {
                    let bien = referencia(&src, de, s, filas, &k);
                    for avx2 in [false, hay_avx2()] {
                        for solo_alfa in [false, true] {
                            let d = separable_con(&src, de, s, filas, &k, solo_alfa, avx2);
                            assert_eq!(d.len(), bien.len());
                            for (i, (v, b)) in d.iter().zip(&bien).enumerate() {
                                let b = if solo_alfa && i % 4 != 3 { 0.0 } else { *b };
                                assert_eq!(v.to_bits(), b.to_bits(), "sigma {sigma} salida {s:?} filas {filas:?} avx2 {avx2} alfa {solo_alfa} i {i}: {v} != {b}");
                            }
                        }
                    }
                }
            }
        }
    }
}
