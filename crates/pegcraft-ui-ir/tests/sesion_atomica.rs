//! «Guardar» deja una version completa o no deja nada: se escribe en una carpeta temporal y se publica de golpe con un `rename`.
//! Un `panic` inyectado en CADA punto de escritura no toca la version anterior ni deja una version a medias.
//!
//! Sin Python ni escena horneada: la sesion solo necesita un archivo `.xstage` cualquiera (sintetico, de texto) para existir.

use pegcraft_ui_ir::estable::Estable;
use pegcraft_ui_ir::sesion::{huella, OpcionesSesion, Sesion};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

static N: AtomicU32 = AtomicU32::new(0);

struct Tmp(PathBuf);

impl Tmp {
    fn nueva() -> Tmp {
        let n = N.fetch_add(1, Ordering::SeqCst);
        let d = std::env::temp_dir().join(format!("pegcraft_atomica_{}_{n}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("escena")).unwrap();
        std::fs::write(d.join("escena").join("escena.xstage"), b"<xstage>sintetico</xstage>").unwrap();
        Tmp(d)
    }
    fn xstage(&self) -> PathBuf {
        self.0.join("escena").join("escena.xstage")
    }
}

impl Drop for Tmp {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Huella de todo el contenido de una carpeta (nombres y bytes, en orden): dos carpetas iguales dan la misma.
fn huella_de_carpeta(d: &Path) -> u64 {
    fn rec(d: &Path, prefijo: &str, acc: &mut Vec<u8>) {
        let mut es: Vec<_> = std::fs::read_dir(d).unwrap().map(|e| e.unwrap()).collect();
        es.sort_by_key(|e| e.file_name());
        for e in es {
            let nombre = format!("{prefijo}/{}", e.file_name().to_string_lossy());
            if e.path().is_dir() {
                rec(&e.path(), &nombre, acc);
            } else {
                acc.extend_from_slice(nombre.as_bytes());
                acc.extend_from_slice(&std::fs::read(e.path()).unwrap());
            }
        }
    }
    let mut v = Vec::new();
    rec(d, "", &mut v);
    huella(&v)
}

fn est_con(opacidades: &[(&str, f64)]) -> Estable {
    let mut e = Estable::default();
    for (i, v) in opacidades {
        e.opacidad.insert((*i).to_string(), *v);
    }
    e.desactivados.insert("Fondo".into());
    e
}

fn versiones(s: &Sesion) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(s.carpeta().join("versiones")).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect();
    v.sort();
    v
}

fn completas(s: &Sesion) -> Vec<String> {
    versiones(s).into_iter().filter(|n| n.starts_with('v')).collect()
}

#[test]
fn guardar_publica_una_version_completa_y_no_deja_restos() {
    let t = Tmp::nueva();
    let (mut s, _) = Sesion::abrir(&t.xstage(), None, &OpcionesSesion::default()).unwrap();
    let est = est_con(&[("A", 0.5), ("B", 0.25)]);
    assert_eq!(s.guardar_version(&est).unwrap(), 1);
    assert_eq!(versiones(&s), vec!["v0001".to_string()], "solo la version, ningun temporal");
    let v = s.carpeta().join("versiones").join("v0001");
    assert!(v.join("scene.json").is_file());
    assert_eq!(std::fs::read_dir(v.join("anim")).unwrap().count(), 3, "una instancia por pieza con ediciones (A, B y Fondo)");
    assert_eq!(std::fs::read(v.join("scene.json")).unwrap(), std::fs::read(s.carpeta().join("scene.json")).unwrap(), "la version es lo mismo que lo guardado");
}

#[test]
fn un_panic_inyectado_en_cualquier_escritura_deja_la_version_anterior_intacta() {
    let mut puntos_con_panic = 0;
    for n in 1..=40usize {
        let t = Tmp::nueva();
        let (mut s, _) = Sesion::abrir(&t.xstage(), None, &OpcionesSesion::default()).unwrap();
        let est1 = est_con(&[("A", 0.5)]);
        let est2 = est_con(&[("A", 0.9), ("B", 0.1), ("C", 0.2)]);
        s.guardar_version(&est1).unwrap();
        let v1 = s.carpeta().join("versiones").join("v0001");
        let huella_v1 = huella_de_carpeta(&v1);

        s.inyectar_panico_en(Some(n));
        let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| s.guardar_version(&est2)));
        s.inyectar_panico_en(None);
        if r.is_ok() {
            // el punto n ya no existe: se recorrieron todas las escrituras
            assert!(puntos_con_panic >= 5, "se debieron inyectar al menos 5 puntos distintos antes de agotarlos, fueron {puntos_con_panic}");
            return;
        }
        puntos_con_panic += 1;
        assert_eq!(huella_de_carpeta(&v1), huella_v1, "panic en la escritura {n}: la version anterior cambio");
        // ninguna version a medias: lo que se llama vNNNN esta completo (o no existe)
        let esperado = {
            let t2 = Tmp::nueva();
            let (mut s2, _) = Sesion::abrir(&t2.xstage(), None, &OpcionesSesion::default()).unwrap();
            s2.guardar_version(&est1).unwrap();
            s2.guardar_version(&est2).unwrap();
            huella_de_carpeta(&s2.carpeta().join("versiones").join("v0002"))
        };
        for nombre in completas(&s).into_iter().filter(|x| x != "v0001") {
            assert_eq!(huella_de_carpeta(&s.carpeta().join("versiones").join(&nombre)), esperado, "panic en la escritura {n}: {nombre} quedo a medias");
        }
        // el trabajo no se pierde: la sesion sigue sin guardar lo de est2 y un reintento lo guarda entero
        assert!(s.sin_guardar(&est2), "panic en la escritura {n}: la sesion no debe dar por guardado lo que no se guardo");
        s.guardar_version(&est2).expect("el reintento guarda");
        let ultima = completas(&s).pop().unwrap();
        assert_eq!(huella_de_carpeta(&s.carpeta().join("versiones").join(&ultima)), esperado, "tras el reintento la ultima version es la completa");
        assert_eq!(huella_de_carpeta(&v1), huella_v1);
    }
    panic!("la prueba no agoto los puntos de escritura en 40 intentos");
}

#[test]
fn un_temporal_que_dejo_una_caida_no_cuenta_como_version_ni_estorba() {
    let t = Tmp::nueva();
    let (mut s, _) = Sesion::abrir(&t.xstage(), None, &OpcionesSesion::default()).unwrap();
    // lo que quedaria si el programa muriera a mitad de escribir la version 1
    let resto = s.carpeta().join("versiones").join(".nueva-v0001");
    std::fs::create_dir_all(resto.join("anim")).unwrap();
    std::fs::write(resto.join("scene.json"), b"{ a medias").unwrap();
    assert_eq!(s.guardar_version(&est_con(&[("A", 1.0)])).unwrap(), 1);
    assert_eq!(versiones(&s), vec!["v0001".to_string()], "el resto se limpio y la version es la completa");
    let json = std::fs::read_to_string(s.carpeta().join("versiones").join("v0001").join("scene.json")).unwrap();
    assert!(serde_json::from_str::<serde_json::Value>(&json).is_ok());
}
