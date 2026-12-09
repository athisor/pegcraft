"""Documento `scene_ir` 1.3 (con `piece`) -> la vista por pieza que usan `exportar` y `tensores` (la forma del `escena.json` del horneador anterior).

`planofmt` guarda series por pieza (matriz, opacidad, orden, profundidad, dibujo expuesto); un `scene_ir` 1.3 las trae en `piece` y en el propio nodo, asi que
el formato de plano no cambia (D1, docs/informes/paso-5-3-parte2.md). Esta funcion es el unico puente: escribe el contenido de cada pieza como activo
(`<carpeta>/<clave>.json`, direccionado por contenido) y devuelve un dict con `piezas`, `avisos`, `apilado`, `camara` y `tamano`.

Lo que el `escena.json` daba y aqui no hay (se declara, no se inventa): `orden_lista`, `razon` del orden, `recorte` por pieza (en v2 el recorte es parte de la
estructura del documento, no de una pieza), `mezcla`/`ganancia`/`color_glow`/`desenfoque` (idem: nodos `blend`, `blur`, grupos de efecto del documento).
"""
from __future__ import annotations

import json
from pathlib import Path

from ..bake2 import procedencia as PR


def en_campos(matrix):
    """`piece.matrix` `[a, b, c, d, e, f]` -> `[[a, c, e], [b, d, f]]`: las dos filas de la forma `matriz_campo` (misma convencion que `comun.descomponer`)."""
    a, b, c, d, e, f = matrix
    return [[a, c, e], [b, d, f]]


def escena_de_ir(doc: dict, avisos: list[str], carpeta_activos) -> dict:
    carpeta = Path(carpeta_activos)
    carpeta.mkdir(parents=True, exist_ok=True)
    piezas = []
    for n in PR.piezas(doc):
        p = n["piece"]
        contenido = {k: v for k, v in n.items() if k not in ("piece", "id", "transform", "mattes", "blend")}
        k = PR.clave_activo(contenido)
        dest = carpeta / f"{k}.json"
        if not dest.is_file():
            dest.write_text(json.dumps(contenido, sort_keys=True, ensure_ascii=False, separators=(",", ":")), encoding="utf-8")
        extra = p.get("extra") or {}
        piezas.append({"id": p.get("source") or p["key"], "puertos": list(p.get("ports", [])), "matriz_campo": en_campos(p["matrix"]),
                       "opacidad": float(contenido.get("opacity", 1.0)), "orden": int(p["order"]), "orden_lista": None, "z": float(p["depth"]),
                       "dibujo": f"dibujos/{k}.json", "capas": list(extra.get("artes", [])), "avisos": list(extra.get("avisos", [])), "razon": None,
                       "tvg": extra.get("dibujo")})
    c = doc["canvas"]
    return {"version": f"scene_ir-{doc['scene_ir']}", "camara": {"lienzo": [c["width"], c["height"]], "motor": "v2"}, "tamano": [c["width"], c["height"]],
            "avisos": list(avisos), "apilado": {}, "piezas": piezas}
