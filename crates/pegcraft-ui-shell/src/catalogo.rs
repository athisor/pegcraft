//! Catalogos de la interfaz: grupos de herramientas, paneles y menus.
//!
//! El contrato no lista los grupos de herramientas (solo recuerda la ultima variante por grupo), asi que la forma de la barra
//! lateral vive aqui. Los identificadores de herramienta y de grupo son los que el backend ya usa en `ActiveTool`.

use egui::Key;
use pegcraft_ui_contract::{panels, StudioSnapshot, UiCommand};

#[derive(Debug, Clone, Copy)]
pub struct Herramienta {
    pub id: &'static str,
    pub nombre: &'static str,
    pub tecla: Key,
    pub mayus: bool,
}

#[derive(Debug, Clone, Copy)]
pub struct Grupo {
    pub id: &'static str,
    pub herramientas: &'static [Herramienta],
}

const fn h(id: &'static str, nombre: &'static str, tecla: Key, mayus: bool) -> Herramienta {
    Herramienta { id, nombre, tecla, mayus }
}

/// Los 16 grupos de la barra lateral, en orden.
pub const GRUPOS: [Grupo; 16] = [
    Grupo {
        id: "grp_select",
        herramientas: &[
            h("select", "Seleccionar", Key::V, false),
            h("lasso", "Lazo", Key::V, true),
            h("knife", "Cuchilla", Key::K, false),
            h("reposition_all", "Reposicionar todo", Key::K, true),
        ],
    },
    Grupo {
        id: "grp_contour",
        herramientas: &[
            h("contour_editor", "Editor de contornos", Key::C, false),
            h("centerline_editor", "Editor de linea central", Key::C, true),
            h("pencil_editor", "Editor de lapiz", Key::E, false),
            h("smooth", "Suavizado", Key::E, true),
            h("perspective", "Perspectiva", Key::J, false),
            h("envelope", "Envolvente", Key::N, false),
            h("gradient", "Editor de degradado y textura", Key::G, false),
        ],
    },
    Grupo { id: "grp_brush", herramientas: &[h("brush", "Pincel", Key::B, false), h("pattern_brush", "Pincel de patron", Key::B, true)] },
    Grupo { id: "grp_pencil", herramientas: &[h("pencil", "Lapiz", Key::Y, false)] },
    Grupo { id: "grp_stamp", herramientas: &[h("stamp", "Sello", Key::S, false)] },
    Grupo { id: "grp_eraser", herramientas: &[h("eraser", "Borrador vectorial", Key::X, false)] },
    Grupo { id: "grp_text", herramientas: &[h("text", "Texto", Key::T, false)] },
    Grupo {
        id: "grp_shapes",
        herramientas: &[
            h("rectangle", "Rectangulo", Key::R, false),
            h("ellipse", "Elipse", Key::O, false),
            h("line", "Linea", Key::L, true),
            h("polyline", "Polilinea", Key::P, true),
        ],
    },
    Grupo {
        id: "grp_paint",
        herramientas: &[
            h("paint", "Pintar", Key::F, false),
            h("ink", "Entintar", Key::I, false),
            h("paint_unpainted", "Pintar no pintado", Key::F, true),
            h("repaint", "Repintar", Key::I, true),
            h("unpaint", "Despintar", Key::U, false),
            h("invisible_line", "Linea invisible", Key::U, true),
            h("close_gap", "Cerrar hueco", Key::G, true),
        ],
    },
    Grupo { id: "grp_dropper", herramientas: &[h("dropper", "Cuentagotas", Key::D, false)] },
    Grupo { id: "grp_drawing_pivot", herramientas: &[h("drawing_pivot", "Pivote de dibujo", Key::D, true)] },
    Grupo { id: "grp_morphing", herramientas: &[h("morphing", "Morphing", Key::M, false)] },
    Grupo {
        id: "grp_navigate",
        herramientas: &[h("hand", "Mano", Key::H, false), h("zoom", "Zoom", Key::Z, false), h("rotate_view", "Rotar vista", Key::Z, true)],
    },
    Grupo {
        id: "grp_animate",
        herramientas: &[
            h("animate_current", "Animar: fotograma actual", Key::A, false),
            h("animate_range", "Animar: intervalo de papel cebolla", Key::A, true),
            h("animate_off", "Animar: desactivado", Key::X, true),
        ],
    },
    Grupo { id: "grp_transform", herramientas: &[h("transform", "Transformar", Key::W, false)] },
    Grupo { id: "grp_ik", herramientas: &[h("inverse_kinematics", "Cinematica inversa", Key::Q, false)] },
];

pub fn herramienta(id: &str) -> Option<&'static Herramienta> {
    GRUPOS.iter().flat_map(|g| g.herramientas.iter()).find(|t| t.id == id)
}

pub fn grupo_de(tool: &str) -> Option<&'static Grupo> {
    GRUPOS.iter().find(|g| g.herramientas.iter().any(|t| t.id == tool))
}

pub fn atajo_texto(t: &Herramienta) -> String {
    let k = format!("{:?}", t.tecla);
    if t.mayus {
        format!("Mayus+{k}")
    } else {
        k
    }
}

/// Titulo en espanol de un panel.
pub fn titulo_panel(id: &str) -> &'static str {
    match id {
        panels::CAMERA => "Camara",
        panels::TOOLBAR => "Herramientas",
        panels::TOOL_PROPERTIES => "Propiedades de herramienta",
        panels::NODE_VIEW => "Vista de nodos",
        panels::NODE_LIBRARY => "Biblioteca de nodos",
        panels::TIMELINE => "Linea de tiempo",
        panels::XSHEET => "Carta de rodaje",
        panels::SUBSTITUTIONS => "Sustituciones de dibujo",
        panels::COLOUR => "Color",
        panels::NODE_PROPERTIES => "Propiedades de capa/nodo",
        panels::CURVES => "Editor de curvas",
        panels::CONTROLLERS => "Controlador maestro",
        panels::DRAWING_VIEW => "Vista de dibujo",
        panels::TOP_VIEW => "Vista cenital",
        panels::MESSAGE_LOG => "Registro de mensajes",
        panels::CONSOLE => "Consola",
        _ => "Panel",
    }
}

pub fn icono_panel(id: &str) -> &'static str {
    match id {
        panels::CAMERA => "panel_camera",
        panels::TOOLBAR => "panel_toolbar",
        panels::TOOL_PROPERTIES => "panel_tool_properties",
        panels::NODE_VIEW => "panel_node_view",
        panels::NODE_LIBRARY => "panel_node_library",
        panels::TIMELINE => "panel_timeline",
        panels::XSHEET => "panel_xsheet",
        panels::SUBSTITUTIONS => "panel_substitutions",
        panels::COLOUR => "panel_colour",
        panels::NODE_PROPERTIES => "panel_node_properties",
        panels::CURVES => "panel_curves",
        panels::CONTROLLERS => "panel_controllers",
        panels::DRAWING_VIEW => "panel_drawing_view",
        panels::TOP_VIEW => "panel_top_view",
        panels::MESSAGE_LOG => "panel_message_log",
        panels::CONSOLE => "panel_console",
        _ => "panel_camera",
    }
}

/// Convierte un id de panel recibido a su `&'static str` del catalogo.
pub fn panel_estatico(id: &str) -> Option<&'static str> {
    panels::ALL_PANELS.iter().copied().find(|p| *p == id)
}

// ---------------------------------------------------------------- menus

/// Lo que hace una entrada de menu.
#[derive(Debug, Clone, PartialEq)]
pub enum Accion {
    Cmd(UiCommand),
    /// Abre o cierra un panel (emite `SetPanelOpen`).
    Panel(&'static str, bool),
    /// Muestra u oculta una barra de herramientas (estado local de la interfaz).
    Barra(&'static str),
    /// Desprende el panel activo a una ventana flotante.
    Desacoplar,
    Acerca,
    Atajos,
    Salir,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Entrada {
    pub etiqueta: String,
    pub atajo: &'static str,
    pub habilitada: bool,
    /// `Some(b)`: se dibuja con casilla marcada o no.
    pub marca: Option<bool>,
    pub accion: Accion,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Linea {
    Entrada(Entrada),
    Separador,
}

pub const NOMBRES_MENU: [&str; 10] = ["Archivo", "Editar", "Vista", "Reproducir", "Insertar", "Escena", "Dibujo", "Animacion", "Ventanas", "Ayuda"];

fn e(etiqueta: &str, atajo: &'static str, accion: Accion) -> Linea {
    Linea::Entrada(Entrada { etiqueta: etiqueta.into(), atajo, habilitada: true, marca: None, accion })
}
fn e_if(etiqueta: &str, atajo: &'static str, habilitada: bool, accion: Accion) -> Linea {
    Linea::Entrada(Entrada { etiqueta: etiqueta.into(), atajo, habilitada, marca: None, accion })
}
fn e_marca(etiqueta: &str, atajo: &'static str, marca: bool, accion: Accion) -> Linea {
    Linea::Entrada(Entrada { etiqueta: etiqueta.into(), atajo, habilitada: true, marca: Some(marca), accion })
}

/// Primer canal animable de la capa seleccionada (o de la curva activa): destino de insertar/borrar clave.
pub fn canal_activo(s: &StudioSnapshot) -> Option<String> {
    if let Some(c) = &s.curves.active {
        return Some(c.channel_id.clone());
    }
    let sel = s.selection.selected_layer.as_ref()?;
    s.timeline.layers.iter().find(|l| &l.id == sel).and_then(|l| l.channels.first()).map(|c| c.id.clone())
}

/// Entradas de un menu segun el estado actual (deshacer habilitado, casillas marcadas, etc.).
pub fn menu(nombre: &str, s: &StudioSnapshot, barras: &[(&'static str, bool)]) -> Vec<Linea> {
    menu_con(nombre, s, barras, &COMANDOS_OPCIONALES)
}

/// Acciones personalizadas (`CustomAction`) que los menus y barras ofrecen; el motor las anuncia con `supports_custom_action`.
pub const ACCIONES_PERSONALIZADAS: [&str; 6] = ["file.new", "file.open", "file.save", "edit.cut", "edit.copy", "edit.paste"];

/// Comandos que algunos motores rechazan siempre (`variant_name`); el motor los anuncia con `supports_command`.
pub const COMANDOS_OPCIONALES: [&str; 2] = ["WrapSelectionInGroup", "CreateBackdropForSelection"];

/// Como `menu`, pero las entradas que envian una `CustomAction` o un comando opcional que el motor no admite (`admitidas`:
/// ids de acciones y `variant_name` de comandos) salen deshabilitadas y sin atajo anunciado, en vez de habilitadas y
/// rechazadas al usarlas.
pub fn menu_con(nombre: &str, s: &StudioSnapshot, barras: &[(&'static str, bool)], admitidas: &[&str]) -> Vec<Linea> {
    let mut lineas = menu_base(nombre, s, barras);
    for l in lineas.iter_mut() {
        if let Linea::Entrada(e) = l {
            let pedida = match &e.accion {
                Accion::Cmd(UiCommand::CustomAction(id)) => Some(id.as_str()),
                Accion::Cmd(c) if COMANDOS_OPCIONALES.contains(&c.variant_name()) => Some(c.variant_name()),
                _ => None,
            };
            if pedida.is_some_and(|p| !admitidas.contains(&p)) {
                e.habilitada = false;
                e.atajo = "";
            }
        }
    }
    lineas
}

fn menu_base(nombre: &str, s: &StudioSnapshot, barras: &[(&'static str, bool)]) -> Vec<Linea> {
    let v = &s.viewport.view_toggles;
    let tog = |k: &str, cur: bool| Accion::Cmd(UiCommand::SetViewportToggle { key: k.into(), value: !cur });
    let tool = |id: &str| Accion::Cmd(UiCommand::SelectTool(id.into()));
    let canal = canal_activo(s);
    let frame = s.scene_meta.current_frame;
    match nombre {
        "Archivo" => vec![
            e("Nuevo", "Ctrl+N", Accion::Cmd(UiCommand::CustomAction("file.new".into()))),
            e("Abrir...", "Ctrl+O", Accion::Cmd(UiCommand::CustomAction("file.open".into()))),
            e("Guardar", "Ctrl+S", Accion::Cmd(UiCommand::CustomAction("file.save".into()))),
            Linea::Separador,
            e("Salir", "Ctrl+Q", Accion::Salir),
        ],
        "Editar" => vec![
            e_if("Deshacer", "Ctrl+Z", s.undo_state.can_undo, Accion::Cmd(UiCommand::Undo)),
            e_if("Rehacer", "Ctrl+Y", s.undo_state.can_redo, Accion::Cmd(UiCommand::Redo)),
            Linea::Separador,
            e("Cortar", "Ctrl+X", Accion::Cmd(UiCommand::CustomAction("edit.cut".into()))),
            e("Copiar", "Ctrl+C", Accion::Cmd(UiCommand::CustomAction("edit.copy".into()))),
            e("Pegar", "Ctrl+V", Accion::Cmd(UiCommand::CustomAction("edit.paste".into()))),
            Linea::Separador,
            e_if("Borrar nodos seleccionados", "Supr", !s.selection.selected_nodes.is_empty(), Accion::Cmd(UiCommand::DeleteSelectedNodes)),
        ],
        "Vista" => vec![
            e_marca("Papel cebolla", "", v.onion_skin, tog("onion_skin", v.onion_skin)),
            e_marca("Cuadricula", "", v.grid, tog("grid", v.grid)),
            e_marca("Mesa de luz", "", v.light_table, tog("light_table", v.light_table)),
            e_marca("Bloquear guias", "", v.lock_guides, tog("lock_guides", v.lock_guides)),
            e_marca("Vista espejo", "", v.mirrored, tog("mirrored", v.mirrored)),
            Linea::Separador,
            e("Restablecer vista", "", Accion::Cmd(UiCommand::ResetViewportView)),
        ],
        "Reproducir" => vec![
            e("Reproducir / pausa", "Espacio", Accion::Cmd(UiCommand::PlayToggle)),
            e("Cuadro anterior", "Izquierda", Accion::Cmd(UiCommand::StepFrame(-1))),
            e("Cuadro siguiente", "Derecha", Accion::Cmd(UiCommand::StepFrame(1))),
            e("Ir al inicio", "Inicio", Accion::Cmd(UiCommand::JumpStart)),
            e("Ir al final", "Fin", Accion::Cmd(UiCommand::JumpEnd)),
            Linea::Separador,
            e("Bucle", "", Accion::Cmd(UiCommand::ToggleLoop)),
        ],
        "Insertar" => vec![
            e_if("Insertar clave", "", canal.is_some(), Accion::Cmd(UiCommand::InsertKeyframe { channel_id: canal.clone().unwrap_or_default(), frame })),
            e_if("Agrupar seleccion", "Ctrl+G", !s.selection.selected_nodes.is_empty(), Accion::Cmd(UiCommand::WrapSelectionInGroup)),
            e_if("Crear fondo para la seleccion", "", !s.selection.selected_nodes.is_empty(), Accion::Cmd(UiCommand::CreateBackdropForSelection)),
            Linea::Separador,
            e("Biblioteca de nodos", "", Accion::Panel(panels::NODE_LIBRARY, true)),
        ],
        "Escena" => vec![
            e_if(
                "Entrar en el grupo seleccionado",
                "Ctrl+Intro",
                s.selection.selected_nodes.len() == 1,
                Accion::Cmd(UiCommand::EnterGroup(s.selection.selected_nodes.first().cloned().unwrap_or_default())),
            ),
            e_if("Salir del grupo", "Ctrl+Mayus+Intro", s.node_graph.current_scope.len() > 1, Accion::Cmd(UiCommand::ExitGroup)),
            Linea::Separador,
            e("Quitar seleccion", "", Accion::Cmd(UiCommand::SelectNodes(vec![]))),
        ],
        "Dibujo" => ["select", "brush", "pencil", "eraser", "paint", "ink", "dropper", "transform"]
            .iter()
            .map(|t| {
                let ht = herramienta(t).unwrap();
                e_marca(ht.nombre, "", s.active_tool.tool == *t, tool(t))
            })
            .collect(),
        "Animacion" => vec![
            e_if("Insertar clave", "", canal.is_some(), Accion::Cmd(UiCommand::InsertKeyframe { channel_id: canal.clone().unwrap_or_default(), frame })),
            e_if("Borrar clave", "", canal.is_some(), Accion::Cmd(UiCommand::DeleteKeyframe { channel_id: canal.unwrap_or_default(), frame })),
            Linea::Separador,
            e_marca("Animar: fotograma actual", "", s.active_tool.tool == "animate_current", tool("animate_current")),
            e_marca("Animar: intervalo", "", s.active_tool.tool == "animate_range", tool("animate_range")),
            e_marca("Animar: desactivado", "", s.active_tool.tool == "animate_off", tool("animate_off")),
        ],
        "Ventanas" => {
            let mut v = Vec::new();
            for w in &s.workspaces.available {
                v.push(e_marca(&format!("Espacio: {w}"), "", &s.workspaces.active == w, Accion::Cmd(UiCommand::SwitchWorkspace(w.clone()))));
            }
            v.push(e("Restablecer espacio de trabajo", "", Accion::Cmd(UiCommand::ResetWorkspace)));
            v.push(Linea::Separador);
            for p in panels::ALL_PANELS {
                let abierto = s.workspaces.open_panels.iter().any(|o| o == p);
                v.push(e_marca(titulo_panel(p), "", abierto, Accion::Panel(p, !abierto)));
            }
            v.push(Linea::Separador);
            for (b, vis) in barras {
                v.push(e_marca(&format!("Barra: {b}"), "", *vis, Accion::Barra(b)));
            }
            v.push(Linea::Separador);
            v.push(e("Desacoplar panel activo", "", Accion::Desacoplar));
            v
        }
        "Ayuda" => vec![e("Atajos de teclado", "", Accion::Atajos), e("Acerca de", "", Accion::Acerca)],
        _ => vec![],
    }
}

/// Barras de herramientas superiores conmutables.
pub const BARRAS: [&str; 5] = ["Archivo", "Edicion", "Transporte", "Espacio de trabajo", "Vista"];
