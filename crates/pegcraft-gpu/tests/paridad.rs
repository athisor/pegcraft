//! Paridad GPU (vello) <-> CPU (`pegcraft-scene-ir`) sobre escenas `scene_ir` 100 % sinteticas.
//!
//! Cada escena se rasteriza con el rasterizador CPU de referencia y con vello, y se compara pixel a pixel sobre el RGBA8 PREMULTIPLICADO
//! (el espacio del contrato; compararlo sin premultiplicar amplifica el ruido donde el alfa es bajo).
//!
//! El antialias de vello (cobertura analitica por area) no coincide con el de tiny-skia (supermuestreo de 8 bits): la comparacion se separa
//! en dos poblaciones, y cada una tiene su tolerancia declarada:
//!
//! * **borde**: pixeles a 1 px (Chebyshev) de una discontinuidad (algun vecino a mas de UMBRAL_BORDE niveles, en cualquiera de las dos imagenes).
//! * **interior**: todos los demas (colores planos y degradados suaves).
//!
//! Tolerancias por clase (niveles de 8 bits, por canal premultiplicado):
//!
//! | clase | interior | borde (maximo) | borde (p99) | borde (media) |
//! |---|---|---|---|---|
//! | `Alineada` (geometria en enteros, sin antialias) | 1 | 1 | 1 | 1 |
//! | `Antialias` (curvas, rotaciones, trazos) | 1 | 48 | 32 | 4 |
//! | `Degradado` | 2 | 48 | 32 | 4 |
//! | `Mixta` (escenas sinteticas grandes) | 10 | 128 | 32 | 4 |
//! | `Cpu` (toda la escena sale de la CPU) | 0 | 0 | 0 | 0 |
//!
//! Sin adaptador wgpu las pruebas se saltan con un mensaje claro; `PEGCRAFT_GPU_REQUIERE=1` convierte el salto en fallo.

use pegcraft_gpu::{renderizar, Contexto, Error, Opciones, Politica};
use pegcraft_scene_ir as ir;
use serde_json::{json, Value};
use std::sync::{Mutex, OnceLock};

/// Antialias de curvas: ningun motor da la cobertura exacta. Medido contra la cobertura geometrica de un borde recto
/// (`el_error_de_cobertura_de_cada_motor_contra_la_geometria_exacta`): tiny-skia se equivoca hasta 33 niveles (la cobertura de su supermuestreo de
/// 4 sublineas esta cuantizada; ~1/8) y vello hasta 9. La diferencia entre ambos en un borde recto es, pues, <= ~42; en curvas con dos bordes
/// que se cruzan en un pixel se mide hasta 38. 48 deja un margen sobre lo medido.
const P99_BORDE_AA: i32 = 32;
const MAX_BORDE_AA: i32 = 48;
/// Escenas sinteticas mezcladas (miles de bordes superpuestos, trazos finos, degradados con paradas translucidas aleatorias): se mide
/// hasta 114 de maximo en 2 000 formas y 8 de interior. El maximo es un pixel aislado, no una distribucion: lo que se acota es el p99. La causa
/// del interior de 4-8 niveles NO esta identificada: se descartaron los degradados, los trazos, los mattes, la opacidad, las mezclas, las
/// transformaciones y la profundidad de anidamiento (cada una quitada por separado deja el mismo error).
const MAX_BORDE_MIXTA: i32 = 128;
const INTERIOR_MIXTA: i32 = 10;
const MEDIA_BORDE: f64 = 4.0;
/// Salto entre pixeles vecinos (en cualquiera de las dos imagenes) a partir del cual un pixel cuenta como borde.
const UMBRAL_BORDE: i32 = 12;

// ---------------------------------------------------------------- contexto compartido

type Ctx = Result<Mutex<Contexto>, String>;

fn crea(op: Opciones) -> Ctx {
    Contexto::nuevo(op).map(Mutex::new)
}

fn gpu() -> Option<&'static Mutex<Contexto>> {
    static C: OnceLock<Ctx> = OnceLock::new();
    resuelve(C.get_or_init(|| crea(Opciones::default())), "GPU")
}

fn vello_cpu() -> Option<&'static Mutex<Contexto>> {
    static C: OnceLock<Ctx> = OnceLock::new();
    resuelve(C.get_or_init(|| crea(Opciones { etapas_cpu: true, ..Default::default() })), "vello con etapas en CPU")
}

fn resuelve(c: &'static Ctx, que: &str) -> Option<&'static Mutex<Contexto>> {
    match c {
        Ok(m) => Some(m),
        Err(e) => {
            let msg = format!("PRUEBA SALTADA ({que}): {e}");
            if std::env::var("PEGCRAFT_GPU_REQUIERE").is_ok_and(|v| v == "1") {
                panic!("{msg} (PEGCRAFT_GPU_REQUIERE=1)");
            }
            eprintln!("{msg}");
            None
        }
    }
}

// ---------------------------------------------------------------- medicion

#[derive(Debug, Default)]
struct Medida {
    interior_n: usize,
    interior_max: i32,
    interior_pos: (usize, usize),
    borde_n: usize,
    borde_max: i32,
    borde_p99: i32,
    borde_media: f64,
    borde_frac_gt8: f64,
}

fn medir(cpu: &ir::Image, g: &ir::Image) -> Medida {
    assert_eq!((cpu.width, cpu.height), (g.width, g.height));
    let (w, h) = (cpu.width as usize, cpu.height as usize);
    let px = |x: usize, y: usize, c: usize| cpu.data[(y * w + x) * 4 + c] as i32;
    let pg = |x: usize, y: usize, c: usize| g.data[(y * w + x) * 4 + c] as i32;
    let mut fuerte = vec![false; w * h];
    for y in 0..h {
        for x in 0..w {
            'v: for (dx, dy) in [(1i32, 0i32), (0, 1)] {
                let (nx, ny) = (x as i32 + dx, y as i32 + dy);
                if nx >= w as i32 || ny >= h as i32 {
                    continue;
                }
                for c in 0..4 {
                    // discontinuidad en cualquiera de las dos imagenes (un borde de poco contraste solo se ve en una)
                    let (a, b) = (nx as usize, ny as usize);
                    if (px(x, y, c) - px(a, b, c)).abs() > UMBRAL_BORDE || (pg(x, y, c) - pg(a, b, c)).abs() > UMBRAL_BORDE {
                        fuerte[y * w + x] = true;
                        fuerte[ny as usize * w + nx as usize] = true;
                        break 'v;
                    }
                }
            }
        }
    }
    let mut m = Medida::default();
    let mut dif_borde: Vec<i32> = Vec::new();
    for y in 0..h {
        for x in 0..w {
            let mut es_borde = false;
            for dy in -1i32..=1 {
                for dx in -1i32..=1 {
                    let (nx, ny) = (x as i32 + dx, y as i32 + dy);
                    if nx >= 0 && ny >= 0 && (nx as usize) < w && (ny as usize) < h && fuerte[ny as usize * w + nx as usize] {
                        es_borde = true;
                    }
                }
            }
            let d = (0..4).map(|c| (px(x, y, c) - g.data[(y * w + x) * 4 + c] as i32).abs()).max().unwrap();
            if es_borde {
                dif_borde.push(d);
            } else {
                m.interior_n += 1;
                if d > m.interior_max {
                    m.interior_max = d;
                    m.interior_pos = (x, y);
                }
            }
        }
    }
    m.borde_n = dif_borde.len();
    if !dif_borde.is_empty() {
        dif_borde.sort_unstable();
        m.borde_max = *dif_borde.last().unwrap();
        m.borde_p99 = dif_borde[((dif_borde.len() as f64 * 0.99) as usize).min(dif_borde.len() - 1)];
        m.borde_media = dif_borde.iter().sum::<i32>() as f64 / dif_borde.len() as f64;
        m.borde_frac_gt8 = dif_borde.iter().filter(|&&d| d > 8).count() as f64 / dif_borde.len() as f64;
    }
    m
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Clase {
    Alineada,
    Antialias,
    Degradado,
    Mixta,
    Cpu,
}

impl Clase {
    /// (interior, borde maximo, borde p99, borde media)
    fn tol(self) -> (i32, i32, i32, f64) {
        match self {
            Clase::Alineada => (1, 1, 1, 1.0),
            Clase::Antialias => (1, MAX_BORDE_AA, P99_BORDE_AA, MEDIA_BORDE),
            Clase::Degradado => (2, MAX_BORDE_AA, P99_BORDE_AA, MEDIA_BORDE),
            Clase::Mixta => (INTERIOR_MIXTA, MAX_BORDE_MIXTA, P99_BORDE_AA, MEDIA_BORDE),
            Clase::Cpu => (0, 0, 0, 0.0),
        }
    }
}

struct Caso {
    nombre: String,
    json: Value,
    clase: Clase,
    /// `Some((nodos_cpu, escena_cpu))` esperados; `None` = toda la escena en vello.
    cpu: Option<(usize, bool)>,
    /// Con `cpu == None`: nodos del nivel superior que pueden pasar a CPU porque agotan la memoria de vello (depende del adaptador y del
    /// tamano; 0 en las escenas chicas).
    tolera_cpu: usize,
}

// ---------------------------------------------------------------- constructores

fn escena(w: u32, h: u32, fondo: Option<&str>, layers: Vec<Value>) -> Value {
    let mut canvas = json!({ "width": w, "height": h });
    if let Some(f) = fondo {
        canvas["background"] = json!(f);
    }
    json!({ "scene_ir": 1.1, "canvas": canvas, "layers": layers })
}

/// Documento 1.2 (el que admite nodos `image`).
fn escena12(w: u32, h: u32, fondo: Option<&str>, layers: Vec<Value>) -> Value {
    let mut e = escena(w, h, fondo, layers);
    e["scene_ir"] = json!(1.2);
    e
}

const CUADRANTES: [[u8; 3]; 4] = [[255, 0, 0], [0, 255, 0], [0, 0, 255], [255, 255, 0]];

/// Tablero de blanco y negro de `n x n` texeles.
fn tablero(n: u32) -> Vec<[u8; 3]> {
    (0..n * n).map(|i| if (i % n + i / n) % 2 == 0 { [255, 255, 255] } else { [0, 0, 0] }).collect()
}

fn b64(datos: &[u8]) -> String {
    const A: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut s = String::new();
    for t in datos.chunks(3) {
        let n = ((t[0] as u32) << 16) | ((*t.get(1).unwrap_or(&0) as u32) << 8) | *t.get(2).unwrap_or(&0) as u32;
        s.push(A[(n >> 18) as usize & 63] as char);
        s.push(A[(n >> 12) as usize & 63] as char);
        s.push(if t.len() > 1 { A[(n >> 6) as usize & 63] as char } else { '=' });
        s.push(if t.len() > 2 { A[n as usize & 63] as char } else { '=' });
    }
    s
}

/// Nodo `image` con `rgb` embebido, generado aqui (colores en orden de filas, de arriba hacia abajo).
fn imagen(w: u32, h: u32, colores: &[[u8; 3]], transform: [f64; 6]) -> Value {
    assert_eq!(colores.len(), (w * h) as usize);
    let bytes: Vec<u8> = colores.iter().flatten().copied().collect();
    json!({ "type": "image", "source": { "rgb": b64(&bytes), "width": w, "height": h }, "transform": transform })
}

fn rect(x: f64, y: f64, w: f64, h: f64, color: &str) -> Value {
    json!({ "type": "shape", "geometry": { "rect": { "x": x, "y": y, "width": w, "height": h } }, "fill": { "paint": { "type": "solid", "color": color } } })
}

fn circulo(cx: f64, cy: f64, r: f64, color: &str) -> Value {
    json!({ "type": "shape", "geometry": { "ellipse": { "cx": cx, "cy": cy, "rx": r, "ry": r } }, "fill": { "paint": { "type": "solid", "color": color } } })
}

fn con(mut n: Value, k: &str, v: Value) -> Value {
    n[k] = v;
    n
}

fn grupo(hijos: Vec<Value>) -> Value {
    json!({ "type": "group", "children": hijos })
}

fn matte(source: Value, mode: &str) -> Value {
    json!({ "source": source, "mode": mode })
}

fn lineal(x2: f64, y2: f64, stops: Value) -> Value {
    json!({ "type": "linear", "x1": 0.0, "y1": 0.0, "x2": x2, "y2": y2, "stops": stops })
}

fn forma_con_paint(geom: Value, paint: Value) -> Value {
    json!({ "type": "shape", "geometry": geom, "fill": { "paint": paint } })
}

fn solo_soportado(v: &mut Value) {
    match v {
        Value::Object(m) => {
            m.remove("blur");
            if let Some(Value::String(b)) = m.get_mut("blend") {
                if matches!(b.as_str(), "add" | "light" | "divide") {
                    *b = "multiply".into();
                }
            }
            for (_, x) in m.iter_mut() {
                solo_soportado(x);
            }
        }
        Value::Array(a) => a.iter_mut().for_each(solo_soportado),
        _ => {}
    }
}

/// Sustituye cada degradado por su primera parada (color solido).
fn solo_solidos(v: &mut Value) {
    match v {
        Value::Object(m) => {
            if matches!(m.get("type").and_then(Value::as_str), Some("linear" | "radial")) {
                let color = m["stops"][0]["color"].clone();
                *v = json!({ "type": "solid", "color": color });
                return;
            }
            m.values_mut().for_each(solo_solidos);
        }
        Value::Array(a) => a.iter_mut().for_each(solo_solidos),
        _ => {}
    }
}

/// Solo reemplaza las mezclas que vello no dibuja (conserva el desenfoque).
fn quita_mezclas_cpu(v: &mut Value) {
    match v {
        Value::Object(m) => {
            if let Some(Value::String(b)) = m.get_mut("blend") {
                if matches!(b.as_str(), "add" | "light" | "divide") {
                    *b = "multiply".into();
                }
            }
            m.values_mut().for_each(quita_mezclas_cpu);
        }
        Value::Array(a) => a.iter_mut().for_each(quita_mezclas_cpu),
        _ => {}
    }
}

fn quita_trazos(v: &mut Value) {
    match v {
        Value::Object(m) => {
            m.remove("stroke");
            m.values_mut().for_each(quita_trazos);
        }
        Value::Array(a) => a.iter_mut().for_each(quita_trazos),
        _ => {}
    }
}

fn fixture(nombre: &str) -> Value {
    let ruta = format!("{}/../pegcraft-scene-ir/tests/fixtures/{nombre}", env!("CARGO_MANIFEST_DIR"));
    serde_json::from_str(&std::fs::read_to_string(&ruta).unwrap_or_else(|e| panic!("{ruta}: {e}"))).unwrap()
}

fn caso(nombre: &str, clase: Clase, json: Value) -> Caso {
    Caso { nombre: nombre.into(), json, clase, cpu: None, tolera_cpu: 0 }
}

fn caso_cpu(nombre: &str, clase: Clase, json: Value, nodos: usize, escena: bool) -> Caso {
    Caso { nombre: nombre.into(), json, clase, cpu: Some((nodos, escena)), tolera_cpu: 0 }
}

fn catalogo() -> Vec<Caso> {
    let g = "#808080";
    let mut v = vec![
        // ---- geometria alineada a la rejilla
        caso("rect_solido", Clase::Alineada, escena(64, 64, Some(g), vec![rect(8.0, 8.0, 32.0, 24.0, "#c83232")])),
        caso(
            "orden_de_capas",
            Clase::Alineada,
            escena(64, 64, Some(g), vec![rect(4.0, 4.0, 40.0, 40.0, "#ff0000"), rect(16.0, 16.0, 40.0, 40.0, "#00ff00"), rect(28.0, 8.0, 24.0, 24.0, "#0000ff")]),
        ),
        caso("fondo_translucido", Clase::Alineada, escena(64, 64, Some("#ff000080"), vec![rect(8.0, 8.0, 32.0, 32.0, "#0000ff"), rect(30.0, 30.0, 20.0, 20.0, "#00ff0080")])),
        caso("sin_fondo_translucido_encima", Clase::Alineada, escena(64, 64, None, vec![rect(8.0, 8.0, 32.0, 32.0, "#ff000080"), rect(24.0, 24.0, 32.0, 32.0, "#0000ff80")])),
        caso("traslacion_entera", Clase::Alineada, escena(64, 64, Some(g), vec![con(rect(0.0, 0.0, 20.0, 20.0, "#ffaa00"), "transform", json!([1, 0, 0, 1, 17, 23]))])),
        caso("escala_entera", Clase::Alineada, escena(64, 64, Some(g), vec![con(rect(0.0, 0.0, 10.0, 8.0, "#00aaff"), "transform", json!([3, 0, 0, 2, 5, 6]))])),
        caso("opacidad_de_forma", Clase::Alineada, escena(64, 64, Some(g), vec![con(rect(8.0, 8.0, 40.0, 40.0, "#ff0000"), "opacity", json!(0.5))])),
        caso(
            "opacidad_de_grupo_aislada",
            Clase::Alineada,
            escena(64, 64, Some(g), vec![con(grupo(vec![rect(8.0, 8.0, 30.0, 30.0, "#ff0000"), rect(20.0, 20.0, 30.0, 30.0, "#0000ff")]), "opacity", json!(0.5))]),
        ),
        caso(
            "grupos_anidados_con_transformacion",
            Clase::Alineada,
            escena(64, 64, Some(g), vec![con(grupo(vec![con(grupo(vec![rect(0.0, 0.0, 10.0, 10.0, "#ff00ff")]), "transform", json!([1, 0, 0, 1, 10, 10]))]), "transform", json!([2, 0, 0, 2, 4, 4]))]),
        ),
        caso("forma_con_relleno_y_trazo_entero", Clase::Alineada, escena(64, 64, Some(g), vec![con(rect(10.0, 10.0, 30.0, 30.0, "#ffffff"), "stroke", json!({ "paint": { "type": "solid", "color": "#000000" }, "width": 4.0 }))])),
        // ---- mezclas
        caso("multiply_sobre_fondo", Clase::Alineada, escena(64, 64, Some("#c8c8c8"), vec![con(rect(8.0, 8.0, 40.0, 40.0, "#ff8040"), "blend", json!("multiply"))])),
        caso("screen_sobre_fondo", Clase::Alineada, escena(64, 64, Some("#404040"), vec![con(rect(8.0, 8.0, 40.0, 40.0, "#ff8040"), "blend", json!("screen"))])),
        caso(
            "multiply_en_grupo_aislado_sobre_translucido",
            Clase::Alineada,
            escena(64, 64, Some(g), vec![grupo(vec![rect(8.0, 8.0, 30.0, 30.0, "#ff000080"), con(rect(20.0, 20.0, 30.0, 30.0, "#00ffff"), "blend", json!("multiply"))])]),
        ),
        caso(
            "screen_en_grupo_con_opacidad",
            Clase::Alineada,
            escena(64, 64, Some(g), vec![con(grupo(vec![rect(8.0, 8.0, 30.0, 30.0, "#880000"), con(rect(20.0, 20.0, 30.0, 30.0, "#008800"), "blend", json!("screen"))]), "opacity", json!(0.7))]),
        ),
        caso("add_con_fondo_opaco", Clase::Alineada, escena(64, 64, Some("#404040"), vec![con(rect(8.0, 8.0, 40.0, 40.0, "#c04020"), "blend", json!("add")), con(rect(30.0, 30.0, 30.0, 30.0, "#ffffff80"), "blend", json!("add"))])),
        caso("light_con_fondo_opaco", Clase::Alineada, escena(64, 64, Some("#306090"), vec![con(rect(8.0, 8.0, 40.0, 40.0, "#c08020"), "blend", json!("light"))])),
        // ---- mattes
        caso("matte_inside", Clase::Alineada, escena(64, 64, Some(g), vec![con(rect(0.0, 0.0, 64.0, 64.0, "#ff0000"), "mattes", json!([matte(rect(16.0, 16.0, 24.0, 24.0, "#000000"), "inside")]))])),
        caso("matte_outside", Clase::Alineada, escena(64, 64, Some(g), vec![con(rect(0.0, 0.0, 64.0, 64.0, "#ff0000"), "mattes", json!([matte(rect(16.0, 16.0, 24.0, 24.0, "#000000"), "outside")]))])),
        caso(
            "matte_de_grupo_con_opacidad",
            Clase::Alineada,
            escena(64, 64, Some(g), vec![con(grupo(vec![rect(0.0, 0.0, 40.0, 64.0, "#ff0000"), rect(24.0, 0.0, 40.0, 64.0, "#0000ff")]), "mattes", json!([matte(con(rect(10.0, 10.0, 40.0, 40.0, "#000000"), "opacity", json!(0.5)), "inside")]))]),
        ),
        caso(
            "mattes_en_cadena_y_anidados",
            Clase::Alineada,
            escena(
                64,
                64,
                Some(g),
                vec![con(
                    rect(0.0, 0.0, 64.0, 64.0, "#00ff00"),
                    "mattes",
                    json!([
                        matte(con(rect(4.0, 4.0, 50.0, 50.0, "#000000"), "mattes", json!([matte(rect(0.0, 0.0, 30.0, 64.0, "#000000"), "outside")])), "inside"),
                        matte(rect(40.0, 40.0, 10.0, 10.0, "#000000"), "outside")
                    ]),
                )],
            ),
        ),
        caso(
            "matte_con_transformacion_en_el_espacio_del_padre",
            Clase::Alineada,
            escena(64, 64, Some(g), vec![con(
                grupo(vec![con(rect(0.0, 0.0, 20.0, 20.0, "#ffaa00"), "mattes", json!([matte(rect(0.0, 0.0, 10.0, 20.0, "#000000"), "inside")]))]),
                "transform",
                json!([1, 0, 0, 1, 20, 20]),
            )]),
        ),
        caso("diez_grupos_anidados_con_opacidad_y_multiply", Clase::Mixta, {
            let mut n = rect(6.0, 6.0, 40.0, 40.0, "#d08040");
            for i in 0..10 {
                n = con(con(grupo(vec![rect(2.0 + i as f64, 2.0, 30.0, 30.0, "#3070c0"), n]), "opacity", json!(0.9)), "blend", json!(if i % 2 == 0 { "multiply" } else { "normal" }));
            }
            escena(64, 64, Some("#b0b0b0"), vec![n])
        }),
        // ---- antialias
        caso("elipse", Clase::Antialias, escena(64, 64, Some(g), vec![json!({ "type": "shape", "geometry": { "ellipse": { "cx": 32.0, "cy": 30.0, "rx": 22.5, "ry": 14.3 } }, "fill": { "paint": { "type": "solid", "color": "#2060c0" } } })])),
        caso("circulo_translucido_sobre_circulo", Clase::Antialias, escena(64, 64, Some(g), vec![circulo(26.0, 32.0, 18.0, "#ff0000"), circulo(40.0, 32.0, 18.0, "#0000ff80")])),
        caso("rect_redondeado", Clase::Antialias, escena(64, 64, Some(g), vec![json!({ "type": "shape", "geometry": { "rect": { "x": 6.0, "y": 8.0, "width": 50.0, "height": 40.0, "radius": 9.5 } }, "fill": { "paint": { "type": "solid", "color": "#30a050" } } })])),
        caso("ruta_con_curvas", Clase::Antialias, escena(64, 64, Some(g), vec![json!({ "type": "shape", "geometry": { "path": "M 8 50 C 8 4 56 4 56 50 Q 32 30 8 50 Z" }, "fill": { "paint": { "type": "solid", "color": "#c04080" } } })])),
        caso("rotacion", Clase::Antialias, escena(64, 64, Some(g), vec![con(rect(-15.0, -10.0, 30.0, 20.0, "#ffd000"), "transform", json!([0.8660254, 0.5, -0.5, 0.8660254, 32.0, 32.0]))])),
        caso(
            "evenodd_y_nonzero",
            Clase::Antialias,
            escena(
                96,
                48,
                Some(g),
                vec![
                    json!({ "type": "shape", "geometry": { "path": "M 4 4 L 44 4 L 44 44 L 4 44 Z M 14 14 L 34 14 L 34 34 L 14 34 Z" }, "fill": { "paint": { "type": "solid", "color": "#ffffff" }, "rule": "evenodd" } }),
                    json!({ "type": "shape", "transform": [1, 0, 0, 1, 48, 0], "geometry": { "path": "M 4 4 L 44 4 L 44 44 L 4 44 Z M 14 14 L 34 14 L 34 34 L 14 34 Z" }, "fill": { "paint": { "type": "solid", "color": "#ffffff" }, "rule": "nonzero" } }),
                ],
            ),
        ),
        caso(
            "trazos_cap_y_join",
            Clase::Antialias,
            escena(
                96,
                96,
                Some(g),
                ["butt", "round", "square"]
                    .iter()
                    .zip(["miter", "round", "bevel"])
                    .enumerate()
                    .map(|(i, (cap, join))| {
                        json!({ "type": "shape", "transform": [1, 0, 0, 1, 4.0 + 30.0 * i as f64, 8.0], "geometry": { "path": "M 2 2 L 22 12 L 2 22 L 2 60 L 22 80" },
                                "stroke": { "paint": { "type": "solid", "color": "#101010" }, "width": 6.5, "cap": cap, "join": join, "miter_limit": 3.0 } })
                    })
                    .collect(),
            ),
        ),
        caso("trazo_con_escala_no_uniforme", Clase::Antialias, escena(64, 64, Some(g), vec![json!({ "type": "shape", "transform": [2.0, 0, 0, 0.7, 6.0, 12.0], "geometry": { "ellipse": { "cx": 14.0, "cy": 20.0, "rx": 12.0, "ry": 16.0 } }, "stroke": { "paint": { "type": "solid", "color": "#ffffff" }, "width": 5.0 } })])),
        caso(
            "matte_con_curva",
            Clase::Antialias,
            escena(64, 64, Some(g), vec![con(rect(0.0, 0.0, 64.0, 64.0, "#ff8800"), "mattes", json!([matte(circulo(32.0, 32.0, 20.7, "#000000"), "inside")]))]),
        ),
        caso(
            "matte_outside_con_grupo_y_curvas",
            Clase::Antialias,
            escena(64, 64, Some(g), vec![con(
                grupo(vec![rect(0.0, 0.0, 64.0, 64.0, "#2040ff"), circulo(20.0, 20.0, 10.0, "#ffffff")]),
                "mattes",
                json!([matte(grupo(vec![circulo(32.0, 32.0, 14.4, "#000000"), circulo(44.0, 40.0, 9.3, "#000000")]), "outside")]),
            )]),
        ),
        // ---- degradados
        caso(
            "degradado_lineal",
            Clase::Degradado,
            escena(64, 64, Some(g), vec![forma_con_paint(json!({ "rect": { "x": 4.0, "y": 4.0, "width": 56.0, "height": 40.0 } }), lineal(56.0, 0.0, json!([{ "offset": 0.0, "color": "#ff0000" }, { "offset": 0.5, "color": "#00ff00" }, { "offset": 1.0, "color": "#0000ff" }])))]),
        ),
        caso(
            "degradado_lineal_con_alfa_y_extension_pad",
            Clase::Degradado,
            escena(64, 64, Some("#ffffff"), vec![forma_con_paint(
                json!({ "rect": { "x": 0.0, "y": 0.0, "width": 64.0, "height": 64.0 } }),
                json!({ "type": "linear", "x1": 16.0, "y1": 0.0, "x2": 48.0, "y2": 0.0, "stops": [{ "offset": 0.0, "color": "#00000000" }, { "offset": 1.0, "color": "#000000ff" }] }),
            )]),
        ),
        caso(
            "degradado_radial",
            Clase::Degradado,
            escena(64, 64, Some(g), vec![forma_con_paint(json!({ "ellipse": { "cx": 32.0, "cy": 32.0, "rx": 28.0, "ry": 28.0 } }), json!({ "type": "radial", "cx": 32.0, "cy": 32.0, "r": 28.0, "stops": [{ "offset": 0.0, "color": "#ffff00" }, { "offset": 0.6, "color": "#ff0000" }, { "offset": 1.0, "color": "#400040" }] }))]),
        ),
        caso(
            "degradado_en_espacio_local_rotado",
            Clase::Degradado,
            escena(64, 64, Some(g), vec![con(
                forma_con_paint(json!({ "rect": { "x": 0.0, "y": 0.0, "width": 40.0, "height": 24.0 } }), lineal(40.0, 0.0, json!([{ "offset": 0.0, "color": "#ffffff" }, { "offset": 1.0, "color": "#000000" }]))),
                "transform",
                json!([0.7071, 0.7071, -0.7071, 0.7071, 30.0, 6.0]),
            )]),
        ),
        caso(
            "trazo_con_degradado",
            Clase::Degradado,
            escena(64, 64, Some(g), vec![json!({ "type": "shape", "geometry": { "rect": { "x": 8.0, "y": 8.0, "width": 48.0, "height": 48.0 } }, "stroke": { "paint": lineal(48.0, 0.0, json!([{ "offset": 0.0, "color": "#ff0000" }, { "offset": 1.0, "color": "#0000ff" }])), "width": 6.0 } })]),
        ),
        // ---- lo que vello no dibuja: nodo en CPU (con politica de reserva)
        caso_cpu("blur_en_un_nodo", Clase::Antialias, escena(64, 64, Some(g), vec![rect(4.0, 4.0, 20.0, 20.0, "#ff0000"), con(rect(20.0, 20.0, 24.0, 24.0, "#ffffff"), "blur", json!(3.0)), circulo(48.0, 12.0, 8.0, "#0000ff")]), 1, false),
        caso_cpu(
            "blur_en_grupo_con_mattes_y_opacidad",
            Clase::Antialias,
            escena(64, 64, Some(g), vec![rect(0.0, 0.0, 64.0, 64.0, "#303030"), con(con(grupo(vec![rect(10.0, 10.0, 30.0, 30.0, "#ff8000"), circulo(40.0, 40.0, 12.0, "#00c0ff")]), "blur", json!(2.5)), "opacity", json!(0.8)), con(rect(0.0, 0.0, 64.0, 64.0, "#ffffff"), "mattes", json!([matte(rect(8.0, 8.0, 20.0, 20.0, "#000000"), "outside")]))]),
            1,
            false,
        ),
        caso_cpu(
            "blur_con_mezcla_multiply_en_gpu",
            Clase::Antialias,
            escena(64, 64, Some("#c0c0c0"), vec![con(con(rect(12.0, 12.0, 30.0, 30.0, "#4080ff"), "blur", json!(2.0)), "blend", json!("multiply"))]),
            1,
            false,
        ),
        caso_cpu(
            "blur_en_la_fuente_de_un_matte",
            Clase::Antialias,
            escena(64, 64, Some(g), vec![con(rect(0.0, 0.0, 64.0, 64.0, "#ff0000"), "mattes", json!([matte(con(circulo(32.0, 32.0, 14.0, "#000000"), "blur", json!(3.0)), "inside")]))]),
            1,
            false,
        ),
        caso_cpu(
            "divide_en_un_grupo_pasa_el_grupo_a_cpu",
            Clase::Antialias,
            escena(64, 64, Some(g), vec![rect(0.0, 0.0, 64.0, 24.0, "#202020"), grupo(vec![rect(8.0, 8.0, 40.0, 40.0, "#ff8000"), con(rect(20.0, 20.0, 40.0, 40.0, "#808080"), "blend", json!("divide"))]), circulo(50.0, 50.0, 9.0, "#00ff00")]),
            1,
            false,
        ),
        caso_cpu(
            "add_en_grupo_translucido_pasa_el_grupo_a_cpu",
            Clase::Antialias,
            escena(64, 64, Some(g), vec![grupo(vec![rect(8.0, 8.0, 30.0, 30.0, "#ff000080"), con(rect(20.0, 20.0, 30.0, 30.0, "#00ff0080"), "blend", json!("add"))])]),
            1,
            false,
        ),
        caso_cpu("divide_en_el_nivel_superior_pasa_toda_la_escena", Clase::Cpu, escena(64, 64, Some(g), vec![rect(8.0, 8.0, 40.0, 40.0, "#ff8000"), con(rect(20.0, 20.0, 40.0, 40.0, "#808080"), "blend", json!("divide"))]), 0, true),
        caso_cpu("add_con_fondo_transparente_pasa_toda_la_escena", Clase::Cpu, escena(64, 64, None, vec![rect(8.0, 8.0, 30.0, 30.0, "#ff000080"), con(rect(20.0, 20.0, 30.0, 30.0, "#00ff0080"), "blend", json!("add"))]), 0, true),
        // ---- imagenes (scene_ir 1.2): vello no filtra por promedio de area exacto (BMP02), asi que cada nodo `image` pasa a CPU por nodo y
        // se incrusta; lo que se mide aqui es esa incrustacion (premultiplicado, mezcla, mattes, capas de vello alrededor) contra la CPU
        caso_cpu("imagen_alineada_entera", Clase::Alineada, escena12(64, 64, Some(g), vec![imagen(2, 2, &CUADRANTES, [16.0, 0.0, 0.0, 16.0, 8.0, 8.0])]), 1, false),
        caso_cpu("imagen_con_borde_fraccionario", Clase::Antialias, escena12(64, 64, Some(g), vec![imagen(2, 2, &CUADRANTES, [7.3, 0.0, 0.0, 6.1, 3.4, 5.9])]), 1, false),
        caso_cpu("imagen_con_opacidad", Clase::Antialias, escena12(64, 64, Some(g), vec![con(imagen(2, 2, &CUADRANTES, [16.0, 0.0, 0.0, 16.0, 8.0, 8.0]), "opacity", json!(0.4))]), 1, false),
        caso_cpu("imagen_tablero_reducido_a_la_mitad", Clase::Antialias, escena12(64, 64, Some(g), vec![imagen(16, 16, &tablero(16), [0.5, 0.0, 0.0, 0.5, 10.0, 10.0])]), 1, false),
        caso_cpu("imagen_girada", Clase::Antialias, escena12(64, 64, Some(g), vec![imagen(2, 2, &CUADRANTES, [11.0, 11.0, -11.0, 11.0, 32.0, 6.0])]), 1, false),
        caso_cpu("imagen_volteada_horizontal", Clase::Alineada, escena12(64, 64, Some(g), vec![imagen(2, 2, &CUADRANTES, [-16.0, 0.0, 0.0, 16.0, 48.0, 8.0])]), 1, false),
        caso_cpu("imagen_sobre_fondo_translucido", Clase::Antialias, escena12(64, 64, Some("#ff000080"), vec![con(imagen(2, 2, &CUADRANTES, [10.0, 0.0, 0.0, 10.0, 12.0, 12.0]), "opacity", json!(0.5))]), 1, false),
        caso_cpu(
            "imagen_entre_formas_de_vello_en_un_grupo",
            Clase::Antialias,
            escena12(64, 64, Some(g), vec![grupo(vec![rect(4.0, 4.0, 40.0, 40.0, "#ff0000"), imagen(2, 2, &CUADRANTES, [12.0, 0.0, 0.0, 12.0, 20.0, 20.0]), circulo(40.0, 40.0, 10.0, "#0000ffc0")])]),
            1,
            false,
        ),
        caso_cpu(
            "imagen_con_mezcla_multiply",
            Clase::Antialias,
            escena12(64, 64, Some(g), vec![rect(4.0, 4.0, 40.0, 40.0, "#ffff00"), con(imagen(2, 2, &CUADRANTES, [14.0, 0.0, 0.0, 14.0, 20.0, 20.0]), "blend", json!("multiply"))]),
            1,
            false,
        ),
        caso_cpu(
            "imagen_recortada_por_un_matte",
            Clase::Antialias,
            escena12(64, 64, Some(g), vec![con(imagen(2, 2, &CUADRANTES, [24.0, 0.0, 0.0, 24.0, 8.0, 8.0]), "mattes", json!([matte(circulo(32.0, 32.0, 14.0, "#000000"), "inside")]))]),
            1,
            false,
        ),
        caso_cpu(
            "imagen_como_fuente_de_un_matte",
            Clase::Antialias,
            escena12(64, 64, Some(g), vec![con(rect(0.0, 0.0, 64.0, 64.0, "#ff0000"), "mattes", json!([matte(imagen(2, 2, &CUADRANTES, [16.0, 0.0, 0.0, 16.0, 16.0, 16.0]), "inside")]))]),
            1,
            false,
        ),
        // ---- fixtures del crate CPU
        caso("fixture_minimo", Clase::Antialias, fixture("minimo.json")),
    ];
    // el fixture completo usa de todo (incluidos blur y mezclas): su parte soportada va en GPU y el resto cae al respaldo
    let mut c = fixture("completo.json");
    solo_soportado(&mut c);
    v.push(caso("fixture_completo_sin_blur_ni_mezclas_cpu", Clase::Degradado, c));
    for i in 1..=4 {
        let nombre = format!("degradados/GRF0{i}.json");
        if std::path::Path::new(&format!("{}/../pegcraft-scene-ir/tests/fixtures/{nombre}", env!("CARGO_MANIFEST_DIR"))).exists() {
            v.push(caso(&format!("fixture_{}", nombre.replace('/', "_")), Clase::Degradado, fixture(&nombre)));
        }
    }
    // generador sintetico del crate CPU, restringido a lo que vello dibuja (sin desenfoque ni mezclas aditivas / divide)
    for (formas, semilla, w, h) in [(120usize, 1u64, 256u32, 144u32), (300, 2, 320, 180), (800, 3, 640, 360)] {
        let mut s: Value = serde_json::from_str(&ir::sintetica::escena_sintetica(formas, semilla, w, h)).unwrap();
        solo_soportado(&mut s);
        v.push(caso(&format!("sintetica_{formas}_formas_semilla_{semilla}_sin_cpu"), Clase::Mixta, s.clone()));
        let mut sin_grad = s.clone();
        solo_solidos(&mut sin_grad);
        v.push(caso(&format!("sintetica_{formas}_formas_semilla_{semilla}_sin_degradados"), Clase::Mixta, sin_grad));
        quita_trazos(&mut s);
        v.push(caso(&format!("sintetica_{formas}_formas_semilla_{semilla}_sin_trazos"), Clase::Mixta, s));
    }
    v
}

// ---------------------------------------------------------------- pruebas

fn corre(ctx: &'static Mutex<Contexto>, casos: Vec<Caso>, etiqueta: &str) {
    let mut fallos = Vec::new();
    eprintln!("\n[{etiqueta}] {:<62} {:>9} {:>5} {:>5} {:>5} {:>5} {:>7} {:>7} {:>7}", "caso", "interior", "int", "borde", "bmax", "bp99", "bmedia", "b>8", "nodos");
    for c in casos {
        // `parse` valida y decodifica las fuentes de los nodos `image`
        let escena: ir::Scene = ir::parse(&c.json.to_string()).unwrap_or_else(|e| panic!("{}: {e}", c.nombre));
        let cpu = ir::render(&escena).unwrap();
        let salida = renderizar(&mut ctx.lock().unwrap(), &escena, Politica::FallbackCpu).unwrap_or_else(|e| panic!("{}: {e}", c.nombre));
        let i = &salida.informe;
        let m = medir(&cpu, &salida.imagen);
        eprintln!(
            "[{etiqueta}] {:<62} {:>9} {:>5} {:>5} {:>5} {:>5} {:>7.3} {:>7.4} gpu={} cpu={}{} int@{:?}",
            c.nombre, m.interior_n, m.interior_max, m.borde_n, m.borde_max, m.borde_p99, m.borde_media, m.borde_frac_gt8, i.nodos_gpu, i.nodos_cpu, if i.escena_cpu { " ESCENA" } else { "" }, m.interior_pos
        );
        let (ti, tb, tp, tm) = c.clase.tol();
        if m.borde_media > tm {
            fallos.push(format!("{}: borde media {:.3} > {tm}", c.nombre, m.borde_media));
        }
        if m.interior_max > ti {
            fallos.push(format!("{}: interior {} > {ti}", c.nombre, m.interior_max));
        }
        if m.borde_max > tb {
            fallos.push(format!("{}: borde max {} > {tb}", c.nombre, m.borde_max));
        }
        if m.borde_p99 > tp {
            fallos.push(format!("{}: borde p99 {} > {tp}", c.nombre, m.borde_p99));
        }
        match c.cpu {
            None => {
                if i.nodos_cpu > c.tolera_cpu || i.escena_cpu {
                    fallos.push(format!("{}: se esperaba la escena en vello (hasta {} nodo(s) en CPU) y hubo {} (escena_cpu={})", c.nombre, c.tolera_cpu, i.nodos_cpu, i.escena_cpu));
                }
                if i.nodos_cpu != i.avisos.len() {
                    fallos.push(format!("{}: {} nodo(s) en CPU y {} aviso(s)", c.nombre, i.nodos_cpu, i.avisos.len()));
                }
            }
            Some((n, e)) => {
                if i.nodos_cpu != n || i.escena_cpu != e {
                    fallos.push(format!("{}: se esperaban {n} nodo(s) en CPU (escena_cpu={e}) y hubo {} (escena_cpu={})", c.nombre, i.nodos_cpu, i.escena_cpu));
                }
                if i.avisos.is_empty() {
                    fallos.push(format!("{}: el respaldo en CPU no dejo avisos", c.nombre));
                }
            }
        }
    }
    assert!(fallos.is_empty(), "{} fallo(s) de paridad:\n{}", fallos.len(), fallos.join("\n"));
}

#[test]
fn paridad_gpu_cpu_del_catalogo() {
    let Some(ctx) = gpu() else { return };
    corre(ctx, catalogo(), "gpu");
}

#[test]
fn paridad_con_las_etapas_de_vello_en_cpu() {
    let Some(ctx) = vello_cpu() else { return };
    // solo escenas completamente en vello: las etapas en CPU de vello no cambian la semantica
    let casos = catalogo().into_iter().filter(|c| c.cpu.is_none() && !c.nombre.starts_with("sintetica_8")).collect();
    corre(ctx, casos, "vello-etapas-cpu");
}

/// Sin la deteccion de memoria agotada, vello dejaba la textura ENTERA en blanco y sin error con esta escena (medido en la RTX 5060 Ti).
/// La politica estricta debe dar un error que nombre el nodo; en otro adaptador con mas margen puede que no falle y entonces se acepta la imagen.
#[test]
fn una_escena_que_agota_la_memoria_de_vello_nunca_sale_en_blanco() {
    let Some(ctx) = gpu() else { return };
    let mut g: Value = serde_json::from_str(&ir::sintetica::escena_sintetica(5000, 11, 1920, 1080)).unwrap();
    solo_soportado(&mut g);
    let e: ir::Scene = serde_json::from_value(g).unwrap();
    match renderizar(&mut ctx.lock().unwrap(), &e, Politica::Estricta) {
        Err(Error::NoSoportado(v)) => {
            eprintln!("estricta: error explicito, {} nodo(s): {}", v.len(), v[0]);
            assert!(v.iter().all(|a| a.motivo.contains("memoria dinamica") && a.ruta.starts_with("layers[")));
        }
        Ok(s) => {
            eprintln!("este adaptador no agota la memoria de vello con esta escena (nodos en CPU: {})", s.informe.nodos_cpu);
            let alfa_total: u64 = s.imagen.data.chunks_exact(4).map(|p| p[3] as u64).sum();
            assert!(alfa_total > 0, "la imagen salio entera transparente sin error");
        }
        Err(e) => panic!("error inesperado: {e}"),
    }
}

#[test]
fn escena_grande_sin_cpu_coincide() {
    let Some(ctx) = gpu() else { return };
    let mut s: Value = serde_json::from_str(&ir::sintetica::escena_sintetica(2000, 7, 1280, 720)).unwrap();
    solo_soportado(&mut s);
    let mut g: Value = serde_json::from_str(&ir::sintetica::escena_sintetica(5000, 11, 1920, 1080)).unwrap();
    solo_soportado(&mut g);
    // la de 5 000 formas agota la pila de mezclas de vello en 2 nodos del nivel superior (medido): esos pasan a CPU y se avisa; el resto, en vello
    let grande = Caso { tolera_cpu: 8, ..caso("sintetica_5000_formas_1920x1080_sin_cpu", Clase::Mixta, g) };
    corre(ctx, vec![caso("sintetica_2000_formas_1280x720_sin_cpu", Clase::Mixta, s), grande], "gpu");
}

#[test]
fn desenfoques_en_una_escena_grande_pasan_a_cpu_por_nodo() {
    let Some(ctx) = gpu() else { return };
    let mut v: Value = serde_json::from_str(&ir::sintetica::escena_sintetica(400, 5, 640, 360)).unwrap();
    quita_mezclas_cpu(&mut v);
    let e: ir::Scene = serde_json::from_value(v).unwrap();
    let cpu = ir::render(&e).unwrap();
    let s = renderizar(&mut ctx.lock().unwrap(), &e, Politica::FallbackCpu).unwrap();
    let (ti, tb, tp, tm) = Clase::Mixta.tol();
    let m = medir(&cpu, &s.imagen);
    eprintln!("400 formas con desenfoque: gpu={} cpu={} avisos={} interior {} borde max {} p99 {} media {:.3}", s.informe.nodos_gpu, s.informe.nodos_cpu, s.informe.avisos.len(), m.interior_max, m.borde_max, m.borde_p99, m.borde_media);
    assert!(s.informe.nodos_cpu > 0 && !s.informe.escena_cpu, "se esperaban nodos con desenfoque en CPU y el resto en vello");
    assert_eq!(s.informe.avisos.len(), s.informe.nodos_cpu, "cada nodo en CPU debe dejar su aviso");
    assert!(s.informe.nodos_gpu > s.informe.nodos_cpu);
    assert!(m.interior_max <= ti && m.borde_max <= tb && m.borde_p99 <= tp && m.borde_media <= tm, "fuera de tolerancia: {m:?}");
}

/// 3 000 formas a 1080p con ~130 desenfoques en CPU (35 M px de imagenes): sin el limite de pixeles de imagen por pasada vello dejaba un hueco
/// transparente (45 000 px) donde faltaba una imagen, sin ningun aviso.
#[test]
fn muchos_nodos_en_cpu_a_1080p_no_pierden_imagenes() {
    let Some(ctx) = gpu() else { return };
    let mut v: Value = serde_json::from_str(&ir::sintetica::escena_sintetica(3000, 7, 1920, 1080)).unwrap();
    quita_mezclas_cpu(&mut v);
    let e: ir::Scene = serde_json::from_value(v).unwrap();
    let cpu = ir::render(&e).unwrap();
    let s = renderizar(&mut ctx.lock().unwrap(), &e, Politica::FallbackCpu).unwrap();
    let m = medir(&cpu, &s.imagen);
    let transparentes = s.imagen.data.chunks_exact(4).filter(|p| p[3] == 0).count();
    eprintln!("3000 formas con desenfoque a 1080p: gpu={} cpu={} lotes={} px_cpu={} transparentes={transparentes} interior {} borde max {} p99 {} media {:.3}", s.informe.nodos_gpu, s.informe.nodos_cpu, s.informe.lotes, s.informe.px_cpu, m.interior_max, m.borde_max, m.borde_p99, m.borde_media);
    assert_eq!(transparentes, 0, "el fondo es opaco: no puede quedar ningun pixel transparente");
    let (ti, tb, tp, tm) = Clase::Mixta.tol();
    assert!(s.informe.nodos_cpu > 0 && !s.informe.escena_cpu && s.informe.avisos.len() == s.informe.nodos_cpu);
    assert!(m.interior_max <= ti && m.borde_max <= tb && m.borde_p99 <= tp && m.borde_media <= tm, "fuera de tolerancia: {m:?}");
}

#[test]
fn la_politica_estricta_rechaza_lo_que_vello_no_dibuja() {
    let Some(ctx) = gpu() else { return };
    let g = "#808080";
    let rechazadas = [
        ("blur", escena(32, 32, Some(g), vec![con(rect(4.0, 4.0, 16.0, 16.0, "#ff0000"), "blur", json!(2.0))]), "layers[0]", "desenfoque"),
        ("divide", escena(32, 32, Some(g), vec![con(rect(4.0, 4.0, 16.0, 16.0, "#ff0000"), "blend", json!("divide"))]), "layers[0]", "Divide"),
        ("add sin fondo opaco", escena(32, 32, None, vec![con(rect(4.0, 4.0, 16.0, 16.0, "#ff0000"), "blend", json!("add"))]), "layers[0]", "Add"),
        ("imagen", escena12(32, 32, Some(g), vec![imagen(2, 2, &CUADRANTES, [8.0, 0.0, 0.0, 8.0, 4.0, 4.0])]), "layers[0]", "promedio de area"),
        ("imagen anidada", escena12(32, 32, Some(g), vec![grupo(vec![rect(1.0, 1.0, 4.0, 4.0, "#ffffff"), imagen(2, 2, &CUADRANTES, [8.0, 0.0, 0.0, 8.0, 4.0, 4.0])])]), "layers[0].children[1]", "promedio de area"),
        ("imagen como fuente de matte", escena12(32, 32, Some(g), vec![con(rect(0.0, 0.0, 32.0, 32.0, "#ff0000"), "mattes", json!([matte(imagen(2, 2, &CUADRANTES, [8.0, 0.0, 0.0, 8.0, 4.0, 4.0]), "inside")]))]), "layers[0].mattes[0].source", "promedio de area"),
        ("blur anidado",escena(32, 32, Some(g), vec![grupo(vec![rect(1.0, 1.0, 4.0, 4.0, "#ffffff"), con(rect(4.0, 4.0, 16.0, 16.0, "#ff0000"), "blur", json!(2.0))])]), "layers[0].children[1]", "desenfoque"),
    ];
    for (nombre, j, ruta, motivo) in rechazadas {
        let e = ir::parse(&j.to_string()).unwrap();
        match renderizar(&mut ctx.lock().unwrap(), &e, Politica::Estricta) {
            Err(Error::NoSoportado(v)) => {
                assert!(v.iter().any(|a| a.ruta == ruta && a.motivo.contains(motivo)), "{nombre}: avisos inesperados {v:?}");
            }
            Err(e) => panic!("{nombre}: error distinto del esperado: {e}"),
            Ok(_) => panic!("{nombre}: la politica estricta devolvio una imagen en vez de un error"),
        }
    }
}

#[test]
fn la_politica_estricta_acepta_lo_que_vello_dibuja() {
    let Some(ctx) = gpu() else { return };
    let e = ir::parse(&escena(32, 32, Some("#808080"), vec![con(rect(4.0, 4.0, 16.0, 16.0, "#ff0000"), "blend", json!("add")), con(circulo(16.0, 16.0, 8.0, "#00ff00"), "blend", json!("multiply"))]).to_string()).unwrap();
    let s = renderizar(&mut ctx.lock().unwrap(), &e, Politica::Estricta).expect("add con fondo opaco y multiply se dibujan en vello");
    assert_eq!((s.informe.nodos_cpu, s.informe.escena_cpu, s.informe.avisos.len()), (0, false, 0));
}

#[test]
fn un_documento_invalido_es_error_y_no_imagen() {
    let Some(ctx) = gpu() else { return };
    let r = pegcraft_gpu::renderizar_json(&mut ctx.lock().unwrap(), r##"{"scene_ir":1,"canvas":{"width":8,"height":8},"layers":[{"type":"shape","opacity":2,"geometry":{"rect":{"x":0,"y":0,"width":1,"height":1}}}]}"##, Politica::FallbackCpu);
    assert!(matches!(r, Err(Error::Invalida(m)) if m.contains("opacity")));
}

/// Error de cobertura de cada motor contra la cobertura geometrica exacta. Un rectangulo blanco sobre negro cuyos bordes caen a fracciones
/// conocidas de pixel: en una columna o fila de borde (lejos de las esquinas) la cobertura exacta es la fraccion cubierta.
#[test]
fn el_error_de_cobertura_de_cada_motor_contra_la_geometria_exacta() {
    let Some(ctx) = gpu() else { return };
    let (x0, y0, x1, y1) = (10.25, 8.5, 40.625, 30.8125);
    let e = ir::parse(&escena(48, 40, Some("#000000"), vec![rect(x0, y0, x1 - x0, y1 - y0, "#ffffff")]).to_string()).unwrap();
    let cpu = ir::render(&e).unwrap();
    let g = renderizar(&mut ctx.lock().unwrap(), &e, Politica::Estricta).unwrap().imagen;
    let esperado = [("izquierdo", 255.0 * (1.0 - (x0 - 10.0))), ("derecho", 255.0 * (x1 - 40.0)), ("superior", 255.0 * (1.0 - (y0 - 8.0))), ("inferior", 255.0 * (y1 - 30.0))];
    let mut peor = [0i32; 2];
    for (k, (borde, exacto)) in esperado.iter().enumerate() {
        let muestras: Vec<(u32, u32)> = if k < 2 { (14..24).map(|y| (if k == 0 { 10 } else { 40 }, y)).collect() } else { (16..32).map(|x| (x, if k == 2 { 8 } else { 30 })).collect() };
        let mut fila = [0i32; 2];
        for (m, img) in [&cpu, &g].into_iter().enumerate() {
            fila[m] = muestras.iter().map(|&(x, y)| (img.pixel(x, y)[0] as f64 - exacto).abs().round() as i32).max().unwrap();
            peor[m] = peor[m].max(fila[m]);
        }
        eprintln!("borde {borde:<9} cobertura exacta {exacto:>6.1}  error CPU {:>2}  error GPU {:>2}", fila[0], fila[1]);
    }
    assert!(peor[1] <= 12, "vello: error de cobertura {} > 12", peor[1]);
    assert!(peor[0] <= 40, "tiny-skia: error de cobertura {} > 40", peor[0]);

    // area de una elipse: la suma del alfa es pi*rx*ry si la cobertura se conserva en el total
    let e = ir::parse(&escena(64, 64, None, vec![json!({ "type": "shape", "geometry": { "ellipse": { "cx": 32.3, "cy": 31.7, "rx": 21.4, "ry": 13.9 } }, "fill": { "paint": { "type": "solid", "color": "#ffffff" } } })]).to_string()).unwrap();
    let area = |img: &ir::Image| img.data.chunks_exact(4).map(|p| p[3] as f64).sum::<f64>() / 255.0;
    let exacta = std::f64::consts::PI * 21.4 * 13.9;
    let (a_cpu, a_gpu) = (area(&ir::render(&e).unwrap()), area(&renderizar(&mut ctx.lock().unwrap(), &e, Politica::Estricta).unwrap().imagen));
    eprintln!("area de la elipse: exacta {exacta:.2}, CPU {a_cpu:.2} ({:+.3} %), GPU {a_gpu:.2} ({:+.3} %)", (a_cpu / exacta - 1.0) * 100.0, (a_gpu / exacta - 1.0) * 100.0);
    assert!((a_gpu - exacta).abs() / exacta < 0.015 && (a_cpu - exacta).abs() / exacta < 0.015);
}

/// Una fuente `path` (PNG) se lee junto al documento con `renderizar_json_en`, sale igual que en la CPU y sin carpeta base es un error.
/// El alfa del PNG no se lee (BMP02): el pixel transparente del archivo se dibuja opaco.
#[test]
fn una_imagen_con_ruta_png_se_resuelve_junto_al_documento() {
    let Some(ctx) = gpu() else { return };
    let dir = std::path::PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("paridad_png_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let rgba: Vec<u8> = [[255u8, 0, 0, 255], [0, 255, 0, 0], [0, 0, 255, 255], [255, 255, 0, 255]].concat();
    {
        let f = std::fs::File::create(dir.join("cuadrantes.png")).unwrap();
        let mut enc = png::Encoder::new(std::io::BufWriter::new(f), 2, 2);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        enc.write_header().unwrap().write_image_data(&rgba).unwrap();
    }
    let doc = escena12(64, 64, Some("#808080"), vec![json!({ "type": "image", "source": { "path": "cuadrantes.png" }, "transform": [16, 0, 0, 16, 8, 8] })]).to_string();
    let sin_base = pegcraft_gpu::renderizar_json(&mut ctx.lock().unwrap(), &doc, Politica::FallbackCpu);
    assert!(matches!(sin_base, Err(Error::Invalida(_))), "una fuente path sin carpeta base debe ser un error");
    let g = pegcraft_gpu::renderizar_json_en(&mut ctx.lock().unwrap(), &doc, Some(&dir), Politica::FallbackCpu).expect("el PNG junto al documento se lee");
    let cpu = ir::render_json_en(&doc, ir::Motor::Rapido, Some(&dir)).unwrap();
    let m = medir(&cpu, &g.imagen);
    assert_eq!((g.informe.nodos_cpu, g.informe.escena_cpu), (1, false));
    assert!(m.interior_max <= 1 && m.borde_max <= 1, "la imagen debe salir igual que en la CPU: {m:?}");
    // el cuadrante verde (arriba a la derecha) tenia alfa 0 en el archivo y sale opaco
    let p = &g.imagen.data[((12 * 64 + 32) * 4)..((12 * 64 + 32) * 4 + 4)];
    assert_eq!(p, [0, 255, 0, 255], "el alfa del PNG no se lee: el texel se dibuja opaco");
    let _ = std::fs::remove_dir_all(&dir);
}

/// LN01: un trazo con `profile: "line"` no se dibuja con vello (cobertura de area, sin el nucleo gaussiano): estricta lo nombra y el fallback lo rasteriza en CPU igual que la CPU.
#[test]
fn el_trazo_con_perfil_de_linea_pasa_a_cpu() {
    let Some(ctx) = gpu() else { return };
    let doc = json!({ "scene_ir": 1.3, "canvas": { "width": 64, "height": 64, "background": "#ffffff" }, "layers": [
        { "type": "shape", "geometry": { "path": "M 6 20.3 L 58 41.7" },
          "stroke": { "paint": { "type": "solid", "color": "#000000" }, "width": 1.7, "profile": "line" } } ] })
    .to_string();
    let estricta = pegcraft_gpu::renderizar_json(&mut ctx.lock().unwrap(), &doc, Politica::Estricta);
    match estricta {
        Err(Error::NoSoportado(v)) => assert!(v.iter().any(|a| a.motivo.contains("perfil de linea")), "{v:?}"),
        otro => panic!("se esperaba NoSoportado con el perfil de linea, hubo {:?}", otro.map(|s| s.informe)),
    }
    let g = pegcraft_gpu::renderizar_json(&mut ctx.lock().unwrap(), &doc, Politica::FallbackCpu).unwrap();
    let cpu = ir::render_json(&doc).unwrap();
    assert_eq!(g.informe.nodos_cpu, 1);
    let m = medir(&cpu, &g.imagen);
    assert!(m.interior_max <= 1 && m.borde_max <= 1, "el trazo debe salir igual que en la CPU: {m:?}");
}
