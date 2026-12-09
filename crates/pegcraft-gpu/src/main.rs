//! `pegcraft-gpu`: rasterizado por GPU.
//!
//! * `pegcraft-gpu scene-ir <escena_ir.json> --out png [--fallback-cpu] [--adaptador-reserva] [--etapas-cpu] [--repetir N]`
//!   rasteriza un `scene_ir` (docs/formato/scene-ir.md) con vello; imprime un JSON con los tiempos y los avisos.
//!   Sin `--fallback-cpu`, un nodo que vello no puede dibujar con la semantica del contrato es un error (codigo 3), nunca una salida distinta.
//! * Sin subcomando (o con otro): error de uso (codigo 2). El modo heredado `escena.json` se retiro el 30-11-2026 (decision D10).

use pegcraft_gpu::{Contexto, Opciones, Politica};

fn scene_ir(a: &[String]) -> i32 {
    let opt = |k: &str| a.iter().position(|x| x == k).and_then(|i| a.get(i + 1)).cloned();
    let flag = |k: &str| a.iter().any(|x| x == k);
    let Some(entrada) = a.get(2).filter(|s| !s.starts_with("--")) else {
        eprintln!("uso: pegcraft-gpu scene-ir <escena_ir.json> --out png [--fallback-cpu] [--adaptador-reserva] [--etapas-cpu] [--repetir N]");
        return 2;
    };
    let json = match std::fs::read_to_string(entrada) {
        Ok(t) => t,
        Err(e) => {
            eprintln!("no se pudo leer {entrada}: {e}");
            return 2;
        }
    };
    let base = std::path::Path::new(entrada).parent().map(|p| p.to_path_buf());
    let politica = if flag("--fallback-cpu") { Politica::FallbackCpu } else { Politica::Estricta };
    let repetir: usize = opt("--repetir").and_then(|s| s.parse().ok()).unwrap_or(1).max(1);
    let mut ctx = match Contexto::nuevo(Opciones { adaptador_reserva: flag("--adaptador-reserva"), etapas_cpu: flag("--etapas-cpu") }) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("{e}");
            return 1;
        }
    };
    let mut ultima = None;
    let mut tiempos = Vec::new();
    for _ in 0..repetir {
        match pegcraft_gpu::renderizar_json_en(&mut ctx, &json, base.as_deref(), politica) {
            Ok(s) => {
                tiempos.push(s.informe.ms_traduccion + s.informe.ms_cpu + s.informe.ms_gpu);
                ultima = Some(s);
            }
            Err(e @ pegcraft_gpu::Error::NoSoportado(_)) => {
                eprintln!("{e}");
                return 3;
            }
            Err(e) => {
                eprintln!("{e}");
                return 1;
            }
        }
    }
    let s = ultima.expect("al menos una repeticion");
    if let Some(out) = opt("--out") {
        if let Err(e) = s.imagen.save_png(&out) {
            eprintln!("{e}");
            return 1;
        }
    }
    let i = &s.informe;
    let r = serde_json::json!({
        "adaptador": ctx.adaptador, "politica": format!("{politica:?}"), "ancho": s.imagen.width, "alto": s.imagen.height,
        "nodos_gpu": i.nodos_gpu, "nodos_cpu": i.nodos_cpu, "escena_cpu": i.escena_cpu,
        "ms": { "traduccion": i.ms_traduccion, "cpu": i.ms_cpu, "gpu": i.ms_gpu, "total": tiempos.last().copied().unwrap_or(0.0), "todas": tiempos },
        "avisos": i.avisos.iter().map(|a| a.to_string()).collect::<Vec<_>>(),
    });
    println!("{r}");
    0
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let codigo = if a.get(1).map(String::as_str) == Some("scene-ir") {
        scene_ir(&a)
    } else {
        eprintln!("uso: pegcraft-gpu scene-ir <escena_ir.json> --out png [--fallback-cpu] [--adaptador-reserva] [--etapas-cpu] [--repetir N]");
        2
    };
    std::process::exit(codigo);
}
