//! `pegcraft-estudio --abrir <escena.xstage>`: los errores de apertura salen antes de abrir ninguna ventana, con su motivo.

use std::path::PathBuf;
use std::process::Command;

fn exe() -> Command {
    Command::new(env!("CARGO_BIN_EXE_pegcraft-estudio"))
}

fn escena() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../ejemplos/escena_minima/escena.xstage")
}

#[test]
fn abrir_un_xstage_que_no_existe_falla_con_el_motivo_y_sin_ventana() {
    let o = exe().args(["--abrir", "no/existe/escena.xstage"]).output().unwrap();
    assert_eq!(o.status.code(), Some(1));
    let e = String::from_utf8_lossy(&o.stderr);
    assert!(e.contains("no existe") && e.contains("escena.xstage"), "{e}");
}

#[test]
fn abrir_un_xstage_sin_python_dice_que_variable_ajustar() {
    let o = exe().args(["--abrir"]).arg(escena()).env("PEGCRAFT_PYTHON", "python_que_no_existe_pegcraft").output().unwrap();
    assert_eq!(o.status.code(), Some(1));
    let e = String::from_utf8_lossy(&o.stderr);
    assert!(e.contains("PEGCRAFT_PYTHON") && e.contains("python_que_no_existe_pegcraft"), "{e}");
}

#[test]
fn abrir_un_xstage_en_un_fotograma_fuera_de_la_escena_falla_con_el_rango() {
    let python = std::env::var("PEGCRAFT_PYTHON").unwrap_or_else(|_| "python".into());
    let raiz = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let o = exe().args(["--abrir"]).arg(escena()).args(["--frame", "99999"]).env("PEGCRAFT_PYTHON", python).env("PEGCRAFT_RAIZ", raiz).output().unwrap();
    assert_eq!(o.status.code(), Some(1), "{}", String::from_utf8_lossy(&o.stderr));
    let e = String::from_utf8_lossy(&o.stderr);
    assert!(e.contains("fuera de"), "{e}");
}
