//! Doradas sinteticas de `scene_ir` v1.2: el nodo `image` (reglas BMP01 y BMP02 de `docs/formato/scene-ir.md` §3.3).
//!
//! Las imagenes se generan aqui (cuadrantes de colores, tableros de blanco y negro, un PNG escrito con `png`); los valores esperados son
//! analiticos: el promedio de area exacto de una funcion constante por texel. Tolerancia por canal en niveles de 8 bits, declarada en cada caso.

use pegcraft_scene_ir::{parse, parse_en, render_json, render_json_en, Image, Motor};
use serde_json::{json, Value};

const ROJO: [u8; 3] = [255, 0, 0];
const VERDE: [u8; 3] = [0, 255, 0];
const AZUL: [u8; 3] = [0, 0, 255];
const AMARILLO: [u8; 3] = [255, 255, 0];
const BLANCO: [u8; 3] = [255, 255, 255];
const NEGRO: [u8; 3] = [0, 0, 0];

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

/// Nodo `image` con `rgb` embebido (`colores` en orden de filas, de arriba hacia abajo).
fn imagen(w: u32, h: u32, colores: &[[u8; 3]], transform: [f64; 6]) -> Value {
    assert_eq!(colores.len(), (w * h) as usize);
    let bytes: Vec<u8> = colores.iter().flatten().copied().collect();
    json!({ "type": "image", "source": { "rgb": b64(&bytes), "width": w, "height": h }, "transform": transform })
}

fn con(mut nodo: Value, campo: &str, valor: Value) -> Value {
    nodo[campo] = valor;
    nodo
}

fn escena(version: Value, w: u32, h: u32, fondo: Option<&str>, layers: Vec<Value>) -> Value {
    let mut canvas = json!({ "width": w, "height": h });
    if let Some(f) = fondo {
        canvas["background"] = json!(f);
    }
    json!({ "scene_ir": version, "canvas": canvas, "layers": layers })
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

fn opaco(c: [u8; 3]) -> [i32; 4] {
    [c[0] as i32, c[1] as i32, c[2] as i32, 255]
}

// ---------------------------------------------------------------------------------------------------- BMP01: colocacion

#[test]
fn bmp01_ampliacion_entera_pone_cada_texel_en_su_cuadrado_y_deja_transparente_lo_de_fuera() {
    // 2x2 (rojo verde / azul amarillo) x10 con origen en (5, 5): cada texel es un cuadrado de 10x10; tolerancia 0
    let e = escena(json!(1.2), 30, 30, None, vec![imagen(2, 2, &[ROJO, VERDE, AZUL, AMARILLO], [10.0, 0.0, 0.0, 10.0, 5.0, 5.0])]);
    let img = pinta(&e);
    px(&img, 5, 5, opaco(ROJO), 0);
    px(&img, 14, 14, opaco(ROJO), 0);
    px(&img, 15, 5, opaco(VERDE), 0);
    px(&img, 24, 14, opaco(VERDE), 0);
    px(&img, 5, 15, opaco(AZUL), 0);
    px(&img, 24, 24, opaco(AMARILLO), 0);
    px(&img, 4, 5, [0, 0, 0, 0], 0);
    px(&img, 5, 4, [0, 0, 0, 0], 0);
    px(&img, 25, 25, [0, 0, 0, 0], 0);
}

#[test]
fn bmp01_el_origen_de_la_imagen_es_arriba_a_la_izquierda_y_no_se_voltea() {
    // una marca blanca de 1 texel arriba a la izquierda de una imagen negra de 4x3 a escala 1
    let mut c = vec![NEGRO; 12];
    c[0] = BLANCO;
    let img = pinta(&escena(json!(1.2), 6, 5, None, vec![imagen(4, 3, &c, [1.0, 0.0, 0.0, 1.0, 1.0, 1.0])]));
    px(&img, 1, 1, opaco(BLANCO), 0);
    px(&img, 2, 1, opaco(NEGRO), 0);
    px(&img, 1, 3, opaco(NEGRO), 0);
    px(&img, 4, 3, opaco(NEGRO), 0);
}

#[test]
fn bmp01_la_imagen_a_tamano_natural_es_la_copia_pixel_a_pixel() {
    // 7x5 de colores distintos a escala 1 con desplazamiento entero: tolerancia 0
    let mut c = Vec::new();
    for j in 0..5u8 {
        for i in 0..7u8 {
            c.push([i * 30 + 3, j * 50 + 7, (i * 17 + j * 29) % 251]);
        }
    }
    let img = pinta(&escena(json!(1.2), 10, 8, None, vec![imagen(7, 5, &c, [1.0, 0.0, 0.0, 1.0, 2.0, 1.0])]));
    for j in 0..5u32 {
        for i in 0..7u32 {
            px(&img, i + 2, j + 1, opaco(c[(j * 7 + i) as usize]), 0);
        }
    }
    px(&img, 1, 1, [0, 0, 0, 0], 0);
    px(&img, 9, 1, [0, 0, 0, 0], 0);
}

#[test]
fn el_tamano_local_width_height_cambia_el_tamano_antes_de_la_transformacion() {
    // imagen de 2x1 declarada de 20x10 locales, a escala 0,5: ocupa 10x5 px; mitad roja, mitad azul
    let n = con(con(imagen(2, 1, &[ROJO, AZUL], [0.5, 0.0, 0.0, 0.5, 0.0, 0.0]), "width", json!(20)), "height", json!(10));
    let img = pinta(&escena(json!(1.2), 16, 8, None, vec![n]));
    px(&img, 0, 0, opaco(ROJO), 0);
    px(&img, 4, 4, opaco(ROJO), 0);
    px(&img, 5, 0, opaco(AZUL), 0);
    px(&img, 9, 4, opaco(AZUL), 0);
    px(&img, 10, 0, [0, 0, 0, 0], 0);
    px(&img, 0, 5, [0, 0, 0, 0], 0);
}

#[test]
fn una_escala_negativa_voltea_la_imagen() {
    // x' = -10 x + 20: el texel 0 (rojo) queda a la derecha y el 1 (azul) a la izquierda
    let img = pinta(&escena(json!(1.2), 20, 4, None, vec![imagen(2, 1, &[ROJO, AZUL], [-10.0, 0.0, 0.0, 4.0, 20.0, 0.0])]));
    px(&img, 0, 0, opaco(AZUL), 0);
    px(&img, 9, 3, opaco(AZUL), 0);
    px(&img, 10, 0, opaco(ROJO), 0);
    px(&img, 19, 3, opaco(ROJO), 0);
}

// ---------------------------------------------------------------------------------------------------- BMP02: promedio de area exacto

#[test]
fn bmp02_el_borde_entre_texeles_mezcla_con_la_fraccion_de_area_exacta() {
    // blanco | negro, cada texel de 5,25 px: el borde cae en x = 5,25 y el pixel 5 vale 25 % blanco (64 de 255)
    let e = escena(json!(1.2), 12, 2, None, vec![imagen(2, 1, &[BLANCO, NEGRO], [5.25, 0.0, 0.0, 2.0, 0.0, 0.0])]);
    let img = pinta(&e);
    px(&img, 0, 0, opaco(BLANCO), 0);
    px(&img, 4, 0, opaco(BLANCO), 0);
    px(&img, 5, 0, opaco([64, 64, 64]), 1); // 0,25 * 255 = 63,75
    px(&img, 6, 1, opaco(NEGRO), 0);
    // el borde exterior: el pixel 10 cubre 0,5 px de imagen negra (10,5 = 2 * 5,25): alfa 128, color negro
    px(&img, 10, 0, [0, 0, 0, 128], 1);
    px(&img, 11, 0, [0, 0, 0, 0], 0);
}

#[test]
fn bmp02_el_borde_de_una_ampliacion_grande_sigue_la_fraccion_de_area() {
    // tablero de 3 texeles (blanco negro blanco) con texel de 110,77 px (la geometria de la regla, con otra imagen): el pixel 110 mezcla 0,77 de blanco
    let k = 110.77;
    let e = escena(json!(1.2), 340, 2, None, vec![imagen(3, 1, &[BLANCO, NEGRO, BLANCO], [k, 0.0, 0.0, 2.0, 0.0, 0.0])]);
    let img = pinta(&e);
    px(&img, 50, 0, opaco(BLANCO), 0);
    px(&img, 110, 0, opaco([(0.77 * 255.0f64).round() as u8; 3]), 1); // 0,77 * 255 = 196,35
    px(&img, 150, 0, opaco(NEGRO), 0);
    // el borde negro -> blanco cae en 221,54: el pixel 221 vale 0,54 de negro y 0,46 de blanco
    px(&img, 221, 0, opaco([(0.46 * 255.0f64).round() as u8; 3]), 1);
    px(&img, 300, 0, opaco(BLANCO), 0);
}

#[test]
fn bmp02_la_reduccion_de_un_tablero_da_gris_uniforme_sin_aliasing() {
    // tablero 4x4 de texeles de 1 px a escala 0,5: cada pixel promedia 2x2 texeles (dos blancos y dos negros) = 127,5 -> 128
    let mut c = Vec::new();
    for j in 0..4 {
        for i in 0..4 {
            c.push(if (i + j) % 2 == 0 { BLANCO } else { NEGRO });
        }
    }
    let img = pinta(&escena(json!(1.2), 2, 2, None, vec![imagen(4, 4, &c, [0.5, 0.0, 0.0, 0.5, 0.0, 0.0])]));
    for y in 0..2 {
        for x in 0..2 {
            px(&img, x, y, opaco([128, 128, 128]), 1);
        }
    }
}

#[test]
fn bmp02_un_texel_negro_entre_blancos_reducido_no_se_pierde() {
    // 1 negro en 5 texeles (blanco x4, negro): a escala 0,2 el pixel unico promedia 4/5 de blanco = 204
    let img = pinta(&escena(json!(1.2), 1, 1, None, vec![imagen(5, 1, &[BLANCO, BLANCO, BLANCO, BLANCO, NEGRO], [0.2, 0.0, 0.0, 1.0, 0.0, 0.0])]));
    px(&img, 0, 0, opaco([204, 204, 204]), 1);
}

#[test]
fn la_imagen_girada_conserva_el_area_y_su_centro_es_pleno() {
    // un texel rojo de 10x10 girado 30 grados alrededor del centro del lienzo (20, 20): la suma de alfas es el area (100 px) y el centro es opaco
    let (c, s) = (30f64.to_radians().cos(), 30f64.to_radians().sin());
    let (cx, cy) = (20.0, 20.0);
    // x' = c x - s y + e ; y' = s x + c y + f, con el centro de la imagen (5, 5) llevado a (cx, cy)
    let (e, f) = (cx - (c * 5.0 - s * 5.0), cy - (s * 5.0 + c * 5.0));
    let img = pinta(&escena(json!(1.2), 40, 40, None, vec![imagen(1, 1, &[ROJO], [c, s, -s, c, e, f]).with_size(10.0, 10.0)]));
    let area: f64 = (0..40 * 40).map(|k| img.data[k * 4 + 3] as f64 / 255.0).sum();
    assert!((area - 100.0).abs() < 1.0, "area {area}");
    px(&img, 20, 20, opaco(ROJO), 0);
    px(&img, 0, 0, [0, 0, 0, 0], 0);
}

trait ConTamano {
    fn with_size(self, w: f64, h: f64) -> Value;
}
impl ConTamano for Value {
    fn with_size(self, w: f64, h: f64) -> Value {
        con(con(self, "width", json!(w)), "height", json!(h))
    }
}

#[test]
fn un_giro_de_90_grados_coloca_los_texeles_donde_toca() {
    // 2x1 (rojo azul), x' = -y + 4, y' = x * 2: gira 90 grados (con escala); el rojo queda arriba, el azul abajo
    // texel 0: x in [0,1] -> y' in [0,2]; texel 1: y' in [2,4]; y in [0,1] -> x' in [3,4]
    let img = pinta(&escena(json!(1.2), 6, 6, None, vec![imagen(2, 1, &[ROJO, AZUL], [0.0, 2.0, -1.0, 0.0, 4.0, 0.0])]));
    px(&img, 3, 0, opaco(ROJO), 0);
    px(&img, 3, 1, opaco(ROJO), 0);
    px(&img, 3, 2, opaco(AZUL), 0);
    px(&img, 3, 3, opaco(AZUL), 0);
    px(&img, 2, 0, [0, 0, 0, 0], 0);
    px(&img, 4, 0, [0, 0, 0, 0], 0);
}

// ---------------------------------------------------------------------------------------------------- opacidad, alfa, mezcla y mattes

#[test]
fn la_opacidad_40_da_alfa_102_y_conserva_el_color() {
    // BMP01: opacity 40 % -> (255, 255, 255, 102) exacto, color recto
    let n = con(imagen(1, 1, &[BLANCO], [4.0, 0.0, 0.0, 4.0, 0.0, 0.0]), "opacity", json!(0.4));
    let img = pinta(&escena(json!(1.2), 4, 4, None, vec![n]));
    px(&img, 0, 0, [255, 255, 255, 102], 0);
    px(&img, 3, 3, [255, 255, 255, 102], 0);
}

#[test]
fn una_imagen_con_opacidad_sobre_un_fondo_se_compone_con_normal() {
    // blanco al 40 % sobre gris 0x80: 0,4 * 255 + 0,6 * 128 = 178,8
    let n = con(imagen(1, 1, &[BLANCO], [4.0, 0.0, 0.0, 4.0, 0.0, 0.0]), "opacity", json!(0.4));
    let img = pinta(&escena(json!(1.2), 4, 4, Some("#808080"), vec![n]));
    px(&img, 1, 1, [179, 179, 179, 255], 1);
}

#[test]
fn el_alfa_del_png_no_se_lee() {
    // BMP02: el canal alfa de la fuente no se lee; un PNG con alfa 0 se dibuja opaco
    let dir = std::env::temp_dir().join(format!("pegcraft_ir12_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let ruta = dir.join("trans.png");
    {
        let f = std::fs::File::create(&ruta).unwrap();
        let mut enc = png::Encoder::new(std::io::BufWriter::new(f), 2, 1);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        let mut w = enc.write_header().unwrap();
        w.write_image_data(&[255, 0, 0, 0, 0, 0, 255, 128]).unwrap();
    }
    let doc = json!({ "scene_ir": 1.2, "canvas": { "width": 4, "height": 2 },
        "layers": [{ "type": "image", "source": { "path": "trans.png" }, "transform": [2.0, 0.0, 0.0, 2.0, 0.0, 0.0] }] });
    let img = render_json_en(&doc.to_string(), Motor::Rapido, Some(&dir)).unwrap();
    px(&img, 0, 0, opaco(ROJO), 0);
    px(&img, 2, 1, opaco(AZUL), 0);
    // sin carpeta base, una fuente `path` es un error claro
    let e = parse(&doc.to_string()).err().expect("sin base");
    assert!(e.contains("source.path"), "{e}");
    let lento = render_json_en(&doc.to_string(), Motor::Lento, Some(&dir)).unwrap();
    assert_eq!(img.data, lento.data);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn la_imagen_acepta_matte_y_mezcla_multiply() {
    // imagen blanca 8x8 con matte `inside` de la mitad izquierda y multiply sobre naranja 0xff8000: solo la mitad izquierda queda
    let matte = json!({ "type": "shape", "geometry": { "rect": { "x": 0, "y": 0, "width": 4, "height": 8 } }, "fill": { "paint": { "type": "solid", "color": "#000000" } } });
    let n = con(con(imagen(1, 1, &[[128, 128, 128]], [8.0, 0.0, 0.0, 8.0, 0.0, 0.0]), "mattes", json!([{ "source": matte, "mode": "inside" }])), "blend", json!("multiply"));
    let img = pinta(&escena(json!(1.2), 8, 8, Some("#ff8000"), vec![n]));
    px(&img, 1, 1, [128, 64, 0, 255], 1); // 255*128/255, 128*128/255 = 64,25
    px(&img, 6, 1, [255, 128, 0, 255], 0);
}

// ---------------------------------------------------------------------------------------------------- version y validacion

#[test]
fn una_imagen_en_un_documento_anterior_a_la_1_2_es_un_error_de_validacion() {
    for v in [json!(1), json!(1.1)] {
        let e = render_json(&escena(v, 4, 4, None, vec![imagen(1, 1, &[ROJO], [1.0, 0.0, 0.0, 1.0, 0.0, 0.0])]).to_string()).err().expect("debia fallar");
        assert!(e.contains("layers[0]") && e.contains("image") && e.contains("1.2"), "{e}");
    }
}

#[test]
fn un_documento_1_1_y_el_mismo_como_1_2_rinden_igual() {
    let forma = json!({ "type": "shape", "geometry": { "ellipse": { "cx": 8, "cy": 8, "rx": 6, "ry": 4 } },
                         "fill": { "paint": { "type": "solid", "color": "#336699" } }, "blur": 1.5, "blend": "light" });
    let a = pinta(&escena(json!(1.1), 16, 16, Some("#203040"), vec![forma.clone()]));
    let b = pinta(&escena(json!(1.2), 16, 16, Some("#203040"), vec![forma]));
    assert_eq!(a.data, b.data);
}

#[test]
fn la_validacion_de_la_fuente_dice_donde_esta_el_error() {
    let ok = imagen(2, 1, &[ROJO, AZUL], [1.0, 0.0, 0.0, 1.0, 0.0, 0.0]);
    let casos: Vec<(Value, &str)> = vec![
        (con(ok.clone(), "source", json!({ "rgb": "AAAA", "width": 2, "height": 1 })), "source.rgb"),                       // 3 bytes, faltan
        (con(ok.clone(), "source", json!({ "rgb": "AAAA" })), "width"),
        (con(ok.clone(), "source", json!({ "path": "a.png", "rgb": "AAAA", "width": 1, "height": 1 })), "exactamente uno"),
        (con(ok.clone(), "source", json!({ "width": 1 })), "exactamente uno"),
        (con(ok.clone(), "source", json!({ "path": "../fuera.png" })), "source.path"),
        (con(ok.clone(), "source", json!({ "path": "/abs.png" })), "source.path"),
        (con(ok.clone(), "source", json!({ "path": "a.png", "width": 2 })), "solo van con"),
        (con(ok.clone(), "source", json!({ "rgb": "AAAA", "width": 0, "height": 1 })), "fuera de rango"),
        (con(ok.clone(), "source", json!({ "rgb": "AA=A", "width": 1, "height": 1 })), "base64"),
        (con(ok.clone(), "width", json!(0)), "layers[0].width"),
        (con(ok.clone(), "height", json!(-1)), "layers[0].height"),
        (con(ok.clone(), "id", json!(3)), "JSON invalido"),
        (con(ok.clone(), "color", json!("#fff")), "JSON invalido"), // campo desconocido
    ];
    for (nodo, esperado) in casos {
        let e = render_json(&escena(json!(1.2), 4, 4, None, vec![nodo.clone()]).to_string()).err().unwrap_or_else(|| panic!("debia fallar: {nodo}"));
        assert!(e.contains(esperado), "{e} (esperaba {esperado:?})");
    }
}

#[test]
fn una_imagen_con_matriz_singular_no_dibuja_nada_y_no_es_error() {
    let img = pinta(&escena(json!(1.2), 4, 4, Some("#102030"), vec![imagen(1, 1, &[ROJO], [0.0, 0.0, 0.0, 0.0, 1.0, 1.0])]));
    px(&img, 1, 1, [16, 32, 48, 255], 0);
}

#[test]
fn parse_en_acepta_una_escena_sin_imagenes_con_cualquier_base() {
    let e = escena(json!(1.2), 2, 2, None, vec![]).to_string();
    assert!(parse_en(&e, Some(std::path::Path::new("."))).is_ok());
    assert!(parse(&e).is_ok());
}
