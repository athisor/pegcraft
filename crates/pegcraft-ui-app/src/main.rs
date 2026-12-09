//! `pegcraft-estudio`: abre la interfaz de estudio con el backend sintetico o con un documento `scene_ir`.
//!
//! Uso: `pegcraft-estudio [--abrir scene_ir.json] [opciones del shell]` (ver `--help`).

use pegcraft_ui_contract::{BackendNotice, CommandResult, PlaybackState, StudioBackend, StudioSnapshot, UiCommand};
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
        println!("pegcraft-estudio [--abrir scene_ir.json] [opciones]\n  --abrir <ruta>             abre un documento scene_ir (si falta, escena sintetica)\n{}", cli::AYUDA);
        return;
    }
    let mut abrir: Option<String> = None;
    let mut i = 0;
    while i < a.resto.len() {
        if a.resto[i] == "--abrir" {
            abrir = a.resto.get(i + 1).cloned();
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
        Some(ruta) => match SceneIrBackend::abrir(std::path::Path::new(&ruta)) {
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
