"""Llamadas al crate pegcraft-render (el binario se compila aparte: cargo build --release --manifest-path crates/pegcraft-render/Cargo.toml).

Solo documentos `scene_ir` (`docs/formato/scene-ir.md`, el del horneador `bake2`): `renderizar_ir` y `renderizar_pieza_sola_ir`. El modo `escena.json` del
horneador anterior se retiro (decision D10, 30-11-2026)."""
import json, subprocess
from pathlib import Path
from ..config import EXE

AVISO_SIN_BINARIO = ("falta el rasterizador {exe}. Compilalo desde la raiz del repositorio con: "
                     "cargo build --release --manifest-path crates/pegcraft-render/Cargo.toml  (o apunta PEGCRAFT_EXE a un binario existente)")


def renderizar_ir(scene_ir_json, png, bg="gris", lento=False):
    """Renderiza un documento `scene_ir` a png con `pegcraft-render scene-ir` (el tamano de la salida es el del lienzo del documento). `bg`: `gris` deja el
    fondo que trae el documento; `transparente` lo quita. `lento`: el rasterizador de referencia. Devuelve la ruta del png."""
    import tempfile
    if not Path(EXE).is_file():
        raise SystemExit(AVISO_SIN_BINARIO.format(exe=EXE))
    entrada = Path(scene_ir_json)
    tmp = None
    if bg == "transparente":
        doc = json.loads(entrada.read_text(encoding="utf-8"))
        if "background" in doc["canvas"]:
            del doc["canvas"]["background"]
            tmp = Path(tempfile.mkdtemp(prefix="pegcraft_ir_")) / entrada.name       # una fuente `path` de imagen no se resuelve desde aqui: bake2 las emite embebidas (`rgb`)
            tmp.write_text(json.dumps(doc), encoding="utf-8")
            entrada = tmp
    try:
        cmd = [str(EXE), "scene-ir", str(entrada), "--out", str(png)] + (["--lento"] if lento else [])
        r = subprocess.run(cmd, capture_output=True, text=True)
        if r.returncode:
            raise RuntimeError(f"pegcraft-render scene-ir fallo: {r.stderr[-300:]}")
    finally:
        if tmp is not None:
            import shutil
            shutil.rmtree(tmp.parent, ignore_errors=True)
    return str(png)


def renderizar_pieza_sola_ir(scene_ir_json, claves, png):
    """Render (fondo transparente) de las piezas `claves` (su `piece.key` o su `piece.source`) de un documento `scene_ir` 1.3; `None` si no hay ninguna.
    El documento tiene que traer `piece` (`hornear(..., procedencia=True)`)."""
    from ..bake2 import procedencia as PR
    doc = json.loads(Path(scene_ir_json).read_text(encoding="utf-8"))
    solo = PR.solo_piezas(doc, set(claves))
    if not PR.piezas(solo):
        return None
    tmp = Path(png).with_suffix(".ir.json")
    tmp.write_text(json.dumps(solo), encoding="utf-8")
    return renderizar_ir(tmp, png, "transparente")
