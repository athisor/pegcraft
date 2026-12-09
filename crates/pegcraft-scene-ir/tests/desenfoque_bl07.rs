//! Pruebas de BL07 (desenfoque con un sigma por eje, `blur_angle` y `blur_one_sided`). Docs: `docs/formato/scene-ir.md` §7.1.
//!
//! Lo que garantizan:
//!  * los tres campos son aditivos: ausentes (o con un desenfoque isotropico) la imagen es byte a byte la de siempre;
//!  * el rasterizador rapido y el lento dan la misma imagen con ellos;
//!  * `blur_angle = 90` intercambia los ejes y `180` equivale a `0` (nucleo simetrico);
//!  * el unilateral corre el contenido hacia `+u`, con x a la derecha e y hacia abajo;
//!  * la validacion de los campos nuevos es estricta.

use pegcraft_scene_ir::{parse, render_json_con, Motor};
use serde_json::{json, Value};

fn doc(blur: Value) -> Value {
    let mut g = json!({ "type": "group", "id": "g", "children": [
        { "type": "shape", "id": "r", "geometry": { "rect": { "x": 70, "y": 40, "width": 60, "height": 20 } }, "fill": { "paint": { "type": "solid", "color": "#ff8040" } } }
    ] });
    for (k, v) in blur.as_object().unwrap() {
        g[k] = v.clone();
    }
    json!({ "scene_ir": 1.3, "canvas": { "width": 200, "height": 100, "background": "#202020" }, "layers": [g] })
}

fn render(d: &Value, motor: Motor) -> Vec<u8> {
    render_json_con(&d.to_string(), motor).expect("render").data
}

#[test]
fn sin_los_campos_nuevos_o_isotropico_es_la_imagen_de_siempre() {
    let base = render(&doc(json!({ "blur": 6.0 })), Motor::Rapido);
    // blur_v igual a blur y sin unilateral: el angulo no cuenta
    let con_campos = render(&doc(json!({ "blur": 6.0, "blur_v": 6.0, "blur_angle": 0.7 })), Motor::Rapido);
    assert_eq!(base, con_campos);
    assert_eq!(base, render(&doc(json!({ "blur": 6.0 })), Motor::Lento));
}

#[test]
fn rapido_y_lento_coinciden_con_los_campos_nuevos() {
    for blur in [
        json!({ "blur": 8.0, "blur_v": 3.0 }),
        json!({ "blur": 8.0, "blur_v": 3.0, "blur_angle": 1.5707963267948966 }),
        json!({ "blur": 8.0, "blur_v": 3.0, "blur_angle": 0.5235987755982988 }),
        json!({ "blur": 8.0, "blur_v": 0.0, "blur_angle": 0.7853981633974483, "blur_one_sided": true }),
        json!({ "blur": 0.0, "blur_v": 5.0 }),
        json!({ "blur": 6.0, "blur_one_sided": true }),
    ] {
        let d = doc(blur.clone());
        assert_eq!(render(&d, Motor::Rapido), render(&d, Motor::Lento), "{blur}");
    }
}

#[test]
fn el_angulo_90_intercambia_los_ejes_y_180_equivale_a_0() {
    let a = render(&doc(json!({ "blur": 9.0, "blur_v": 3.0, "blur_angle": 1.5707963267948966 })), Motor::Rapido);
    let b = render(&doc(json!({ "blur": 3.0, "blur_v": 9.0 })), Motor::Rapido);
    assert_eq!(a, b);
    let c = render(&doc(json!({ "blur": 9.0, "blur_v": 3.0, "blur_angle": std::f64::consts::PI })), Motor::Rapido);
    let d = render(&doc(json!({ "blur": 9.0, "blur_v": 3.0 })), Motor::Rapido);
    assert_eq!(c, d);
}

fn centroide_x(data: &[u8], w: usize) -> f64 {
    // alfa del lienzo menos el del fondo: el fondo es opaco, asi que se usa el canal rojo restando el del fondo (0x20 = 32)
    let (mut m, mut s) = (0f64, 0f64);
    for (i, px) in data.chunks_exact(4).enumerate() {
        let v = (px[0] as f64 - 32.0).max(0.0);
        m += v;
        s += v * (i % w) as f64;
    }
    s / m
}

#[test]
fn el_unilateral_corre_el_contenido_hacia_mas_u() {
    let sin = render(&doc(json!({ "blur": 0.0 })), Motor::Rapido);
    let c0 = centroide_x(&sin, 200);
    let der = centroide_x(&render(&doc(json!({ "blur": 8.0, "blur_v": 0.0, "blur_one_sided": true })), Motor::Rapido), 200);
    let izq = centroide_x(&render(&doc(json!({ "blur": 8.0, "blur_v": 0.0, "blur_angle": std::f64::consts::PI, "blur_one_sided": true })), Motor::Rapido), 200);
    assert!(der - c0 > 5.0 && der - c0 < 7.5, "a la derecha: {}", der - c0);
    assert!(c0 - izq > 5.0 && c0 - izq < 7.5, "a la izquierda: {}", c0 - izq);
}

#[test]
fn los_campos_nuevos_se_validan() {
    for (campo, valor) in [("blur_v", json!(-1.0)), ("blur_v", json!(600.0)), ("blur_angle", json!("x")), ("blur_one_sided", json!(3))] {
        let mut d = doc(json!({ "blur": 4.0 }));
        d["layers"][0][campo] = valor.clone();
        let e = parse(&d.to_string()).err().unwrap_or_default();
        assert!(!e.is_empty(), "{campo} = {valor} deberia rechazarse");
    }
    let mut d = doc(json!({ "blur": 4.0 }));
    d["layers"][0]["blur_v"] = json!(600.0);
    let e = parse(&d.to_string()).unwrap_err();
    assert!(e.contains("layers[0].blur_v"), "{e}");
    // un campo con otro nombre sigue siendo desconocido
    let mut d = doc(json!({ "blur": 4.0 }));
    d["layers"][0]["blur_u"] = json!(2.0);
    assert!(parse(&d.to_string()).is_err());
}
