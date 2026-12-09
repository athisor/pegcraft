//! Mide el rasterizador rapido y el lento sobre escenas sinteticas grandes.
//! Uso: `cargo run --release -p pegcraft-scene-ir --example bench_scene_ir -- [formas ...] [--lento] [--hilos N]`

use pegcraft_scene_ir::{parse, render_con, sintetica::escena_sintetica, Motor};
use std::time::Instant;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let lento = args.iter().any(|a| a == "--lento");
    if let Some(i) = args.iter().position(|a| a == "--hilos") {
        pegcraft_scene_ir::fija_hilos(args[i + 1].parse().expect("--hilos N"));
    }
    let tamanos: Vec<usize> = args.iter().filter_map(|a| a.parse().ok()).filter(|&n| n >= 100).collect();
    let tamanos = if tamanos.is_empty() { vec![1000, 3000, 5000] } else { tamanos };
    for n in tamanos {
        let sc = parse(&escena_sintetica(n, 7, 1920, 1080)).expect("escena valida");
        for (nombre, motor) in [("rapido", Motor::Rapido), ("lento", Motor::Lento)] {
            if motor == Motor::Lento && !lento {
                continue;
            }
            let t = Instant::now();
            let img = render_con(&sc, motor).expect("render");
            let suma: u64 = img.data.iter().map(|&b| b as u64).sum();
            println!("{n:>5} formas  {nombre:<6} {:>8.2} s   (suma de bytes {suma})", t.elapsed().as_secs_f64());
        }
    }
}
