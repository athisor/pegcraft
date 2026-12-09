//! Backend minimo de la guia `docs/guia-backend-ui.md`: un contador de cuadros que implementa `StudioBackend`.
//! Se verifica con `cargo test -p pegcraft-ui-contract --examples`.

use pegcraft_ui_contract::{CommandResult, StudioBackend, StudioSnapshot, UiCommand};

struct Contador {
    snap: StudioSnapshot,
}

impl Contador {
    fn nuevo() -> Self {
        let mut snap = StudioSnapshot::empty("contador", 64, 36);
        snap.scene_meta.stop_frame = 24;
        Contador { snap }
    }
}

impl StudioBackend for Contador {
    fn snapshot(&self) -> &StudioSnapshot {
        &self.snap
    }

    fn dispatch(&mut self, cmd: UiCommand) -> CommandResult {
        let m = &mut self.snap.scene_meta;
        match cmd {
            UiCommand::SetFrame(f) if (m.start_frame..=m.stop_frame).contains(&f) => {
                let cambio = m.current_frame != f;
                m.current_frame = f;
                if cambio { CommandResult::Applied } else { CommandResult::Unchanged }
            }
            UiCommand::SetFrame(f) => CommandResult::Rejected(format!("cuadro {f} fuera de rango")),
            UiCommand::StepFrame(d) => {
                let nuevo = (m.current_frame as i64 + d as i64).clamp(m.start_frame as i64, m.stop_frame as i64) as u32;
                let cambio = nuevo != m.current_frame;
                m.current_frame = nuevo;
                if cambio { CommandResult::Applied } else { CommandResult::Unchanged }
            }
            otro => CommandResult::Rejected(format!("{} no esta implementado", otro.variant_name())),
        }
    }
}

fn main() {
    let mut b = Contador::nuevo();
    println!("{:?}", b.dispatch(UiCommand::StepFrame(1)));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn el_ejemplo_de_la_guia_cumple_el_contrato() {
        let mut b = Contador::nuevo();
        assert!(b.dispatch(UiCommand::StepFrame(3)).is_applied());
        assert_eq!(b.snapshot().scene_meta.current_frame, 4);
        assert!(b.dispatch(UiCommand::SetFrame(99)).is_rejected());
        assert!(b.dispatch(UiCommand::Undo).is_rejected());
        assert_eq!(b.snapshot().scene_meta.current_frame, 4, "un rechazo no cambia el estado");
    }
}
