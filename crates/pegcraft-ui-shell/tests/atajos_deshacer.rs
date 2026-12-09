//! Ctrl+Z / Ctrl+Y / Ctrl+Mayus+Z solo emiten el comando si hay algo que deshacer o rehacer (como el menu y la barra).

mod comun;

use comun::{cuenta, hay, Banco};
use egui::{Key, Modifiers};
use pegcraft_ui_contract::UiCommand;

fn con_un_paso() -> Banco {
    let mut b = Banco::nuevo();
    b.dispatch(UiCommand::UpdateSwatchRgba { palette_id: "pal_main".into(), swatch_id: "sw_body".into(), rgba: [255, 0, 0, 255], commit: true });
    assert!(b.snap().undo_state.can_undo && !b.snap().undo_state.can_redo);
    b.tomar();
    b
}

#[test]
fn sin_pasos_los_atajos_no_envian_nada() {
    let mut b = Banco::nuevo();
    assert!(!b.snap().undo_state.can_undo && !b.snap().undo_state.can_redo);
    b.tomar();
    b.tecla(Key::Z, Modifiers::COMMAND);
    b.tecla(Key::Y, Modifiers::COMMAND);
    b.tecla(Key::Z, Modifiers::COMMAND | Modifiers::SHIFT);
    assert!(!hay(&b.todos, "Undo") && !hay(&b.todos, "Redo"), "{:?}", b.todos);
}

#[test]
fn con_un_paso_ctrl_z_deshace_y_ctrl_y_o_ctrl_mayus_z_rehacen() {
    let mut b = con_un_paso();
    // todavia no hay nada que rehacer: Ctrl+Y no envia
    b.tecla(Key::Y, Modifiers::COMMAND);
    assert!(!hay(&b.todos, "Redo"), "{:?}", b.todos);
    b.tecla(Key::Z, Modifiers::COMMAND);
    assert_eq!(cuenta(&b.todos, "Undo"), 1, "{:?}", b.todos);
    assert!(b.snap().undo_state.can_redo && !b.snap().undo_state.can_undo);
    // ya no hay que deshacer
    b.tecla(Key::Z, Modifiers::COMMAND);
    assert_eq!(cuenta(&b.todos, "Undo"), 1, "{:?}", b.todos);
    b.tecla(Key::Y, Modifiers::COMMAND);
    assert_eq!(cuenta(&b.todos, "Redo"), 1, "{:?}", b.todos);
    b.tecla(Key::Z, Modifiers::COMMAND);
    b.tecla(Key::Z, Modifiers::COMMAND | Modifiers::SHIFT);
    assert_eq!(cuenta(&b.todos, "Redo"), 2, "{:?}", b.todos);
}
