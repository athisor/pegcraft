//! Modelo interno del mock: piezas geometricas, canales animados, paleta y grafo de nodos.
//!
//! Todo lo que cuenta como "escena" vive en [`SceneModel`] y se clona para la pila de deshacer.

use crate::catalog::{default_props, ports};
use pegcraft_ui_contract::*;
use std::collections::BTreeMap;

pub const CANVAS_W: u32 = 320;
pub const CANVAS_H: u32 = 180;
pub const FRAMES: u32 = 24;

pub const PARAMS: [&str; 5] = ["pos_x", "pos_y", "rotation", "scale_x", "scale_y"];

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Shape {
    Rect,
    Ellipse,
}

/// Primitiva geometrica en el espacio local de una pieza.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Prim {
    pub shape: Shape,
    pub center: [f32; 2],
    pub half: [f32; 2],
}

pub fn rect(cx: f32, cy: f32, hx: f32, hy: f32) -> Prim {
    Prim {
        shape: Shape::Rect,
        center: [cx, cy],
        half: [hx, hy],
    }
}
pub fn ellipse(cx: f32, cy: f32, hx: f32, hy: f32) -> Prim {
    Prim {
        shape: Shape::Ellipse,
        center: [cx, cy],
        half: [hx, hy],
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Params {
    pub pos_x: f32,
    pub pos_y: f32,
    pub rotation: f32,
    pub scale_x: f32,
    pub scale_y: f32,
}

impl Params {
    pub fn get(&self, key: &str) -> Option<f32> {
        Some(match key {
            "pos_x" => self.pos_x,
            "pos_y" => self.pos_y,
            "rotation" => self.rotation,
            "scale_x" => self.scale_x,
            "scale_y" => self.scale_y,
            _ => return None,
        })
    }
    pub fn set(&mut self, key: &str, v: f32) -> bool {
        match key {
            "pos_x" => self.pos_x = v,
            "pos_y" => self.pos_y = v,
            "rotation" => self.rotation = v,
            "scale_x" => self.scale_x = v,
            "scale_y" => self.scale_y = v,
            _ => return false,
        }
        true
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Piece {
    pub id: String,
    pub name: String,
    pub parent: Option<String>,
    pub kind: LayerKind,
    /// Dibujos disponibles `(nombre, primitivas)`. Siempre hay al menos uno.
    pub drawings: Vec<(String, Vec<Prim>)>,
    /// Dibujo expuesto en cada fotograma (`FRAMES` entradas).
    pub cells: Vec<String>,
    pub swatch: String,
    pub base: Params,
    pub opacity: f32,
    pub visible: bool,
    pub locked: bool,
}

impl Piece {
    pub fn drawing_at(&self, frame: u32) -> &[Prim] {
        let idx = (frame.clamp(1, FRAMES) - 1) as usize;
        let name = &self.cells[idx];
        self.drawings
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, p)| p.as_slice())
            .unwrap_or(&[])
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Key {
    pub frame: u32,
    pub value: f32,
    pub interp: KeyInterp,
    pub handles: CurveHandles,
}

pub fn default_handles() -> CurveHandles {
    CurveHandles {
        lx: -3.0,
        ly: 0.0,
        rx: 3.0,
        ry: 0.0,
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Channel {
    pub piece: String,
    pub param: String,
    pub keys: Vec<Key>,
}

pub fn channel_id(piece: &str, param: &str) -> String {
    format!("{piece}.{param}")
}

#[derive(Debug, Clone, PartialEq)]
pub struct Node {
    pub id: String,
    pub name: String,
    pub kind: NodeKind,
    pub scope: Vec<String>,
    pub pos: [f32; 2],
    pub enabled: bool,
    /// Pieza que este nodo gobierna (pegs y lecturas).
    pub bind: Option<String>,
    pub props: BTreeMap<String, PropertyValue>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Edge {
    pub src: String,
    pub src_port: usize,
    pub dst: String,
    pub dst_port: usize,
    pub signal: SignalFamily,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Backdrop {
    pub scope: Vec<String>,
    pub spec: BackdropBox,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SceneModel {
    /// Piezas en orden de apilado (la ultima queda delante).
    pub pieces: Vec<Piece>,
    pub channels: BTreeMap<String, Channel>,
    pub swatches: Vec<ColorSwatch>,
    pub nodes: Vec<Node>,
    pub edges: Vec<Edge>,
    pub backdrops: Vec<Backdrop>,
    pub next_id: u32,
}

// ---------------------------------------------------------------- interpolacion

fn bezier_eval(p0: [f32; 2], p1: [f32; 2], p2: [f32; 2], p3: [f32; 2], t: f32) -> [f32; 2] {
    let u = 1.0 - t;
    let (a, b, c, d) = (u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t);
    [
        a * p0[0] + b * p1[0] + c * p2[0] + d * p3[0],
        a * p0[1] + b * p1[1] + c * p2[1] + d * p3[1],
    ]
}

/// Valor de un canal en el fotograma `f`. Antes de la primera clave y despues de la ultima se mantiene el valor extremo.
pub fn eval_keys(keys: &[Key], f: f32) -> Option<f32> {
    let first = keys.first()?;
    let last = keys.last()?;
    if f <= first.frame as f32 {
        return Some(first.value);
    }
    if f >= last.frame as f32 {
        return Some(last.value);
    }
    let i = keys.iter().rposition(|k| (k.frame as f32) <= f)?;
    let (k0, k1) = (&keys[i], &keys[i + 1]);
    let span = (k1.frame - k0.frame) as f32;
    Some(match k0.interp {
        KeyInterp::Hold => k0.value,
        KeyInterp::Linear => {
            let t = (f - k0.frame as f32) / span;
            k0.value + (k1.value - k0.value) * t
        }
        KeyInterp::Bezier => {
            let rx = k0.handles.rx.clamp(0.0, span);
            let lx = k1.handles.lx.clamp(-span, 0.0);
            let p0 = [k0.frame as f32, k0.value];
            let p1 = [k0.frame as f32 + rx, k0.value + k0.handles.ry];
            let p2 = [k1.frame as f32 + lx, k1.value + k1.handles.ly];
            let p3 = [k1.frame as f32, k1.value];
            let (mut lo, mut hi) = (0.0f32, 1.0f32);
            for _ in 0..30 {
                let mid = 0.5 * (lo + hi);
                if bezier_eval(p0, p1, p2, p3, mid)[0] < f {
                    lo = mid;
                } else {
                    hi = mid;
                }
            }
            bezier_eval(p0, p1, p2, p3, 0.5 * (lo + hi))[1]
        }
    })
}

pub fn tangent_of(h: &CurveHandles) -> TangentKind {
    if h.ly == 0.0 && h.ry == 0.0 {
        TangentKind::Flat
    } else if (h.lx + h.rx).abs() < 1e-4 && (h.ly + h.ry).abs() < 1e-4 {
        TangentKind::Smooth
    } else {
        TangentKind::Broken
    }
}

// ---------------------------------------------------------------- matrices 2D

/// Afin `[a, b, c, d, tx, ty]`: `x' = a x + c y + tx`, `y' = b x + d y + ty`.
pub type Mat = [f32; 6];
pub const IDENTITY: Mat = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];

pub fn mat_from_params(p: [f32; 5]) -> Mat {
    let (s, c) = p[2].to_radians().sin_cos();
    [p[3] * c, p[3] * s, -p[4] * s, p[4] * c, p[0], p[1]]
}

pub fn mat_mul(m: &Mat, n: &Mat) -> Mat {
    [
        m[0] * n[0] + m[2] * n[1],
        m[1] * n[0] + m[3] * n[1],
        m[0] * n[2] + m[2] * n[3],
        m[1] * n[2] + m[3] * n[3],
        m[0] * n[4] + m[2] * n[5] + m[4],
        m[1] * n[4] + m[3] * n[5] + m[5],
    ]
}

pub fn mat_apply(m: &Mat, x: f32, y: f32) -> [f32; 2] {
    [m[0] * x + m[2] * y + m[4], m[1] * x + m[3] * y + m[5]]
}

pub fn mat_inverse(m: &Mat) -> Option<Mat> {
    let det = m[0] * m[3] - m[1] * m[2];
    if det.abs() < 1e-9 {
        return None;
    }
    let (a, b, c, d) = (m[3] / det, -m[1] / det, -m[2] / det, m[0] / det);
    Some([a, b, c, d, -(a * m[4] + c * m[5]), -(b * m[4] + d * m[5])])
}

// ---------------------------------------------------------------- operaciones de escena

impl SceneModel {
    pub fn piece(&self, id: &str) -> Option<&Piece> {
        self.pieces.iter().find(|p| p.id == id)
    }
    pub fn piece_mut(&mut self, id: &str) -> Option<&mut Piece> {
        self.pieces.iter_mut().find(|p| p.id == id)
    }
    pub fn node(&self, id: &str) -> Option<&Node> {
        self.nodes.iter().find(|n| n.id == id)
    }
    pub fn node_mut(&mut self, id: &str) -> Option<&mut Node> {
        self.nodes.iter_mut().find(|n| n.id == id)
    }
    pub fn swatch(&self, id: &str) -> Option<&ColorSwatch> {
        self.swatches.iter().find(|s| s.id == id)
    }

    pub fn fresh_id(&mut self, prefix: &str) -> String {
        self.next_id += 1;
        format!("{prefix}_{}", self.next_id)
    }

    /// Valor de un parametro de una pieza en un fotograma (canal animado o valor base).
    pub fn eval_param(&self, piece: &Piece, param: &str, frame: u32) -> f32 {
        if let Some(ch) = self.channels.get(&channel_id(&piece.id, param)) {
            if let Some(v) = eval_keys(&ch.keys, frame as f32) {
                return v;
            }
        }
        piece.base.get(param).unwrap_or(0.0)
    }

    pub fn eval_params(&self, piece: &Piece, frame: u32) -> [f32; 5] {
        let mut out = [0.0; 5];
        for (i, k) in PARAMS.iter().enumerate() {
            out[i] = self.eval_param(piece, k, frame);
        }
        out
    }

    /// Matriz mundo de una pieza (cadena de padres incluida).
    pub fn world_matrix(&self, piece_id: &str, frame: u32) -> Mat {
        let mut chain = Vec::new();
        let mut cur = self.piece(piece_id);
        while let Some(p) = cur {
            chain.push(p);
            cur = p.parent.as_deref().and_then(|id| self.piece(id));
        }
        let mut m = IDENTITY;
        for p in chain.iter().rev() {
            m = mat_mul(&m, &mat_from_params(self.eval_params(p, frame)));
        }
        m
    }

    /// Escribe un parametro. Si el parametro esta animado, crea o actualiza la clave del fotograma actual.
    pub fn set_param(
        &mut self,
        piece_id: &str,
        param: &str,
        value: f32,
        frame: u32,
    ) -> Result<bool, String> {
        let piece = self
            .piece(piece_id)
            .ok_or_else(|| format!("unknown piece {piece_id}"))?;
        if piece.locked {
            return Err(format!("layer {piece_id} is locked"));
        }
        if !PARAMS.contains(&param) {
            return Err(format!("unknown parameter {param}"));
        }
        if matches!(param, "scale_x" | "scale_y") && value.abs() < 0.01 {
            return Err("scale must not be zero".into());
        }
        let cid = channel_id(piece_id, param);
        if let Some(ch) = self.channels.get_mut(&cid) {
            if let Some(k) = ch.keys.iter_mut().find(|k| k.frame == frame) {
                if (k.value - value).abs() < 1e-6 {
                    return Ok(false);
                }
                k.value = value;
            } else {
                let at = ch
                    .keys
                    .iter()
                    .position(|k| k.frame > frame)
                    .unwrap_or(ch.keys.len());
                ch.keys.insert(
                    at,
                    Key {
                        frame,
                        value,
                        interp: KeyInterp::Linear,
                        handles: default_handles(),
                    },
                );
            }
            return Ok(true);
        }
        let piece = self.piece_mut(piece_id).expect("checked");
        if (piece.base.get(param).unwrap_or(0.0) - value).abs() < 1e-6 {
            return Ok(false);
        }
        piece.base.set(param, value);
        Ok(true)
    }

    /// Un parametro con canal animado se considera "animado" para insignias y esquemas.
    pub fn is_animated(&self, piece_id: &str) -> bool {
        self.channels.values().any(|c| c.piece == piece_id)
    }

    /// Cadena de grupos ancestros de un nodo, de la raiz hacia dentro, como nodos `Group`.
    fn group_chain_enabled(&self, scope: &[String]) -> bool {
        for depth in 1..scope.len() {
            let parent_scope = &scope[..depth];
            let name = &scope[depth];
            let group = self
                .nodes
                .iter()
                .find(|n| n.kind == NodeKind::Group && n.scope == parent_scope && &n.name == name);
            if let Some(g) = group {
                if !g.enabled {
                    return false;
                }
            }
        }
        true
    }

    /// Una pieza se dibuja si su capa es visible y su nodo `Read` existe y esta activo (con sus grupos).
    pub fn piece_rendered(&self, piece: &Piece) -> bool {
        if !piece.visible {
            return false;
        }
        match self
            .nodes
            .iter()
            .find(|n| n.kind == NodeKind::Read && n.bind.as_deref() == Some(&piece.id))
        {
            Some(read) => read.enabled && self.group_chain_enabled(&read.scope),
            None => false,
        }
    }

    /// Nodo `Glow` activo (con sus grupos), si existe, y su ganancia.
    pub fn glow_gain(&self) -> Option<f32> {
        let g = self.nodes.iter().find(|n| n.kind == NodeKind::Glow)?;
        if !g.enabled || !self.group_chain_enabled(&g.scope) {
            return None;
        }
        match g.props.get("gain") {
            Some(PropertyValue::Float(f)) => Some(*f as f32),
            _ => Some(0.35),
        }
    }

    pub fn nodes_in_scope<'a>(&'a self, scope: &'a [String]) -> impl Iterator<Item = &'a Node> {
        self.nodes.iter().filter(move |n| n.scope == scope)
    }

    pub fn edge_scope(&self, e: &Edge) -> Option<Vec<String>> {
        self.node(&e.src).map(|n| n.scope.clone())
    }

    /// Hay camino dirigido de `from` a `to` siguiendo los cables.
    pub fn reaches(&self, from: &str, to: &str) -> bool {
        let mut stack = vec![from.to_string()];
        let mut seen: Vec<String> = Vec::new();
        while let Some(cur) = stack.pop() {
            if cur == to {
                return true;
            }
            if seen.contains(&cur) {
                continue;
            }
            seen.push(cur.clone());
            for e in self.edges.iter().filter(|e| e.src == cur) {
                stack.push(e.dst.clone());
            }
        }
        false
    }

    pub fn unique_name(&self, scope: &[String], base: &str) -> String {
        if !self
            .nodes
            .iter()
            .any(|n| n.scope == scope && n.name == base)
        {
            return base.to_string();
        }
        (2..)
            .map(|i| format!("{base}_{i}"))
            .find(|cand| {
                !self
                    .nodes
                    .iter()
                    .any(|n| n.scope == scope && &n.name == cand)
            })
            .expect("infinite iterator")
    }

    pub fn add_node(
        &mut self,
        id: &str,
        name: &str,
        kind: NodeKind,
        scope: &[String],
        pos: [f32; 2],
        bind: Option<&str>,
    ) {
        self.nodes.push(Node {
            id: id.to_string(),
            name: name.to_string(),
            kind,
            scope: scope.to_vec(),
            pos,
            enabled: true,
            bind: bind.map(str::to_string),
            props: default_props(kind),
        });
    }

    pub fn connect(&mut self, src: &str, src_port: usize, dst: &str, dst_port: usize) {
        let kind = self.node(src).map(|n| n.kind).expect("src exists");
        let signal = ports(kind).1[src_port].signal;
        self.edges.push(Edge {
            src: src.to_string(),
            src_port,
            dst: dst.to_string(),
            dst_port,
            signal,
        });
    }

    pub fn group_child_scope(&self, group_id: &str) -> Option<Vec<String>> {
        let g = self.node(group_id)?;
        if g.kind != NodeKind::Group {
            return None;
        }
        let mut s = g.scope.clone();
        s.push(g.name.clone());
        Some(s)
    }
}
