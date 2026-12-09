//! La capa de edicion de la sesion, con identidad estable entre fotogramas.
//!
//! La edicion que se ve en pantalla (`Edicion`, en `lib.rs`) esta indexada por la ruta posicional del nodo en el fotograma
//! horneado ("n0.1.0"), y esa ruta no es estable: si una celda queda vacia en otro fotograma, las piezas siguientes cambian de
//! posicion (medido en `docs/informes/guardado-g0-g3.md`). Lo que sobrevive entre fotogramas se guarda aqui, con la identidad
//! de la pieza (`piece.key`) o, en una forma suelta, la de su pieza mas su dibujo expuesto y su indice. Es lo que se escribe a
//! la sesion en disco (un archivo por instancia) y lo que guarda la pila de deshacer.
//!
//! Alcance de cada clase de edicion (decisiones del dueño, 02-12-2026):
//! - transformacion de una pieza: con `Animar` activo es una llave en el fotograma actual (entre llaves se interpola; antes de
//!   la primera y despues de la ultima vale la mas cercana); sin `Animar` cambia el valor de toda la capa;
//! - el resto (visibilidad, opacidad, desenfoque, cables, borrado, posicion en el grafo) vale para toda la capa;
//! - una forma suelta se identifica con su dibujo: lo que se le haga vale en todos los fotogramas donde ese dibujo esta expuesto.

use crate::{inversa, mul, IDENT};
use pegcraft_scene_ir::Affine;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// Identidad estable de un nodo entre fotogramas (ver `Info::ident` en `lib.rs`).
pub type Ident = String;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Estable {
    pub desactivados: BTreeSet<Ident>,
    pub opacidad: BTreeMap<Ident, f64>,
    pub desenfoque: BTreeMap<Ident, f64>,
    pub posiciones: BTreeMap<Ident, [f32; 2]>,
    pub desconectados: BTreeSet<Ident>,
    pub borrados: BTreeSet<Ident>,
    pub recortes_quitados: BTreeSet<Ident>,
    /// Transformacion de toda la capa (edicion sin `Animar`), en el espacio del lienzo.
    pub capa: BTreeMap<Ident, Affine>,
    /// Llaves de transformacion por fotograma (edicion con `Animar`), en el espacio del lienzo.
    pub llaves: BTreeMap<Ident, BTreeMap<u32, Affine>>,
    /// Nodos creados desde la biblioteca: `(identidad del grupo padre, plantilla)`, en orden de creacion.
    pub creados: Vec<(Option<Ident>, String)>,
    pub pivote: Option<(Vec<Ident>, [f32; 2])>,
}

/// Todo lo que la sesion sabe de UNA instancia (es el contenido de su archivo `anim/<instancia>.anim.json`).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Registro {
    #[serde(skip_serializing_if = "es_falso")]
    pub desactivado: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub opacidad: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub desenfoque: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub posicion: Option<[f32; 2]>,
    #[serde(skip_serializing_if = "es_falso")]
    pub desconectado: bool,
    #[serde(skip_serializing_if = "es_falso")]
    pub borrado: bool,
    #[serde(skip_serializing_if = "es_falso")]
    pub recorte_quitado: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub capa: Option<Affine>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub llaves: BTreeMap<u32, Affine>,
}

fn es_falso(b: &bool) -> bool {
    !*b
}

/// Lo que no es de una instancia: los nodos creados y el pivote (el contenido de `scene.json` de la sesion).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Global {
    pub creados: Vec<(Option<Ident>, String)>,
    pub pivote: Option<(Vec<Ident>, [f32; 2])>,
}

/// Interpolacion lineal componente a componente entre las dos llaves que rodean a `f`; fuera de ellas, la mas cercana.
pub fn interpola(llaves: &BTreeMap<u32, Affine>, f: u32) -> Option<Affine> {
    if let Some(m) = llaves.get(&f) {
        return Some(*m);
    }
    let antes = llaves.range(..f).next_back();
    let despues = llaves.range(f..).next();
    match (antes, despues) {
        (Some((fa, a)), Some((fb, b))) => {
            let t = (f - fa) as f64 / (fb - fa) as f64;
            let mut m = [0.0; 6];
            for k in 0..6 {
                m[k] = a[k] + (b[k] - a[k]) * t;
            }
            Some(m)
        }
        (Some((_, a)), None) => Some(*a),
        (None, Some((_, b))) => Some(*b),
        (None, None) => None,
    }
}

fn casi_identidad(m: &Affine) -> bool {
    m.iter().zip(IDENT.iter()).all(|(a, b)| (a - b).abs() < 1e-9)
}

impl Estable {
    /// La transformacion que lleva `ident` en el fotograma `f`: (llaves evaluadas) . (capa). `None` si no tiene ninguna.
    pub fn transformacion_en(&self, ident: &str, f: u32) -> Option<Affine> {
        let llave = self.llaves.get(ident).and_then(|l| interpola(l, f));
        let capa = self.capa.get(ident).copied();
        match (llave, capa) {
            (None, None) => None,
            (Some(k), None) => Some(k),
            (None, Some(c)) => Some(c),
            (Some(k), Some(c)) => Some(mul(&k, &c)),
        }
    }

    /// Fija la transformacion EFECTIVA de `ident` en el fotograma `f` (lo que quedo en pantalla tras un gesto): con `animar`, como
    /// llave en `f` (la capa no cambia); sin `animar`, como valor de toda la capa (las llaves no cambian).
    pub fn fijar_transformacion(&mut self, ident: &str, f: u32, efectiva: Affine, animar: bool) {
        let llave = self.llaves.get(ident).and_then(|l| interpola(l, f)).unwrap_or(IDENT);
        let capa = self.capa.get(ident).copied().unwrap_or(IDENT);
        if animar {
            // efectiva = llave . capa  =>  llave = efectiva . capa^-1
            let nueva = inversa(&capa).map_or(efectiva, |ci| mul(&efectiva, &ci));
            let l = self.llaves.entry(ident.to_string()).or_default();
            l.insert(f, nueva);
        } else {
            // efectiva = llave . capa  =>  capa = llave^-1 . efectiva
            let nueva = inversa(&llave).map_or(efectiva, |li| mul(&li, &efectiva));
            if casi_identidad(&nueva) {
                self.capa.remove(ident);
            } else {
                self.capa.insert(ident.to_string(), nueva);
            }
        }
    }

    /// Los registros por instancia (solo las que tienen algo).
    pub fn registros(&self) -> BTreeMap<Ident, Registro> {
        let mut r: BTreeMap<Ident, Registro> = BTreeMap::new();
        for i in &self.desactivados {
            r.entry(i.clone()).or_default().desactivado = true;
        }
        for (i, v) in &self.opacidad {
            r.entry(i.clone()).or_default().opacidad = Some(*v);
        }
        for (i, v) in &self.desenfoque {
            r.entry(i.clone()).or_default().desenfoque = Some(*v);
        }
        for (i, v) in &self.posiciones {
            r.entry(i.clone()).or_default().posicion = Some(*v);
        }
        for i in &self.desconectados {
            r.entry(i.clone()).or_default().desconectado = true;
        }
        for i in &self.borrados {
            r.entry(i.clone()).or_default().borrado = true;
        }
        for i in &self.recortes_quitados {
            r.entry(i.clone()).or_default().recorte_quitado = true;
        }
        for (i, v) in &self.capa {
            r.entry(i.clone()).or_default().capa = Some(*v);
        }
        for (i, v) in &self.llaves {
            if !v.is_empty() {
                r.entry(i.clone()).or_default().llaves = v.clone();
            }
        }
        r
    }

    pub fn global(&self) -> Global {
        Global { creados: self.creados.clone(), pivote: self.pivote.clone() }
    }

    /// Lo contrario de `registros` + `global`.
    pub fn desde(global: Global, registros: &BTreeMap<Ident, Registro>) -> Estable {
        let mut e = Estable { creados: global.creados, pivote: global.pivote, ..Estable::default() };
        for (i, r) in registros {
            e.poner_registro(i, r);
        }
        e
    }

    /// Reemplaza todo lo de `ident` por `r` (un registro vacio lo quita).
    pub fn poner_registro(&mut self, ident: &str, r: &Registro) {
        self.desactivados.remove(ident);
        self.opacidad.remove(ident);
        self.desenfoque.remove(ident);
        self.posiciones.remove(ident);
        self.desconectados.remove(ident);
        self.borrados.remove(ident);
        self.recortes_quitados.remove(ident);
        self.capa.remove(ident);
        self.llaves.remove(ident);
        let i = ident.to_string();
        if r.desactivado {
            self.desactivados.insert(i.clone());
        }
        if let Some(v) = r.opacidad {
            self.opacidad.insert(i.clone(), v);
        }
        if let Some(v) = r.desenfoque {
            self.desenfoque.insert(i.clone(), v);
        }
        if let Some(v) = r.posicion {
            self.posiciones.insert(i.clone(), v);
        }
        if r.desconectado {
            self.desconectados.insert(i.clone());
        }
        if r.borrado {
            self.borrados.insert(i.clone());
        }
        if r.recorte_quitado {
            self.recortes_quitados.insert(i.clone());
        }
        if let Some(v) = r.capa {
            self.capa.insert(i.clone(), v);
        }
        if !r.llaves.is_empty() {
            self.llaves.insert(i, r.llaves.clone());
        }
    }
}
