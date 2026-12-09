//! Backend sintetico para la interfaz de estudio.
//!
//! Implementa [`pegcraft_ui_contract::StudioBackend`] con una escena geometrica generada en
//! codigo (personaje articulado, grafo de nodos de dos niveles, linea de tiempo de 24 fotogramas,
//! paleta de 6 muestras y un rasterizador de software). No lee ni escribe archivos, no usa
//! reloj ni azar: el mismo orden de comandos produce siempre el mismo estado y los mismos pixeles.

mod backend;
pub mod catalog;
mod graph_ops;
pub mod model;
mod render;
mod scene;

pub use backend::MockBackend;
pub use scene::{PALETTE_ID, SCENE_NAME};
