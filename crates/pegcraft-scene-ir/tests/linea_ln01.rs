//! Regla LN01: perfil transversal de una linea (`stroke.profile = "line"`).
//!
//! Procedencia: regla LN01, Sala A, medida en Harmony sobre escenas sinteticas. Los casos (`fixtures/ln01_casos.json`) traen el trazo en
//! unidades de dibujo, la escala total, el centro medido y el alfa por pixel medido. Aqui se arma cada caso como un `scene_ir` (un
//! trazo recto, `px = 960 + 0,288 * escala * x`, `py = 540 - 0,288 * escala * y`) y se compara el alfa del motor con el medido.
//!
//! Tolerancias de la regla: por caso `max |alfa - esperado| <= 0,06`; mediana de esos maximos `<= 0,02`.

use pegcraft_scene_ir::{parse, render_con, Image, Motor};
use serde_json::{json, Value};

const K_PX_POR_U: f64 = 0.288;
const TOL_MAX: f64 = 0.06;
const TOL_MEDIANA: f64 = 0.02;

fn casos() -> Vec<Value> {
    let t = include_str!("fixtures/ln01_casos.json");
    serde_json::from_str::<Value>(t).unwrap()["casos_perfil"].as_array().unwrap().clone()
}

/// `scene_ir` de un caso: ancho local tal que el ancho en px sea `ancho_px`; `perfil` = "line" | "area".
fn escena_del_caso(k: &Value, ancho_px: f64, perfil: &str) -> String {
    let s = k["escala_total"].as_f64().unwrap();
    let p = k["trazo"]["puntos_u"].as_array().unwrap();
    let (a, b) = (p[0].as_array().unwrap(), p[1].as_array().unwrap());
    let (mut ax, mut ay, mut bx, mut by) = (a[0].as_f64().unwrap(), a[1].as_f64().unwrap(), b[0].as_f64().unwrap(), b[1].as_f64().unwrap());
    // el centro de la linea es el MEDIDO (la regla mide el perfil, no el desvio de colocacion de unas centesimas de px de cada caso)
    let c = k["centro_medido_px"].as_f64().unwrap();
    if k["angulo_grados"].as_f64().unwrap() == 90.0 {
        (ax, bx) = ((c - 960.0) / (K_PX_POR_U * s), (c - 960.0) / (K_PX_POR_U * s));
    } else {
        (ay, by) = ((540.0 - c) / (K_PX_POR_U * s), (540.0 - c) / (K_PX_POR_U * s));
    }
    let d = format!("M {ax} {ay} L {bx} {by}");
    json!({ "scene_ir": 1.3, "canvas": { "width": 1920, "height": 1080 }, "layers": [
        { "type": "shape", "transform": [K_PX_POR_U * s, 0, 0, -K_PX_POR_U * s, 960, 540], "geometry": { "path": d },
          "stroke": { "paint": { "type": "solid", "color": "#000000" }, "width": ancho_px / (K_PX_POR_U * s), "cap": "butt", "profile": perfil } } ] })
    .to_string()
}

/// Alfa (0..1) de los pixeles `primero..primero+n` a traves de la linea, en la mitad de su longitud.
fn perfil_medido(img: &Image, k: &Value, n: usize) -> Vec<f64> {
    let s = k["escala_total"].as_f64().unwrap();
    let p = k["trazo"]["puntos_u"].as_array().unwrap();
    let (a, b) = (p[0].as_array().unwrap(), p[1].as_array().unwrap());
    let vertical = k["angulo_grados"].as_f64().unwrap() == 90.0;
    let primero = k["alfa_esperado"]["primer_indice_px"].as_i64().unwrap();
    // posicion a lo largo de la linea: el punto medio, en px
    let (mx, my) = ((a[0].as_f64().unwrap() + b[0].as_f64().unwrap()) / 2.0, (a[1].as_f64().unwrap() + b[1].as_f64().unwrap()) / 2.0);
    let (px, py) = (960.0 + K_PX_POR_U * s * mx, 540.0 - K_PX_POR_U * s * my);
    (0..n as i64)
        .map(|i| {
            let (x, y) = if vertical { (primero + i, py.floor() as i64) } else { (px.floor() as i64, primero + i) };
            img.pixel_premul(x as u32, y as u32)[3] as f64 / 255.0
        })
        .collect()
}

/// Residuos por caso (maximo de |alfa - esperado|) con el perfil y el criterio de ancho dados.
fn residuos(perfil: &str, motor: Motor, ancho_de_la_ley: bool) -> Vec<(String, f64)> {
    casos()
        .iter()
        .map(|k| {
            let w = if ancho_de_la_ley {
                k["ancho_ley_px"].as_f64().unwrap()
            } else {
                0.576 * k["grosor_t"].as_f64().unwrap() * k["escala_total"].as_f64().unwrap()
            };
            let sc = parse(&escena_del_caso(k, w, perfil)).unwrap();
            let img = render_con(&sc, motor).unwrap();
            let esperado: Vec<f64> = k["alfa_esperado"]["valores"].as_array().unwrap().iter().map(|v| v.as_f64().unwrap()).collect();
            let medido = perfil_medido(&img, k, esperado.len());
            let e = medido.iter().zip(&esperado).map(|(m, x)| (m - x).abs()).fold(0.0, f64::max);
            (k["id"].as_str().unwrap().to_string(), e)
        })
        .collect()
}

fn mediana(v: &[(String, f64)]) -> f64 {
    let mut e: Vec<f64> = v.iter().map(|x| x.1).collect();
    e.sort_by(|a, b| a.partial_cmp(b).unwrap());
    e[e.len() / 2]
}

#[test]
fn hay_38_casos() {
    assert_eq!(casos().len(), 38);
}

#[test]
fn el_perfil_de_linea_reproduce_el_alfa_medido_de_cada_caso() {
    let r = residuos("line", Motor::Rapido, true);
    let peor = r.iter().cloned().fold(("".to_string(), 0.0), |a, b| if b.1 > a.1 { b } else { a });
    eprintln!("{} casos: residuo max {:.4} ({}) mediana {:.4}", r.len(), peor.1, peor.0, mediana(&r));
    for (id, e) in &r {
        assert!(*e <= TOL_MAX, "caso {id}: residuo {e:.4} > {TOL_MAX}");
    }
    assert!(mediana(&r) <= TOL_MEDIANA, "mediana {:.4} > {TOL_MEDIANA}", mediana(&r));
}

#[test]
fn el_perfil_area_de_hoy_no_cumple_la_regla() {
    // el motor de hoy (cobertura cuantizada en cuartos, sin suavizado) queda lejos de la regla: la prueba de arriba no es trivial
    let r = residuos("area", Motor::Rapido, true);
    assert!(r.iter().any(|(_, e)| *e > TOL_MAX), "el perfil area deberia fallar la tolerancia");
}

#[test]
fn el_ancho_nominal_sin_la_constante_de_las_verticales_cae_en_tolerancia() {
    // el +0,047 px de las verticales es de Harmony y no esta en el motor: con el ancho nominal 0,576 t s las verticales siguen dentro de la tolerancia
    let r = residuos("line", Motor::Rapido, false);
    for (id, e) in &r {
        assert!(*e <= TOL_MAX, "caso {id} con ancho nominal: residuo {e:.4} > {TOL_MAX}");
    }
}

#[test]
fn la_ruta_lenta_y_la_rapida_dan_lo_mismo() {
    for k in casos().iter().step_by(3) {
        let sc = parse(&escena_del_caso(k, k["ancho_ley_px"].as_f64().unwrap(), "line")).unwrap();
        let (a, b) = (render_con(&sc, Motor::Lento).unwrap(), render_con(&sc, Motor::Rapido).unwrap());
        assert!(a.data == b.data, "caso {}: la ruta lenta y la rapida difieren", k["id"]);
    }
}

#[test]
fn el_sigma_es_fijo_en_pixeles_de_salida_y_el_ancho_escala() {
    // un mismo trazo con escala x2 y con escala x1 y el doble de ancho local: mismo ancho en px => mismo perfil
    let uno = json!({ "scene_ir": 1.3, "canvas": { "width": 64, "height": 64 }, "layers": [
        { "type": "shape", "transform": [1, 0, 0, 1, 0, 0], "geometry": { "path": "M 5 20.3 L 60 20.3" },
          "stroke": { "paint": { "type": "solid", "color": "#000000" }, "width": 2.0, "profile": "line" } } ] })
    .to_string();
    let dos = json!({ "scene_ir": 1.3, "canvas": { "width": 64, "height": 64 }, "layers": [
        { "type": "shape", "transform": [2, 0, 0, 2, 0, 0], "geometry": { "path": "M 2.5 10.15 L 30 10.15" },
          "stroke": { "paint": { "type": "solid", "color": "#000000" }, "width": 1.0, "profile": "line" } } ] })
    .to_string();
    let (a, b) = (render_con(&parse(&uno).unwrap(), Motor::Rapido).unwrap(), render_con(&parse(&dos).unwrap(), Motor::Rapido).unwrap());
    for y in 17..24 {
        let (p, q) = (a.pixel_premul(30, y)[3] as i32, b.pixel_premul(30, y)[3] as i32);
        assert!((p - q).abs() <= 1, "fila {y}: {p} vs {q}");
    }
    // y la masa (suma de alfa a traves de la linea) es el ancho en px
    let masa: f64 = (14..27).map(|y| a.pixel_premul(30, y)[3] as f64 / 255.0).sum();
    assert!((masa - 2.0).abs() < 0.02, "masa {masa}");
}

#[test]
fn sin_perfil_el_trazo_sigue_siendo_de_area_exacta_en_la_rejilla() {
    let e = json!({ "scene_ir": 1.3, "canvas": { "width": 32, "height": 32 }, "layers": [
        { "type": "shape", "geometry": { "rect": { "x": 8.0, "y": 8.0, "width": 16.0, "height": 16.0 } },
          "stroke": { "paint": { "type": "solid", "color": "#000000" }, "width": 4.0 } } ] })
    .to_string();
    let img = render_con(&parse(&e).unwrap(), Motor::Rapido).unwrap();
    assert_eq!(img.pixel_premul(7, 16)[3], 255);
    assert_eq!(img.pixel_premul(5, 16)[3], 0);
    assert_eq!(img.pixel_premul(6, 16)[3], 255);
}
