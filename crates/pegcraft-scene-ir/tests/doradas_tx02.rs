//! Doradas sinteticas del aditivo TX02 de `scene_ir` 1.2: la fuente `rgba` (alfa recto) y el filtro `sharp_bilinear` del nodo `image`
//! (docs/formato/scene-ir.md §3.3). Las texturas se generan aqui; los valores esperados son analiticos (se calculan a mano de la formula
//! `t' = clamp((t - 0,5) * s + 0,5, 0, 1)` con `s` pixeles por texel). Tolerancia por canal en niveles de 8 bits, declarada en cada caso.

use pegcraft_scene_ir::{parse, render_con, render_json, Image, Motor};
use serde_json::{json, Value};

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

const NEGRO: [u8; 4] = [0, 0, 0, 255];
const BLANCO: [u8; 4] = [255, 255, 255, 255];
const ROJO: [u8; 4] = [255, 0, 0, 255];
const AZUL: [u8; 4] = [0, 0, 255, 255];

/// Nodo `image` con `rgba` embebido (`texels` en orden de filas, de arriba hacia abajo) y el filtro pedido (`None` = el defecto).
fn textura(w: u32, h: u32, texels: &[[u8; 4]], transform: [f64; 6], filtro: Option<&str>) -> Value {
    assert_eq!(texels.len(), (w * h) as usize);
    let bytes: Vec<u8> = texels.iter().flatten().copied().collect();
    let mut n = json!({ "type": "image", "source": { "rgba": b64(&bytes), "width": w, "height": h }, "transform": transform });
    if let Some(f) = filtro {
        n["filter"] = json!(f);
    }
    n
}

fn con(mut nodo: Value, campo: &str, valor: Value) -> Value {
    nodo[campo] = valor;
    nodo
}

fn escena(w: u32, h: u32, layers: Vec<Value>) -> Value {
    json!({ "scene_ir": 1.2, "canvas": { "width": w, "height": h }, "layers": layers })
}

fn pinta(v: &Value) -> Image {
    render_json(&v.to_string()).expect("la escena debe renderizar")
}

fn px(img: &Image, x: u32, y: u32, esperado: [i32; 4], tol: i32) {
    let got = img.pixel(x, y);
    for c in 0..4 {
        assert!((got[c] as i32 - esperado[c]).abs() <= tol, "pixel ({x},{y}) canal {c}: obtenido {got:?}, esperado {esperado:?}, tolerancia {tol}");
    }
}

fn opaco(c: [u8; 4]) -> [i32; 4] {
    [c[0] as i32, c[1] as i32, c[2] as i32, c[3] as i32]
}

const AFILADO: Option<&str> = Some("sharp_bilinear");

// ---------------------------------------------------------------------------------------------------- el filtro afilado
#[test]
fn con_diez_pixeles_por_texel_la_transicion_dura_un_pixel_y_cae_en_el_borde_del_texel() {
    // 2x1 negro | blanco a 10 px por texel: el borde entre texeles esta en x = 10. t' = clamp((t - 0,5) * 10 + 0,5, 0, 1):
    // pixel 9 (centro 9,5 -> t = 0,95 - 0,5 = 0,45 del texel 0) -> 0 (negro); pixel 10 (t = 0,55) -> 1 (blanco). Un bilineal puro daria 0,45 y 0,55.
    let img = pinta(&escena(20, 4, vec![textura(2, 1, &[NEGRO, BLANCO], [10.0, 0.0, 0.0, 4.0, 0.0, 0.0], AFILADO)]));
    px(&img, 9, 0, opaco(NEGRO), 1);
    px(&img, 10, 0, opaco(BLANCO), 1);
    px(&img, 0, 3, opaco(NEGRO), 0);
    px(&img, 19, 3, opaco(BLANCO), 0);
}

#[test]
fn con_1_5_pixeles_por_texel_el_pixel_sobre_el_borde_vale_la_mitad() {
    // 2x1 negro | blanco a 1,5 px por texel: el borde esta en x = 1,5. Pixel 1 (centro 1,5): t = 1,5/1,5 - 0,5 = 0,5 -> t' = 0,5 -> 127,5 -> 128.
    // Pixel 0 (centro 0,5): t = -1/6 -> texeles -1 y 0 (el borde se repite): negro. Pixel 2 (centro 2,5): t = 1 + 1/6 -> texeles 1 y 2 (repetido): blanco.
    let img = pinta(&escena(4, 2, vec![textura(2, 1, &[NEGRO, BLANCO], [1.5, 0.0, 0.0, 2.0, 0.0, 0.0], AFILADO)]));
    px(&img, 0, 0, opaco(NEGRO), 1);
    px(&img, 1, 0, [128, 128, 128, 255], 1);
    px(&img, 2, 0, opaco(BLANCO), 1);
}

#[test]
fn con_un_pixel_por_texel_es_el_bilineal_normal() {
    // 3x1 [0, 100, 200] de gris a 1 px por texel y una traslacion de medio texel (e = 0,5): el centro del pixel 1 cae en x = 1 -> t = 0,5 del texel 0 -> 50.
    let g = |v: u8| [v, v, v, 255];
    let img = pinta(&escena(4, 1, vec![textura(3, 1, &[g(0), g(100), g(200)], [1.0, 0.0, 0.0, 1.0, 0.5, 0.0], AFILADO)]));
    px(&img, 1, 0, [50, 50, 50, 255], 1);
    px(&img, 2, 0, [150, 150, 150, 255], 1);
}

#[test]
fn la_fila_0_de_la_textura_esta_arriba_y_una_escala_negativa_la_voltea() {
    // 1x2: arriba rojo, abajo azul, a 10 px por texel
    let t = [ROJO, AZUL];
    let normal = pinta(&escena(4, 20, vec![textura(1, 2, &t, [4.0, 0.0, 0.0, 10.0, 0.0, 0.0], AFILADO)]));
    px(&normal, 1, 5, opaco(ROJO), 0);
    px(&normal, 1, 14, opaco(AZUL), 0);
    // determinante negativo: y' = -10 y + 20 -> la fila de abajo queda arriba (el filtro se evalua con la inversa, sin asumir el signo)
    let volteada = pinta(&escena(4, 20, vec![textura(1, 2, &t, [4.0, 0.0, 0.0, -10.0, 0.0, 20.0], AFILADO)]));
    px(&volteada, 1, 5, opaco(AZUL), 0);
    px(&volteada, 1, 14, opaco(ROJO), 0);
}

#[test]
fn fuera_del_rectangulo_de_la_imagen_no_hay_nada() {
    let img = pinta(&escena(8, 8, vec![textura(2, 2, &[ROJO, ROJO, ROJO, ROJO], [2.0, 0.0, 0.0, 2.0, 2.0, 2.0], AFILADO)]));
    px(&img, 2, 2, opaco(ROJO), 0);
    px(&img, 5, 5, opaco(ROJO), 0);
    px(&img, 1, 2, [0, 0, 0, 0], 0);
    px(&img, 6, 5, [0, 0, 0, 0], 0);
    px(&img, 3, 6, [0, 0, 0, 0], 0);
}

// ---------------------------------------------------------------------------------------------------- alfa
#[test]
fn el_alfa_de_la_textura_se_multiplica_por_la_opacidad_del_nodo_y_el_color_no_cambia() {
    // (`Image::pixel` devuelve el color recto: el color no cambia, solo el alfa)
    // rojo opaco con opacity 0,44 -> alfa 112 (= 0,44 * 255)
    let n = con(textura(1, 1, &[ROJO], [4.0, 0.0, 0.0, 4.0, 0.0, 0.0], AFILADO), "opacity", json!(0.44));
    px(&pinta(&escena(4, 4, vec![n])), 2, 2, [255, 0, 0, 112], 1);
    // rojo con alfa 128 en el archivo y opacity 0,5 -> alfa 64 (0,50196 * 0,5 * 255)
    let n = con(textura(1, 1, &[[255, 0, 0, 128]], [4.0, 0.0, 0.0, 4.0, 0.0, 0.0], AFILADO), "opacity", json!(0.5));
    px(&pinta(&escena(4, 4, vec![n])), 2, 2, [255, 0, 0, 64], 1);
}

#[test]
fn el_filtro_mezcla_premultiplicado_un_texel_transparente_no_tine_al_vecino() {
    // 2x1 rojo opaco | azul TRANSPARENTE a 1,5 px por texel: el pixel 1 mezcla al 50 %. Premultiplicado: R = 0,5, B = 0, A = 0,5 -> color recto (255, 0, 0), alfa 128.
    // Sin premultiplicar saldria el color recto (127, 0, 127): el azul invisible del texel no cuenta.
    let img = pinta(&escena(4, 2, vec![textura(2, 1, &[ROJO, [0, 0, 255, 0]], [1.5, 0.0, 0.0, 2.0, 0.0, 0.0], AFILADO)]));
    px(&img, 1, 0, [255, 0, 0, 128], 1);
}

#[test]
fn el_filtro_de_area_tambien_lee_el_alfa_de_la_fuente_rgba() {
    // un texel blanco con alfa 128 a 4 px: cobertura 1 x alfa 0,50196 -> color recto blanco, alfa 128
    let img = pinta(&escena(4, 4, vec![textura(1, 1, &[[255, 255, 255, 128]], [4.0, 0.0, 0.0, 4.0, 0.0, 0.0], None)]));
    px(&img, 1, 1, [255, 255, 255, 128], 1);
    px(&img, 0, 3, [255, 255, 255, 128], 1);
}

// ---------------------------------------------------------------------------------------------------- compatibilidad y rutas
#[test]
fn sin_filter_es_el_promedio_de_area_y_la_fuente_rgb_sigue_igual() {
    let t = [ROJO, AZUL, BLANCO, NEGRO];
    let m = [3.3, 0.0, 0.0, 2.7, 0.4, 0.6];
    let sin = pinta(&escena(10, 8, vec![textura(2, 2, &t, m, None)]));
    let area = pinta(&escena(10, 8, vec![textura(2, 2, &t, m, Some("area"))]));
    assert_eq!(sin.data, area.data);
    let afilado = pinta(&escena(10, 8, vec![textura(2, 2, &t, m, AFILADO)]));
    assert_ne!(sin.data, afilado.data, "el afilado no es el promedio de area");
}

#[test]
fn la_ruta_rapida_y_la_lenta_dan_el_mismo_byte_tambien_con_giro() {
    let t = [ROJO, AZUL, BLANCO, NEGRO, [10, 200, 30, 90], [250, 120, 5, 255]];
    for m in [[3.3, 0.0, 0.0, 2.7, 4.4, 5.6], [2.9, 1.3, -1.1, 3.1, 9.0, 2.0], [-3.0, 0.0, 0.0, 3.0, 20.0, 1.0]] {
        let sc = parse(&escena(24, 20, vec![textura(3, 2, &t, m, AFILADO)]).to_string()).unwrap();
        let (a, b) = (render_con(&sc, Motor::Rapido).unwrap(), render_con(&sc, Motor::Lento).unwrap());
        assert_eq!(a.data, b.data, "{m:?}");
    }
}

#[test]
fn la_validacion_rechaza_lo_que_no_cuadra() {
    let ok = textura(2, 1, &[NEGRO, BLANCO], [1.0, 0.0, 0.0, 1.0, 0.0, 0.0], AFILADO);
    assert!(parse(&escena(4, 4, vec![ok.clone()]).to_string()).is_ok());
    let mut dos = ok.clone();
    dos["source"]["rgb"] = json!("AAAAAAAA");
    let mut corto = ok.clone();
    corto["source"]["rgba"] = json!("AAAA");
    let mut sin_tam = ok.clone();
    sin_tam["source"].as_object_mut().unwrap().remove("width");
    let desconocido = con(ok.clone(), "filter", json!("bicubico"));
    for (mala, trozo) in [(dos, "exactamente uno"), (corto, "source.rgba"), (sin_tam, "`rgba` requiere"), (desconocido, "bicubico")] {
        let e = parse(&escena(4, 4, vec![mala]).to_string()).err().expect("debe rechazarse");
        assert!(e.contains(trozo), "{e}");
    }
}
