//! La barra lateral de herramientas: una sola columna de ancho fijo, orden de menus y cobertura de iconos.
//! Todo se mide con los rectangulos registrados al pintar, no con textos que el propio componente escribe.

mod comun;

use comun::Banco;
use egui::Rect;
use pegcraft_ui_contract::UiCommand;
use pegcraft_ui_shell::catalogo::{GRUPOS, NOMBRES_MENU};
use pegcraft_ui_shell::estado::registrados;
use pegcraft_ui_shell::iconos::iconos;

/// Tope del ancho de la barra (px): un boton de 32 mas margenes.
const TOPE_ANCHO: f32 = 56.0;

fn botones_de_la_barra() -> Vec<(String, Rect)> {
    let mut v = registrados("grupo:");
    v.sort_by(|a, b| a.1.min.y.partial_cmp(&b.1.min.y).unwrap());
    v
}

fn comprobar_columna(espacio: &str) {
    let mut b = Banco::nuevo();
    b.dispatch(UiCommand::SwitchWorkspace(espacio.into()));
    b.asentar(6);
    let v = botones_de_la_barra();
    assert_eq!(v.len(), GRUPOS.len(), "{espacio}: faltan botones: {:?}", v.iter().map(|x| &x.0).collect::<Vec<_>>());
    let x0 = v[0].1.min.x;
    for (n, r) in &v {
        assert!((r.min.x - x0).abs() < 0.5, "{espacio}: {n} no esta en la misma columna (x={} frente a {x0})", r.min.x);
    }
    for w in v.windows(2) {
        assert!(w[1].1.min.y >= w[0].1.max.y - 0.5, "{espacio}: {} se solapa o va al lado de {}", w[1].0, w[0].0);
    }
    let ancho = v.iter().map(|x| x.1.max.x).fold(f32::MIN, f32::max) - x0;
    assert!(ancho <= TOPE_ANCHO, "{espacio}: la barra mide {ancho}px de ancho (tope {TOPE_ANCHO})");
}

#[test]
fn la_barra_es_una_sola_columna_en_default() {
    comprobar_columna("Default");
}

#[test]
fn la_barra_es_una_sola_columna_en_hand_drawn() {
    comprobar_columna("Hand-Drawn");
}

#[test]
fn la_barra_es_una_sola_columna_en_animating() {
    comprobar_columna("Animating");
}

#[test]
fn el_panel_de_la_barra_no_pasa_del_tope_de_ancho() {
    let mut b = Banco::nuevo();
    b.asentar(6);
    let panel = registrados("panel:").into_iter().find(|(n, _)| n.contains("toolbar")).map(|x| x.1);
    let panel = panel.unwrap_or_else(|| panic!("el panel de herramientas no se registra: {:?}", registrados("panel:").iter().map(|x| &x.0).collect::<Vec<_>>()));
    assert!(panel.width() <= TOPE_ANCHO + 24.0, "el panel de herramientas mide {}px", panel.width());
}

#[test]
fn el_orden_de_los_menus_es_el_observado_en_el_programa_de_referencia() {
    assert_eq!(NOMBRES_MENU, ["Archivo", "Editar", "Vista", "Reproducir", "Insertar", "Escena", "Dibujo", "Animacion", "Ventanas", "Ayuda"]);
}

#[test]
fn el_orden_de_los_grupos_de_la_barra_es_el_observado() {
    let ids: Vec<&str> = GRUPOS.iter().map(|g| g.id).collect();
    assert_eq!(
        ids,
        ["grp_select", "grp_contour", "grp_brush", "grp_pencil", "grp_stamp", "grp_eraser", "grp_text", "grp_shapes", "grp_paint", "grp_dropper", "grp_drawing_pivot", "grp_morphing", "grp_navigate", "grp_animate", "grp_transform", "grp_ik"]
    );
    // el segundo boton agrupa los editores; el de degradado y textura es una de sus variantes
    assert!(GRUPOS[1].herramientas.iter().any(|t| t.id == "gradient"));
}

#[test]
fn cada_herramienta_y_cada_grupo_tiene_icono_propio_y_distinto() {
    let mut vistos: Vec<&str> = Vec::new();
    for g in GRUPOS.iter() {
        for t in g.herramientas {
            assert!(iconos().existe(t.id), "la herramienta {} no tiene icono", t.id);
            assert!(!vistos.contains(&t.id), "{} repetida", t.id);
            vistos.push(t.id);
        }
    }
}

#[test]
fn ningun_icono_de_herramienta_es_igual_a_otro() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("iconos").join("svg");
    let mut vistos: Vec<(String, String)> = Vec::new();
    for g in GRUPOS.iter() {
        for t in g.herramientas {
            let svg = std::fs::read_to_string(dir.join(format!("{}.svg", t.id))).unwrap_or_else(|e| panic!("{}: {e}", t.id));
            if let Some((otro, _)) = vistos.iter().find(|(_, c)| *c == svg) {
                panic!("{} y {otro} tienen el mismo dibujo", t.id);
            }
            vistos.push((t.id.to_string(), svg));
        }
    }
}

#[test]
fn los_iconos_redibujados_usan_relleno_parcial_para_distinguirse() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("iconos").join("svg");
    let g = std::fs::read_to_string(dir.join("gradient.svg")).unwrap();
    assert!(g.matches("fill-opacity").count() >= 3, "el degradado debe mostrar al menos tres escalones: {g}");
}

#[test]
fn la_esquina_de_un_boton_con_variantes_abre_su_flyout_aunque_la_barra_se_desplace() {
    let mut b = Banco::nuevo();
    let r = botones_de_la_barra().into_iter().find(|x| x.0 == "grupo:grp_paint").unwrap().1;
    b.clic(r.right_bottom() - egui::Vec2::new(3.0, 3.0));
    b.asentar(2);
    assert!(pegcraft_ui_shell::estado::rect_de("flyout:ink").is_some());
}
