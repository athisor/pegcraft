//! Cache de imagenes decodificadas, compartida entre los documentos de un lote: una fuente repetida (el mismo PNG o el mismo base64) se decodifica una sola
//! vez, aunque la pidan varios hilos a la vez. La clave es el **contenido** de la fuente (no su ruta), asi que un archivo que cambia nunca da una imagen vieja.
//! Acotada en bytes: al pasarse salen las usadas hace mas tiempo (las que ya estan en uso siguen vivas en su escena).

use crate::imagen::Pixels;
use std::collections::hash_map::RandomState;
use std::collections::HashMap;
use std::hash::BuildHasher;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};

/// Tipo de fuente, tamano declarado, largo y dos resumenes independientes del contenido (128 bits, con semilla por proceso).
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct Clave(u8, u32, u32, usize, u64, u64);

type Celda = Arc<OnceLock<Result<Arc<Pixels>, String>>>;

struct Entrada {
    celda: Celda,
    uso: u64,
    bytes: usize,
}

#[derive(Default)]
struct Interno {
    entradas: HashMap<Clave, Entrada>,
    reloj: u64,
    bytes: usize,
}

pub struct CacheImagenes {
    max_bytes: usize,
    semillas: (RandomState, RandomState),
    interno: Mutex<Interno>,
    decodificadas: AtomicUsize,
    reutilizadas: AtomicUsize,
}

impl CacheImagenes {
    pub fn new(max_bytes: usize) -> CacheImagenes {
        CacheImagenes {
            max_bytes,
            semillas: (RandomState::new(), RandomState::new()),
            interno: Mutex::default(),
            decodificadas: AtomicUsize::new(0),
            reutilizadas: AtomicUsize::new(0),
        }
    }

    /// `(decodificadas, reutilizadas)` desde que se creo.
    pub fn cuentas(&self) -> (usize, usize) {
        (self.decodificadas.load(Ordering::Relaxed), self.reutilizadas.load(Ordering::Relaxed))
    }

    pub(crate) fn clave(&self, tipo: u8, w: u32, h: u32, contenido: &[u8]) -> Clave {
        Clave(tipo, w, h, contenido.len(), self.semillas.0.hash_one(contenido), self.semillas.1.hash_one(contenido))
    }

    fn abre(&self) -> MutexGuard<'_, Interno> {
        self.interno.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// La imagen de `clave`; si no esta, la decodifica `f` (una sola vez: los demas esperan). Un error no se guarda.
    pub(crate) fn obtiene(&self, clave: Clave, f: impl FnOnce() -> Result<Arc<Pixels>, String>) -> Result<Arc<Pixels>, String> {
        let celda = {
            let mut i = self.abre();
            i.reloj += 1;
            let ahora = i.reloj;
            let e = i.entradas.entry(clave).or_insert_with(|| Entrada { celda: Celda::default(), uso: 0, bytes: 0 });
            e.uso = ahora;
            e.celda.clone()
        };
        let mut nueva = false;
        let r = celda
            .get_or_init(|| {
                nueva = true;
                f()
            })
            .clone();
        let Ok(p) = &r else {
            self.abre().entradas.remove(&clave);
            return r;
        };
        if !nueva {
            self.reutilizadas.fetch_add(1, Ordering::Relaxed);
            return r;
        }
        self.decodificadas.fetch_add(1, Ordering::Relaxed);
        let bytes = p.rgb.len() + p.alpha.as_ref().map_or(0, |a| a.len());
        let mut i = self.abre();
        if let Some(e) = i.entradas.get_mut(&clave) {
            e.bytes = bytes;
            i.bytes += bytes;
        }
        while i.bytes > self.max_bytes {
            // solo salen las ya decodificadas (`bytes > 0`)
            let Some(vieja) = i.entradas.iter().filter(|(_, e)| e.bytes > 0).min_by_key(|(_, e)| e.uso).map(|(k, _)| *k) else { break };
            if let Some(e) = i.entradas.remove(&vieja) {
                i.bytes -= e.bytes;
            }
        }
        drop(i);
        r
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn imagen(v: u8) -> Result<Arc<Pixels>, String> {
        Pixels::nueva(2, 2, vec![v; 12])
    }

    #[test]
    fn una_vez_por_contenido_y_acotada() {
        let c = CacheImagenes::new(30); // caben dos imagenes de 12 bytes
        let k = |v: u8| c.clave(1, 2, 2, &[v]);
        for v in [1u8, 1, 2, 1] {
            assert_eq!(c.obtiene(k(v), || imagen(v)).unwrap().rgb[0], v);
        }
        assert_eq!(c.cuentas(), (2, 2));
        c.obtiene(k(3), || imagen(3)).unwrap(); // sale la 2, la usada hace mas tiempo
        c.obtiene(k(1), || imagen(1)).unwrap();
        assert_eq!(c.cuentas(), (3, 3));
        c.obtiene(k(2), || imagen(2)).unwrap();
        assert_eq!(c.cuentas(), (4, 3));
    }

    #[test]
    fn un_error_no_se_guarda() {
        let c = CacheImagenes::new(100);
        let k = c.clave(1, 2, 2, b"x");
        assert!(c.obtiene(k, || Err("roto".into())).is_err());
        assert_eq!(c.obtiene(k, || imagen(7)).unwrap().rgb[0], 7);
    }

    #[test]
    fn varios_hilos_decodifican_una_vez() {
        let c = CacheImagenes::new(1000);
        let k = c.clave(1, 2, 2, b"y");
        std::thread::scope(|s| {
            for _ in 0..8 {
                s.spawn(|| {
                    c.obtiene(k, || {
                        std::thread::sleep(std::time::Duration::from_millis(20));
                        imagen(9)
                    })
                    .unwrap()
                });
            }
        });
        assert_eq!(c.cuentas(), (1, 7));
    }
}
