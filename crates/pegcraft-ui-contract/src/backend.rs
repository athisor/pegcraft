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

    /// Si el motor atiende esta `CustomAction` (p. ej. `file.save`). La interfaz deshabilita lo que no admite
    /// en vez de enviarlo para que se rechace; por omision no admite ninguna.
    fn supports_custom_action(&self, _id: &str) -> bool {
        false
    }

    /// Si el motor atiende este comando opcional (por su `variant_name`, p. ej. `WrapSelectionInGroup`). La interfaz no ofrece
    /// en menus ni atajos lo que el motor rechazaria siempre; por omision se admite todo. Solo se consulta para los comandos
    /// opcionales que la interfaz ofrece (`WrapSelectionInGroup`, `CreateBackdropForSelection`).
    fn supports_command(&self, _variante: &str) -> bool {
        true
    }

    /// `true` mientras el backend trabaja en segundo plano (por ejemplo, horneando un fotograma): la interfaz debe seguir
    /// repintando para recoger el resultado en `poll_events` aunque nadie toque nada.
    fn ocupado(&self) -> bool {
        false
    }
}
