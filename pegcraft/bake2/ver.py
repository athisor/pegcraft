"""`pegcraft ver <escena.xstage> <fotograma> -o salida.png --motor v2`: hornea con bake2 y dibuja con `pegcraft-render scene-ir`.

No escribe junto a la escena: el `scene_ir` intermedio va a una carpeta temporal (o a `ir` si se pide) y el PNG, solo a `salida`.
"""
from __future__ import annotations

import json
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

from .. import config
from ..medir import render as _render
from .hornear import hornear


def ver(xstage, fotograma, salida, bg="gris", nodo_salida=None, ir=None, avisos_a=sys.stderr):
    """Devuelve la ruta del PNG. Sin el binario del rasterizador: SystemExit con el comando para compilarlo (se comprueba antes de hornear).
    `ir`: ruta donde dejar ademas el `scene_ir` (para depurar); `avisos_a`: donde imprimir los avisos (`None` = no imprimir)."""
    if not Path(config.EXE).is_file():
        raise SystemExit(_render.AVISO_SIN_BINARIO.format(exe=config.EXE))
    xstage = Path(xstage)
    if not xstage.is_file():
        raise SystemExit(f"no existe la escena {xstage}")
    h = hornear(xstage, int(fotograma), salida=nodo_salida, fondo=bg)
    if avisos_a is not None:
        for a in h.avisos[:20]:
            print("aviso:", a, file=avisos_a)
        if len(h.avisos) > 20:
            print(f"... y {len(h.avisos) - 20} avisos mas", file=avisos_a)
    salida = Path(salida)
    salida.parent.mkdir(parents=True, exist_ok=True)
    tmp = Path(tempfile.mkdtemp(prefix="pegcraft_ver2_"))
    try:
        ruta_ir = tmp / "scene_ir.json"
        ruta_ir.write_text(json.dumps(h.scene_ir, ensure_ascii=False), encoding="utf-8")
        if ir:
            Path(ir).parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(ruta_ir, ir)
        r = subprocess.run([str(config.EXE), "scene-ir", str(ruta_ir), "--out", str(salida)], capture_output=True, text=True)
        if r.returncode:
            raise RuntimeError(f"pegcraft-render scene-ir fallo: {r.stderr[-300:]}")
        return str(salida)
    finally:
        shutil.rmtree(tmp, ignore_errors=True)
