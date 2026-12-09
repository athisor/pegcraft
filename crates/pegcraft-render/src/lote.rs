//! `pegcraft-render lote`: muchos documentos `scene_ir` en un solo proceso, un trabajador por fotograma.
//!
//! Los PNG son los mismos, byte a byte, que da `scene-ir` documento por documento. Un fotograma que falla (documento malo o un panico del motor) no tumba el
//! lote: se anota, se sigue y al final el codigo de salida es 1. Cada PNG se escribe en un `.parcial` y se renombra: nunca queda uno a medias con su nombre.

use crate::{linea_de_tiempos, memoria};
use pegcraft_scene_ir::{fija_hilos, limpia_hilo, parse_con, render_con, tiempos, CacheImagenes, Motor};
use serde_json::{json, Value};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;
use std::time::Instant;

pub const USO: &str = "uso: pegcraft-render lote (<carpeta | scene_ir.json>... --out <carpeta> | --lista <trabajos.txt>)
  [--trabajadores N] [--hilos-desenfoque N] [--cache-imagenes-mb N] [--resumen resumen.json] [--lento]
  carpeta: sus <nombre>/scene_ir.json (salida <nombre>.png) o, si no tiene, sus *.json.
  --lista: una linea por trabajo, `entrada<TAB>salida.png` (lineas vacias o con # no cuentan).
  salida del proceso: 0 todo bien, 1 algun fotograma fallo, 2 uso o entradas invalidas.";

/// Memoria que se supone que necesita un trabajador (lienzo de 1920x1080 con desenfoques grandes) para no pasarse al elegir cuantos.
/// Medido con 28 trabajadores a ese tamano: unos 350 MB comprometidos por trabajador en el pico; se deja margen.
const BYTES_POR_TRABAJADOR: u64 = 500 << 20;

#[derive(Debug, Clone, PartialEq)]
pub struct Trabajo {
    pub entrada: PathBuf,
    pub salida: PathBuf,
}

struct Opciones {
    trabajos: Vec<Trabajo>,
    trabajadores: Option<usize>,
    hilos_desenfoque: Option<usize>,
    cache_mb: usize,
    resumen: Option<PathBuf>,
    motor: Motor,
}

fn nombre_de(entrada: &Path) -> String {
    // `<nombre>/scene_ir.json` es el fotograma `<nombre>`
    let dir = if entrada.file_name().is_some_and(|n| n == "scene_ir.json") { entrada.parent().and_then(|p| p.file_name()) } else { None };
    dir.or_else(|| entrada.file_stem()).map_or_else(|| "salida".to_string(), |n| n.to_string_lossy().into_owned())
}

/// Los documentos de una carpeta, en orden de nombre.
fn documentos_de(carpeta: &Path) -> Result<Vec<PathBuf>, String> {
    let (mut fotogramas, mut sueltos) = (Vec::new(), Vec::new());
    for e in std::fs::read_dir(carpeta).map_err(|e| format!("leer {}: {e}", carpeta.display()))? {
        let p = e.map_err(|e| format!("leer {}: {e}", carpeta.display()))?.path();
        if p.is_dir() {
            let doc = p.join("scene_ir.json");
            if doc.is_file() {
                fotogramas.push(doc);
            }
        } else if p.extension().is_some_and(|x| x.eq_ignore_ascii_case("json")) {
            sueltos.push(p);
        }
    }
    let mut v = if fotogramas.is_empty() { sueltos } else { fotogramas };
    v.sort();
    if v.is_empty() {
        return Err(format!("{}: no hay documentos (<nombre>/scene_ir.json ni *.json)", carpeta.display()));
    }
    Ok(v)
}

fn de_lista(lista: &Path) -> Result<Vec<Trabajo>, String> {
    let texto = std::fs::read_to_string(lista).map_err(|e| format!("leer {}: {e}", lista.display()))?;
    let mut v = Vec::new();
    for (i, linea) in texto.trim_start_matches('\u{feff}').lines().enumerate() {
        let linea = linea.trim();
        if linea.is_empty() || linea.starts_with('#') {
            continue;
        }
        let Some((e, s)) = linea.split_once('\t') else { return Err(format!("{}:{}: se esperaba `entrada<TAB>salida`", lista.display(), i + 1)) };
        v.push(Trabajo { entrada: PathBuf::from(e.trim()), salida: PathBuf::from(s.trim()) });
    }
    Ok(v)
}

/// Dos trabajos no pueden escribir el mismo archivo, y una salida no puede pisar una entrada.
fn comprueba(trabajos: &[Trabajo]) -> Result<(), String> {
    if trabajos.is_empty() {
        return Err("no hay trabajos".into());
    }
    // el sistema de archivos no distingue mayusculas en Windows
    let clave = |p: &Path| std::path::absolute(p).unwrap_or_else(|_| p.to_path_buf()).to_string_lossy().to_lowercase();
    let entradas: HashSet<String> = trabajos.iter().map(|t| clave(&t.entrada)).collect();
    let mut salidas = HashSet::new();
    for t in trabajos {
        let s = clave(&t.salida);
        if entradas.contains(&s) {
            return Err(format!("la salida {} es tambien una entrada", t.salida.display()));
        }
        if !salidas.insert(s) {
            return Err(format!("dos trabajos escriben {}", t.salida.display()));
        }
    }
    Ok(())
}

fn opciones(a: &[String]) -> Result<Opciones, String> {
    let (mut entradas, mut out, mut lista, mut resumen) = (Vec::new(), None, None, None);
    let (mut trabajadores, mut hilos, mut cache_mb, mut motor) = (None, None, 512usize, Motor::Rapido);
    let mut it = a.iter();
    while let Some(x) = it.next() {
        let mut valor = || it.next().cloned().ok_or_else(|| format!("{x}: falta el valor"));
        let numero = |v: String, min: usize| v.parse::<usize>().ok().filter(|n| *n >= min && *n <= 1 << 20).ok_or_else(|| format!("{x}: numero invalido {v:?}"));
        match x.as_str() {
            "--out" => out = Some(PathBuf::from(valor()?)),
            "--lista" => lista = Some(PathBuf::from(valor()?)),
            "--resumen" => resumen = Some(PathBuf::from(valor()?)),
            "--trabajadores" => trabajadores = Some(numero(valor()?, 1)?),
            "--hilos-desenfoque" => hilos = Some(numero(valor()?, 1)?),
            "--cache-imagenes-mb" => cache_mb = numero(valor()?, 0)?,
            "--lento" => motor = Motor::Lento,
            o if o.starts_with("--") => return Err(format!("opcion desconocida {o}")),
            _ => entradas.push(PathBuf::from(x)),
        }
    }
    let trabajos = match lista {
        Some(l) => {
            if !entradas.is_empty() || out.is_some() {
                return Err("--lista no se combina con entradas ni con --out".into());
            }
            de_lista(&l)?
        }
        None => {
            if entradas.is_empty() {
                return Err("faltan las entradas".into());
            }
            let out = out.ok_or("falta --out <carpeta>")?;
            let mut v = Vec::new();
            for e in entradas {
                let docs = if e.is_dir() {
                    documentos_de(&e)?
                } else if e.is_file() {
                    vec![e]
                } else {
                    return Err(format!("{}: no existe", e.display()));
                };
                v.extend(docs.into_iter().map(|d| {
                    let salida = out.join(format!("{}.png", nombre_de(&d)));
                    Trabajo { entrada: d, salida }
                }));
            }
            v
        }
    };
    comprueba(&trabajos)?;
    Ok(Opciones { trabajos, trabajadores, hilos_desenfoque: hilos, cache_mb, resumen, motor })
}

/// Reparte `n` indices entre `hilos` trabajadores (cada uno toma el siguiente al quedar libre). El error o el panico de uno no detiene a los demas.
/// `al_terminar(indice, hechos, resultado)` se llama una vez por indice, de a uno.
fn reparte<T: Send>(n: usize, hilos: usize, trabajo: impl Fn(usize) -> Result<T, String> + Sync, al_terminar: impl FnMut(usize, usize, Result<T, String>) + Send) {
    let siguiente = AtomicUsize::new(0);
    let salida = Mutex::new((0usize, al_terminar));
    std::thread::scope(|s| {
        for _ in 0..hilos.clamp(1, n.max(1)) {
            let hilo = std::thread::Builder::new().stack_size(16 << 20);
            hilo.spawn_scoped(s, || loop {
                let i = siguiente.fetch_add(1, Ordering::Relaxed);
                if i >= n {
                    break;
                }
                let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| trabajo(i))).unwrap_or_else(|p| {
                    limpia_hilo();
                    let _ = tiempos::termina();
                    let m = p.downcast_ref::<&str>().map(|s| s.to_string()).or_else(|| p.downcast_ref::<String>().cloned()).unwrap_or_default();
                    Err(format!("panico del motor: {m}"))
                });
                let mut g = salida.lock().unwrap_or_else(|e| e.into_inner());
                g.0 += 1;
                let hechos = g.0;
                (g.1)(i, hechos, r);
            })
            .expect("no se pudo crear un trabajador");
        }
    });
}

/// Un fotograma: leer, dibujar y escribir. Devuelve la linea de tiempos si se pidio.
fn fotograma(t: &Trabajo, motor: Motor, cache: &CacheImagenes, medir: bool) -> Result<Option<String>, String> {
    if medir {
        tiempos::inicia();
    }
    let r = (|| {
        let escena = {
            let _lectura = tiempos::etapa(tiempos::Etapa::Lectura);
            let texto = std::fs::read_to_string(&t.entrada).map_err(|e| format!("leer {}: {e}", t.entrada.display()))?;
            parse_con(&texto, t.entrada.parent(), Some(cache))?
        };
        let imagen = render_con(&escena, motor)?;
        let _png = tiempos::etapa(tiempos::Etapa::Png);
        if let Some(d) = t.salida.parent().filter(|d| !d.as_os_str().is_empty()) {
            std::fs::create_dir_all(d).map_err(|e| format!("crear {}: {e}", d.display()))?;
        }
        let mut parcial = t.salida.clone().into_os_string();
        parcial.push(".parcial");
        let parcial = PathBuf::from(parcial);
        let escrito = imagen
            .save_png(parcial.to_str().ok_or("ruta de salida que no es UTF-8")?)
            .and_then(|_| std::fs::rename(&parcial, &t.salida).map_err(|e| format!("escribir {}: {e}", t.salida.display())));
        if escrito.is_err() {
            let _ = std::fs::remove_file(&parcial);
        }
        escrito
    })();
    let medida = if medir { tiempos::termina() } else { None };
    r.map(|_| medida.map(|m| linea_de_tiempos(&t.salida.to_string_lossy(), &m)))
}

/// `(trabajadores, hilos de desenfoque por trabajador)`.
fn reparto(n: usize, maquina: usize, libre: Option<u64>, trabajadores: Option<usize>, hilos: Option<usize>) -> (usize, usize) {
    let por_memoria = libre.map_or(maquina, |b| ((b / BYTES_POR_TRABAJADOR) as usize).max(1));
    let w = trabajadores.unwrap_or_else(|| maquina.min(por_memoria)).clamp(1, n.max(1));
    (w, hilos.unwrap_or((maquina / w).max(1)))
}

pub fn main_lote(a: &[String]) -> i32 {
    if a.iter().any(|x| x == "--help" || x == "-h") {
        eprintln!("{USO}");
        return 0;
    }
    let o = match opciones(a) {
        Ok(o) => o,
        Err(e) => {
            eprintln!("error: {e}\n{USO}");
            return 2;
        }
    };
    let n = o.trabajos.len();
    let maquina = std::thread::available_parallelism().map_or(1, |n| n.get());
    let (trabajadores, hilos) = reparto(n, maquina, memoria::libre(), o.trabajadores, o.hilos_desenfoque);
    fija_hilos(hilos);
    let cache = CacheImagenes::new(o.cache_mb.saturating_mul(1 << 20));
    let medir = std::env::var("PEGC_TIEMPOS").is_ok_and(|v| v == "1");
    let inicio = Instant::now();
    let mut errores: Vec<(usize, String)> = Vec::new();
    reparte(
        n,
        trabajadores,
        |i| fotograma(&o.trabajos[i], o.motor, &cache, medir),
        |i, hechos, r| {
            let nombre = nombre_de(&o.trabajos[i].entrada);
            match r {
                Ok(linea) => {
                    if let Some(l) = linea {
                        eprintln!("{l}");
                    }
                    eprintln!("fotograma {hechos}/{n} {nombre} ok");
                }
                Err(e) => {
                    eprintln!("fotograma {hechos}/{n} {nombre} ERROR: {e}");
                    errores.push((i, e));
                }
            }
        },
    );
    let pared = inicio.elapsed().as_secs_f64();
    errores.sort_by_key(|e| e.0);
    let (decodificadas, reutilizadas) = cache.cuentas();
    let picos = memoria::picos();
    let mb = |b: u64| b >> 20;
    let (fallos, fps) = (errores.len(), n as f64 / pared.max(1e-9));
    for (i, e) in &errores {
        eprintln!("fallo: {}: {e}", o.trabajos[*i].entrada.display());
    }
    eprintln!(
        "lote: {n} fotogramas, ok {}, fallos {fallos}, {pared:.2} s, {fps:.2} fotogramas/s, {trabajadores} trabajadores, {hilos} hilos de desenfoque, \
         imagenes {decodificadas} decodificadas y {reutilizadas} reutilizadas, memoria maxima {} MB",
        n - fallos,
        picos.map_or(0, |p| mb(p.0)),
    );
    if let Some(destino) = &o.resumen {
        let lista: Vec<Value> = errores.iter().map(|(i, e)| json!({"entrada": o.trabajos[*i].entrada.to_string_lossy(), "salida": o.trabajos[*i].salida.to_string_lossy(), "error": e})).collect();
        let v = json!({
            "fotogramas": n, "ok": n - fallos, "fallos": fallos, "pared_s": pared, "fotogramas_por_s": fps,
            "trabajadores": trabajadores, "hilos_desenfoque": hilos,
            "imagenes_decodificadas": decodificadas, "imagenes_reutilizadas": reutilizadas,
            "memoria_maxima_mb": picos.map(|p| mb(p.0)), "memoria_comprometida_maxima_mb": picos.map(|p| mb(p.1)),
            "errores": lista,
        });
        if let Err(e) = std::fs::write(destino, format!("{v}\n")) {
            eprintln!("error: escribir {}: {e}", destino.display());
            return 1;
        }
    }
    i32::from(fallos > 0)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn un_panico_o_un_error_no_detienen_el_reparto() {
        for hilos in [1, 4] {
            let mut vistos: Vec<(usize, bool, String)> = Vec::new();
            reparte(
                9,
                hilos,
                |i| match i {
                    2 => panic!("roto a proposito"),
                    5 => Err("malo".to_string()),
                    _ => Ok(i),
                },
                |i, _, r| vistos.push((i, r.is_ok(), r.err().unwrap_or_default())),
            );
            vistos.sort();
            assert_eq!(vistos.len(), 9, "{hilos} hilos: cada trabajo se informa una vez");
            assert_eq!(vistos.iter().filter(|v| v.1).count(), 7);
            assert!(vistos[2].2.contains("panico del motor: roto a proposito"), "{:?}", vistos[2]);
            assert_eq!(vistos[5].2, "malo");
        }
    }

    #[test]
    fn el_reparto_de_trabajadores_e_hilos() {
        let gb = |n: u64| Some(n << 30);
        assert_eq!(reparto(255, 28, gb(40), None, None), (28, 1), "un trabajador por hilo, sin hilos extra");
        assert_eq!(reparto(2, 28, gb(40), None, None), (2, 14), "pocos fotogramas: el desenfoque usa lo que sobra");
        assert_eq!(reparto(255, 28, gb(7), None, None), (14, 2), "la memoria libre acota");
        assert_eq!(reparto(255, 28, Some(1), None, None), (1, 28));
        assert_eq!(reparto(255, 28, None, None, None), (28, 1));
        assert_eq!(reparto(255, 28, gb(1), Some(8), Some(3)), (8, 3), "lo pedido manda");
        assert_eq!(reparto(3, 28, gb(40), Some(99), None), (3, 9));
    }

    #[test]
    fn nombres_y_salidas_que_chocan() {
        assert_eq!(nombre_de(Path::new("ir/f0007/scene_ir.json")), "f0007");
        assert_eq!(nombre_de(Path::new("ir/toma.json")), "toma");
        let t = |e: &str, s: &str| Trabajo { entrada: e.into(), salida: s.into() };
        assert!(comprueba(&[t("a.json", "x.png"), t("b.json", "X.png")]).is_err(), "misma salida salvo mayusculas");
        assert!(comprueba(&[t("a.json", "a.json")]).is_err());
        assert!(comprueba(&[]).is_err());
        assert!(comprueba(&[t("a.json", "a.png"), t("b.json", "b.png")]).is_ok());
    }
}
