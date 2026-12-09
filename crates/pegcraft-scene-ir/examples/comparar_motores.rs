//! Compara el rasterizador rapido con el lento sobre una escena sintetica y cuenta las diferencias.
//! Uso: `cargo run --release -p pegcraft-scene-ir --example comparar_motores -- <formas> [semilla]`

use pegcraft_scene_ir::{parse, render_con, sintetica::escena_sintetica, Motor};

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let n: usize = a.first().and_then(|s| s.parse().ok()).unwrap_or(300);
    let semilla: u64 = a.get(1).and_then(|s| s.parse().ok()).unwrap_or(7);
    let sc = parse(&escena_sintetica(n, semilla, 640, 360)).expect("valida");
    let r = render_con(&sc, Motor::Rapido).unwrap();
    let l = render_con(&sc, Motor::Lento).unwrap();
    let (mut ndif, mut maxd, mut primero) = (0usize, 0i32, None);
    for (i, (x, y)) in r.data.iter().zip(l.data.iter()).enumerate() {
        let d = (*x as i32 - *y as i32).abs();
        if d > 0 {
            ndif += 1;
            if primero.is_none() {
                primero = Some((i / 4 % r.width as usize, i / 4 / r.width as usize, i % 4, *x, *y));
            }
        }
        maxd = maxd.max(d);
    }
    println!("{n} formas semilla {semilla}: bytes distintos {ndif} de {}, max diff {maxd}, primero {primero:?}", r.data.len());
}
