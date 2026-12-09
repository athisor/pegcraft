//! Operaciones del grafo de nodos sobre [`SceneModel`]. Cada una valida antes de mutar.

use crate::catalog::*;
use crate::model::*;
use pegcraft_ui_contract::*;

fn in_scope<'a>(m: &'a SceneModel, scope: &[String], id: &str) -> Result<&'a Node, String> {
    match m.node(id) {
        Some(n) if n.scope == scope => Ok(n),
        Some(_) => Err(format!("node {id} is not in the visible scope")),
        None => Err(format!("unknown node {id}")),
    }
}

pub fn create_node(
    m: &mut SceneModel,
    scope: &[String],
    template_id: &str,
    pos: [f32; 2],
) -> Result<String, String> {
    let kind =
        kind_from_template(template_id).ok_or_else(|| format!("unknown template {template_id}"))?;
    let name = m.unique_name(scope, &kind_title(kind).replace(' ', "_"));
    let id = m.fresh_id("n");
    m.add_node(&id, &name, kind, scope, pos, None);
    Ok(id)
}

/// Borra nodos (y todo lo que contengan los grupos borrados) con sus cables.
pub fn delete_nodes(m: &mut SceneModel, scope: &[String], ids: &[String]) -> Result<bool, String> {
    if ids.is_empty() {
        return Err("empty selection".into());
    }
    for id in ids {
        in_scope(m, scope, id)?;
    }
    let mut doomed: Vec<String> = ids.to_vec();
    for id in ids {
        if let Some(child) = m.group_child_scope(id) {
            doomed.extend(
                m.nodes
                    .iter()
                    .filter(|n| n.scope.starts_with(&child))
                    .map(|n| n.id.clone()),
            );
            m.backdrops.retain(|b| !b.scope.starts_with(&child));
        }
    }
    m.nodes.retain(|n| !doomed.contains(&n.id));
    m.edges
        .retain(|e| !doomed.contains(&e.src) && !doomed.contains(&e.dst));
    Ok(true)
}

fn signals_compatible(src: SignalFamily, dst: SignalFamily) -> bool {
    src == dst
        || src == SignalFamily::Mixed
        || dst == SignalFamily::Mixed
        || (src == SignalFamily::Image && dst == SignalFamily::Matte)
}

pub fn connect_ports(
    m: &mut SceneModel,
    scope: &[String],
    src: &str,
    src_port: usize,
    dst: &str,
    dst_port: usize,
) -> Result<bool, String> {
    let s = in_scope(m, scope, src)?.kind;
    let d = in_scope(m, scope, dst)?.kind;
    if src == dst {
        return Err("a node cannot connect to itself".into());
    }
    let (_, outs) = ports(s);
    let (ins, _) = ports(d);
    let out = outs
        .get(src_port)
        .ok_or_else(|| format!("{src} has no output port {src_port}"))?;
    let inp = ins
        .get(dst_port)
        .ok_or_else(|| format!("{dst} has no input port {dst_port}"))?;
    if !signals_compatible(out.signal, inp.signal) {
        return Err(format!(
            "{:?} output cannot feed a {:?} input",
            out.signal, inp.signal
        ));
    }
    if m.edges
        .iter()
        .any(|e| e.src == src && e.src_port == src_port && e.dst == dst && e.dst_port == dst_port)
    {
        return Err("those ports are already connected".into());
    }
    if !inp.multi
        && m.edges
            .iter()
            .any(|e| e.dst == dst && e.dst_port == dst_port)
    {
        return Err(format!("input port {} of {dst} is already taken", inp.name));
    }
    if m.reaches(dst, src) {
        return Err("the connection would create a cycle".into());
    }
    m.connect(src, src_port, dst, dst_port);
    Ok(true)
}

/// Quita el cable `index` de la lista visible en `scope`.
pub fn disconnect_edge(m: &mut SceneModel, scope: &[String], index: usize) -> Result<bool, String> {
    let global: Vec<usize> = (0..m.edges.len())
        .filter(|&i| m.edge_scope(&m.edges[i]).as_deref() == Some(scope))
        .collect();
    let g = *global
        .get(index)
        .ok_or_else(|| format!("no edge at index {index}"))?;
    m.edges.remove(g);
    Ok(true)
}

/// Mueve los nodos elegidos a un grupo nuevo. Los cables que cruzan la frontera pasan por puertos multiples.
pub fn wrap_in_group(
    m: &mut SceneModel,
    scope: &[String],
    ids: &[String],
) -> Result<String, String> {
    let mut sel: Vec<String> = Vec::new();
    for id in ids {
        let n = in_scope(m, scope, id)?;
        if !matches!(n.kind, NodeKind::MultiPortIn | NodeKind::MultiPortOut) {
            sel.push(id.clone());
        }
    }
    if sel.is_empty() {
        return Err("nothing to group".into());
    }
    let positions: Vec<[f32; 2]> = sel
        .iter()
        .filter_map(|id| m.node(id))
        .map(|n| n.pos)
        .collect();
    let mean = [
        positions.iter().map(|p| p[0]).sum::<f32>() / positions.len() as f32,
        positions.iter().map(|p| p[1]).sum::<f32>() / positions.len() as f32,
    ];
    let min = [
        positions.iter().map(|p| p[0]).fold(f32::MAX, f32::min),
        positions.iter().map(|p| p[1]).fold(f32::MAX, f32::min),
    ];

    let gname = m.unique_name(scope, "Group");
    let gid = m.fresh_id("n");
    m.add_node(&gid, &gname, NodeKind::Group, scope, mean, None);
    let mut child = scope.to_vec();
    child.push(gname);

    let crossing_in: Vec<Edge> = m
        .edges
        .iter()
        .filter(|e| {
            sel.contains(&e.dst)
                && !sel.contains(&e.src)
                && m.edge_scope(e).as_deref() == Some(scope)
        })
        .cloned()
        .collect();
    let crossing_out: Vec<Edge> = m
        .edges
        .iter()
        .filter(|e| {
            sel.contains(&e.src)
                && !sel.contains(&e.dst)
                && m.edge_scope(e).as_deref() == Some(scope)
        })
        .cloned()
        .collect();
    m.edges
        .retain(|e| !crossing_in.contains(e) && !crossing_out.contains(e));

    // Reescribe el ambito de los nodos movidos y de lo que contengan.
    let old_prefixes: Vec<(Vec<String>, String)> = sel
        .iter()
        .filter_map(|id| m.node(id))
        .map(|n| (n.scope.clone(), n.name.clone()))
        .collect();
    for n in m.nodes.iter_mut() {
        if sel.contains(&n.id) {
            n.scope = child.clone();
        } else {
            for (sc, name) in &old_prefixes {
                let mut inner = sc.clone();
                inner.push(name.clone());
                if n.scope.starts_with(&inner) {
                    let mut ns = child.clone();
                    ns.extend_from_slice(&n.scope[sc.len()..]);
                    n.scope = ns;
                    break;
                }
            }
        }
    }

    if !crossing_in.is_empty() {
        let mpi = m.fresh_id("n");
        m.add_node(
            &mpi,
            "Group_In",
            NodeKind::MultiPortIn,
            &child,
            [min[0], min[1] - 100.0],
            None,
        );
        let mut fed: Vec<(String, usize)> = Vec::new();
        for e in &crossing_in {
            if !fed.contains(&(e.src.clone(), e.src_port)) {
                m.edges.push(Edge {
                    src: e.src.clone(),
                    src_port: e.src_port,
                    dst: gid.clone(),
                    dst_port: 0,
                    signal: e.signal,
                });
                fed.push((e.src.clone(), e.src_port));
            }
            m.edges.push(Edge {
                src: mpi.clone(),
                src_port: 0,
                dst: e.dst.clone(),
                dst_port: e.dst_port,
                signal: e.signal,
            });
        }
    }
    if !crossing_out.is_empty() {
        let mpo = m.fresh_id("n");
        m.add_node(
            &mpo,
            "Group_Out",
            NodeKind::MultiPortOut,
            &child,
            [min[0], min[1] + 400.0],
            None,
        );
        let mut fed: Vec<(String, usize)> = Vec::new();
        for e in &crossing_out {
            m.edges.push(Edge {
                src: e.src.clone(),
                src_port: e.src_port,
                dst: mpo.clone(),
                dst_port: 0,
                signal: e.signal,
            });
            if !fed.contains(&(e.dst.clone(), e.dst_port)) {
                m.edges.push(Edge {
                    src: gid.clone(),
                    src_port: 0,
                    dst: e.dst.clone(),
                    dst_port: e.dst_port,
                    signal: e.signal,
                });
                fed.push((e.dst.clone(), e.dst_port));
            }
        }
    }
    Ok(gid)
}

pub fn backdrop_for(m: &mut SceneModel, scope: &[String], ids: &[String]) -> Result<bool, String> {
    if ids.is_empty() {
        return Err("empty selection".into());
    }
    let mut min = [f32::MAX; 2];
    let mut max = [f32::MIN; 2];
    for id in ids {
        let n = in_scope(m, scope, id)?;
        min = [min[0].min(n.pos[0]), min[1].min(n.pos[1])];
        max = [max[0].max(n.pos[0] + NODE_W), max[1].max(n.pos[1] + NODE_H)];
    }
    let palette: [[u8; 4]; 4] = [
        [90, 140, 200, 70],
        [200, 120, 90, 70],
        [120, 190, 120, 70],
        [190, 150, 210, 70],
    ];
    let color = palette[m.backdrops.len() % palette.len()];
    let id = m.fresh_id("bd");
    let title = format!("Backdrop {}", m.backdrops.len() + 1);
    m.backdrops.push(Backdrop {
        scope: scope.to_vec(),
        spec: BackdropBox {
            id,
            title,
            color_rgba: color,
            rect: [
                min[0] - 20.0,
                min[1] - 40.0,
                max[0] - min[0] + 40.0,
                max[1] - min[1] + 60.0,
            ],
        },
    });
    Ok(true)
}

pub fn move_nodes(
    m: &mut SceneModel,
    scope: &[String],
    moves: &[(String, [f32; 2])],
) -> Result<bool, String> {
    for (id, _) in moves {
        in_scope(m, scope, id)?;
    }
    let mut changed = false;
    for (id, pos) in moves {
        let n = m.node_mut(id).expect("checked");
        if n.pos != *pos {
            n.pos = *pos;
            changed = true;
        }
    }
    Ok(changed)
}

pub fn toggle_enabled(
    m: &mut SceneModel,
    scope: &[String],
    ids: &[String],
) -> Result<bool, String> {
    for id in ids {
        in_scope(m, scope, id)?;
    }
    for id in ids {
        let n = m.node_mut(id).expect("checked");
        n.enabled = !n.enabled;
    }
    Ok(!ids.is_empty())
}
