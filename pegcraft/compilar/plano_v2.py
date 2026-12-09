"""PLANO sobre `scene_ir` 1.3 (motor v2): escritor (`compilar --motor v2`) y lector (`Plano.cuadro_ir`).

Un plano v2 guarda una secuencia de documentos `scene_ir` 1.3 (uno por fotograma, con `piece` en cada pieza) sin repetir lo que no cambia:

  esqueleto  la estructura del documento con cada pieza reducida a `{type, piece:{key}, id?, blend?, mattes?}`; se repite igual mientras el apilado no cambie
             (tabla `esqueletos`; `cuadros[i].esqueleto` la indexa)
  series     por pieza y fotograma: matriz de origen (`matrix`), transformacion en px (`px`), orden, profundidad y opacidad, como en v1 (tensores baked/exacto)
  activos    el contenido de cada pieza (formas, o la imagen) por contenido: `plano/dibujos/<clave>.json`

Es la opcion 1 de D1 (identidad de READ estable en `scene_ir`, aditiva): el formato de plano sigue guardando series por pieza. Rearmar un cuadro da el
documento horneado IGUAL AL DEDO (`bake2.procedencia.rearmar`), y se dibuja con `pegcraft-render scene-ir` o `pegcraft-gpu scene-ir`.

Layout (un plano es un directorio):
  plano/scene.json                          lo mismo que v1 (+ `x-harmony.motor = "v2"`)
  plano/anim/escena.tensores.safetensors    keys, key_interp, channel_offsets, exposure_runs, exposure_offsets, baked (F32 [F, P*12]), exacto (F64 [F, P*8]),
                                            px (F64 [F, P*6], NaN = la pieza no lleva `transform`), extras_idx (I32 [F, P]), cuadro_idx (I32 [F])
  plano/anim/escena.tensores.json           diccionario (canales, pistas, activos, piezas, columnas)
  plano/anim/escena.x-harmony.json          sidecar `x-harmony/2`: modelo {motor:"v2", scene_ir, tamano, frames, dibujos, piezas, extras, cuadros, esqueletos}
  plano/harmony/...                         residual (capa C0), igual que v1
  plano/dibujos/<clave>.json                activos
  plano/fuentes.json                        clave -> .tvg de origen (ruta relativa a la escena + sha256) por pieza
La cabecera `formato` lleva `requiere: ["scene_ir-1.3"]`: un lector que no entiende ese contrato rechaza el plano en vez de leerlo mal.
"""
from __future__ import annotations

import hashlib
import json
import math
from pathlib import Path

import numpy as np
from safetensors.numpy import save_file

from ..bake2 import procedencia as PR
from ..planofmt import comun
from . import avisos as avisos_mod
from . import residual as residual_mod

BK, EX, PX = 12, 8, 6
STD = ("PositionX", "PositionY", "Rotation", "ScaleX", "ScaleY")
REQUIERE = "scene_ir-1.3"
MOTOR = "v2"


def _jd(o):
    return json.dumps(o, sort_keys=True, ensure_ascii=False, separators=(",", ":"))


_VER: list[str] = []


def conversor():
    """Hash del codigo que produce el contenido de los activos (el lector .tvg y .plt de `sightread` y el horneador `bake2`): si cambia, cambia."""
    if not _VER:
        import sightread
        sr = Path(sightread.__file__).resolve().parent
        h = hashlib.sha256(b"plano-v2")
        for f in sorted((sr / "tvg").glob("*.py")) + sorted((sr / "plt").glob("*.py")) + sorted(Path(PR.__file__).resolve().parent.glob("*.py")):
            h.update(f.parent.name.encode())
            h.update(f.name.encode())
            h.update(f.read_bytes())
        _VER.append(h.hexdigest()[:16])
    return _VER[0]


def en_campos(matrix):
    """`matrix` de `piece` (`[a, b, c, d, e, f]`) -> `[[a, b, tx], [c, d, ty]]` (la forma de los tensores baked/exacto)."""
    a, b, c, d, e, f = matrix
    return [[a, c, e], [b, d, f]]


def a_scene_ir(m):
    """Inversa de `en_campos`."""
    (a, c, e), (b, d, f) = m
    return [a, b, c, d, e, f]


def escribir(salida, xs, frames, docs, avisos, residual=True, depurar_personal=False):
    """`docs` = {fotograma: documento scene_ir 1.3 (con `piece`)}; `avisos` = {fotograma: [avisos del horneado]}. Devuelve estadisticas."""
    out = Path(salida)
    pl = out / "plano"
    an = pl / "anim"
    dd = pl / "dibujos"
    an.mkdir(parents=True, exist_ok=True)
    dd.mkdir(parents=True, exist_ok=True)
    esc = Path(xs).parent
    frames = list(frames)
    F = len(frames)
    # ---- descomposicion de cada fotograma
    partes = {f: PR.descomponer(docs[f]) for f in frames}
    piezas, pi = [], {}
    for f in frames:
        for s in partes[f][1]:
            if s["key"] not in pi:
                pi[s["key"]] = len(piezas)
                piezas.append({"nombre": s["key"], "id": s["source"] or s["key"], "puertos": s["ports"]})
    P = len(piezas)
    claves, ci, fuentes = [], {}, {}
    baked = np.zeros((F, P * BK), np.float32)
    baked[:, 7::BK] = -1
    exacto = np.zeros((F, P * EX), np.float64)
    px = np.full((F, P * PX), np.nan, np.float64)
    ex_idx = np.full((F, P), -1, np.int32)
    cu_idx = np.zeros(F, np.int32)
    extras, ei = [], {}
    esqueletos, esi = [], {}
    cuadros, cqi = [], {}
    for fi, f in enumerate(frames):
        esq, series = partes[f]
        for s in series:
            o = pi[s["key"]]
            k = PR.clave_activo(s["contenido"])
            if k not in ci:
                ci[k] = len(claves)
                claves.append(k)
                dest = dd / f"{k}.json"
                dest.write_text(_jd(s["contenido"]), encoding="utf-8")
                rel = (s["extra"] or {}).get("dibujo")
                tv = esc / rel if rel else None
                fuentes[k] = {"tipo": (s["extra"] or {}).get("tipo"), "tvg": rel, "sha256_tvg": residual_mod.sha_archivo(tv) if tv is not None and tv.is_file() else None}
            (a, b, tx), (c, d, ty) = en_campos(s["matrix"])
            op = float(s["contenido"].get("opacity", 1.0))
            baked[fi, o * BK:(o + 1) * BK] = [a, b, tx, c, d, ty, op, ci[k], s["order"], s["depth"], 1.0, 0.0]
            exacto[fi, o * EX:(o + 1) * EX] = [a, b, tx, c, d, ty, op, s["depth"]]
            if s["transform"] is not None:
                px[fi, o * PX:(o + 1) * PX] = s["transform"]
            e = {"extra": s["extra"]}
            t = _jd(e)
            if t not in ei:
                ei[t] = len(extras)
                extras.append(e)
            ex_idx[fi, o] = ei[t]
        te = _jd(esq)
        if te not in esi:
            esi[te] = len(esqueletos)
            esqueletos.append(esq)
        c = {"avisos": avisos.get(f, []), "esqueleto": esi[te]}
        tc = _jd(c)
        if tc not in cqi:
            cqi[tc] = len(cuadros)
            cuadros.append(c)
        cu_idx[fi] = cqi[tc]
    # ---- canales Hold estandar + exposicion (D-Tab), por pieza
    keys, interp, offs, chs = [], [], [0], []
    runs, eoffs, pistas = [], [0], []
    for nom, o in pi.items():
        idx = [fi for fi in range(F) if ex_idx[fi, o] >= 0]
        if not idx:
            continue
        ff = [frames[fi] for fi in idx]
        comps = [comun.descomponer([[baked[fi, o * BK + 0], baked[fi, o * BK + 1], baked[fi, o * BK + 2]],
                                    [baked[fi, o * BK + 3], baked[fi, o * BK + 4], baked[fi, o * BK + 5]]]) for fi in idx]
        for a_ in STD:
            for kf in comun.claves_hold(ff, [float(c[a_]) for c in comps])["keyframes"]:
                keys.append([kf["time"], kf["value"], 0, 0, 0, 0])
                interp.append(0)
            offs.append(len(keys))
            chs.append({"path": ["mundo", nom], "attribute": a_})
        for s_, n_, d_ in comun.runs(ff, [int(baked[fi, o * BK + 7]) for fi in idx]):
            runs.append([s_, n_, d_])
        eoffs.append(len(runs))
        pistas.append({"path": ["mundo", nom], "level": piezas[o]["id"]})
    t = {"keys": np.array(keys, np.float64).reshape(-1, 6), "key_interp": np.array(interp, np.uint8), "channel_offsets": np.array(offs, np.uint32),
         "exposure_runs": np.array(runs, np.uint32).reshape(-1, 3), "exposure_offsets": np.array(eoffs, np.uint32), "baked": baked, "exacto": exacto, "px": px,
         "extras_idx": ex_idx, "cuadro_idx": cu_idx}
    save_file(t, str(an / "escena.tensores.safetensors"))
    json.dump({"canales": chs, "pistas_exposicion": pistas, "dibujos": claves,
               "baked": {"frames": frames, "piezas": [p["nombre"] for p in piezas], "columnas": BK, "dtype": "F32",
                         "por_pieza": ["a", "b", "tx", "c", "d", "ty", "opacidad", "dibujo", "orden", "z", "visible", "relleno"]},
               "exacto": {"columnas": EX, "dtype": "F64", "por_pieza": ["a", "b", "tx", "c", "d", "ty", "opacidad", "z"]},
               "px": {"columnas": PX, "dtype": "F64", "por_pieza": ["a", "b", "c", "d", "e", "f"], "nota": "transform de scene_ir; NaN = la pieza no lleva transform"}},
              open(an / "escena.tensores.json", "w", encoding="utf-8"), ensure_ascii=False, separators=(",", ":"))
    d0 = docs[frames[0]]["canvas"]
    modelo = {"motor": MOTOR, "scene_ir": docs[frames[0]]["scene_ir"], "tamano": [d0["width"], d0["height"]], "frames": frames, "dibujos": claves,
              "piezas": piezas, "extras": extras, "cuadros": cuadros, "esqueletos": esqueletos,
              "unidades_matriz": "mu: campos x K de la escena, antes de la camara (la matriz que baked/exacto guardan; no son los campos de v1)"}
    res = None
    fps = 24.0
    conv = conversor()
    if residual and Path(xs).is_file():
        res = residual_mod.escribir_harmony(pl, xs, depurar_personal)
        fps = res["fps"] or 24.0
        side = {"esquema": "x-harmony/2", "modelo": modelo, "origen": dict(res["origen"], conversor=conv), "residual": res["residual"]}
    else:
        side = {"esquema": "x-harmony/2", "modelo": modelo, "origen": {"escena": Path(xs).name, "conversor": conv}, "residual": None}
    textos = [a for c in cuadros for a in c["avisos"]]
    side["formato"] = {"version": 4, "capas": ["C1"] + (["C0"] if res is not None else []), "requiere": [REQUIERE],
                       "avisos": avisos_mod.recuento(textos)}
    json.dump(side, open(an / "escena.x-harmony.json", "w", encoding="utf-8"), ensure_ascii=False, separators=(",", ":"))
    ident = {"position": [0.0, 0.0], "pivot": [0.0, 0.0], "rotation": 0.0, "scale": [1.0, 1.0], "shear": [0.0, 0.0]}
    json.dump({"timing": {"frames": F, "frame_start": frames[0], "frame_start_global": frames[0], "fps": fps}, "camera": ident, "background": None,
               "props": [], "characters": [], "overlays": [], "library": {"path": "."},
               "x-harmony": {"esquema": "x-harmony/2", "motor": MOTOR, "origen": {"escena": Path(xs).name}, "sidecar": "anim/escena.x-harmony.json"}},
              open(pl / "scene.json", "w", encoding="utf-8"), indent=1, ensure_ascii=False)
    json.dump({"nota": "activos = contenido de la pieza (formas o imagen) derivado del .tvg; el .tvg es la fuente (solo lectura)", "escena": Path(xs).name,
               "dibujos": fuentes}, open(pl / "fuentes.json", "w", encoding="utf-8"), indent=1, ensure_ascii=False)
    return {"motor": MOTOR, "piezas": P, "frames": F, "dibujos": len(claves), "extras": len(extras), "cuadros": len(cuadros), "esqueletos": len(esqueletos),
            **({"residual": {k: v for k, v in res.items() if k not in ("origen", "residual")}} if res else {})}


def cuadro_ir(plano, n):
    """Documento `scene_ir` 1.3 del fotograma `n` de un `Plano` v2 (sin .xstage ni .tvg), igual al que se horneo."""
    S, T = plano.S, plano.T
    i = plano.fi[n]
    P = len(S["piezas"])
    b = T["baked"][i].reshape(P, BK)
    e = T["exacto"][i].reshape(P, EX)
    p6 = T["px"][i].reshape(P, PX)
    eidx = T["extras_idx"][i]
    series = []
    for o in range(P):
        if eidx[o] < 0:
            continue
        pz = S["piezas"][o]
        (a, bb, tx), (c, d, ty) = [[float(e[o, 0]), float(e[o, 1]), float(e[o, 2])], [float(e[o, 3]), float(e[o, 4]), float(e[o, 5])]]
        t = None if math.isnan(p6[o, 0]) else [float(x) for x in p6[o]]
        series.append({"key": pz["nombre"], "source": pz["id"], "ports": pz["puertos"], "matrix": a_scene_ir([[a, bb, tx], [c, d, ty]]), "order": int(b[o, 8]),
                       "depth": float(e[o, 7]), "extra": S["extras"][int(eidx[o])]["extra"], "transform": t,
                       "contenido": plano.activo(S["dibujos"][int(b[o, 7])])})
    cu = S["cuadros"][int(T["cuadro_idx"][i])]
    return PR.rearmar(S["esqueletos"][cu["esqueleto"]], series)


def avisos_de(plano, n):
    """Avisos del horneado del fotograma `n`."""
    return plano.S["cuadros"][int(plano.T["cuadro_idx"][plano.fi[n]])]["avisos"]
