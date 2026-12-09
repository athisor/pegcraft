//! El unico contrato que un motor real debe implementar.

use crate::command::{BackendNotice, CommandResult, UiCommand};
use crate::snapshot::StudioSnapshot;

/// Fuente de datos y destino de comandos de la interfaz.
///
/// La interfaz solo lee `snapshot()` y solo muta emitiendo `dispatch()`. Tras cada
/// `dispatch` el backend debe dejar `snapshot()` actualizado.
pub trait StudioBackend {
    /// Estado actual completo.
    fn snapshot(&self) -> &StudioSnapshot;

    /// Aplica una intencion del usuario.
    fn dispatch(&mut self, cmd: UiCommand) -> CommandResult;

    /// Avisos pendientes desde la ultima llamada (se vacian al leerlos).
    fn poll_events(&mut self) -> Vec<BackendNotice> {
        Vec::new()
    }
}
