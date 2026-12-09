//! Backend real de la interfaz de estudio sobre un documento `scene_ir`.
//!
//! Abre un documento (formato en `docs/formato/scene-ir.md`), lo rasteriza con el rasterizador compartido de
//! `pegcraft-scene-ir` y lo ofrece como `StudioSnapshot`: el visor muestra la imagen, el grafo de nodos es el arbol de la
//! escena (grupos, formas, imagenes y recortes), y la visibilidad, la opacidad y el desenfoque de cada nodo se editan en vivo
//! (cada cambio vuelve a rasterizar). Lo que el formato no puede expresar (animacion, sustituciones, controladores) llega
//! vacio y los comandos correspondientes se rechazan con un motivo claro.
//!
//! Para un documento `scene_ir` no usa Python ni subprocesos, y no depende de la carpeta desde la que se lance: solo de la
//! ruta del documento. Un `.xstage` se abre con `SceneIrBackend::abrir_xstage`: el horneado lo hace la CLI de Python
//! (`python -m pegcraft hornear`, ver el modulo [`xstage`]) y este backend solo abre lo que esa CLI escribe.

pub mod deshacer;
pub mod estable;
pub mod sesion;
pub mod xstage;

use deshacer::{Cambio, Pila};
use estable::{Estable, Ident};
use xstage::{CarpetaTemporal, Horneado, Horneador};

use pegcraft_scene_ir::{parse, parse_color, parse_en, render, Affine, Fill, Geometry, Node, Paint, Scene};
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
    /// Identidad estable entre fotogramas (ver `aplanar_con`).
    ident: String,
}

/// La edicion tal como se ve en el fotograma actual: indexada por las rutas posicionales de ESE fotograma. Se deriva de la
/// edicion estable de la sesion (`Estable`) cada vez que cambia el documento (`vista`), y lo que se hace con ella se vuelve a
/// pasar a la sesion (`absorber`). `creados` lleva la identidad del grupo padre, igual que en `Estable`.
#[derive(Debug, Clone, Default, PartialEq)]
struct Edicion {
    desactivados: BTreeSet<String>,
    opacidad: BTreeMap<String, f64>,
    desenfoque: BTreeMap<String, f64>,
    posiciones: BTreeMap<String, [f32; 2]>,
    /// Cables cortados entre un nodo y el composite: el nodo deja de componerse, sin perder su interruptor amarillo.
    desconectados: BTreeSet<String>,
    /// Nodos borrados (y recortes borrados, con la clave `<nodo>.cut<k>`).
    borrados: BTreeSet<String>,
    /// Recortes desconectados del composite (clave `<nodo>.cut<k>`).
    recortes_quitados: BTreeSet<String>,
    /// Transformacion acumulada de cada nodo, en el espacio del lienzo (se aplica sobre la original).
    transformaciones: BTreeMap<String, Affine>,
    /// Nodos creados desde la biblioteca: `(grupo padre, plantilla)`, en orden de creacion.
    creados: Vec<(Option<String>, String)>,
    /// Pivote movido por el usuario `(nodos elegidos, punto del lienzo)`. Es estado de edicion: moverlo no es un paso de
    /// deshacer, pero viaja con la pila (deshacer una transformacion devuelve tambien el pivote que tenia). Se descarta en
    /// cuanto la seleccion deja de ser la misma. Sin el, el pivote es el centro de la caja de la seleccion.
    pivote: Option<(Vec<String>, [f32; 2])>,
}

pub struct SceneIrBackend {
    /// El documento tal como se abrio.
    base: Scene,
    /// El documento mas los nodos creados (sobre esto se aplican las demas ediciones).
    escena: Scene,
    infos: Vec<Info>,
    /// La edicion en el fotograma actual (derivada de `est`; ver `Edicion`).
    ed: Edicion,
    /// La edicion de la sesion, con identidad estable: es lo que sobrevive al cambio de fotograma.
    est: Estable,
    /// La pila de deshacer, en memoria y solo mientras el programa esta abierto: pasos diferenciales con inverso y tope por memoria.
    pila: Pila,
    /// Un gesto en curso (borradores sin confirmar): su etiqueta y la edicion de antes del primer borrador. Al confirmar se
    /// convierte en UN paso (`Cambio::entre`).
    pendiente: Option<(String, Estable)>,
    /// La sesion en disco (carpeta, diario, versiones), si la escena se abrio con una.
    sesion: Option<sesion::Sesion>,
    /// Como se abrio la sesion (contenedor, rutas protegidas): para retomar una huerfana despues, si el usuario lo decide.
    opciones_sesion: sesion::OpcionesSesion,
    /// Una sesion que dejo una caida y que el usuario decide si recupera o descarta (mientras tanto no se toca).
    oferta: Option<sesion::Huerfana>,
    /// Por que la escena se abrio sin sesion (ubicacion protegida): lo que la interfaz muestra.
    rechazo_sesion: Option<String>,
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
    /// Si la escena se abrio desde un `.xstage`: de donde y en que fotograma esta horneada.
    horneado: Option<Horneado>,
    /// Cuantas veces se ha rasterizado la escena (solo cuenta las que de verdad llaman al rasterizador).
    rasterizaciones: usize,
    /// La parte de la edicion que decide la imagen (sin posiciones en el grafo ni pivote) con la que se rasterizo `imagen`.
    /// Si no cambia, `reconstruir` no vuelve a rasterizar. `None` = todavia no se rasterizo este documento.
    clave_raster: Option<Edicion>,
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

fn id_de(n: &Node) -> Option<String> {
    match n {
        Node::Group(g) => g.id.clone(),
        Node::Shape(s) => s.id.clone(),
        Node::Image(i) => i.id.clone(),
    }
}

/// Cuantas veces se ha visto cada identidad en el documento: la segunda vez que aparece la misma se le agrega `~n`.
#[derive(Default)]
struct Vistas(BTreeMap<String, usize>);

impl Vistas {
    fn unica(&mut self, base: String) -> String {
        let n = self.0.entry(base.clone()).or_insert(0);
        let r = if *n == 0 { base } else { format!("{base}~{n}") };
        *n += 1;
        r
    }
}

fn aplanar(nodos: &[Node], padre: Option<&str>, prefijo: &str, out: &mut Vec<Info>) {
    aplanar_con(nodos, padre, prefijo, out, &mut Vistas::default(), "", None);
}

/// La identidad de cada nodo: `piece.key` si la trae (hornear con procedencia); si no, su `id`; una forma sin nada propio se
/// identifica con la de su padre, el dibujo expuesto de su pieza (si se conoce) y su indice. Asi lo que se le hace a una pieza
/// sobrevive a que otro fotograma la ponga en otra posicion del arbol, y lo que se le hace a una forma vale donde esta el mismo dibujo.
fn aplanar_con(nodos: &[Node], padre: Option<&str>, prefijo: &str, out: &mut Vec<Info>, vistas: &mut Vistas, ident_padre: &str, dibujo_padre: Option<&str>) {
    for (i, n) in nodos.iter().enumerate() {
        let id = format!("{prefijo}{i}");
        let pieza = n.pieza();
        let dibujo: Option<String> = pieza.and_then(|p| p.extra.as_ref()).and_then(|e| e.get("dibujo")).and_then(|d| d.as_str()).map(String::from).or_else(|| dibujo_padre.map(String::from));
        let ident = match (pieza, id_de(n)) {
            (Some(p), _) => vistas.unica(p.key.clone()),
            (None, Some(propio)) => vistas.unica(propio),
            (None, None) => match dibujo_padre {
                Some(d) => format!("{ident_padre}|{d}/{i}"),
                None => format!("{ident_padre}/{i}"),
            },
        };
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
            ident: ident.clone(),
            id: id.clone(),
        });
        if let Node::Group(g) = n {
            aplanar_con(&g.children, Some(&id), &format!("{id}."), out, vistas, &ident, dibujo.as_deref());
        }
    }
}

const IDENT: Affine = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];

/// `m` aplicada despues de `n` (primero `n`): misma convencion que `matrix(a b c d e f)`.
fn mul(m: &Affine, n: &Affine) -> Affine {
    [
        m[0] * n[0] + m[2] * n[1],
        m[1] * n[0] + m[3] * n[1],
        m[0] * n[2] + m[2] * n[3],
        m[1] * n[2] + m[3] * n[3],
        m[0] * n[4] + m[2] * n[5] + m[4],
        m[1] * n[4] + m[3] * n[5] + m[5],
    ]
}

fn inversa(m: &Affine) -> Option<Affine> {
    let det = m[0] * m[3] - m[1] * m[2];
    if det.abs() < 1e-12 || !det.is_finite() {
        return None;
    }
    let (a, b, c, d) = (m[3] / det, -m[1] / det, -m[2] / det, m[0] / det);
    Some([a, b, c, d, -(a * m[4] + c * m[5]), -(b * m[4] + d * m[5])])
}

fn aplicar(m: &Affine, x: f64, y: f64) -> (f64, f64) {
    (m[0] * x + m[2] * y + m[4], m[1] * x + m[3] * y + m[5])
}

fn transform_de(n: &Node) -> Affine {
    n.comunes().0.unwrap_or(IDENT)
}

fn poner_transform(n: &mut Node, t: Affine) {
    match n {
        Node::Group(g) => g.transform = Some(t),
        Node::Shape(s) => s.transform = Some(t),
        Node::Image(i) => i.transform = Some(t),
    }
}

/// Aplica las ediciones a una copia del arbol. Con `quitar` se omiten los nodos desactivados, desconectados o borrados
/// (la escena que se rasteriza); sin `quitar` quedan todos y las rutas numericas siguen valiendo (medicion de cajas).
/// `padre_orig` es la transformacion acumulada del padre en el documento original.
fn editados(nodos: &[Node], prefijo: &str, ed: &Edicion, quitar: bool, padre_orig: &Affine) -> Vec<Node> {
    let mut v = Vec::new();
    for (i, n) in nodos.iter().enumerate() {
        let id = format!("{prefijo}{i}");
        if quitar && (ed.desactivados.contains(&id) || ed.desconectados.contains(&id) || ed.borrados.contains(&id)) {
            continue;
        }
        let mut n = n.clone();
        let t_orig = transform_de(&n);
        // la transformacion editada vive en el espacio del lienzo: T' = P^-1 . D . P . T (P = acumulada original del padre)
        if let (Some(d), Some(pi)) = (ed.transformaciones.get(&id), inversa(padre_orig)) {
            poner_transform(&mut n, mul(&pi, &mul(d, &mul(padre_orig, &t_orig))));
        }
        let (op, bl) = (ed.opacidad.get(&id).copied(), ed.desenfoque.get(&id).copied());
        let quitados: Vec<usize> = (0..n.comunes().3.len()).filter(|k| ed.recortes_quitados.contains(&format!("{id}.cut{k}")) || ed.borrados.contains(&format!("{id}.cut{k}"))).collect();
        if !quitados.is_empty() {
            let mattes = match &mut n {
                Node::Group(g) => &mut g.mattes,
                Node::Shape(s) => &mut s.mattes,
                Node::Image(im) => &mut im.mattes,
            };
            let mut k = 0;
            mattes.retain(|_| {
                k += 1;
                !quitados.contains(&(k - 1))
            });
        }
        match &mut n {
            Node::Group(g) => {
                g.children = editados(&g.children, &format!("{id}."), ed, quitar, &mul(padre_orig, &t_orig));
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

fn buscar_mut<'a>(nodos: &'a mut [Node], ruta: &str) -> Option<&'a mut Node> {
    let (cabeza, cola) = match ruta.split_once('.') {
        Some((c, r)) => (c, Some(r)),
        None => (ruta, None),
    };
    let n = nodos.get_mut(cabeza.parse::<usize>().ok()?)?;
    match (cola, n) {
        (None, n) => Some(n),
        (Some(r), Node::Group(g)) => buscar_mut(&mut g.children, r),
        _ => None,
    }
}

/// Identidad de una ruta posicional del fotograma actual. Las rutas de la interfaz que cuelgan de un nodo (`n0.cut1`,
/// `n0__composite`, `Top__composite__display`) heredan la identidad de su nodo con el mismo sufijo.
fn ident_de_pos(m: &BTreeMap<String, String>, pos: &str) -> Option<String> {
    if let Some(i) = m.get(pos) {
        return Some(i.clone());
    }
    for sep in [".cut", "__"] {
        if let Some(k) = pos.find(sep) {
            let base = &pos[..k];
            if let Some(i) = m.get(base).cloned().or_else(|| (base == "Top").then(|| "Top".to_string())) {
                return Some(format!("{i}{}", &pos[k..]));
            }
        }
    }
    None
}

/// Lo contrario de `ident_de_pos`: la ruta de esa identidad en el fotograma actual, si la pieza esta en el.
fn pos_de_ident(m: &BTreeMap<String, String>, ident: &str) -> Option<String> {
    if let Some(p) = m.get(ident) {
        return Some(p.clone());
    }
    for (k, _) in ident.match_indices(".cut").chain(ident.match_indices("__")) {
        let base = &ident[..k];
        if let Some(p) = m.get(base).cloned().or_else(|| (base == "Top").then(|| "Top".to_string())) {
            return Some(format!("{p}{}", &ident[k..]));
        }
    }
    None
}

fn sync_conj(antes: &BTreeSet<String>, ahora: &BTreeSet<String>, dest: &mut BTreeSet<Ident>, m_antes: &BTreeMap<String, String>, m: &BTreeMap<String, String>) {
    for x in antes.difference(ahora) {
        if let Some(i) = ident_de_pos(m_antes, x) {
            dest.remove(&i);
        }
    }
    for x in ahora.difference(antes) {
        if let Some(i) = ident_de_pos(m, x) {
            dest.insert(i);
        }
    }
}

fn sync_mapa<V: Clone + PartialEq>(antes: &BTreeMap<String, V>, ahora: &BTreeMap<String, V>, dest: &mut BTreeMap<Ident, V>, m_antes: &BTreeMap<String, String>, m: &BTreeMap<String, String>) {
    for k in antes.keys().filter(|k| !ahora.contains_key(*k)) {
        if let Some(i) = ident_de_pos(m_antes, k) {
            dest.remove(&i);
        }
    }
    for (k, v) in ahora {
        if antes.get(k) != Some(v) {
            if let Some(i) = ident_de_pos(m, k) {
                dest.insert(i, v.clone());
            }
        }
    }
}

/// Ruta numerica ("2.0") a partir del id ("n2.0"): el id de nodo es la ruta con la letra `n`.
fn ruta_de(id: &str) -> &str {
    id.strip_prefix('n').unwrap_or(id)
}

/// Caja `[x0, y0, x1, y1]`.
type Caja = [f64; 4];

fn union_cajas(a: Option<Caja>, b: Caja) -> Option<Caja> {
    Some(match a {
        None => b,
        Some(a) => [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])],
    })
}

/// Caja de los puntos de una ruta SVG con ordenes absolutas (`M L H V C S Q T Z`). `None` si usa ordenes relativas o arcos.
fn caja_de_ruta(d: &str) -> Option<Caja> {
    let mut caja: Option<Caja> = None;
    let mut actual = (0.0, 0.0);
    let mut cmd = ' ';
    let mut nums: Vec<f64> = Vec::new();
    let mut tramos: Vec<(char, Vec<f64>)> = Vec::new();
    let mut buf = String::new();
    let vaciar = |buf: &mut String, nums: &mut Vec<f64>| {
        if !buf.is_empty() {
            if let Ok(v) = buf.parse::<f64>() {
                nums.push(v);
            }
            buf.clear();
        }
    };
    for ch in d.chars() {
        if ch.is_ascii_alphabetic() {
            vaciar(&mut buf, &mut nums);
            if cmd != ' ' {
                tramos.push((cmd, std::mem::take(&mut nums)));
            }
            cmd = ch;
        } else if ch == ',' || ch.is_whitespace() {
            vaciar(&mut buf, &mut nums);
        } else if ch == '-' && !buf.is_empty() && !buf.ends_with('e') {
            vaciar(&mut buf, &mut nums);
            buf.push(ch);
        } else {
            buf.push(ch);
        }
    }
    vaciar(&mut buf, &mut nums);
    if cmd != ' ' {
        tramos.push((cmd, nums));
    }
    let punto = |x: f64, y: f64, caja: &mut Option<Caja>| *caja = union_cajas(*caja, [x, y, x, y]);
    for (c, v) in tramos {
        match c {
            'M' | 'L' | 'T' | 'C' | 'S' | 'Q' => {
                for p in v.chunks_exact(2) {
                    punto(p[0], p[1], &mut caja);
                    actual = (p[0], p[1]);
                }
            }
            'H' => {
                for x in v {
                    actual.0 = x;
                    punto(actual.0, actual.1, &mut caja);
                }
            }
            'V' => {
                for y in v {
                    actual.1 = y;
                    punto(actual.0, actual.1, &mut caja);
                }
            }
            'Z' => {}
            _ => return None,
        }
    }
    caja
}

/// Caja del contenido propio de un nodo, en su espacio local (antes de su transformacion).
fn caja_local(n: &Node) -> Option<Caja> {
    match n {
        Node::Shape(s) => match &s.geometry {
            Geometry::Rect(r) => Some([r.x, r.y, r.x + r.width, r.y + r.height]),
            Geometry::Ellipse(e) => Some([e.cx - e.rx, e.cy - e.ry, e.cx + e.rx, e.cy + e.ry]),
            Geometry::Path(d) => caja_de_ruta(d),
        },
        Node::Image(i) => i.tamano().map(|(w, h)| [0.0, 0.0, w, h]),
        Node::Group(g) => g.children.iter().filter_map(caja_en_padre).fold(None, |a, b| union_cajas(a, b)),
    }
}

fn llevar(m: &Affine, c: Caja) -> Caja {
    let mut r: Option<Caja> = None;
    for (x, y) in [(c[0], c[1]), (c[2], c[1]), (c[2], c[3]), (c[0], c[3])] {
        let (px, py) = aplicar(m, x, y);
        r = union_cajas(r, [px, py, px, py]);
    }
    r.expect("cuatro esquinas")
}

/// Caja de un nodo en el espacio de su padre (con su propia transformacion).
fn caja_en_padre(n: &Node) -> Option<Caja> {
    caja_local(n).map(|c| llevar(&transform_de(n), c))
}

/// Caja en el lienzo del nodo de `ruta` ("2.0"), dentro del arbol dado.
fn caja_en_lienzo(nodos: &[Node], ruta: &str) -> Option<Caja> {
    let mut actual = nodos;
    let mut p = IDENT;
    let mut res = None;
    for parte in ruta.split('.') {
        let n = actual.get(parte.parse::<usize>().ok()?)?;
        res = Some((n, p));
        p = mul(&p, &transform_de(n));
        actual = if let Node::Group(g) = n { &g.children } else { &[] };
    }
    let (n, p) = res?;
    caja_en_padre(n).map(|c| llevar(&p, c))
}

fn a_caja_orientada(c: Caja) -> OrientedBox {
    OrientedBox { center: [((c[0] + c[2]) / 2.0) as f32, ((c[1] + c[3]) / 2.0) as f32], half_size: [((c[2] - c[0]) / 2.0) as f32, ((c[3] - c[1]) / 2.0) as f32], rotation_deg: 0.0 }
}

/// Plantillas de la biblioteca: nombre, nodo `scene_ir` que crean.
const PLANTILLAS: [(&str, &str, NodeKind); 3] = [("rect", "Rectangulo", NodeKind::ColorArt), ("elipse", "Elipse", NodeKind::ColorArt), ("grupo", "Grupo vacio", NodeKind::Group)];

fn nodo_de_plantilla(id: &str, n: usize, ancho: u32, alto: u32) -> Option<Node> {
    let (cx, cy) = (ancho as f64 / 2.0, alto as f64 / 2.0);
    let nombre = PLANTILLAS.iter().find(|p| p.0 == id)?.1;
    let cuerpo = match id {
        "rect" => format!(r##"{{"type":"shape","id":"{nombre} {n}","geometry":{{"rect":{{"x":{},"y":{},"width":120,"height":80}}}},"fill":{{"paint":{{"type":"solid","color":"#c8c8c8"}}}}}}"##, cx - 60.0, cy - 40.0),
        "elipse" => format!(r##"{{"type":"shape","id":"{nombre} {n}","geometry":{{"ellipse":{{"cx":{cx},"cy":{cy},"rx":60,"ry":40}}}},"fill":{{"paint":{{"type":"solid","color":"#c8c8c8"}}}}}}"##),
        _ => format!(r##"{{"type":"group","id":"{nombre} {n}","children":[]}}"##),
    };
    let doc = format!(r##"{{"scene_ir":1,"canvas":{{"width":{ancho},"height":{alto}}},"layers":[{cuerpo}]}}"##);
    parse(&doc).ok()?.layers.into_iter().next()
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

    /// Abre un `.xstage`: hornea `fotograma` con la CLI de Python en una carpeta temporal propia y abre el `scene_ir`.
    /// Cambiar de fotograma (`SetFrame`) vuelve a hornear; las ediciones sin guardar de la escena anterior se descartan.
    pub fn abrir_xstage(xstage: &Path, fotograma: u32, horneador: Horneador) -> Result<Self, String> {
        if !xstage.is_file() {
            return Err(format!("la escena no existe: {}", xstage.display()));
        }
        if fotograma == 0 {
            return Err("el fotograma 0 no existe: se cuenta desde 1".into());
        }
        let total = xstage::contar_fotogramas(xstage);
        if let Some(n) = total.filter(|n| fotograma > *n) {
            return Err(format!("el fotograma {fotograma} esta fuera de 1..{n}: la escena tiene {n} fotogramas"));
        }
        let h = Horneado::nuevo(xstage.to_path_buf(), horneador, CarpetaTemporal::nueva()?, fotograma, total);
        let mut b = hornear_y_abrir(&h.horneador, &h.xstage, fotograma, &h.carpeta_de(fotograma))?;
        b.nombre = xstage.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| "escena".into());
        b.horneado = Some(h);
        b.anotar(LogLevel::Info, format!("Horneado el fotograma {fotograma} de {}", xstage.display()));
        b.reconstruir()?;
        Ok(b)
    }

    /// Como `abrir_xstage`, pero con una sesion en disco (ver [`sesion`]): al lado de la carpeta de la escena, con nuestra
    /// estructura, un diario y «Guardar» como versiones. Las ediciones viven en la sesion y se reaplican al cambiar de
    /// fotograma. El `.xstage` original no se escribe nunca. Si la escena esta bajo una ruta protegida devuelve
    /// `ErrorSesion::Protegida` y no crea nada. Cerrar (soltar el backend) sin guardar borra la sesion; solo una caida deja el
    /// diario (ver [`sesion::huerfanas`]).
    pub fn abrir_xstage_en_sesion(xstage: &Path, fotograma: u32, horneador: Horneador, op: &sesion::OpcionesSesion) -> Result<Self, sesion::ErrorSesion> {
        // la salvaguarda y las validaciones van antes de hornear: una escena protegida no se toca
        if !xstage.is_file() {
            return Err(format!("la escena no existe: {}", xstage.display()).into());
        }
        let total = xstage::contar_fotogramas(xstage);
        let (s, est) = sesion::Sesion::abrir(xstage, total, op)?;
        // si abrir falla, `s` se suelta y su carpeta (vacia) se borra
        let mut b = Self::abrir_xstage(xstage, fotograma, horneador)?;
        for a in &s.avisos {
            b.anotar(LogLevel::Warning, a.clone());
        }
        b.anotar(LogLevel::Info, format!("Sesion: {}", s.carpeta().display()));
        b.est = est;
        b.sesion = Some(s);
        b.reconstruir()?;
        Ok(b)
    }

    /// La carpeta de la sesion, si hay una.
    pub fn carpeta_de_sesion(&self) -> Option<&Path> {
        self.sesion.as_ref().map(|s| s.carpeta())
    }

    /// `true` si la sesion tiene ediciones que ninguna version guardada tiene (siempre `false` sin sesion).
    pub fn sin_guardar(&self) -> bool {
        self.sesion.as_ref().is_some_and(|s| s.sin_guardar(&self.est))
    }

    /// Versiones guardadas en la sesion.
    pub fn versiones_guardadas(&self) -> u32 {
        self.sesion.as_ref().map_or(0, |s| s.versiones())
    }

    /// Espera a que el diario este en disco (pruebas; la interfaz nunca espera).
    pub fn esperar_diario(&self) {
        if let Some(s) = &self.sesion {
            s.esperar_diario();
        }
    }

    /// Suelta el backend como si el programa se hubiera caido: la sesion queda en disco tal cual (solo para pruebas).
    #[doc(hidden)]
    pub fn simular_caida(mut self) {
        if let Some(s) = self.sesion.take() {
            s.abandonar();
        }
    }

    /// `Guardar`: una version en la sesion (nunca en el `.xstage`).
    fn guardar_version(&mut self) -> CommandResult {
        let Some(s) = self.sesion.as_mut() else {
            return CommandResult::Rejected("no hay sesion: la escena no se abrio desde un .xstage con sesion".into());
        };
        if !s.sin_guardar(&self.est) {
            return CommandResult::Unchanged;
        }
        match s.guardar_version(&self.est) {
            Ok(n) => {
                let texto = format!("Guardada la version {n} en {}", s.carpeta().display());
                self.anotar(LogLevel::Info, texto);
                // el snapshot cambia: la sesion ya no tiene cambios sin guardar y hay una version mas
                match self.reconstruir() {
                    Ok(()) => CommandResult::Applied,
                    Err(e) => CommandResult::Rejected(format!("guardado, pero no se pudo refrescar la vista: {e}")),
                }
            }
            Err(e) => CommandResult::Rejected(format!("no se pudo guardar: {e}")),
        }
    }

    /// Si la escena tiene un solo nodo en la raiz y es un grupo (lo que deja el horneado: el grupo de salida), se abre por
    /// dentro: asi las piezas se ven y se eligen sin tener que entrar a mano. `Salir` del grupo vuelve a la raiz.
    fn entrar_en_la_raiz_unica(&mut self) {
        let raiz: Vec<&Info> = self.infos.iter().filter(|i| i.padre.is_none()).collect();
        if let [unico] = raiz.as_slice() {
            if unico.kind == NodeKind::Group && unico.hijos > 0 {
                let (id, nombre) = (unico.id.clone(), unico.nombre.clone());
                self.ambito = vec!["Top".into(), id];
                self.anotar(LogLevel::Info, format!("La escena tiene un solo grupo, «{nombre}»: se abre por dentro para ver sus piezas (Salir vuelve a la raiz)"));
            }
        }
    }

    /// El fotograma que se ve ahora y el pedido (el de la cabeza de reproduccion); `None` si no viene de un `.xstage`.
    pub fn fotogramas(&self) -> Option<(u32, u32)> {
        self.horneado.as_ref().map(|h| (h.cuadro, h.pedido))
    }

    /// El fotograma que se esta horneando en este momento en el hilo de fondo, si lo hay.
    pub fn horneando(&self) -> Option<u32> {
        self.horneado.as_ref().and_then(|h| h.en_curso.as_ref()).map(|e| e.cuadro)
    }

    /// Espera a que termine todo lo que se este horneando (y lo pendiente que quede detras). Para pruebas y scripts; la
    /// interfaz no espera: recoge el resultado en `poll_events`.
    pub fn esperar_horneado(&mut self) {
        loop {
            let (f, r) = match self.horneado.as_ref().and_then(|h| h.en_curso.as_ref()) {
                Some(e) => (e.cuadro, e.rx.recv().unwrap_or_else(|_| Err("el hilo del horneado termino sin responder".into()))),
                None => break,
            };
            self.recibir_horneado(f, r);
        }
        self.refrescar_tiempo();
    }

    /// Pide el fotograma `f`: la cabeza de reproduccion se mueve ya y el horneado va en un hilo aparte (si ya hay uno en
    /// marcha, el pedido queda esperando y gana el ultimo). La imagen anterior sigue en pantalla hasta que llegue la nueva.
    fn pedir_fotograma(&mut self, f: u32) -> CommandResult {
        if f == 0 {
            return CommandResult::Rejected("el fotograma 0 no existe: se cuenta desde 1".into());
        }
        let Some(h) = self.horneado.as_mut() else {
            return CommandResult::Rejected("la escena no viene de un .xstage".into());
        };
        if let Some(n) = h.total.filter(|n| f > *n) {
            return CommandResult::Rejected(format!("el fotograma {f} esta fuera de 1..{n}"));
        }
        if f == h.pedido {
            return CommandResult::Unchanged;
        }
        h.pedido = f;
        h.ultimo = h.ultimo.max(f);
        self.lanzar_pendiente();
        self.refrescar_tiempo();
        CommandResult::Applied
    }

    /// Si hay un fotograma pedido distinto del que se ve y no hay horneado en marcha, lo lanza en un hilo.
    fn lanzar_pendiente(&mut self) {
        let Some(h) = self.horneado.as_mut() else { return };
        if h.en_curso.is_some() || h.pedido == h.cuadro {
            return;
        }
        let f = h.pedido;
        let (horneador, xstage, dir) = (h.horneador.clone(), h.xstage.clone(), h.carpeta_de(f));
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let _ = tx.send(hornear_y_abrir(&horneador, &xstage, f, &dir));
        });
        h.en_curso = Some(xstage::EnCurso { cuadro: f, rx });
    }

    /// Llego (o fallo) el horneado del fotograma `f`: se cambia la escena o se avisa, y se lanza lo que haya quedado pedido.
    fn recibir_horneado(&mut self, f: u32, r: Result<SceneIrBackend, String>) {
        if let Some(h) = self.horneado.as_mut() {
            h.en_curso = None;
        }
        match r {
            Ok(nuevo) => self.aplicar_horneado(f, nuevo),
            Err(e) => {
                if let Some(h) = self.horneado.as_mut() {
                    h.pedido = h.cuadro;
                    h.reproduccion = PlaybackState::Stopped;
                }
                let texto = format!("no se pudo hornear el fotograma {f}: {e}");
                self.anotar(LogLevel::Error, texto.clone());
                self.avisos.push(BackendNotice { level: LogLevel::Error, text: texto });
            }
        }
        self.lanzar_pendiente();
    }

    /// Reemplaza el documento por el fotograma `f` ya horneado, conservando el espacio de trabajo, la herramienta, la vista, la
    /// seleccion y el grupo en que se estaba. Las ediciones NO se descartan: viven en la sesion (`est`, con identidad estable por
    /// pieza) y se reaplican al fotograma nuevo; la pila de deshacer tampoco se vacia.
    fn aplicar_horneado(&mut self, f: u32, mut nuevo: SceneIrBackend) {
        let mut h = self.horneado.take().expect("horneado");
        // seleccion y grupo abierto, por identidad: la ruta posicional de una pieza puede ser otra en el fotograma nuevo
        let m_viejo = self.mapa_ident();
        let sel_nodos: Vec<Option<String>> = self.seleccion.selected_nodes.iter().map(|i| ident_de_pos(&m_viejo, i)).collect();
        let sel_capa: Option<Option<String>> = self.seleccion.selected_layer.as_ref().map(|i| ident_de_pos(&m_viejo, i));
        let ambito: Vec<Option<String>> = self.ambito.iter().skip(1).map(|i| ident_de_pos(&m_viejo, i)).collect();
        h.cuadro = f;
        h.ultimo = h.ultimo.max(f);
        nuevo.horneado = Some(h);
        nuevo.nombre = self.nombre.clone();
        nuevo.espacio = self.espacio.clone();
        nuevo.paneles = std::mem::take(&mut self.paneles);
        nuevo.herramienta = self.herramienta.clone();
        nuevo.ultima_variante = std::mem::take(&mut self.ultima_variante);
        nuevo.vista = self.vista.clone();
        nuevo.log = std::mem::take(&mut self.log);
        nuevo.reloj = self.reloj;
        nuevo.avisos = std::mem::take(&mut self.avisos);
        // la edicion y la pila de deshacer pasan al fotograma nuevo; el documento se arma ya con los nodos creados
        nuevo.est = std::mem::take(&mut self.est);
        nuevo.pila = std::mem::take(&mut self.pila);
        nuevo.pendiente = self.pendiente.take();
        nuevo.sesion = self.sesion.take();
        nuevo.opciones_sesion = std::mem::take(&mut self.opciones_sesion);
        nuevo.oferta = self.oferta.take();
        nuevo.rechazo_sesion = self.rechazo_sesion.take();
        nuevo.armar_documento();
        let inv = nuevo.mapa_pos();
        nuevo.seleccion = self.seleccion.clone();
        nuevo.seleccion.selected_nodes = sel_nodos.iter().flatten().filter_map(|i| pos_de_ident(&inv, i)).collect();
        nuevo.seleccion.selected_layer = sel_capa.and_then(|i| i).and_then(|i| pos_de_ident(&inv, &i));
        let abiertos: Option<Vec<String>> = ambito.iter().map(|i| i.as_ref().and_then(|i| pos_de_ident(&inv, i))).collect();
        if let Some(rutas) = abiertos {
            let mut a = vec!["Top".to_string()];
            a.extend(rutas);
            nuevo.ambito = a;
        }
        nuevo.anotar(LogLevel::Info, format!("Horneado el fotograma {f}"));
        *self = nuevo;
        if let Err(e) = self.reconstruir() {
            let texto = format!("el fotograma {f} horneado no se pudo mostrar: {e}");
            self.anotar(LogLevel::Error, texto.clone());
            self.avisos.push(BackendNotice { level: LogLevel::Error, text: texto });
        }
    }

    /// Un paso del reloj de reproduccion: si toca el siguiente cuadro y no hay nada en marcha, lo pide; al final del rango
    /// vuelve al principio (bucle) o se detiene.
    fn paso_de_reproduccion(&mut self) {
        let Some(h) = self.horneado.as_mut() else { return };
        if h.reproduccion == PlaybackState::Stopped || h.en_curso.is_some() || h.pedido != h.cuadro || h.ultimo_paso.elapsed().as_secs_f32() < 1.0 / h.fps.max(1.0) {
            return;
        }
        h.ultimo_paso = std::time::Instant::now();
        let siguiente = h.pedido + 1;
        let f = if siguiente <= h.rango.1 {
            siguiente
        } else if h.reproduccion == PlaybackState::Looping {
            h.rango.0
        } else {
            h.reproduccion = PlaybackState::Stopped;
            self.anotar(LogLevel::Info, "La reproduccion llego al final del rango".into());
            return;
        };
        self.pedir_fotograma(f);
    }

    /// Recoge lo que haya llegado del hilo de horneado, da el paso de reproduccion que toque y deja el tiempo del snapshot al dia.
    fn avanzar_horneado(&mut self) {
        let llego = match self.horneado.as_ref().and_then(|h| h.en_curso.as_ref()) {
            Some(e) => match e.rx.try_recv() {
                Ok(r) => Some((e.cuadro, r)),
                Err(std::sync::mpsc::TryRecvError::Empty) => None,
                Err(std::sync::mpsc::TryRecvError::Disconnected) => Some((e.cuadro, Err("el hilo del horneado termino sin responder".into()))),
            },
            None => None,
        };
        if let Some((f, r)) = llego {
            self.recibir_horneado(f, r);
        }
        self.paso_de_reproduccion();
        self.refrescar_tiempo();
    }

    /// Inicio, fin, actual, fps y estado de reproduccion que muestra el snapshot.
    fn tiempo(&self) -> (u32, u32, u32, f32, PlaybackState) {
        match &self.horneado {
            Some(h) => (h.rango.0, h.rango.1, h.pedido, h.fps, h.reproduccion),
            None => (1, 1, 1, 24.0, PlaybackState::Stopped),
        }
    }

    /// Texto de la ranura de estado: el aviso de que se esta horneando, o la descripcion de lo que se puede editar.
    fn texto_de_estado(&self) -> String {
        match self.horneando() {
            Some(f) => format!("Horneando el fotograma {f}..."),
            None => "Escena scene_ir: se editan visibilidad, opacidad, desenfoque, posicion en el grafo, transformacion, cables a la composicion y nodos".into(),
        }
    }

    /// Pone al dia lo del tiempo en el snapshot sin tocar nada mas (no se rehace nada de la escena).
    fn refrescar_tiempo(&mut self) {
        let (start, stop, actual, fps, estado) = self.tiempo();
        let m = &mut self.snap.scene_meta;
        (m.start_frame, m.stop_frame, m.current_frame, m.fps, m.playback_state) = (start, stop, actual, fps, estado);
        self.snap.messages.extension_status = self.texto_de_estado();
        if self.snap.messages.log.len() != self.log.len() {
            self.snap.messages.log = self.log.clone();
        }
        let longitud = self.horneado.as_ref().map_or(1, |h| h.fin());
        for capa in &mut self.snap.timeline.layers {
            for e in &mut capa.exposures {
                e.length = longitud;
            }
        }
    }

    /// Carpeta temporal donde se hornea (solo si la escena se abrio desde un `.xstage`).
    pub fn carpeta_temporal(&self) -> Option<&Path> {
        self.horneado.as_ref().map(|h| h.tmp.ruta())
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
            base: escena.clone(),
            escena,
            infos,
            ed: Edicion::default(),
            est: Estable::default(),
            pila: Pila::con_tope(deshacer::tope_del_entorno()),
            pendiente: None,
            sesion: None,
            opciones_sesion: sesion::OpcionesSesion::default(),
            oferta: None,
            rechazo_sesion: None,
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
            horneado: None,
            rasterizaciones: 0,
            clave_raster: None,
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
        e.layers = editados(&self.escena.layers, "n", &self.ed, true, &IDENT);
        e
    }

    /// Rehace el documento de trabajo: el original mas los nodos creados, y su lista aplanada de nodos.
    fn armar_documento(&mut self) {
        let mut esc = self.base.clone();
        let (ancho, alto) = (esc.canvas.width, esc.canvas.height);
        for (k, (padre, plantilla)) in self.est.creados.iter().enumerate() {
            let Some(nodo) = nodo_de_plantilla(plantilla, k + 1, ancho, alto) else { continue };
            // el padre se busca por identidad: si en este fotograma no esta, el nodo creado tampoco (sigue en la sesion)
            let destino: &mut Vec<Node> = match padre {
                None => &mut esc.layers,
                Some(p) => {
                    let mut tmp = Vec::new();
                    aplanar(&esc.layers, None, "n", &mut tmp);
                    let Some(info) = tmp.iter().find(|i| &i.ident == p) else { continue };
                    match buscar_mut(&mut esc.layers, ruta_de(&info.id)) {
                        Some(Node::Group(g)) => &mut g.children,
                        _ => continue,
                    }
                }
            };
            destino.push(nodo);
        }
        let mut infos = Vec::new();
        aplanar(&esc.layers, None, "n", &mut infos);
        self.escena = esc;
        self.infos = infos;
    }

    /// Veces que se llamo al rasterizador desde que se abrio la escena (las pruebas de rendimiento cuentan con esto).
    pub fn rasterizaciones(&self) -> usize {
        self.rasterizaciones
    }

    /// Lo que decide la imagen: la edicion sin lo que solo es de interfaz (donde esta cada tarjeta en el grafo y el pivote).
    fn clave_de_imagen(&self) -> Edicion {
        Edicion { posiciones: BTreeMap::new(), pivote: None, ..self.ed.clone() }
    }

    /// Rasteriza solo si la edicion que decide la imagen cambio desde la ultima vez (o si el documento es nuevo).
    /// Si los pixeles salen iguales se conserva el `Arc` anterior, para que la textura de la interfaz no se vuelva a subir.
    fn rasterizar(&mut self) -> Result<(), String> {
        let clave = self.clave_de_imagen();
        if self.clave_raster.as_ref() == Some(&clave) {
            return Ok(());
        }
        self.rasterizaciones += 1;
        let img = render(&self.escena_efectiva())?;
        let px = sin_premultiplicar(&img.data);
        if self.imagen.width != img.width || self.imagen.height != img.height || self.imagen.pixels[..] != px[..] {
            self.imagen = FrameImage { width: img.width, height: img.height, pixels: Arc::from(px) };
        }
        self.clave_raster = Some(clave);
        Ok(())
    }

    fn hijos_del_ambito(&self) -> Vec<&Info> {
        let actual = if self.ambito.len() > 1 { self.ambito.last().cloned() } else { None };
        self.infos.iter().filter(|i| i.padre == actual && !self.ed.borrados.contains(&i.id)).collect()
    }

    /// Un nodo se compone si no esta apagado, ni desconectado, ni borrado.
    fn compuesto(&self, id: &str) -> bool {
        !(self.ed.desactivados.contains(id) || self.ed.desconectados.contains(id) || self.ed.borrados.contains(id))
    }

    /// Nodos elegidos que se pueden transformar (existen y se componen).
    fn transformables(&self) -> Vec<String> {
        self.seleccion.selected_nodes.iter().filter(|i| self.infos.iter().any(|x| &x.id == *i) && self.compuesto(i)).cloned().collect()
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
        // los recortes van en su propia fila, entre las capas y el composite, para no tapar los puertos de nadie
        let n_recortes: usize = mattes_fila.iter().map(|(_, m)| m.len()).sum();
        let filas_recortes = n_recortes.div_ceil(COLUMNAS);
        let y_recortes = filas as f32 * FILA_H;
        let y_comp = (filas + filas_recortes) as f32 * FILA_H + 40.0;
        let (ent, sal) = puertos(NodeKind::Composite);
        let comp_id = format!("{}__composite", self.ambito.last().cloned().unwrap_or_else(|| "top".into()));
        nodos.push(NodeCard { id: comp_id.clone(), name: "Composite".into(), kind: NodeKind::Composite, signal: SignalFamily::Image, pos: self.ed.posiciones.get(&comp_id).copied().unwrap_or([COL_W * 1.5, y_comp]), enabled: true, thumbnail_open: false, inputs: ent, outputs: sal, group_child_count: None, badge_text: None });
        let (ent, sal) = puertos(NodeKind::Display);
        let disp_id = format!("{comp_id}__display");
        nodos.push(NodeCard { id: disp_id.clone(), name: "Display".into(), kind: NodeKind::Display, signal: SignalFamily::Output, pos: self.ed.posiciones.get(&disp_id).copied().unwrap_or([COL_W * 1.5, y_comp + FILA_H]), enabled: true, thumbnail_open: false, inputs: ent, outputs: sal, group_child_count: None, badge_text: None });
        for i in &hijos {
            if self.ed.desconectados.contains(&i.id) {
                continue;
            }
            aristas.push(EdgeLink { src_node: i.id.clone(), src_port: 0, dst_node: comp_id.clone(), dst_port: 0, signal: SignalFamily::Image, style: EdgeStyle::Solid, active: !self.ed.desactivados.contains(&i.id) });
        }
        // los recortes son nodos cutter propios, unidos al composite con cable punteado
        let mut n_cut = 0usize;
        for (dueno, mattes) in mattes_fila {
            for (k, m) in mattes.iter().enumerate() {
                let cid = format!("{dueno}.cut{k}");
                if self.ed.borrados.contains(&cid) {
                    continue;
                }
                let pos = self.ed.posiciones.get(&cid).copied().unwrap_or([(n_cut % COLUMNAS) as f32 * COL_W, y_recortes + (n_cut / COLUMNAS) as f32 * FILA_H]);
                n_cut += 1;
                let (ent, sal) = puertos(NodeKind::Cutter);
                nodos.push(NodeCard { id: cid.clone(), name: m.clone(), kind: NodeKind::Cutter, signal: SignalFamily::Matte, pos, enabled: true, thumbnail_open: false, inputs: ent, outputs: sal, group_child_count: None, badge_text: None });
                if !self.ed.recortes_quitados.contains(&cid) {
                    aristas.push(EdgeLink { src_node: cid, src_port: 0, dst_node: comp_id.clone(), dst_port: 1, signal: SignalFamily::Matte, style: EdgeStyle::Dashed, active: true });
                }
            }
        }
        aristas.push(EdgeLink { src_node: comp_id, src_port: 0, dst_node: disp_id, dst_port: 0, signal: SignalFamily::Image, style: EdgeStyle::Solid, active: true });
        (nodos, aristas)
    }

    fn reconstruir(&mut self) -> Result<(), String> {
        self.armar_documento();
        // la edicion de este fotograma se deriva de la de la sesion (no al reves): asi sobrevive al cambio de fotograma
        self.ed = self.vista();
        // una seleccion que apunta a un nodo que ya no existe (borrado, o creado y deshecho) se descarta
        let vivo = |b: &Self, id: &str| -> bool {
            if b.ed.borrados.contains(id) {
                return false;
            }
            if id.contains("__") {
                return true;
            }
            let dueno = id.split(".cut").next().unwrap_or(id);
            b.infos.iter().any(|i| i.id == dueno)
        };
        let vivos: Vec<String> = self.seleccion.selected_nodes.iter().filter(|i| vivo(self, i)).cloned().collect();
        if vivos != self.seleccion.selected_nodes {
            self.seleccion.selected_nodes = vivos;
        }
        if self.seleccion.selected_layer.as_ref().is_some_and(|l| !self.infos.iter().any(|i| &i.id == l) || self.ed.borrados.contains(l)) {
            self.seleccion.selected_layer = None;
        }
        // el pivote movido vale solo para la seleccion con la que se movio
        if self.ed.pivote.as_ref().is_some_and(|(ids, _)| *ids != self.transformables()) {
            self.ed.pivote = None;
            self.est.pivote = None;
        }
        self.rasterizar()?;
        let (nodes, edges) = self.tarjetas();
        let esc = &self.escena;
        // capas = nodos de primer nivel; el visor y la linea de tiempo comparten su visibilidad
        let capas: Vec<LayerTrack> = self
            .infos
            .iter()
            .filter(|i| i.padre.is_none() && !self.ed.borrados.contains(&i.id))
            .map(|i| LayerTrack {
                id: i.id.clone(),
                name: i.nombre.clone(),
                kind: if i.kind == NodeKind::Group { LayerKind::Effect } else { LayerKind::Drawing },
                depth: 0,
                expanded: false,
                visible: self.compuesto(&i.id),
                locked: self.bloqueadas.contains(&i.id),
                color_tag: [(90 + (i.indice * 37) % 140) as u8, (120 + (i.indice * 53) % 110) as u8, 160],
                channels: vec![],
                exposures: vec![ExposureSpan { drawing: i.nombre.clone(), start_frame: 1, length: self.horneado.as_ref().map_or(1, |h| h.fin()) }],
            })
            .collect();
        let swatches = colores(&esc.layers);
        let sel = self.seleccion.selected_nodes.first().cloned();
        let ruta_sel = sel.as_deref().map(ruta_de).map(String::from);
        let node_props = ruta_sel.as_deref().and_then(|r| buscar(&esc.layers, r)).zip(sel.clone()).map(|(n, id)| {
            let (_, op0, bl0, _) = n.comunes();
            let op = self.ed.opacidad.get(&id).copied().unwrap_or(op0);
            let bl = self.ed.desenfoque.get(&id).copied().unwrap_or(bl0);
            let nombre = self.infos.iter().find(|i| i.id == id).map(|i| i.nombre.clone()).unwrap_or_else(|| id.clone());
            NodePropertySchema {
                node_id: id,
                title: nombre,
                sections: vec![
                    PropertySection {
                        id: "aspecto".into(),
                        title: "Aspecto".into(),
                        collapsed: false,
                        controls: vec![PropertyControl { key: "opacity".into(), label: "Opacidad".into(), kind: ControlKind::Slider { min: 0.0, max: 1.0, step: 0.01 }, value: PropertyValue::Float(op) }],
                    },
                    PropertySection {
                        id: "avanzado".into(),
                        title: "Avanzado".into(),
                        collapsed: false,
                        controls: vec![PropertyControl { key: "blur".into(), label: "Desenfoque".into(), kind: ControlKind::Number { min: 0.0, max: 512.0, step: 0.5 }, value: PropertyValue::Float(bl) }],
                    },
                ],
                // la omision es lo que dice el documento, no lo editado
                defaults: [("opacity".to_string(), PropertyValue::Float(op0)), ("blur".to_string(), PropertyValue::Float(bl0))].into_iter().collect(),
            }
        });
        let gizmos = {
            // cajas medidas sobre el arbol con todas las ediciones aplicadas (transformaciones incluidas)
            let editada = editados(&esc.layers, "n", &self.ed, false, &IDENT);
            let caja_de_id = |id: &str| caja_en_lienzo(&editada, ruta_de(id));
            let seleccion_caja = self
                .seleccion
                .selected_nodes
                .iter()
                .filter(|id| self.infos.iter().any(|i| &i.id == *id) && self.compuesto(id))
                .filter_map(|id| caja_de_id(id))
                .fold(None, union_cajas);
            let pick_boxes: Vec<PickBox> = self.hijos_del_ambito().iter().filter(|i| self.compuesto(&i.id)).filter_map(|i| caja_de_id(&i.id).map(|c| PickBox { layer_id: i.id.clone(), bounds: a_caja_orientada(c) })).collect();
            let selection_box = seleccion_caja.map(a_caja_orientada);
            let pivot = selection_box.as_ref().map(|b| self.ed.pivote.as_ref().map(|(_, p)| *p).unwrap_or(b.center));
            Gizmos { pivot, selection_box, ik_chain: vec![], pick_boxes }
        };
        let ws = &self.paneles[&self.espacio];
        self.snap = StudioSnapshot {
            scene_meta: {
                let (start_frame, stop_frame, current_frame, fps, playback_state) = self.tiempo();
                SceneMeta { name: self.nombre.clone(), resolution: (esc.canvas.width, esc.canvas.height), fps, start_frame, stop_frame, current_frame, playback_state }
            },
            viewport: ViewportState { frame_image: self.imagen.clone(), view_toggles: self.vista.clone(), gizmos },
            node_graph: NodeGraphState { current_scope: self.ambito.iter().enumerate().map(|(k, a)| if k == 0 { a.clone() } else { self.infos.iter().find(|i| &i.id == a).map(|i| i.nombre.clone()).unwrap_or_else(|| a.clone()) }).collect(), nodes, edges, backdrops: vec![], node_library: NodeLibrary { categories: vec!["Formas".into()], templates: PLANTILLAS.iter().map(|(id, nombre, kind)| NodeTemplate { id: (*id).into(), name: (*nombre).into(), category: "Formas".into(), kind: *kind }).collect() } },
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
            messages: MessageState { log: self.log.clone(), extension_status: self.texto_de_estado() },
            workspaces: WorkspaceState { available: panels::WORKSPACES.iter().map(|s| s.to_string()).collect(), active: self.espacio.clone(), open_panels: ws.clone() },
            undo_state: self.estado_deshacer(),
            session: self.estado_sesion(),
        };
        Ok(())
    }

    /// Lo que el contrato dice de la pila de deshacer.
    fn estado_deshacer(&self) -> UndoState {
        let p = &self.pila;
        UndoState {
            can_undo: p.profundidad_deshacer() > 0,
            can_redo: p.profundidad_rehacer() > 0,
            undo_label: p.etiqueta_deshacer().map(String::from),
            redo_label: p.etiqueta_rehacer().map(String::from),
            undo_depth: p.profundidad_deshacer() as u32,
            redo_depth: p.profundidad_rehacer() as u32,
            memory_bytes: p.bytes() as u64,
            memory_limit: p.tope() as u64,
        }
    }

    /// Lo que el contrato dice de la sesion: solo el nombre de su carpeta (nunca una ruta absoluta).
    fn estado_sesion(&self) -> SessionState {
        let nombre = |c: &Path| c.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        SessionState {
            active: self.sesion.is_some(),
            location: self.sesion.as_ref().map(|s| nombre(s.carpeta())).unwrap_or_default(),
            dirty: self.sin_guardar(),
            version: self.versiones_guardadas(),
            recovery: self.oferta.as_ref().map(|h| RecoveryOffer { location: nombre(&h.carpeta), steps: h.pasos as u32 }),
            rejected: self.rechazo_sesion.clone(),
        }
    }

    /// Cambia el tope de memoria de la pila de deshacer (por omision 64 MB o `PEGCRAFT_DESHACER_MB`).
    pub fn con_tope_de_deshacer(mut self, bytes: usize) -> Self {
        self.pila.poner_tope(bytes);
        self.snap.undo_state = self.estado_deshacer();
        self
    }

    /// Anota por que esta escena se abrio sin sesion (por ejemplo, una ubicacion protegida): la interfaz lo muestra.
    pub fn con_sesion_rechazada(mut self, motivo: String) -> Self {
        self.anotar(LogLevel::Warning, motivo.clone());
        self.rechazo_sesion = Some(motivo);
        self.snap.session = self.estado_sesion();
        self
    }

    /// Ofrece recuperar la sesion `h` que dejo una caida: la interfaz pregunta (`RecoverSession` / `DiscardRecovery`) y mientras
    /// tanto no se toca. `op` son las opciones con que se abrio (para retomarla despues).
    pub fn ofrecer_recuperacion(&mut self, h: sesion::Huerfana, op: sesion::OpcionesSesion) {
        self.anotar(LogLevel::Warning, format!("Una caida anterior dejo {} pasos sin guardar: se puede recuperar o descartar", h.pasos));
        self.oferta = Some(h);
        self.opciones_sesion = op;
        self.snap.session = self.estado_sesion();
    }

    /// Abre un `.xstage` para el estudio: con sesion al lado de la carpeta de la escena. Si una caida dejo una sesion, NO la
    /// retoma sola: la ofrece (`SessionState::recovery`) y la interfaz pregunta. Si la escena esta bajo una ruta protegida no se
    /// crea ninguna sesion ahi ni se escribe nada: la escena se abre para verla y la razon queda en `SessionState::rejected`
    /// (con `op.contenedor` en otra parte si se puede crear una sesion).
    pub fn abrir_estudio(xstage: &Path, fotograma: u32, horneador: Horneador, op: &sesion::OpcionesSesion) -> Result<Self, String> {
        let mut huerfanas = sesion::huerfanas(xstage, op);
        match Self::abrir_xstage_en_sesion(xstage, fotograma, horneador.clone(), op) {
            Ok(mut b) => {
                b.opciones_sesion = op.clone();
                if let Some(h) = huerfanas.pop() {
                    b.ofrecer_recuperacion(h, op.clone());
                }
                Ok(b)
            }
            Err(e @ sesion::ErrorSesion::Protegida(_)) => Ok(Self::abrir_xstage(xstage, fotograma, horneador)?.con_sesion_rechazada(format!("{e}; esta abierta solo para verla: no se guarda nada"))),
            Err(otro) => Err(otro.to_string()),
        }
    }

    /// Retoma la sesion que dejo una caida (la que se ofrece): lo ultimo guardado mas el diario. Reemplaza la sesion nueva, que
    /// debe estar sin cambios.
    fn recuperar_sesion(&mut self) -> CommandResult {
        let Some(h) = self.oferta.clone() else {
            return CommandResult::Rejected("no hay ninguna sesion que recuperar".into());
        };
        if self.sin_guardar() || self.pila.profundidad_deshacer() > 0 {
            return CommandResult::Rejected("esta sesion ya tiene cambios: guarde o descarte antes de recuperar la anterior".into());
        }
        let Some(xstage) = self.horneado.as_ref().map(|h| h.xstage.clone()) else {
            return CommandResult::Rejected("la escena no viene de un .xstage".into());
        };
        let total = xstage::contar_fotogramas(&xstage);
        // la sesion vacia que se abrio por omision se borra sola al soltarla
        self.sesion = None;
        let mut op = self.opciones_sesion.clone();
        op.recuperar = Some(h.carpeta.clone());
        match sesion::Sesion::abrir(&xstage, total, &op) {
            Ok((s, est)) => {
                for a in &s.avisos {
                    self.anotar(LogLevel::Warning, a.clone());
                }
                let texto = format!("Recuperada la sesion {} ({} pasos)", s.carpeta().display(), h.pasos);
                self.anotar(LogLevel::Info, texto);
                self.est = est;
                self.sesion = Some(s);
                self.oferta = None;
                self.pila = Pila::con_tope(self.pila.tope());
                self.pendiente = None;
                self.armar_documento();
                self.cerrar(true)
            }
            Err(e) => {
                // no se pudo retomar: se vuelve a una sesion nueva para no dejar el estudio sin donde guardar
                let mut nueva = self.opciones_sesion.clone();
                nueva.recuperar = None;
                if let Ok((s, est)) = sesion::Sesion::abrir(&xstage, total, &nueva) {
                    self.est = est;
                    self.sesion = Some(s);
                }
                self.oferta = None;
                let _ = self.reconstruir();
                CommandResult::Rejected(format!("no se pudo recuperar la sesion: {e}"))
            }
        }
    }

    /// Borra la sesion que dejo una caida (el usuario eligio descartarla).
    fn descartar_recuperacion(&mut self) -> CommandResult {
        let Some(h) = self.oferta.take() else {
            return CommandResult::Rejected("no hay ninguna sesion que descartar".into());
        };
        let r = match sesion::descartar_huerfana(&h.carpeta) {
            Ok(()) => {
                self.anotar(LogLevel::Info, "Descartada la sesion que dejo una caida".into());
                CommandResult::Applied
            }
            Err(e) => CommandResult::Rejected(format!("no se pudo descartar la sesion: {e}")),
        };
        self.snap.session = self.estado_sesion();
        r
    }

    /// Aplica un cambio de edicion como un paso de deshacer (o como borrador si `commit` es falso).
    fn editar(&mut self, etiqueta: &str, commit: bool, f: impl FnOnce(&mut Edicion)) -> CommandResult {
        let antes = self.ed.clone();
        let antes_est = self.est.clone();
        let m_antes = self.mapa_ident();
        f(&mut self.ed);
        let cambio = self.ed != antes;
        if cambio {
            self.absorber(&antes, &m_antes);
            if commit {
                // un gesto de N borradores y una confirmacion es UN paso: del estado de antes del primero al de ahora
                let base = self.pendiente.take().map(|(_, b)| b).unwrap_or(antes_est);
                self.pila.registrar(etiqueta, Cambio::entre(&base, &self.est));
                self.al_diario(etiqueta);
            } else if self.pendiente.is_none() {
                self.pendiente = Some((etiqueta.to_string(), antes_est));
            }
        } else if commit {
            if let Some((l, b)) = self.pendiente.take() {
                self.al_diario(&l);
                self.pila.registrar(&l, Cambio::entre(&b, &self.est));
            }
        }
        self.cerrar(cambio)
    }

    /// Anexa al diario de la sesion el paso confirmado (los borradores de un arrastre no se escriben hasta el `commit`).
    fn al_diario(&mut self, etiqueta: &str) {
        if let Some(s) = self.sesion.as_mut() {
            s.registrar(etiqueta, &self.est);
        }
    }

    // ------------------------------------------------------------ identidad estable: ruta posicional <-> pieza

    /// Ruta posicional -> identidad de cada nodo del fotograma actual.
    fn mapa_ident(&self) -> BTreeMap<String, String> {
        self.infos.iter().map(|i| (i.id.clone(), i.ident.clone())).collect()
    }

    /// Identidad -> ruta posicional de cada nodo del fotograma actual.
    fn mapa_pos(&self) -> BTreeMap<String, String> {
        self.infos.iter().map(|i| (i.ident.clone(), i.id.clone())).collect()
    }

    /// El fotograma del documento que se ve ahora (1 si no viene de un `.xstage`).
    fn cuadro_actual(&self) -> u32 {
        self.horneado.as_ref().map_or(1, |h| h.cuadro)
    }

    /// Con la herramienta `Animar` activa, mover una pieza pone una llave en este fotograma; sin ella cambia toda la capa.
    fn animar(&self) -> bool {
        matches!(self.herramienta.as_str(), "animate_current" | "animate_range")
    }

    /// La edicion de la sesion vista desde el fotograma actual: lo que no tiene pieza en este fotograma queda guardado, no se pierde.
    fn vista(&self) -> Edicion {
        let inv = self.mapa_pos();
        let f = self.cuadro_actual();
        let est = &self.est;
        let p = |i: &Ident| pos_de_ident(&inv, i);
        let mut e = Edicion {
            desactivados: est.desactivados.iter().filter_map(p).collect(),
            desconectados: est.desconectados.iter().filter_map(p).collect(),
            borrados: est.borrados.iter().filter_map(p).collect(),
            recortes_quitados: est.recortes_quitados.iter().filter_map(p).collect(),
            creados: est.creados.clone(),
            ..Edicion::default()
        };
        for (i, v) in &est.opacidad {
            if let Some(x) = p(i) {
                e.opacidad.insert(x, *v);
            }
        }
        for (i, v) in &est.desenfoque {
            if let Some(x) = p(i) {
                e.desenfoque.insert(x, *v);
            }
        }
        for (i, v) in &est.posiciones {
            if let Some(x) = p(i) {
                e.posiciones.insert(x, *v);
            }
        }
        for i in est.capa.keys().chain(est.llaves.keys()) {
            if let (Some(x), Some(m)) = (p(i), est.transformacion_en(i, f)) {
                e.transformaciones.insert(x, m);
            }
        }
        e.pivote = est.pivote.as_ref().and_then(|(ids, pt)| ids.iter().map(&p).collect::<Option<Vec<String>>>().map(|v| (v, *pt)));
        e
    }

    /// Pasa a la edicion de la sesion lo que `f` cambio en la del fotograma (`antes` = como estaba, con las rutas de `m_antes`).
    fn absorber(&mut self, antes: &Edicion, m_antes: &BTreeMap<String, String>) {
        if self.ed.creados != antes.creados {
            self.est.creados = self.ed.creados.clone();
            self.armar_documento();
        }
        let m = self.mapa_ident();
        let (f, animar) = (self.cuadro_actual(), self.animar());
        let (a, e, est) = (antes, &self.ed, &mut self.est);
        sync_conj(&a.desactivados, &e.desactivados, &mut est.desactivados, m_antes, &m);
        sync_conj(&a.desconectados, &e.desconectados, &mut est.desconectados, m_antes, &m);
        sync_conj(&a.borrados, &e.borrados, &mut est.borrados, m_antes, &m);
        sync_conj(&a.recortes_quitados, &e.recortes_quitados, &mut est.recortes_quitados, m_antes, &m);
        sync_mapa(&a.opacidad, &e.opacidad, &mut est.opacidad, m_antes, &m);
        sync_mapa(&a.desenfoque, &e.desenfoque, &mut est.desenfoque, m_antes, &m);
        sync_mapa(&a.posiciones, &e.posiciones, &mut est.posiciones, m_antes, &m);
        // la transformacion: lo que quedo en pantalla se vuelve llave (Animar) o valor de la capa
        for (k, v) in &e.transformaciones {
            if a.transformaciones.get(k) != Some(v) {
                if let Some(i) = ident_de_pos(&m, k) {
                    est.fijar_transformacion(&i, f, *v, animar);
                }
            }
        }
        for k in a.transformaciones.keys().filter(|k| !e.transformaciones.contains_key(*k)) {
            if let Some(i) = ident_de_pos(m_antes, k) {
                est.fijar_transformacion(&i, f, IDENT, animar);
            }
        }
        if e.pivote != a.pivote {
            est.pivote = e.pivote.as_ref().and_then(|(ids, pt)| ids.iter().map(|i| ident_de_pos(&m, i)).collect::<Option<Vec<String>>>().map(|v| (v, *pt)));
        }
    }

    fn cerrar(&mut self, cambio: bool) -> CommandResult {
        match self.reconstruir() {
            Ok(()) if cambio => CommandResult::Applied,
            Ok(()) => CommandResult::Unchanged,
            Err(e) => CommandResult::Rejected(e),
        }
    }

    /// Cierra un comando que solo movio la vista (zoom, desplazamiento, giro, interruptores): la vista es una transformacion
    /// de lo que ya esta en pantalla, asi que no se rehace nada, solo se copia al snapshot.
    fn vista_cambiada(&mut self, cambio: bool) -> CommandResult {
        self.snap.viewport.view_toggles = self.vista.clone();
        if cambio {
            CommandResult::Applied
        } else {
            CommandResult::Unchanged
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

/// `tabla[a * 256 + c]` = canal `c` premultiplicado por el alfa `a`, sin premultiplicar. Es la misma cuenta, con los mismos
/// flotantes, que `Image::pixel` de `pegcraft-scene-ir` (la prueba compara los dos byte a byte).
fn tabla_sin_premultiplicar() -> &'static [u8] {
    static TABLA: std::sync::OnceLock<Vec<u8>> = std::sync::OnceLock::new();
    TABLA.get_or_init(|| {
        let mut t = vec![0u8; 256 * 256];
        for a in 1..256usize {
            for c in 0..256usize {
                t[a * 256 + c] = ((c as f32 * 255.0 / a as f32).round()).clamp(0.0, 255.0) as u8;
            }
        }
        t
    })
}

/// RGBA premultiplicado (como lo deja el rasterizador) -> RGBA sin premultiplicar, de a un bloque de 4 bytes. Con alfa 0 sale
/// `[0, 0, 0, 0]`.
fn sin_premultiplicar(data: &[u8]) -> Vec<u8> {
    let tabla = tabla_sin_premultiplicar();
    let mut out = vec![0u8; data.len()];
    for (o, p) in out.chunks_exact_mut(4).zip(data.chunks_exact(4)) {
        let a = p[3] as usize;
        if a != 0 {
            let fila = &tabla[a * 256..a * 256 + 256];
            o[0] = fila[p[0] as usize];
            o[1] = fila[p[1] as usize];
            o[2] = fila[p[2] as usize];
            o[3] = p[3];
        }
    }
    out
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

/// Hornea el fotograma `f` en `salida` (o lo reutiliza si ya esta), abre el `scene_ir` y lo deja listo para mostrar: rasterizado
/// y, si la raiz tiene un solo grupo, abierto por dentro. Es lo que corre en el hilo de fondo: toda la parte lenta.
fn hornear_y_abrir(horneador: &Horneador, xstage: &Path, f: u32, salida: &Path) -> Result<SceneIrBackend, String> {
    let ruta = xstage::hornear_cuadro(horneador, xstage, f, salida)?;
    let mut b = SceneIrBackend::abrir(&ruta).map_err(|e| format!("el fotograma {f} horneado no se pudo abrir: {e}"))?;
    b.entrar_en_la_raiz_unica();
    b.reconstruir()?;
    Ok(b)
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
        session: SessionState::default(),
    }
}

impl StudioBackend for SceneIrBackend {
    fn snapshot(&self) -> &StudioSnapshot {
        &self.snap
    }

    fn poll_events(&mut self) -> Vec<BackendNotice> {
        self.avanzar_horneado();
        std::mem::take(&mut self.avisos)
    }

    fn ocupado(&self) -> bool {
        self.horneando().is_some()
    }

    /// «Guardar» solo existe con una sesion (escena abierta desde un `.xstage` con `abrir_xstage_en_sesion`).
    fn supports_custom_action(&self, id: &str) -> bool {
        id == "file.save" && self.sesion.is_some()
    }

    /// Agrupar y los fondos del grafo no tienen equivalente en el documento: `dispatch` los rechaza siempre.
    fn supports_command(&self, variante: &str) -> bool {
        !matches!(variante, "WrapSelectionInGroup" | "CreateBackdropForSelection")
    }

    fn dispatch(&mut self, cmd: UiCommand) -> CommandResult {
        use UiCommand::*;
        let no = |c: &UiCommand, por: &str| CommandResult::Rejected(format!("{} no se admite en una escena scene_ir: {por}", c.variant_name()));
        // lo que se hace con el tiempo de una escena abierta desde un .xstage: la cabeza de reproduccion se mueve al instante y
        // el horneado va en un hilo aparte (ver `pedir_fotograma`)
        let (rango, pedido) = self.horneado.as_ref().map_or(((1, 1), 1), |h| (h.rango, h.pedido));
        match cmd.clone() {
            // el formato no tiene tiempo: un solo cuadro; una escena abierta desde un .xstage se vuelve a hornear por cuadro
            SetFrame(f) if self.horneado.is_some() => self.pedir_fotograma(f),
            SetFrame(1) => CommandResult::Unchanged,
            SetFrame(f) => CommandResult::Rejected(format!("cuadro {f} fuera de rango: la escena tiene un solo cuadro")),
            StepFrame(d) if self.horneado.is_some() => self.pedir_fotograma((pedido as i64 + d as i64).clamp(rango.0 as i64, rango.1 as i64) as u32),
            JumpStart if self.horneado.is_some() => self.pedir_fotograma(rango.0),
            JumpEnd if self.horneado.is_some() => self.pedir_fotograma(rango.1),
            PlayToggle if self.horneado.is_some() => {
                let h = self.horneado.as_mut().expect("horneado");
                if h.reproduccion == PlaybackState::Stopped {
                    h.reproduccion = if h.bucle { PlaybackState::Looping } else { PlaybackState::Playing };
                    h.ultimo_paso = std::time::Instant::now();
                    // reproducir desde el final arranca del principio del rango
                    if pedido >= rango.1 {
                        self.pedir_fotograma(rango.0);
                    }
                } else {
                    h.reproduccion = PlaybackState::Stopped;
                }
                self.refrescar_tiempo();
                CommandResult::Applied
            }
            ToggleLoop if self.horneado.is_some() => {
                let h = self.horneado.as_mut().expect("horneado");
                h.bucle = !h.bucle;
                if h.reproduccion != PlaybackState::Stopped {
                    h.reproduccion = if h.bucle { PlaybackState::Looping } else { PlaybackState::Playing };
                }
                self.refrescar_tiempo();
                CommandResult::Applied
            }
            SetFps(f) if self.horneado.is_some() => {
                if !(1.0..=120.0).contains(&f) {
                    return CommandResult::Rejected(format!("fps {f} fuera de 1..=120"));
                }
                let h = self.horneado.as_mut().expect("horneado");
                let cambio = (h.fps - f).abs() > f32::EPSILON;
                h.fps = f;
                self.refrescar_tiempo();
                if cambio {
                    CommandResult::Applied
                } else {
                    CommandResult::Unchanged
                }
            }
            SetRange(a, b) if self.horneado.is_some() => {
                let fin = self.horneado.as_ref().map_or(1, |h| h.fin());
                if a < 1 || a > b || b > fin {
                    return CommandResult::Rejected(format!("rango {a}..{b} invalido: la escena tiene los fotogramas 1..{fin}"));
                }
                let h = self.horneado.as_mut().expect("horneado");
                let cambio = h.rango != (a, b);
                h.rango = (a, b);
                // el cuadro actual se lleva al rango
                let f = pedido.clamp(a, b);
                if f != pedido {
                    return self.pedir_fotograma(f);
                }
                self.refrescar_tiempo();
                if cambio {
                    CommandResult::Applied
                } else {
                    CommandResult::Unchanged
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
                self.vista_cambiada(cambio)
            }
            ResetViewportView => {
                let cambio = self.vista.zoom != 1.0 || self.vista.pan != [0.0, 0.0] || self.vista.rotation_deg != 0.0;
                self.vista.zoom = 1.0;
                self.vista.pan = [0.0, 0.0];
                self.vista.rotation_deg = 0.0;
                self.vista_cambiada(cambio)
            }
            SetViewTransform { zoom, pan, rotation_deg } => {
                if !(0.05..=64.0).contains(&zoom) {
                    return CommandResult::Rejected(format!("zoom {zoom} fuera de 0.05..=64"));
                }
                let cambio = self.vista.zoom != zoom || self.vista.pan != pan || self.vista.rotation_deg != rotation_deg;
                self.vista.zoom = zoom;
                self.vista.pan = pan;
                self.vista.rotation_deg = rotation_deg;
                self.vista_cambiada(cambio)
            }
            MovePivot { pos, commit: _ } => {
                let ids = self.transformables();
                if ids.is_empty() {
                    return CommandResult::Rejected("no hay nada elegido: no hay pivote que mover".into());
                }
                if self.snap.viewport.gizmos.selection_box.is_none() {
                    return CommandResult::Rejected("la seleccion no tiene caja medible: no hay pivote que mover".into());
                }
                if !pos[0].is_finite() || !pos[1].is_finite() {
                    return CommandResult::Rejected("el pivote necesita un punto finito".into());
                }
                let nuevo = Some((ids, pos));
                let cambio = self.ed.pivote != nuevo;
                let m = self.mapa_ident();
                self.est.pivote = nuevo.as_ref().and_then(|(ids, pt)| ids.iter().map(|i| ident_de_pos(&m, i)).collect::<Option<Vec<String>>>().map(|v| (v, *pt)));
                self.ed.pivote = nuevo;
                self.cerrar(cambio)
            }
            TransformSelectionDraft { dx, dy, d_rot, d_sx, d_sy, anchor, commit } => {
                let ids = self.transformables();
                if ids.is_empty() {
                    return CommandResult::Rejected("no hay nada elegido para transformar".into());
                }
                let Some(centro) = self.snap.viewport.gizmos.selection_box.as_ref().map(|b| b.center) else {
                    return CommandResult::Rejected("la seleccion no tiene caja medible (ruta con ordenes relativas o sin contenido)".into());
                };
                // pivote: el movido por el usuario o el centro de la caja; la escala se ancla en `anchor` si lo hay
                let piv = self.snap.viewport.gizmos.pivot.unwrap_or(centro);
                let (px, py) = (piv[0] as f64, piv[1] as f64);
                let (ax, ay) = anchor.map(|a| (a[0] as f64, a[1] as f64)).unwrap_or((px, py));
                let (fx, fy) = (1.0 + d_sx as f64, 1.0 + d_sy as f64);
                if fx < 0.01 || fy < 0.01 || !fx.is_finite() || !fy.is_finite() {
                    return CommandResult::Rejected(format!("escala {fx:.3} x {fy:.3} fuera de rango"));
                }
                let (s, co) = (d_rot as f64).to_radians().sin_cos();
                let en = |x: f64, y: f64| [1.0, 0.0, 0.0, 1.0, x, y];
                // escala alrededor del ancla, giro alrededor del pivote y luego el desplazamiento
                let escala = mul(&en(ax, ay), &mul(&[fx, 0.0, 0.0, fy, 0.0, 0.0], &en(-ax, -ay)));
                let giro = mul(&en(px, py), &mul(&[co, s, -s, co, 0.0, 0.0], &en(-px, -py)));
                let dinc = mul(&en(dx as f64, dy as f64), &mul(&giro, &escala));
                if dinc.iter().zip(IDENT.iter()).all(|(a, b)| (a - b).abs() < 1e-12) {
                    return self.editar("Transformar", commit, |_| {});
                }
                // el pivote movido va pegado a la pieza: sigue a la transformacion
                let sigue = self.ed.pivote.as_ref().map(|(_, p)| {
                    let (x, y) = (p[0] as f64, p[1] as f64);
                    [(dinc[0] * x + dinc[2] * y + dinc[4]) as f32, (dinc[1] * x + dinc[3] * y + dinc[5]) as f32]
                });
                self.editar("Transformar", commit, |e| {
                    for id in &ids {
                        let antes = e.transformaciones.get(id).copied().unwrap_or(IDENT);
                        e.transformaciones.insert(id.clone(), mul(&dinc, &antes));
                    }
                    if let (Some((_, p)), Some(n)) = (e.pivote.as_mut(), sigue) {
                        *p = n;
                    }
                })
            }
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
                if let Some(id) = &l {
                    if !self.infos.iter().any(|i| &i.id == id) || !self.en_ambito(id) || self.ed.borrados.contains(id) {
                        return CommandResult::Rejected(format!("la capa {id} no esta en el ambito visible"));
                    }
                }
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
            CreateNode { template_id, pos } => {
                let (ancho, alto) = (self.base.canvas.width, self.base.canvas.height);
                if nodo_de_plantilla(&template_id, 1, ancho, alto).is_none() {
                    return CommandResult::Rejected(format!("plantilla desconocida: {template_id}"));
                }
                let padre = if self.ambito.len() > 1 { self.ambito.last().cloned() } else { None };
                let n = self.infos.iter().filter(|i| i.padre == padre).count();
                let id = match &padre {
                    Some(p) => format!("{p}.{n}"),
                    None => format!("n{n}"),
                };
                self.seleccion.selected_nodes = vec![id.clone()];
                self.seleccion.selected_layer = if padre.is_none() { Some(id.clone()) } else { None };
                // el padre se guarda por identidad, no por ruta: la ruta cambia de un fotograma a otro
                let padre = padre.and_then(|p| ident_de_pos(&self.mapa_ident(), &p));
                self.editar("Crear nodo", true, |e| {
                    e.creados.push((padre, template_id));
                    e.posiciones.insert(id, pos);
                })
            }
            DeleteSelectedNodes => {
                let ids: Vec<String> = self.seleccion.selected_nodes.clone();
                if ids.is_empty() {
                    return CommandResult::Rejected("no hay nodos elegidos".into());
                }
                let borrables: Vec<String> = ids.iter().filter(|i| !i.contains("__")).cloned().collect();
                if borrables.is_empty() {
                    return CommandResult::Rejected("Composite y Display son la salida del grafo y no se borran".into());
                }
                self.editar("Borrar nodos", true, |e| {
                    for id in borrables {
                        e.borrados.insert(id);
                    }
                })
            }
            ConnectPorts { src_node, src_port, dst_node, dst_port } => {
                let comp = dst_node.ends_with("__composite") && !dst_node.ends_with("__display") && self.en_ambito(&dst_node);
                let es_capa = self.infos.iter().any(|i| i.id == src_node) && self.en_ambito(&src_node);
                if comp && es_capa && src_port == 0 && dst_port == 0 {
                    if !self.ed.desconectados.contains(&src_node) {
                        return CommandResult::Unchanged;
                    }
                    return self.editar("Conectar capa", true, |e| {
                        e.desconectados.remove(&src_node);
                    });
                }
                if comp && src_node.contains(".cut") && src_port == 0 && dst_port == 1 && self.en_ambito(&src_node) {
                    if !self.ed.recortes_quitados.contains(&src_node) {
                        return CommandResult::Unchanged;
                    }
                    return self.editar("Conectar recorte", true, |e| {
                        e.recortes_quitados.remove(&src_node);
                    });
                }
                CommandResult::Rejected("scene_ir solo expresa dos cables: capa -> entrada 'capas' del composite y recorte -> entrada 'recortes'".into())
            }
            DisconnectEdge(i) => {
                let Some(e) = self.snap.node_graph.edges.get(i).cloned() else {
                    return CommandResult::Rejected(format!("el cable {i} no existe"));
                };
                if e.dst_node.ends_with("__display") {
                    return CommandResult::Rejected("la salida hacia Display no se corta".into());
                }
                if e.dst_port == 1 && e.src_node.contains(".cut") {
                    return self.editar("Desconectar recorte", true, |ed| {
                        ed.recortes_quitados.insert(e.src_node.clone());
                    });
                }
                if e.dst_port == 0 && self.infos.iter().any(|x| x.id == e.src_node) {
                    return self.editar("Desconectar capa", true, |ed| {
                        ed.desconectados.insert(e.src_node.clone());
                    });
                }
                CommandResult::Rejected("ese cable no se puede cortar en una escena scene_ir".into())
            }
            SelectLayers(_) => no(&cmd, "la seleccion de varias capas desde la camara no esta soportada; use la vista de nodos (Mayus+clic)"),
            WrapSelectionInGroup | CreateBackdropForSelection => no(&cmd, "agrupar y los fondos del grafo no tienen equivalente en el documento"),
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
                    "pos_x" | "pos_y" | "rotation" | "scale_x" | "scale_y" => CommandResult::Rejected(format!("{key}: el formato guarda una matriz por capa, no posicion, giro y escala por separado; se transforma con la caja del visor")),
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
            Undo => {
                // un gesto a medias (borradores sin confirmar) se cancela primero: vuelve a como estaba antes de empezarlo
                if let Some((l, base)) = self.pendiente.take() {
                    self.est = base;
                    self.al_diario(&format!("Cancelar {l}"));
                    return self.cerrar(true);
                }
                match self.pila.deshacer(&mut self.est) {
                    Some(l) => {
                        self.al_diario(&format!("Deshacer {l}"));
                        self.cerrar(true)
                    }
                    None => CommandResult::Unchanged,
                }
            }
            Redo => match self.pila.rehacer(&mut self.est) {
                Some(l) => {
                    self.al_diario(&format!("Rehacer {l}"));
                    self.cerrar(true)
                }
                None => CommandResult::Unchanged,
            },
            RecoverSession => self.recuperar_sesion(),
            DiscardRecovery => self.descartar_recuperacion(),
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
            CustomAction(id) if id == "file.save" => self.guardar_version(),
            CustomAction(id) => CommandResult::Rejected(format!("accion desconocida: {id}")),
        }
    }
}
