//! Contrato entre la interfaz de estudio y su motor.
//!
//! Este crate solo contiene datos (`serde`) y el trait [`StudioBackend`]. No depende de ninguna
//! biblioteca grafica, no hace I/O y no conoce ningun formato de escena: cualquier motor que
//! implemente el trait puede alimentar la interfaz.

pub mod backend;
pub mod command;
pub mod panels;
pub mod snapshot;

pub use backend::StudioBackend;
pub use command::{BackendNotice, CommandResult, UiCommand};
pub use snapshot::*;
