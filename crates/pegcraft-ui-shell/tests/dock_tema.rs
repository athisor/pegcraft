//! Disposicion de paneles y su tamano: un panel cerrado y reabierto vuelve a su sitio, la barra de herramientas cabe en una
//! ventana chica, la regla del tiempo escala al panel y los conmutadores de herramienta llevan nombre.

mod comun;

use comun::Banco;
use egui::Rect;
use pegcraft_ui_contract::{panels, ControlKind, UiCommand};
use pegcraft_ui_shell::estado::{rect_de, registrados};
use pegcraft_ui_shell::iconos::iconos;

fn cerca(a: Rect, b: Rect, tol: f32) -> bool {
    (a.min - b.min).abs().max_elem() <= tol && (a.size() - b.size()).abs().max_elem() <= tol
}

// ---- 23: un panel cerrado y reabierto vuelve a su sitio y tamano

#[test]
fn la_camara_cerrada_y_reabierta_vuelve_al_mismo_sitio_y_tamano() {
    for ws in ["Default", "Animating", "Compositing", "Hand-Drawn"] {
        let mut b = Banco::nuevo();
        b.dispatch(UiCommand::SwitchWorkspace(ws.into()));
        b.asentar(4);
        let antes = rect_de("lienzo_camara").unwrap_or_else(|| panic!("{ws}: la camara esta abierta"));
        b.dispatch(UiCommand::SetPanelOpen { panel_id: panels::CAMERA.into(), open: false });
        b.asentar(4);
        b.dispatch(UiCommand::SetPanelOpen { panel_id: panels::CAMERA.into(), open: true });
        b.asentar(4);
        let despues = rect_de("lienzo_camara").unwrap_or_else(|| panic!("{ws}: la camara volvio"));
        assert!(cerca(antes, despues, 1.0), "{ws}: {antes:?} -> {despues:?}");
    }
}

#[test]
fn cerrar_y_reabrir_otro_panel_deja_los_demas_donde_estaban() {
    let mut b = Banco::nuevo();
    b.dispatch(UiCommand::SwitchWorkspace("Animating".into()));
    b.asentar(4);
    let panel = |n: &str| rect_de(&format!("panel:{n}")).unwrap_or_else(|| panic!("panel {n}"));
    let (tl, cam) = (panel(panels::TIMELINE), panel(panels::CAMERA));
    b.dispatch(UiCommand::SetPanelOpen { panel_id: panels::COLOUR.into(), open: false });
    b.asentar(4);
    b.dispatch(UiCommand::SetPanelOpen { panel_id: panels::COLOUR.into(), open: true });
    b.asentar(4);
    assert!(cerca(tl, panel(panels::TIMELINE), 1.0) && cerca(cam, panel(panels::CAMERA), 1.0));
}

// ---- 22: la barra de herramientas cabe en una ventana chica

#[test]
fn en_1280_por_720_se_ven_los_16_grupos_de_la_barra_de_herramientas() {
    let mut b = Banco::nuevo();
    b.con_tam(1280.0, 720.0);
    let barra = rect_de(&format!("panel:{}", panels::TOOLBAR)).expect("barra abierta");
    let grupos = registrados("grupo:");
    assert_eq!(grupos.len(), 16, "{grupos:?}");
    for (n, r) in &grupos {
        assert!(r.top() >= barra.top() - 0.5 && r.bottom() <= barra.bottom() + 0.5 && r.right() <= barra.right() + 0.5, "{n} {r:?} fuera de la barra {barra:?}");
    }
}

// ---- 25: la regla del tiempo escala al ancho del panel

#[test]
fn la_regla_del_tiempo_ocupa_el_ancho_del_panel_y_el_cuadro_sigue_al_clic() {
    let mut b = Banco::nuevo();
    b.dispatch(UiCommand::SwitchWorkspace("Animating".into()));
    b.dispatch(UiCommand::SetRange(1, 24));
    b.asentar(4);
    let m = b.snap().scene_meta.clone();
    assert_eq!((m.start_frame, m.stop_frame), (1, 24));
    let panel = rect_de(&format!("panel:{}", panels::TIMELINE)).expect("linea de tiempo");
    let regla = rect_de("regla").expect("regla");
    assert!(regla.right() >= panel.right() - 20.0, "24 cuadros llenan el panel: regla {regla:?}, panel {panel:?}");
    // el ultimo cuadro queda en el extremo derecho de la regla
    b.tomar();
    b.clic(egui::Pos2::new(regla.right() - 2.0, regla.center().y));
    assert_eq!(b.snap().scene_meta.current_frame, 24);
    // en un panel angosto no se aprieta por debajo del ancho minimo de 14 px por cuadro: la regla se desplaza
    b.con_tam(600.0, 800.0);
    let panel = rect_de(&format!("panel:{}", panels::TIMELINE)).expect("linea de tiempo");
    let regla = rect_de("regla").unwrap();
    assert!(panel.width() < 24.0 * 14.0 + 190.0 + 14.0, "el panel es angosto: {panel:?}");
    assert!((regla.width() - 24.0 * 14.0).abs() < 0.5, "{regla:?}");
}

// ---- 22: el selector de color cabe en el panel angosto

#[test]
fn en_1280_por_720_el_selector_de_color_cabe_en_su_panel() {
    let mut b = Banco::nuevo();
    b.con_tam(1280.0, 720.0);
    let pal = b.snap().palettes.clone();
    let sw = pal.swatches.first().expect("hay muestras").id.clone();
    b.dispatch(UiCommand::SelectSwatch { palette_id: pal.active_palette.clone(), swatch_id: sw });
    b.asentar(3);
    let panel = rect_de(&format!("panel:{}", panels::COLOUR)).expect("panel de color");
    let selector = rect_de("selector_color").expect("selector de color dibujado");
    assert!(selector.right() <= panel.right() + 0.5, "selector {selector:?} desborda el panel {panel:?}");
    // en una ventana ancha conserva su tamano comodo
    b.con_tam(1920.0, 1080.0);
    let ancho = rect_de("selector_color").unwrap().width();
    assert!(ancho >= 100.0, "{ancho}");
}

// ---- 24: los conmutadores de herramienta llevan nombre

#[test]
fn un_conmutador_de_herramienta_sin_icono_propio_muestra_su_nombre() {
    let mut b = Banco::nuevo();
    b.dispatch(UiCommand::SwitchWorkspace("Default".into()));
    b.dispatch(UiCommand::SelectTool("select".into()));
    b.asentar(4);
    let mut vistos = 0;
    for c in b.snap().tool_properties.controls.clone() {
        if matches!(c.kind, ControlKind::Toggle) && !iconos().existe(&c.key) {
            let r = rect_de(&format!("btn:{}", c.label)).unwrap_or_else(|| panic!("conmutador {}", c.label));
            // un boton de icono mide 26 px; con el nombre al lado es mas ancho que el nombre
            assert!(r.width() > 40.0, "{}: {r:?} no lleva su nombre", c.label);
            vistos += 1;
        }
    }
    assert!(vistos >= 2, "la herramienta tiene conmutadores sin icono ({vistos})");
}
