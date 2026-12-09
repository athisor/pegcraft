//! Deshacer diferencial con tope por memoria (decision del dueño: el deshacer vive SOLO en memoria, mientras el programa esta
//! abierto). Cada paso es un cambio con su inverso (`Cambio`), no una instantanea completa de la edicion.
//!
//! Criterios (diseño G1): `apply` + `undo` = estado igual; N ediciones con un tope chico no lo superan; 200 borradores
//! (`commit:false`) + 1 confirmacion (`commit:true`) = 1 paso; el costo de un paso no depende de cuantas piezas tiene la escena.

use pegcraft_ui_contract::{PropertyValue, StudioBackend, UiCommand};
use pegcraft_ui_ir::deshacer::{Cambio, Pila};
use pegcraft_ui_ir::estable::Estable;
use pegcraft_ui_ir::SceneIrBackend;
use std::path::PathBuf;

fn estable_con(n: usize) -> Estable {
    let mut e = Estable::default();
    for i in 0..n {
        e.opacidad.insert(format!("pieza{i:05}"), 1.0);
    }
    e
}

/// Una edicion pseudoaleatoria y determinista (sin dependencias): toca opacidad, visibilidad, llaves o la capa de una pieza.
fn editar(e: &mut Estable, k: usize) {
    let id = format!("pieza{:05}", (k * 7919) % 20);
    match k % 5 {
        0 => {
            e.opacidad.insert(id, (k % 100) as f64 / 100.0);
        }
        1 => {
            if !e.desactivados.remove(&id) {
                e.desactivados.insert(id);
            }
        }
        2 => {
            e.llaves.entry(id).or_default().insert((k % 24) as u32 + 1, [1.0, 0.0, 0.0, 1.0, k as f64, -(k as f64)]);
        }
        3 => {
            e.capa.insert(id, [1.0, 0.0, 0.0, 1.0, (k % 9) as f64, 0.0]);
        }
        _ => {
            e.posiciones.insert(id, [k as f32, 2.0]);
        }
    }
}

#[test]
fn aplicar_y_deshacer_devuelve_el_mismo_estado() {
    let mut est = estable_con(50);
    let inicial = est.clone();
    let mut pila = Pila::con_tope(usize::MAX);
    let mut estados = vec![est.clone()];
    for k in 0..200 {
        let antes = est.clone();
        editar(&mut est, k);
        pila.registrar(&format!("paso {k}"), Cambio::entre(&antes, &est));
        estados.push(est.clone());
    }
    let final_ = est.clone();
    // deshacer paso a paso: cada estado intermedio vuelve exacto
    for k in (0..200).rev() {
        assert!(pila.deshacer(&mut est).is_some());
        assert_eq!(est, estados[k], "tras deshacer el paso {k}");
    }
    assert_eq!(est, inicial);
    assert!(pila.deshacer(&mut est).is_none(), "no queda nada por deshacer");
    // rehacer lleva al final, tambien paso a paso
    for k in 1..=200 {
        assert!(pila.rehacer(&mut est).is_some());
        assert_eq!(est, estados[k], "tras rehacer el paso {k}");
    }
    assert_eq!(est, final_);
}

#[test]
fn diez_mil_ediciones_con_un_tope_chico_no_lo_superan() {
    let tope = 16 * 1024;
    let mut est = estable_con(50);
    let mut pila = Pila::con_tope(tope);
    let mut max = 0;
    for k in 0..10_000 {
        let antes = est.clone();
        editar(&mut est, k);
        pila.registrar("x", Cambio::entre(&antes, &est));
        assert!(pila.bytes() <= tope, "paso {k}: {} bytes superan el tope {tope}", pila.bytes());
        max = max.max(pila.bytes());
    }
    assert!(max > tope / 2, "el tope se uso de verdad (maximo {max} de {tope}): la prueba no es vacia");
    assert!(pila.profundidad_deshacer() > 10, "con el tope chico aun quedan pasos que deshacer");
    assert!(pila.profundidad_deshacer() < 10_000, "los pasos mas viejos se descartaron");
    assert!(pila.descartados() > 0);
    // lo que queda se deshace de verdad: al agotarlo el estado coincide con el de hace `profundidad` pasos
    let n = pila.profundidad_deshacer();
    let mut r = est.clone();
    for _ in 0..n {
        pila.deshacer(&mut r).unwrap();
    }
    let mut referencia = estable_con(50);
    for k in 0..(10_000 - n) {
        editar(&mut referencia, k);
    }
    assert_eq!(r, referencia);
}

#[test]
fn un_paso_cuesta_lo_mismo_con_diez_piezas_que_con_cinco_mil() {
    let (mut chica, mut grande) = (estable_con(10), estable_con(5000));
    let (a1, a2) = (chica.clone(), grande.clone());
    chica.opacidad.insert("pieza00003".into(), 0.5);
    grande.opacidad.insert("pieza00003".into(), 0.5);
    let (c1, c2) = (Cambio::entre(&a1, &chica), Cambio::entre(&a2, &grande));
    assert_eq!(c1.bytes(), c2.bytes(), "el costo de un paso no depende del tamaño de la escena");
    assert!(c2.bytes() < 1024, "un paso de una propiedad cabe en menos de 1 KB, pesa {}", c2.bytes());
}

#[test]
fn un_paso_sin_cambios_es_vacio_y_no_se_registra() {
    let e = estable_con(5);
    let c = Cambio::entre(&e, &e);
    assert!(c.es_vacio());
    assert_eq!(c.bytes(), 0);
}

// ---------------------------------------------------------------- en el backend

fn abrir() -> SceneIrBackend {
    SceneIrBackend::abrir(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("ejemplos").join("escena_basica.json")).expect("el ejemplo abre")
}

fn id(b: &SceneIrBackend, nombre: &str) -> String {
    b.nodos().into_iter().find(|(_, n)| n == nombre).unwrap().0
}

fn opacidad(b: &mut SceneIrBackend, nodo: &str, v: f64, commit: bool) {
    b.dispatch(UiCommand::SetNodeProperty { node_id: nodo.into(), key: "opacity".into(), value: PropertyValue::Float(v), commit });
}

#[test]
fn doscientos_borradores_y_una_confirmacion_son_un_solo_paso() {
    let mut b = abrir();
    let sol = id(&b, "sol");
    let imagen0 = b.snapshot().viewport.frame_image.pixels.to_vec();
    for k in 0..200 {
        opacidad(&mut b, &sol, 1.0 - (k as f64) / 400.0, false);
        assert_eq!(b.snapshot().undo_state.undo_depth, 0, "un borrador no es un paso");
    }
    opacidad(&mut b, &sol, 0.3, true);
    let u = &b.snapshot().undo_state;
    assert_eq!(u.undo_depth, 1, "200 borradores + 1 confirmacion = 1 paso");
    assert!(u.can_undo && !u.can_redo);
    assert_eq!(u.undo_label.as_deref(), Some("Opacidad"));
    // un solo deshacer devuelve el valor de ANTES del gesto (no el de un borrador intermedio)
    assert!(b.dispatch(UiCommand::Undo).is_applied());
    assert_eq!(b.snapshot().undo_state.undo_depth, 0);
    assert_eq!(b.snapshot().undo_state.redo_depth, 1);
    assert_eq!(b.snapshot().viewport.frame_image.pixels.to_vec(), imagen0, "un solo deshacer devuelve la imagen de antes del gesto");
    assert!(!b.dispatch(UiCommand::Undo).is_applied(), "ya no hay mas pasos");
}

#[test]
fn deshacer_y_rehacer_en_el_backend_vuelven_al_estado_exacto() {
    let mut b = abrir();
    let (sol, figura) = (id(&b, "sol"), id(&b, "figura"));
    let imagen0 = b.snapshot().viewport.frame_image.pixels.to_vec();
    opacidad(&mut b, &sol, 0.2, true);
    opacidad(&mut b, &figura, 0.5, true);
    let imagen2 = b.snapshot().viewport.frame_image.pixels.to_vec();
    assert_ne!(imagen0, imagen2);
    b.dispatch(UiCommand::Undo);
    b.dispatch(UiCommand::Undo);
    assert_eq!(b.snapshot().viewport.frame_image.pixels.to_vec(), imagen0, "deshacer dos pasos devuelve la imagen original");
    b.dispatch(UiCommand::Redo);
    b.dispatch(UiCommand::Redo);
    assert_eq!(b.snapshot().viewport.frame_image.pixels.to_vec(), imagen2, "rehacer dos pasos devuelve la imagen editada");
}

#[test]
fn el_tope_de_memoria_se_configura_y_se_informa_en_el_contrato() {
    let mut b = abrir().con_tope_de_deshacer(2048);
    let sol = id(&b, "sol");
    assert_eq!(b.snapshot().undo_state.memory_limit, 2048);
    for k in 0..300 {
        opacidad(&mut b, &sol, (k % 100) as f64 / 100.0 + 0.001, true);
        let u = &b.snapshot().undo_state;
        assert!(u.memory_bytes <= u.memory_limit, "paso {k}: {} > {}", u.memory_bytes, u.memory_limit);
    }
    let u = &b.snapshot().undo_state;
    assert!(u.undo_depth > 0 && u.undo_depth < 300, "quedan algunos pasos, no los 300 (hay {})", u.undo_depth);
    assert!(u.memory_bytes > 0);
}
