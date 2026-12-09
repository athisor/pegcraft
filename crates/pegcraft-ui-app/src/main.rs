//! `pegcraft-estudio`: abre la interfaz de estudio con el backend sintetico, con un documento `scene_ir` o con un `.xstage`.
//!
//! Uso: `pegcraft-estudio [--abrir scene_ir.json|escena.xstage] [opciones del shell]` (ver `--help`).
//! Un `.xstage` se hornea con `python -m pegcraft hornear` (variables `PEGCRAFT_PYTHON` y `PEGCRAFT_RAIZ`); `--frame N`
//! elige el fotograma y el estudio vuelve a hornear al cambiar de fotograma.

use pegcraft_ui_contract::{BackendNotice, CommandResult, PlaybackState, StudioBackend, StudioSnapshot, UiCommand};
use pegcraft_ui_ir::xstage::Horneador;
use pegcraft_ui_ir::SceneIrBackend;
use pegcraft_ui_mock::MockBackend;
use pegcraft_ui_shell::cli;
use pegcraft_ui_shell::Shell;
use std::time::Instant;

/// El mock no tiene reloj propio: lo hace avanzar este adaptador al ritmo de los fps de la escena.
struct MockConReloj {
    mock: MockBackend,
    ultimo: Instant,
}

impl StudioBackend for MockConReloj {
    fn snapshot(&self) -> &StudioSnapshot {
        self.mock.snapshot()
    }
    fn dispatch(&mut self, cmd: UiCommand) -> CommandResult {
        self.mock.dispatch(cmd)
    }
    fn poll_events(&mut self) -> Vec<BackendNotice> {
        let s = self.mock.snapshot();
        if s.scene_meta.playback_state != PlaybackState::Stopped {
            let dt = 1.0 / s.scene_meta.fps.max(1.0);
            if self.ultimo.elapsed().as_secs_f32() >= dt {
                self.ultimo = Instant::now();
                self.mock.advance_playback();
            }
        }
        self.mock.poll_events()
    }
}

/// `scene_ir.json` directo, o un `.xstage` que se hornea en el fotograma pedido (el 1 por omision).
fn abrir_escena(ruta: &std::path::Path, fotograma: Option<u32>, sesiones: Option<std::path::PathBuf>) -> Result<SceneIrBackend, String> {
    let es_xstage = ruta.extension().is_some_and(|e| e.eq_ignore_ascii_case("xstage"));
    if es_xstage {
        // un .xstage se abre con una sesion al lado de la carpeta de la escena (el original no se escribe nunca)
        let mut op = pegcraft_ui_ir::sesion::OpcionesSesion::del_entorno();
        if sesiones.is_some() {
            op.contenedor = sesiones;
        }
        // una caida anterior deja el diario: NO se retoma sola; el backend la ofrece y la interfaz pregunta (Recuperar / Descartar).
        // Una escena en una ubicacion protegida (variable PEGCRAFT_RUTAS_PROTEGIDAS o rutas_protegidas.txt del usuario) se abre solo
        // para verla, sin sesion, y la interfaz muestra por que (con --sesiones <carpeta> se puede crear la sesion en otra parte).
        SceneIrBackend::abrir_estudio(ruta, fotograma.unwrap_or(1), Horneador::del_entorno(), &op)
    } else {
        SceneIrBackend::abrir(ruta)
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut a = match cli::parsear(&args) {
        Ok(a) => a,
        Err(e) => {
            eprintln!("error: {e}");
            std::process::exit(2);
        }
    };
    if a.ayuda {
        println!("pegcraft-estudio [--abrir scene_ir.json|escena.xstage] [opciones]\n  --abrir <ruta>             abre un documento scene_ir o un .xstage (si falta, escena sintetica)\n                             un .xstage se hornea con `python -m pegcraft hornear` (PEGCRAFT_PYTHON, PEGCRAFT_RAIZ)\n                             y crea una sesion junto a la carpeta de la escena (Ctrl+S guarda una version; el .xstage no se toca)\n  --sesiones <carpeta>       donde crear la sesion en vez de junto a la escena (PEGCRAFT_SESIONES; PEGCRAFT_RUTAS_PROTEGIDAS lista las que no se usan)\n{}", cli::AYUDA);
        return;
    }
    let mut abrir: Option<String> = None;
    let mut sesiones: Option<std::path::PathBuf> = None;
    let mut i = 0;
    while i < a.resto.len() {
        if a.resto[i] == "--abrir" {
            abrir = a.resto.get(i + 1).cloned();
            a.resto.drain(i..(i + 2).min(a.resto.len()));
        } else if a.resto[i] == "--sesiones" {
            sesiones = a.resto.get(i + 1).map(std::path::PathBuf::from);
            a.resto.drain(i..(i + 2).min(a.resto.len()));
        } else {
            i += 1;
        }
    }
    if let Some(x) = a.resto.first() {
        eprintln!("error: argumento desconocido: {x}");
        std::process::exit(2);
    }
    let backend: Box<dyn StudioBackend> = match abrir {
        Some(ruta) => match abrir_escena(std::path::Path::new(&ruta), a.frame, sesiones) {
            Ok(b) => Box::new(b),
            Err(e) => {
                eprintln!("error: no se pudo abrir la escena: {e}");
                std::process::exit(1);
            }
        },
        None => Box::new(MockConReloj { mock: MockBackend::new(), ultimo: Instant::now() }),
    };
    if let Err(e) = cli::ejecutar(Shell::new(backend), &a) {
        eprintln!("error: {e}");
        std::process::exit(1);
    }
}
