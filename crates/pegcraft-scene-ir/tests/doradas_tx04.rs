//! Doradas sinteticas del aditivo TX04 de `scene_ir` 1.2: el filtro `sharp_box` (afilado por eje, promedio de caja en la reduccion) y `repeat: "tile"` del nodo
//! `image` (docs/formato/scene-ir.md §3.3). Texturas y valores esperados analiticos, generados aqui; tolerancia por canal en niveles de 8 bits, declarada en cada caso.

use pegcraft_scene_ir::{parse, render_con, Image, Motor};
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

/// Nodo `image` con `rgba` embebido (filas de arriba hacia abajo), el filtro `sharp_box` y, si `tile`, `repeat: "tile"`.
fn textura(w: u32, h: u32, texels: &[[u8; 4]], transform: [f64; 6], tile: bool) -> Value {
    assert_eq!(texels.len(), (w * h) as usize);
    let bytes: Vec<u8> = texels.iter().flatten().copied().collect();
    let mut n = json!({ "type": "image", "source": { "rgba": b64(&bytes), "width": w, "height": h }, "transform": transform, "filter": "sharp_box" });
    if tile {
        n["repeat"] = json!("tile");
    }
    n
}

fn escena(w: u32, h: u32, layers: Vec<Value>) -> Value {
    json!({ "scene_ir": 1.2, "canvas": { "width": w, "height": h }, "layers": layers })
}

fn pinta(v: &Value) -> Image {
    let sc = parse(&v.to_string()).expect("la escena debe validar");
    let (a, b) = (render_con(&sc, Motor::Rapido).unwrap(), render_con(&sc, Motor::Lento).unwrap());
    assert_eq!(a.data, b.data, "la ruta rapida y la lenta deben dar el mismo byte");
    a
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

// ---------------------------------------------------------------------------------------------------- mosaico
#[test]
fn el_mosaico_repite_la_imagen_con_la_misma_matriz_a_los_dos_lados() {
    // 2x1 negro | blanco a 4 px por texel: la imagen mide 8 px y se repite. Pixeles interiores: 1 negro, 5 blanco, 9 negro, 13 blanco; y a la izquierda (e = -3) tambien.
    let img = pinta(&escena(16, 4, vec![textura(2, 1, &[NEGRO, BLANCO], [4.0, 0.0, 0.0, 4.0, 0.0, 0.0], true)]));
    for (x, c) in [(1, NEGRO), (5, BLANCO), (9, NEGRO), (13, BLANCO), (8, NEGRO), (7, BLANCO)] {
        px(&img, x, 2, opaco(c), 0);
    }
    let izq = pinta(&escena(16, 4, vec![textura(2, 1, &[NEGRO, BLANCO], [4.0, 0.0, 0.0, 4.0, -13.0, 0.0], true)]));
    // con e = -13 el negro ocupa [-13, -9], [-5, -1], [3, 7], [11, 15] y el blanco [-9, -5], [-1, 3], [7, 11]: el mosaico sigue a la izquierda del origen.
    px(&izq, 1, 0, opaco(BLANCO), 0);
    px(&izq, 5, 0, opaco(NEGRO), 0);
    px(&izq, 8, 0, opaco(BLANCO), 0);
    px(&izq, 12, 0, opaco(NEGRO), 0);
}

#[test]
fn sin_mosaico_lo_de_fuera_de_la_imagen_es_transparente() {
    let img = pinta(&escena(16, 4, vec![textura(2, 1, &[NEGRO, BLANCO], [4.0, 0.0, 0.0, 4.0, 0.0, 0.0], false)]));
    px(&img, 5, 2, opaco(BLANCO), 0);
    px(&img, 9, 2, [0, 0, 0, 0], 0);
    px(&img, 13, 2, [0, 0, 0, 0], 0);
}

#[test]
fn el_mosaico_con_el_borde_entre_imagenes_dura_un_pixel() {
    // en x = 8 (fin de la primera imagen) el afilado cambia de blanco a negro sin mezcla: el pixel 7 es blanco y el 8 negro.
    let img = pinta(&escena(16, 2, vec![textura(2, 1, &[NEGRO, BLANCO], [4.0, 0.0, 0.0, 4.0, 0.0, 0.0], true)]));
    px(&img, 7, 0, opaco(BLANCO), 1);
    px(&img, 8, 0, opaco(NEGRO), 1);
}

// ---------------------------------------------------------------------------------------------------- matriz completa
#[test]
fn el_espejo_en_x_voltea_la_imagen() {
    // [-4 0 0 4 8 0]: la imagen 2x1 ocupa [0, 8] espejada: el negro (texel 0) queda a la derecha.
    let img = pinta(&escena(8, 2, vec![textura(2, 1, &[NEGRO, BLANCO], [-4.0, 0.0, 0.0, 4.0, 8.0, 0.0], false)]));
    px(&img, 1, 0, opaco(BLANCO), 0);
    px(&img, 6, 0, opaco(NEGRO), 0);
}

#[test]
fn el_giro_de_90_grados_pone_el_eje_x_de_la_imagen_hacia_abajo() {
    // [0 4 -4 0 4 0]: x' = 4 - 4y, y' = 4x. El texel 0 (negro) queda en las filas 0..4 y el 1 (blanco) en las 4..8; el ancho de la imagen pasa a ser de 1 texel de alto = 4 px.
    let img = pinta(&escena(4, 8, vec![textura(2, 1, &[NEGRO, BLANCO], [0.0, 4.0, -4.0, 0.0, 4.0, 0.0], false)]));
    px(&img, 1, 1, opaco(NEGRO), 0);
    px(&img, 2, 6, opaco(BLANCO), 0);
    px(&img, 2, 5, opaco(BLANCO), 0);
}

#[test]
fn el_sesgo_de_la_matriz_corre_las_filas_en_x() {
    // 1x2 (una columna, arriba negro y abajo blanco) con x' = 4 x + 3 y, y' = 4 y: el sesgo ata x' a y. En la fila de pantalla 2 (centro 2,5; y = 0,625) la imagen
    // ocupa x' en [1,875; 5,875]: las columnas 2 a 5, no las 0 a 3 que daria la matriz traspuesta. Es el texel de arriba (negro).
    let img = pinta(&escena(16, 12, vec![textura(1, 2, &[NEGRO, BLANCO], [4.0, 0.0, 3.0, 4.0, 0.0, 0.0], false)]));
    let columnas: Vec<u32> = (0..16).filter(|&x| img.pixel(x, 2)[3] > 0).collect();
    assert_eq!(columnas, vec![2, 3, 4, 5], "{columnas:?}");
    px(&img, 3, 2, opaco(NEGRO), 0);
    // y en la fila 6 (y = 1,625, texel de abajo, blanco): x' en [5,875 ... ] -> centro 6,5 -> x' en [4,875; 8,875] -> columnas 5 a 8
    let abajo: Vec<u32> = (0..16).filter(|&x| img.pixel(x, 6)[3] > 0).collect();
    assert_eq!(abajo, vec![5, 6, 7, 8], "{abajo:?}");
    px(&img, 6, 6, opaco(BLANCO), 0);
}

// ---------------------------------------------------------------------------------------------------- filtro por eje
#[test]
fn con_mas_de_un_pixel_por_texel_es_el_afilado_de_tx02_y_con_menos_el_promedio_de_caja() {
    // 4x1 negro|blanco|negro|blanco a 0,5 px por texel: cada pixel cubre 2 texeles (un periodo del patron) -> gris medio, no 0 ni 255 (el muestreo puntual daria 0 o 255).
    let t = [NEGRO, BLANCO, NEGRO, BLANCO];
    let img = pinta(&escena(8, 2, vec![textura(4, 1, &t, [0.5, 0.0, 0.0, 0.5, 0.0, 0.0], true)]));
    for x in 0..8 {
        px(&img, x, 0, [128, 128, 128, 255], 6);
    }
    // a 10 px por texel (s > 1) la transicion es dura: el pixel del lado negro es negro y el del blanco blanco
    let ampl = pinta(&escena(40, 2, vec![textura(4, 1, &t, [10.0, 0.0, 0.0, 10.0, 0.0, 0.0], true)]));
    px(&ampl, 9, 0, opaco(NEGRO), 1);
    px(&ampl, 10, 0, opaco(BLANCO), 1);
}

#[test]
fn con_un_eje_bajo_un_pixel_por_texel_se_promedia_la_caja_tambien_en_el_otro_eje() {
    // 4x1 a (0,5 en x, 8 en y): el eje x esta reducido y el y ampliado; el resultado es gris medio a lo largo de x y constante en y (la imagen es de una fila).
    let t = [NEGRO, BLANCO, NEGRO, BLANCO];
    let img = pinta(&escena(8, 8, vec![textura(4, 1, &t, [0.5, 0.0, 0.0, 8.0, 0.0, 0.0], true)]));
    px(&img, 3, 1, [128, 128, 128, 255], 6);
    px(&img, 3, 6, [128, 128, 128, 255], 6);
}

// ---------------------------------------------------------------------------------------------------- validacion
#[test]
fn el_mosaico_exige_el_filtro_sharp_box() {
    let mut n = textura(2, 1, &[NEGRO, BLANCO], [1.0, 0.0, 0.0, 1.0, 0.0, 0.0], true);
    assert!(parse(&escena(4, 4, vec![n.clone()]).to_string()).is_ok());
    for f in ["area", "sharp_bilinear"] {
        n["filter"] = json!(f);
        let e = parse(&escena(4, 4, vec![n.clone()]).to_string()).err().expect("debe rechazarse");
        assert!(e.contains("repeat") && e.contains("sharp_box"), "{e}");
    }
    n["filter"] = json!("sharp_box");
    n["repeat"] = json!("espejo");
    assert!(parse(&escena(4, 4, vec![n]).to_string()).is_err());
}

#[test]
fn una_matriz_singular_no_pinta_nada_ni_con_mosaico() {
    let img = pinta(&escena(8, 4, vec![textura(2, 1, &[NEGRO, BLANCO], [0.0, 0.0, 0.0, 0.0, 0.0, 0.0], true)]));
    px(&img, 3, 2, [0, 0, 0, 0], 0);
}
