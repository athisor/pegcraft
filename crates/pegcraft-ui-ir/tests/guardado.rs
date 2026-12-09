//! Guardado en el estudio: identidad de pieza entre fotogramas (G0), sesion en disco con diario (G1), ediciones que sobreviven al
//! cambio de fotograma (G2) y «Guardar» como version de la sesion (G3). Decisiones del dueño en `docs/informes/guardado-g0-g3.md`.
//!
//! Estas pruebas llaman al Python de verdad (`PEGCRAFT_PYTHON` o `python`) sobre una escena SINTETICA generada en una carpeta
//! temporal con `ejemplos/escena_minima/generar.py --variante`: el Circulo no tiene dibujo en los cuadros 9-16 y el Cuadrado cambia
//! de dibujo en el 13, asi que la posicion de las piezas en el arbol horneado cambia de un fotograma a otro.

use pegcraft_ui_contract::{CommandResult, PropertyValue, StudioBackend, UiCommand};
use pegcraft_ui_ir::sesion::{self, ErrorSesion, OpcionesSesion};
use pegcraft_ui_ir::xstage::Horneador;
use pegcraft_ui_ir::SceneIrBackend;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

fn raiz() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn python() -> String {
    std::env::var("PEGCRAFT_PYTHON").unwrap_or_else(|_| "python".into())
}

fn horneador() -> Horneador {
    Horneador { python: python(), raiz: Some(raiz()) }
}

/// Carpeta temporal propia de una prueba, con la escena sintetica en `<tmp>/escena/`.
struct Tmp(PathBuf);

static N: AtomicU32 = AtomicU32::new(0);

impl Tmp {
    fn nueva() -> Tmp {
        let n = N.fetch_add(1, Ordering::SeqCst);
        let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
        let d = std::env::temp_dir().join(format!("pegcraft_guardado_{}_{n}_{nanos}", std::process::id()));
        std::fs::create_dir(&d).unwrap();
        let ok = std::process::Command::new(python()).arg("-I").arg(raiz().join("ejemplos/escena_minima/generar.py")).arg("--variante").arg(d.join("escena")).output().unwrap();
        assert!(ok.status.success(), "no se pudo generar la escena sintetica: {}", String::from_utf8_lossy(&ok.stderr));
        Tmp(d)
    }
    fn xstage(&self) -> PathBuf {
        self.0.join("escena").join("escena.xstage")
    }
    /// Lo que hay junto a la carpeta de la escena (donde viven las sesiones).
    fn contenedor(&self) -> Vec<String> {
        let mut v: Vec<String> = std::fs::read_dir(&self.0).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect();
        v.sort();
        v
    }
}

impl Drop for Tmp {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn abrir(t: &Tmp, f: u32) -> SceneIrBackend {
    SceneIrBackend::abrir_xstage_en_sesion(&t.xstage(), f, horneador(), &OpcionesSesion::default()).expect("abre la escena con sesion")
}

fn ir_al(b: &mut SceneIrBackend, f: u32) {
    assert!(b.dispatch(UiCommand::SetFrame(f)).is_applied());
    b.esperar_horneado();
    assert_eq!(b.snapshot().scene_meta.current_frame, f);
}

/// Ruta posicional de la pieza con ese `id` de scene_ir en el fotograma que se ve.
fn pos(b: &SceneIrBackend, id: &str) -> String {
    b.nodos().into_iter().find(|(_, n)| n == id).unwrap_or_else(|| panic!("no hay un nodo {id}: {:?}", b.nodos())).0
}

fn elegir(b: &mut SceneIrBackend, id: &str) -> String {
    let p = pos(b, id);
    let r = b.dispatch(UiCommand::SelectNodes(vec![p.clone()]));
    assert!(!r.is_rejected(), "{r:?}");
    p
}

fn opacidad(b: &mut SceneIrBackend, id: &str) -> f64 {
    elegir(b, id);
    let np = b.snapshot().node_properties.as_ref().expect("propiedades del nodo elegido");
    for s in &np.sections {
        for c in &s.controls {
            if c.key == "opacity" {
                if let PropertyValue::Float(v) = c.value {
                    return v;
                }
            }
        }
    }
    panic!("sin opacidad");
}

fn poner_opacidad(b: &mut SceneIrBackend, id: &str, v: f64) {
    let p = pos(b, id);
    let r = b.dispatch(UiCommand::SetNodeProperty { node_id: p, key: "opacity".into(), value: PropertyValue::Float(v), commit: true });
    assert!(r.is_applied(), "{r:?}");
}

fn huella(b: &SceneIrBackend) -> u64 {
    b.snapshot().viewport.frame_image.pixels.iter().fold(1469598103934665603u64, |h, p| (h ^ *p as u64).wrapping_mul(1099511628211))
}

/// Centro de la caja de la pieza (en el lienzo) con todas las ediciones aplicadas.
fn centro(b: &mut SceneIrBackend, id: &str) -> [f32; 2] {
    elegir(b, id);
    b.snapshot().viewport.gizmos.selection_box.as_ref().expect("caja de la seleccion").center
}

fn mover(b: &mut SceneIrBackend, id: &str, dx: f32) {
    elegir(b, id);
    let r = b.dispatch(UiCommand::TransformSelectionDraft { dx, dy: 0.0, d_rot: 0.0, d_sx: 0.0, d_sy: 0.0, anchor: None, commit: true });
    assert!(r.is_applied(), "{r:?}");
}

fn leer(p: &Path) -> Vec<u8> {
    std::fs::read(p).unwrap()
}

// ---------------------------------------------------------------- G0

#[test]
fn g0_la_clave_de_pieza_es_estable_entre_fotogramas_y_la_ruta_posicional_no() {
    let t = Tmp::nueva();
    let carpeta = t.0.join("g0");
    std::fs::create_dir(&carpeta).unwrap();
    let h = horneador();
    // (clave, ruta posicional) de cada pieza, por fotograma
    let mut por_cuadro: Vec<(u32, Vec<(String, String)>)> = Vec::new();
    for f in [1u32, 9, 12, 13, 17, 24] {
        let ruta = h.hornear(&t.xstage(), f, &carpeta.join(format!("f{f}"))).unwrap();
        let doc = pegcraft_scene_ir::parse(&std::fs::read_to_string(ruta).unwrap()).expect("scene_ir 1.3");
        fn rec(ns: &[pegcraft_scene_ir::Node], pref: &str, out: &mut Vec<(String, String)>) {
            for (i, n) in ns.iter().enumerate() {
                let r = format!("{pref}{i}");
                if let Some(p) = n.pieza() {
                    out.push((p.key.clone(), r.clone()));
                }
                if let pegcraft_scene_ir::Node::Group(g) = n {
                    rec(&g.children, &format!("{r}."), out);
                }
            }
        }
        let mut v = Vec::new();
        rec(&doc.layers, "", &mut v);
        por_cuadro.push((f, v));
    }
    let ruta_de = |f: u32, clave: &str| por_cuadro.iter().find(|(c, _)| *c == f).unwrap().1.iter().find(|(k, _)| k == clave).map(|(_, r)| r.clone());
    // la pieza sigue teniendo la misma clave en todos los fotogramas donde esta; el Circulo falta en 9, 12 y 13 (celda vacia)
    for clave in ["Top/Fondo@0", "Top/Cuadrado@0", "Top/Triangulo@0"] {
        for f in [1, 9, 12, 13, 17, 24] {
            assert!(ruta_de(f, clave).is_some(), "{clave} esta en el fotograma {f}");
        }
    }
    assert!(ruta_de(1, "Top/Circulo@0").is_some() && ruta_de(17, "Top/Circulo@0").is_some());
    for f in [9, 12, 13] {
        assert!(ruta_de(f, "Top/Circulo@0").is_none(), "el Circulo no tiene dibujo en el fotograma {f}");
    }
    // ... pero su ruta posicional NO es estable: el Cuadrado es 0.2 con Circulo y 0.1 sin el
    assert_eq!(ruta_de(1, "Top/Cuadrado@0").as_deref(), Some("0.2"));
    assert_eq!(ruta_de(9, "Top/Cuadrado@0").as_deref(), Some("0.1"));
    assert_ne!(ruta_de(1, "Top/Triangulo@0"), ruta_de(9, "Top/Triangulo@0"));
}

// ---------------------------------------------------------------- G1

#[test]
fn g1_abrir_crea_la_sesion_al_lado_de_la_carpeta_de_la_escena_sin_tocar_el_xstage() {
    let t = Tmp::nueva();
    let original = leer(&t.xstage());
    let huella_original = sesion::huella(&original);
    assert_eq!(t.contenedor(), vec!["escena".to_string()]);
    let b = abrir(&t, 1);
    assert_eq!(t.contenedor(), vec!["escena".to_string(), "escena.sesion-0001".to_string()], "la sesion queda al lado de la carpeta de la escena");
    let s = b.carpeta_de_sesion().unwrap().to_path_buf();
    assert_eq!(s, t.0.join("escena.sesion-0001"));
    for f in ["sesion.json", "bloqueo.json", "scene.json"] {
        assert!(s.join(f).is_file(), "{f}");
    }
    assert!(s.join("anim").is_dir() && s.join(".journal").is_dir() && s.join("versiones").is_dir());
    let cab = std::fs::read_to_string(s.join("sesion.json")).unwrap();
    assert!(cab.contains(&format!("{huella_original:016x}")), "la cabecera guarda la huella del .xstage al abrir: {cab}");
    assert_eq!(leer(&t.xstage()), original, "el .xstage original no se toca");
    let b2 = abrir(&t, 1);
    assert_eq!(b2.carpeta_de_sesion().unwrap(), t.0.join("escena.sesion-0002"), "cada apertura es una sesion nueva (nombre unico, sin exist_ok)");
    drop((b, b2));
}

#[test]
fn g1_cerrar_sin_guardar_borra_la_sesion() {
    let t = Tmp::nueva();
    let mut b = abrir(&t, 1);
    poner_opacidad(&mut b, "Top/Cuadrado", 0.5);
    b.esperar_diario();
    assert!(b.carpeta_de_sesion().unwrap().exists());
    drop(b);
    assert_eq!(t.contenedor(), vec!["escena".to_string()], "cerrar sin guardar descarta y limpia la sesion");
}

#[test]
fn g1_una_escena_en_ubicacion_protegida_no_crea_nada_y_pide_otra_ubicacion() {
    let t = Tmp::nueva();
    let op = OpcionesSesion { protegidas: vec![t.0.clone()], ..Default::default() };
    let r = SceneIrBackend::abrir_xstage_en_sesion(&t.xstage(), 1, horneador(), &op);
    match r {
        Err(ErrorSesion::Protegida(p)) => assert_eq!(p, t.0),
        Err(otro) => panic!("se esperaba Protegida: {otro}"),
        Ok(_) => panic!("abrio una sesion en una ubicacion protegida"),
    }
    assert_eq!(t.contenedor(), vec!["escena".to_string()], "no se creo nada");
    assert!(format!("{}", ErrorSesion::Protegida(t.0.clone())).contains("indique otra ubicacion"));
    // con otra ubicacion si abre, y la sesion queda ahi
    let otra = t.0.join("otra");
    std::fs::create_dir(&otra).unwrap();
    let op = OpcionesSesion { protegidas: vec![t.0.join("escena").parent().unwrap().to_path_buf()], contenedor: Some(otra.clone()), ..Default::default() };
    assert!(matches!(SceneIrBackend::abrir_xstage_en_sesion(&t.xstage(), 1, horneador(), &op), Err(ErrorSesion::Protegida(_))), "la otra ubicacion tambien esta bajo la protegida");
    let op = OpcionesSesion { protegidas: vec![t.0.join("escena")], contenedor: Some(otra.clone()), ..Default::default() };
    let b = SceneIrBackend::abrir_xstage_en_sesion(&t.xstage(), 1, horneador(), &op).expect("abre en la otra ubicacion");
    assert!(b.carpeta_de_sesion().unwrap().starts_with(&otra));
}

#[test]
fn g1_el_diario_se_escribe_a_medida_que_se_edita_y_tras_una_caida_se_recupera() {
    let t = Tmp::nueva();
    let mut b = abrir(&t, 1);
    let s = b.carpeta_de_sesion().unwrap().to_path_buf();
    let diario = s.join(".journal").join("actual.jsonl");
    poner_opacidad(&mut b, "Top/Cuadrado", 0.4);
    b.esperar_diario();
    assert_eq!(std::fs::read_to_string(&diario).unwrap().lines().count(), 1, "un paso confirmado = una linea");
    poner_opacidad(&mut b, "Top/Triangulo", 0.25);
    b.esperar_diario();
    assert_eq!(std::fs::read_to_string(&diario).unwrap().lines().count(), 2);
    // un borrador (arrastre en curso) no se escribe hasta el commit
    let p = pos(&b, "Top/Fondo");
    b.dispatch(UiCommand::SetNodeProperty { node_id: p, key: "opacity".into(), value: PropertyValue::Float(0.9), commit: false });
    b.esperar_diario();
    assert_eq!(std::fs::read_to_string(&diario).unwrap().lines().count(), 2, "un borrador no entra al diario");
    // la caida: el programa muere sin limpiar; la linea que se estaba escribiendo queda cortada
    b.simular_caida();
    assert!(s.exists(), "la caida deja la sesion");
    use std::io::Write;
    let mut f = std::fs::OpenOptions::new().append(true).open(&diario).unwrap();
    f.write_all(b"{\"n\":3,\"etiqueta\":\"Opaci").unwrap();
    drop(f);
    sesion::marcar_bloqueo_de(&s, 0).unwrap();
    let h = sesion::huerfanas(&t.xstage(), &OpcionesSesion::default());
    assert_eq!(h.len(), 1, "{h:?}");
    assert_eq!(h[0].carpeta, s);
    // recuperar: se reproduce el diario; la linea cortada se descarta con aviso
    let op = OpcionesSesion { recuperar: Some(s.clone()), ..Default::default() };
    let mut b = SceneIrBackend::abrir_xstage_en_sesion(&t.xstage(), 1, horneador(), &op).expect("recupera");
    assert_eq!(b.carpeta_de_sesion().unwrap(), s);
    assert!((opacidad(&mut b, "Top/Cuadrado") - 0.4).abs() < 1e-9);
    assert!((opacidad(&mut b, "Top/Triangulo") - 0.25).abs() < 1e-9);
    assert!((opacidad(&mut b, "Top/Fondo") - 1.0).abs() < 1e-9, "el borrador de antes de la caida no se recupera");
    assert!(b.snapshot().messages.log.iter().any(|l| l.text.contains("cortada")), "avisa de la linea cortada: {:?}", b.snapshot().messages.log);
    assert!(b.sin_guardar(), "lo recuperado esta sin guardar");
    drop(b);
    assert_eq!(t.contenedor(), vec!["escena".to_string()], "tras recuperar y cerrar sin guardar se limpia");
}

#[test]
fn g1_una_sesion_viva_no_se_ofrece_como_huerfana() {
    let t = Tmp::nueva();
    let mut b = abrir(&t, 1);
    poner_opacidad(&mut b, "Top/Cuadrado", 0.4);
    b.esperar_diario();
    assert!(sesion::huerfanas(&t.xstage(), &OpcionesSesion::default()).is_empty(), "esta abierta por este mismo proceso");
}

// ---------------------------------------------------------------- G2

#[test]
fn g2_una_edicion_de_pieza_sobrevive_al_cambio_de_fotograma_aunque_la_pieza_cambie_de_posicion() {
    let t = Tmp::nueva();
    let mut b = abrir(&t, 1);
    assert_eq!(pos(&b, "Top/Cuadrado"), "n0.2");
    poner_opacidad(&mut b, "Top/Cuadrado", 0.5);
    // en el fotograma 9 el Circulo no esta: el Cuadrado pasa a n0.1 y el Triangulo a n0.2
    ir_al(&mut b, 9);
    assert_eq!(pos(&b, "Top/Cuadrado"), "n0.1");
    assert_eq!(pos(&b, "Top/Triangulo"), "n0.2");
    assert!((opacidad(&mut b, "Top/Cuadrado") - 0.5).abs() < 1e-9, "la edicion siguio a la pieza");
    assert!((opacidad(&mut b, "Top/Triangulo") - 1.0).abs() < 1e-9, "y no se fue a la pieza que ahora ocupa su ruta");
    // al volver, sigue ahi
    ir_al(&mut b, 1);
    assert!((opacidad(&mut b, "Top/Cuadrado") - 0.5).abs() < 1e-9);
    assert!(!b.snapshot().messages.log.iter().any(|l| l.text.contains("descartaron")), "ya no se descartan ediciones");
    assert!(b.poll_events().iter().all(|a| !a.text.contains("descartaron")));
}

#[test]
fn g2_la_pila_de_deshacer_sobrevive_al_cambio_de_fotograma() {
    let t = Tmp::nueva();
    let mut b = abrir(&t, 1);
    poner_opacidad(&mut b, "Top/Cuadrado", 0.5);
    ir_al(&mut b, 9);
    assert!(b.snapshot().undo_state.can_undo, "la pila no se vacia al cambiar de fotograma");
    assert_eq!(b.dispatch(UiCommand::Undo), CommandResult::Applied);
    assert!((opacidad(&mut b, "Top/Cuadrado") - 1.0).abs() < 1e-9, "deshacer desde otro fotograma revierte la edicion de pieza");
    assert!(b.snapshot().undo_state.can_redo);
    assert_eq!(b.dispatch(UiCommand::Redo), CommandResult::Applied);
    assert!((opacidad(&mut b, "Top/Cuadrado") - 0.5).abs() < 1e-9);
}

#[test]
fn g2_sin_animar_una_transformacion_vale_para_toda_la_capa() {
    let t = Tmp::nueva();
    let mut base = abrir(&t, 1);
    ir_al(&mut base, 20);
    let c0 = centro(&mut base, "Top/Triangulo");
    let mut b = abrir(&t, 1);
    mover(&mut b, "Top/Triangulo", 40.0);
    ir_al(&mut b, 20);
    let c = centro(&mut b, "Top/Triangulo");
    assert!((c[0] - c0[0] - 40.0).abs() < 0.01, "en el fotograma 20 la pieza esta 40 px a la derecha: {c:?} contra {c0:?}");
    assert!(huella(&b) != huella(&base), "se ve en la imagen");
}

#[test]
fn g2_con_animar_una_transformacion_es_una_llave_y_entre_llaves_se_interpola() {
    let t = Tmp::nueva();
    let mut base = abrir(&t, 1);
    let (b1, b3, b5, b10) = {
        let mut v = Vec::new();
        for f in [1u32, 3, 5, 10] {
            ir_al_o_quedarse(&mut base, f);
            v.push(centro(&mut base, "Top/Triangulo")[0]);
        }
        (v[0], v[1], v[2], v[3])
    };
    let mut b = abrir(&t, 1);
    assert!(b.dispatch(UiCommand::SelectTool("animate_current".into())).is_applied());
    mover(&mut b, "Top/Triangulo", 40.0); // llave en el fotograma 1: +40
    ir_al(&mut b, 5);
    // con una sola llave vale la mas cercana (+40); una segunda llave de +100 sobre eso da +140
    assert!((centro(&mut b, "Top/Triangulo")[0] - b5 - 40.0).abs() < 0.01);
    mover(&mut b, "Top/Triangulo", 100.0);
    assert!((centro(&mut b, "Top/Triangulo")[0] - b5 - 140.0).abs() < 0.01, "llave en el fotograma 5: +140");
    ir_al(&mut b, 1);
    assert!((centro(&mut b, "Top/Triangulo")[0] - b1 - 40.0).abs() < 0.01, "la llave del fotograma 1 sigue en +40");
    ir_al(&mut b, 3);
    assert!((centro(&mut b, "Top/Triangulo")[0] - b3 - 90.0).abs() < 0.01, "entre las llaves (+40 y +140) el fotograma 3 queda en +90: la interpolacion se recalcula");
    ir_al(&mut b, 10);
    assert!((centro(&mut b, "Top/Triangulo")[0] - b10 - 140.0).abs() < 0.01, "pasada la ultima llave vale la ultima");
}

fn ir_al_o_quedarse(b: &mut SceneIrBackend, f: u32) {
    if b.snapshot().scene_meta.current_frame != f {
        ir_al(b, f);
    }
}

#[test]
fn g2_un_cambio_de_forma_vale_en_todos_los_fotogramas_donde_ese_dibujo_esta_expuesto() {
    let t = Tmp::nueva();
    // base: la imagen de cada fotograma sin editar
    let mut base = abrir(&t, 2);
    let (base2, base13) = {
        let h2 = huella(&base);
        ir_al(&mut base, 13);
        (h2, huella(&base))
    };
    drop(base);
    let mut b = abrir(&t, 1);
    assert!(b.dispatch(UiCommand::EnterGroup(pos(&b, "Top/Cuadrado"))).is_applied());
    // la primera forma del Cuadrado en su dibujo 1 (sin id propio: se identifica por pieza + dibujo + indice)
    let forma = format!("{}.0", pos(&b, "Top/Cuadrado"));
    assert!(b.dispatch(UiCommand::SelectNodes(vec![forma])).is_applied());
    assert!(b.dispatch(UiCommand::DeleteSelectedNodes).is_applied());
    ir_al(&mut b, 2);
    assert_ne!(huella(&b), base2, "el dibujo 1 sigue expuesto en el fotograma 2: la forma borrada no esta");
    ir_al(&mut b, 12);
    let h12 = huella(&b);
    ir_al(&mut b, 13);
    assert_eq!(huella(&b), base13, "en el fotograma 13 el Cuadrado expone el dibujo 2: la forma borrada es otra y no se toca");
    ir_al(&mut b, 12);
    assert_eq!(huella(&b), h12);
}

#[test]
fn g2_la_seleccion_y_el_grupo_abierto_siguen_a_la_pieza() {
    let t = Tmp::nueva();
    let mut b = abrir(&t, 1);
    assert!(b.dispatch(UiCommand::EnterGroup(pos(&b, "Top/Cuadrado"))).is_applied());
    assert_eq!(b.snapshot().node_graph.current_scope.last().map(String::as_str), Some("Top/Cuadrado"));
    ir_al(&mut b, 9);
    assert_eq!(b.snapshot().node_graph.current_scope.last().map(String::as_str), Some("Top/Cuadrado"), "sigue dentro del Cuadrado aunque cambie su ruta");
}

// ---------------------------------------------------------------- G3

#[test]
fn g3_guardar_se_habilita_con_la_sesion_y_no_sin_ella() {
    let t = Tmp::nueva();
    let b = abrir(&t, 1);
    assert!(b.supports_custom_action("file.save"));
    assert!(!b.supports_custom_action("file.open"));
    let sin = SceneIrBackend::abrir_xstage(&t.xstage(), 1, horneador()).unwrap();
    assert!(!sin.supports_custom_action("file.save"), "sin sesion no hay donde guardar");
    let mut sin = sin;
    assert!(sin.dispatch(UiCommand::CustomAction("file.save".into())).is_rejected());
    assert_eq!(t.contenedor(), vec!["escena".to_string(), "escena.sesion-0001".to_string()], "abrir sin sesion no crea nada");
}

#[test]
fn g3_guardar_escribe_una_version_en_la_sesion_y_nunca_toca_el_xstage() {
    let t = Tmp::nueva();
    let original = leer(&t.xstage());
    let mut b = abrir(&t, 1);
    let s = b.carpeta_de_sesion().unwrap().to_path_buf();
    assert_eq!(b.dispatch(UiCommand::CustomAction("file.save".into())), CommandResult::Unchanged, "sin cambios no hay nada que guardar");
    poner_opacidad(&mut b, "Top/Cuadrado", 0.5);
    mover(&mut b, "Top/Triangulo", 40.0);
    assert!(b.sin_guardar());
    assert_eq!(b.dispatch(UiCommand::CustomAction("file.save".into())), CommandResult::Applied);
    assert!(!b.sin_guardar());
    assert_eq!(b.versiones_guardadas(), 1);
    // un archivo por instancia en la sesion y copia en versiones/v0001
    let anim = |d: &Path| -> Vec<String> { let mut v: Vec<String> = std::fs::read_dir(d.join("anim")).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect(); v.sort(); v };
    assert_eq!(anim(&s).len(), 2, "Cuadrado y Triangulo: {:?}", anim(&s));
    assert_eq!(anim(&s), anim(&s.join("versiones").join("v0001")));
    assert_eq!(leer(&s.join("scene.json")), leer(&s.join("versiones/v0001/scene.json")));
    let textos: Vec<String> = anim(&s).iter().map(|f| std::fs::read_to_string(s.join("anim").join(f)).unwrap()).collect();
    assert!(textos.iter().any(|t| t.contains("Top/Cuadrado@0") && t.contains("\"opacidad\": 0.5")), "{textos:?}");
    assert!(textos.iter().any(|t| t.contains("Top/Triangulo@0") && t.contains("capa")), "{textos:?}");
    assert_eq!(std::fs::read_to_string(s.join(".journal/actual.jsonl")).unwrap(), "", "guardar reinicia el diario");
    assert!(!std::fs::read_dir(s.join("anim")).unwrap().any(|e| e.unwrap().file_name().to_string_lossy().ends_with(".tmp")), "sin temporales");
    assert_eq!(leer(&t.xstage()), original, "el .xstage original no se toca");
    // guardar de nuevo sin cambios no crea otra version; con cambios, si, y solo reescribe el archivo sucio
    assert_eq!(b.dispatch(UiCommand::CustomAction("file.save".into())), CommandResult::Unchanged);
    let antes: Vec<Vec<u8>> = anim(&s).iter().map(|f| leer(&s.join("anim").join(f))).collect();
    poner_opacidad(&mut b, "Top/Cuadrado", 0.25);
    assert_eq!(b.dispatch(UiCommand::CustomAction("file.save".into())), CommandResult::Applied);
    assert_eq!(b.versiones_guardadas(), 2);
    let despues: Vec<Vec<u8>> = anim(&s).iter().map(|f| leer(&s.join("anim").join(f))).collect();
    assert_eq!(antes.iter().zip(&despues).filter(|(a, b)| a != b).count(), 1, "solo cambio el archivo de la instancia editada");
}

#[test]
fn g3_cerrar_con_una_version_guardada_conserva_lo_guardado_y_descarta_el_resto() {
    let t = Tmp::nueva();
    let mut b = abrir(&t, 1);
    let s = b.carpeta_de_sesion().unwrap().to_path_buf();
    poner_opacidad(&mut b, "Top/Cuadrado", 0.5);
    assert_eq!(b.dispatch(UiCommand::CustomAction("file.save".into())), CommandResult::Applied);
    poner_opacidad(&mut b, "Top/Triangulo", 0.25); // sin guardar
    b.esperar_diario();
    let guardado = leer(&s.join("scene.json"));
    drop(b);
    assert!(s.join("versiones/v0001").is_dir() && s.join("scene.json").is_file(), "lo guardado queda");
    assert!(!s.join(".journal").exists(), "lo que no se guardo se descarta");
    assert_eq!(leer(&s.join("scene.json")), guardado);
    assert_eq!(std::fs::read_dir(s.join("anim")).unwrap().count(), 1, "solo la instancia guardada");
}
