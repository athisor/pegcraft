//! Escribe en stdout una escena `scene_ir` sintetica (la del generador de `pegcraft-scene-ir`), para probarla con las CLI de los dos rasterizadores.
//!
//! `cargo run --release -p pegcraft-gpu --example volcar_sintetica -- FORMAS SEMILLA ANCHO ALTO [--soportada]`
//!
//! Con `--soportada` quita el desenfoque y las mezclas `add`/`light`/`divide` (lo que vello no dibuja con la semantica del contrato).

use pegcraft_scene_ir as ir;
use serde_json::Value;

/// `quita_blur = false` conserva el desenfoque (esos nodos pasan a CPU) y solo cambia las mezclas que vello no dibuja.
fn transforma(v: &mut Value, quita_blur: bool) {
    match v {
        Value::Object(m) => {
            if quita_blur {
                m.remove("blur");
            }
            if let Some(Value::String(b)) = m.get_mut("blend") {
                if matches!(b.as_str(), "add" | "light" | "divide") {
                    *b = "multiply".into();
                }
            }
            m.values_mut().for_each(|x| transforma(x, quita_blur));
        }
        Value::Array(a) => a.iter_mut().for_each(|x| transforma(x, quita_blur)),
        _ => {}
    }
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let n = |i: usize, d: u64| a.get(i).and_then(|s| s.parse::<u64>().ok()).unwrap_or(d);
    let json = ir::sintetica::escena_sintetica(n(0, 1000) as usize, n(1, 7), n(2, 1920) as u32, n(3, 1080) as u32);
    if a.iter().any(|x| x == "--soportada" || x == "--con-blur") {
        let mut v: Value = serde_json::from_str(&json).unwrap();
        transforma(&mut v, a.iter().any(|x| x == "--soportada"));
        println!("{v}");
    } else {
        println!("{json}");
    }
}
