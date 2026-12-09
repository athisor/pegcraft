//! Pruebas del binario: `scene-ir` (un fotograma), `lote` (muchos) y `PEGC_TIEMPOS=1`. Solo datos sinteticos.

use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const EXE: &str = env!("CARGO_BIN_EXE_pegcraft-render");

fn carpeta(nombre: &str) -> PathBuf {
    let d = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("lote_{nombre}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// Un fotograma con imagen embebida repetida dos veces, un desenfoque dentro de la fuente de un matte y una forma que cambia con `i`.
fn escena(i: usize) -> String {
    let rgb: Vec<u8> = (0..8 * 6 * 3).map(|k| (k * 7 % 251) as u8).collect();
    let rgb64 = base64(&rgb);
    let imagen = |x: f64| json!({"type": "image", "source": {"rgb": rgb64, "width": 8, "height": 6}, "transform": [6.0, 0.0, 0.0, 6.0, x, 4.0], "opacity": 0.6});
    let rect = |x: f64, color: &str| -> Value {
        json!({"type": "shape", "geometry": {"rect": {"x": x, "y": 10.0, "width": 60.0, "height": 40.0}}, "fill": {"paint": {"type": "solid", "color": color}}})
    };
    let mut tapado = rect(20.0 + i as f64, "#2060e0");
    tapado["mattes"] = json!([{"mode": "outside", "source": {"type": "group", "blur": 9.0, "children": [rect(50.0 + i as f64, "#000000")]}}]);
    json!({"scene_ir": 1.2, "canvas": {"width": 128, "height": 72, "background": "#808080"}, "layers": [imagen(2.0), tapado, imagen(70.0)]}).to_string()
}

fn base64(b: &[u8]) -> String {
    const A: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut s = String::new();
    for t in b.chunks(3) {
        let n = (t[0] as u32) << 16 | (*t.get(1).unwrap_or(&0) as u32) << 8 | *t.get(2).unwrap_or(&0) as u32;
        for k in 0..4 {
            s.push(if k <= t.len() { A[(n >> (18 - 6 * k) & 63) as usize] as char } else { '=' });
        }
    }
    s
}

fn corre(args: &[&str], entorno: &[(&str, &str)]) -> Output {
    let mut c = Command::new(EXE);
    c.args(args).env_remove("PEGC_TIEMPOS").env_remove("PEGC_C1_LOG");
    for (k, v) in entorno {
        c.env(k, v);
    }
    c.output().unwrap()
}

fn txt(b: &[u8]) -> String {
    String::from_utf8_lossy(b).into_owned()
}

fn s(p: &Path) -> &str {
    p.to_str().unwrap()
}

/// Carpeta como la que deja el horneado: `fNNNN/scene_ir.json`.
fn rango(d: &Path, n: usize) -> PathBuf {
    let ir = d.join("ir");
    for i in 1..=n {
        let f = ir.join(format!("f{i:04}"));
        std::fs::create_dir_all(&f).unwrap();
        std::fs::write(f.join("scene_ir.json"), escena(i)).unwrap();
    }
    ir
}

/// El PNG que da el comando de un fotograma.
fn suelto(d: &Path, entrada: &Path) -> Vec<u8> {
    let out = d.join("suelto.png");
    let r = corre(&["scene-ir", s(entrada), "--out", s(&out)], &[]);
    assert!(r.status.success(), "{}", txt(&r.stderr));
    std::fs::read(out).unwrap()
}

#[test]
fn el_lote_da_los_mismos_png_que_un_fotograma_a_la_vez() {
    let d = carpeta("iguales");
    let ir = rango(&d, 7);
    for trabajadores in ["1", "3", "16"] {
        let out = d.join(format!("png{trabajadores}"));
        let r = corre(&["lote", s(&ir), "--out", s(&out), "--trabajadores", trabajadores], &[]);
        assert!(r.status.success(), "{}", txt(&r.stderr));
        for i in 1..=7 {
            let a = std::fs::read(out.join(format!("f{i:04}.png"))).unwrap();
            let b = suelto(&d, &ir.join(format!("f{i:04}/scene_ir.json")));
            assert!(a == b, "fotograma {i} con {trabajadores} trabajadores");
        }
        assert_eq!(std::fs::read_dir(&out).unwrap().count(), 7, "no quedan temporales");
    }
}

#[test]
fn un_fotograma_malo_no_tumba_el_lote_y_el_resumen_lo_nombra() {
    let d = carpeta("errores");
    let ir = rango(&d, 4);
    std::fs::write(ir.join("f0002/scene_ir.json"), "{ esto no es json").unwrap();
    let (out, resumen) = (d.join("png"), d.join("resumen.json"));
    let r = corre(&["lote", s(&ir), "--out", s(&out), "--trabajadores", "2", "--resumen", s(&resumen)], &[]);
    assert_eq!(r.status.code(), Some(1), "{}", txt(&r.stderr));
    for i in [1, 3, 4] {
        assert!(out.join(format!("f{i:04}.png")).exists(), "falta el {i}");
    }
    assert!(!out.join("f0002.png").exists());
    assert!(txt(&r.stderr).contains("ok 3, fallos 1"), "{}", txt(&r.stderr));
    let v: Value = serde_json::from_str(&std::fs::read_to_string(&resumen).unwrap()).unwrap();
    assert_eq!((v["fotogramas"].as_u64(), v["ok"].as_u64(), v["fallos"].as_u64()), (Some(4), Some(3), Some(1)));
    assert!(v["errores"][0]["entrada"].as_str().unwrap().contains("f0002"));
    assert!(v["errores"][0]["error"].as_str().unwrap().contains("JSON"));
}

#[test]
fn una_escena_sin_capas_se_dibuja_en_lote_y_suelta() {
    let d = carpeta("vacia");
    let a = d.join("vacia.json");
    std::fs::write(&a, r##"{"scene_ir":1,"canvas":{"width":16,"height":9,"background":"#102030"},"layers":[]}"##).unwrap();
    let out = d.join("png");
    let r = corre(&["lote", s(&a), "--out", s(&out)], &[]);
    assert!(r.status.success(), "{}", txt(&r.stderr));
    assert!(std::fs::read(out.join("vacia.png")).unwrap() == suelto(&d, &a));
}

#[test]
fn la_lista_da_las_salidas_y_rechaza_dos_iguales() {
    let d = carpeta("lista");
    let ir = rango(&d, 2);
    let (a, b) = (ir.join("f0001/scene_ir.json"), ir.join("f0002/scene_ir.json"));
    let lista = d.join("trabajos.txt");
    std::fs::write(&lista, format!("# comentario\n{}\t{}\n{}\t{}\n", s(&a), s(&d.join("x/uno.png")), s(&b), s(&d.join("y/dos.png")))).unwrap();
    let r = corre(&["lote", "--lista", s(&lista)], &[]);
    assert!(r.status.success(), "{}", txt(&r.stderr));
    assert!(std::fs::read(d.join("x/uno.png")).unwrap() == suelto(&d, &a));
    assert!(std::fs::read(d.join("y/dos.png")).unwrap() == suelto(&d, &b));
    std::fs::write(&lista, format!("{}\t{}\n{}\t{}\n", s(&a), s(&d.join("z.png")), s(&b), s(&d.join("z.png")))).unwrap();
    let r = corre(&["lote", "--lista", s(&lista)], &[]);
    assert_eq!(r.status.code(), Some(2), "{}", txt(&r.stderr));
    assert!(!d.join("z.png").exists());
}

#[test]
fn sin_trabajos_o_con_argumentos_malos_sale_2() {
    let d = carpeta("uso");
    let vacia = d.join("nada");
    std::fs::create_dir_all(&vacia).unwrap();
    for args in [vec!["lote"], vec!["lote", s(&vacia), "--out", s(&d)], vec!["lote", s(&d.join("no_existe")), "--out", s(&d)], vec!["lote", "--trabajadores", "x"], vec!["lote", "--rarisimo"]] {
        let r = corre(&args, &[]);
        assert_eq!(r.status.code(), Some(2), "{args:?}: {}", txt(&r.stderr));
    }
}

const ETAPAS: [&str; 7] = ["lectura", "imagenes", "formas", "mattes", "desenfoque", "composicion", "png"];

fn lineas_de_tiempos(stderr: &str) -> Vec<Value> {
    stderr.lines().filter(|l| l.starts_with('{')).map(|l| serde_json::from_str(l).unwrap()).collect()
}

fn comprueba_linea(v: &Value) {
    let suma: f64 = ETAPAS.iter().map(|e| v["ms"][*e].as_f64().unwrap_or_else(|| panic!("falta {e} en {v}"))).sum();
    let pared = v["pared_ms"].as_f64().unwrap();
    assert!((suma - pared).abs() <= 0.05 * pared + 0.5, "suma {suma} contra pared {pared}: {v}");
    for e in ["lectura", "imagenes", "formas", "mattes", "desenfoque", "composicion", "png"] {
        assert!(v["ms"][e].as_f64().unwrap() > 0.0, "{e} sin tiempo en {v}");
    }
}

#[test]
fn tiempos_una_linea_json_por_render_y_las_etapas_suman_la_pared() {
    let d = carpeta("tiempos");
    // grande, para que cada etapa se vea sobre el reloj
    let ir = d.join("g.json");
    let mut g: Value = serde_json::from_str(&escena(1)).unwrap();
    g["canvas"] = json!({"width": 1280, "height": 720, "background": "#808080"});
    for capa in g["layers"].as_array_mut().unwrap() {
        capa["transform"] = if capa["type"] == "image" { json!([60.0, 0.0, 0.0, 60.0, 5.0, 5.0]) } else { json!([8.0, 0.0, 0.0, 8.0, 0.0, 0.0]) };
        if capa["type"] == "shape" {
            capa["mattes"][0]["source"]["transform"] = json!([8.0, 0.0, 0.0, 8.0, 0.0, 0.0]); // el matte no hereda la del nodo
        }
    }
    std::fs::write(&ir, g.to_string()).unwrap();
    let out = d.join("g.png");
    let sin = corre(&["scene-ir", s(&ir), "--out", s(&out)], &[]);
    assert!(lineas_de_tiempos(&txt(&sin.stderr)).is_empty(), "sin la variable no hay linea");
    let base = std::fs::read(&out).unwrap();
    let r = corre(&["scene-ir", s(&ir), "--out", s(&out)], &[("PEGC_TIEMPOS", "1")]);
    assert!(r.status.success(), "{}", txt(&r.stderr));
    assert!(base == std::fs::read(&out).unwrap(), "medir no cambia la imagen");
    let l = lineas_de_tiempos(&txt(&r.stderr));
    assert_eq!(l.len(), 1, "{}", txt(&r.stderr));
    comprueba_linea(&l[0]);
    let r = corre(&["lote", s(&rango(&d, 3)), "--out", s(&d.join("png"))], &[("PEGC_TIEMPOS", "1")]);
    let l = lineas_de_tiempos(&txt(&r.stderr));
    assert_eq!(l.len(), 3, "{}", txt(&r.stderr));
    for v in &l {
        assert!(v["salida"].as_str().unwrap().ends_with(".png"));
        let suma: f64 = ETAPAS.iter().map(|e| v["ms"][*e].as_f64().unwrap()).sum();
        let pared = v["pared_ms"].as_f64().unwrap();
        assert!((suma - pared).abs() <= 0.05 * pared + 0.5, "{v}");
    }
}

#[test]
fn las_imagenes_repetidas_se_decodifican_una_sola_vez_en_el_lote() {
    let d = carpeta("imagenes");
    let ir = rango(&d, 5); // la misma imagen 10 veces
    let resumen = d.join("r.json");
    let r = corre(&["lote", s(&ir), "--out", s(&d.join("png")), "--trabajadores", "4", "--resumen", s(&resumen)], &[]);
    assert!(r.status.success(), "{}", txt(&r.stderr));
    let v: Value = serde_json::from_str(&std::fs::read_to_string(&resumen).unwrap()).unwrap();
    assert_eq!((v["imagenes_decodificadas"].as_u64(), v["imagenes_reutilizadas"].as_u64()), (Some(1), Some(9)), "{v}");
}
