"""Recolector de ciclos en pausa mientras se construyen muchos objetos pequeños (nodos, puntos, curvas).

Construir una escena grande crea millones de objetos que no forman ciclos; cada pasada completa del recolector recorre además todo el árbol XML ya
cargado, y eso llegaba a ser más de un tercio del tiempo. Pausarlo no cambia ningún resultado. Solo se reactiva si estaba activo al entrar
(si el llamador ya lo había desactivado, queda como estaba), y las entradas anidadas no lo reactivan antes de tiempo.
"""
from __future__ import annotations

import gc
from contextlib import contextmanager


@contextmanager
def sin_recoleccion():
    activo = gc.isenabled()
    if activo:
        gc.disable()
    try:
        yield
    finally:
        if activo:
            gc.enable()
