// pegcraft-render: rasteriza documentos `scene_ir` (docs/formato/scene-ir.md) a PNG con la biblioteca pegcraft-scene-ir (CPU, determinista).
// Uso: pegcraft-render scene-ir <scene_ir.json> --out mio.png [--lento]      un documento
//      pegcraft-render lote <carpeta> --out <carpeta de PNG>                 muchos, en un solo proceso (ver `lote.rs`)
// `PEGC_TIEMPOS=1` escribe en stderr una linea JSON por render con el tiempo de cada etapa.
// El modo heredado (`escena.json` + SVG por dibujo del horneador anterior) se retiro el 30-11-2026 (decision D10).
use pegcraft_scene_ir::tiempos::{self, Medida};
use std::{env, fs};

mod lote;
mod memoria;

const USO: &str = "uso: pegcraft-render scene-ir <scene_ir.json> --out salida.png [--lento]";

fn main() {
    let a: Vec<String> = env::args().collect();
    match a.get(1).map(|s| s.as_str()) {
        Some("scene-ir") => std::process::exit(main_scene_ir(&a[2..])),
        Some("lote") => std::process::exit(lote::main_lote(&a[2..])),
        _ => {
            eprintln!("{USO}\n{}", lote::USO);
            std::process::exit(2);
        }
    }
}

/// La linea de `PEGC_TIEMPOS=1`.
fn linea_de_tiempos(salida: &str, m: &Medida) -> String {
    let redondo = |v: f64| (v * 1000.0).round() / 1000.0;
    let ms: serde_json::Map<String, serde_json::Value> = tiempos::ETAPAS.iter().zip(m.ms).map(|(e, v)| (e.to_string(), redondo(v).into())).collect();
    serde_json::json!({"salida": salida, "pared_ms": redondo(m.pared_ms), "ms": ms, "otros_ms": redondo(m.otros_ms), "fuente_mattes_ms": redondo(m.fuente_mattes_ms)}).to_string()
}

// `pegcraft-render scene-ir <scene_ir.json> --out salida.png`: contrato `scene_ir` v1 a v1.2 (las imagenes `path` se leen junto al documento), salida del tamano exacto del lienzo.
fn main_scene_ir(a: &[String]) -> i32 {
    let Some(entrada) = a.first().filter(|s| !s.starts_with("--")) else {
        eprintln!("{USO}");
        return 2;
    };
    let out = a.iter().position(|x| x == "--out").and_then(|i| a.get(i + 1)).cloned().unwrap_or("scene_ir.png".into());
    // `--lento`: rasterizador de referencia (una capa del lienzo completo por nodo), para comparar con el rapido
    let motor = if a.iter().any(|x| x == "--lento") { pegcraft_scene_ir::Motor::Lento } else { pegcraft_scene_ir::Motor::Rapido };
    if env::var("PEGC_TIEMPOS").is_ok_and(|v| v == "1") {
        tiempos::inicia();
    }
    let res = {
        let _lectura = tiempos::etapa(tiempos::Etapa::Lectura);
        fs::read_to_string(entrada).map_err(|e| format!("leer {entrada}: {e}"))
    }
    .and_then(|t| pegcraft_scene_ir::render_json_en(&t, motor, std::path::Path::new(entrada).parent()))
    .and_then(|img| img.save_png(&out).map(|_| (img.width, img.height)));
    let medida = tiempos::termina();
    match res {
        Ok((w, h)) => {
            eprintln!("scene_ir -> {} ({}x{})", out, w, h);
            if let Some(m) = medida {
                eprintln!("{}", linea_de_tiempos(&out, &m));
            }
            0
        }
        Err(e) => {
            eprintln!("error: {e}");
            1
        }
    }
}
