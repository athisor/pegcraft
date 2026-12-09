"""Analisis de UNA escena: que hay en ella que pegcraft no conoce o no soporta.

Barato a proposito: lee la estructura completa (nodos, columnas, atributos), evalua una MUESTRA de fotogramas (por omision primero, medio y ultimo) con las mismas
etapas del horneado de `bake2` (evaluador, tablas de tipos y avisos del horneado) pero SIN dibujar, y decodifica una vez cada .tvg y cada
.plt que esos fotogramas usan. Nada se escribe. Una etapa que revienta no detiene las demas: queda como `error_lectura`.

`analizar_escena(xstage, fotogramas="muestra") -> dict` con `hallazgos`: lista de {categoria, clave, n, nodos[], fotogramas[], ejemplo}.
`clave` es estable entre escenas (numeros y rutas normalizados), para poder agrupar un lote.
"""
from __future__ import annotations

import contextlib
import re
import sys
import time
from collections import defaultdict

sys.dont_write_bytecode = True

MAX_TVG = 600            # tope de .tvg distintos que se decodifican por escena (la lectura de dibujos es lo mas caro)
MAX_EJEMPLOS = 6

# Tipos cuyos atributos se leen por fuera de Escena.atributo_elem (los deformadores y la cadena de deformacion hacen `elem.find` directo): no se les puede decir «no leido».
LEIDOS_DIRECTO = frozenset({"OffsetModule", "CurveModule", "DeformationCompositeModule", "KinematicOutputModule", "TransformationSwitch", "PointConstraint2"})


# ------------------------------------------------------------------ normalizacion
_RX_RUTA = re.compile(r"(?:\.{0,2}[A-Za-z]:)?[\w\-.]*(?:[\\/][\w\-.]+)+")
_RX_NUM = re.compile(r"(?<![\w.])-?\d+(?:\.\d+)?(?:e-?\d+)?(?![\w])")
_RX_HEX = re.compile(r"\b[0-9a-fA-F]{16}\b")
_RX_CORCH = re.compile(r"\[[^\]]*\]")


def normalizar(texto: str, largo: int = 110) -> str:
    """Texto sin rutas de nodo, ids hex, numeros ni listas de ejemplos: la parte que no cambia entre escenas."""
    t = str(texto).replace("\n", " ")
    t = _RX_CORCH.sub("[...]", t)
    t = _RX_RUTA.sub("<ruta>", t)
    t = _RX_HEX.sub("<id>", t)
    t = _RX_NUM.sub("N", t)
    t = re.sub(r"\s+", " ", t).strip(" :;,")
    return t[:largo]


class _Acum:
    """Acumula hallazgos de una escena agrupados por (categoria, clave)."""

    def __init__(self):
        self.d: dict[tuple[str, str], dict] = {}

    def add(self, categoria: str, clave: str, nodo: str | None = None, f: int | None = None, ejemplo: str | None = None, n: int = 1):
        h = self.d.setdefault((categoria, clave), {"nodos": [], "fotogramas": set(), "ejemplo": None, "extra": 0})
        if nodo is not None and nodo not in h["nodos"]:
            h["nodos"].append(nodo)
        if nodo is None:
            h["extra"] = max(h["extra"], n)
        if f is not None:
            h["fotogramas"].add(f)
        if h["ejemplo"] is None and ejemplo:
            h["ejemplo"] = str(ejemplo)[:300]

    def lista(self) -> list[dict]:
        out = []
        for (cat, clave), h in sorted(self.d.items()):
            out.append({"categoria": cat, "clave": clave, "n": max(len(h["nodos"]), h["extra"], 1), "nodos": h["nodos"][:MAX_EJEMPLOS],
                        "fotogramas": sorted(h["fotogramas"])[:12], "ejemplo": h["ejemplo"]})
        return out


def _corto(ex: BaseException) -> str:
    """Solo el TIPO de la excepcion: la clave del hallazgo no lleva el mensaje (puede traer rutas o nombres); el mensaje va en `ejemplo`."""
    return type(ex).__name__


class _Etapa:
    """`with etapa("nombre"):` mide el tiempo y convierte cualquier excepcion (incluido SystemExit, que usa el apilado) en un hallazgo error_lectura."""

    def __init__(self, ac: _Acum, tiempos: dict, nombre: str, f: int | None = None):
        self.ac, self.t, self.nombre, self.f = ac, tiempos, nombre, f

    def __enter__(self):
        self.t0 = time.perf_counter()
        return self

    def __exit__(self, tp, ex, tb):
        self.t[self.nombre] = self.t.get(self.nombre, 0.0) + time.perf_counter() - self.t0
        if ex is None or isinstance(ex, KeyboardInterrupt):
            return False
        self.ac.add("error_lectura", f"{self.nombre}: {_corto(ex)}", f=self.f, ejemplo=f"{type(ex).__name__}: {ex}")
        return True


# ------------------------------------------------------------------ espia de atributos
@contextlib.contextmanager
def _espiar():
    """Registra cada `Escena.atributo_elem(ruta, *claves)` (por ahi pasan atributo(), el evaluador y los conectores)."""
    from sightread.lector.escena import Escena
    leidos: dict[str, set[str]] = defaultdict(set)
    orig = Escena.atributo_elem

    def espia(self, ruta, *claves):
        if claves:
            try:
                leidos[self.ruta_norm(ruta)].add("/".join(str(c).strip("/") for c in claves))
            except Exception:  # noqa: BLE001 - el espia nunca debe romper la lectura
                pass
        return orig(self, ruta, *claves)

    Escena.atributo_elem = espia
    try:
        yield leidos
    finally:
        Escena.atributo_elem = orig


def _hojas(el, pre=""):
    for ch in el:
        p = f"{pre}/{ch.tag}" if pre else ch.tag
        if ch.get("val") is not None or ch.get("col") is not None:
            yield p, ch
        yield from _hojas(ch, p)


def _fuera_de_defecto(ch) -> bool:
    if ch.get("col"):
        return True
    d, v = ch.get("defaultValue"), ch.get("val")
    if d is None or v is None:
        return False
    try:
        return abs(float(v) - float(d)) > 1e-9
    except ValueError:
        return v != d


TRANSFORMADORES_EVALUADOS = frozenset({"PEG", "READ", "StaticConstraint"})     # sus canales los lee el Evaluador, y solo de los nodos que llega a evaluar


def _atributos_no_leidos(ac: _Acum, e, leidos: dict[str, set[str]], evaluados: set[str]) -> None:
    """`evaluados`: rutas cuya especificacion de canales armo el Evaluador (un READ sin dibujo en la muestra no se evalua aunque otra etapa lo toque)."""
    for ruta, n in e.nodos.items():
        if n.tipo in LEIDOS_DIRECTO:
            continue
        lei = leidos.get(ruta)
        if not lei:            # nodo que ninguna etapa visito (fuera de las cadenas de los READ): no se juzga
            continue
        if n.tipo in TRANSFORMADORES_EVALUADOS and ruta not in evaluados:
            continue
        a = n.elem.find("attrs")
        if a is None:
            continue
        for p, ch in _hojas(a):
            if not _fuera_de_defecto(ch):
                continue
            if any(p == r or p.startswith(r + "/") or r.startswith(p + "/") for r in lei):
                continue
            ac.add("atributo_no_leido", f"{n.tipo}.{p}", nodo=ruta, ejemplo=f"val={ch.get('val')} defaultValue={ch.get('defaultValue')} col={ch.get('col')}")


# ------------------------------------------------------------------ fotogramas
def elegir_fotogramas(n: int, spec="muestra") -> list[int]:
    n = max(1, int(n))
    if spec in (None, "", "muestra"):
        return sorted({1, (n + 1) // 2, n})
    if spec == "todos":
        return list(range(1, n + 1))
    if isinstance(spec, (list, tuple)):
        return [f for f in sorted({int(x) for x in spec}) if 1 <= f <= n]
    s = str(spec)
    if ":" in s:
        a, b = s.split(":", 1)
        return list(range(max(1, int(a)), min(n, int(b)) + 1))
    return [f for f in sorted({int(x) for x in s.split(",") if x.strip()}) if 1 <= f <= n]


# ------------------------------------------------------------------ analisis
def analizar_escena(xstage, fotogramas="muestra", max_tvg: int = MAX_TVG) -> dict:
    """Analiza una escena. No lanza (salvo KeyboardInterrupt): lo que falla queda como hallazgo `error_lectura`.
    Lo no soportado sale de las tablas y los avisos de `bake2` (`escena_v2.py`)."""
    from .escena_v2 import analizar_escena as v2
    return v2(xstage, fotogramas, max_tvg)


def _cerrar(info: dict, ac: _Acum, T: dict, t_ini: float) -> dict:
    info["hallazgos"] = ac.lista()
    info["t_s"] = round(time.perf_counter() - t_ini, 3)
    info["etapas_s"] = {k: round(v, 3) for k, v in T.items()}
    return info


