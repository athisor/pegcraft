//! Equivalencia del rasterizador rapido (capas acotadas, paralelo) con el lento de referencia (lienzo completo).
//!
//! Tolerancia declarada: **0 niveles**. Las dos rutas usan la misma formula de mezcla, el mismo nucleo de desenfoque
//! sumado en el mismo orden y la misma transformacion al pintar cada forma, de modo que la salida debe ser identica
//! byte a byte. Cualquier diferencia es un fallo de la acotacion de cajas (se recorta algo que si pintaba).

use pegcraft_scene_ir::{fija_hilos, parse, render_con, sintetica::escena_sintetica, Image, Motor};
use serde_json::{json, Value};

fn diferencias(a: &Image, b: &Image) -> (usize, i32) {
    assert_eq!((a.width, a.height), (b.width, b.height));
    let mut n = 0;
    let mut max = 0;
    for (x, y) in a.data.iter().zip(&b.data) {
        let d = (*x as i32 - *y as i32).abs();
        if d > 0 {
            n += 1;
            max = max.max(d);
        }
    }
    (n, max)
}

fn identicas(json: &str, nombre: &str) {
    let sc = parse(json).unwrap_or_else(|e| panic!("{nombre}: {e}"));
    let lento = render_con(&sc, Motor::Lento).unwrap();
    let rapido = render_con(&sc, Motor::Rapido).unwrap();
    let (n, max) = diferencias(&rapido, &lento);
    assert_eq!(n, 0, "{nombre}: {n} bytes distintos (max {max} niveles) entre el rapido y el lento");
}

// ---------- escenas sinteticas grandes (cientos de formas, mattes anidados, desenfoques, mezclas, degradados) ----------

#[test]
fn sinteticas_de_cientos_de_formas_son_identicas() {
    for (semilla, formas) in [(1u64, 200usize), (2, 300), (3, 400), (4, 250), (5, 500), (6, 350)] {
        identicas(&escena_sintetica(formas, semilla, 320, 180), &format!("sintetica {formas} formas semilla {semilla}"));
    }
}

#[test]
fn sintetica_a_tamano_hd_es_identica() {
    identicas(&escena_sintetica(120, 11, 1280, 720), "sintetica HD 120 formas");
}

#[test]
fn el_resultado_no_depende_del_numero_de_hilos() {
    let sc = parse(&escena_sintetica(300, 21, 640, 360)).unwrap();
    fija_hilos(1);
    let uno = render_con(&sc, Motor::Rapido).unwrap();
    fija_hilos(5);
    let cinco = render_con(&sc, Motor::Rapido).unwrap();
    fija_hilos(0);
    let todos = render_con(&sc, Motor::Rapido).unwrap();
    assert_eq!(uno.data, cinco.data, "1 hilo contra 5");
    assert_eq!(uno.data, todos.data, "1 hilo contra todos");
}

// ---------- casos de borde escritos a mano ----------

fn escena(w: u32, h: u32, layers: Vec<Value>) -> String {
    json!({ "scene_ir": 1.1, "canvas": { "width": w, "height": h, "background": "#336699" }, "layers": layers }).to_string()
}

fn rect(x: f64, y: f64, w: f64, h: f64, color: &str) -> Value {
    json!({ "type": "shape", "geometry": { "rect": { "x": x, "y": y, "width": w, "height": h } },
            "fill": { "paint": { "type": "solid", "color": color } } })
}

fn con(mut n: Value, campo: &str, v: Value) -> Value {
    n[campo] = v;
    n
}

#[test]
fn formas_fuera_del_lienzo_y_con_coordenadas_negativas() {
    let capas = vec![
        rect(-500.0, -500.0, 300.0, 300.0, "#ff0000"),
        rect(-20.0, -20.0, 60.0, 60.0, "#00ff00cc"),
        rect(100.0, 60.0, 400.0, 400.0, "#0000ffaa"),
        rect(1.0e6, 1.0e6, 50.0, 50.0, "#ffffff"),
    ];
    identicas(&escena(128, 96, capas), "formas fuera del lienzo");
}

#[test]
fn desenfoque_con_contenido_fuera_del_lienzo_y_desenfoque_anidado() {
    let interior = con(rect(-30.0, 10.0, 80.0, 40.0, "#ff8800"), "blur", json!(4.0));
    let g = json!({ "type": "group", "blur": 7.5, "children": [interior, rect(90.0, 60.0, 80.0, 80.0, "#00aa55")] });
    let g2 = json!({ "type": "group", "blur": 3.0, "opacity": 0.7, "transform": [1, 0, 0, 1, 5, -4], "children": [g] });
    identicas(&escena(128, 96, vec![g2]), "desenfoque anidado");
}

#[test]
fn mattes_anidados_dentro_y_fuera_con_desenfoque_en_el_matte() {
    let matte_interno = json!({ "source": rect(20.0, 20.0, 50.0, 50.0, "#000000"), "mode": "outside" });
    let fuente = json!({ "type": "group", "blur": 2.5, "mattes": [matte_interno],
                         "children": [rect(10.0, 10.0, 90.0, 70.0, "#ffffff")] });
    let nodo = con(rect(0.0, 0.0, 128.0, 96.0, "#ffcc00"), "mattes", json!([{ "source": fuente, "mode": "inside" }]));
    let nodo2 = con(rect(30.0, 5.0, 60.0, 80.0, "#cc00ff"), "mattes", json!([{ "source": rect(0.0, 40.0, 128.0, 20.0, "#ffffff"), "mode": "outside" }]));
    identicas(&escena(128, 96, vec![nodo, nodo2]), "mattes anidados");
}

#[test]
fn todos_los_modos_de_mezcla_con_opacidad() {
    let mut capas = vec![rect(0.0, 0.0, 128.0, 96.0, "#80a0c0")];
    for (i, m) in ["multiply", "screen", "add", "light", "divide", "normal"].iter().enumerate() {
        let n = con(con(rect(10.0 + 15.0 * i as f64, 8.0 + 9.0 * i as f64, 60.0, 50.0, "#c08040cc"), "blend", json!(m)), "opacity", json!(0.8));
        capas.push(n);
    }
    let grupo = json!({ "type": "group", "blend": "multiply", "children": capas.split_off(1) });
    capas.push(grupo);
    identicas(&escena(128, 96, capas), "mezclas");
}

#[test]
fn trazos_anchos_con_ingleta_y_remates_en_el_borde() {
    let mut trazo = json!({ "type": "shape", "geometry": { "path": "M 5 5 L 60 90 L 70 5 Z" },
        "stroke": { "paint": { "type": "solid", "color": "#aa0000" }, "width": 14.0, "cap": "square", "join": "miter", "miter_limit": 10.0 } });
    trazo["transform"] = json!([1.5, 0.3, -0.2, 0.8, -6, 2]);
    let trazo2 = json!({ "type": "shape", "geometry": { "path": "M -10 50 L 140 52" },
        "stroke": { "paint": { "type": "solid", "color": "#00aa00" }, "width": 0.4, "cap": "round", "join": "round", "miter_limit": 4.0 } });
    identicas(&escena(128, 96, vec![trazo, trazo2]), "trazos");
}

#[test]
fn grupos_vacios_y_formas_degeneradas() {
    let vacio = json!({ "type": "group", "children": [] });
    let punto = json!({ "type": "shape", "geometry": { "rect": { "x": 10.0, "y": 10.0, "width": 0.0, "height": 0.0 } },
        "fill": { "paint": { "type": "solid", "color": "#ffffff" } } });
    let desenf_vacio = json!({ "type": "group", "blur": 9.0, "children": [] });
    identicas(&escena(64, 64, vec![vacio, punto, desenf_vacio, rect(2.0, 2.0, 5.0, 5.0, "#ffffff")]), "degeneradas");
}

// ---------- scene_ir 1.2: nodos `image` (BMP01, BMP02) en las dos rutas ----------

fn base64(datos: &[u8]) -> String {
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

/// Imagen sintetica de `w x h` con colores que cambian en cada texel (generador congruencial: determinista).
fn imagen_sintetica(w: u32, h: u32, semilla: u64, transform: [f64; 6]) -> Value {
    let mut x = semilla.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
    let mut bytes = Vec::new();
    for _ in 0..w * h * 3 {
        x = x.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        bytes.push((x >> 56) as u8);
    }
    json!({ "type": "image", "source": { "rgb": base64(&bytes), "width": w, "height": h }, "transform": transform })
}

fn escena12(w: u32, h: u32, layers: Vec<Value>) -> String {
    json!({ "scene_ir": 1.2, "canvas": { "width": w, "height": h, "background": "#336699" }, "layers": layers }).to_string()
}

#[test]
fn imagenes_con_giro_escala_y_partes_fuera_del_lienzo_son_identicas() {
    let capas = vec![
        imagen_sintetica(9, 7, 1, [8.3, 0.0, 0.0, 7.1, -10.0, 5.0]),
        imagen_sintetica(5, 5, 2, [10.0, 6.0, -6.0, 10.0, 70.0, -20.0]),
        imagen_sintetica(40, 30, 3, [0.6, 0.0, 0.0, 0.6, 90.0, 60.0]),
        imagen_sintetica(4, 4, 4, [-12.0, 0.0, 0.0, 9.0, 40.0, 50.0]),
        imagen_sintetica(3, 3, 5, [1.0e6, 0.0, 0.0, 1.0e6, 1.0e6, 1.0e6]),
        imagen_sintetica(2, 2, 6, [0.0, 0.0, 0.0, 0.0, 5.0, 5.0]),
    ];
    identicas(&escena12(128, 96, capas), "imagenes variadas");
}

#[test]
fn imagenes_con_desenfoque_mattes_mezcla_y_grupos_anidados_son_identicas() {
    let borrosa = con(imagen_sintetica(6, 6, 7, [9.0, 1.0, -1.0, 9.0, -8.0, 20.0]), "blur", json!(3.5));
    let matte = json!({ "source": imagen_sintetica(3, 3, 8, [20.0, 0.0, 0.0, 20.0, 30.0, 10.0]), "mode": "outside" });
    let recortada = con(con(imagen_sintetica(8, 8, 9, [7.0, 0.0, 0.0, 7.0, 10.0, 10.0]), "mattes", json!([matte])), "blend", json!("multiply"));
    let grupo = json!({ "type": "group", "blur": 2.0, "opacity": 0.8, "transform": [1.1, 0.2, -0.2, 1.1, 3.0, -2.0],
                        "children": [con(imagen_sintetica(5, 4, 10, [12.0, 0.0, 0.0, 12.0, 40.0, 30.0]), "opacity", json!(0.6)), rect(50.0, 40.0, 60.0, 40.0, "#ffcc0099")] });
    let como_matte = con(rect(0.0, 0.0, 128.0, 96.0, "#ffffff"), "mattes", json!([{ "source": imagen_sintetica(4, 4, 11, [20.0, 3.0, -3.0, 20.0, 20.0, 0.0]), "mode": "inside" }]));
    identicas(&escena12(128, 96, vec![borrosa, recortada, grupo, como_matte]), "imagenes con efectos");
}

#[test]
fn imagen_a_tamano_hd_es_identica() {
    identicas(&escena12(1280, 720, vec![imagen_sintetica(192, 108, 12, [6.667, 0.0, 0.0, 6.667, 0.0, 0.0]), imagen_sintetica(64, 64, 13, [5.0, 2.0, -2.0, 5.0, 900.0, 100.0])]), "imagenes HD");
}
