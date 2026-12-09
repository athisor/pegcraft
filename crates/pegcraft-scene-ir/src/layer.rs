//! Capa RGBA premultiplicada en f32 y las operaciones de composicion del contrato.
//!
//! Todas las formulas son las de `docs/formato/scene-ir.md` (seccion «Composicion»). Los
//! canales se guardan premultiplicados por el alfa y nunca se redondean entre operaciones:
//! solo se cuantiza a 8 bits al emitir la imagen final.

use crate::model::{Blend, MatteMode};

/// Mezcla un pixel fuente `sp` sobre el destino `dp` (ambos RGBA premultiplicado f32). Un fuente con alfa 0 no cambia nada.
/// Es la unica formula de composicion: la comparten la capa de lienzo completo y las capas acotadas del rasterizador rapido.
#[inline]
pub(crate) fn blend_px(dp: &mut [f32], sp: &[f32], blend: Blend) {
    let sa = sp[3];
    if sa <= 0.0 {
        return;
    }
    let da = dp[3];
    match blend {
        Blend::Normal => {
            for c in 0..3 {
                dp[c] = sp[c] + dp[c] * (1.0 - sa);
            }
            dp[3] = sa + da * (1.0 - sa);
        }
        Blend::Multiply => {
            for c in 0..3 {
                dp[c] = sp[c] * (1.0 - da) + dp[c] * (1.0 - sa) + sp[c] * dp[c];
            }
            dp[3] = sa + da - sa * da;
        }
        Blend::Screen => {
            for c in 0..3 {
                dp[c] = sp[c] + dp[c] - sp[c] * dp[c];
            }
            dp[3] = sa + da - sa * da;
        }
        Blend::Light => {
            // luz aditiva: suma de colores premultiplicados acotada a 1; el alfa sube lo justo para que `Co <= Ao`
            let mut ao = da;
            for c in 0..3 {
                dp[c] = (sp[c] + dp[c]).min(1.0);
                ao = ao.max(dp[c]);
            }
            dp[3] = ao;
        }
        Blend::Divide => {
            // `Co = min(1, Cd * ((1 - a) + a / c))` con `a = As` y `c = Cs / As` (color recto de la fuente)
            let mut ao = da;
            for c in 0..3 {
                let col = sp[c] / sa;
                dp[c] = if dp[c] <= 0.0 {
                    0.0
                } else if col <= 0.0 {
                    1.0
                } else {
                    (dp[c] * ((1.0 - sa) + sa / col)).min(1.0)
                };
                ao = ao.max(dp[c]);
            }
            dp[3] = ao;
        }
        Blend::Add => {
            let ao = sa + da - sa * da;
            for c in 0..3 {
                dp[c] = (sp[c] + dp[c]).min(ao);
            }
            dp[3] = ao;
        }
    }
}

#[derive(Clone)]
pub struct Layer {
    pub w: usize,
    pub h: usize,
    /// RGBA premultiplicado, 4 f32 por pixel, filas de arriba hacia abajo.
    pub d: Vec<f32>,
}

/// Caja `(x0, y0, x1, y1)` (inclusiva) de los pixeles con alfa > 0 de `d`, o `None` si no hay ninguno.
fn caja_con_contenido(d: &[f32], w: usize, h: usize) -> Option<(i64, i64, i64, i64)> {
    let (mut x0, mut y0, mut x1, mut y1) = (w as i64, h as i64, -1i64, -1i64);
    for y in 0..h {
        for x in 0..w {
            if d[(y * w + x) * 4 + 3] > 0.0 {
                let (xi, yi) = (x as i64, y as i64);
                x0 = x0.min(xi);
                x1 = x1.max(xi);
                y0 = y0.min(yi);
                y1 = y1.max(yi);
            }
        }
    }
    if x1 < 0 {
        None
    } else {
        Some((x0, y0, x1, y1))
    }
}

/// Nucleo 1D `exp(-d^2 / 2 sigma^2)` para `d` en `-r..=r` (simetrico) o `0..=r` (unilateral), `r = ceil(3 sigma)`, suma 1.
/// Devuelve `(r, pesos)`; `pesos[j]` es el de `d = j - r` (simetrico) o `d = j` (unilateral).
fn nucleo_1d(sigma: f32, unilateral: bool) -> (i64, Vec<f32>) {
    let r = (3.0 * sigma).ceil() as i64;
    let rango: Vec<i64> = if unilateral { (0..=r).collect() } else { (-r..=r).collect() };
    let mut k: Vec<f32> = rango.iter().map(|&i| (-((i * i) as f32) / (2.0 * sigma * sigma)).exp()).collect();
    let total: f32 = k.iter().sum();
    k.iter_mut().for_each(|v| *v /= total);
    (r, k)
}

type Caja = (i64, i64, i64, i64);

fn amplia_caja(c: Caja, ex: i64, ey: i64, w: usize, h: usize) -> Caja {
    ((c.0 - ex).max(0), (c.1 - ey).max(0), (c.2 + ex).min(w as i64 - 1), (c.3 + ey).min(h as i64 - 1))
}

/// Un paso 1D alineado a un eje: `out(p) = sum_d k[d] * src(p - d * u)` con `u = (ux, uy)` en `{(+-1, 0), (0, +-1)}`.
/// `unilateral` = solo `d >= 0` (el contenido se corre hacia `+u`). Solo calcula la caja ampliada; devuelve `(salida, caja)`.
fn paso_eje(src: &[f32], w: usize, h: usize, caja: Caja, (ux, uy): (i64, i64), sigma: f32, unilateral: bool) -> (Vec<f32>, Caja) {
    let (r, k) = nucleo_1d(sigma, unilateral);
    let horizontal = uy == 0;
    let nueva = if horizontal { amplia_caja(caja, r, 0, w, h) } else { amplia_caja(caja, 0, r, w, h) };
    let mut out = vec![0f32; w * h * 4];
    crate::fast::par_filas(&mut out, w * 4, |y, fila| {
        let y = y as i64;
        if y < nueva.1 || y > nueva.3 {
            return;
        }
        for (j, &kv) in k.iter().enumerate() {
            let d = if unilateral { j as i64 } else { j as i64 - r };
            if horizontal {
                // out(x) += kv * src(x - d*ux), con x - d*ux dentro de la caja de la fuente
                let desp = -d * ux;
                if y < caja.1 || y > caja.3 {
                    continue;
                }
                let xa = nueva.0.max(caja.0 - desp);
                let xb = nueva.2.min(caja.2 - desp);
                if xa > xb {
                    continue;
                }
                let n = ((xb - xa + 1) * 4) as usize;
                let dst = &mut fila[(xa as usize) * 4..(xa as usize) * 4 + n];
                let so = ((y as usize) * w + (xa + desp) as usize) * 4;
                for (o, v) in dst.iter_mut().zip(&src[so..so + n]) {
                    *o += kv * *v;
                }
            } else {
                let yy = y - d * uy;
                if yy < caja.1 || yy > caja.3 {
                    continue;
                }
                let (xa, xb) = (nueva.0, nueva.2);
                let n = ((xb - xa + 1) * 4) as usize;
                let dst = &mut fila[(xa as usize) * 4..(xa as usize) * 4 + n];
                let so = ((yy as usize) * w + xa as usize) * 4;
                for (o, v) in dst.iter_mut().zip(&src[so..so + n]) {
                    *o += kv * *v;
                }
            }
        }
    });
    (out, nueva)
}

/// Un paso 1D en una direccion cualquiera `(c, s)` (unitaria): `out(p) = sum_d k[d] * src(p - d * (c, s))` con la fuente muestreada de
/// forma bilineal (fuera de la capa es cero). `unilateral` = solo `d >= 0`.
fn paso_dir(src: &[f32], w: usize, h: usize, caja: Caja, (c, s): (f64, f64), sigma: f32, unilateral: bool) -> (Vec<f32>, Caja) {
    let (r, k) = nucleo_1d(sigma, unilateral);
    let ex = (r as f64 * c.abs()).ceil() as i64 + 1;
    let ey = (r as f64 * s.abs()).ceil() as i64 + 1;
    let nueva = amplia_caja(caja, ex, ey, w, h);
    let (cf, sf) = (c as f32, s as f32);
    let mut out = vec![0f32; w * h * 4];
    crate::fast::par_filas(&mut out, w * 4, |y, fila| {
        let y = y as i64;
        if y < nueva.1 || y > nueva.3 {
            return;
        }
        for x in nueva.0..=nueva.2 {
            let mut acc = [0f32; 4];
            for (j, &kv) in k.iter().enumerate() {
                let d = if unilateral { j as f32 } else { (j as i64 - r) as f32 };
                let (px, py) = (x as f32 - d * cf, y as f32 - d * sf);
                let (fx, fy) = (px.floor(), py.floor());
                let (tx, ty) = (px - fx, py - fy);
                let (ix, iy) = (fx as i64, fy as i64);
                for (dx, dy, wgt) in [(0i64, 0i64, (1.0 - tx) * (1.0 - ty)), (1, 0, tx * (1.0 - ty)), (0, 1, (1.0 - tx) * ty), (1, 1, tx * ty)] {
                    let (qx, qy) = (ix + dx, iy + dy);
                    if wgt > 0.0 && qx >= 0 && qy >= 0 && qx < w as i64 && qy < h as i64 {
                        let o = ((qy as usize) * w + qx as usize) * 4;
                        let f = kv * wgt;
                        for ch in 0..4 {
                            acc[ch] += f * src[o + ch];
                        }
                    }
                }
            }
            let o = (x as usize) * 4;
            fila[o..o + 4].copy_from_slice(&acc);
        }
    });
    (out, nueva)
}

fn ajusta_cero(x: f64) -> f64 {
    if x.abs() < 1e-9 {
        0.0
    } else if (x.abs() - 1.0).abs() < 1e-9 {
        x.signum()
    } else {
        x
    }
}

impl Layer {
    /// BL07: desenfoque gaussiano con un sigma por eje, el eje `u` girado `angulo` radianes (`u = (cos a, sin a)`, x a la derecha,
    /// y hacia abajo; `v` es la perpendicular) y, con `unilateral`, el nucleo de `u` reducido a su mitad `u >= 0` (el contenido se corre
    /// hacia `+u`). Un eje con sigma `< 0.05` no desenfoca. Nucleo discreto `exp(-u^2/2 su^2 - v^2/2 sv^2)` truncado a `3 sigma` por eje,
    /// normalizado a suma 1, sin renormalizar en el borde de la capa (como `blur`).
    ///
    /// Con `angulo` multiplo de 90 grados el nucleo es separable sobre la rejilla y el calculo es exacto. Con cualquier otro angulo se hace
    /// en dos pasos de linea (primero a lo largo de `u`, despues de `v`) muestreando la capa de forma bilineal: aproxima el nucleo girado
    /// con un suavizado extra de la interpolacion (varianza <= 0,25 px^2 por paso); es mucho mas barato que el nucleo 2D directo.
    pub fn blur_dir(&mut self, su: f32, sv: f32, angulo: f64, unilateral: bool) {
        let (on_u, on_v) = (su >= 0.05, sv >= 0.05);
        if !on_u && !on_v {
            return;
        }
        let (w, h) = (self.w, self.h);
        let Some(caja) = caja_con_contenido(&self.d, w, h) else { return };
        let (c, s) = (ajusta_cero(angulo.cos()), ajusta_cero(angulo.sin()));
        let mut cur = std::mem::take(&mut self.d);
        let mut cj = caja;
        if c == 0.0 || s == 0.0 {
            // Siempre primero el paso en x y despues el de y (como `blur`), sea cual sea el eje `u`: asi 90 grados intercambia H y V
            // bit a bit y un nucleo simetrico no depende del signo (se usa +1).
            let (sx, sy, uni_x, uni_y, signo) = if s == 0.0 { (su, sv, unilateral, false, c as i64) } else { (sv, su, false, unilateral, s as i64) };
            if sx >= 0.05 {
                let (o, n) = paso_eje(&cur, w, h, cj, (if uni_x { signo } else { 1 }, 0), sx, uni_x);
                cur = o;
                cj = n;
            }
            if sy >= 0.05 {
                let (o, n) = paso_eje(&cur, w, h, cj, (0, if uni_y { signo } else { 1 }), sy, uni_y);
                cur = o;
                cj = n;
            }
        } else {
            if on_u {
                let (o, n) = paso_dir(&cur, w, h, cj, (c, s), su, unilateral);
                cur = o;
                cj = n;
            }
            if on_v {
                let (o, n) = paso_dir(&cur, w, h, cj, (-s, c), sv, false);
                cur = o;
                cj = n;
            }
        }
        let _ = cj;
        self.d = cur;
    }
}

impl Layer {
    pub fn new(w: usize, h: usize) -> Layer {
        Layer { w, h, d: vec![0.0; w * h * 4] }
    }

    /// Pinta todo el lienzo con un color (entrada sin premultiplicar).
    pub fn fill(&mut self, c: [f32; 4]) {
        let p = [c[0] * c[3], c[1] * c[3], c[2] * c[3], c[3]];
        for px in self.d.chunks_exact_mut(4) {
            px.copy_from_slice(&p);
        }
    }

    /// Convierte un `Pixmap` de tiny-skia (RGBA8 premultiplicado).
    pub fn from_pixmap(pm: &tiny_skia::Pixmap) -> Layer {
        let (w, h) = (pm.width() as usize, pm.height() as usize);
        let d = pm.data().iter().map(|&v| v as f32 / 255.0).collect();
        Layer { w, h, d }
    }

    /// Compone `src` encima de `self` con el modo de mezcla dado (formulas premultiplicadas).
    pub fn composite(&mut self, src: &Layer, blend: Blend) {
        debug_assert_eq!((self.w, self.h), (src.w, src.h));
        for (dp, sp) in self.d.chunks_exact_mut(4).zip(src.d.chunks_exact(4)) {
            blend_px(dp, sp, blend);
        }
    }

    /// Recorta la ventana `[m, m + w) x [m, m + h)` de una capa ampliada (la inversa de ampliar `m` px por lado).
    pub fn crop(&self, m: usize, w: usize, h: usize) -> Layer {
        let mut out = Layer::new(w, h);
        for y in 0..h {
            let so = ((y + m) * self.w + m) * 4;
            let dof = y * w * 4;
            out.d[dof..dof + w * 4].copy_from_slice(&self.d[so..so + w * 4]);
        }
        out
    }

    /// Multiplica los cuatro canales por `k` (opacidad).
    pub fn scale(&mut self, k: f32) {
        if k == 1.0 {
            return;
        }
        for v in self.d.iter_mut() {
            *v *= k;
        }
    }

    /// Aplica un matte: cada pixel se multiplica por el alfa del matte (`Inside`) o por su complemento (`Outside`).
    pub fn mask(&mut self, matte: &Layer, mode: MatteMode) {
        debug_assert_eq!((self.w, self.h), (matte.w, matte.h));
        for (dp, mp) in self.d.chunks_exact_mut(4).zip(matte.d.chunks_exact(4)) {
            let k = match mode {
                MatteMode::Inside => mp[3],
                MatteMode::Outside => 1.0 - mp[3],
            };
            for v in dp.iter_mut() {
                *v *= k;
            }
        }
    }

    /// Desenfoque gaussiano separable, `sigma` en px de lienzo.
    ///
    /// Nucleo discreto `w[i] ~ exp(-i^2 / (2 sigma^2))`, `i` en `-r..=r`, `r = ceil(3 sigma)`, normalizado a suma 1.
    /// Fuera de la capa el valor es transparente (cero): el nucleo no se renormaliza en los bordes. El rasterizador
    /// amplia la capa `ceil(3 sigma)` por lado antes de llamar aqui, de modo que lo que cae fuera del lienzo cuenta.
    pub fn blur(&mut self, sigma: f32) {
        if sigma < 0.05 {
            return;
        }
        let r = (3.0 * sigma).ceil() as i64;
        let mut k: Vec<f32> = (-r..=r).map(|i| (-((i * i) as f32) / (2.0 * sigma * sigma)).exp()).collect();
        let total: f32 = k.iter().sum();
        k.iter_mut().for_each(|v| *v /= total);
        let (w, h) = (self.w as i64, self.h as i64);
        // caja con contenido, ampliada por el radio
        let (mut x0, mut y0, mut x1, mut y1) = (w, h, -1i64, -1i64);
        for y in 0..h {
            for x in 0..w {
                if self.d[((y * w + x) * 4 + 3) as usize] > 0.0 {
                    x0 = x0.min(x);
                    x1 = x1.max(x);
                    y0 = y0.min(y);
                    y1 = y1.max(y);
                }
            }
        }
        if x1 < 0 {
            return;
        }
        let (x0, y0) = ((x0 - r).max(0), (y0 - r).max(0));
        let (x1, y1) = ((x1 + r).min(w - 1), (y1 + r).min(h - 1));
        let src = self.d.clone();
        let mut tmp = vec![0f32; src.len()];
        // horizontal: src -> tmp
        for y in y0..=y1 {
            for x in x0..=x1 {
                let mut acc = [0f32; 4];
                for (j, kv) in k.iter().enumerate() {
                    let xx = x + j as i64 - r;
                    if xx >= 0 && xx < w {
                        let o = ((y * w + xx) * 4) as usize;
                        for c in 0..4 {
                            acc[c] += kv * src[o + c];
                        }
                    }
                }
                let o = ((y * w + x) * 4) as usize;
                tmp[o..o + 4].copy_from_slice(&acc);
            }
        }
        // vertical: tmp -> self
        for y in y0..=y1 {
            for x in x0..=x1 {
                let mut acc = [0f32; 4];
                for (j, kv) in k.iter().enumerate() {
                    let yy = y + j as i64 - r;
                    if yy >= 0 && yy < h {
                        let o = ((yy * w + x) * 4) as usize;
                        for c in 0..4 {
                            acc[c] += kv * tmp[o + c];
                        }
                    }
                }
                let o = ((y * w + x) * 4) as usize;
                self.d[o..o + 4].copy_from_slice(&acc);
            }
        }
    }
}

#[cfg(test)]
mod pruebas_bl07 {
    //! BL07: desenfoque con un sigma por eje, angulo y nucleo unilateral. Se prueba la respuesta al impulso (f32, sin cuantizar).
    use super::Layer;

    const N: usize = 401;

    fn impulso() -> Layer {
        let mut l = Layer::new(N, N);
        let o = ((N / 2) * N + N / 2) * 4;
        l.d[o..o + 4].copy_from_slice(&[1.0, 1.0, 1.0, 1.0]);
        l
    }

    /// `(masa, cx, cy, vxx, vyy, vxy)` del alfa, con el centroide respecto del centro del lienzo.
    fn momentos(l: &Layer) -> (f64, f64, f64, f64, f64, f64) {
        let c = (N / 2) as f64;
        let (mut m, mut sx, mut sy) = (0f64, 0f64, 0f64);
        for y in 0..N {
            for x in 0..N {
                let a = l.d[(y * N + x) * 4 + 3] as f64;
                m += a;
                sx += a * (x as f64 - c);
                sy += a * (y as f64 - c);
            }
        }
        let (cx, cy) = (sx / m, sy / m);
        let (mut vxx, mut vyy, mut vxy) = (0f64, 0f64, 0f64);
        for y in 0..N {
            for x in 0..N {
                let a = l.d[(y * N + x) * 4 + 3] as f64;
                let (dx, dy) = (x as f64 - c - cx, y as f64 - c - cy);
                vxx += a * dx * dx;
                vyy += a * dy * dy;
                vxy += a * dx * dy;
            }
        }
        (m, cx, cy, vxx / m, vyy / m, vxy / m)
    }

    /// Varianza de un gaussiano de sigma `s` truncado a `3 s` (discreto) por eje: la de un nucleo `ceil(3 s)` sin la cola.
    fn var_trunc(s: f64) -> f64 {
        let r = (3.0 * s).ceil() as i64;
        let (mut z, mut v) = (0.0, 0.0);
        for i in -r..=r {
            let w = (-((i * i) as f64) / (2.0 * s * s)).exp();
            z += w;
            v += w * (i * i) as f64;
        }
        v / z
    }

    fn cerca(a: f64, b: f64, rel: f64, msg: &str) {
        assert!((a - b).abs() <= rel * b.abs().max(1e-9), "{msg}: {a} frente a {b} (tolerancia relativa {rel})");
    }

    #[test]
    fn eje_alineado_conserva_la_masa_y_da_la_varianza_del_nucleo() {
        let mut l = impulso();
        l.blur_dir(12.0, 4.0, 0.0, false);
        let (m, cx, cy, vxx, vyy, vxy) = momentos(&l);
        cerca(m, 1.0, 1e-5, "masa");
        assert!(cx.abs() < 1e-4 && cy.abs() < 1e-4, "centroide {cx} {cy}");
        cerca(vxx, var_trunc(12.0), 1e-4, "vxx");
        cerca(vyy, var_trunc(4.0), 1e-4, "vyy");
        assert!(vxy.abs() < 1e-3);
    }

    #[test]
    fn angulo_90_intercambia_los_ejes_bit_a_bit() {
        let (mut a, mut b) = (impulso(), impulso());
        a.blur_dir(12.0, 4.0, std::f64::consts::FRAC_PI_2, false);
        b.blur_dir(4.0, 12.0, 0.0, false);
        assert_eq!(a.d, b.d);
        let (mut c, mut d) = (impulso(), impulso());
        c.blur_dir(12.0, 4.0, std::f64::consts::PI, false);
        d.blur_dir(12.0, 4.0, 0.0, false);
        assert_eq!(c.d, d.d, "180 grados equivale a 0 con el nucleo simetrico");
    }

    #[test]
    fn un_eje_en_cero_no_desenfoca_ese_eje() {
        let mut l = impulso();
        l.blur_dir(12.0, 0.0, 0.0, false);
        let (m, _, _, vxx, vyy, _) = momentos(&l);
        cerca(m, 1.0, 1e-5, "masa");
        cerca(vxx, var_trunc(12.0), 1e-4, "vxx");
        assert!(vyy < 1e-6, "vyy {vyy}");
    }

    #[test]
    fn unilateral_corre_el_contenido_hacia_mas_u() {
        for (ang_grados, ex, ey) in [(0.0f64, 1.0f64, 0.0f64), (90.0, 0.0, 1.0), (180.0, -1.0, 0.0), (270.0, 0.0, -1.0), (45.0, 0.7071067811865476, 0.7071067811865476), (135.0, -0.7071067811865476, 0.7071067811865476), (30.0, 0.8660254037844386, 0.5)] {
            let mut l = impulso();
            l.blur_dir(10.0, 0.0, ang_grados.to_radians(), true);
            let (m, cx, cy, _, _, _) = momentos(&l);
            cerca(m, 1.0, 1e-4, "masa");
            // media de la mitad del gaussiano discreto con r = ceil(3 sigma): 0,79 sigma
            let media = {
                let (mut z, mut s) = (0.0f64, 0.0f64);
                for i in 0..=30i64 {
                    let w = (-((i * i) as f64) / 200.0).exp();
                    z += w;
                    s += w * i as f64;
                }
                s / z
            };
            assert!((cx - media * ex).abs() < 0.15 && (cy - media * ey).abs() < 0.15, "angulo {ang_grados}: centroide ({cx:.3}, {cy:.3}) frente a {:.3} * ({ex:.3}, {ey:.3})", media);
        }
    }

    #[test]
    fn el_giro_orienta_la_covarianza_con_y_hacia_abajo() {
        // sigma H = 12 a lo largo de (cos a, sin a), V = 4 perpendicular: Sigma = vu * u u^T + vv * v v^T
        let (vu, vv) = (var_trunc(12.0), var_trunc(4.0));
        for grados in [30.0f64, 45.0, -45.0, 135.0] {
            let a = grados.to_radians();
            let mut l = impulso();
            l.blur_dir(12.0, 4.0, a, false);
            let (m, cx, cy, vxx, vyy, vxy) = momentos(&l);
            let (c, s) = (a.cos(), a.sin());
            cerca(m, 1.0, 5e-3, "masa");
            assert!(cx.abs() < 1e-3 && cy.abs() < 1e-3);
            // el muestreo bilineal suma <= 0,25 px^2 de varianza por paso
            let tol = 0.6;
            assert!((vxx - (vu * c * c + vv * s * s)).abs() < tol, "{grados}: vxx {vxx}");
            assert!((vyy - (vu * s * s + vv * c * c)).abs() < tol, "{grados}: vyy {vyy}");
            assert!((vxy - (vu - vv) * c * s).abs() < tol, "{grados}: vxy {vxy} frente a {}", (vu - vv) * c * s);
        }
    }

    #[test]
    fn el_nucleo_girado_se_parece_al_exacto() {
        // contenido liso (un disco de alfa 1): se compara con el nucleo 2D directo, w(u, v) = exp(-u^2/2su^2 - v^2/2sv^2) truncado a 3 sigma
        // por eje y normalizado, convolucionado por fuerza bruta. El muestreo bilineal por pasos es la aproximacion que se mide aqui.
        // (Solo el nucleo simetrico: el corte `u >= 0` del unilateral cae en la rejilla de otra forma en la referencia y en el muestreo
        // por linea; ese se prueba por el corrimiento y la varianza en `unilateral_corre_el_contenido_hacia_mas_u`.)
        let (su, sv) = (8.0f64, 3.0f64);
        for (grados, unilateral) in [(30.0f64, false), (45.0, false), (-45.0, false)] {
            let a = grados.to_radians();
            let r = 30i64;
            let (c, s) = (a.cos(), a.sin());
            let mut nucleo: Vec<(i64, i64, f64)> = Vec::new();
            let mut z = 0.0;
            for dy in -r..=r {
                for dx in -r..=r {
                    let (u, v) = (dx as f64 * c + dy as f64 * s, -(dx as f64) * s + dy as f64 * c);
                    if u.abs() <= 3.0 * su && v.abs() <= 3.0 * sv && (!unilateral || u >= 0.0) {
                        let w = (-(u * u) / (2.0 * su * su) - (v * v) / (2.0 * sv * sv)).exp();
                        nucleo.push((dx, dy, w));
                        z += w;
                    }
                }
            }
            let mut fuente = Layer::new(N, N);
            let centro = (N / 2) as f64;
            for y in 0..N {
                for x in 0..N {
                    let d = ((x as f64 - centro).powi(2) + (y as f64 - centro).powi(2)).sqrt();
                    if d < 40.0 {
                        let o = (y * N + x) * 4;
                        fuente.d[o..o + 4].copy_from_slice(&[1.0, 1.0, 1.0, 1.0]);
                    }
                }
            }
            let mut l = fuente.clone();
            l.blur_dir(su as f32, sv as f32, a, unilateral);
            let mut maximo = 0f64;
            for y in 60..N - 60 {
                for x in 60..N - 60 {
                    let mut acc = 0f64;
                    for &(dx, dy, w) in &nucleo {
                        acc += w * fuente.d[(((y as i64 - dy) as usize) * N + (x as i64 - dx) as usize) * 4 + 3] as f64;
                    }
                    maximo = maximo.max((l.d[(y * N + x) * 4 + 3] as f64 - acc / z).abs());
                }
            }
            println!("giro {grados} unilateral {unilateral}: error maximo de alfa {maximo:.5} ({:.2} / 255)", maximo * 255.0);
            assert!(maximo * 255.0 < 3.5, "giro {grados} unilateral {unilateral}: {:.2} / 255", maximo * 255.0);
        }
    }
}
