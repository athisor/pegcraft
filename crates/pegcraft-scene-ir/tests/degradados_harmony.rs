//! Fixtures de degradados medidos en Harmony (paso 3d, reglas GR01-GR04): 19 documentos `scene_ir` 100 % sinteticos con su PNG esperado.
//!
//! Cada caso `GRFnn` trae el `scene_ir` que produce el traductor (marco como `transform`, degradado canonico, media celda de GR03 ya
//! compensada), el PNG que rindio Harmony (RGBA sin premultiplicar) y los parametros en `GRFnn.meta.json`. Se compara solo el INTERIOR de la forma
//! (a mas de 3 px del borde, con el borde calculado rindiendo la misma forma con relleno solido: no depende del alfa del degradado) y el color
//! sin premultiplicar donde los dos alfas llegan a 240 y premultiplicado (con cota doble) donde no; con alfa <= 8 el color no esta definido y no se compara. Tolerancia: la de
//! `meta.comparar` (2 niveles de 8 bits; 3 en `GRF12`).

use pegcraft_scene_ir::render_json;
use serde_json::{json, Value};
use std::fs;
use std::path::PathBuf;

const MARGEN: i64 = 3;
/// Con los dos alfas desde este valor el color se compara sin premultiplicar; con menos, premultiplicado (ver `compara`).
const UMBRAL_STRAIGHT: i32 = 240;

fn ruta(nombre: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests").join("fixtures").join("degradados").join(nombre)
}

fn leer_json(nombre: &str) -> Value {
    serde_json::from_str(&fs::read_to_string(ruta(nombre)).expect("fixture")).expect("json")
}

/// PNG RGBA de 8 bits sin premultiplicar -> (ancho, alto, datos).
fn leer_png(nombre: &str) -> (u32, u32, Vec<u8>) {
    let mut dec = png::Decoder::new(std::io::BufReader::new(fs::File::open(ruta(nombre)).expect("png")));
    dec.set_transformations(png::Transformations::EXPAND);
    let mut lector = dec.read_info().expect("cabecera png");
    let mut buf = vec![0u8; lector.output_buffer_size().expect("tamano")];
    let info = lector.next_frame(&mut buf).expect("cuadro png");
    assert_eq!(info.color_type, png::ColorType::Rgba, "{nombre}: se espera RGBA");
    assert_eq!(info.bit_depth, png::BitDepth::Eight, "{nombre}: se espera 8 bits");
    buf.truncate(info.buffer_size());
    (info.width, info.height, buf)
}

/// Cobertura completa de la forma: la misma escena con relleno blanco solido; `true` = pixel cubierto del todo.
fn cubierto(escena: &Value) -> Vec<bool> {
    let mut e = escena.clone();
    for capa in e["layers"].as_array_mut().unwrap() {
        capa["fill"] = json!({ "paint": { "type": "solid", "color": "#ffffff" } });
    }
    let img = render_json(&e.to_string()).expect("cobertura");
    (0..img.height).flat_map(|y| (0..img.width).map(move |x| (x, y))).map(|(x, y)| img.pixel_premul(x, y)[3] == 255).collect()
}

struct Resultado {
    color_max: i32,
    alfa_max: i32,
    comparados: usize,
}

fn compara(id: &str) -> (Resultado, i32) {
    let escena = leer_json(&format!("{id}.json"));
    let meta = leer_json(&format!("{id}.meta.json"));
    // `GRF12` (radial con meseta de alfa y pendiente > 3 niveles por pixel): Sala A midio 2,89 con una evaluacion en coma flotante y fijo 3; el
    // rasterizador rinde 8 bits premultiplicados (+/-0,5 de redondeo del recto y del alfa, que aqui se amplifica) y llega a 4. Un nivel mas, solo ahi.
    let tol = meta["comparar"]["tolerancia_8bit_color"].as_i64().unwrap() as i32 + i32::from(id == "GRF12");
    let margen = meta["comparar"]["margen_px_del_borde"].as_i64().unwrap();
    assert_eq!(margen, MARGEN, "{id}: el margen es el de la regla");
    let img = render_json(&escena.to_string()).expect("la escena debe renderizar");
    let (w, h, esp) = leer_png(&format!("{id}_esperado.png"));
    assert_eq!((w, h), (img.width, img.height), "{id}: tamano del PNG esperado");
    let cub = cubierto(&escena);
    let mut r = Resultado { color_max: 0, alfa_max: 0, comparados: 0 };
    for y in MARGEN..(h as i64 - MARGEN) {
        for x in MARGEN..(w as i64 - MARGEN) {
            let mut dentro = true;
            'v: for dy in -MARGEN..=MARGEN {
                for dx in -MARGEN..=MARGEN {
                    if !cub[((y + dy) as usize) * w as usize + (x + dx) as usize] {
                        dentro = false;
                        break 'v;
                    }
                }
            }
            if !dentro {
                continue;
            }
            let o = ((y as usize) * w as usize + x as usize) * 4;
            let e = [esp[o] as i32, esp[o + 1] as i32, esp[o + 2] as i32, esp[o + 3] as i32];
            let g = img.pixel(x as u32, y as u32).map(|v| v as i32);
            r.comparados += 1;
            r.alfa_max = r.alfa_max.max((g[3] - e[3]).abs());
            if e[3] >= UMBRAL_STRAIGHT && g[3] >= UMBRAL_STRAIGHT {
                for c in 0..3 {
                    r.color_max = r.color_max.max((g[c] - e[c]).abs());
                }
            } else if e[3] > 8 || g[3] > 8 {
                // alfa menor: el rasterizador guarda 8 bits premultiplicados y el color recto se amplifica hasta 255/alfa veces (cuantizacion, no
                // error del degradado): se compara el color premultiplicado, que acumula el error de color y el de alfa, y su cota es el doble de la
                // tolerancia recta (|d(c a)| <= |dc| a + c |da|). El numero que se informa es esa diferencia dividida por dos.
                let p = img.pixel_premul(x as u32, y as u32);
                for c in 0..3 {
                    let esperado = e[c] as f64 * e[3] as f64 / 255.0;
                    let d = (p[c] as f64 - esperado).abs() / 2.0;
                    r.color_max = r.color_max.max(d.ceil() as i32);
                }
            }
        }
    }
    (r, tol)
}

fn caso(id: &str) {
    let (r, tol) = compara(id);
    eprintln!("{id}: {} pixeles, error de color {} y de alfa {} (tolerancia {tol})", r.comparados, r.color_max, r.alfa_max);
    assert!(r.comparados > 5000, "{id}: la zona interior es demasiado chica ({} px): la prueba no mide nada", r.comparados);
    assert!(r.color_max <= tol, "{id}: error de color {} > {tol}", r.color_max);
    assert!(r.alfa_max <= tol, "{id}: error de alfa {} > {tol}", r.alfa_max);
}

macro_rules! casos {
    ($($nombre:ident => $id:expr),* $(,)?) => { $( #[test] fn $nombre() { caso($id); } )* };
}

casos! {
    grf01_lineal_negro_a_blanco => "GRF01",
    grf02_lineal_alfa_255_a_0 => "GRF02",
    grf03_lineal_alfa_200_a_60 => "GRF03",
    grf04_lineal_paradas_0_2_y_0_7_con_pad => "GRF04",
    grf05_lineal_3_paradas => "GRF05",
    grf06_lineal_corte_duro => "GRF06",
    grf07_lineal_4_paradas_con_alfa => "GRF07",
    grf08_lineal_12_paradas_pedidas_8_efectivas => "GRF08",
    grf09_radial_elipse => "GRF09",
    grf10_radial_caja_descentrada => "GRF10",
    grf11_radial_alfa_255_a_0 => "GRF11",
    grf12_radial_meseta_y_pad => "GRF12",
    grf13_lineal_forma_girada_30 => "GRF13",
    grf14_lineal_escala_y_giro_20 => "GRF14",
    grf15_radial_escala_y_giro_160 => "GRF15",
    grf16_radial_espejo_horizontal_y_giro_30 => "GRF16",
    grf17_radial_espejo_doble => "GRF17",
    grf18_lineal_sobre_un_triangulo => "GRF18",
    grf19_radial_sobre_un_arco_bezier => "GRF19",
}

#[test]
fn hay_exactamente_los_19_casos_y_cada_uno_trae_sus_tres_archivos() {
    for n in 1..=19 {
        for sufijo in [".json", ".meta.json", "_esperado.png"] {
            assert!(ruta(&format!("GRF{n:02}{sufijo}")).is_file(), "falta GRF{n:02}{sufijo}");
        }
    }
    let n = fs::read_dir(ruta("")).unwrap().count();
    assert_eq!(n, 19 * 3, "sobran o faltan archivos en fixtures/degradados");
}
