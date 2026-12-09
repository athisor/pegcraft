//! Abrir un `.xstage` desde el estudio: el horneado lo hace la CLI de Python (`python -m pegcraft hornear`), no este crate.
//!
//! Aqui solo se lanza ese proceso, se le da una carpeta temporal propia (nunca junto a la escena) y se devuelve la ruta del
//! `scene_ir.json` que produjo. Este es el unico modulo del crate que lanza un subproceso.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU32, Ordering};

/// Como lanzar Python con el paquete `pegcraft`.
#[derive(Debug, Clone)]
pub struct Horneador {
    /// Ejecutable de Python (por omision `python` del PATH).
    pub python: String,
    /// Carpeta que contiene el paquete `pegcraft/` (el proceso se lanza ahi). `None` = el que ya este instalado.
    pub raiz: Option<PathBuf>,
}

impl Horneador {
    /// `PEGCRAFT_PYTHON` y `PEGCRAFT_RAIZ`; si no hay raiz, la busca subiendo desde la carpeta actual y desde el ejecutable.
    pub fn del_entorno() -> Horneador {
        let python = std::env::var("PEGCRAFT_PYTHON").ok().filter(|s| !s.is_empty()).unwrap_or_else(|| "python".into());
        let raiz = std::env::var_os("PEGCRAFT_RAIZ").map(PathBuf::from).or_else(buscar_raiz);
        Horneador { python, raiz }
    }

    /// Hornea un fotograma en `salida` (carpeta que Python crea) y devuelve la ruta del `scene_ir.json`.
    pub fn hornear(&self, xstage: &Path, fotograma: u32, salida: &Path) -> Result<PathBuf, String> {
        let mut orden = Command::new(&self.python);
        orden.arg("-m").arg("pegcraft").arg("hornear").arg(xstage).arg(fotograma.to_string()).arg(salida);
        // scene_ir 1.3: cada pieza lleva `piece.key`, la identidad que sobrevive al cambio de fotograma (las ediciones de la sesion la usan)
        orden.arg("--procedencia");
        orden.env("PYTHONIOENCODING", "utf-8");
        if let Some(r) = &self.raiz {
            orden.current_dir(r);
        }
        let out = orden.output().map_err(|e| {
            format!("no se pudo ejecutar Python ({}): {e}. Indique el ejecutable con PEGCRAFT_PYTHON y la carpeta del paquete con PEGCRAFT_RAIZ", self.python)
        })?;
        if !out.status.success() {
            let e = format!("`{} -m pegcraft hornear` fallo ({}): {}", self.python, out.status, ultima_linea_util(&String::from_utf8_lossy(&out.stderr)));
            return Err(con_pista_de_raiz(e, &self.raiz));
        }
        let ruta = salida.join("scene_ir.json");
        if !ruta.is_file() {
            return Err(format!("pegcraft hornear termino sin escribir {}", ruta.display()));
        }
        Ok(ruta)
    }
}

/// Lo que dice un traceback de Python en una linea: su ultima linea con texto (`ValueError: fotograma 25 fuera de 1..24`), sin
/// la pila. Si no hay nada, lo dice.
pub fn ultima_linea_util(stderr: &str) -> String {
    stderr.lines().map(str::trim).rev().find(|l| !l.is_empty()).map(String::from).unwrap_or_else(|| "sin mensaje de error".into())
}

/// Cantidad de fotogramas de una escena (`scene@nbframes`), leida del propio `.xstage` sin lanzar Python. Mira solo el comienzo
/// del archivo (la etiqueta `<scene ...>` va al principio); `None` si no se encuentra.
pub fn contar_fotogramas(xstage: &Path) -> Option<u32> {
    use std::io::Read;
    let mut buf = Vec::new();
    std::fs::File::open(xstage).ok()?.take(256 * 1024).read_to_end(&mut buf).ok()?;
    let texto = String::from_utf8_lossy(&buf);
    let mut resto: &str = &texto;
    while let Some(i) = resto.find("<scene ") {
        let tras = &resto[i..];
        let fin = tras.find('>')?;
        let etiqueta = &tras[..fin];
        if let Some(j) = etiqueta.find("nbframes=\"") {
            let valor = &etiqueta[j + "nbframes=\"".len()..];
            return valor.split('"').next()?.parse().ok().filter(|n| *n > 0);
        }
        resto = &tras[fin..];
    }
    None
}

/// La raiz sola: sube desde la carpeta del ejecutable y luego desde el directorio actual.
fn buscar_raiz() -> Option<PathBuf> {
    let mut puntos: Vec<PathBuf> = Vec::new();
    if let Some(d) = std::env::current_exe().ok().and_then(|e| e.parent().map(Path::to_path_buf)) {
        puntos.push(d);
    }
    if let Ok(d) = std::env::current_dir() {
        puntos.push(d);
    }
    buscar_raiz_desde(&puntos)
}

/// La primera carpeta, subiendo desde cada punto de partida en orden, que contiene el paquete `pegcraft/` de Python
/// (`pegcraft/__init__.py` o `pegcraft/__main__.py`).
pub fn buscar_raiz_desde(puntos: &[PathBuf]) -> Option<PathBuf> {
    let es_raiz = |d: &Path| {
        let p = d.join("pegcraft");
        p.join("__init__.py").is_file() || p.join("__main__.py").is_file()
    };
    puntos.iter().flat_map(|p| p.ancestors()).find(|d| es_raiz(d)).map(Path::to_path_buf)
}

/// Agrega al error de horneado, cuando no se encontro la raiz ni se fijo `PEGCRAFT_RAIZ`, que variable fijar.
pub fn con_pista_de_raiz(error: String, raiz: &Option<PathBuf>) -> String {
    if raiz.is_some() {
        error
    } else {
        format!("{error}. No se encontro la carpeta que contiene el paquete pegcraft (subiendo desde el ejecutable y desde el directorio actual): fije la variable PEGCRAFT_RAIZ con esa carpeta")
    }
}

/// Carpeta temporal propia de este proceso; se quita entera al soltarla.
#[derive(Debug)]
pub struct CarpetaTemporal {
    ruta: PathBuf,
}

static CONTADOR: AtomicU32 = AtomicU32::new(0);

impl CarpetaTemporal {
    pub fn nueva() -> Result<CarpetaTemporal, String> {
        let n = CONTADOR.fetch_add(1, Ordering::SeqCst);
        let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
        let ruta = std::env::temp_dir().join(format!("pegcraft_estudio_{}_{n}_{nanos}", std::process::id()));
        // `create_dir` (no `create_dir_all`): si ya existe, otra sesion la esta usando y no se comparte
        std::fs::create_dir(&ruta).map_err(|e| format!("no se pudo crear la carpeta temporal {}: {e}", ruta.display()))?;
        Ok(CarpetaTemporal { ruta })
    }
    pub fn ruta(&self) -> &Path {
        &self.ruta
    }
}

impl Drop for CarpetaTemporal {
    fn drop(&mut self) {
        // solo la carpeta que este proceso creo
        let _ = std::fs::remove_dir_all(&self.ruta);
    }
}

/// El origen de una escena abierta desde un `.xstage`.
#[derive(Debug)]
pub struct Horneado {
    pub xstage: PathBuf,
    pub horneador: Horneador,
    pub tmp: CarpetaTemporal,
    /// El fotograma que se ve ahora (ya horneado y abierto).
    pub cuadro: u32,
    /// El mayor fotograma visto, para cuando no se pudo leer el total de la escena.
    pub ultimo: u32,
    /// Cantidad de fotogramas de la escena (`scene@nbframes`), si se pudo leer.
    pub total: Option<u32>,
    /// El fotograma pedido por ultimo (la cabeza de reproduccion). Igual a `cuadro` si no hay nada pendiente.
    pub(crate) pedido: u32,
    /// Rango de reproduccion `(inicio, fin)`.
    pub(crate) rango: (u32, u32),
    pub(crate) fps: f32,
    pub(crate) bucle: bool,
    pub(crate) reproduccion: pegcraft_ui_contract::PlaybackState,
    /// Cuando se dio el ultimo paso de reproduccion.
    pub(crate) ultimo_paso: std::time::Instant,
    /// El horneado que corre en un hilo aparte: cuadro pedido y el canal por donde llega la escena ya abierta.
    pub(crate) en_curso: Option<EnCurso>,
}

#[derive(Debug)]
pub(crate) struct EnCurso {
    pub cuadro: u32,
    pub rx: std::sync::mpsc::Receiver<Result<crate::SceneIrBackend, String>>,
}

impl Horneado {
    pub(crate) fn nuevo(xstage: PathBuf, horneador: Horneador, tmp: CarpetaTemporal, fotograma: u32, total: Option<u32>) -> Horneado {
        Horneado {
            xstage,
            horneador,
            tmp,
            cuadro: fotograma,
            ultimo: fotograma,
            total,
            pedido: fotograma,
            rango: (1, total.unwrap_or(fotograma)),
            fps: 24.0,
            bucle: false,
            reproduccion: pegcraft_ui_contract::PlaybackState::Stopped,
            ultimo_paso: std::time::Instant::now(),
            en_curso: None,
        }
    }

    /// El ultimo fotograma de la escena: el total si se conoce; si no, el mayor visto.
    pub fn fin(&self) -> u32 {
        self.total.unwrap_or(self.ultimo)
    }

    /// Carpeta donde se hornea `fotograma`.
    pub fn carpeta_de(&self, fotograma: u32) -> PathBuf {
        self.tmp.ruta().join(format!("f{fotograma:04}"))
    }

    /// Hornea `fotograma` en `tmp/fNNNN` y devuelve el `scene_ir.json`. Un cuadro ya horneado en esta sesion se reutiliza.
    pub fn hornear(&self, fotograma: u32) -> Result<PathBuf, String> {
        hornear_cuadro(&self.horneador, &self.xstage, fotograma, &self.carpeta_de(fotograma))
    }
}

/// Hornea un cuadro en `salida`, salvo que ya este ahi (la carpeta es propia de la sesion: no cambia bajo nuestros pies).
pub(crate) fn hornear_cuadro(horneador: &Horneador, xstage: &Path, fotograma: u32, salida: &Path) -> Result<PathBuf, String> {
    let ya = salida.join("scene_ir.json");
    if ya.is_file() {
        return Ok(ya);
    }
    horneador.hornear(xstage, fotograma, salida)
}

impl Drop for Horneado {
    fn drop(&mut self) {
        // un horneado en curso escribe en la carpeta temporal: se espera a que termine para que la carpeta se quite entera
        if let Some(e) = self.en_curso.take() {
            let _ = e.rx.recv();
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn un_traceback_de_python_se_reduce_a_su_ultima_linea() {
        let err = "Traceback (most recent call last):\n  File \"x.py\", line 818, in hornear\n    raise ValueError(f)\nValueError: fotograma 25 fuera de 1..24\n\n";
        assert_eq!(ultima_linea_util(err), "ValueError: fotograma 25 fuera de 1..24");
        assert_eq!(ultima_linea_util("  \n"), "sin mensaje de error");
    }

    fn paquete(raiz: &Path, archivo: &str) {
        std::fs::create_dir_all(raiz.join("pegcraft")).unwrap();
        std::fs::write(raiz.join("pegcraft").join(archivo), "").unwrap();
    }

    #[test]
    fn la_raiz_se_busca_subiendo_y_el_primer_punto_manda() {
        let dir = CarpetaTemporal::nueva().unwrap();
        let (a, b) = (dir.ruta().join("a"), dir.ruta().join("b"));
        paquete(&a, "__init__.py");
        paquete(&b, "__main__.py");
        let hondo_a = a.join("target").join("release");
        let hondo_b = b.join("x");
        std::fs::create_dir_all(&hondo_a).unwrap();
        std::fs::create_dir_all(&hondo_b).unwrap();
        assert_eq!(buscar_raiz_desde(&[hondo_a.clone()]), Some(a.clone()));
        assert_eq!(buscar_raiz_desde(&[hondo_b.clone()]), Some(b.clone()));
        assert_eq!(buscar_raiz_desde(&[hondo_b, hondo_a]), Some(b), "el primer punto de partida manda");
        // una carpeta `pegcraft` sin los archivos del paquete no es la raiz
        let vacia = dir.ruta().join("c");
        std::fs::create_dir_all(vacia.join("pegcraft")).unwrap();
        assert_eq!(buscar_raiz_desde(&[vacia]).filter(|r| r.starts_with(dir.ruta())), None);
    }

    #[test]
    fn sin_raiz_el_error_dice_que_variable_fijar() {
        let e = con_pista_de_raiz("fallo".into(), &None);
        assert!(e.starts_with("fallo") && e.contains("PEGCRAFT_RAIZ"), "{e}");
        assert_eq!(con_pista_de_raiz("fallo".into(), &Some(PathBuf::from("x"))), "fallo");
    }

    #[test]
    fn el_total_de_fotogramas_se_lee_de_la_etiqueta_scene() {
        let dir = CarpetaTemporal::nueva().unwrap();
        let con = dir.ruta().join("a.xstage");
        std::fs::write(&con, "<?xml version=\"1.0\"?>\n<project>\n<scene id=\"x\"/>\n<scene name=\"Top\" id=\"y\" nbframes=\"48\" startFrame=\"1\">\n</scene>").unwrap();
        assert_eq!(contar_fotogramas(&con), Some(48));
        let sin = dir.ruta().join("b.xstage");
        std::fs::write(&sin, "<project><scene name=\"Top\"/></project>").unwrap();
        assert_eq!(contar_fotogramas(&sin), None);
        assert_eq!(contar_fotogramas(&dir.ruta().join("no_existe.xstage")), None);
    }
}
