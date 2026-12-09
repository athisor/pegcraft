//! Suite dorada sintetica de `scene_ir` v1.
//!
//! Cada caso es una escena minima inventada para la prueba y un valor esperado deducido a mano
//! de `docs/formato/scene-ir.md` (formulas de composicion, centros de pixel, integrales de una
//! gaussiana). No hay renders de referencia guardados: lo esperado se calcula en el propio test.
//!
//! Tolerancias declaradas (niveles de 8 bits, por canal):
//!   - 0: geometria alineada a la rejilla de pixeles y colores sin mezcla.
//!   - 1: una composicion con redondeo final (la cuantizacion de salida solo introduce <= 0,5).
//!   - 2: degradados y desenfoques (cuantizacion de las paradas a 8 bits en el rasterizador de formas).

use pegcraft_scene_ir::{parse, render, render_json, Image};
use serde_json::{json, Value};

// ---------- ayudas de construccion ----------

fn escena(w: u32, h: u32, fondo: Option<&str>, layers: Vec<Value>) -> Value {
    let mut canvas = json!({ "width": w, "height": h });
    if let Some(f) = fondo {
        canvas["background"] = json!(f);
    }
    json!({ "scene_ir": 1, "canvas": canvas, "layers": layers })
}

fn rect(x: f64, y: f64, w: f64, h: f64, color: &str) -> Value {
    json!({ "type": "shape", "geometry": { "rect": { "x": x, "y": y, "width": w, "height": h } },
            "fill": { "paint": { "type": "solid", "color": color } } })
}

fn con(mut nodo: Value, campo: &str, valor: Value) -> Value {
    nodo[campo] = valor;
    nodo
}

fn circulo(cx: f64, cy: f64, r: f64, color: &str) -> Value {
    json!({ "type": "shape", "geometry": { "ellipse": { "cx": cx, "cy": cy, "rx": r, "ry": r } },
            "fill": { "paint": { "type": "solid", "color": color } } })
}

fn grupo(children: Vec<Value>) -> Value {
    json!({ "type": "group", "children": children })
}

fn pinta(v: &Value) -> Image {
    render_json(&v.to_string()).expect("la escena debe renderizar")
}

/// Compara un pixel (sin premultiplicar) contra lo esperado con una tolerancia por canal.
fn px(img: &Image, x: u32, y: u32, esperado: [i32; 4], tol: i32) {
    let got = img.pixel(x, y);
    for c in 0..4 {
        assert!(
            (got[c] as i32 - esperado[c]).abs() <= tol,
            "pixel ({x},{y}) canal {c}: obtenido {:?}, esperado {:?}, tolerancia {tol}",
            got,
            esperado
        );
    }
}

const BLANCO: [i32; 4] = [255, 255, 255, 255];
const ROJO: [i32; 4] = [255, 0, 0, 255];
const AZUL: [i32; 4] = [0, 0, 255, 255];
const NEGRO: [i32; 4] = [0, 0, 0, 255];

// ---------- formas, fondo y orden ----------

#[test]
fn fondo_y_rectangulo_alineado_a_la_rejilla() {
    let img = pinta(&escena(40, 40, Some("#808080"), vec![rect(10.0, 10.0, 20.0, 20.0, "#ff0000")]));
    px(&img, 20, 20, ROJO, 0);
    px(&img, 10, 10, ROJO, 0); // primer pixel cubierto: [10,11)
    px(&img, 29, 29, ROJO, 0); // ultimo cubierto: [29,30)
    px(&img, 9, 20, [128, 128, 128, 255], 0);
    px(&img, 30, 20, [128, 128, 128, 255], 0);
}

#[test]
fn lienzo_sin_fondo_es_transparente() {
    let img = pinta(&escena(8, 8, None, vec![rect(2.0, 2.0, 2.0, 2.0, "#00ff00")]));
    assert_eq!(img.pixel_premul(0, 0), [0, 0, 0, 0]);
    px(&img, 2, 2, [0, 255, 0, 255], 0);
}

#[test]
fn el_orden_de_las_capas_manda() {
    let a = rect(0.0, 0.0, 30.0, 30.0, "#ff0000");
    let b = rect(10.0, 10.0, 30.0, 30.0, "#0000ff");
    let ab = pinta(&escena(40, 40, Some("#ffffff"), vec![a.clone(), b.clone()]));
    let ba = pinta(&escena(40, 40, Some("#ffffff"), vec![b, a]));
    px(&ab, 20, 20, AZUL, 0); // el ultimo de la lista queda delante
    px(&ba, 20, 20, ROJO, 0);
    px(&ab, 5, 5, ROJO, 0);
    px(&ab, 35, 35, AZUL, 0);
}

#[test]
fn opacidad_de_una_forma() {
    let img = pinta(&escena(10, 10, Some("#ffffff"), vec![con(rect(0.0, 0.0, 10.0, 10.0, "#ff0000"), "opacity", json!(0.5))]));
    // rojo 50 % sobre blanco = (255, 127.5, 127.5)
    px(&img, 5, 5, [255, 128, 128, 255], 1);
}

#[test]
fn la_opacidad_de_un_grupo_se_aplica_una_sola_vez_al_resultado_aislado() {
    let rojo = rect(0.0, 0.0, 30.0, 30.0, "#ff0000");
    let azul = rect(10.0, 10.0, 30.0, 30.0, "#0000ff");
    // grupo al 50 %: en la interseccion solo se ve el azul del grupo (opaco) al 50 % sobre blanco
    let g = pinta(&escena(40, 40, Some("#ffffff"), vec![con(grupo(vec![rojo.clone(), azul.clone()]), "opacity", json!(0.5))]));
    px(&g, 20, 20, [128, 128, 255, 255], 1);
    px(&g, 5, 5, [255, 128, 128, 255], 1);
    // cada forma al 50 %: el rojo se transparenta bajo el azul
    let s = pinta(&escena(
        40,
        40,
        Some("#ffffff"),
        vec![con(rojo, "opacity", json!(0.5)), con(azul, "opacity", json!(0.5))],
    ));
    // azul 50 % sobre (255,127.5,127.5) = (127.5, 63.75, 191.25)
    px(&s, 20, 20, [128, 64, 191, 255], 1);
}

// ---------- transformaciones ----------

#[test]
fn transformacion_afin_de_un_nodo_rotacion_de_90_grados() {
    // x' = -y + 30 ; y' = x + 10  =>  el rect [0,10]x[0,10] cae en x' in [20,30], y' in [10,20]
    let r = con(rect(0.0, 0.0, 10.0, 10.0, "#ff0000"), "transform", json!([0, 1, -1, 0, 30, 10]));
    let img = pinta(&escena(40, 40, Some("#ffffff"), vec![r]));
    px(&img, 20, 10, ROJO, 0);
    px(&img, 29, 19, ROJO, 0);
    px(&img, 19, 10, BLANCO, 0);
    px(&img, 30, 15, BLANCO, 0);
    px(&img, 25, 20, BLANCO, 0);
}

#[test]
fn las_transformaciones_de_grupo_se_componen_con_las_de_los_hijos() {
    // grupo: escala 2 y traslada (5,5); hijo: rect (0,0,5,5) trasladado (1,0) => mundo x in [7,17], y in [5,15]
    let hijo = con(rect(0.0, 0.0, 5.0, 5.0, "#0000ff"), "transform", json!([1, 0, 0, 1, 1, 0]));
    let g = con(grupo(vec![hijo]), "transform", json!([2, 0, 0, 2, 5, 5]));
    let img = pinta(&escena(30, 30, Some("#ffffff"), vec![g]));
    px(&img, 7, 5, AZUL, 0);
    px(&img, 16, 14, AZUL, 0);
    px(&img, 6, 10, BLANCO, 0);
    px(&img, 17, 10, BLANCO, 0);
    px(&img, 10, 4, BLANCO, 0);
    px(&img, 10, 15, BLANCO, 0);
}

// ---------- mezclas ----------

#[test]
fn multiply_sobre_alfa_parcial_y_sobre_vacio() {
    // destino: azul con 50 % de alfa en x<20; origen: naranja opaco en x in [10,30), multiply
    let dst = con(rect(0.0, 0.0, 20.0, 10.0, "#0000ff"), "opacity", json!(0.5));
    let src = con(rect(10.0, 0.0, 20.0, 10.0, "#ff8000"), "blend", json!("multiply"));
    let img = pinta(&escena(40, 10, None, vec![dst, src]));
    // solape: Co = Cs(1-Ad) + Cd(1-As) + Cs*Cd con premultiplicados Cs=(1,.502,0) Cd=(0,0,.5) Ad=.5 As=1
    //   = (.5, .251, 0), Ao = 1  ->  sin premultiplicar (128, 64, 0, 255)
    px(&img, 15, 5, [128, 64, 0, 255], 1);
    // sobre vacio: multiply == el propio origen
    px(&img, 25, 5, [255, 128, 0, 255], 0);
    // solo destino
    px(&img, 5, 5, [0, 0, 255, 128], 1);
}

#[test]
fn multiply_sobre_gris_opaco() {
    let img = pinta(&escena(10, 10, Some("#808080"), vec![con(rect(0.0, 0.0, 10.0, 10.0, "#ff8000"), "blend", json!("multiply"))]));
    // 128/255 * (1, .502, 0) = (128, 64.25, 0)
    px(&img, 5, 5, [128, 64, 0, 255], 1);
}

#[test]
fn add_suma_y_satura() {
    let a = pinta(&escena(10, 10, Some("#404040"), vec![con(rect(0.0, 0.0, 10.0, 10.0, "#202020"), "blend", json!("add"))]));
    px(&a, 5, 5, [96, 96, 96, 255], 1); // 64 + 32
    let b = pinta(&escena(10, 10, Some("#c0c0c0"), vec![con(rect(0.0, 0.0, 10.0, 10.0, "#606060"), "blend", json!("add"))]));
    px(&b, 5, 5, [255, 255, 255, 255], 0); // 192 + 96 satura
    // brillo aditivo (glow): blanco al 50 % sobre negro opaco => gris medio
    let c = pinta(&escena(
        10,
        10,
        Some("#000000"),
        vec![con(con(rect(0.0, 0.0, 10.0, 10.0, "#ffffff"), "blend", json!("add")), "opacity", json!(0.5))],
    ));
    px(&c, 5, 5, [128, 128, 128, 255], 1);
}

#[test]
fn add_con_alfa_no_supera_el_alfa_resultante() {
    // blanco al 50 % sumado sobre vacio: queda blanco con 50 % de alfa (no mas brillante que su alfa)
    let img = pinta(&escena(
        10,
        10,
        None,
        vec![con(con(rect(0.0, 0.0, 10.0, 10.0, "#ffffff"), "blend", json!("add")), "opacity", json!(0.5))],
    ));
    px(&img, 5, 5, [255, 255, 255, 128], 1);
    let p = img.pixel_premul(5, 5);
    assert!(p[0] <= p[3], "premultiplicado invalido: {p:?}");
}

#[test]
fn screen_de_dos_grises_medios() {
    let img = pinta(&escena(10, 10, Some("#808080"), vec![con(rect(0.0, 0.0, 10.0, 10.0, "#808080"), "blend", json!("screen"))]));
    // 1 - (1 - .50196)^2 = .75192 -> 191.7
    px(&img, 5, 5, [192, 192, 192, 255], 1);
}

#[test]
fn un_grupo_con_mezcla_multiply_mezcla_su_resultado_aislado() {
    // dentro del grupo (aislado) el rojo opaco queda delante del azul; luego el grupo entero multiplica sobre gris
    let g = con(grupo(vec![rect(0.0, 0.0, 10.0, 10.0, "#0000ff"), rect(0.0, 0.0, 10.0, 10.0, "#ff8000")]), "blend", json!("multiply"));
    let img = pinta(&escena(10, 10, Some("#808080"), vec![g]));
    px(&img, 5, 5, [128, 64, 0, 255], 1);
}

// ---------- desenfoque ----------

#[test]
fn desenfoque_de_un_borde_recto_sigue_la_integral_de_la_gaussiana() {
    // rect blanco x in [0,32) sobre negro, sigma = 4. Un pixel a 0,5 px del borde ve la mitad de la gaussiana
    // mas medio pixel: Phi(0,125) = 0,5497 dentro; 1 - 0,5497 = 0,4503 fuera.
    let r = con(rect(0.0, 0.0, 32.0, 32.0, "#ffffff"), "blur", json!(4.0));
    let img = pinta(&escena(64, 32, Some("#000000"), vec![r]));
    px(&img, 31, 16, [140, 140, 140, 255], 2); // 0,5497 * 255
    px(&img, 32, 16, [115, 115, 115, 255], 2); // 0,4503 * 255
    px(&img, 16, 16, [255, 255, 255, 255], 1); // interior lejos de los bordes (> 3 sigma)
    px(&img, 48, 16, [0, 0, 0, 255], 1);
}

#[test]
fn desenfoque_de_un_punto_tiene_el_pico_de_la_gaussiana_2d() {
    // un pixel blanco, sigma 2, nucleo discreto de radio 6: pico = (1/Z)^2 con Z = sum exp(-i^2/8) = 5,008
    // => 0,03987 * 255 = 10,17
    let r = con(rect(32.0, 32.0, 1.0, 1.0, "#ffffff"), "blur", json!(2.0));
    let img = pinta(&escena(64, 64, Some("#000000"), vec![r]));
    px(&img, 32, 32, [10, 10, 10, 255], 1);
    // simetria
    assert_eq!(img.pixel(31, 32), img.pixel(33, 32));
    assert_eq!(img.pixel(32, 31), img.pixel(32, 33));
}

#[test]
fn desenfoque_conserva_la_energia_lejos_de_los_bordes() {
    let r = con(rect(30.0, 30.0, 4.0, 4.0, "#ffffff"), "blur", json!(3.0));
    let img = pinta(&escena(64, 64, None, vec![r]));
    let suma: f64 = (0..64u32).flat_map(|y| (0..64u32).map(move |x| (x, y))).map(|(x, y)| img.pixel_premul(x, y)[3] as f64 / 255.0).sum();
    assert!((suma - 16.0).abs() < 0.32, "energia alfa = {suma}, esperado 16 +- 2 %");
}

// ---------- mattes ----------

fn con_matte(nodo: Value, fuente: Value, modo: &str) -> Value {
    let mut n = nodo;
    let mut v = n["mattes"].as_array().cloned().unwrap_or_default();
    v.push(json!({ "source": fuente, "mode": modo }));
    n["mattes"] = json!(v);
    n
}

#[test]
fn matte_inside_y_outside() {
    let base = rect(0.0, 0.0, 40.0, 40.0, "#ff0000");
    let dentro = pinta(&escena(40, 40, Some("#ffffff"), vec![con_matte(base.clone(), circulo(20.0, 20.0, 10.0, "#000000"), "inside")]));
    px(&dentro, 20, 20, ROJO, 0);
    px(&dentro, 2, 2, BLANCO, 0);
    px(&dentro, 35, 20, BLANCO, 0);
    let fuera = pinta(&escena(40, 40, Some("#ffffff"), vec![con_matte(base, circulo(20.0, 20.0, 10.0, "#000000"), "outside")]));
    px(&fuera, 20, 20, BLANCO, 0);
    px(&fuera, 2, 2, ROJO, 0);
    px(&fuera, 35, 20, ROJO, 0);
}

#[test]
fn el_matte_usa_solo_el_alfa_no_el_color() {
    // un matte transparente (alfa 0) no deja pasar nada en modo inside, aunque su color sea opaco-ish
    let base = rect(0.0, 0.0, 10.0, 10.0, "#ff0000");
    let m = rect(0.0, 0.0, 10.0, 10.0, "#ffffff00");
    let img = pinta(&escena(10, 10, Some("#ffffff"), vec![con_matte(base, m, "inside")]));
    px(&img, 5, 5, BLANCO, 0);
}

#[test]
fn mattes_anidados_el_matte_puede_tener_su_propio_matte() {
    // matte = circulo recortado a su mitad derecha (x >= 20): la mitad izquierda del circulo no cuenta
    let medio = con_matte(circulo(20.0, 20.0, 10.0, "#000000"), rect(20.0, 0.0, 20.0, 40.0, "#000000"), "inside");
    let img = pinta(&escena(40, 40, Some("#ffffff"), vec![con_matte(rect(0.0, 0.0, 40.0, 40.0, "#ff0000"), medio, "inside")]));
    px(&img, 25, 20, ROJO, 0);
    px(&img, 15, 20, BLANCO, 0);
    px(&img, 35, 20, BLANCO, 0);
}

#[test]
fn varios_mattes_en_lista_se_intersectan() {
    // inside circulo grande AND outside circulo chico = anillo
    let n = con_matte(rect(0.0, 0.0, 40.0, 40.0, "#ff0000"), circulo(20.0, 20.0, 12.0, "#000000"), "inside");
    let n = con_matte(n, circulo(20.0, 20.0, 4.0, "#000000"), "outside");
    let img = pinta(&escena(40, 40, Some("#ffffff"), vec![n]));
    px(&img, 20, 20, BLANCO, 0); // agujero
    px(&img, 27, 20, ROJO, 0); // anillo
    px(&img, 36, 20, BLANCO, 0); // fuera del circulo grande
}

#[test]
fn el_matte_vive_en_el_espacio_del_padre_no_en_el_del_nodo() {
    // el nodo se traslada +10 en x (cubre x in [10,30)); el matte es un rect en coordenadas del padre x in [0,15)
    let n = con(rect(0.0, 0.0, 20.0, 40.0, "#ff0000"), "transform", json!([1, 0, 0, 1, 10, 0]));
    let img = pinta(&escena(40, 40, Some("#ffffff"), vec![con_matte(n, rect(0.0, 0.0, 15.0, 40.0, "#000000"), "inside")]));
    px(&img, 12, 20, ROJO, 0);
    px(&img, 14, 20, ROJO, 0);
    px(&img, 15, 20, BLANCO, 0);
    px(&img, 5, 20, BLANCO, 0); // sin contenido del nodo
}

#[test]
fn matte_desenfocado_da_un_borde_suave() {
    // el desenfoque del matte se aplica antes de usarlo: el factor en el borde es la integral de la gaussiana
    let m = con(rect(0.0, 0.0, 32.0, 32.0, "#ffffff"), "blur", json!(4.0));
    let n = con_matte(rect(0.0, 0.0, 64.0, 32.0, "#ff0000"), m, "inside");
    let img = pinta(&escena(64, 32, Some("#000000"), vec![n]));
    px(&img, 31, 16, [140, 0, 0, 255], 2);
    px(&img, 32, 16, [115, 0, 0, 255], 2);
    px(&img, 16, 16, [255, 0, 0, 255], 1);
    px(&img, 48, 16, NEGRO, 1);
}

#[test]
fn el_desenfoque_del_nodo_se_aplica_antes_que_su_matte() {
    // un nodo desenfocado y luego recortado conserva el borde duro del matte
    let ancho = con_matte(con(rect(0.0, 0.0, 64.0, 32.0, "#ff0000"), "blur", json!(4.0)), rect(0.0, 0.0, 32.0, 32.0, "#000000"), "inside");
    let img = pinta(&escena(64, 32, Some("#000000"), vec![ancho]));
    px(&img, 31, 16, [255, 0, 0, 255], 1); // el borde del matte (x=32) es duro
    px(&img, 32, 16, NEGRO, 0);
}

// ---------- degradados ----------

fn rect_con_paint(x: f64, y: f64, w: f64, h: f64, paint: Value) -> Value {
    json!({ "type": "shape", "geometry": { "rect": { "x": x, "y": y, "width": w, "height": h } },
            "fill": { "paint": paint } })
}

#[test]
fn degradado_lineal_se_evalua_en_el_centro_del_pixel() {
    let p = json!({ "type": "linear", "x1": 0, "y1": 0, "x2": 100, "y2": 0,
                    "stops": [ { "offset": 0, "color": "#000000" }, { "offset": 1, "color": "#ffffff" } ] });
    let img = pinta(&escena(100, 10, Some("#000000"), vec![rect_con_paint(0.0, 0.0, 100.0, 10.0, p)]));
    for x in [0u32, 25, 50, 75, 99] {
        let t = (x as f64 + 0.5) / 100.0;
        let v = (255.0 * t).round() as i32;
        px(&img, x, 5, [v, v, v, 255], 2);
    }
}

#[test]
fn degradado_lineal_satura_fuera_de_sus_extremos() {
    let p = json!({ "type": "linear", "x1": 20, "y1": 0, "x2": 80, "y2": 0,
                    "stops": [ { "offset": 0, "color": "#000000" }, { "offset": 1, "color": "#ffffff" } ] });
    let img = pinta(&escena(100, 10, Some("#ff00ff"), vec![rect_con_paint(0.0, 0.0, 100.0, 10.0, p)]));
    px(&img, 5, 5, NEGRO, 1);
    px(&img, 95, 5, BLANCO, 1);
    px(&img, 50, 5, [128, 128, 128, 255], 2); // t = 0,5083 en el centro del pixel 50
}

#[test]
fn el_degradado_vive_en_el_espacio_local_de_la_forma() {
    // coordenadas locales 0..50 con escala x2 => cubre 0..100 en el lienzo
    let p = json!({ "type": "linear", "x1": 0, "y1": 0, "x2": 50, "y2": 0,
                    "stops": [ { "offset": 0, "color": "#000000" }, { "offset": 1, "color": "#ffffff" } ] });
    let n = con(rect_con_paint(0.0, 0.0, 50.0, 5.0, p), "transform", json!([2, 0, 0, 2, 0, 0]));
    let img = pinta(&escena(100, 10, Some("#000000"), vec![n]));
    for x in [10u32, 50, 90] {
        let v = (255.0 * (x as f64 + 0.5) / 100.0).round() as i32;
        px(&img, x, 5, [v, v, v, 255], 2);
    }
}

#[test]
fn degradado_con_paradas_intermedias() {
    let p = json!({ "type": "linear", "x1": 0, "y1": 0, "x2": 100, "y2": 0,
                    "stops": [ { "offset": 0, "color": "#ff0000" }, { "offset": 0.5, "color": "#00ff00" }, { "offset": 1, "color": "#0000ff" } ] });
    let img = pinta(&escena(100, 10, Some("#000000"), vec![rect_con_paint(0.0, 0.0, 100.0, 10.0, p)]));
    // x = 24 -> t = 0,245 -> mitad del primer tramo (0,49): r = 1 - .5 = .5, g = .5
    let t: f64 = 24.5 / 100.0 / 0.5; // fraccion dentro del primer tramo
    px(&img, 24, 5, [(255.0 * (1.0 - t)).round() as i32, (255.0 * t).round() as i32, 0, 255], 2);
    // x = 74 -> segundo tramo
    let t2: f64 = (74.5 / 100.0 - 0.5) / 0.5;
    px(&img, 74, 5, [0, (255.0 * (1.0 - t2)).round() as i32, (255.0 * t2).round() as i32, 255], 2);
}

#[test]
fn degradado_radial_depende_de_la_distancia_al_centro() {
    let p = json!({ "type": "radial", "cx": 50, "cy": 50, "r": 40,
                    "stops": [ { "offset": 0, "color": "#ffffff" }, { "offset": 1, "color": "#000000" } ] });
    let img = pinta(&escena(100, 100, Some("#000000"), vec![rect_con_paint(0.0, 0.0, 100.0, 100.0, p)]));
    for (x, y) in [(50u32, 50u32), (70, 50), (50, 30), (60, 60), (95, 50), (2, 2)] {
        let d = (((x as f64 + 0.5) - 50.0).powi(2) + ((y as f64 + 0.5) - 50.0).powi(2)).sqrt();
        let t = (d / 40.0).min(1.0);
        let v = (255.0 * (1.0 - t)).round() as i32;
        px(&img, x, y, [v, v, v, 255], 2);
    }
}

#[test]
fn degradado_con_alfa_se_interpola_sin_premultiplicar() {
    // rojo opaco -> azul transparente; en t = 0,5 el color sin premultiplicar es (.5, 0, .5) con alfa .5.
    // Sobre blanco: c*a + (1-a) = (.75, .5, .75) -> (191, 128, 191). (Interpolar premultiplicado daria (255, 128, 128).)
    let p = json!({ "type": "linear", "x1": 0, "y1": 0, "x2": 100, "y2": 0,
                    "stops": [ { "offset": 0, "color": "#ff0000ff" }, { "offset": 1, "color": "#0000ff00" } ] });
    let img = pinta(&escena(100, 10, Some("#ffffff"), vec![rect_con_paint(0.0, 0.0, 100.0, 10.0, p)]));
    let t: f64 = 50.5 / 100.0;
    let a: f64 = 1.0 - t;
    let (r, b) = (1.0 - t, t);
    let esp = [(255.0 * (r * a + (1.0 - a))).round() as i32, (255.0 * (1.0 - a)).round() as i32, (255.0 * (b * a + (1.0 - a))).round() as i32, 255];
    px(&img, 50, 5, esp, 2);
}

// ---------- trazos y reglas de relleno ----------

fn linea(d: &str, ancho: f64, cap: &str, join: &str) -> Value {
    json!({ "type": "shape", "geometry": { "path": d },
            "stroke": { "paint": { "type": "solid", "color": "#000000" }, "width": ancho, "cap": cap, "join": join } })
}

#[test]
fn trazo_con_remate_butt_round_y_square() {
    // linea y=20 de x=5 a x=35, ancho 4 => cubre y in [18,22]
    let butt = pinta(&escena(40, 40, Some("#ffffff"), vec![linea("M 5 20 L 35 20", 4.0, "butt", "miter")]));
    px(&butt, 20, 19, NEGRO, 0);
    px(&butt, 20, 17, BLANCO, 0);
    px(&butt, 20, 22, BLANCO, 0);
    px(&butt, 5, 19, NEGRO, 0);
    px(&butt, 4, 20, BLANCO, 0);
    px(&butt, 34, 20, NEGRO, 0);
    px(&butt, 35, 20, BLANCO, 0);
    // round: el pixel [4,5)x[20,21) queda dentro del semicirculo de radio 2 centrado en (5,20)
    let round = pinta(&escena(40, 40, Some("#ffffff"), vec![linea("M 5 20 L 35 20", 4.0, "round", "miter")]));
    px(&round, 4, 20, NEGRO, 1);
    // square: el remate extiende medio ancho (2 px) mas alla del extremo
    let square = pinta(&escena(40, 40, Some("#ffffff"), vec![linea("M 5 20 L 35 20", 4.0, "square", "miter")]));
    px(&square, 3, 20, NEGRO, 0);
    px(&square, 2, 20, BLANCO, 0);
}

#[test]
fn union_de_trazo_miter_frente_a_bevel() {
    // polilinea en L con esquina exterior en (23,2) (ancho 6, lados a 3 px del eje)
    let miter = pinta(&escena(40, 40, Some("#ffffff"), vec![linea("M 5 5 L 20 5 L 20 20", 6.0, "butt", "miter")]));
    px(&miter, 22, 2, NEGRO, 1); // la punta de la inglete cubre la esquina
    let bevel = pinta(&escena(40, 40, Some("#ffffff"), vec![linea("M 5 5 L 20 5 L 20 20", 6.0, "butt", "bevel")]));
    px(&bevel, 22, 2, BLANCO, 1); // el bisel la corta
    px(&bevel, 19, 4, NEGRO, 0); // el cuerpo del trazo sigue
}

#[test]
fn regla_de_relleno_nonzero_y_evenodd() {
    let d = "M 0 0 L 30 0 L 30 30 L 0 30 Z M 10 10 L 20 10 L 20 20 L 10 20 Z"; // mismo sentido => nonzero rellena el hueco
    let mk = |regla: &str| {
        json!({ "type": "shape", "geometry": { "path": d },
                "fill": { "paint": { "type": "solid", "color": "#ff0000" }, "rule": regla } })
    };
    let nz = pinta(&escena(30, 30, Some("#ffffff"), vec![mk("nonzero")]));
    px(&nz, 15, 15, ROJO, 0);
    let eo = pinta(&escena(30, 30, Some("#ffffff"), vec![mk("evenodd")]));
    px(&eo, 15, 15, BLANCO, 0);
    px(&eo, 5, 5, ROJO, 0);
}

#[test]
fn primitivas_elipse_y_rect_redondeado() {
    let img = pinta(&escena(40, 40, None, vec![circulo(20.0, 20.0, 10.0, "#000000")]));
    let area: f64 = (0..40u32).flat_map(|y| (0..40u32).map(move |x| (x, y))).map(|(x, y)| img.pixel_premul(x, y)[3] as f64 / 255.0).sum();
    assert!((area - std::f64::consts::PI * 100.0).abs() < 4.0, "area del circulo = {area}");
    let rr = json!({ "type": "shape", "geometry": { "rect": { "x": 0, "y": 0, "width": 40, "height": 40, "radius": 10 } },
                     "fill": { "paint": { "type": "solid", "color": "#000000" } } });
    let img = pinta(&escena(40, 40, None, vec![rr]));
    assert_eq!(img.pixel_premul(0, 0)[3], 0, "la esquina redondeada queda vacia");
    assert_eq!(img.pixel_premul(20, 20)[3], 255);
}

// ---------- contrato ----------

#[test]
fn render_es_determinista() {
    let v = escena(
        50,
        50,
        Some("#336699"),
        vec![con(circulo(25.0, 25.0, 15.0, "#ffcc00"), "blur", json!(2.5)), con(rect(5.0, 5.0, 30.0, 30.0, "#ffffff80"), "blend", json!("multiply"))],
    );
    assert_eq!(pinta(&v).data, pinta(&v).data);
}

#[test]
fn el_png_guardado_conserva_los_pixeles() {
    let img = pinta(&escena(8, 8, None, vec![rect(0.0, 0.0, 4.0, 4.0, "#ff000080"), rect(4.0, 4.0, 4.0, 4.0, "#0000ff")]));
    let ruta = std::env::temp_dir().join(format!("scene_ir_prueba_{}.png", std::process::id()));
    img.save_png(ruta.to_str().unwrap()).unwrap();
    let leido = tiny_skia::Pixmap::load_png(&ruta).unwrap();
    let _ = std::fs::remove_file(&ruta);
    assert_eq!((leido.width(), leido.height()), (8, 8));
    // PNG se guarda sin premultiplicar y al leerlo vuelve premultiplicado: debe coincidir con la imagen
    for (a, b) in leido.data().iter().zip(img.data.iter()) {
        assert!((*a as i32 - *b as i32).abs() <= 1);
    }
}

#[test]
fn los_ejemplos_del_documento_son_validos_y_renderizan() {
    let minimo = include_str!("fixtures/minimo.json");
    let img = render_json(minimo).unwrap();
    assert_eq!((img.width, img.height), (64, 64));
    px(&img, 32, 32, ROJO, 0);
    px(&img, 2, 2, [128, 128, 128, 255], 0);

    let completo = include_str!("fixtures/completo.json");
    let scene = parse(completo).unwrap();
    let img = render(&scene).unwrap();
    assert_eq!((img.width, img.height), (128, 96));
    // cielo: arriba del degradado vertical; la elipse oscura tapada por el matte; glow aditivo en el centro del sol
    let cielo = img.pixel(5, 2);
    assert!(cielo[2] > cielo[0], "el cielo es azulado: {cielo:?}");
    let sol = img.pixel(96, 24);
    assert!(sol[0] >= 250 && sol[1] >= 200, "el sol con brillo aditivo es claro: {sol:?}");
}

#[test]
fn el_contrato_rechaza_lo_invalido() {
    let casos: Vec<(Value, &str)> = vec![
        (json!({ "scene_ir": 2, "canvas": { "width": 4, "height": 4 }, "layers": [] }), "version"),
        (json!({ "scene_ir": 1, "canvas": { "width": 0, "height": 4 }, "layers": [] }), "canvas"),
        (json!({ "scene_ir": 1, "canvas": { "width": 4, "height": 4, "background": "rojo" }, "layers": [] }), "background"),
        (json!({ "scene_ir": 1, "canvas": { "width": 4, "height": 4 }, "layers": [], "extra": 1 }), "extra"),
        (escena(4, 4, None, vec![con(rect(0.0, 0.0, 1.0, 1.0, "#000000"), "opacity", json!(1.5))]), "opacity"),
        (escena(4, 4, None, vec![con(rect(0.0, 0.0, 1.0, 1.0, "#000000"), "blur", json!(-1.0))]), "blur"),
        (escena(4, 4, None, vec![con(rect(0.0, 0.0, 1.0, 1.0, "#000000"), "blend", json!("overlay"))]), "overlay"),
        (escena(4, 4, None, vec![con(rect(0.0, 0.0, 1.0, 1.0, "#000000"), "campo_raro", json!(1))]), "campo_raro"),
        (escena(4, 4, None, vec![json!({ "type": "circle" })]), "circle"),
        (escena(4, 4, None, vec![rect_con_paint(0.0, 0.0, 1.0, 1.0, json!({ "type": "linear", "x1": 0, "y1": 0, "x2": 1, "y2": 0, "stops": [] }))]), "stops"),
        (escena(4, 4, None, vec![rect_con_paint(0.0, 0.0, 1.0, 1.0, json!({ "type": "solid", "color": "#12" }))]), "color"),
        (escena(4, 4, None, vec![json!({ "type": "shape", "geometry": { "path": "M 0 0 Q" } })]), "path"),
    ];
    for (v, pista) in casos {
        let e = render_json(&v.to_string()).err().unwrap_or_else(|| panic!("debia fallar: {v}"));
        assert!(e.contains(pista), "el error '{e}' deberia mencionar '{pista}'");
    }
}
