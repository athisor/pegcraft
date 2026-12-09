//! Rasterizador de software minimo para el viewport y las miniaturas del mock.

use crate::model::*;
use pegcraft_ui_contract::*;
use std::sync::Arc;

const BASE: [u8; 4] = [24, 24, 28, 255];

/// Color de un swatch en el pixel `(x, y)` de un lienzo de alto `h`.
fn sample(sw: &ColorSwatch, x: u32, y: u32, h: u32) -> [u8; 4] {
    match sw.kind {
        SwatchKind::Solid => sw.rgba,
        SwatchKind::Gradient => {
            let t = (y as f32 + 0.5) / h as f32;
            let (a, b) = (
                sw.stops.first().map(|s| s.rgba).unwrap_or(sw.rgba),
                sw.stops.last().map(|s| s.rgba).unwrap_or(sw.rgba),
            );
            let mut out = [0u8; 4];
            for (i, o) in out.iter_mut().enumerate() {
                *o = (a[i] as f32 + (b[i] as f32 - a[i] as f32) * t).round() as u8;
            }
            out
        }
        SwatchKind::Texture => {
            let (a, b) = (
                sw.stops.first().map(|s| s.rgba).unwrap_or(sw.rgba),
                sw.stops.get(1).map(|s| s.rgba).unwrap_or(sw.rgba),
            );
            if ((x / 16) + (y / 16)).is_multiple_of(2) {
                a
            } else {
                b
            }
        }
    }
}

struct Canvas {
    w: u32,
    h: u32,
    px: Vec<u8>,
}

impl Canvas {
    fn new(w: u32, h: u32, fill: [u8; 4]) -> Canvas {
        let mut px = Vec::with_capacity((w * h * 4) as usize);
        for _ in 0..w * h {
            px.extend_from_slice(&fill);
        }
        Canvas { w, h, px }
    }

    /// Pinta primitivas con la matriz `m`, coloreadas por `sw` y mezcladas con `alpha`.
    fn draw(&mut self, prims: &[Prim], m: &Mat, sw: &ColorSwatch, alpha: f32, grow: f32) {
        let Some(inv) = mat_inverse(m) else { return };
        for p in prims {
            let (hx, hy) = (p.half[0] * grow, p.half[1] * grow);
            let corners = [(-hx, -hy), (hx, -hy), (hx, hy), (-hx, hy)]
                .map(|(dx, dy)| mat_apply(m, p.center[0] + dx, p.center[1] + dy));
            let min_x = corners
                .iter()
                .map(|c| c[0])
                .fold(f32::MAX, f32::min)
                .floor()
                .max(0.0) as u32;
            let max_x = corners
                .iter()
                .map(|c| c[0])
                .fold(f32::MIN, f32::max)
                .ceil()
                .min(self.w as f32) as u32;
            let min_y = corners
                .iter()
                .map(|c| c[1])
                .fold(f32::MAX, f32::min)
                .floor()
                .max(0.0) as u32;
            let max_y = corners
                .iter()
                .map(|c| c[1])
                .fold(f32::MIN, f32::max)
                .ceil()
                .min(self.h as f32) as u32;
            for y in min_y..max_y {
                for x in min_x..max_x {
                    let l = mat_apply(&inv, x as f32 + 0.5, y as f32 + 0.5);
                    let (dx, dy) = ((l[0] - p.center[0]) / hx, (l[1] - p.center[1]) / hy);
                    let inside = match p.shape {
                        Shape::Rect => dx.abs() <= 1.0 && dy.abs() <= 1.0,
                        Shape::Ellipse => dx * dx + dy * dy <= 1.0,
                    };
                    if !inside {
                        continue;
                    }
                    let c = sample(sw, x, y, self.h);
                    let i = ((y * self.w + x) * 4) as usize;
                    let a = alpha * (c[3] as f32 / 255.0);
                    for (k, &ck) in c.iter().take(3).enumerate() {
                        self.px[i + k] =
                            (self.px[i + k] as f32 * (1.0 - a) + ck as f32 * a).round() as u8;
                    }
                    self.px[i + 3] = 255;
                }
            }
        }
    }
}

fn image(c: Canvas) -> FrameImage {
    FrameImage {
        width: c.w,
        height: c.h,
        pixels: Arc::from(c.px),
    }
}

/// Dibuja el fotograma `frame` de la escena.
pub fn render_frame(m: &SceneModel, frame: u32) -> FrameImage {
    let mut c = Canvas::new(CANVAS_W, CANVAS_H, BASE);
    let glow = m.glow_gain();
    for p in &m.pieces {
        if !m.piece_rendered(p) {
            continue;
        }
        let Some(sw) = m.swatch(&p.swatch) else {
            continue;
        };
        let world = m.world_matrix(&p.id, frame);
        let prims = p.drawing_at(frame);
        if p.id == "eyes" {
            if let Some(g) = glow {
                c.draw(prims, &world, sw, (g * p.opacity).clamp(0.0, 1.0), 2.0);
            }
        }
        c.draw(prims, &world, sw, p.opacity, 1.0);
    }
    image(c)
}

/// Miniatura 32x32 de un dibujo, coloreada con el swatch de su pieza.
pub fn render_thumb(prims: &[Prim], sw: &ColorSwatch) -> FrameImage {
    let mut c = Canvas::new(32, 32, [226, 226, 230, 255]);
    let m: Mat = [1.4, 0.0, 0.0, 1.4, 16.0, 20.0];
    c.draw(prims, &m, sw, 1.0, 1.0);
    image(c)
}
