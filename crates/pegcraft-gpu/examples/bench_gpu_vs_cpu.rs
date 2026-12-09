//! Tiempos CPU (rasterizador rapido de `pegcraft-scene-ir`) frente a GPU (vello) sobre escenas sinteticas grandes.
//!
//! `cargo run --release -p pegcraft-gpu --example bench_gpu_vs_cpu -- [formas...] [--ancho N --alto N] [--repeticiones N]`
//!
//! Para cada tamano mide tres escenas: la **soportada** (sin desenfoque ni mezclas `add`/`light`/`divide`: todo en vello), la de **con_blur**
//! (con desenfoques: esos nodos pasan a CPU y se incrustan como imagen) y la **original** del generador (ademas con `add`/`light`/`divide`: si hay
//! uno en el nivel superior toda la escena sale de la CPU). Informa la mediana de
//! `--repeticiones` corridas tras una de calentamiento; el tiempo de GPU incluye la lectura de vuelta a la CPU.

use pegcraft_gpu::{renderizar, Contexto, Opciones, Politica};
use pegcraft_scene_ir as ir;
use serde_json::Value;
use std::time::Instant;

fn solo_soportado(v: &mut Value) {
    match v {
        Value::Object(m) => {
            m.remove("blur");
            if let Some(Value::String(b)) = m.get_mut("blend") {
                if matches!(b.as_str(), "add" | "light" | "divide") {
                    *b = "multiply".into();
                }
            }
            m.values_mut().for_each(solo_soportado);
        }
        Value::Array(a) => a.iter_mut().for_each(solo_soportado),
        _ => {}
    }
}

/// Solo reemplaza las mezclas que vello no dibuja (conserva el desenfoque: esos nodos pasan a CPU).
fn sin_mezclas_cpu(v: &mut Value) {
    match v {
        Value::Object(m) => {
            if let Some(Value::String(b)) = m.get_mut("blend") {
                if matches!(b.as_str(), "add" | "light" | "divide") {
                    *b = "multiply".into();
                }
            }
            m.values_mut().for_each(sin_mezclas_cpu);
        }
        Value::Array(a) => a.iter_mut().for_each(sin_mezclas_cpu),
        _ => {}
    }
}

fn mediana(mut v: Vec<f64>) -> f64 {
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    v[v.len() / 2]
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let opt = |k: &str| a.iter().position(|x| x == k).and_then(|i| a.get(i + 1)).and_then(|s| s.parse::<u32>().ok());
    let (w, h, rep) = (opt("--ancho").unwrap_or(1920), opt("--alto").unwrap_or(1080), opt("--repeticiones").unwrap_or(3) as usize);
    let mut formas: Vec<usize> = a.iter().filter_map(|s| s.parse().ok()).collect();
    if formas.is_empty() {
        formas = vec![1000, 3000, 5000];
    }
    let mut ctx = Contexto::nuevo(Opciones::default()).expect("sin GPU");
    println!("adaptador: {}   lienzo {w}x{h}   mediana de {rep} corridas (+1 de calentamiento)", ctx.adaptador);
    println!("{:>7} {:<10} {:>10} {:>10} {:>10} {:>10} {:>8} {:>8}  nota", "formas", "escena", "CPU ms", "GPU ms", "traduc ms", "cpu-resp ms", "xCPU/GPU", "nodosCPU");
    for n in formas {
        let original = ir::sintetica::escena_sintetica(n, 7, w, h);
        let mut sop: Value = serde_json::from_str(&original).unwrap();
        solo_soportado(&mut sop);
        let mut con_blur: Value = serde_json::from_str(&original).unwrap();
        sin_mezclas_cpu(&mut con_blur);
        for (nombre, json) in [("soportada", sop.to_string()), ("con_blur", con_blur.to_string()), ("original", original)] {
            let escena = ir::parse(&json).unwrap();
            let (mut t_cpu, mut t_gpu, mut t_tr, mut t_resp) = (vec![], vec![], vec![], vec![]);
            let mut nota = String::new();
            for i in 0..=rep {
                let t = Instant::now();
                let img_cpu = ir::render(&escena).unwrap();
                let c = t.elapsed().as_secs_f64() * 1000.0;
                let s = renderizar(&mut ctx, &escena, Politica::FallbackCpu).unwrap();
                if i > 0 {
                    t_cpu.push(c);
                    t_gpu.push(s.informe.ms_gpu);
                    t_tr.push(s.informe.ms_traduccion);
                    t_resp.push(s.informe.ms_cpu);
                }
                if i == rep {
                    let dif = img_cpu.data.iter().zip(&s.imagen.data).map(|(a, b)| (*a as i32 - *b as i32).unsigned_abs() as f64).sum::<f64>() / img_cpu.data.len() as f64;
                    nota = format!("dif media {dif:.3} gpu={} cpu={}{}", s.informe.nodos_gpu, s.informe.nodos_cpu, if s.informe.escena_cpu { " (toda la escena en CPU)" } else { "" });
                    t_resp.push(0.0);
                    t_resp.pop();
                }
            }
            let (c, g, tr, r) = (mediana(t_cpu), mediana(t_gpu), mediana(t_tr), mediana(t_resp));
            println!("{n:>7} {nombre:<10} {c:>10.0} {g:>10.0} {tr:>10.0} {r:>10.0} {:>8.1} {:>8}  {nota}", c / (g + tr + r), nota.split("cpu=").nth(1).and_then(|s| s.split_whitespace().next()).unwrap_or("?"));
        }
    }
}
