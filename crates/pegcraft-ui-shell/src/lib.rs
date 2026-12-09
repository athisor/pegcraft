//! Interfaz de estudio desacoplada de pegcraft.
//!
//! El shell dibuja un `StudioSnapshot` y traduce cada gesto en un `UiCommand`; no sabe nada de archivos de escena, de Python
//! ni de ningun rasterizador. Cualquier motor que implemente `StudioBackend` puede alimentarlo. La unica dependencia de datos
//! es `pegcraft-ui-contract` (ver `docs/plan-interfaz-desacoplada.md` §3).

pub mod app;
pub mod catalogo;
pub mod cli;
pub mod dock;
pub mod estado;
pub mod iconos;
mod iconos_datos;
pub mod paneles;
pub mod tema;
pub mod ventana_props;

pub use app::Shell;
