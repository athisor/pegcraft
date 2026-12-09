"""Horneador v2 (sala limpia): `.xstage` + fotograma -> `scene_ir`, sobre `Evaluador(escena, modo="harmony")` y reglas medidas con id.

    from pegcraft.bake2 import hornear
    h = hornear("escena.xstage", 1)         # Horneado(scene_ir, avisos, resumen)
    # python -m pegcraft ver escena.xstage 1 -o salida.png --motor v2

Paso 3a del plan: camara -> px (C01-C04), apilado (Z01, Z02), COLOR_CARD (CC01) y READ con dibujos vectoriales simples.
Paso 3b: mattes y recortes. Paso 3c: modos de mezcla, GLOW, desenfoques y BurnIn (`efectos.py`, `apilado_fx.py`, `texto.py`).
Documentacion: docs/informes/paso-3a-horneador-v2.md, paso-3b-mattes.md y paso-3c-efectos.md.
"""
from .hornear import Horneado, hornear

__all__ = ["Horneado", "hornear"]
