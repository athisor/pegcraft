//! El desenfoque del rasterizador rapido solo calcula lo que se va a ver (la ventana del lienzo y, en la fuente de un matte, solo el alfa).
//! El resultado debe ser identico byte a byte al de la ruta lenta de referencia, que desenfoca la capa entera con sus cuatro canales.

use pegcraft_scene_ir::{fija_hilos, parse, render_con, Motor};
use serde_json::{json, Value};

fn rect(x: f64, y: f64, w: f64, h: f64, color: &str) -> Value {
    json!({ "type": "shape", "geometry": { "rect": { "x": x, "y": y, "width": w, "height": h } },
            "fill": { "paint": { "type": "solid", "color": color } } })
}

fn con(mut n: Value, campo: &str, v: Value) -> Value {
    n[campo] = v;
    n
}

fn identicas(capas: Vec<Value>, w: u32, h: u32, nombre: &str) {
    let doc = json!({ "scene_ir": 1.2, "canvas": { "width": w, "height": h, "background": "#336699" }, "layers": capas }).to_string();
    let sc = parse(&doc).unwrap_or_else(|e| panic!("{nombre}: {e}"));
    let lento = render_con(&sc, Motor::Lento).unwrap();
    for hilos in [1usize, 0] {
        fija_hilos(hilos);
        let rapido = render_con(&sc, Motor::Rapido).unwrap();
        let n = rapido.data.iter().zip(&lento.data).filter(|(a, b)| a != b).count();
        assert_eq!(n, 0, "{nombre} ({hilos} hilos): {n} bytes distintos entre el rapido y el lento");
    }
    fija_hilos(0);
}

/// Sigmas chicos y mas grandes que el lienzo, contenido pegado a los bordes y fuera de el: con y sin matte.
#[test]
fn desenfoque_en_la_capa_y_en_la_fuente_de_un_matte() {
    for (i, sigma) in [0.4, 1.7, 6.0, 23.5, 80.0].into_iter().enumerate() {
        let fuente = || {
            json!({ "type": "group", "blur": sigma, "children": [
                rect(-30.0, 10.0, 77.0, 31.0, "#ff000080"), rect(90.0, 40.0 + i as f64, 61.0, 90.0, "#00ff00"), rect(400.0, 400.0, 5.0, 5.0, "#000000")] })
        };
        for modo in ["inside", "outside"] {
            let tapado = con(rect(0.0, 0.0, 131.0, 73.0, "#2060e0"), "mattes", json!([{ "mode": modo, "source": fuente() }]));
            identicas(vec![tapado], 131, 73, &format!("matte {modo} sigma {sigma}"));
        }
        identicas(vec![fuente()], 131, 73, &format!("capa visible sigma {sigma}"));
    }
}

/// La fuente del matte con todo lo que depende del color antes del desenfoque (mezcla de luz, escala de color) y con mattes y opacidad despues; y mattes anidados.
#[test]
fn fuente_de_matte_con_mezclas_mattes_propios_y_anidados() {
    let luz = con(rect(20.0, 5.0, 70.0, 50.0, "#ffcc44"), "blend", json!("light"));
    let interior = json!({ "type": "group", "blur": 5.0, "opacity": 0.8, "children": [rect(30.0, 12.0, 40.0, 30.0, "#000000")] });
    let fuente = json!({ "type": "group", "blur": 9.0, "opacity": 0.7,
        "color_scale": { "red": 0.5, "green": 0.9, "blue": 0.2, "alpha": 0.6 },
        "mattes": [{ "mode": "outside", "source": interior }],
        "children": [rect(10.0, 10.0, 60.0, 40.0, "#a0a0a0c0"), luz] });
    let tapado = con(rect(0.0, 0.0, 128.0, 72.0, "#2060e0"), "mattes", json!([{ "mode": "inside", "source": fuente }]));
    identicas(vec![tapado], 128, 72, "matte con mezclas y anidado");
}

/// CT01: las entradas de un matte plegado tambien se leen solo por su alfa.
#[test]
fn entradas_desenfocadas_de_un_matte_plegado() {
    let entrada = |x: f64, s: f64| con(rect(x, 14.0, 40.0, 38.0, "#ffffffb0"), "blur", json!(s));
    let tapado = con(
        rect(0.0, 0.0, 128.0, 72.0, "#208040"),
        "mattes",
        json!([{ "mode": "inside", "source": { "type": "group", "children": [entrada(10.0, 4.0), entrada(40.0, 12.0)] },
                 "fold": [{ "op": "add" }, { "op": "subtract", "invert": false }] }]),
    );
    identicas(vec![tapado], 128, 72, "matte plegado");
}
