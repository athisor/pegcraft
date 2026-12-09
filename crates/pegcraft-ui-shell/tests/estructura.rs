//! Frontera de dependencias, iconos, catalogo, dock y menus: lo que se puede comprobar sin pintar.

mod comun;

use comun::Banco;
use pegcraft_ui_contract::{panels, NodeKind, StudioBackend, UiCommand};
use pegcraft_ui_mock::MockBackend;
use pegcraft_ui_shell::catalogo::{self, Accion, Linea, GRUPOS, NOMBRES_MENU};
use pegcraft_ui_shell::dock;
use pegcraft_ui_shell::iconos::{atribucion_md, iconos, manifiesto, parsear};
use pegcraft_ui_shell::tema::icono_nodo;
use std::process::Command;

fn arbol(paquete: &str) -> String {
    arbol_con(paquete, &[])
}

fn arbol_con(paquete: &str, extra: &[&str]) -> String {
    let out = Command::new(env!("CARGO")).args(["tree", "-p", paquete, "-e", "normal", "--prefix", "none", "--offline"]).args(extra).current_dir(env!("CARGO_MANIFEST_DIR")).output().expect("cargo tree");
    assert!(out.status.success(), "cargo tree fallo: {}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8_lossy(&out.stdout).to_string()
}

#[test]
fn el_contrato_no_depende_de_ninguna_biblioteca_grafica_ni_de_motor() {
    let t = arbol("pegcraft-ui-contract");
    for prohibido in ["egui", "eframe", "winit", "wgpu", "vello", "tiny-skia", "kurbo", "sightread", "pegcraft-scene-ir", "pegcraft-ui-shell"] {
        assert!(!t.contains(prohibido), "el contrato depende de {prohibido}:\n{t}");
    }
}

#[test]
fn el_shell_solo_depende_del_contrato_y_no_del_motor() {
    // dependencias DIRECTAS: lo que egui arrastra por dentro (por ejemplo kurbo/vello_cpu de epaint) es del toolkit, no del motor
    let t = arbol_con("pegcraft-ui-shell", &["--depth", "1"]);
    assert!(t.contains("pegcraft-ui-contract"));
    for prohibido in ["tiny-skia", "kurbo", "vello", "pegcraft-scene-ir", "pegcraft-ui-mock", "pegcraft-ui-ir", "sightread", "pyo3"] {
        assert!(!t.contains(prohibido), "el shell depende de {prohibido}:\n{t}");
    }
}

#[test]
fn no_hay_parche_de_crates_ni_dependencias_git_en_el_workspace() {
    let raiz = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let toml = std::fs::read_to_string(raiz.join("Cargo.toml")).unwrap();
    assert!(!toml.lines().any(|l| l.trim_start().starts_with("[patch")), "Cargo.toml del workspace sigue con [patch]");
    let lock = std::fs::read_to_string(raiz.join("Cargo.lock")).unwrap();
    assert!(!lock.contains("git+https"), "Cargo.lock tiene fuentes git");
    assert!(!lock.contains("storytold"), "Cargo.lock sigue sembrado del proyecto anterior");
}

#[test]
fn todos_los_iconos_se_leen_y_tienen_trazo() {
    let nombres = iconos().nombres();
    assert!(nombres.len() >= 100, "pocos iconos: {}", nombres.len());
    for n in nombres {
        let ic = iconos().get(n).unwrap();
        assert!(!ic.prims.is_empty(), "icono vacio: {n}");
        for p in &ic.prims {
            assert!(p.pts.len() >= 2, "{n}: primitiva degenerada");
            for q in &p.pts {
                assert!((-1.0..=25.0).contains(&q.x) && (-1.0..=25.0).contains(&q.y), "{n}: punto fuera de la cuadricula 24x24: {q:?}");
            }
        }
    }
}

#[test]
fn el_manifiesto_describe_cada_icono_y_solo_licencias_permisivas() {
    let m = manifiesto();
    let nombres = iconos().nombres();
    assert_eq!(m.len(), nombres.len());
    for e in &m {
        assert!(iconos().existe(&e.nombre), "manifiesto lista un icono inexistente: {}", e.nombre);
        assert!(!e.categoria.is_empty() && !e.origen.is_empty() && !e.autor.is_empty());
        assert!(["MIT OR Apache-2.0", "MIT", "ISC", "Apache-2.0", "BSD-3-Clause", "Zlib"].contains(&e.licencia.as_str()), "{}: licencia {}", e.nombre, e.licencia);
    }
    let md = atribucion_md();
    for n in iconos().nombres() {
        assert!(md.contains(&format!("`{n}`")), "ATRIBUCION no cita {n}");
    }
}

#[test]
fn los_svg_del_disco_son_los_embebidos_y_siguen_la_metrica_comun() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("iconos").join("svg");
    let mut n = 0;
    for e in std::fs::read_dir(&dir).unwrap() {
        let p = e.unwrap().path();
        let txt = std::fs::read_to_string(&p).unwrap();
        assert!(txt.contains("viewBox=\"0 0 24 24\"") && txt.contains("stroke=\"currentColor\"") && txt.contains("stroke-width=\"2\"") && txt.contains("stroke-linecap=\"round\"") && txt.contains("stroke-linejoin=\"round\""), "{} no sigue la metrica", p.display());
        assert!(parsear(&txt).is_ok(), "{} no parsea", p.display());
        n += 1;
    }
    assert_eq!(n, iconos().nombres().len());
}

#[test]
fn un_svg_con_elemento_no_soportado_se_rechaza() {
    assert!(parsear("<svg><image href=\"x\"/></svg>").is_err());
    assert!(parsear("<svg><path d=\"M 0 0 A 5 5 0 0 1 10 10\"/></svg>").is_err());
}

#[test]
fn cada_herramienta_panel_y_tipo_de_nodo_tiene_icono() {
    for g in GRUPOS.iter() {
        for t in g.herramientas {
            assert!(iconos().existe(t.id), "falta icono de herramienta {}", t.id);
        }
    }
    for p in panels::ALL_PANELS {
        assert!(iconos().existe(catalogo::icono_panel(p)), "falta icono de panel {p}");
        assert_ne!(catalogo::titulo_panel(p), "Panel");
    }
    for k in NodeKind::ALL {
        assert!(iconos().existe(icono_nodo(k)), "falta icono de nodo {k:?}");
    }
    for n in ["first", "prev", "play", "pause", "next", "last", "loop", "undo", "redo", "eye", "eye_off", "lock", "unlock", "root", "fit_all", "center", "angled", "reset", "menu", "plus", "close"] {
        assert!(iconos().existe(n), "falta {n}");
    }
}

#[test]
fn los_16_grupos_cubren_exactamente_las_herramientas_del_backend() {
    assert_eq!(GRUPOS.len(), 16);
    let b = MockBackend::new();
    let ult = &b.snapshot().active_tool.last_variant_per_group;
    assert_eq!(ult.len(), 16);
    for g in GRUPOS.iter() {
        assert_eq!(ult.get(g.id).map(|s| s.as_str()), Some(g.herramientas[0].id), "grupo {} no coincide con el backend", g.id);
    }
    // ningun atajo repetido
    let mut vistos = std::collections::HashSet::new();
    for g in GRUPOS.iter() {
        for t in g.herramientas {
            assert!(vistos.insert((t.tecla, t.mayus)), "atajo repetido: {}", catalogo::atajo_texto(t));
        }
    }
}

#[test]
fn cada_herramienta_del_catalogo_la_acepta_el_backend() {
    let mut b = MockBackend::new();
    for g in GRUPOS.iter() {
        for t in g.herramientas {
            let r = b.dispatch(UiCommand::SelectTool(t.id.to_string()));
            assert!(!r.is_rejected(), "el backend rechaza la herramienta {}: {r:?}", t.id);
            assert_eq!(b.snapshot().tool_properties.tool, t.id);
        }
    }
}

#[test]
fn las_disposiciones_incluyen_todos_los_paneles_abiertos_una_sola_vez() {
    let b = MockBackend::new();
    let mut s = b;
    for w in panels::WORKSPACES {
        s.dispatch(UiCommand::SwitchWorkspace(w.to_string()));
        let abiertos = s.snapshot().workspaces.open_panels.clone();
        let d = dock::construir(w, &abiertos);
        let mut en = dock::paneles_en(&d);
        en.sort_unstable();
        let mut esperados: Vec<&str> = abiertos.iter().map(|s| s.as_str()).collect();
        esperados.sort_unstable();
        assert_eq!(en, esperados, "espacio {w}");
    }
}

#[test]
fn los_cinco_espacios_tienen_disposiciones_distintas() {
    let todos: Vec<_> = panels::WORKSPACES.iter().map(|w| format!("{:?}", dock::disposicion(w))).collect();
    for i in 0..todos.len() {
        for j in i + 1..todos.len() {
            assert_ne!(todos[i], todos[j]);
        }
    }
}

#[test]
fn podar_quita_las_ramas_vacias_y_reconciliar_agrega_y_quita() {
    let spec = dock::disposicion("Default");
    let podado = dock::podar(&spec, &[panels::CAMERA.to_string()]).unwrap();
    assert_eq!(podado, dock::Spec::Hoja(vec![panels::CAMERA]));
    assert!(dock::podar(&spec, &[]).is_none());
    let mut d = dock::construir("Scripting", &[panels::CONSOLE.to_string(), panels::CAMERA.to_string()]);
    dock::reconciliar(&mut d, &[panels::CAMERA.to_string(), panels::XSHEET.to_string()]);
    let mut en = dock::paneles_en(&d);
    en.sort_unstable();
    assert_eq!(en, vec![panels::CAMERA, panels::XSHEET]);
}

#[test]
fn hay_diez_menus_y_cada_uno_tiene_entradas() {
    let b = MockBackend::new();
    assert_eq!(NOMBRES_MENU.len(), 10);
    for n in NOMBRES_MENU {
        let l = catalogo::menu(n, b.snapshot(), &[]);
        assert!(l.iter().any(|x| matches!(x, Linea::Entrada(_))), "menu {n} vacio");
    }
}

#[test]
fn ventanas_lista_los_16_paneles_y_los_5_espacios() {
    let b = MockBackend::new();
    let l = catalogo::menu("Ventanas", b.snapshot(), &[("Transporte", true)]);
    let paneles = l.iter().filter(|x| matches!(x, Linea::Entrada(e) if matches!(e.accion, Accion::Panel(..)))).count();
    let espacios = l.iter().filter(|x| matches!(x, Linea::Entrada(e) if matches!(&e.accion, Accion::Cmd(UiCommand::SwitchWorkspace(_))))).count();
    assert_eq!(paneles, 16);
    assert_eq!(espacios, 5);
}

#[test]
fn deshacer_esta_deshabilitado_hasta_que_hay_algo_que_deshacer() {
    let mut b = Banco::nuevo();
    let hab = |s: &pegcraft_ui_contract::StudioSnapshot, nombre: &str| -> bool {
        catalogo::menu("Editar", s, &[]).iter().find_map(|l| if let Linea::Entrada(e) = l { (e.etiqueta == nombre).then_some(e.habilitada) } else { None }).unwrap()
    };
    assert!(!hab(b.snap(), "Deshacer"));
    b.dispatch(UiCommand::SetFps(30.0));
    b.dispatch(UiCommand::SelectNodes(vec![b.snap().node_graph.nodes[0].id.clone()]));
    let id = b.snap().node_graph.nodes[0].id.clone();
    b.dispatch(UiCommand::ToggleNodeEnabled(vec![id]));
    assert!(hab(b.snap(), "Deshacer"));
}

#[test]
fn todo_comando_de_menu_lo_procesa_el_backend_sin_panico() {
    let mut b = Banco::nuevo();
    for n in NOMBRES_MENU {
        let lineas = catalogo::menu(n, b.snap(), &b.shell.st.barras_estado());
        for l in lineas {
            if let Linea::Entrada(e) = l {
                if let Accion::Cmd(c) = e.accion {
                    if e.habilitada {
                        let _ = b.shell.dispatch(c);
                    }
                }
            }
        }
    }
    b.asentar(3);
}

#[test]
fn atribucion_esta_al_dia_con_el_manifiesto() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("iconos");
    // se compara por lineas para no depender de si git convirtio los finales de linea
    let en_disco: Vec<String> = std::fs::read_to_string(dir.join("ATRIBUCION.md")).unwrap().lines().map(String::from).collect();
    let generado: Vec<String> = atribucion_md().lines().map(String::from).collect();
    assert_eq!(en_disco, generado, "ATRIBUCION.md esta desactualizado: ejecute `pegcraft-estudio --atribucion-iconos`");
    // la hoja de contacto no se versiona (el publicador no admite binarios): se genera con `pegcraft-estudio --hoja-iconos hoja.png`
}

#[test]
fn cada_espacio_agrupa_sus_paneles_como_se_disenio() {
    let mut b = MockBackend::new();
    let grupos = |w: &str, b: &mut MockBackend| -> Vec<Vec<&'static str>> {
        b.dispatch(UiCommand::SwitchWorkspace(w.to_string()));
        let d = dock::construir(w, &b.snapshot().workspaces.open_panels.clone());
        d.iter_leaves().map(|(_, l)| l.tabs.clone()).collect()
    };
    let g = grupos("Default", &mut b);
    assert!(g.iter().any(|t| t.contains(&panels::TIMELINE) && t.contains(&panels::NODE_LIBRARY)), "{g:?}");
    assert!(g.iter().any(|t| t == &vec![panels::TOOLBAR]), "la barra de herramientas va sola: {g:?}");
    let g = grupos("Compositing", &mut b);
    assert!(g.iter().any(|t| t == &vec![panels::NODE_VIEW]) && g.iter().any(|t| t == &vec![panels::CAMERA]), "{g:?}");
    let g = grupos("Hand-Drawn", &mut b);
    assert!(g.iter().any(|t| t == &vec![panels::XSHEET]), "{g:?}");
    let g = grupos("Scripting", &mut b);
    assert!(g.iter().any(|t| t == &vec![panels::CONSOLE]), "{g:?}");
}
