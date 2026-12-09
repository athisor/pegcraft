"""Dibujo visible de un READ en un fotograma (R11).

Cadena de resolución: ``attrs/drawing/element@col`` -> columna de exposición -> (nombre del dibujo, id de elemento)
-> ``<element>`` por id (P18, P20, P30). Solo biblioteca estándar; solo lectura.

Ruta del archivo (EL01, observada): ``elements/<elementFolder>/<elementName>-<dibujo>.tvg``. Si ese archivo no existe junto a la escena y sí
existe ``<carpeta>/<carpeta>-<dibujo>.tvg`` (la ruta que armaba el lector antes), se usa esa y ``aviso`` lo dice.
"""
from __future__ import annotations

from dataclasses import dataclass
from pathlib import Path

from ..rutas import buscar as _buscar

__all__ = ["DibujoRef", "dibujo_de"]


@dataclass(slots=True, frozen=True)
class DibujoRef:
    """Dibujo expuesto: ``ruta_relativa`` = ``elements/<carpeta>/<elemento>-<dibujo>.tvg`` (EL01); ``aviso`` no vacío si se usó el respaldo."""
    elemento_id: int
    elemento: str
    carpeta: str
    dibujo: str
    ruta_relativa: str
    aviso: str = ""


def _ruta_tvg(escena, nombre: str, carpeta: str, dib: str) -> tuple[str, str]:
    """(ruta relativa, aviso). Por omisión ``<carpeta>/<nombre>-<dib>.tvg``; el respaldo ``<carpeta>/<carpeta>-<dib>.tvg`` solo si el primero
    no existe en disco y el segundo sí."""
    principal = f"elements/{carpeta}/{nombre}-{dib}.tvg"
    if nombre == carpeta:
        return principal, ""
    base = getattr(escena, "ruta", None)
    if base is None:
        return principal, ""
    base = Path(base).parent
    if _buscar(base, principal) is not None:
        return principal, ""
    vieja = f"elements/{carpeta}/{carpeta}-{dib}.tvg"
    if _buscar(base, vieja) is not None:
        return vieja, f"EL01: no existe {principal}; se usa {vieja}"
    return principal, ""


def dibujo_de(escena, ruta, f) -> DibujoRef | None:
    """Dibujo del READ ``ruta`` en el fotograma ``f``; ``None`` si no hay columna, celda vacía o elemento inexistente."""
    el = escena.atributo_elem(ruta, "drawing", "element")
    if el is None:
        return None
    nombre_col = el.get("col")
    if not nombre_col:
        return None
    try:
        col = escena.columnas[nombre_col]
    except KeyError:
        return None
    fn = getattr(col, "dibujo", None)
    if fn is None:
        return None
    r = fn(f)
    if not r:
        return None
    dib, eid = r
    elem = escena.elementos.get(eid)
    if elem is None:
        return None
    carpeta = elem.carpeta or elem.nombre
    ruta_rel, aviso = _ruta_tvg(escena, elem.nombre, carpeta, str(dib))
    return DibujoRef(int(eid), elem.nombre, carpeta, str(dib), ruta_rel, aviso)
