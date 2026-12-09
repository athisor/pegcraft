//! La pila de deshacer del estudio: diferencial, con tope por memoria y solo en memoria.
//!
//! Decision del dueño (02-12-2026): el deshacer vive SOLO mientras el programa esta abierto; no se lee el diario hacia atras ni
//! sobrevive al cierre. Cada paso es un [`Cambio`]: lo que cambio en las instancias que el paso toco, con su estado de antes y
//! de despues (el inverso es el «antes»). Un paso pesa decenas o cientos de bytes y no depende de cuantas piezas tiene la
//! escena, a diferencia de guardar una copia completa de la edicion por paso.
//!
//! El tope es en BYTES (cada paso declara cuanto ocupa con [`Cambio::bytes`]), no en cantidad de pasos: al registrar uno nuevo
//! se descartan los mas viejos hasta que la pila vuelva a caber. Rehacer se trunca al editar.
//!
//! La fusion de gestos (un arrastre de 200 borradores `commit:false` y una confirmacion `commit:true` = 1 paso) la hace quien
//! registra: guarda el estado del primer borrador y llama a [`Cambio::entre`] una sola vez al confirmar.

use crate::estable::{Estable, Global, Ident, Registro};
use pegcraft_scene_ir::Affine;
use std::collections::{BTreeMap, VecDeque};
use std::mem::size_of;

/// Tope por omision de la pila (64 MB), cambiable con `PEGCRAFT_DESHACER_MB` o `SceneIrBackend::con_tope_de_deshacer`.
pub const TOPE_POR_OMISION: usize = 64 * 1024 * 1024;

/// El tope de `PEGCRAFT_DESHACER_MB` (megabytes) o el de por omision.
pub fn tope_del_entorno() -> usize {
    std::env::var("PEGCRAFT_DESHACER_MB").ok().and_then(|v| v.trim().parse::<usize>().ok()).map_or(TOPE_POR_OMISION, |mb| mb.saturating_mul(1024 * 1024))
}

/// Lo que cambio un paso, con su inverso: por instancia, lo que cambio de sus campos (el de antes y el de despues) y, de sus
/// llaves, solo las llaves que cambiaron (una llave movida no copia las demas); y lo global (nodos creados y pivote) si cambio.
#[derive(Debug, Clone, PartialEq)]
pub struct Cambio {
    instancias: BTreeMap<Ident, DeltaInstancia>,
    global: Option<(Global, Global)>,
}

/// El cambio de una instancia. `escalares` son sus campos sin las llaves (antes, despues), si alguno cambio; `llaves`, por
/// fotograma, (antes, despues) de las llaves que cambiaron (`None` = no habia llave).
#[derive(Debug, Clone, PartialEq)]
struct DeltaInstancia {
    escalares: Option<(Registro, Registro)>,
    llaves: BTreeMap<u32, (Option<Affine>, Option<Affine>)>,
}

/// Un registro sin sus llaves.
fn sin_llaves(r: &Registro) -> Registro {
    Registro { llaves: BTreeMap::new(), ..r.clone() }
}

/// El registro de UNA instancia, sin recorrerlas todas.
fn registro_de(e: &Estable, i: &str) -> Registro {
    Registro {
        desactivado: e.desactivados.contains(i),
        opacidad: e.opacidad.get(i).copied(),
        desenfoque: e.desenfoque.get(i).copied(),
        posicion: e.posiciones.get(i).copied(),
        desconectado: e.desconectados.contains(i),
        borrado: e.borrados.contains(i),
        recorte_quitado: e.recortes_quitados.contains(i),
        capa: e.capa.get(i).copied(),
        llaves: e.llaves.get(i).cloned().unwrap_or_default(),
    }
}

fn bytes_de_global(g: &Global) -> usize {
    size_of::<Global>() + g.creados.iter().map(|(p, t)| p.as_ref().map_or(0, |s| s.len()) + t.len() + 48).sum::<usize>() + g.pivote.as_ref().map_or(0, |(ids, _)| ids.iter().map(|s| s.len() + 24).sum::<usize>())
}

impl DeltaInstancia {
    fn bytes(&self) -> usize {
        self.escalares.as_ref().map_or(0, |_| 2 * size_of::<Registro>()) + self.llaves.len() * (size_of::<u32>() + 2 * size_of::<Option<Affine>>() + 16)
    }

    /// Lleva la instancia `i` de `est` al estado `despues` (`true`) o al de `antes` (`false`).
    fn poner(&self, est: &mut Estable, i: &str, despues: bool) {
        let mut r = registro_de(est, i);
        if let Some((a, d)) = &self.escalares {
            let e = if despues { d } else { a };
            r = Registro { llaves: std::mem::take(&mut r.llaves), ..e.clone() };
        }
        for (f, (a, d)) in &self.llaves {
            match if despues { d } else { a } {
                Some(m) => {
                    r.llaves.insert(*f, *m);
                }
                None => {
                    r.llaves.remove(f);
                }
            }
        }
        est.poner_registro(i, &r);
    }
}

impl Cambio {
    /// El cambio que lleva `antes` a `despues` (vacio si son iguales).
    pub fn entre(antes: &Estable, despues: &Estable) -> Cambio {
        let (ra, rd) = (antes.registros(), despues.registros());
        let vacio = Registro::default();
        let mut instancias = BTreeMap::new();
        for i in ra.keys().chain(rd.keys().filter(|k| !ra.contains_key(*k))) {
            let (a, d) = (ra.get(i).unwrap_or(&vacio), rd.get(i).unwrap_or(&vacio));
            if a == d {
                continue;
            }
            let (sa, sd) = (sin_llaves(a), sin_llaves(d));
            let escalares = if sa != sd { Some((sa, sd)) } else { None };
            let mut llaves = BTreeMap::new();
            for f in a.llaves.keys().chain(d.llaves.keys()) {
                let (x, y) = (a.llaves.get(f).copied(), d.llaves.get(f).copied());
                if x != y {
                    llaves.insert(*f, (x, y));
                }
            }
            instancias.insert(i.clone(), DeltaInstancia { escalares, llaves });
        }
        let (ga, gd) = (antes.global(), despues.global());
        Cambio { instancias, global: if ga != gd { Some((ga, gd)) } else { None } }
    }

    pub fn es_vacio(&self) -> bool {
        self.instancias.is_empty() && self.global.is_none()
    }

    /// Cuanto ocupa en memoria (aproximado, pero estable y proporcional a lo que el paso toco).
    pub fn bytes(&self) -> usize {
        if self.es_vacio() {
            return 0;
        }
        let inst: usize = self.instancias.iter().map(|(i, d)| i.len() + 48 + d.bytes()).sum();
        let glob = self.global.as_ref().map_or(0, |(a, d)| bytes_de_global(a) + bytes_de_global(d));
        size_of::<Cambio>() + inst + glob
    }

    /// Deja `est` como estaba despues del paso.
    pub fn aplicar(&self, est: &mut Estable) {
        for (i, d) in &self.instancias {
            d.poner(est, i, true);
        }
        if let Some((_, g)) = &self.global {
            est.creados = g.creados.clone();
            est.pivote = g.pivote.clone();
        }
    }

    /// Deja `est` como estaba antes del paso (el inverso).
    pub fn deshacer(&self, est: &mut Estable) {
        for (i, d) in &self.instancias {
            d.poner(est, i, false);
        }
        if let Some((g, _)) = &self.global {
            est.creados = g.creados.clone();
            est.pivote = g.pivote.clone();
        }
    }
}

#[derive(Debug, Clone)]
struct Paso {
    etiqueta: String,
    cambio: Cambio,
    bytes: usize,
}

/// La pila de deshacer y rehacer, con tope por memoria.
#[derive(Debug, Clone)]
pub struct Pila {
    deshacer: VecDeque<Paso>,
    rehacer: Vec<Paso>,
    tope: usize,
    bytes: usize,
    descartados: usize,
}

impl Default for Pila {
    fn default() -> Self {
        Pila::con_tope(TOPE_POR_OMISION)
    }
}

impl Pila {
    pub fn con_tope(tope: usize) -> Pila {
        Pila { deshacer: VecDeque::new(), rehacer: Vec::new(), tope, bytes: 0, descartados: 0 }
    }

    /// Cambia el tope y descarta lo mas viejo si ya no cabe.
    pub fn poner_tope(&mut self, tope: usize) {
        self.tope = tope;
        self.ajustar();
    }

    pub fn tope(&self) -> usize {
        self.tope
    }

    /// Memoria que ocupa la pila (deshacer + rehacer).
    pub fn bytes(&self) -> usize {
        self.bytes
    }

    /// Cuantos pasos se descartaron por falta de memoria desde que se creo la pila.
    pub fn descartados(&self) -> usize {
        self.descartados
    }

    pub fn profundidad_deshacer(&self) -> usize {
        self.deshacer.len()
    }

    pub fn profundidad_rehacer(&self) -> usize {
        self.rehacer.len()
    }

    pub fn etiqueta_deshacer(&self) -> Option<&str> {
        self.deshacer.back().map(|p| p.etiqueta.as_str())
    }

    pub fn etiqueta_rehacer(&self) -> Option<&str> {
        self.rehacer.last().map(|p| p.etiqueta.as_str())
    }

    /// Registra un paso confirmado. Un cambio vacio no es un paso. Rehacer se trunca.
    pub fn registrar(&mut self, etiqueta: &str, cambio: Cambio) {
        if cambio.es_vacio() {
            return;
        }
        self.rehacer.clear();
        let bytes = cambio.bytes();
        self.deshacer.push_back(Paso { etiqueta: etiqueta.to_string(), cambio, bytes });
        self.recontar();
        self.ajustar();
    }

    fn recontar(&mut self) {
        self.bytes = self.deshacer.iter().map(|p| p.bytes).sum::<usize>() + self.rehacer.iter().map(|p| p.bytes).sum::<usize>();
    }

    /// Descarta los pasos mas viejos hasta que la pila quepa en el tope (un paso que solo no cabe tambien se descarta).
    fn ajustar(&mut self) {
        while self.bytes > self.tope {
            match self.deshacer.pop_front() {
                Some(p) => {
                    self.bytes -= p.bytes;
                    self.descartados += 1;
                }
                None => {
                    // solo queda rehacer (el tope se bajo): tampoco cabe
                    let n = self.rehacer.len();
                    self.rehacer.clear();
                    self.descartados += n;
                    self.bytes = 0;
                }
            }
        }
    }

    /// Deshace el ultimo paso sobre `est` y devuelve su etiqueta (`None` si no hay).
    pub fn deshacer(&mut self, est: &mut Estable) -> Option<String> {
        let p = self.deshacer.pop_back()?;
        p.cambio.deshacer(est);
        let l = p.etiqueta.clone();
        self.rehacer.push(p);
        Some(l)
    }

    /// Rehace el ultimo paso deshecho sobre `est` y devuelve su etiqueta (`None` si no hay).
    pub fn rehacer(&mut self, est: &mut Estable) -> Option<String> {
        let p = self.rehacer.pop()?;
        p.cambio.aplicar(est);
        let l = p.etiqueta.clone();
        self.deshacer.push_back(p);
        Some(l)
    }
}
