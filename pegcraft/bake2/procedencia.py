"""scene_ir 1.3: la procedencia (`piece`) de un documento (docs/formato/scene-ir.md §3.4).

Una pieza es un nodo que lleva `piece`: un READ (grupo), un mapa de bits (imagen) o una tarjeta de color (forma). Esta biblioteca solo conoce el contrato,
no Harmony: numera las piezas de un fotograma, las recorre en orden de pintado, descompone un documento en un ESQUELETO (la estructura, igual entre fotogramas
mientras no cambie el apilado) y en SERIES por pieza (transformacion en px, matriz de origen, orden, profundidad, contenido), y lo rearma sin perder un bit.
Es lo que usan `compilar` (plano), `planofmt`, `medir.render` y `analisis`. Solo biblioteca estandar.

El orden de recorrido (el mismo para numerar, listar y descomponer): un nodo antes que sus hijos; los hijos en su orden; las fuentes de matte despues de los hijos.
"""
from __future__ import annotations

import copy
import hashlib
import json
from typing import Iterator

# Campos de un nodo con `piece` que NO forman parte de su contenido: lo estructural queda en el esqueleto y la transformacion va en las series.
_ESTRUCTURA = ("piece", "id", "transform", "mattes", "blend")


def _hijos(n: dict) -> Iterator[dict]:
    yield from n.get("children", [])
    for m in n.get("mattes", []):
        yield m["source"]


def recorrer(nodos: list[dict]) -> Iterator[dict]:
    """Todos los nodos, en el orden de numeracion (nodo, hijos, fuentes de matte)."""
    for n in nodos:
        yield n
        yield from recorrer(list(_hijos(n)))


def piezas(doc: dict) -> list[dict]:
    """Los nodos con `piece` del documento, en orden de pintado."""
    return [n for n in recorrer(doc["layers"]) if "piece" in n]


def clave_de(fuente: str, puertos: list[int], n: int) -> str:
    """`fuente@p.q` (con `#n` si se repite en el mismo documento)."""
    k = f"{fuente}@{'.'.join(str(p) for p in puertos)}"
    return k if n == 0 else f"{k}#{n}"


def numerar(capas: list[dict]) -> int:
    """Pone `key` y `order` a cada `piece` que trae `source` y `ports` (lo emite el horneador); una fuente repetida lleva `#n`. Devuelve cuantas piezas hay."""
    vistas: dict[str, int] = {}
    total = 0
    for n in recorrer(capas):
        p = n.get("piece")
        if p is None:
            continue
        base = clave_de(p.get("source", ""), p.get("ports", []), 0)
        k = vistas.get(base, 0)
        vistas[base] = k + 1
        p["key"] = clave_de(p.get("source", ""), p.get("ports", []), k)
        p["order"] = total
        total += 1
    return total


def version_minima(doc: dict) -> float:
    """1.2 si el documento usa `image`, si no 1.1 (`light`/`divide` ya son 1.1; un documento sin ellos rinde igual con 1.1)."""
    return 1.2 if any(n.get("type") == "image" for n in recorrer(doc["layers"])) else 1.1


def sin_procedencia(doc: dict) -> dict:
    """Copia del documento sin ningun `piece` y con la version mas baja que lo admite: el que lee cualquier lector 1.2. Rinde exactamente lo mismo."""
    out = copy.deepcopy(doc)
    for n in recorrer(out["layers"]):
        n.pop("piece", None)
    out["scene_ir"] = version_minima(out)
    return out


def clave_activo(contenido: dict) -> str:
    """Clave por contenido (sha256 de su JSON canonico, 32 hex): dos piezas iguales comparten activo."""
    return hashlib.sha256(json.dumps(contenido, sort_keys=True, ensure_ascii=False, separators=(",", ":")).encode("utf-8")).hexdigest()[:32]


class PiezaIncompleta(ValueError):
    """Un `piece` sin alguno de los campos que el plano necesita (`key`, `matrix`, `order`, `depth`)."""


def _serie(n: dict) -> dict:
    p = n["piece"]
    for c in ("key", "matrix", "order", "depth"):
        if p.get(c) is None:
            raise PiezaIncompleta(f"la pieza {p.get('key') or p.get('source') or '?'} no trae `{c}`: hornear con procedencia=True")
    contenido = {k: v for k, v in n.items() if k not in _ESTRUCTURA}
    return {"key": p["key"], "source": p.get("source"), "ports": list(p.get("ports", [])), "matrix": list(p["matrix"]), "order": int(p["order"]),
            "depth": float(p["depth"]), "extra": p.get("extra") or {}, "transform": list(n["transform"]) if n.get("transform") is not None else None,
            "contenido": contenido}


def _esq(n: dict, series: list[dict]) -> dict:
    if "piece" in n:
        s = _serie(n)
        series.append(s)
        out = {"type": n["type"], "piece": {"key": s["key"]}}
        for c in ("id", "blend"):
            if c in n:
                out[c] = n[c]
        if n.get("mattes"):
            out["mattes"] = [{"source": _esq(m["source"], series), "mode": m["mode"]} for m in n["mattes"]]
        return out
    out = {k: v for k, v in n.items() if k not in ("children", "mattes")}
    if "children" in n:
        out["children"] = [_esq(c, series) for c in n["children"]]
    if n.get("mattes"):
        out["mattes"] = [{"source": _esq(m["source"], series), "mode": m["mode"]} for m in n["mattes"]]
    return out


def descomponer(doc: dict) -> tuple[dict, list[dict]]:
    """`(esqueleto, series)`. El esqueleto es el documento con cada pieza reducida a `{type, piece:{key}, id?, blend?, mattes?}` (sin transformacion ni
    contenido); `series` trae una entrada por pieza, en orden de pintado (`recorrer`), con `transform`, `matrix`, `order`, `depth`, `extra` y `contenido`."""
    series: list[dict] = []
    esq = {"scene_ir": doc["scene_ir"], "canvas": doc["canvas"], "layers": [_esq(n, series) for n in doc["layers"]]}
    return esq, series


def _rearmar(n: dict, por_clave: dict[str, dict]) -> dict:
    if "piece" in n:
        s = por_clave[n["piece"]["key"]]
        out = {"type": n["type"], **copy.deepcopy(s["contenido"])}
        for c in ("id", "blend"):
            if c in n:
                out[c] = n[c]
        if s["transform"] is not None:
            out["transform"] = list(s["transform"])
        if n.get("mattes"):
            out["mattes"] = [{"source": _rearmar(m["source"], por_clave), "mode": m["mode"]} for m in n["mattes"]]
        piece = {"key": s["key"], "ports": list(s["ports"]), "matrix": list(s["matrix"]), "order": s["order"], "depth": s["depth"], "extra": copy.deepcopy(s["extra"])}
        if s["source"] is not None:
            piece["source"] = s["source"]
        out["piece"] = piece
        return out
    out = {k: v for k, v in n.items() if k not in ("children", "mattes")}
    if "children" in n:
        out["children"] = [_rearmar(c, por_clave) for c in n["children"]]
    if n.get("mattes"):
        out["mattes"] = [{"source": _rearmar(m["source"], por_clave), "mode": m["mode"]} for m in n["mattes"]]
    return out


def rearmar(esqueleto: dict, series: list[dict]) -> dict:
    """Inversa de `descomponer`: el documento original, igual al dedo (incluidos los decimales; `piece.ports` sale siempre, como lo emite el horneador)."""
    por_clave = {s["key"]: s for s in series}
    return {"scene_ir": esqueleto["scene_ir"], "canvas": copy.deepcopy(esqueleto["canvas"]), "layers": [_rearmar(n, por_clave) for n in esqueleto["layers"]]}


def solo_piezas(doc: dict, claves: set[str] | list[str]) -> dict:
    """Documento con SOLO las piezas `claves` (por `key` o por `source`), con sus mattes y su mezcla, sobre fondo transparente. Quita lo demas del primer nivel:
    una pieza dentro de un efecto o composite conserva a su padre (el efecto sigue actuando sobre ella). Para ver una pieza sola, como `render_escena solo`."""
    claves = set(claves)

    def quiere(n: dict) -> bool:
        p = n.get("piece")
        return bool(p) and (p["key"] in claves or p.get("source") in claves)

    def podar(n: dict) -> dict | None:
        if quiere(n):
            return n
        if "children" not in n:
            return None
        hijos = [x for x in (podar(c) for c in n["children"]) if x is not None]
        if not hijos:
            return None
        out = dict(n)
        out["children"] = hijos
        return out

    capas = [x for x in (podar(n) for n in doc["layers"]) if x is not None]
    canvas = {k: v for k, v in doc["canvas"].items() if k != "background"}
    return {"scene_ir": doc["scene_ir"], "canvas": canvas, "layers": capas}
