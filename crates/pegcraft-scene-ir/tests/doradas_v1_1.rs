//! Doradas sinteticas de `scene_ir` v1.1: modos `light` y `divide` y desenfoque con lo de fuera del lienzo.
//!
//! Igual que `doradas.rs`: escenas inventadas y valores esperados calculados a mano de `docs/formato/scene-ir.md`
//! (§6 `light` y `divide`, §7 lienzo ampliado). Tolerancia por canal en niveles de 8 bits, declarada en cada caso.

use pegcraft_scene_ir::{render_json, Image};
use serde_json::{json, Value};

fn escena(version: Value, w: u32, h: u32, fondo: Option<&str>, layers: Vec<Value>) -> Value {
    let mut canvas = json!({ "width": w, "height": h });
    if let Some(f) = fondo {
        canvas["background"] = json!(f);
    }
    json!({ "scene_ir": version, "canvas": canvas, "layers": layers })
}

fn rect(x: f64, y: f64, w: f64, h: f64, color: &str) -> Value {
    json!({ "type": "shape", "geometry": { "rect": { "x": x, "y": y, "width": w, "height": h } },
            "fill": { "paint": { "type": "solid", "color": color } } })
}

fn con(mut nodo: Value, campo: &str, valor: Value) -> Value {
    nodo[campo] = valor;
    nodo
}

fn pinta(v: &Value) -> Image {
    render_json(&v.to_string()).expect("la escena debe renderizar")
}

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

// ---------- version ----------

#[test]
fn acepta_las_versiones_1_a_1_3_y_rechaza_otras() {
    // la 1.3 (procedencia, doradas_v1_3.rs) es aditiva: lo que aceptaba la 1.2 sigue igual; la primera version futura es la 1.4
    for v in [json!(1), json!(1.1), json!(1.2), json!(1.3)] {
        render_json(&escena(v, 4, 4, None, vec![]).to_string()).expect("version aceptada");
    }
    for v in [json!(1.4), json!(2), json!(0)] {
        let e = render_json(&escena(v.clone(), 4, 4, None, vec![]).to_string()).err().expect("debia fallar");
        assert!(e.contains("version"), "{e}");
    }
}

#[test]
fn los_modos_light_y_divide_exigen_la_version_1_1() {
    for modo in ["light", "divide"] {
        let n = con(rect(0.0, 0.0, 4.0, 4.0, "#808080"), "blend", json!(modo));
        let e = render_json(&escena(json!(1), 4, 4, Some("#404040"), vec![n.clone()]).to_string()).err().expect("v1 debe rechazar");
        assert!(e.contains(modo.to_string().as_str()) || e.to_lowercase().contains(modo), "{e}");
        assert!(e.contains("1.1"), "{e}");
        // dentro de un grupo y de un matte tambien
        let g = json!({ "type": "group", "children": [n.clone()] });
        assert!(render_json(&escena(json!(1), 4, 4, None, vec![g]).to_string()).is_err());
        let m = con(rect(0.0, 0.0, 4.0, 4.0, "#ffffff"), "mattes", json!([{ "source": n.clone(), "mode": "inside" }]));
        assert!(render_json(&escena(json!(1), 4, 4, None, vec![m]).to_string()).is_err());
        render_json(&escena(json!(1.1), 4, 4, Some("#404040"), vec![n]).to_string()).expect("1.1 lo acepta");
    }
}

// ---------- light ----------

/// Capa de luz `P = (200, 100, 50)/255` con alfa `max P = 200/255`: como recto es `(255, 127,5, 63,75)` con alfa 200/255.
const LUZ_P: &str = "#ff8040c8";

fn luz_sobre(destino: &str) -> Image {
    pinta(&escena(json!(1.1), 8, 8, Some(destino), vec![con(rect(0.0, 0.0, 8.0, 8.0, LUZ_P), "blend", json!("light"))]))
}

#[test]
fn light_sobre_destino_opaco_suma_y_satura() {
    // destino (80,80,80) opaco: min(1, (200+80, 100+80, 50+80)/255) = (255, 180, 130), alfa 255
    px(&luz_sobre("#505050"), 4, 4, [255, 180, 130, 255], 2);
}

#[test]
fn light_sobre_destino_translucido_sube_el_alfa_a_max_canal() {
    // destino (80,80,80) alfa 128: premultiplicado 40,1. Co = (240,1; 140,1; 90,1)/255; Ao = max(128, 240,1) = 240,1
    // recto = (255, 148,8, 95,7), alfa 240 (con `add` del contrato saldria alfa 228)
    px(&luz_sobre("#50505080"), 4, 4, [255, 149, 96, 240], 2);
    // destino (10,10,10) alfa 128: premultiplicado 5,0; Co = (205, 105, 55); Ao = 205
    px(&luz_sobre("#0a0a0a80"), 4, 4, [255, 131, 68, 205], 2);
    // destino (200,150,60) alfa 64: premultiplicado (50,2; 37,6; 15,0); Co = (250,2; 137,6; 65,0); Ao = 250,2
    px(&luz_sobre("#c8963c40"), 4, 4, [255, 140, 66, 250], 2);
}

#[test]
fn light_sobre_vacio_devuelve_la_fuente_y_el_alfa_no_baja() {
    px(&luz_sobre("#00000000"), 4, 4, [255, 128, 64, 200], 1);
    // el alfa del destino nunca baja: destino opaco con alfa 255 sigue en 255
    let p = luz_sobre("#00000000").pixel_premul(4, 4);
    assert!(p[0] <= p[3] && p[1] <= p[3] && p[2] <= p[3], "premultiplicado invalido {p:?}");
}

#[test]
fn light_con_menos_ganancia_no_satura_el_rojo() {
    // P = (100, 50, 25)/255, alfa 100/255 -> recto (255, 127,5, 63,75) alfa 100/255; destino (80,80,80) alfa 128
    // Co = (140,1; 90,1; 65,1); Ao = max(128, 140,1) = 140,1 -> recto (255, 164, 119), alfa 140
    let luz = "#ff804064";
    let img = pinta(&escena(json!(1.1), 8, 8, Some("#50505080"), vec![con(rect(0.0, 0.0, 8.0, 8.0, luz), "blend", json!("light"))]));
    px(&img, 4, 4, [255, 164, 119, 140], 2);
}

// ---------- divide ----------

fn divide_color(destino: &str, color: &str, alfa: f64) -> Image {
    let n = con(con(rect(0.0, 0.0, 8.0, 8.0, color), "blend", json!("divide")), "opacity", json!(alfa));
    pinta(&escena(json!(1.1), 8, 8, Some(destino), vec![n]))
}

#[test]
fn divide_opaco_es_destino_entre_color() {
    // 80/255 / (128/255) = 0,625 -> 159,4
    px(&divide_color("#505050", "#808080", 1.0), 4, 4, [159, 159, 159, 255], 1);
    // color 1 no cambia el destino
    px(&divide_color("#505050", "#ffffff", 1.0), 4, 4, [80, 80, 80, 255], 1);
    // destino (40,120,200), C = (200,100,50)/255: (51, 306 -> 255, 1020 -> 255)
    px(&divide_color("#2878c8", "#c86432", 1.0), 4, 4, [51, 255, 255, 255], 1);
}

#[test]
fn divide_con_cobertura_parcial_pondera_con_a() {
    // Cd = 80/255 = 0,3137; C = (0,784; 0,392; 0,196); a = 128/255 = 0,502: Co = Cd * ((1 - a) + a / C)
    // R: 0,3137 * (0,498 + 0,640) = 0,357 -> 91 ; G: 0,3137 * (0,498 + 1,281) = 0,558 -> 142 ; B: 0,3137 * (0,498 + 2,561) = 0,960 -> 245
    px(&divide_color("#505050", "#c86432", 128.0 / 255.0), 4, 4, [91, 142, 245, 255], 2);
}

#[test]
fn divide_sobre_destino_translucido_sube_el_alfa_a_max_canal() {
    // destino (80,80,80) alfa 128 -> Cd = 0,1575 (premultiplicado, 40,1/255); C = (0,784; 0,392; 0,196), a = 1
    // Co = (0,201; 0,402; 0,804); Ao = max(0,502; 0,804) = 0,804 -> recto (64, 128, 255), alfa 205
    px(&divide_color("#50505080", "#c86432", 1.0), 4, 4, [64, 128, 255, 205], 2);
}

#[test]
fn divide_con_color_cero_borra_hacia_blanco_solo_donde_hay_destino() {
    // c = 0 -> dividir por cero satura a 1 donde Cd > 0; con Cd = 0 queda 0 (no NaN)
    let img = divide_color("#ff000000", "#000000", 1.0);
    px(&img, 4, 4, [0, 0, 0, 0], 0);
    let img = divide_color("#ff0000", "#000000", 1.0);
    px(&img, 4, 4, [255, 0, 0, 255], 0);
}

// ---------- desenfoque con contenido fuera del lienzo ----------

#[test]
fn el_desenfoque_ve_lo_que_cae_fuera_del_lienzo() {
    // semiplano blanco x < 12 (rect de -40 a 12, y de -40 a 80) en un lienzo de 64x32, sigma 4.
    // Columna 0 (centro 0,5): distancia al borde 11,5 -> Phi(11,5/4 = 2,875) = 0,998 -> alfa 254,5.
    // Con el lienzo sin ampliar (v1) el nucleo vería «cero» a la izquierda y la fila 0 daria ~0,55 (140).
    let r = con(rect(-40.0, -40.0, 52.0, 120.0, "#ffffff"), "blur", json!(4.0));
    let img = pinta(&escena(json!(1.1), 64, 32, None, vec![r]));
    px(&img, 0, 16, [255, 255, 255, 254], 2);
    px(&img, 0, 0, [255, 255, 255, 254], 2); // esquina: tambien hay contenido arriba
    px(&img, 31, 16, [0, 0, 0, 0], 1);
    // el borde en x = 12: el pixel contiguo (11) vale Phi(0,125) = 0,5497
    px(&img, 11, 16, [255, 255, 255, 140], 2);
}

#[test]
fn el_desenfoque_ampliado_no_cambia_lo_que_no_toca_el_borde() {
    // el mismo caso que la dorada v1 del borde recto, ahora con 1.1 y 1: identico pixel a pixel
    let n = |v: Value| pinta(&escena(v, 64, 32, Some("#000000"), vec![con(rect(8.0, 8.0, 24.0, 16.0, "#ffffff"), "blur", json!(3.0))]));
    let a = n(json!(1));
    let b = n(json!(1.1));
    assert_eq!(a.data, b.data);
}

#[test]
fn el_desenfoque_de_un_grupo_ve_lo_de_fuera_y_respeta_su_matte_en_el_espacio_del_padre() {
    // grupo desenfocado (sigma 4) con un rect que sale por la izquierda, recortado por un matte inside x in [0, 8)
    let g = json!({ "type": "group", "blur": 4.0, "children": [rect(-40.0, -40.0, 52.0, 120.0, "#ff0000")],
                    "mattes": [{ "source": rect(0.0, 0.0, 8.0, 32.0, "#000000"), "mode": "inside" }] });
    let img = pinta(&escena(json!(1.1), 64, 32, None, vec![g]));
    px(&img, 0, 16, [255, 0, 0, 254], 2); // lo de fuera contribuye
    px(&img, 7, 16, [255, 0, 0, 222], 3); // Phi((12-7,5)/4 = 1,125) = 0,870 -> 222
    px(&img, 8, 16, [0, 0, 0, 0], 0); // el matte corta duro en x = 8
}
