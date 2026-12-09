//! Generador determinista de escenas `scene_ir` sinteticas grandes (para medir y para comparar rasterizadores).
//!
//! Todo es inventado: formas, colores y posiciones salen de un generador congruencial con semilla. La escena mezcla
//! rectangulos, elipses y rutas con rellenos solidos y degradados, trazos, transformaciones, opacidades, los siete
//! modos de mezcla, grupos anidados, desenfoques y mattes (tambien anidados), de modo que ejercita toda la composicion.

use serde_json::{json, Value};

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        // xorshift64*
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }
    fn f(&mut self) -> f64 {
        (self.next() >> 11) as f64 / (1u64 << 53) as f64
    }
    fn rango(&mut self, a: f64, b: f64) -> f64 {
        a + (b - a) * self.f()
    }
    fn prob(&mut self, p: f64) -> bool {
        self.f() < p
    }
    fn elige<'a, T>(&mut self, v: &'a [T]) -> &'a T {
        &v[(self.next() % v.len() as u64) as usize]
    }
}

fn color(r: &mut Rng, con_alfa: bool) -> String {
    let c = |r: &mut Rng| (r.next() % 256) as u8;
    let (a, b, d) = (c(r), c(r), c(r));
    if con_alfa && r.prob(0.4) {
        format!("#{a:02x}{b:02x}{d:02x}{:02x}", 60 + (r.next() % 196) as u8)
    } else {
        format!("#{a:02x}{b:02x}{d:02x}")
    }
}

fn paint(r: &mut Rng, ancho: f64) -> Value {
    let x = r.prob(0.8);
    if x {
        return json!({ "type": "solid", "color": color(r, true) });
    }
    let stops = json!([{ "offset": 0.0, "color": color(r, true) }, { "offset": r.rango(0.2, 0.8), "color": color(r, true) }, { "offset": 1.0, "color": color(r, true) }]);
    if r.prob(0.5) {
        json!({ "type": "linear", "x1": 0.0, "y1": 0.0, "x2": ancho, "y2": r.rango(-ancho, ancho), "stops": stops })
    } else {
        json!({ "type": "radial", "cx": ancho / 2.0, "cy": ancho / 2.0, "r": ancho.max(2.0), "stops": stops })
    }
}

fn forma(r: &mut Rng, w: f64, h: f64, grande: bool) -> Value {
    let tam = if grande { r.rango(300.0, 900.0) } else if r.prob(0.1) { r.rango(120.0, 400.0) } else { r.rango(8.0, 120.0) };
    let (x, y) = (r.rango(-0.05 * w, w), r.rango(-0.05 * h, h));
    let geometria = match r.next() % 3 {
        0 => json!({ "rect": { "x": 0.0, "y": 0.0, "width": tam, "height": tam * r.rango(0.3, 1.5), "radius": if r.prob(0.3) { tam * 0.1 } else { 0.0 } } }),
        1 => json!({ "ellipse": { "cx": tam / 2.0, "cy": tam / 2.0, "rx": tam / 2.0, "ry": tam / 2.0 * r.rango(0.4, 1.0) } }),
        _ => {
            let (a, b, c, d) = (r.rango(0.0, tam), r.rango(0.0, tam), r.rango(0.0, tam), r.rango(0.0, tam));
            json!({ "path": format!("M 0 0 C {a:.2} {b:.2} {c:.2} {d:.2} {tam:.2} {:.2} L {:.2} {tam:.2} Z", tam * 0.5, tam * 0.2) })
        }
    };
    let ang = if r.prob(0.5) { r.rango(-3.0, 3.0) } else { 0.0 };
    let esc = r.rango(0.6, 1.6);
    let (s, c) = (ang.sin() * esc, ang.cos() * esc);
    let mut n = json!({ "type": "shape", "geometry": geometria, "transform": [c, s, -s, c, x, y] });
    if r.prob(0.9) {
        n["fill"] = json!({ "paint": paint(r, tam), "rule": if r.prob(0.8) { "nonzero" } else { "evenodd" } });
    }
    if r.prob(0.25) || n.get("fill").is_none() {
        n["stroke"] = json!({ "paint": paint(r, tam), "width": r.rango(0.5, 12.0),
            "cap": r.elige(&["butt", "round", "square"]), "join": r.elige(&["miter", "round", "bevel"]), "miter_limit": r.rango(1.0, 8.0) });
    }
    n
}

fn adorna(r: &mut Rng, n: &mut Value, w: f64, h: f64, prof: usize) {
    if r.prob(0.2) {
        n["opacity"] = json!(r.rango(0.1, 0.95));
    }
    if r.prob(0.2) {
        n["blend"] = json!(r.elige(&["multiply", "screen", "light", "divide", "add"]));
    }
    if r.prob(0.04) {
        n["blur"] = json!(r.rango(0.3, 14.0));
    }
    if r.prob(0.07) && prof < 4 {
        let fuente = if r.prob(0.5) { forma(r, w, h, false) } else { grupo(r, w, h, 3, prof + 2) };
        let mut m = vec![json!({ "source": fuente, "mode": if r.prob(0.5) { "inside" } else { "outside" } })];
        if r.prob(0.2) {
            m.push(json!({ "source": forma(r, w, h, false), "mode": "inside" }));
        }
        n["mattes"] = Value::Array(m);
    }
}

fn grupo(r: &mut Rng, w: f64, h: f64, n: usize, prof: usize) -> Value {
    let mut hijos = Vec::new();
    let mut resto = n;
    while resto > 0 {
        if prof < 5 && resto > 3 && r.prob(0.15) {
            let k = ((r.next() % resto as u64) as usize).clamp(2, resto);
            hijos.push(grupo(r, w, h, k, prof + 1));
            resto -= k;
        } else {
            let mut f = forma(r, w, h, false);
            adorna(r, &mut f, w, h, prof);
            hijos.push(f);
            resto -= 1;
        }
    }
    let mut g = json!({ "type": "group", "children": hijos });
    if r.prob(0.5) {
        let a = r.rango(-0.2, 0.2);
        g["transform"] = json!([a.cos(), a.sin(), -a.sin(), a.cos(), r.rango(-40.0, 40.0), r.rango(-40.0, 40.0)]);
    }
    adorna(r, &mut g, w, h, prof);
    g
}

/// Escena sintetica de `formas` formas (sin contar las de los mattes) en un lienzo `w x h`, con una semilla fija.
pub fn escena_sintetica(formas: usize, semilla: u64, w: u32, h: u32) -> String {
    let mut r = Rng(semilla.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
    let (wf, hf) = (w as f64, h as f64);
    let mut capas = vec![{
        let mut f = forma(&mut r, wf, hf, true);
        f["opacity"] = json!(1.0);
        f
    }];
    let mut resto = formas.saturating_sub(1);
    while resto > 0 {
        if resto > 4 && r.prob(0.3) {
            let k = ((r.next() % 40) as usize + 2).min(resto);
            capas.push(grupo(&mut r, wf, hf, k, 0));
            resto -= k;
        } else {
            let mut f = forma(&mut r, wf, hf, false);
            adorna(&mut r, &mut f, wf, hf, 0);
            capas.push(f);
            resto -= 1;
        }
    }
    json!({ "scene_ir": 1.1, "canvas": { "width": w, "height": h, "background": "#f0f0f0" }, "layers": capas }).to_string()
}
