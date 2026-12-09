//! La salvaguarda de produccion no depende de una variable de entorno: ademas de `PEGCRAFT_RUTAS_PROTEGIDAS` y de
//! `OpcionesSesion::protegidas`, se lee un archivo de configuracion del usuario (`rutas_protegidas.txt`, una ruta por linea) que vive
//! FUERA del repositorio. La union de todas manda. Las pruebas usan carpetas temporales: ninguna ruta real aparece aqui.

use pegcraft_ui_ir::sesion::{carpeta_de_configuracion_de, leer_rutas, rutas_protegidas, ErrorSesion, OpcionesSesion, Sesion};
use std::ffi::OsString;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};

static N: AtomicU32 = AtomicU32::new(0);

struct Tmp(PathBuf);

impl Tmp {
    fn nueva() -> Tmp {
        let n = N.fetch_add(1, Ordering::SeqCst);
        let d = std::env::temp_dir().join(format!("pegcraft_protegidas_{}_{n}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        Tmp(d)
    }
    /// Una escena sintetica en `<tmp>/<zona>/escena/escena.xstage`.
    fn escena(&self, zona: &str) -> PathBuf {
        let d = self.0.join(zona).join("escena");
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("escena.xstage"), b"<xstage/>").unwrap();
        d.join("escena.xstage")
    }
    fn config(&self, lineas: &str) -> PathBuf {
        let c = self.0.join("config");
        std::fs::create_dir_all(&c).unwrap();
        std::fs::write(c.join("rutas_protegidas.txt"), lineas).unwrap();
        c
    }
    fn contenido(&self, zona: &str) -> Vec<String> {
        let mut v: Vec<String> = std::fs::read_dir(self.0.join(zona)).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect();
        v.sort();
        v
    }
}

impl Drop for Tmp {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn os(s: &str) -> Option<OsString> {
    Some(OsString::from(s))
}

#[test]
fn el_archivo_se_lee_una_ruta_por_linea_sin_comentarios_ni_blancos() {
    let rutas = leer_rutas("# produccion\n\n  /a/b  \r\n/c d/e\n   # otro comentario\n\t\n");
    assert_eq!(rutas, vec![PathBuf::from("/a/b"), PathBuf::from("/c d/e")]);
    assert!(leer_rutas("").is_empty());
}

#[test]
fn la_carpeta_de_configuracion_es_appdata_en_windows_y_xdg_en_los_demas() {
    // Windows: %APPDATA%\pegcraft
    assert_eq!(carpeta_de_configuracion_de(os("X"), None, os("H"), true), Some(PathBuf::from("X").join("pegcraft")));
    assert_eq!(carpeta_de_configuracion_de(None, os("Y"), os("H"), true), None, "en Windows sin APPDATA no se inventa otra");
    // otros sistemas: $XDG_CONFIG_HOME/pegcraft y, si falta, $HOME/.config/pegcraft
    assert_eq!(carpeta_de_configuracion_de(os("X"), os("Y"), os("H"), false), Some(PathBuf::from("Y").join("pegcraft")));
    assert_eq!(carpeta_de_configuracion_de(None, None, os("H"), false), Some(PathBuf::from("H").join(".config").join("pegcraft")));
    // una variable vacia es una variable ausente
    assert_eq!(carpeta_de_configuracion_de(None, os(""), os("H"), false), Some(PathBuf::from("H").join(".config").join("pegcraft")));
    assert_eq!(carpeta_de_configuracion_de(None, None, None, false), None);
}

#[test]
fn una_ruta_del_archivo_de_configuracion_protege_sin_ninguna_variable() {
    let t = Tmp::nueva();
    let xs = t.escena("zona_protegida");
    let cfg = t.config(&format!("# solo para esta prueba\n{}\n", t.0.join("zona_protegida").display()));
    let op = OpcionesSesion { config: Some(cfg), ..Default::default() };
    let antes = t.contenido("zona_protegida");
    let r = Sesion::abrir(&xs, None, &op);
    match r {
        Err(ErrorSesion::Protegida(p)) => {
            let msg = ErrorSesion::Protegida(p.clone()).to_string();
            assert!(msg.contains("protegida") && msg.contains(&p.display().to_string()), "el motivo dice que ruta protege: {msg}");
            assert!(msg.contains("otra ubicacion"), "el motivo dice que hacer: {msg}");
        }
        otro => panic!("debia rechazarse por la ruta del archivo, salio {:?}", otro.map(|_| ())),
    }
    assert_eq!(t.contenido("zona_protegida"), antes, "no se escribio nada en la zona protegida");
}

#[test]
fn sin_esa_ruta_en_el_archivo_la_misma_escena_si_abre() {
    // el control de la prueba anterior: lo que protege es el archivo, no otra cosa
    let t = Tmp::nueva();
    let xs = t.escena("zona_libre");
    let cfg = t.config("# vacio\n");
    let op = OpcionesSesion { config: Some(cfg), ..Default::default() };
    let (s, _) = Sesion::abrir(&xs, None, &op).expect("abre");
    assert!(s.carpeta().starts_with(t.0.join("zona_libre")));
}

#[test]
fn la_union_de_opciones_y_archivo_manda_y_el_archivo_inexistente_no_es_error() {
    let t = Tmp::nueva();
    let (a, b) = (t.escena("zona_a"), t.escena("zona_b"));
    let cfg = t.config(&format!("{}\n", t.0.join("zona_b").display()));
    let op = OpcionesSesion { config: Some(cfg), protegidas: vec![t.0.join("zona_a")], ..Default::default() };
    assert!(matches!(Sesion::abrir(&a, None, &op), Err(ErrorSesion::Protegida(_))), "la protege la opcion");
    assert!(matches!(Sesion::abrir(&b, None, &op), Err(ErrorSesion::Protegida(_))), "la protege el archivo");
    let todas = rutas_protegidas(&op);
    assert!(todas.contains(&t.0.join("zona_a")) && todas.contains(&t.0.join("zona_b")), "{todas:?}");
    // una carpeta de configuracion sin archivo: nada protegido por ahi
    let sin_archivo = OpcionesSesion { config: Some(t.0.join("no_existe")), ..Default::default() };
    assert!(rutas_protegidas(&sin_archivo).iter().all(|p| !p.starts_with(&t.0)));
    // el rechazo no escribe nada en ninguna de las dos zonas
    assert_eq!(t.contenido("zona_a"), vec!["escena".to_string()]);
    assert_eq!(t.contenido("zona_b"), vec!["escena".to_string()]);
}

#[test]
fn un_contenedor_alternativo_fuera_de_la_zona_protegida_si_permite_la_sesion() {
    let t = Tmp::nueva();
    let xs = t.escena("zona_protegida");
    let cfg = t.config(&format!("{}\n", t.0.join("zona_protegida").display()));
    let otra = t.0.join("otra");
    std::fs::create_dir(&otra).unwrap();
    let op = OpcionesSesion { config: Some(cfg), contenedor: Some(otra.clone()), ..Default::default() };
    let (s, _) = Sesion::abrir(&xs, None, &op).expect("abre en la otra ubicacion");
    assert!(s.carpeta().starts_with(&otra));
    assert_eq!(t.contenido("zona_protegida"), vec!["escena".to_string()], "en la zona protegida sigue sin haber nada nuevo");
}
