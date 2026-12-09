//! `MockBackend`: implementa [`StudioBackend`] sobre la escena sintetica en memoria.

use crate::catalog::*;
use crate::graph_ops as g;
use crate::model::*;
use crate::render::{render_frame, render_thumb};
use crate::scene::PALETTE_ID;
use pegcraft_ui_contract::panels::{ALL_PANELS, WORKSPACES};
use pegcraft_ui_contract::*;
use std::collections::{BTreeMap, BTreeSet};

const LOG_CAP: usize = 200;

pub struct MockBackend {
    model: SceneModel,
    /// Cambia cada vez que cambia `model`; sirve de clave de la cache de imagen.
    rev: u64,
    frame: u32,
    start: u32,
    stop: u32,
    fps: f32,
    playback: PlaybackState,
    loop_on: bool,
    view: ViewToggles,
    tool: String,
    last_variant: BTreeMap<ToolGroupId, ToolId>,
    tool_values: BTreeMap<String, BTreeMap<String, PropertyValue>>,
    selection: Selection,
    selected_swatch: Option<String>,
    scope: Vec<String>,
    thumbs: BTreeSet<String>,
    workspace: String,
    layouts: BTreeMap<String, Vec<String>>,
    log: Vec<LogEntry>,
    clock: u64,
    ext_status: String,
    notices: Vec<BackendNotice>,
    undo: Vec<(String, SceneModel)>,
    redo: Vec<(String, SceneModel)>,
    pending: Option<(String, SceneModel)>,
    cache: Option<((u64, u32), FrameImage)>,
    snap: Option<StudioSnapshot>,
    /// Pivote movido por el usuario `(pieza, punto del lienzo)`: estado de edicion (no entra en deshacer) que se descarta
    /// en cuanto la pieza elegida cambia. Sin el, el pivote es el origen de la pieza.
    pivote: Option<(String, [f32; 2])>,
}

impl Default for MockBackend {
    fn default() -> Self {
        Self::new()
    }
}

fn applied(changed: bool) -> CommandResult {
    if changed {
        CommandResult::Applied
    } else {
        CommandResult::Unchanged
    }
}

fn as_f32(v: &PropertyValue) -> Option<f32> {
    match v {
        PropertyValue::Float(f) => Some(*f as f32),
        PropertyValue::Int(i) => Some(*i as f32),
        _ => None,
    }
}

impl MockBackend {
    pub fn new() -> MockBackend {
        let layouts = WORKSPACES
            .iter()
            .map(|w| (w.to_string(), workspace_layout(w)))
            .collect();
        let mut b = MockBackend {
            model: SceneModel::default_scene(),
            rev: 0,
            frame: 1,
            start: 1,
            stop: FRAMES,
            fps: 24.0,
            playback: PlaybackState::Stopped,
            loop_on: false,
            view: ViewToggles {
                onion_skin: false,
                grid: false,
                light_table: false,
                lock_guides: false,
                color_space_label: "sRGB".into(),
                zoom: 1.0,
                pan: [0.0, 0.0],
                rotation_deg: 0.0,
                mirrored: false,
            },
            tool: "select".into(),
            last_variant: default_last_variants(),
            tool_values: BTreeMap::new(),
            selection: Selection::default(),
            selected_swatch: Some("sw_body".into()),
            scope: vec!["Top".into()],
            thumbs: BTreeSet::new(),
            workspace: "Default".into(),
            layouts,
            log: Vec::new(),
            clock: 0,
            ext_status: "Plugin bridge: idle".into(),
            notices: Vec::new(),
            undo: Vec::new(),
            redo: Vec::new(),
            pending: None,
            cache: None,
            snap: None,
            pivote: None,
        };
        b.log(
            LogLevel::Info,
            "Synthetic backend ready: scene Geometric_Bot".into(),
        );
        b.rebuild();
        b
    }

    /// Avanza un fotograma si se esta reproduciendo (lo llama el reloj de la interfaz). Devuelve si hubo cambio.
    pub fn advance_playback(&mut self) -> bool {
        if self.playback == PlaybackState::Stopped {
            return false;
        }
        if self.frame >= self.stop {
            if self.playback == PlaybackState::Looping {
                self.frame = self.start;
            } else {
                self.playback = PlaybackState::Stopped;
                self.log(
                    LogLevel::Info,
                    "Playback reached the end of the range".into(),
                );
            }
        } else {
            self.frame += 1;
        }
        self.rebuild();
        true
    }

    fn log(&mut self, level: LogLevel, text: String) {
        self.clock += 1;
        if level != LogLevel::Info {
            self.notices.push(BackendNotice {
                level,
                text: text.clone(),
            });
        }
        self.log.push(LogEntry {
            timestamp: self.clock,
            level,
            text,
        });
        if self.log.len() > LOG_CAP {
            self.log.remove(0);
        }
    }

    // ------------------------------------------------------------ edicion con deshacer

    fn finish_pending(&mut self) {
        if let Some((label, base)) = self.pending.take() {
            if base != self.model {
                self.push_undo(label, base);
            }
        }
    }

    fn push_undo(&mut self, label: String, before: SceneModel) {
        self.undo.push((label, before));
        self.redo.clear();
    }

    /// Aplica una mutacion al modelo. Un borrador (`commit == false`) no entra en la pila hasta que llega la confirmacion.
    fn edit<F>(&mut self, label: &str, commit: bool, f: F) -> CommandResult
    where
        F: FnOnce(&mut SceneModel) -> Result<bool, String>,
    {
        if self
            .pending
            .as_ref()
            .map(|(l, _)| l != label)
            .unwrap_or(false)
        {
            self.finish_pending();
        }
        let before = self.model.clone();
        let outcome = f(&mut self.model);
        let changed = match outcome {
            Err(e) => {
                self.model = before;
                return CommandResult::Rejected(e);
            }
            Ok(c) => c,
        };
        if changed {
            self.rev += 1;
            if commit {
                let base = self.pending.take().map(|(_, b)| b).unwrap_or(before);
                self.push_undo(label.to_string(), base);
            } else if self.pending.is_none() {
                self.pending = Some((label.to_string(), before));
            }
        } else if commit {
            self.finish_pending();
        }
        applied(changed)
    }

    fn restore(&mut self, model: SceneModel) {
        self.model = model;
        self.rev += 1;
        self.sanitize();
    }

    /// Tras deshacer o rehacer, quita de la seleccion y del ambito lo que ya no existe.
    fn sanitize(&mut self) {
        let m = &self.model;
        self.selection
            .selected_nodes
            .retain(|id| m.node(id).is_some());
        if let Some(l) = &self.selection.selected_layer {
            if m.piece(l).is_none() {
                self.selection.selected_layer = None;
            }
        }
        for depth in 1..self.scope.len() {
            let ok = m.nodes.iter().any(|n| {
                n.kind == NodeKind::Group
                    && n.scope == self.scope[..depth]
                    && n.name == self.scope[depth]
            });
            if !ok {
                self.scope = vec!["Top".into()];
                self.selection.selected_nodes.clear();
                break;
            }
        }
    }

    /// La seleccion tal como sale en el snapshot: la lista de capas solo vale mientras sigue siendo coherente con la capa
    /// principal (cualquier otro comando que la cambie la deja sin efecto, sin tener que tocarla en cada sitio).
    fn selection_publica(&self) -> Selection {
        let mut s = self.selection.clone();
        if s.selected_layers.last() != s.selected_layer.as_ref() || !s.selected_nodes.is_empty() {
            s.selected_layers.clear();
        }
        s
    }

    fn target_piece(&self) -> Option<String> {
        if let Some(l) = &self.selection.selected_layer {
            return Some(l.clone());
        }
        self.selection
            .selected_nodes
            .iter()
            .filter_map(|id| self.model.node(id))
            .find_map(|n| n.bind.clone())
    }

    // ------------------------------------------------------------ despacho

    fn apply(&mut self, cmd: UiCommand) -> CommandResult {
        use UiCommand::*;
        let frame = self.frame;
        match cmd {
            // ---- tiempo y transporte
            SetFrame(n) => {
                if n < self.start || n > self.stop {
                    return CommandResult::Rejected(format!(
                        "frame {n} is outside {}..={}",
                        self.start, self.stop
                    ));
                }
                let changed = n != self.frame;
                self.frame = n;
                applied(changed)
            }
            PlayToggle => {
                if self.playback == PlaybackState::Stopped {
                    if self.frame >= self.stop {
                        self.frame = self.start;
                    }
                    self.playback = if self.loop_on {
                        PlaybackState::Looping
                    } else {
                        PlaybackState::Playing
                    };
                } else {
                    self.playback = PlaybackState::Stopped;
                }
                CommandResult::Applied
            }
            StepFrame(d) => {
                let target = (self.frame as i64 + d as i64)
                    .clamp(self.start as i64, self.stop as i64) as u32;
                let changed = target != self.frame;
                self.frame = target;
                applied(changed)
            }
            JumpStart => {
                let changed = self.frame != self.start;
                self.frame = self.start;
                applied(changed)
            }
            JumpEnd => {
                let changed = self.frame != self.stop;
                self.frame = self.stop;
                applied(changed)
            }
            ToggleLoop => {
                self.loop_on = !self.loop_on;
                if self.playback != PlaybackState::Stopped {
                    self.playback = if self.loop_on {
                        PlaybackState::Looping
                    } else {
                        PlaybackState::Playing
                    };
                }
                CommandResult::Applied
            }
            SetFps(f) => {
                if !(1.0..=120.0).contains(&f) {
                    return CommandResult::Rejected(format!("fps {f} is outside 1..=120"));
                }
                let changed = (self.fps - f).abs() > f32::EPSILON;
                self.fps = f;
                applied(changed)
            }
            SetRange(a, b) => {
                if a < 1 || a > b || b > FRAMES {
                    return CommandResult::Rejected(format!(
                        "invalid range {a}..{b} (scene has {FRAMES} frames)"
                    ));
                }
                let changed = (a, b) != (self.start, self.stop);
                self.start = a;
                self.stop = b;
                self.frame = self.frame.clamp(a, b);
                applied(changed)
            }

            // ---- herramientas y viewport
            SelectTool(t) => {
                let Some(group) = group_of_tool(&t) else {
                    return CommandResult::Rejected(format!("unknown tool {t}"));
                };
                self.last_variant.insert(group.to_string(), t.clone());
                let changed = self.tool != t;
                self.tool = t;
                applied(changed)
            }
            SetToolProperty { key, value } => {
                let schema = tool_schema(&self.tool);
                let Some(ctl) = schema.iter().find(|c| c.key == key) else {
                    return CommandResult::Rejected(format!(
                        "tool {} has no property {key}",
                        self.tool
                    ));
                };
                if !value_fits(&ctl.kind, &value) {
                    return CommandResult::Rejected(format!("value {value:?} does not fit {key}"));
                }
                let slot = self.tool_values.entry(self.tool.clone()).or_default();
                let current = slot.get(&key).cloned().unwrap_or_else(|| ctl.value.clone());
                slot.insert(key, value.clone());
                applied(current != value)
            }
            SetViewportToggle { key, value } => {
                let slot = match key.as_str() {
                    "onion_skin" => &mut self.view.onion_skin,
                    "grid" => &mut self.view.grid,
                    "light_table" => &mut self.view.light_table,
                    "lock_guides" => &mut self.view.lock_guides,
                    "mirrored" => &mut self.view.mirrored,
                    _ => return CommandResult::Rejected(format!("unknown viewport toggle {key}")),
                };
                let changed = *slot != value;
                *slot = value;
                applied(changed)
            }
            ResetViewportView => {
                let changed = self.view.zoom != 1.0
                    || self.view.pan != [0.0, 0.0]
                    || self.view.rotation_deg != 0.0;
                self.view.zoom = 1.0;
                self.view.pan = [0.0, 0.0];
                self.view.rotation_deg = 0.0;
                applied(changed)
            }
            SetViewTransform {
                zoom,
                pan,
                rotation_deg,
            } => {
                if !(0.05..=64.0).contains(&zoom) {
                    return CommandResult::Rejected(format!("zoom {zoom} is outside 0.05..=64"));
                }
                let changed = self.view.zoom != zoom
                    || self.view.pan != pan
                    || self.view.rotation_deg != rotation_deg;
                self.view.zoom = zoom;
                self.view.pan = pan;
                self.view.rotation_deg = rotation_deg;
                applied(changed)
            }
            TransformSelectionDraft {
                dx,
                dy,
                d_rot,
                d_sx,
                d_sy,
                anchor,
                commit,
            } => {
                let Some(pid) = self.target_piece() else {
                    return CommandResult::Rejected("nothing selected to transform".into());
                };
                // Punto del lienzo que no se mueve: el ancla al escalar (la esquina opuesta); si no hay, el pivote movido
                // por el usuario. Sin ninguno, la pieza gira y escala sobre su origen, como siempre.
                let escala = d_sx != 0.0 || d_sy != 0.0;
                let pivote_local = self.pivote.as_ref().filter(|(id, _)| *id == pid).map(|(_, p)| *p);
                self.edit("Transform", commit, move |m| {
                    let piece = m.piece(&pid).ok_or("unknown piece")?.clone();
                    let pivote = pivote_local.map(|l| mat_apply(&m.world_matrix(&pid, frame), l[0], l[1]));
                    let fijo = if escala { anchor.or(pivote) } else if d_rot != 0.0 { pivote } else { None };
                    let padre_inv = match &piece.parent {
                        Some(parent) => Some(mat_inverse(&m.world_matrix(parent, frame)).ok_or("degenerate parent transform")?),
                        None => None,
                    };
                    // desplazamiento del mundo a coordenadas locales de la pieza (sin traslacion)
                    let a_local = |wx: f32, wy: f32| match &padre_inv {
                        Some(inv) => (inv[0] * wx + inv[2] * wy, inv[1] * wx + inv[3] * wy),
                        None => (wx, wy),
                    };
                    // el punto fijo, en el espacio local de la pieza, antes de tocar giro y escala
                    let local_fijo = match fijo {
                        Some(f) => {
                            let inv = mat_inverse(&m.world_matrix(&pid, frame)).ok_or("degenerate piece transform")?;
                            Some(mat_apply(&inv, f[0], f[1]))
                        }
                        None => None,
                    };
                    let mut changed = false;
                    // el giro suma grados; la escala es un incremento relativo al tamano actual (factor 1 + d), no una suma
                    for (param, delta) in [("rotation", d_rot), ("scale_x", d_sx), ("scale_y", d_sy)] {
                        if delta != 0.0 {
                            let cur = m.eval_param(&piece, param, frame);
                            let nuevo = if param == "rotation" { cur + delta } else { cur * (1.0 + delta) };
                            changed |= m.set_param(&pid, param, nuevo, frame)?;
                        }
                    }
                    // traslacion pedida mas la que devuelve el punto fijo a su sitio
                    let (mut wx, mut wy) = (dx, dy);
                    if let (Some(f), Some(q)) = (fijo, local_fijo) {
                        let ahora = mat_apply(&m.world_matrix(&pid, frame), q[0], q[1]);
                        wx += f[0] - ahora[0];
                        wy += f[1] - ahora[1];
                    }
                    let (ldx, ldy) = a_local(wx, wy);
                    for (param, delta) in [("pos_x", ldx), ("pos_y", ldy)] {
                        if delta.abs() > 1e-9 {
                            let cur = m.eval_param(&piece, param, frame);
                            changed |= m.set_param(&pid, param, cur + delta, frame)?;
                        }
                    }
                    Ok(changed)
                })
            }

            MovePivot { pos, commit: _ } => {
                let Some(pid) = self.target_piece() else {
                    return CommandResult::Rejected("nada elegido: no hay pivote que mover".into());
                };
                if !pos[0].is_finite() || !pos[1].is_finite() {
                    return CommandResult::Rejected("el pivote necesita un punto finito".into());
                }
                // se guarda en el espacio de la pieza: la acompana cuando se mueve o se escala
                let inv = mat_inverse(&self.model.world_matrix(&pid, frame)).ok_or("degenerate piece transform");
                let inv = match inv {
                    Ok(i) => i,
                    Err(e) => return CommandResult::Rejected(e.into()),
                };
                let nuevo = Some((pid, mat_apply(&inv, pos[0], pos[1])));
                let changed = self.pivote.as_ref().zip(nuevo.as_ref()).is_none_or(|(a, b)| a.0 != b.0 || (a.1[0] - b.1[0]).abs() > 1e-4 || (a.1[1] - b.1[1]).abs() > 1e-4);
                self.pivote = nuevo;
                applied(changed)
            }

            // ---- grafo de nodos
            SelectNodes(ids) => {
                for id in &ids {
                    match self.model.node(id) {
                        Some(n) if n.scope == self.scope => {}
                        Some(_) => {
                            return CommandResult::Rejected(format!(
                                "node {id} is not in the visible scope"
                            ))
                        }
                        None => return CommandResult::Rejected(format!("unknown node {id}")),
                    }
                }
                let layer = ids
                    .iter()
                    .filter_map(|id| self.model.node(id))
                    .find_map(|n| n.bind.clone());
                let changed =
                    self.selection.selected_nodes != ids || self.selection.selected_layer != layer;
                self.selection.selected_nodes = ids;
                self.selection.selected_layer = layer;
                applied(changed)
            }
            MoveNodes { moves, commit } => {
                let scope = self.scope.clone();
                self.edit("Move nodes", commit, move |m| {
                    g::move_nodes(m, &scope, &moves)
                })
            }
            ToggleNodeEnabled(ids) => {
                let scope = self.scope.clone();
                self.edit("Toggle node", true, move |m| {
                    g::toggle_enabled(m, &scope, &ids)
                })
            }
            ToggleNodeThumbnail(ids) => {
                for id in &ids {
                    if self.model.node(id).is_none() {
                        return CommandResult::Rejected(format!("unknown node {id}"));
                    }
                }
                for id in &ids {
                    if !self.thumbs.remove(id) {
                        self.thumbs.insert(id.clone());
                    }
                }
                applied(!ids.is_empty())
            }
            EnterGroup(id) => {
                match self.model.node(&id) {
                    Some(n) if n.scope == self.scope && n.kind == NodeKind::Group => {}
                    Some(_) => {
                        return CommandResult::Rejected(format!(
                            "{id} is not a group of the visible scope"
                        ))
                    }
                    None => return CommandResult::Rejected(format!("unknown node {id}")),
                }
                let child = self.model.group_child_scope(&id).expect("checked");
                self.scope = child;
                self.selection.selected_nodes.clear();
                CommandResult::Applied
            }
            ExitGroup => {
                if self.scope.len() <= 1 {
                    return CommandResult::Unchanged;
                }
                self.scope.pop();
                self.selection.selected_nodes.clear();
                CommandResult::Applied
            }
            JumpToScope(i) => {
                if i >= self.scope.len() {
                    return CommandResult::Rejected(format!("scope level {i} does not exist"));
                }
                if i + 1 == self.scope.len() {
                    return CommandResult::Unchanged;
                }
                self.scope.truncate(i + 1);
                self.selection.selected_nodes.clear();
                CommandResult::Applied
            }
            CreateNode { template_id, pos } => {
                let scope = self.scope.clone();
                let mut created = None;
                let r = self.edit("Create node", true, |m| {
                    created = Some(g::create_node(m, &scope, &template_id, pos)?);
                    Ok(true)
                });
                if let (true, Some(id)) = (r.is_applied(), created) {
                    self.selection.selected_nodes = vec![id];
                    self.selection.selected_layer = None;
                }
                r
            }
            DeleteSelectedNodes => {
                let scope = self.scope.clone();
                let ids = self.selection.selected_nodes.clone();
                let r = self.edit("Delete nodes", true, move |m| {
                    g::delete_nodes(m, &scope, &ids)
                });
                if r.is_applied() {
                    self.selection.selected_nodes.clear();
                    self.selection.selected_layer = None;
                }
                r
            }
            ConnectPorts {
                src_node,
                src_port,
                dst_node,
                dst_port,
            } => {
                let scope = self.scope.clone();
                self.edit("Connect ports", true, move |m| {
                    g::connect_ports(m, &scope, &src_node, src_port, &dst_node, dst_port)
                })
            }
            DisconnectEdge(i) => {
                let scope = self.scope.clone();
                self.edit("Disconnect edge", true, move |m| {
                    g::disconnect_edge(m, &scope, i)
                })
            }
            WrapSelectionInGroup => {
                let scope = self.scope.clone();
                let ids = self.selection.selected_nodes.clone();
                let mut gid = None;
                let r = self.edit("Group nodes", true, |m| {
                    gid = Some(g::wrap_in_group(m, &scope, &ids)?);
                    Ok(true)
                });
                if let (true, Some(id)) = (r.is_applied(), gid) {
                    self.selection.selected_nodes = vec![id];
                    self.selection.selected_layer = None;
                }
                r
            }
            CreateBackdropForSelection => {
                let scope = self.scope.clone();
                let ids = self.selection.selected_nodes.clone();
                self.edit("Create backdrop", true, move |m| {
                    g::backdrop_for(m, &scope, &ids)
                })
            }

            // ---- seleccion de capas y celdas
            SelectLayer(layer) => {
                if let Some(l) = &layer {
                    if self.model.piece(l).is_none() {
                        return CommandResult::Rejected(format!("unknown layer {l}"));
                    }
                }
                let changed = self.selection.selected_layer != layer
                    || !self.selection.selected_nodes.is_empty();
                let changed = changed || !self.selection.selected_layers.is_empty();
                self.selection.selected_layer = layer;
                self.selection.selected_layers.clear();
                self.selection.selected_nodes.clear();
                applied(changed)
            }
            SelectLayers(layers) => {
                for l in &layers {
                    if self.model.piece(l).is_none() {
                        return CommandResult::Rejected(format!("unknown layer {l}"));
                    }
                }
                // sin repetidas y en el orden dado; la ultima es la principal
                let mut unicas: Vec<String> = Vec::new();
                for l in layers {
                    unicas.retain(|u| *u != l);
                    unicas.push(l);
                }
                let principal = unicas.last().cloned();
                let changed = self.selection.selected_layers != unicas
                    || self.selection.selected_layer != principal
                    || !self.selection.selected_nodes.is_empty();
                self.selection.selected_layers = if unicas.len() > 1 { unicas } else { Vec::new() };
                self.selection.selected_layer = principal;
                self.selection.selected_nodes.clear();
                applied(changed)
            }
            SelectCells(cells) => {
                for (col, f) in &cells {
                    match self.model.piece(col) {
                        Some(p) if p.kind == LayerKind::Drawing => {}
                        _ => return CommandResult::Rejected(format!("unknown column {col}")),
                    }
                    if *f < 1 || *f > FRAMES {
                        return CommandResult::Rejected(format!("frame {f} is outside the scene"));
                    }
                }
                let changed = self.selection.selected_cells != cells;
                if let Some((col, _)) = cells.first() {
                    self.selection.selected_layer = Some(col.clone());
                    self.selection.selected_nodes.clear();
                }
                self.selection.selected_cells = cells;
                applied(changed)
            }

            // ---- propiedades, sustituciones y animacion
            SetNodeProperty {
                node_id,
                key,
                value,
                commit,
            } => self.set_node_property(node_id, key, value, commit),
            SetLayerVisibility { layer_id, visible } => {
                self.edit("Layer visibility", true, move |m| {
                    let p = m
                        .piece_mut(&layer_id)
                        .ok_or_else(|| format!("unknown layer {layer_id}"))?;
                    let changed = p.visible != visible;
                    p.visible = visible;
                    Ok(changed)
                })
            }
            SetLayerLocked { layer_id, locked } => self.edit("Layer lock", true, move |m| {
                let p = m
                    .piece_mut(&layer_id)
                    .ok_or_else(|| format!("unknown layer {layer_id}"))?;
                let changed = p.locked != locked;
                p.locked = locked;
                Ok(changed)
            }),
            SetDrawingSubstitution {
                element_id,
                frame: f,
                drawing_name,
            } => self.edit("Drawing substitution", true, move |m| {
                if !(1..=FRAMES).contains(&f) {
                    return Err(format!("frame {f} is outside the scene"));
                }
                let p = m
                    .piece_mut(&element_id)
                    .ok_or_else(|| format!("unknown element {element_id}"))?;
                if p.locked {
                    return Err(format!("layer {element_id} is locked"));
                }
                if !p.drawings.iter().any(|(n, _)| *n == drawing_name) {
                    return Err(format!("{element_id} has no drawing {drawing_name}"));
                }
                let cell = &mut p.cells[(f - 1) as usize];
                let changed = *cell != drawing_name;
                *cell = drawing_name;
                Ok(changed)
            }),
            InsertKeyframe {
                channel_id,
                frame: f,
            } => self.edit("Insert keyframe", true, move |m| {
                if !(1..=FRAMES).contains(&f) {
                    return Err(format!("frame {f} is outside the scene"));
                }
                let (pid, param) = channel_id
                    .split_once('.')
                    .ok_or_else(|| format!("bad channel id {channel_id}"))?;
                let piece = m
                    .piece(pid)
                    .ok_or_else(|| format!("unknown layer {pid}"))?
                    .clone();
                if piece.locked {
                    return Err(format!("layer {pid} is locked"));
                }
                let param = PARAMS
                    .iter()
                    .copied()
                    .find(|p| *p == param)
                    .ok_or_else(|| format!("unknown parameter {param}"))?;
                let value = m.eval_param(&piece, param, f);
                let ch = m
                    .channels
                    .entry(channel_id.clone())
                    .or_insert_with(|| Channel {
                        piece: pid.to_string(),
                        param: param.to_string(),
                        keys: Vec::new(),
                    });
                if ch.keys.iter().any(|k| k.frame == f) {
                    return Ok(false);
                }
                let at = ch
                    .keys
                    .iter()
                    .position(|k| k.frame > f)
                    .unwrap_or(ch.keys.len());
                ch.keys.insert(
                    at,
                    Key {
                        frame: f,
                        value,
                        interp: KeyInterp::Linear,
                        handles: default_handles(),
                    },
                );
                Ok(true)
            }),
            DeleteKeyframe {
                channel_id,
                frame: f,
            } => self.edit("Delete keyframe", true, move |m| {
                let ch = m
                    .channels
                    .get_mut(&channel_id)
                    .ok_or_else(|| format!("unknown channel {channel_id}"))?;
                let i = ch
                    .keys
                    .iter()
                    .position(|k| k.frame == f)
                    .ok_or_else(|| format!("no key at frame {f}"))?;
                let removed = ch.keys.remove(i);
                if ch.keys.is_empty() {
                    let (pid, param) = (ch.piece.clone(), ch.param.clone());
                    m.channels.remove(&channel_id);
                    if let Some(p) = m.piece_mut(&pid) {
                        p.base.set(&param, removed.value);
                    }
                }
                Ok(true)
            }),
            UpdateCurveHandle {
                channel_id,
                key_index,
                handle,
                commit,
            } => self.edit("Edit curve", commit, move |m| {
                let ch = m
                    .channels
                    .get_mut(&channel_id)
                    .ok_or_else(|| format!("unknown channel {channel_id}"))?;
                let k = ch
                    .keys
                    .get_mut(key_index)
                    .ok_or_else(|| format!("no key {key_index} in {channel_id}"))?;
                if handle.rx < 0.0 || handle.lx > 0.0 {
                    return Err("handles must point away from the key (rx >= 0, lx <= 0)".into());
                }
                let changed = k.handles != handle;
                k.handles = handle;
                Ok(changed)
            }),

            // ---- paletas y controladores
            SelectSwatch {
                palette_id,
                swatch_id,
            } => {
                if palette_id != PALETTE_ID {
                    return CommandResult::Rejected(format!("unknown palette {palette_id}"));
                }
                if self.model.swatch(&swatch_id).is_none() {
                    return CommandResult::Rejected(format!("unknown swatch {swatch_id}"));
                }
                let changed = self.selected_swatch.as_deref() != Some(&swatch_id);
                self.selected_swatch = Some(swatch_id);
                applied(changed)
            }
            UpdateSwatchRgba {
                palette_id,
                swatch_id,
                rgba,
                commit,
            } => {
                if palette_id != PALETTE_ID {
                    return CommandResult::Rejected(format!("unknown palette {palette_id}"));
                }
                self.edit("Edit colour", commit, move |m| {
                    let sw = m
                        .swatches
                        .iter_mut()
                        .find(|s| s.id == swatch_id)
                        .ok_or_else(|| format!("unknown swatch {swatch_id}"))?;
                    let changed = sw.rgba != rgba;
                    sw.rgba = rgba;
                    if let Some(first) = sw.stops.first_mut() {
                        first.rgba = rgba;
                    }
                    Ok(changed)
                })
            }
            TriggerController { id, value } => self.trigger_controller(id, value),

            // ---- edicion general y ventanas
            Undo => {
                if let Some((_, base)) = self.pending.take() {
                    self.restore(base);
                    return CommandResult::Applied;
                }
                let Some((label, before)) = self.undo.pop() else {
                    return CommandResult::Unchanged;
                };
                let current = std::mem::replace(&mut self.model, before.clone());
                self.redo.push((label.clone(), current));
                self.restore(before);
                self.log(LogLevel::Info, format!("Undo: {label}"));
                CommandResult::Applied
            }
            Redo => {
                self.finish_pending();
                let Some((label, after)) = self.redo.pop() else {
                    return CommandResult::Unchanged;
                };
                let current = std::mem::replace(&mut self.model, after.clone());
                self.undo.push((label.clone(), current));
                self.restore(after);
                self.log(LogLevel::Info, format!("Redo: {label}"));
                CommandResult::Applied
            }
            SwitchWorkspace(name) => {
                if !WORKSPACES.contains(&name.as_str()) {
                    return CommandResult::Rejected(format!("unknown workspace {name}"));
                }
                let changed = self.workspace != name;
                self.workspace = name;
                applied(changed)
            }
            ResetWorkspace => {
                let layout = workspace_layout(&self.workspace);
                let changed = self.layouts.get(&self.workspace) != Some(&layout);
                self.layouts.insert(self.workspace.clone(), layout);
                applied(changed)
            }
            SetPanelOpen { panel_id, open } => {
                if !ALL_PANELS.contains(&panel_id.as_str()) {
                    return CommandResult::Rejected(format!("unknown panel {panel_id}"));
                }
                let list = self.layouts.entry(self.workspace.clone()).or_default();
                let present = list.contains(&panel_id);
                if open && !present {
                    list.push(panel_id);
                    CommandResult::Applied
                } else if !open && present {
                    list.retain(|p| *p != panel_id);
                    CommandResult::Applied
                } else {
                    CommandResult::Unchanged
                }
            }
            RunConsoleScript(src) => self.run_console(&src),
            CustomAction(id) => match id.as_str() {
                "ext.ping" => {
                    self.ext_status = "Plugin bridge: connected (synthetic)".into();
                    self.log(LogLevel::Info, "Extension ping answered".into());
                    CommandResult::Applied
                }
                "ext.reset" => {
                    let changed = self.ext_status != "Plugin bridge: idle";
                    self.ext_status = "Plugin bridge: idle".into();
                    applied(changed)
                }
                other => CommandResult::Rejected(format!("unknown custom action {other}")),
            },
            RecoverSession | DiscardRecovery => CommandResult::Rejected("el mock no tiene sesion en disco: no hay nada que recuperar".into()),
        }
    }

    fn set_node_property(
        &mut self,
        node_id: String,
        key: String,
        value: PropertyValue,
        commit: bool,
    ) -> CommandResult {
        let frame = self.frame;
        self.edit("Edit property", commit, move |m| {
            let node = m
                .node(&node_id)
                .ok_or_else(|| format!("unknown node {node_id}"))?
                .clone();
            match (node.kind, node.bind.as_deref()) {
                (NodeKind::Peg, Some(pid)) if PARAMS.contains(&key.as_str()) => {
                    let v = as_f32(&value).ok_or_else(|| format!("{key} needs a number"))?;
                    m.set_param(pid, &key, v, frame)
                }
                (NodeKind::Read, Some(pid)) if key == "opacity" => {
                    let v = as_f32(&value).ok_or("opacity needs a number")?;
                    if !(0.0..=1.0).contains(&v) {
                        return Err("opacity must be in 0..=1".into());
                    }
                    let p = m.piece_mut(pid).ok_or("unknown piece")?;
                    if p.locked {
                        return Err(format!("layer {pid} is locked"));
                    }
                    let changed = (p.opacity - v).abs() > 1e-6;
                    p.opacity = v;
                    Ok(changed)
                }
                _ => {
                    let current = node
                        .props
                        .get(&key)
                        .ok_or_else(|| format!("{} has no property {key}", node.name))?;
                    if std::mem::discriminant(current) != std::mem::discriminant(&value) {
                        return Err(format!(
                            "{key} expects the same kind of value as its current one"
                        ));
                    }
                    let ctl = prop_control(node.kind, &key, current);
                    if !value_fits(&ctl.kind, &value) {
                        return Err(format!("value {value:?} does not fit {key}"));
                    }
                    let n = m.node_mut(&node_id).expect("exists");
                    let changed = n.props.get(&key) != Some(&value);
                    n.props.insert(key, value);
                    Ok(changed)
                }
            }
        })
    }

    fn trigger_controller(&mut self, id: String, value: PropertyValue) -> CommandResult {
        let frame = self.frame;
        self.edit("Controller", true, move |m| match id.as_str() {
            "ctl_arm_l" => {
                let v = as_f32(&value).ok_or("slider needs a number")?;
                if !(-90.0..=90.0).contains(&v) {
                    return Err("slider value outside -90..=90".into());
                }
                m.set_param("arm_l", "rotation", v, frame)
            }
            "ctl_eye_glow" => {
                let PropertyValue::Bool(b) = value else {
                    return Err("toggle needs a bool".into());
                };
                let n = m.node_mut("n_glow").ok_or("glow node is gone")?;
                let changed = n.enabled != b;
                n.enabled = b;
                Ok(changed)
            }
            "ctl_look" => {
                let PropertyValue::Point([x, y]) = value else {
                    return Err("pad needs a point".into());
                };
                if !(-1.0..=1.0).contains(&x) || !(-1.0..=1.0).contains(&y) {
                    return Err("pad value outside -1..=1".into());
                }
                let a = m.set_param("eyes", "pos_x", x * 4.0, frame)?;
                let b = m.set_param("eyes", "pos_y", y * 3.0, frame)?;
                Ok(a || b)
            }
            "ctl_reset_face" => {
                let a = m.set_param("eyes", "pos_x", 0.0, frame)?;
                let b = m.set_param("eyes", "pos_y", 0.0, frame)?;
                let n = m.node_mut("n_glow").ok_or("glow node is gone")?;
                let c = !n.enabled;
                n.enabled = true;
                Ok(a || b || c)
            }
            other => Err(format!("unknown controller {other}")),
        })
    }

    fn run_console(&mut self, src: &str) -> CommandResult {
        let mut parts = src.trim().splitn(2, ' ');
        let cmd = parts.next().unwrap_or("");
        let arg = parts.next().unwrap_or("").trim();
        match cmd {
            "help" => {
                self.log(
                    LogLevel::Info,
                    "Commands: help, echo <text>, goto <frame>, workspace <name>".into(),
                );
                CommandResult::Applied
            }
            "echo" => {
                self.log(LogLevel::Info, arg.to_string());
                CommandResult::Applied
            }
            "goto" => match arg.parse::<u32>() {
                Ok(n) => self.apply(UiCommand::SetFrame(n)),
                Err(_) => {
                    CommandResult::Rejected(format!("goto needs a frame number, got '{arg}'"))
                }
            },
            "workspace" => self.apply(UiCommand::SwitchWorkspace(arg.to_string())),
            "" => CommandResult::Unchanged,
            other => CommandResult::Rejected(format!("unknown console command '{other}'")),
        }
    }

    // ------------------------------------------------------------ instantanea

    fn rebuild(&mut self) {
        let key = (self.rev, self.frame);
        if self.cache.as_ref().map(|(k, _)| *k != key).unwrap_or(true) {
            self.cache = Some((key, render_frame(&self.model, self.frame)));
        }
        let snap = self.build_snapshot();
        self.snap = Some(snap);
    }

    fn build_snapshot(&self) -> StudioSnapshot {
        let m = &self.model;
        let frame = self.frame;
        let image = self.cache.as_ref().expect("cache filled").1.clone();
        StudioSnapshot {
            scene_meta: SceneMeta {
                name: crate::scene::SCENE_NAME.into(),
                resolution: (CANVAS_W, CANVAS_H),
                fps: self.fps,
                start_frame: self.start,
                stop_frame: self.stop,
                current_frame: frame,
                playback_state: self.playback,
            },
            viewport: ViewportState {
                frame_image: image,
                view_toggles: self.view.clone(),
                gizmos: self.gizmos(),
            },
            node_graph: self.graph_state(),
            timeline: self.timeline(),
            xsheet: self.xsheet(),
            substitutions: self.substitutions(),
            palettes: PaletteState {
                palettes: vec![PaletteInfo {
                    id: PALETTE_ID.into(),
                    name: "Main palette".into(),
                }],
                active_palette: PALETTE_ID.into(),
                swatches: m.swatches.clone(),
                selected_swatch: self.selected_swatch.clone(),
            },
            selection: self.selection_publica(),
            active_tool: ActiveTool {
                tool: self.tool.clone(),
                last_variant_per_group: self.last_variant.clone(),
            },
            tool_properties: self.tool_properties(),
            node_properties: self.node_properties(),
            curves: self.curves(),
            controllers: self.controllers(),
            messages: MessageState {
                log: self.log.clone(),
                extension_status: self.ext_status.clone(),
            },
            workspaces: WorkspaceState {
                available: WORKSPACES.iter().map(|s| s.to_string()).collect(),
                active: self.workspace.clone(),
                open_panels: self
                    .layouts
                    .get(&self.workspace)
                    .cloned()
                    .unwrap_or_default(),
            },
            undo_state: UndoState {
                can_undo: !self.undo.is_empty(),
                can_redo: !self.redo.is_empty(),
                undo_label: self.undo.last().map(|(l, _)| l.clone()),
                redo_label: self.redo.last().map(|(l, _)| l.clone()),
                undo_depth: self.undo.len() as u32,
                redo_depth: self.redo.len() as u32,
                ..UndoState::default()
            },
            // el mock no tiene sesion en disco
            session: SessionState::default(),
        }
    }

    fn gizmos(&self) -> Gizmos {
        let m = &self.model;
        let pick_boxes: Vec<PickBox> = m
            .pieces
            .iter()
            .filter(|p| p.kind == LayerKind::Drawing && m.piece_rendered(p) && !p.locked)
            .filter_map(|p| self.caja_de_pieza(&p.id).map(|b| PickBox { layer_id: p.id.clone(), bounds: b }))
            .collect();
        let Some(pid) = self.target_piece() else {
            return Gizmos { pick_boxes, ..Gizmos::default() };
        };
        let Some(piece) = m.piece(&pid) else {
            return Gizmos { pick_boxes, ..Gizmos::default() };
        };
        let world = m.world_matrix(&pid, self.frame);
        let selection_box = self.caja_de_pieza(&pid);
        let mut chain = Vec::new();
        let mut cur = Some(piece);
        while let Some(p) = cur {
            let w = m.world_matrix(&p.id, self.frame);
            chain.push([w[4], w[5]]);
            cur = p.parent.as_deref().and_then(|id| m.piece(id));
        }
        chain.reverse();
        Gizmos {
            selection_box,
            pivot: Some(self.pivote.as_ref().filter(|(id, _)| *id == pid).map(|(_, l)| mat_apply(&world, l[0], l[1])).unwrap_or([world[4], world[5]])),
            ik_chain: chain,
            pick_boxes,
        }
    }

    /// Caja orientada de una pieza en coordenadas del lienzo (nada si su dibujo esta vacio).
    fn caja_de_pieza(&self, pid: &str) -> Option<OrientedBox> {
        let m = &self.model;
        let piece = m.piece(pid)?;
        let world = m.world_matrix(pid, self.frame);
        let prims = piece.drawing_at(self.frame);
        if prims.is_empty() {
            return None;
        }
        let mut lo = [f32::MAX; 2];
        let mut hi = [f32::MIN; 2];
        for p in prims {
            lo = [lo[0].min(p.center[0] - p.half[0]), lo[1].min(p.center[1] - p.half[1])];
            hi = [hi[0].max(p.center[0] + p.half[0]), hi[1].max(p.center[1] + p.half[1])];
        }
        let c_local = [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0];
        let center = mat_apply(&world, c_local[0], c_local[1]);
        let (sx, sy) = (world[0].hypot(world[1]), world[2].hypot(world[3]));
        Some(OrientedBox { center, half_size: [(hi[0] - lo[0]) / 2.0 * sx, (hi[1] - lo[1]) / 2.0 * sy], rotation_deg: world[1].atan2(world[0]).to_degrees() })
    }

    fn graph_state(&self) -> NodeGraphState {
        let m = &self.model;
        let scope = &self.scope;
        let nodes = m
            .nodes_in_scope(scope)
            .map(|n| {
                let (inputs, outputs) = ports(n.kind);
                let child = m.group_child_scope(&n.id);
                NodeCard {
                    id: n.id.clone(),
                    name: n.name.clone(),
                    kind: n.kind,
                    signal: card_signal(n.kind),
                    pos: n.pos,
                    enabled: n.enabled,
                    thumbnail_open: self.thumbs.contains(&n.id),
                    inputs,
                    outputs,
                    group_child_count: child
                        .map(|c| m.nodes.iter().filter(|x| x.scope == c).count()),
                    badge_text: match (&n.kind, &n.bind) {
                        (NodeKind::Peg, Some(pid)) if m.is_animated(pid) => Some("anim".into()),
                        _ => None,
                    },
                }
            })
            .collect();
        let edges = m
            .edges
            .iter()
            .filter(|e| m.edge_scope(e).as_deref() == Some(scope.as_slice()))
            .map(|e| {
                let (s, d) = (m.node(&e.src), m.node(&e.dst));
                let secondary = d
                    .map(|d| port_is_secondary(d.kind, e.dst_port))
                    .unwrap_or(false);
                EdgeLink {
                    src_node: e.src.clone(),
                    src_port: e.src_port,
                    dst_node: e.dst.clone(),
                    dst_port: e.dst_port,
                    signal: e.signal,
                    style: if secondary {
                        EdgeStyle::Dashed
                    } else {
                        EdgeStyle::Solid
                    },
                    active: s.map(|n| n.enabled).unwrap_or(false)
                        && d.map(|n| n.enabled).unwrap_or(false),
                }
            })
            .collect();
        NodeGraphState {
            current_scope: scope.clone(),
            nodes,
            edges,
            backdrops: m
                .backdrops
                .iter()
                .filter(|b| &b.scope == scope)
                .map(|b| b.spec.clone())
                .collect(),
            node_library: node_library(),
        }
    }

    /// Orden de arbol: raices en el orden de la lista y cada pieza seguida de sus hijas.
    fn tree_order(&self) -> Vec<(&Piece, u32)> {
        fn walk<'a>(
            m: &'a SceneModel,
            parent: Option<&str>,
            depth: u32,
            out: &mut Vec<(&'a Piece, u32)>,
        ) {
            for p in m.pieces.iter().filter(|p| p.parent.as_deref() == parent) {
                out.push((p, depth));
                walk(m, Some(&p.id), depth + 1, out);
            }
        }
        let mut out = Vec::new();
        walk(&self.model, None, 0, &mut out);
        out
    }

    fn timeline(&self) -> TimelineState {
        let m = &self.model;
        let tags: [[u8; 3]; 6] = [
            [90, 140, 200],
            [200, 120, 90],
            [120, 190, 120],
            [190, 150, 210],
            [210, 190, 90],
            [120, 120, 130],
        ];
        let layers = self
            .tree_order()
            .into_iter()
            .enumerate()
            .map(|(i, (p, depth))| {
                let channels = m
                    .channels
                    .iter()
                    .filter(|(_, c)| c.piece == p.id)
                    .map(|(id, c)| ChannelTrack {
                        id: id.clone(),
                        name: c.param.clone(),
                        keys: c
                            .keys
                            .iter()
                            .map(|k| Keyframe {
                                frame: k.frame,
                                interp: k.interp,
                            })
                            .collect(),
                    })
                    .collect();
                let mut exposures: Vec<ExposureSpan> = Vec::new();
                for (idx, name) in p.cells.iter().enumerate() {
                    match exposures.last_mut() {
                        Some(last) if &last.drawing == name => last.length += 1,
                        _ => exposures.push(ExposureSpan {
                            drawing: name.clone(),
                            start_frame: idx as u32 + 1,
                            length: 1,
                        }),
                    }
                }
                LayerTrack {
                    id: p.id.clone(),
                    name: p.name.clone(),
                    kind: p.kind,
                    depth,
                    expanded: true,
                    visible: p.visible,
                    locked: p.locked,
                    color_tag: tags[i % tags.len()],
                    channels,
                    exposures,
                }
            })
            .collect();
        TimelineState { layers }
    }

    fn xsheet(&self) -> Vec<XsheetColumn> {
        self.tree_order()
            .into_iter()
            .filter(|(p, _)| p.kind == LayerKind::Drawing)
            .map(|(p, _)| XsheetColumn {
                id: p.id.clone(),
                name: p.name.clone(),
                cells: p
                    .cells
                    .iter()
                    .enumerate()
                    .map(|(i, d)| (i as u32 + 1, d.clone()))
                    .collect(),
                active_frame: Some(self.frame),
            })
            .collect()
    }

    fn substitutions(&self) -> Option<SubstitutionContext> {
        let pid = self.target_piece()?;
        let p = self.model.piece(&pid)?;
        if p.drawings.len() < 2 {
            return None;
        }
        let sw = self.model.swatch(&p.swatch)?;
        Some(SubstitutionContext {
            element_id: p.id.clone(),
            element_name: p.name.clone(),
            active_drawing: p.cells[(self.frame - 1) as usize].clone(),
            variants: p
                .drawings
                .iter()
                .map(|(n, prims)| DrawingThumb {
                    name: n.clone(),
                    image: render_thumb(prims, sw),
                })
                .collect(),
        })
    }

    fn tool_properties(&self) -> ToolPropertySchema {
        let stored = self.tool_values.get(&self.tool);
        let controls = tool_schema(&self.tool)
            .into_iter()
            .map(|mut c| {
                if let Some(v) = stored.and_then(|s| s.get(&c.key)) {
                    c.value = v.clone();
                }
                c
            })
            .collect();
        ToolPropertySchema {
            tool: self.tool.clone(),
            controls,
        }
    }

    fn node_properties(&self) -> Option<NodePropertySchema> {
        let m = &self.model;
        let node = self
            .selection
            .selected_nodes
            .first()
            .and_then(|id| m.node(id))
            .or_else(|| {
                let layer = self.selection.selected_layer.as_ref()?;
                m.nodes
                    .iter()
                    .find(|n| n.kind == NodeKind::Peg && n.bind.as_ref() == Some(layer))
                    .or_else(|| {
                        m.nodes
                            .iter()
                            .find(|n| n.kind == NodeKind::Read && n.bind.as_ref() == Some(layer))
                    })
            })?;
        let num = |key: &str, label: &str, min: f64, max: f64, v: f32| PropertyControl {
            key: key.into(),
            label: label.into(),
            kind: ControlKind::Number {
                min,
                max,
                step: 0.5,
            },
            value: PropertyValue::Float(v as f64),
        };
        let sections = match (node.kind, node.bind.as_deref().and_then(|b| m.piece(b))) {
            (NodeKind::Peg, Some(p)) => {
                let v = m.eval_params(p, self.frame);
                vec![PropertySection {
                    id: "transform".into(),
                    title: "Transform".into(),
                    collapsed: false,
                    controls: vec![
                        num("pos_x", "Position X", -500.0, 500.0, v[0]),
                        num("pos_y", "Position Y", -500.0, 500.0, v[1]),
                        PropertyControl {
                            key: "rotation".into(),
                            label: "Rotation".into(),
                            kind: ControlKind::Slider {
                                min: -180.0,
                                max: 180.0,
                                step: 1.0,
                            },
                            value: PropertyValue::Float(v[2] as f64),
                        },
                        num("scale_x", "Scale X", 0.1, 4.0, v[3]),
                        num("scale_y", "Scale Y", 0.1, 4.0, v[4]),
                    ],
                }]
            }
            (NodeKind::Read, Some(p)) => vec![PropertySection {
                id: "appearance".into(),
                title: "Appearance".into(),
                collapsed: false,
                controls: vec![PropertyControl {
                    key: "opacity".into(),
                    label: "Opacity".into(),
                    kind: ControlKind::Slider {
                        min: 0.0,
                        max: 1.0,
                        step: 0.05,
                    },
                    value: PropertyValue::Float(p.opacity as f64),
                }],
            }],
            _ => vec![PropertySection {
                id: "parameters".into(),
                title: "Parameters".into(),
                collapsed: false,
                controls: node
                    .props
                    .iter()
                    .map(|(k, v)| prop_control(node.kind, k, v))
                    .collect(),
            }],
        };
        // la omision es el valor neutro de cada canal
        let defaults = match (node.kind, node.bind.is_some()) {
            (NodeKind::Peg, true) => [("pos_x", 0.0), ("pos_y", 0.0), ("rotation", 0.0), ("scale_x", 1.0), ("scale_y", 1.0)].into_iter().map(|(k, v)| (k.to_string(), PropertyValue::Float(v))).collect(),
            (NodeKind::Read, true) => [("opacity".to_string(), PropertyValue::Float(1.0))].into_iter().collect(),
            _ => Default::default(),
        };
        Some(NodePropertySchema {
            node_id: node.id.clone(),
            title: node.name.clone(),
            sections,
            defaults,
        })
    }

    fn curves(&self) -> CurveState {
        let m = &self.model;
        let channels = m
            .channels
            .iter()
            .map(|(id, c)| CurveChannelInfo {
                id: id.clone(),
                name: format!(
                    "{} / {}",
                    m.piece(&c.piece).map(|p| p.name.as_str()).unwrap_or("?"),
                    c.param
                ),
            })
            .collect();
        let target = self.target_piece();
        let active_id = target
            .and_then(|t| {
                m.channels
                    .iter()
                    .find(|(_, c)| c.piece == t)
                    .map(|(id, _)| id.clone())
            })
            .or_else(|| m.channels.keys().next().cloned());
        let active = active_id.and_then(|id| {
            let c = m.channels.get(&id)?;
            Some(CurveData {
                channel_id: id,
                points: c
                    .keys
                    .iter()
                    .map(|k| CurvePoint {
                        frame: k.frame,
                        value: k.value,
                        interp: k.interp,
                        tangent: tangent_of(&k.handles),
                        handles: k.handles,
                    })
                    .collect(),
            })
        });
        CurveState { channels, active }
    }

    fn controllers(&self) -> Vec<ControllerSpec> {
        let m = &self.model;
        let frame = self.frame;
        let arm = m
            .piece("arm_l")
            .map(|p| m.eval_param(p, "rotation", frame))
            .unwrap_or(0.0);
        let eyes = m
            .piece("eyes")
            .map(|p| (p.base.pos_x / 4.0, p.base.pos_y / 3.0))
            .unwrap_or((0.0, 0.0));
        let glow = m.node("n_glow").map(|n| n.enabled).unwrap_or(false);
        vec![
            ControllerSpec {
                id: "ctl_arm_l".into(),
                path: "Top/Bot_Rig/Left Arm".into(),
                label: "Left arm swing".into(),
                kind: ControllerKind::Slider {
                    min: -90.0,
                    max: 90.0,
                },
                value: PropertyValue::Float(arm as f64),
            },
            ControllerSpec {
                id: "ctl_look".into(),
                path: "Top/Bot_Rig/Face".into(),
                label: "Look direction".into(),
                kind: ControllerKind::Point2D {
                    min: [-1.0, -1.0],
                    max: [1.0, 1.0],
                },
                value: PropertyValue::Point([eyes.0, eyes.1]),
            },
            ControllerSpec {
                id: "ctl_eye_glow".into(),
                path: "Top/Bot_Rig/Face".into(),
                label: "Eye glow".into(),
                kind: ControllerKind::Toggle,
                value: PropertyValue::Bool(glow),
            },
            ControllerSpec {
                id: "ctl_reset_face".into(),
                path: "Top/Bot_Rig/Face".into(),
                label: "Reset face".into(),
                kind: ControllerKind::ActionButton,
                value: PropertyValue::Bool(false),
            },
        ]
    }
}

impl StudioBackend for MockBackend {
    fn snapshot(&self) -> &StudioSnapshot {
        self.snap.as_ref().expect("snapshot built in new()")
    }

    fn dispatch(&mut self, cmd: UiCommand) -> CommandResult {
        let name = cmd.variant_name();
        let r = self.apply(cmd);
        // el pivote movido vale solo mientras siga elegida la misma pieza
        if self.pivote.as_ref().is_some_and(|(id, _)| self.target_piece().as_deref() != Some(id.as_str())) {
            self.pivote = None;
        }
        if let CommandResult::Rejected(reason) = &r {
            self.log(LogLevel::Warning, format!("{name}: {reason}"));
        }
        self.rebuild();
        r
    }

    fn poll_events(&mut self) -> Vec<BackendNotice> {
        std::mem::take(&mut self.notices)
    }
}
