//! Backend real de la interfaz de estudio sobre un documento `scene_ir`.
//!
//! Abre un documento (formato en `docs/formato/scene-ir.md`), lo rasteriza con el rasterizador compartido de
//! `pegcraft-scene-ir` y lo ofrece como `StudioSnapshot`: el visor muestra la imagen, el grafo de nodos es el arbol de la
//! escena (grupos, formas, imagenes y recortes), y la visibilidad, la opacidad y el desenfoque de cada nodo se editan en vivo
//! (cada cambio vuelve a rasterizar). Lo que el formato no puede expresar (animacion, sustituciones, controladores) llega
//! vacio y los comandos correspondientes se rechazan con un motivo claro.
//!
//! No usa Python ni subprocesos, y no depende de la carpeta desde la que se lance: solo de la ruta del documento.

use pegcraft_scene_ir::{parse_color, parse_en, render, Fill, Geometry, Node, Paint, Scene};
use pegcraft_ui_contract::*;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::Arc;

const COL_W: f32 = 190.0;
const FILA_H: f32 = 100.0;
const COLUMNAS: usize = 4;

/// Una entrada del arbol de la escena, ya aplanada.
#[derive(Debug, Clone)]
struct Info {
    id: String,
    padre: Option<String>,
    nombre: String,
    kind: NodeKind,
    hijos: usize,
    /// Recortes del nodo: nombre del origen de cada uno.
    mattes: Vec<String>,
    indice: usize,
}

#[derive(Debug, Clone, Default, PartialEq)]
struct Edicion {
    desactivados: BTreeSet<String>,
    opacidad: BTreeMap<String, f64>,
    desenfoque: BTreeMap<String, f64>,
    posiciones: BTreeMap<String, [f32; 2]>,
}

pub struct SceneIrBackend {
    escena: Scene,
    infos: Vec<Info>,
    ed: Edicion,
    deshacer: Vec<(String, Edicion)>,
    rehacer: Vec<(String, Edicion)>,
    pendiente: Option<(String, Edicion)>,
    miniaturas: BTreeSet<String>,
    ambito: Vec<String>,
    seleccion: Selection,
    swatch_sel: Option<String>,
    vista: ViewToggles,
    herramienta: String,
    ultima_variante: BTreeMap<String, String>,
    bloqueadas: BTreeSet<String>,
    log: Vec<LogEntry>,
    reloj: u64,
    espacio: String,
    paneles: BTreeMap<String, Vec<String>>,
    nombre: String,
    imagen: FrameImage,
    snap: StudioSnapshot,
    avisos: Vec<BackendNotice>,
}

// ---------------------------------------------------------------- lectura del arbol

fn nombre_de(n: &Node, ruta: &str) -> String {
    let id = match n {
        Node::Group(g) => g.id.clone(),
        Node::Shape(s) => s.id.clone(),
        Node::Image(i) => i.id.clone(),
    };
    id.unwrap_or_else(|| ruta.to_string())
}

fn aplanar(nodos: &[Node], padre: Option<&str>, prefijo: &str, out: &mut Vec<Info>) {
    for (i, n) in nodos.iter().enumerate() {
        let id = format!("{prefijo}{i}");
        let (_, _, _, mattes) = n.comunes();
        let kind = match n {
            Node::Group(_) => NodeKind::Group,
            Node::Shape(s) if s.fill.is_some() => NodeKind::ColorArt,
            Node::Shape(_) => NodeKind::LineArt,
            Node::Image(_) => NodeKind::Read,
        };
        let hijos = if let Node::Group(g) = n { g.children.len() } else { 0 };
        out.push(Info {
            nombre: nombre_de(n, &id),
            padre: padre.map(String::from),
            kind,
            hijos,
            mattes: mattes.iter().enumerate().map(|(k, m)| nombre_de(&m.source, &format!("{id}.m{k}"))).collect(),
            indice: i,
            id: id.clone(),
        });
        if let Node::Group(g) = n {
            aplanar(&g.children, Some(&id), &format!("{id}."), out);
        }
    }
}

fn filtrar(nodos: &[Node], prefijo: &str, ed: &Edicion) -> Vec<Node> {
    let mut v = Vec::new();
    for (i, n) in nodos.iter().enumerate() {
        let id = format!("{prefijo}{i}");
        if ed.desactivados.contains(&id) {
            continue;
        }
        let mut n = n.clone();
        let (op, bl) = (ed.opacidad.get(&id).copied(), ed.desenfoque.get(&id).copied());
        match &mut n {
            Node::Group(g) => {
                g.children = filtrar(&g.children, &format!("{id}."), ed);
                if let Some(o) = op {
                    g.opacity = o;
                }
                if let Some(b) = bl {
                    g.blur = b;
                }
            }
            Node::Shape(s) => {
                if let Some(o) = op {
                    s.opacity = o;
                }
                if let Some(b) = bl {
                    s.blur = b;
                }
            }
            Node::Image(im) => {
                if let Some(o) = op {
                    im.opacity = o;
                }
                if let Some(b) = bl {
                    im.blur = b;
                }
            }
        }
        v.push(n);
    }
    v
}

fn buscar<'a>(nodos: &'a [Node], ruta: &str) -> Option<&'a Node> {
    let mut actual = nodos;
    let mut res = None;
    for parte in ruta.split('.') {
        let i: usize = parte.parse().ok()?;
        let n = actual.get(i)?;
        res = Some(n);
        if let Node::Group(g) = n {
            actual = &g.children;
        } else {
            actual = &[];
        }
    }
    res
}

/// Ruta numerica ("2.0") a partir del id ("n2.0"): el id de nodo es la ruta con la letra `n`.
fn ruta_de(id: &str) -> &str {
    id.strip_prefix('n').unwrap_or(id)
}

fn caja_de(n: &Node) -> Option<OrientedBox> {
    let Node::Shape(s) = n else { return None };
    let (x0, y0, x1, y1) = match &s.geometry {
        Geometry::Rect(r) => (r.x, r.y, r.x + r.width, r.y + r.height),
        Geometry::Ellipse(e) => (e.cx - e.rx, e.cy - e.ry, e.cx + e.rx, e.cy + e.ry),
        Geometry::Path(_) => return None,
    };
    let t = s.transform.unwrap_or([1.0, 0.0, 0.0, 1.0, 0.0, 0.0]);
    let pts = [(x0, y0), (x1, y0), (x1, y1), (x0, y1)].map(|(x, y)| (t[0] * x + t[2] * y + t[4], t[1] * x + t[3] * y + t[5]));
    let (mut lo, mut hi) = ((f64::MAX, f64::MAX), (f64::MIN, f64::MIN));
    for (x, y) in pts {
        lo = (lo.0.min(x), lo.1.min(y));
        hi = (hi.0.max(x), hi.1.max(y));
    }
    Some(OrientedBox { center: [((lo.0 + hi.0) / 2.0) as f32, ((lo.1 + hi.1) / 2.0) as f32], half_size: [((hi.0 - lo.0) / 2.0) as f32, ((hi.1 - lo.1) / 2.0) as f32], rotation_deg: 0.0 })
}

fn puertos(kind: NodeKind) -> (Vec<PortSpec>, Vec<PortSpec>) {
    let p = |n: &str, s: SignalFamily, multi: bool| PortSpec { name: n.into(), signal: s, multi };
    match kind {
        NodeKind::Composite => (vec![p("capas", SignalFamily::Image, true), p("recortes", SignalFamily::Matte, true)], vec![p("imagen", SignalFamily::Image, false)]),
        NodeKind::Display => (vec![p("imagen", SignalFamily::Output, false)], vec![]),
        NodeKind::Cutter => (vec![p("forma", SignalFamily::Matte, false)], vec![p("recorte", SignalFamily::Matte, false)]),
        NodeKind::Group => (vec![], vec![p("imagen", SignalFamily::Image, false)]),
        _ => (vec![], vec![p("imagen", SignalFamily::Image, false)]),
    }
}

impl SceneIrBackend {
    /// Abre un documento `scene_ir` desde disco. Las imagenes con `path` se resuelven respecto de la carpeta del documento.
    pub fn abrir(ruta: &Path) -> Result<Self, String> {
        let texto = std::fs::read_to_string(ruta).map_err(|e| format!("{}: {e}", ruta.display()))?;
        let nombre = ruta.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| "escena".into());
        Self::desde_texto(&texto, ruta.parent(), &nombre)
    }

    /// Abre un documento ya leido (`base` = carpeta para resolver las imagenes `path`).
    pub fn desde_texto(json: &str, base: Option<&Path>, nombre: &str) -> Result<Self, String> {
        let escena = parse_en(json, base)?;
        let mut infos = Vec::new();
        aplanar(&escena.layers, None, "n", &mut infos);
        let imagen = FrameImage { width: 1, height: 1, pixels: Arc::from(vec![0u8; 4]) };
        let mut paneles = BTreeMap::new();
        for (w, ps) in [
            ("Default", vec![panels::CAMERA, panels::TOOLBAR, panels::TOOL_PROPERTIES, panels::NODE_VIEW, panels::NODE_PROPERTIES, panels::TIMELINE, panels::COLOUR, panels::MESSAGE_LOG]),
            ("Animating", vec![panels::TIMELINE, panels::CAMERA, panels::TOOLBAR, panels::TOOL_PROPERTIES, panels::COLOUR, panels::NODE_VIEW]),
            ("Compositing", vec![panels::CAMERA, panels::NODE_VIEW, panels::NODE_PROPERTIES, panels::NODE_LIBRARY, panels::TIMELINE, panels::TOP_VIEW]),
            ("Hand-Drawn", vec![panels::CAMERA, panels::TOOLBAR, panels::XSHEET, panels::TOOL_PROPERTIES, panels::DRAWING_VIEW, panels::COLOUR, panels::TIMELINE]),
            ("Scripting", vec![panels::CONSOLE, panels::MESSAGE_LOG, panels::CAMERA, panels::TIMELINE]),
        ] {
            paneles.insert(w.to_string(), ps.into_iter().map(String::from).collect());
        }
        let mut b = SceneIrBackend {
            escena,
            infos,
            ed: Edicion::default(),
            deshacer: Vec::new(),
            rehacer: Vec::new(),
            pendiente: None,
            miniaturas: BTreeSet::new(),
            ambito: vec!["Top".into()],
            seleccion: Selection::default(),
            swatch_sel: None,
            vista: ViewToggles { onion_skin: false, grid: false, light_table: false, lock_guides: false, color_space_label: "sRGB".into(), zoom: 1.0, pan: [0.0, 0.0], rotation_deg: 0.0, mirrored: false },
            herramienta: "select".into(),
            ultima_variante: BTreeMap::new(),
            bloqueadas: BTreeSet::new(),
            log: Vec::new(),
            reloj: 0,
            espacio: "Default".into(),
            paneles,
            nombre: nombre.into(),
            imagen,
            snap: placeholder(),
            avisos: Vec::new(),
        };
        b.anotar(LogLevel::Info, format!("Escena abierta: {nombre} ({} nodos)", b.infos.len()));
        b.reconstruir()?;
        Ok(b)
    }

    /// Los pixeles tal como los rasteriza el crate compartido para la edicion actual (premultiplicados -> sin premultiplicar).
    pub fn imagen_actual(&self) -> &FrameImage {
        &self.imagen
    }

    pub fn nodos(&self) -> Vec<(String, String)> {
        self.infos.iter().map(|i| (i.id.clone(), i.nombre.clone())).collect()
    }

    fn anotar(&mut self, level: LogLevel, text: String) {
        self.reloj += 1;
        self.log.push(LogEntry { timestamp: self.reloj, level, text });
    }

    fn escena_efectiva(&self) -> Scene {
        let mut e = self.escena.clone();
        e.layers = filtrar(&self.escena.layers, "n", &self.ed);
        e
    }

    fn rasterizar(&mut self) -> Result<(), String> {
        let img = render(&self.escena_efectiva())?;
        let mut px = Vec::with_capacity((img.width * img.height * 4) as usize);
        for y in 0..img.height {
            for x in 0..img.width {
                px.extend_from_slice(&img.pixel(x, y));
            }
        }
        self.imagen = FrameImage { width: img.width, height: img.height, pixels: Arc::from(px) };
        Ok(())
    }

    fn hijos_del_ambito(&self) -> Vec<&Info> {
        let actual = if self.ambito.len() > 1 { self.ambito.last().cloned() } else { None };
        self.infos.iter().filter(|i| i.padre == actual).collect()
    }

    fn tarjetas(&self) -> (Vec<NodeCard>, Vec<EdgeLink>) {
        let hijos = self.hijos_del_ambito();
        let mut nodos: Vec<NodeCard> = Vec::new();
        let mut aristas: Vec<EdgeLink> = Vec::new();
        let mut mattes_fila: Vec<(String, Vec<String>)> = Vec::new();
        for (k, i) in hijos.iter().enumerate() {
            let (ent, sal) = puertos(i.kind);
            let pos = self.ed.posiciones.get(&i.id).copied().unwrap_or([(k % COLUMNAS) as f32 * COL_W, (k / COLUMNAS) as f32 * FILA_H]);
            nodos.push(NodeCard {
                id: i.id.clone(),
                name: i.nombre.clone(),
                kind: i.kind,
                signal: pegcraft_ui_contract_senal(i.kind),
                pos,
                enabled: !self.ed.desactivados.contains(&i.id),
                thumbnail_open: self.miniaturas.contains(&i.id),
                inputs: ent,
                outputs: sal,
                group_child_count: if i.kind == NodeKind::Group { Some(i.hijos) } else { None },
                badge_text: if i.mattes.is_empty() { None } else { Some(format!("{} recorte(s)", i.mattes.len())) },
            });
            if !i.mattes.is_empty() {
                mattes_fila.push((i.id.clone(), i.mattes.clone()));
            }
        }
        let filas = hijos.len().div_ceil(COLUMNAS);
        let y_comp = filas as f32 * FILA_H + 40.0;
        let (ent, sal) = puertos(NodeKind::Composite);
        let comp_id = format!("{}__composite", self.ambito.last().cloned().unwrap_or_else(|| "top".into()));
        nodos.push(NodeCard { id: comp_id.clone(), name: "Composite".into(), kind: NodeKind::Composite, signal: SignalFamily::Image, pos: [COL_W * 1.5, y_comp], enabled: true, thumbnail_open: false, inputs: ent, outputs: sal, group_child_count: None, badge_text: None });
        let (ent, sal) = puertos(NodeKind::Display);
        let disp_id = format!("{comp_id}__display");
        nodos.push(NodeCard { id: disp_id.clone(), name: "Display".into(), kind: NodeKind::Display, signal: SignalFamily::Output, pos: [COL_W * 1.5, y_comp + FILA_H], enabled: true, thumbnail_open: false, inputs: ent, outputs: sal, group_child_count: None, badge_text: None });
        for i in &hijos {
            aristas.push(EdgeLink { src_node: i.id.clone(), src_port: 0, dst_node: comp_id.clone(), dst_port: 0, signal: SignalFamily::Image, style: EdgeStyle::Solid, active: !self.ed.desactivados.contains(&i.id) });
        }
        // los recortes son nodos cutter propios, unidos al nodo que recortan con cable punteado
        for (dueno, mattes) in mattes_fila {
            let Some(pos) = nodos.iter().find(|n| n.id == dueno).map(|n| n.pos) else { continue };
            for (k, m) in mattes.iter().enumerate() {
                let cid = format!("{dueno}.cut{k}");
                let (ent, sal) = puertos(NodeKind::Cutter);
                nodos.push(NodeCard { id: cid.clone(), name: m.clone(), kind: NodeKind::Cutter, signal: SignalFamily::Matte, pos: [pos[0] + 60.0, pos[1] - 70.0 - 40.0 * k as f32], enabled: true, thumbnail_open: false, inputs: ent, outputs: sal, group_child_count: None, badge_text: None });
                aristas.push(EdgeLink { src_node: cid, src_port: 0, dst_node: comp_id.clone(), dst_port: 1, signal: SignalFamily::Matte, style: EdgeStyle::Dashed, active: true });
            }
        }
        aristas.push(EdgeLink { src_node: comp_id, src_port: 0, dst_node: disp_id, dst_port: 0, signal: SignalFamily::Image, style: EdgeStyle::Solid, active: true });
        (nodos, aristas)
    }

    fn reconstruir(&mut self) -> Result<(), String> {
        self.rasterizar()?;
        let (nodes, edges) = self.tarjetas();
        let esc = &self.escena;
        // capas = nodos de primer nivel; el visor y la linea de tiempo comparten su visibilidad
        let capas: Vec<LayerTrack> = self
            .infos
            .iter()
            .filter(|i| i.padre.is_none())
            .map(|i| LayerTrack {
                id: i.id.clone(),
                name: i.nombre.clone(),
                kind: if i.kind == NodeKind::Group { LayerKind::Effect } else { LayerKind::Drawing },
                depth: 0,
                expanded: false,
                visible: !self.ed.desactivados.contains(&i.id),
                locked: self.bloqueadas.contains(&i.id),
                color_tag: [90 + (i.indice as u8 * 37) % 140, 120 + (i.indice as u8 * 53) % 110, 160],
                channels: vec![],
                exposures: vec![ExposureSpan { drawing: i.nombre.clone(), start_frame: 1, length: 1 }],
            })
            .collect();
        let swatches = colores(&esc.layers);
        let sel = self.seleccion.selected_nodes.first().cloned();
        let ruta_sel = sel.as_deref().map(ruta_de).map(String::from);
        let node_props = ruta_sel.as_deref().and_then(|r| buscar(&esc.layers, r)).zip(sel.clone()).map(|(n, id)| {
            let (_, op, bl, _) = n.comunes();
            let op = self.ed.opacidad.get(&id).copied().unwrap_or(op);
            let bl = self.ed.desenfoque.get(&id).copied().unwrap_or(bl);
            let nombre = self.infos.iter().find(|i| i.id == id).map(|i| i.nombre.clone()).unwrap_or_else(|| id.clone());
            NodePropertySchema {
                node_id: id,
                title: nombre,
                sections: vec![PropertySection {
                    id: "aspecto".into(),
                    title: "Aspecto".into(),
                    collapsed: false,
                    controls: vec![
                        PropertyControl { key: "opacity".into(), label: "Opacidad".into(), kind: ControlKind::Slider { min: 0.0, max: 1.0, step: 0.01 }, value: PropertyValue::Float(op) },
                        PropertyControl { key: "blur".into(), label: "Desenfoque".into(), kind: ControlKind::Number { min: 0.0, max: 512.0, step: 0.5 }, value: PropertyValue::Float(bl) },
                    ],
                }],
            }
        });
        let gizmos = ruta_sel.as_deref().and_then(|r| buscar(&esc.layers, r)).and_then(caja_de).map(|b| Gizmos { pivot: Some(b.center), selection_box: Some(b), ik_chain: vec![] }).unwrap_or_default();
        let ws = &self.paneles[&self.espacio];
        self.snap = StudioSnapshot {
            scene_meta: SceneMeta { name: self.nombre.clone(), resolution: (esc.canvas.width, esc.canvas.height), fps: 24.0, start_frame: 1, stop_frame: 1, current_frame: 1, playback_state: PlaybackState::Stopped },
            viewport: ViewportState { frame_image: self.imagen.clone(), view_toggles: self.vista.clone(), gizmos },
            node_graph: NodeGraphState { current_scope: self.ambito.iter().enumerate().map(|(k, a)| if k == 0 { a.clone() } else { self.infos.iter().find(|i| &i.id == a).map(|i| i.nombre.clone()).unwrap_or_else(|| a.clone()) }).collect(), nodes, edges, backdrops: vec![], node_library: NodeLibrary::default() },
            timeline: TimelineState { layers: capas },
            xsheet: vec![],
            substitutions: None,
            palettes: PaletteState { palettes: vec![PaletteInfo { id: "pal_escena".into(), name: "Colores de la escena".into() }], active_palette: "pal_escena".into(), selected_swatch: self.swatch_sel.clone().or_else(|| swatches.first().map(|s| s.id.clone())), swatches },
            selection: self.seleccion.clone(),
            active_tool: ActiveTool { tool: self.herramienta.clone(), last_variant_per_group: self.ultima_variante.clone() },
            tool_properties: ToolPropertySchema { tool: self.herramienta.clone(), controls: vec![] },
            node_properties: node_props,
            curves: CurveState::default(),
            controllers: vec![],
            messages: MessageState { log: self.log.clone(), extension_status: "Escena scene_ir: solo lectura salvo visibilidad, opacidad y desenfoque".into() },
            workspaces: WorkspaceState { available: panels::WORKSPACES.iter().map(|s| s.to_string()).collect(), active: self.espacio.clone(), open_panels: ws.clone() },
            undo_state: UndoState { can_undo: !self.deshacer.is_empty(), can_redo: !self.rehacer.is_empty(), undo_label: self.deshacer.last().map(|(l, _)| l.clone()), redo_label: self.rehacer.last().map(|(l, _)| l.clone()) },
        };
        Ok(())
    }

    /// Aplica un cambio de edicion como un paso de deshacer (o como borrador si `commit` es falso).
    fn editar(&mut self, etiqueta: &str, commit: bool, f: impl FnOnce(&mut Edicion)) -> CommandResult {
        let antes = self.ed.clone();
        f(&mut self.ed);
        let cambio = self.ed != antes;
        if cambio {
            if commit {
                let base = self.pendiente.take().map(|(_, b)| b).unwrap_or(antes);
                self.deshacer.push((etiqueta.to_string(), base));
                self.rehacer.clear();
            } else if self.pendiente.is_none() {
                self.pendiente = Some((etiqueta.to_string(), antes));
            }
        } else if commit {
            if let Some((l, b)) = self.pendiente.take() {
                self.deshacer.push((l, b));
                self.rehacer.clear();
            }
        }
        self.cerrar(cambio)
    }

    fn cerrar(&mut self, cambio: bool) -> CommandResult {
        match self.reconstruir() {
            Ok(()) if cambio => CommandResult::Applied,
            Ok(()) => CommandResult::Unchanged,
            Err(e) => CommandResult::Rejected(e),
        }
    }

    fn en_ambito(&self, id: &str) -> bool {
        self.nodos_visibles().iter().any(|n| n == id)
    }

    fn nodos_visibles(&self) -> Vec<String> {
        self.snap.node_graph.nodes.iter().map(|n| n.id.clone()).collect()
    }
}

fn pegcraft_ui_contract_senal(k: NodeKind) -> SignalFamily {
    match k {
        NodeKind::Cutter => SignalFamily::Matte,
        NodeKind::Display | NodeKind::Write => SignalFamily::Output,
        NodeKind::Group => SignalFamily::Mixed,
        _ => SignalFamily::Image,
    }
}

fn colores(nodos: &[Node]) -> Vec<ColorSwatch> {
    fn rec(nodos: &[Node], out: &mut Vec<[u8; 4]>) {
        for n in nodos {
            match n {
                Node::Group(g) => rec(&g.children, out),
                Node::Shape(s) => {
                    if let Some(Fill { paint: Paint::Solid { color }, .. }) = &s.fill {
                        if let Ok(c) = parse_color(color) {
                            let c = [(c[0] * 255.0).round() as u8, (c[1] * 255.0).round() as u8, (c[2] * 255.0).round() as u8, (c[3] * 255.0).round() as u8];
                            if !out.contains(&c) {
                                out.push(c);
                            }
                        }
                    }
                }
                Node::Image(_) => {}
            }
        }
    }
    let mut v = Vec::new();
    rec(nodos, &mut v);
    v.into_iter().take(16).enumerate().map(|(i, c)| ColorSwatch { id: format!("c{i}"), name: format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2]), kind: SwatchKind::Solid, rgba: c, stops: vec![] }).collect()
}

fn placeholder() -> StudioSnapshot {
    StudioSnapshot {
        scene_meta: SceneMeta { name: String::new(), resolution: (1, 1), fps: 24.0, start_frame: 1, stop_frame: 1, current_frame: 1, playback_state: PlaybackState::Stopped },
        viewport: ViewportState {
            frame_image: FrameImage { width: 1, height: 1, pixels: Arc::from(vec![0u8; 4]) },
            view_toggles: ViewToggles { onion_skin: false, grid: false, light_table: false, lock_guides: false, color_space_label: "sRGB".into(), zoom: 1.0, pan: [0.0, 0.0], rotation_deg: 0.0, mirrored: false },
            gizmos: Gizmos::default(),
        },
        node_graph: NodeGraphState { current_scope: vec!["Top".into()], nodes: vec![], edges: vec![], backdrops: vec![], node_library: NodeLibrary::default() },
        timeline: TimelineState::default(),
        xsheet: vec![],
        substitutions: None,
        palettes: PaletteState { palettes: vec![], active_palette: String::new(), swatches: vec![], selected_swatch: None },
        selection: Selection::default(),
        active_tool: ActiveTool { tool: "select".into(), last_variant_per_group: BTreeMap::new() },
        tool_properties: ToolPropertySchema { tool: "select".into(), controls: vec![] },
        node_properties: None,
        curves: CurveState::default(),
        controllers: vec![],
        messages: MessageState::default(),
        workspaces: WorkspaceState { available: vec![], active: "Default".into(), open_panels: vec![] },
        undo_state: UndoState::default(),
    }
}

impl StudioBackend for SceneIrBackend {
    fn snapshot(&self) -> &StudioSnapshot {
        &self.snap
    }

    fn poll_events(&mut self) -> Vec<BackendNotice> {
        std::mem::take(&mut self.avisos)
    }

    fn dispatch(&mut self, cmd: UiCommand) -> CommandResult {
        use UiCommand::*;
        let no = |c: &UiCommand, por: &str| CommandResult::Rejected(format!("{} no se admite en una escena scene_ir: {por}", c.variant_name()));
        match cmd.clone() {
            // el formato no tiene tiempo: un solo cuadro
            SetFrame(f) => {
                if f == 1 {
                    CommandResult::Unchanged
                } else {
                    CommandResult::Rejected(format!("cuadro {f} fuera de rango: la escena tiene un solo cuadro"))
                }
            }
            PlayToggle | StepFrame(_) | JumpStart | JumpEnd | ToggleLoop | SetFps(_) | SetRange(..) => CommandResult::Unchanged,
            SelectTool(t) => {
                let cambio = self.herramienta != t;
                self.herramienta = t.clone();
                self.cerrar(cambio)
            }
            SetToolProperty { .. } => CommandResult::Unchanged,
            SetViewportToggle { key, value } => {
                let slot = match key.as_str() {
                    "onion_skin" => &mut self.vista.onion_skin,
                    "grid" => &mut self.vista.grid,
                    "light_table" => &mut self.vista.light_table,
                    "lock_guides" => &mut self.vista.lock_guides,
                    "mirrored" => &mut self.vista.mirrored,
                    _ => return CommandResult::Rejected(format!("interruptor de vista desconocido: {key}")),
                };
                let cambio = *slot != value;
                *slot = value;
                self.cerrar(cambio)
            }
            ResetViewportView => {
                let cambio = self.vista.zoom != 1.0 || self.vista.pan != [0.0, 0.0] || self.vista.rotation_deg != 0.0;
                self.vista.zoom = 1.0;
                self.vista.pan = [0.0, 0.0];
                self.vista.rotation_deg = 0.0;
                self.cerrar(cambio)
            }
            SetViewTransform { zoom, pan, rotation_deg } => {
                if !(0.05..=64.0).contains(&zoom) {
                    return CommandResult::Rejected(format!("zoom {zoom} fuera de 0.05..=64"));
                }
                let cambio = self.vista.zoom != zoom || self.vista.pan != pan || self.vista.rotation_deg != rotation_deg;
                self.vista.zoom = zoom;
                self.vista.pan = pan;
                self.vista.rotation_deg = rotation_deg;
                self.cerrar(cambio)
            }
            TransformSelectionDraft { .. } => no(&cmd, "las transformaciones de la escena son de solo lectura"),
            SelectNodes(ids) => {
                for id in &ids {
                    if !self.en_ambito(id) {
                        return CommandResult::Rejected(format!("el nodo {id} no esta en el ambito visible"));
                    }
                }
                let capa = ids.iter().find(|i| !i.contains("__") && !i.contains(".cut")).cloned();
                let cambio = self.seleccion.selected_nodes != ids;
                self.seleccion.selected_nodes = ids;
                self.seleccion.selected_layer = capa.filter(|c| !c.contains('.'));
                self.cerrar(cambio)
            }
            SelectLayer(l) => {
                let cambio = self.seleccion.selected_layer != l;
                self.seleccion.selected_nodes = l.iter().cloned().collect();
                self.seleccion.selected_layer = l;
                self.cerrar(cambio)
            }
            SelectCells(c) => {
                self.seleccion.selected_cells = c;
                self.cerrar(true)
            }
            MoveNodes { moves, commit } => {
                for (id, _) in &moves {
                    if !self.en_ambito(id) {
                        return CommandResult::Rejected(format!("el nodo {id} no esta en el ambito visible"));
                    }
                }
                self.editar("Mover nodos", commit, |e| {
                    for (id, p) in &moves {
                        e.posiciones.insert(id.clone(), *p);
                    }
                })
            }
            ToggleNodeEnabled(ids) => {
                for id in &ids {
                    if !self.infos.iter().any(|i| &i.id == id) {
                        return CommandResult::Rejected(format!("el nodo {id} no se puede desactivar"));
                    }
                }
                self.editar("Activar/desactivar nodo", true, |e| {
                    for id in &ids {
                        if !e.desactivados.remove(id) {
                            e.desactivados.insert(id.clone());
                        }
                    }
                })
            }
            SetLayerVisibility { layer_id, visible } => {
                if !self.infos.iter().any(|i| i.id == layer_id) {
                    return CommandResult::Rejected(format!("capa desconocida: {layer_id}"));
                }
                self.editar("Visibilidad de capa", true, |e| {
                    if visible {
                        e.desactivados.remove(&layer_id);
                    } else {
                        e.desactivados.insert(layer_id.clone());
                    }
                })
            }
            SetLayerLocked { layer_id, locked } => {
                let cambio = if locked { self.bloqueadas.insert(layer_id) } else { self.bloqueadas.remove(&layer_id) };
                self.cerrar(cambio)
            }
            ToggleNodeThumbnail(ids) => {
                for id in &ids {
                    if !self.miniaturas.remove(id) {
                        self.miniaturas.insert(id.clone());
                    }
                }
                self.cerrar(!ids.is_empty())
            }
            EnterGroup(id) => match self.infos.iter().find(|i| i.id == id) {
                Some(i) if i.kind == NodeKind::Group && self.en_ambito(&id) => {
                    self.ambito.push(id);
                    self.seleccion = Selection::default();
                    self.cerrar(true)
                }
                _ => CommandResult::Rejected(format!("{id} no es un grupo del ambito visible")),
            },
            ExitGroup => {
                if self.ambito.len() > 1 {
                    self.ambito.pop();
                    self.seleccion = Selection::default();
                    self.cerrar(true)
                } else {
                    CommandResult::Unchanged
                }
            }
            JumpToScope(i) => {
                if i >= self.ambito.len() {
                    return CommandResult::Rejected(format!("el ambito {i} no existe"));
                }
                let cambio = i + 1 != self.ambito.len();
                self.ambito.truncate(i + 1);
                if cambio {
                    self.seleccion = Selection::default();
                }
                self.cerrar(cambio)
            }
            CreateNode { .. } | DeleteSelectedNodes | ConnectPorts { .. } | DisconnectEdge(_) | WrapSelectionInGroup | CreateBackdropForSelection => no(&cmd, "el grafo es el arbol del documento y no se reescribe"),
            SetNodeProperty { node_id, key, value, commit } => {
                if !self.infos.iter().any(|i| i.id == node_id) {
                    return CommandResult::Rejected(format!("nodo desconocido: {node_id}"));
                }
                let v = match value {
                    PropertyValue::Float(f) => f,
                    PropertyValue::Int(i) => i as f64,
                    _ => return CommandResult::Rejected("se esperaba un numero".into()),
                };
                match key.as_str() {
                    "opacity" if (0.0..=1.0).contains(&v) => self.editar("Opacidad", commit, |e| {
                        e.opacidad.insert(node_id.clone(), v);
                    }),
                    "blur" if (0.0..=512.0).contains(&v) => self.editar("Desenfoque", commit, |e| {
                        e.desenfoque.insert(node_id.clone(), v);
                    }),
                    "opacity" | "blur" => CommandResult::Rejected(format!("{key}={v} fuera de rango")),
                    otro => CommandResult::Rejected(format!("la propiedad {otro} es de solo lectura")),
                }
            }
            SetDrawingSubstitution { .. } | InsertKeyframe { .. } | DeleteKeyframe { .. } | UpdateCurveHandle { .. } => no(&cmd, "el formato no tiene animacion ni dibujos intercambiables"),
            SelectSwatch { swatch_id, .. } => {
                let cambio = self.swatch_sel.as_deref() != Some(swatch_id.as_str());
                self.swatch_sel = Some(swatch_id);
                self.cerrar(cambio)
            }
            UpdateSwatchRgba { .. } => no(&cmd, "los colores se leen del documento y no se editan aqui"),
            TriggerController { .. } => no(&cmd, "no hay controladores"),
            Undo => match self.deshacer.pop() {
                Some((l, ed)) => {
                    self.rehacer.push((l, std::mem::replace(&mut self.ed, ed)));
                    self.cerrar(true)
                }
                None => CommandResult::Unchanged,
            },
            Redo => match self.rehacer.pop() {
                Some((l, ed)) => {
                    self.deshacer.push((l, std::mem::replace(&mut self.ed, ed)));
                    self.cerrar(true)
                }
                None => CommandResult::Unchanged,
            },
            SwitchWorkspace(w) => {
                if !self.paneles.contains_key(&w) {
                    return CommandResult::Rejected(format!("espacio de trabajo desconocido: {w}"));
                }
                let cambio = self.espacio != w;
                self.espacio = w;
                self.cerrar(cambio)
            }
            ResetWorkspace => self.cerrar(true),
            SetPanelOpen { panel_id, open } => {
                if !panels::ALL_PANELS.contains(&panel_id.as_str()) {
                    return CommandResult::Rejected(format!("panel desconocido: {panel_id}"));
                }
                let lista = self.paneles.get_mut(&self.espacio).expect("espacio existente");
                let esta = lista.iter().any(|p| *p == panel_id);
                let cambio = esta != open;
                if open && !esta {
                    lista.push(panel_id);
                } else if !open {
                    lista.retain(|p| *p != panel_id);
                }
                self.cerrar(cambio)
            }
            RunConsoleScript(src) => {
                self.anotar(LogLevel::Info, format!("consola: {}", src.lines().next().unwrap_or("")));
                self.anotar(LogLevel::Warning, "El backend scene_ir no ejecuta scripts".into());
                self.cerrar(true)
            }
            CustomAction(id) => CommandResult::Rejected(format!("accion desconocida: {id}")),
        }
    }
}
