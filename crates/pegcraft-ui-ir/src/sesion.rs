//! La sesion de edicion en disco: la version nueva de la escena, con nuestra estructura y al lado de la carpeta de la escena.
//!
//! Abrir un `.xstage` crea, en la carpeta que contiene la carpeta de la escena (al lado de ella), una carpeta
//! `<escena>.sesion-NNNN/` con el modelo de plano de Lotte: un archivo global (`scene.json`) y un archivo por instancia
//! (`anim/<instancia>.anim.json`), mas un diario (`.journal/actual.jsonl`) que se escribe a medida que se edita. El `.xstage`
//! original nunca se abre para escribir.
//!
//! ```text
//! <contenedor>/<escena>.sesion-0001/
//!   sesion.json           esquema, origen (nombre, bytes y huella FNV-1a del .xstage al abrir), estado
//!   bloqueo.json          pid del programa que la tiene abierta (una caida lo deja huerfano)
//!   scene.json            lo global: nodos creados, pivote, indice de instancias
//!   anim/<slug>.anim.json una instancia (pieza) con sus ediciones
//!   .journal/actual.jsonl el diario: una linea por paso confirmado, con el estado nuevo de lo que ese paso toco
//!   versiones/v0001/      cada «Guardar»: copia de scene.json y anim/ en ese momento
//! ```
//!
//! Cerrar sin guardar borra la sesion entera (decision del dueño). Con alguna version guardada se conservan `scene.json`, `anim/`
//! y `versiones/` (lo guardado) y se descarta lo que faltaba por guardar. Solo una caida deja el diario para recuperarlo.
//!
//! Salvaguarda: si la carpeta que contiene la escena esta bajo una ruta protegida (`PEGCRAFT_RUTAS_PROTEGIDAS`, separadas por `;`,
//! o `OpcionesSesion::protegidas`) no se crea nada ahi: se devuelve `ErrorSesion::Protegida` y se pide otra ubicacion.

use crate::estable::{Estable, Global, Ident, Registro};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::io::{Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Sender};

const ESQUEMA: u32 = 1;

#[derive(Debug, Clone, PartialEq)]
pub enum ErrorSesion {
    /// La carpeta que contiene la escena esta bajo una ruta protegida: no se crea nada ahi.
    Protegida(PathBuf),
    Otro(String),
}

impl std::fmt::Display for ErrorSesion {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ErrorSesion::Protegida(p) => write!(f, "la escena esta en una ubicacion protegida ({}): no se crea la sesion ahi; indique otra ubicacion para las sesiones", p.display()),
            ErrorSesion::Otro(s) => f.write_str(s),
        }
    }
}

impl From<String> for ErrorSesion {
    fn from(s: String) -> Self {
        ErrorSesion::Otro(s)
    }
}

/// Como se crea (o se recupera) la sesion de un `.xstage`.
#[derive(Debug, Clone, Default)]
pub struct OpcionesSesion {
    /// Donde crear la sesion en vez de al lado de la carpeta de la escena (por ejemplo, cuando esa ubicacion esta protegida).
    pub contenedor: Option<PathBuf>,
    /// Rutas bajo las cuales no se crea nada (ademas de las de `PEGCRAFT_RUTAS_PROTEGIDAS`).
    pub protegidas: Vec<PathBuf>,
    /// Una sesion huerfana (de una caida) que se retoma en vez de crear una nueva.
    pub recuperar: Option<PathBuf>,
    /// Carpeta de configuracion del usuario donde buscar `rutas_protegidas.txt` en vez de la de por omision
    /// (`%APPDATA%\pegcraft`, o `$XDG_CONFIG_HOME/pegcraft`): para instalaciones con otra ubicacion y para las pruebas.
    pub config: Option<PathBuf>,
}

impl OpcionesSesion {
    /// `PEGCRAFT_RUTAS_PROTEGIDAS` (separadas por `;`) y `PEGCRAFT_SESIONES` (contenedor alternativo). El archivo de
    /// configuracion del usuario se lee al abrir (ver [`rutas_protegidas`]).
    pub fn del_entorno() -> OpcionesSesion {
        let protegidas = std::env::var("PEGCRAFT_RUTAS_PROTEGIDAS").map(|s| s.split(';').filter(|p| !p.trim().is_empty()).map(|p| PathBuf::from(p.trim())).collect()).unwrap_or_default();
        let contenedor = std::env::var_os("PEGCRAFT_SESIONES").filter(|s| !s.is_empty()).map(PathBuf::from);
        OpcionesSesion { contenedor, protegidas, recuperar: None, config: None }
    }
}

/// Nombre del archivo de configuracion con las rutas protegidas (una por linea).
pub const ARCHIVO_RUTAS_PROTEGIDAS: &str = "rutas_protegidas.txt";

/// La carpeta de configuracion de pegcraft a partir de las variables de entorno dadas (funcion pura, para probarla sin tocar el
/// entorno): en Windows `%APPDATA%\pegcraft`; en los demas `$XDG_CONFIG_HOME/pegcraft` y, si falta, `$HOME/.config/pegcraft`.
/// Una variable vacia cuenta como ausente.
pub fn carpeta_de_configuracion_de(appdata: Option<std::ffi::OsString>, xdg: Option<std::ffi::OsString>, home: Option<std::ffi::OsString>, windows: bool) -> Option<PathBuf> {
    let v = |o: Option<std::ffi::OsString>| o.filter(|s| !s.is_empty()).map(PathBuf::from);
    if windows {
        v(appdata).map(|p| p.join("pegcraft"))
    } else {
        v(xdg).map(|p| p.join("pegcraft")).or_else(|| v(home).map(|p| p.join(".config").join("pegcraft")))
    }
}

/// La carpeta de configuracion de pegcraft de este usuario (fuera del repositorio).
pub fn carpeta_de_configuracion() -> Option<PathBuf> {
    carpeta_de_configuracion_de(std::env::var_os("APPDATA"), std::env::var_os("XDG_CONFIG_HOME"), std::env::var_os("HOME"), cfg!(windows))
}

/// Las rutas de un `rutas_protegidas.txt`: una por linea; se ignoran las lineas en blanco y las que empiezan con `#`.
pub fn leer_rutas(texto: &str) -> Vec<PathBuf> {
    texto.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')).map(PathBuf::from).collect()
}

/// Todas las rutas protegidas: la UNION de `op.protegidas`, la variable `PEGCRAFT_RUTAS_PROTEGIDAS` y el archivo
/// `rutas_protegidas.txt` de la carpeta de configuracion del usuario (`op.config` o la de por omision). Un archivo que no existe no
/// es un error: no protege nada. Las rutas de produccion no estan en el codigo ni en el repositorio: las declara cada usuario.
pub fn rutas_protegidas(op: &OpcionesSesion) -> Vec<PathBuf> {
    let mut v = op.protegidas.clone();
    if let Ok(e) = std::env::var("PEGCRAFT_RUTAS_PROTEGIDAS") {
        v.extend(e.split(';').filter(|p| !p.trim().is_empty()).map(|p| PathBuf::from(p.trim())));
    }
    if let Some(dir) = op.config.clone().or_else(carpeta_de_configuracion) {
        if let Ok(t) = std::fs::read_to_string(dir.join(ARCHIVO_RUTAS_PROTEGIDAS)) {
            v.extend(leer_rutas(&t));
        }
    }
    v
}

fn normaliza(p: &Path) -> String {
    let c = std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
    let s = c.to_string_lossy().replace('\\', "/");
    s.strip_prefix("//?/").unwrap_or(&s).trim_end_matches('/').to_lowercase()
}

fn bajo(ruta: &Path, protegida: &Path) -> bool {
    let (r, p) = (normaliza(ruta), normaliza(protegida));
    !p.is_empty() && (r == p || r.starts_with(&format!("{p}/")))
}

/// Huella FNV-1a de 64 bits: sirve para saber si el `.xstage` cambio, no es criptografica.
pub fn huella(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf29ce484222325u64, |h, b| (h ^ *b as u64).wrapping_mul(0x100000001b3))
}

fn huella_de_archivo(p: &Path) -> Result<(u64, u64), String> {
    let b = std::fs::read(p).map_err(|e| format!("{}: {e}", p.display()))?;
    Ok((b.len() as u64, huella(&b)))
}

#[derive(Debug, Serialize, Deserialize)]
struct Cabecera {
    esquema: u32,
    origen: String,
    bytes: u64,
    fnv64: String,
    fotogramas: Option<u32>,
    estado: String,
}

#[derive(Debug, Serialize, Deserialize)]
struct Bloqueo {
    pid: u32,
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct EscenaJson {
    esquema: u32,
    global: Global,
    instancias: Vec<EntradaInstancia>,
}

#[derive(Debug, Serialize, Deserialize)]
struct EntradaInstancia {
    ident: Ident,
    archivo: String,
}

#[derive(Debug, Serialize, Deserialize)]
struct ArchivoInstancia {
    ident: Ident,
    registro: Registro,
}

#[derive(Debug, Serialize, Deserialize)]
struct LineaDiario {
    n: u64,
    etiqueta: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    global: Option<Global>,
    /// El estado nuevo de cada instancia que el paso toco (`None` = ya no tiene nada).
    instancias: BTreeMap<Ident, Option<Registro>>,
}

/// Nombre de archivo seguro y unico de una instancia.
fn nombre_de_archivo(ident: &str) -> String {
    let slug: String = ident.chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' { c } else { '_' }).take(40).collect();
    format!("{slug}-{:016x}.anim.json", huella(ident.as_bytes()))
}

// ---------------------------------------------------------------- el hilo del diario

enum Msg {
    Linea(String),
    Barrera(Sender<()>),
    Vaciar,
    Fin,
}

/// El diario se escribe en un hilo propio: `anexar` solo encola, nunca espera al disco.
struct Diario {
    tx: Sender<Msg>,
    hilo: Option<std::thread::JoinHandle<()>>,
}

impl Diario {
    fn abrir(ruta: &Path) -> Result<Diario, String> {
        let mut f = std::fs::OpenOptions::new().create(true).write(true).open(ruta).map_err(|e| format!("{}: {e}", ruta.display()))?;
        let (tx, rx) = channel::<Msg>();
        let hilo = std::thread::spawn(move || {
            while let Ok(m) = rx.recv() {
                match m {
                    Msg::Linea(l) => {
                        let _ = f.seek(SeekFrom::End(0));
                        let _ = f.write_all(l.as_bytes()).and_then(|_| f.write_all(b"\n")).and_then(|_| f.flush()).and_then(|_| f.sync_data());
                    }
                    Msg::Barrera(r) => {
                        let _ = r.send(());
                    }
                    Msg::Vaciar => {
                        let _ = f.set_len(0);
                    }
                    Msg::Fin => break,
                }
            }
        });
        Ok(Diario { tx, hilo: Some(hilo) })
    }

    fn anexar(&self, linea: String) {
        let _ = self.tx.send(Msg::Linea(linea));
    }

    /// Espera a que todo lo encolado este en disco.
    fn esperar(&self) {
        let (r, rx) = channel();
        if self.tx.send(Msg::Barrera(r)).is_ok() {
            let _ = rx.recv();
        }
    }

    fn cerrar(&mut self) {
        let _ = self.tx.send(Msg::Fin);
        if let Some(h) = self.hilo.take() {
            let _ = h.join();
        }
    }
}

// ---------------------------------------------------------------- la sesion

#[derive(Debug)]
pub struct Sesion {
    carpeta: PathBuf,
    diario: Diario,
    /// Lo ultimo que se escribio al diario (para escribir solo lo que cambia).
    en_diario: (BTreeMap<Ident, Registro>, Global),
    /// Lo ultimo guardado (`scene.json` y `anim/`): lo que se compara para saber si hay algo sin guardar y que archivos reescribir.
    guardado: (BTreeMap<Ident, Registro>, Global),
    versiones: u32,
    paso: u64,
    /// Escrituras que lleva el «Guardar» en curso y la numero en la que debe fallar (inyeccion de fallas, solo pruebas).
    escrituras: usize,
    panico_en: Option<usize>,
    /// Avisos al abrir (por ejemplo, una linea del diario cortada por la caida).
    pub avisos: Vec<String>,
}

impl std::fmt::Debug for Diario {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Diario")
    }
}

fn escribir_atomico(ruta: &Path, bytes: &[u8]) -> Result<(), String> {
    let tmp = ruta.with_extension("tmp");
    std::fs::write(&tmp, bytes).map_err(|e| format!("{}: {e}", tmp.display()))?;
    std::fs::rename(&tmp, ruta).map_err(|e| format!("{}: {e}", ruta.display()))
}

fn json<T: Serialize>(v: &T) -> Vec<u8> {
    serde_json::to_vec_pretty(v).expect("serializable")
}

impl Sesion {
    /// La carpeta de la sesion.
    pub fn carpeta(&self) -> &Path {
        &self.carpeta
    }

    pub fn versiones(&self) -> u32 {
        self.versiones
    }

    /// Crea la sesion de `xstage` (sin tocarlo) segun `op`, o retoma la huerfana `op.recuperar`.
    /// Devuelve la sesion y la edicion con la que arranca (vacia, o la recuperada del diario).
    pub fn abrir(xstage: &Path, fotogramas: Option<u32>, op: &OpcionesSesion) -> Result<(Sesion, Estable), ErrorSesion> {
        let escena = xstage.parent().ok_or_else(|| ErrorSesion::Otro(format!("{}: no tiene carpeta de escena", xstage.display())))?;
        let contenedor: PathBuf = match &op.contenedor {
            Some(c) => c.clone(),
            None => escena.parent().filter(|p| !p.as_os_str().is_empty()).ok_or_else(|| ErrorSesion::Otro(format!("{}: la carpeta de la escena no esta dentro de otra carpeta", escena.display())))?.to_path_buf(),
        };
        // la union de las opciones, la variable de entorno y el archivo de configuracion del usuario
        let protegidas = rutas_protegidas(op);
        if let Some(p) = protegidas.iter().find(|p| bajo(&contenedor, p)) {
            return Err(ErrorSesion::Protegida(p.clone()));
        }
        if let Some(r) = &op.recuperar {
            return Self::recuperar(r, &contenedor);
        }
        let (bytes, fnv) = huella_de_archivo(xstage)?;
        let nombre = escena.file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| "escena".into());
        let mut n = 1u32;
        let carpeta = loop {
            let c = contenedor.join(format!("{nombre}.sesion-{n:04}"));
            // `create_dir` sin `_all`: si ya existe, es de otra sesion y no se comparte
            match std::fs::create_dir(&c) {
                Ok(()) => break c,
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => n += 1,
                Err(e) => return Err(ErrorSesion::Otro(format!("no se pudo crear la sesion en {}: {e}", c.display()))),
            }
        };
        let cab = Cabecera { esquema: ESQUEMA, origen: xstage.file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default(), bytes, fnv64: format!("{fnv:016x}"), fotogramas, estado: "abierta".into() };
        for sub in ["anim", ".journal", "versiones"] {
            std::fs::create_dir(carpeta.join(sub)).map_err(|e| format!("{}: {e}", carpeta.join(sub).display()))?;
        }
        escribir_atomico(&carpeta.join("sesion.json"), &json(&cab))?;
        escribir_atomico(&carpeta.join("bloqueo.json"), &json(&Bloqueo { pid: std::process::id() }))?;
        let mut s = Sesion { diario: Diario::abrir(&carpeta.join(".journal").join("actual.jsonl"))?, carpeta, en_diario: Default::default(), guardado: Default::default(), versiones: 0, paso: 0, escrituras: 0, panico_en: None, avisos: vec![] };
        s.escribir_guardado(&Estable::default())?;
        Ok((s, Estable::default()))
    }

    /// Retoma una sesion huerfana: lo ultimo guardado mas el diario (una linea final cortada se descarta con aviso).
    fn recuperar(carpeta: &Path, _contenedor: &Path) -> Result<(Sesion, Estable), ErrorSesion> {
        if !carpeta.join("sesion.json").is_file() {
            return Err(ErrorSesion::Otro(format!("{} no es una sesion", carpeta.display())));
        }
        let (mut est, versiones) = Self::leer_guardado(carpeta)?;
        let guardado = (est.registros(), est.global());
        let mut avisos = Vec::new();
        let ruta_diario = carpeta.join(".journal").join("actual.jsonl");
        let mut paso = 0;
        if let Ok(texto) = std::fs::read_to_string(&ruta_diario) {
            let lineas: Vec<&str> = texto.lines().collect();
            for (k, l) in lineas.iter().enumerate() {
                if l.trim().is_empty() {
                    continue;
                }
                match serde_json::from_str::<LineaDiario>(l) {
                    Ok(d) => {
                        if let Some(g) = d.global {
                            est.creados = g.creados;
                            est.pivote = g.pivote;
                        }
                        for (i, r) in d.instancias {
                            est.poner_registro(&i, &r.unwrap_or_default());
                        }
                        paso = d.n;
                    }
                    Err(e) => avisos.push(format!("la linea {} del diario esta cortada o danada y se descarta ({e})", k + 1)),
                }
            }
            // el diario se reescribe solo con lo valido: lo cortado no se arrastra
            let validas: Vec<&str> = lineas.iter().copied().filter(|l| serde_json::from_str::<LineaDiario>(l).is_ok()).collect();
            let mut limpio = validas.join("\n");
            if !limpio.is_empty() {
                limpio.push('\n');
            }
            std::fs::write(&ruta_diario, limpio).map_err(|e| format!("{}: {e}", ruta_diario.display()))?;
        }
        escribir_atomico(&carpeta.join("bloqueo.json"), &json(&Bloqueo { pid: std::process::id() }))?;
        let en_diario = (est.registros(), est.global());
        let s = Sesion { diario: Diario::abrir(&ruta_diario)?, carpeta: carpeta.to_path_buf(), en_diario, guardado, versiones, paso, escrituras: 0, panico_en: None, avisos };
        Ok((s, est))
    }

    fn leer_guardado(carpeta: &Path) -> Result<(Estable, u32), ErrorSesion> {
        let leer = |p: PathBuf| std::fs::read_to_string(&p).map_err(|e| ErrorSesion::Otro(format!("{}: {e}", p.display())));
        let esc: EscenaJson = serde_json::from_str(&leer(carpeta.join("scene.json"))?).map_err(|e| ErrorSesion::Otro(format!("scene.json: {e}")))?;
        let mut regs = BTreeMap::new();
        for e in &esc.instancias {
            let a: ArchivoInstancia = serde_json::from_str(&leer(carpeta.join("anim").join(&e.archivo))?).map_err(|x| ErrorSesion::Otro(format!("{}: {x}", e.archivo)))?;
            regs.insert(a.ident, a.registro);
        }
        let versiones = std::fs::read_dir(carpeta.join("versiones")).map(|d| d.filter_map(|x| x.ok()).filter(|x| x.file_name().to_string_lossy().starts_with('v')).count() as u32).unwrap_or(0);
        Ok((Estable::desde(esc.global, &regs), versiones))
    }

    /// Hay algo que el diario aun no tiene o que la sesion no tiene guardado?
    pub fn sin_guardar(&self, est: &Estable) -> bool {
        (est.registros(), est.global()) != self.guardado
    }

    /// Anexa al diario el paso confirmado `etiqueta`: solo lo que cambio desde la ultima linea. No espera al disco.
    pub fn registrar(&mut self, etiqueta: &str, est: &Estable) {
        let regs = est.registros();
        let global = est.global();
        let mut instancias: BTreeMap<Ident, Option<Registro>> = BTreeMap::new();
        for (i, r) in &regs {
            if self.en_diario.0.get(i) != Some(r) {
                instancias.insert(i.clone(), Some(r.clone()));
            }
        }
        for i in self.en_diario.0.keys() {
            if !regs.contains_key(i) {
                instancias.insert(i.clone(), None);
            }
        }
        let g = if global != self.en_diario.1 { Some(global.clone()) } else { None };
        if instancias.is_empty() && g.is_none() {
            return;
        }
        self.paso += 1;
        let linea = LineaDiario { n: self.paso, etiqueta: etiqueta.to_string(), global: g, instancias };
        self.diario.anexar(serde_json::to_string(&linea).expect("serializable"));
        self.en_diario = (regs, global);
    }

    /// Espera a que el diario este en disco (pruebas y cierre).
    pub fn esperar_diario(&self) {
        self.diario.esperar();
    }

    /// Escribe `scene.json` y los `anim/` que cambiaron desde lo guardado (solo los sucios, cada uno a un temporal + `rename`).
    fn escribir_guardado(&mut self, est: &Estable) -> Result<(), String> {
        let regs = est.registros();
        let global = est.global();
        let anim = self.carpeta.join("anim");
        for (i, r) in &regs {
            if self.guardado.0.get(i) != Some(r) {
                self.escribir(&anim.join(nombre_de_archivo(i)), &json(&ArchivoInstancia { ident: i.clone(), registro: r.clone() }), true)?;
            }
        }
        for i in self.guardado.0.keys() {
            if !regs.contains_key(i) {
                let _ = std::fs::remove_file(anim.join(nombre_de_archivo(i)));
            }
        }
        let esc = EscenaJson { esquema: ESQUEMA, global: global.clone(), instancias: regs.keys().map(|i| EntradaInstancia { ident: i.clone(), archivo: nombre_de_archivo(i) }).collect() };
        self.escribir(&self.carpeta.join("scene.json"), &json(&esc), true)?;
        self.guardado = (regs, global);
        Ok(())
    }

    /// Una escritura del «Guardar»: `atomico` = a un temporal y `rename` (un archivo que ya existe nunca queda a medias); si no,
    /// directa con `fsync` (dentro de una carpeta que todavia no es de nadie). Es el unico punto donde se inyecta una falla en las pruebas.
    fn escribir(&mut self, ruta: &Path, bytes: &[u8], atomico: bool) -> Result<(), String> {
        self.escrituras += 1;
        if self.panico_en == Some(self.escrituras) {
            panic!("falla inyectada en la escritura {} ({})", self.escrituras, ruta.display());
        }
        if atomico {
            escribir_atomico(ruta, bytes)
        } else {
            let mut f = std::fs::File::create(ruta).map_err(|e| format!("{}: {e}", ruta.display()))?;
            f.write_all(bytes).and_then(|_| f.sync_all()).map_err(|e| format!("{}: {e}", ruta.display()))
        }
    }

    /// Hace que la escritura numero `n` de cada «Guardar» siguiente haga `panic` (`None` lo apaga). Solo para probar que una
    /// falla a medias no toca la version anterior ni deja una version incompleta.
    #[doc(hidden)]
    pub fn inyectar_panico_en(&mut self, n: Option<usize>) {
        self.panico_en = n;
    }

    /// El numero de la proxima version, mirando el disco (no la cuenta en memoria: un intento que cayo despues de publicar deja una
    /// version que esta cuenta todavia no conoce).
    fn siguiente_version(&self) -> u32 {
        let mayor = std::fs::read_dir(self.carpeta.join("versiones")).map(|d| d.filter_map(|x| x.ok()).filter_map(|x| x.file_name().to_string_lossy().strip_prefix('v').and_then(|n| n.parse::<u32>().ok())).max().unwrap_or(0)).unwrap_or(0);
        mayor.max(self.versiones) + 1
    }

    /// «Guardar»: deja una version nueva, COMPLETA o ninguna. La version se escribe entera en `versiones/.nueva-vNNNN/` (con `fsync`)
    /// y se publica de golpe con un `rename` a `versiones/vNNNN/`: un corte o un `panic` en medio no toca las versiones anteriores
    /// ni deja una version a medias (lo que queda en `.nueva-*` se limpia en el intento siguiente). Despues se actualizan `scene.json`
    /// y `anim/` (lo ultimo guardado) y se reinicia el diario. Nunca toca el `.xstage` original.
    pub fn guardar_version(&mut self, est: &Estable) -> Result<u32, String> {
        self.diario.esperar();
        self.escrituras = 0;
        let n = self.siguiente_version();
        let regs = est.registros();
        let global = est.global();
        let versiones = self.carpeta.join("versiones");
        let nueva = versiones.join(format!(".nueva-v{n:04}"));
        let _ = std::fs::remove_dir_all(&nueva);
        let armar = |s: &mut Sesion| -> Result<(), String> {
            std::fs::create_dir_all(nueva.join("anim")).map_err(|e| format!("{}: {e}", nueva.display()))?;
            for (i, r) in &regs {
                s.escribir(&nueva.join("anim").join(nombre_de_archivo(i)), &json(&ArchivoInstancia { ident: i.clone(), registro: r.clone() }), false)?;
            }
            let esc = EscenaJson { esquema: ESQUEMA, global: global.clone(), instancias: regs.keys().map(|i| EntradaInstancia { ident: i.clone(), archivo: nombre_de_archivo(i) }).collect() };
            s.escribir(&nueva.join("scene.json"), &json(&esc), false)
        };
        if let Err(e) = armar(self) {
            let _ = std::fs::remove_dir_all(&nueva);
            return Err(e);
        }
        // el punto de no retorno: antes de este `rename` no existe version `n`; despues, existe completa
        let final_ = versiones.join(format!("v{n:04}"));
        if let Err(e) = std::fs::rename(&nueva, &final_) {
            let _ = std::fs::remove_dir_all(&nueva);
            return Err(format!("{}: {e}", final_.display()));
        }
        self.versiones = n;
        self.escribir_guardado(est)?;
        let _ = self.diario.tx.send(Msg::Vaciar);
        self.diario.esperar();
        self.en_diario = self.guardado.clone();
        Ok(self.versiones)
    }

    /// Cierre limpio: sin versiones guardadas se borra la sesion entera; con versiones, solo lo que no se guardo (el diario).
    fn descartar(&mut self) {
        self.diario.cerrar();
        if self.versiones == 0 {
            // solo una carpeta que esta clase creo: lleva `sesion.json` y un nombre `.sesion-`
            let nuestra = self.carpeta.join("sesion.json").is_file() && self.carpeta.file_name().is_some_and(|n| n.to_string_lossy().contains(".sesion-"));
            if nuestra {
                let _ = std::fs::remove_dir_all(&self.carpeta);
            }
        } else {
            let _ = std::fs::remove_dir_all(self.carpeta.join(".journal"));
            let _ = std::fs::remove_file(self.carpeta.join("bloqueo.json"));
        }
    }

    /// Suelta la sesion SIN limpiar nada: lo que deja una caida (para las pruebas de recuperacion).
    pub fn abandonar(mut self) {
        self.diario.esperar();
        self.diario.cerrar();
        std::mem::forget(self);
    }
}

impl Drop for Sesion {
    fn drop(&mut self) {
        self.descartar();
    }
}

// ---------------------------------------------------------------- recuperacion

/// Una sesion que quedo de una caida y se puede retomar.
#[derive(Debug, Clone, PartialEq)]
pub struct Huerfana {
    pub carpeta: PathBuf,
    /// Lineas del diario (pasos) por reproducir.
    pub pasos: usize,
}

fn proceso_vivo(pid: u32) -> bool {
    if pid == 0 {
        return false;
    }
    if pid == std::process::id() {
        return true;
    }
    if cfg!(windows) {
        let filtro = format!("PID eq {pid}");
        std::process::Command::new("tasklist").args(["/FI", &filtro, "/NH", "/FO", "CSV"]).output().map(|o| String::from_utf8_lossy(&o.stdout).contains(&format!("\"{pid}\""))).unwrap_or(false)
    } else {
        Path::new(&format!("/proc/{pid}")).exists()
    }
}

/// Las sesiones de `xstage` que quedaron de una caida: su programa ya no corre y su diario trae pasos.
pub fn huerfanas(xstage: &Path, op: &OpcionesSesion) -> Vec<Huerfana> {
    let Some(escena) = xstage.parent() else { return vec![] };
    let contenedor = match &op.contenedor {
        Some(c) => c.clone(),
        None => match escena.parent() {
            Some(p) => p.to_path_buf(),
            None => return vec![],
        },
    };
    let nombre = escena.file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let prefijo = format!("{nombre}.sesion-");
    let mut v = Vec::new();
    let Ok(rd) = std::fs::read_dir(&contenedor) else { return v };
    for e in rd.flatten() {
        if !e.file_name().to_string_lossy().starts_with(&prefijo) {
            continue;
        }
        let c = e.path();
        let Some(b) = std::fs::read_to_string(c.join("bloqueo.json")).ok().and_then(|t| serde_json::from_str::<Bloqueo>(&t).ok()) else { continue };
        if proceso_vivo(b.pid) {
            continue;
        }
        let pasos = std::fs::read_to_string(c.join(".journal").join("actual.jsonl")).map(|t| t.lines().filter(|l| !l.trim().is_empty()).count()).unwrap_or(0);
        if pasos > 0 {
            v.push(Huerfana { carpeta: c, pasos });
        }
    }
    v.sort_by(|a, b| a.carpeta.cmp(&b.carpeta));
    v
}

/// Borra una sesion que dejo una caida (el usuario eligio descartarla: las sesiones descartadas se borran, no se conservan).
/// Solo borra una carpeta que es de una sesion (lleva `sesion.json` y `.sesion-` en el nombre) y que ningun programa vivo tiene
/// abierta.
pub fn descartar_huerfana(carpeta: &Path) -> Result<(), String> {
    let es_sesion = carpeta.join("sesion.json").is_file() && carpeta.file_name().is_some_and(|n| n.to_string_lossy().contains(".sesion-"));
    if !es_sesion {
        return Err(format!("{} no es una sesion", carpeta.display()));
    }
    if let Some(b) = std::fs::read_to_string(carpeta.join("bloqueo.json")).ok().and_then(|t| serde_json::from_str::<Bloqueo>(&t).ok()) {
        if proceso_vivo(b.pid) {
            return Err(format!("{} la tiene abierta otro programa (pid {})", carpeta.display(), b.pid));
        }
    }
    std::fs::remove_dir_all(carpeta).map_err(|e| format!("{}: {e}", carpeta.display()))
}

/// Reescribe el pid del bloqueo (para las pruebas: simula que el programa que la tenia ya no corre).
pub fn marcar_bloqueo_de(carpeta: &Path, pid: u32) -> Result<(), String> {
    escribir_atomico(&carpeta.join("bloqueo.json"), &json(&Bloqueo { pid }))
}
