//! Iconos SVG propios (24x24, trazo `currentColor`) dibujados como vectores con el tesselador de egui.
//!
//! La fuente de verdad es la carpeta `iconos/svg/` con su `manifiesto.json`. Aqui solo se entiende el subconjunto de SVG que
//! usan esos archivos: `path` (M L H V C Q Z, absolutos y relativos), `circle`, `ellipse`, `rect`, `line`, `polyline` y
//! `polygon`. Los iconos no se rasterizan: se aplanan a polilineas y egui los traza al tamano pedido, tenidos con el color
//! del texto (por eso `currentColor`).

use crate::iconos_datos::ICONOS;
use egui::{Color32, Painter, Pos2, Rect, Shape, Stroke};
use serde::Deserialize;
use std::collections::HashMap;
use std::sync::OnceLock;

/// Una polilinea ya aplanada en coordenadas 0..24.
#[derive(Debug, Clone)]
pub struct Prim {
    pub pts: Vec<Pos2>,
    pub cerrada: bool,
    /// Opacidad del relleno (`None` = sin relleno).
    pub relleno: Option<f32>,
}

#[derive(Debug, Clone, Default)]
pub struct Icono {
    pub prims: Vec<Prim>,
}

/// Fila de `manifiesto.json`.
#[derive(Debug, Clone, Deserialize)]
pub struct EntradaManifiesto {
    pub nombre: String,
    pub categoria: String,
    pub origen: String,
    pub autor: String,
    pub licencia: String,
}

pub const MANIFIESTO_JSON: &str = include_str!("../iconos/manifiesto.json");

pub struct Iconos {
    mapa: HashMap<&'static str, Icono>,
}

pub fn iconos() -> &'static Iconos {
    static I: OnceLock<Iconos> = OnceLock::new();
    I.get_or_init(|| {
        let mut mapa = HashMap::new();
        for (nombre, svg) in ICONOS {
            match parsear(svg) {
                Ok(i) => {
                    mapa.insert(*nombre, i);
                }
                Err(e) => panic!("icono {nombre} invalido: {e}"),
            }
        }
        Iconos { mapa }
    })
}

pub fn manifiesto() -> Vec<EntradaManifiesto> {
    serde_json::from_str(MANIFIESTO_JSON).expect("manifiesto.json valido")
}

impl Iconos {
    pub fn get(&self, nombre: &str) -> Option<&Icono> {
        self.mapa.get(nombre)
    }
    pub fn existe(&self, nombre: &str) -> bool {
        self.mapa.contains_key(nombre)
    }
    pub fn nombres(&self) -> Vec<&'static str> {
        let mut v: Vec<&'static str> = self.mapa.keys().copied().collect();
        v.sort_unstable();
        v
    }

    /// Dibuja el icono dentro de `rect` (cuadrado) con `color`. Un nombre desconocido dibuja una cruz de aviso.
    pub fn pintar(&self, painter: &Painter, rect: Rect, nombre: &str, color: Color32) {
        let Some(ic) = self.get(nombre) else {
            let s = Stroke::new(1.5, Color32::RED);
            painter.line_segment([rect.left_top(), rect.right_bottom()], s);
            painter.line_segment([rect.right_top(), rect.left_bottom()], s);
            return;
        };
        let lado = rect.width().min(rect.height());
        let k = lado / 24.0;
        let o = rect.center() - egui::vec2(12.0, 12.0) * k;
        let ancho = (2.0 * k).max(1.0);
        let stroke = Stroke::new(ancho, color);
        let mapear = |p: &Pos2| o + p.to_vec2() * k;
        for pr in &ic.prims {
            let pts: Vec<Pos2> = pr.pts.iter().map(mapear).collect();
            if pts.len() < 2 {
                continue;
            }
            if let Some(op) = pr.relleno {
                if pr.cerrada && pts.len() >= 3 {
                    painter.add(Shape::convex_polygon(pts.clone(), color.gamma_multiply(op), Stroke::NONE));
                }
            }
            if pr.cerrada {
                painter.add(Shape::closed_line(pts, stroke));
            } else {
                let (a, b) = (pts[0], pts[pts.len() - 1]);
                painter.add(Shape::line(pts, stroke));
                painter.add(Shape::circle_filled(a, ancho / 2.0, color));
                painter.add(Shape::circle_filled(b, ancho / 2.0, color));
            }
        }
    }
}

// ---------------------------------------------------------------- lectura del SVG

fn num(n: &roxmltree::Node, k: &str) -> f32 {
    n.attribute(k).and_then(|s| s.trim().parse().ok()).unwrap_or(0.0)
}

fn relleno_de(n: &roxmltree::Node) -> Option<f32> {
    match n.attribute("fill") {
        Some("currentColor") => Some(n.attribute("fill-opacity").and_then(|s| s.parse().ok()).unwrap_or(1.0)),
        _ => None,
    }
}

fn elipse(cx: f32, cy: f32, rx: f32, ry: f32) -> Vec<Pos2> {
    (0..32)
        .map(|i| {
            let a = i as f32 / 32.0 * std::f32::consts::TAU;
            Pos2::new(cx + rx * a.cos(), cy + ry * a.sin())
        })
        .collect()
}

fn rectangulo(x: f32, y: f32, w: f32, h: f32, rx: f32) -> Vec<Pos2> {
    let r = rx.min(w / 2.0).min(h / 2.0);
    if r <= 0.0 {
        return vec![Pos2::new(x, y), Pos2::new(x + w, y), Pos2::new(x + w, y + h), Pos2::new(x, y + h)];
    }
    let mut v = Vec::new();
    // esquinas en orden: arriba-derecha, abajo-derecha, abajo-izquierda, arriba-izquierda
    let esquinas = [(x + w - r, y + r, -90.0f32), (x + w - r, y + h - r, 0.0), (x + r, y + h - r, 90.0), (x + r, y + r, 180.0)];
    for (cx, cy, a0) in esquinas {
        for i in 0..=6 {
            let a = (a0 + 90.0 * i as f32 / 6.0).to_radians();
            v.push(Pos2::new(cx + r * a.cos(), cy + r * a.sin()));
        }
    }
    v
}

fn puntos(s: &str) -> Vec<Pos2> {
    let v: Vec<f32> = s.split(|c: char| c == ' ' || c == ',').filter(|t| !t.is_empty()).filter_map(|t| t.parse().ok()).collect();
    v.chunks_exact(2).map(|c| Pos2::new(c[0], c[1])).collect()
}

/// Aplana un `d` de ruta (M L H V C Q Z). Devuelve una polilinea por subruta.
fn ruta(d: &str) -> Result<Vec<(Vec<Pos2>, bool)>, String> {
    let mut toks: Vec<String> = Vec::new();
    let mut cur = String::new();
    for ch in d.chars() {
        if ch.is_ascii_alphabetic() {
            if !cur.is_empty() {
                toks.push(std::mem::take(&mut cur));
            }
            toks.push(ch.to_string());
        } else if ch == ' ' || ch == ',' {
            if !cur.is_empty() {
                toks.push(std::mem::take(&mut cur));
            }
        } else if ch == '-' && !cur.is_empty() && !cur.ends_with('e') {
            toks.push(std::mem::take(&mut cur));
            cur.push(ch);
        } else {
            cur.push(ch);
        }
    }
    if !cur.is_empty() {
        toks.push(cur);
    }
    let mut out: Vec<(Vec<Pos2>, bool)> = Vec::new();
    let mut act: Vec<Pos2> = Vec::new();
    let (mut p, mut ini) = (Pos2::ZERO, Pos2::ZERO);
    let mut i = 0usize;
    let mut cmd = ' ';
    let leer = |i: &mut usize, n: usize| -> Result<Vec<f32>, String> {
        let mut v = Vec::new();
        for _ in 0..n {
            let t = toks.get(*i).ok_or("faltan numeros")?;
            v.push(t.parse::<f32>().map_err(|_| format!("numero invalido {t}"))?);
            *i += 1;
        }
        Ok(v)
    };
    while i < toks.len() {
        let t = &toks[i];
        if t.len() == 1 && t.chars().next().unwrap().is_ascii_alphabetic() {
            cmd = t.chars().next().unwrap();
            i += 1;
            if cmd == 'Z' || cmd == 'z' {
                if !act.is_empty() {
                    out.push((std::mem::take(&mut act), true));
                }
                p = ini;
                continue;
            }
        } else if cmd == ' ' {
            return Err("la ruta no empieza con un comando".into());
        } else if cmd == 'M' {
            cmd = 'L';
        } else if cmd == 'm' {
            cmd = 'l';
        }
        let rel = cmd.is_ascii_lowercase();
        let base = if rel { p } else { Pos2::ZERO };
        match cmd.to_ascii_uppercase() {
            'M' => {
                let v = leer(&mut i, 2)?;
                if !act.is_empty() {
                    out.push((std::mem::take(&mut act), false));
                }
                p = Pos2::new(base.x + v[0], base.y + v[1]);
                ini = p;
                act.push(p);
            }
            'L' => {
                let v = leer(&mut i, 2)?;
                p = Pos2::new(base.x + v[0], base.y + v[1]);
                act.push(p);
            }
            'H' => {
                let v = leer(&mut i, 1)?;
                p = Pos2::new(base.x + v[0], p.y);
                act.push(p);
            }
            'V' => {
                let v = leer(&mut i, 1)?;
                p = Pos2::new(p.x, base.y + v[0]);
                act.push(p);
            }
            'C' => {
                let v = leer(&mut i, 6)?;
                let p1 = Pos2::new(base.x + v[0], base.y + v[1]);
                let p2 = Pos2::new(base.x + v[2], base.y + v[3]);
                let p3 = Pos2::new(base.x + v[4], base.y + v[5]);
                for k in 1..=10 {
                    let t = k as f32 / 10.0;
                    let u = 1.0 - t;
                    let x = u * u * u * p.x + 3.0 * u * u * t * p1.x + 3.0 * u * t * t * p2.x + t * t * t * p3.x;
                    let y = u * u * u * p.y + 3.0 * u * u * t * p1.y + 3.0 * u * t * t * p2.y + t * t * t * p3.y;
                    act.push(Pos2::new(x, y));
                }
                p = p3;
            }
            'Q' => {
                let v = leer(&mut i, 4)?;
                let p1 = Pos2::new(base.x + v[0], base.y + v[1]);
                let p2 = Pos2::new(base.x + v[2], base.y + v[3]);
                for k in 1..=8 {
                    let t = k as f32 / 8.0;
                    let u = 1.0 - t;
                    act.push(Pos2::new(u * u * p.x + 2.0 * u * t * p1.x + t * t * p2.x, u * u * p.y + 2.0 * u * t * p1.y + t * t * p2.y));
                }
                p = p2;
            }
            c => return Err(format!("comando de ruta no soportado: {c}")),
        }
    }
    if !act.is_empty() {
        out.push((act, false));
    }
    Ok(out)
}

pub fn parsear(svg: &str) -> Result<Icono, String> {
    let doc = roxmltree::Document::parse(svg).map_err(|e| e.to_string())?;
    let mut ic = Icono::default();
    for n in doc.descendants().filter(|n| n.is_element()) {
        let rel = relleno_de(&n);
        match n.tag_name().name() {
            "svg" => {}
            "path" => {
                for (pts, cerrada) in ruta(n.attribute("d").ok_or("path sin d")?)? {
                    ic.prims.push(Prim { pts, cerrada, relleno: rel });
                }
            }
            "circle" => {
                let r = num(&n, "r");
                ic.prims.push(Prim { pts: elipse(num(&n, "cx"), num(&n, "cy"), r, r), cerrada: true, relleno: rel });
            }
            "ellipse" => ic.prims.push(Prim { pts: elipse(num(&n, "cx"), num(&n, "cy"), num(&n, "rx"), num(&n, "ry")), cerrada: true, relleno: rel }),
            "rect" => ic.prims.push(Prim {
                pts: rectangulo(num(&n, "x"), num(&n, "y"), num(&n, "width"), num(&n, "height"), num(&n, "rx")),
                cerrada: true,
                relleno: rel,
            }),
            "line" => ic.prims.push(Prim {
                pts: vec![Pos2::new(num(&n, "x1"), num(&n, "y1")), Pos2::new(num(&n, "x2"), num(&n, "y2"))],
                cerrada: false,
                relleno: None,
            }),
            "polyline" => ic.prims.push(Prim { pts: puntos(n.attribute("points").unwrap_or("")), cerrada: false, relleno: None }),
            "polygon" => ic.prims.push(Prim { pts: puntos(n.attribute("points").unwrap_or("")), cerrada: true, relleno: rel }),
            otro => return Err(format!("elemento SVG no soportado: {otro}")),
        }
    }
    Ok(ic)
}

/// Texto de `ATRIBUCION.md` de los iconos, generado desde el manifiesto (una tabla por categoria).
pub fn atribucion_md() -> String {
    let m = manifiesto();
    let mut cats: Vec<&str> = m.iter().map(|e| e.categoria.as_str()).collect();
    cats.sort_unstable();
    cats.dedup();
    let mut s = String::from(
        "# Atribucion de los iconos\n\nGenerado desde `manifiesto.json` por `pegcraft-estudio --atribucion-iconos`; no editar a mano.\n\n\
         Todos los iconos son dibujos propios (SVG 24x24, trazo `currentColor`, ancho 2, remates redondos). No se copio ningun icono de terceros.\n\n",
    );
    for c in cats {
        s.push_str(&format!("## {c}\n\n| icono | origen | autor | licencia |\n|---|---|---|---|\n"));
        for e in m.iter().filter(|e| e.categoria == c) {
            s.push_str(&format!("| `{}` | {} | {} | {} |\n", e.nombre, e.origen, e.autor, e.licencia));
        }
        s.push('\n');
    }
    s
}
