//! Cronometro por etapas de un render (`PEGC_TIEMPOS=1` en `pegcraft-render`). Apagado cuesta una lectura de una variable del hilo.
//!
//! Los tiempos son **exclusivos**: manda la etapa mas interna (las formas dibujadas dentro de la fuente de un matte cuentan como formas), asi que las
//! etapas no se solapan y su suma, mas `otros`, es la pared. Lo que cuestan las fuentes de matte enteras va aparte (`fuente_mattes_ms`, no se suma).
//! El reloj es del hilo que renderiza: los hilos auxiliares del desenfoque quedan dentro de la pared de quien los espera.

use std::cell::{Cell, RefCell};
use std::time::Instant;

/// Nombres de las etapas, en el orden de `Etapa` y de `Medida::ms`.
pub const ETAPAS: [&str; 7] = ["lectura", "imagenes", "formas", "mattes", "desenfoque", "composicion", "png"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Etapa {
    /// Leer el documento, interpretar el JSON, validar y resolver textos.
    Lectura,
    /// Decodificar las imagenes y rasterizar los nodos `image`.
    Imagenes,
    /// Pintar formas (incluida la cobertura unica por dibujo).
    Formas,
    /// Aplicar mattes (mascara y pliegue).
    Mattes,
    Desenfoque,
    /// Todo lo demas del rasterizado: capas, mezclas, opacidad, color, cuantizar.
    Composicion,
    /// Codificar y escribir el PNG.
    Png,
}

/// Resultado de un render medido, en milisegundos.
#[derive(Debug, Clone)]
pub struct Medida {
    pub pared_ms: f64,
    pub ms: [f64; 7],
    /// Pared no atribuida a ninguna etapa.
    pub otros_ms: f64,
    /// Informativo: lo que tardan las fuentes de matte enteras (ya contado en las etapas).
    pub fuente_mattes_ms: f64,
}

struct Reloj {
    inicio: Instant,
    marca: Instant,
    pila: Vec<usize>,
    ns: [u128; 8],
    mattes_ns: u128,
    mattes_prof: u32,
    mattes_desde: Instant,
}

const OTROS: usize = 7;

thread_local! {
    static ACTIVO: Cell<bool> = const { Cell::new(false) };
    static RELOJ: RefCell<Option<Reloj>> = const { RefCell::new(None) };
}

fn con_reloj(f: impl FnOnce(&mut Reloj)) {
    RELOJ.with(|r| {
        if let Some(r) = r.borrow_mut().as_mut() {
            f(r)
        }
    });
}

impl Reloj {
    fn carga(&mut self) {
        let ahora = Instant::now();
        let e = self.pila.last().copied().unwrap_or(OTROS);
        self.ns[e] += ahora.duration_since(self.marca).as_nanos();
        self.marca = ahora;
    }
}

/// Empieza a medir en este hilo (descarta una medida anterior sin terminar).
pub fn inicia() {
    let t = Instant::now();
    RELOJ.with(|r| *r.borrow_mut() = Some(Reloj { inicio: t, marca: t, pila: Vec::new(), ns: [0; 8], mattes_ns: 0, mattes_prof: 0, mattes_desde: t }));
    ACTIVO.with(|a| a.set(true));
}

/// Termina la medida de este hilo; `None` si no habia.
pub fn termina() -> Option<Medida> {
    ACTIVO.with(|a| a.set(false));
    let mut r = RELOJ.with(|r| r.borrow_mut().take())?;
    r.carga();
    let ms = |ns: u128| ns as f64 / 1.0e6;
    let mut etapas = [0.0; 7];
    for (o, v) in etapas.iter_mut().zip(&r.ns[..7]) {
        *o = ms(*v);
    }
    Some(Medida { pared_ms: ms(r.marca.duration_since(r.inicio).as_nanos()), ms: etapas, otros_ms: ms(r.ns[OTROS]), fuente_mattes_ms: ms(r.mattes_ns) })
}

/// Mientras vive, el tiempo del hilo se carga a su etapa.
#[must_use]
pub struct Guarda(bool);

pub fn etapa(e: Etapa) -> Guarda {
    if !ACTIVO.with(|a| a.get()) {
        return Guarda(false);
    }
    con_reloj(|r| {
        r.carga();
        r.pila.push(e as usize);
    });
    Guarda(true)
}

impl Drop for Guarda {
    fn drop(&mut self) {
        if self.0 {
            con_reloj(|r| {
                r.carga();
                r.pila.pop();
            });
        }
    }
}

/// Mientras vive, el hilo esta dentro de la fuente de un matte (solo informativo).
#[must_use]
pub(crate) struct GuardaMatte(bool);

pub(crate) fn fuente_de_matte() -> GuardaMatte {
    if !ACTIVO.with(|a| a.get()) {
        return GuardaMatte(false);
    }
    con_reloj(|r| {
        if r.mattes_prof == 0 {
            r.mattes_desde = Instant::now();
        }
        r.mattes_prof += 1;
    });
    GuardaMatte(true)
}

impl Drop for GuardaMatte {
    fn drop(&mut self) {
        if self.0 {
            con_reloj(|r| {
                r.mattes_prof = r.mattes_prof.saturating_sub(1);
                if r.mattes_prof == 0 {
                    r.mattes_ns += r.mattes_desde.elapsed().as_nanos();
                }
            });
        }
    }
}
