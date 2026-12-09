"""Analisis de UNA escena con el horneador v2 (`bake2`): que hay en ella que pegcraft no conoce o no soporta.

Mismo contrato que `escena.analizar_escena` (`hallazgos`: {categoria, clave, n, nodos, fotogramas, ejemplo}; `clave` estable entre escenas), pero lo no
soportado sale de DOS fuentes propias de `bake2`, no de modelos internos del horneador anterior:

  1. las tablas: un tipo de nodo que no esta en `bake2.constantes.TIPOS_MODELADOS` (construida desde sus propias tablas; la prueba de cobertura de
     `tests/test_analisis_v2.py` comprueba que no le falta ninguno que `bake2` consulte) es `nodo_tipo_no_soportado`;
  2. los avisos de `bake2.hornear(...)`: todo lo que el horneador no traduce, no mide o extrapola queda en `Horneado.avisos` y aqui se clasifica por el id
     de su regla (`C01`, `BL01`, `DF02`...). Nada se descarta en silencio (lo no clasificado cae en `aviso_otro`).

Lo demas es del lector y no cambia: columnas opacas, atributos fuera de su defecto que ninguna etapa lee, avisos del evaluador y de la escena. Nada se escribe.
"""
from __future__ import annotations

import contextlib
import io
import re
import time
from pathlib import Path

from .escena import (MAX_TVG, _Acum, _Etapa, _atributos_no_leidos, _cerrar, _corto, _espiar, elegir_fotogramas, normalizar)

_RX_NODO = re.compile(r"(Top/[\w\-./ ]+?)(?=[\s:;,)]|$)")
_RX_CRUCE = re.compile(r"^(\S+): (\d+) nodo\(s\) en el camino de la imagen se cruzan")

# id de regla (prefijo del aviso) -> categoria
_POR_REGLA = (
    (re.compile(r"^C0\d"), "matriz_aviso"),                                         # camara: C01-C04
    (re.compile(r"^(Z0\d|M0\d|CU0\d|LS0\d|V0\d|AP01|P01|WR01)"), "apilado_aviso"),  # apilado, recortes y varios WRITE
    (re.compile(r"^(BM|BL|GL|BI|TX)\d"), "efecto_no_soportado"),                    # mezcla, desenfoques, luz, BurnIn, texto
    (re.compile(r"^(DF|DC|MZ)\d"), "deformador_no_soportado"),                      # deformadores
    (re.compile(r"^(BMP|CO)\d"), "efecto_no_soportado"),                            # mapas de bits, filtro por color
    (re.compile(r"^(GR|PL)\d"), "plt_no_reconocido"),                               # degradados y paletas
)
_RX_ID = re.compile(r"^([A-Z]{1,3}\d{2}[a-z]?)(?![A-Za-z0-9])")


def clasificar_aviso(texto: str):
    """`(categoria, clave)` de un aviso de `bake2` o del lector."""
    t = str(texto)
    m = _RX_CRUCE.match(t)
    if m:
        return "nodo_tipo_no_soportado", m.group(1)
    if t.startswith("lector: "):
        return "escena_aviso", normalizar(t[8:])
    m = _RX_ID.match(t)
    if m:
        for rx, cat in _POR_REGLA:
            if rx.match(m.group(1)):
                return cat, normalizar(t)
        return "aviso_otro", normalizar(t)
    if t.startswith("dibujo ilegible"):
        return "tvg_no_reconocido", normalizar(t)
    if t.startswith("dibujo ausente"):
        return "dibujo_faltante", "tvg inexistente en disco"
    if t.startswith("dibujo "):
        return "plt_no_reconocido", normalizar(t)
    if re.match(r"^(ciclo en el grafo|grupo \S+ sin salida|\d+ nodos \S+ encendidos|la escena no tiene)", t):
        return "apilado_aviso", normalizar(t)
    return "aviso_otro", normalizar(t)


def _desde_aviso(ac: _Acum, texto: str, f: int | None, fuente: str = "") -> None:
    cat, clave = clasificar_aviso(texto)
    m = _RX_NODO.search(str(texto))
    ac.add(cat, clave, nodo=(m.group(1) if m else None), f=f, ejemplo=f"[{fuente}] {texto}" if fuente else texto)


def analizar_escena(xstage, fotogramas="muestra", max_tvg: int = MAX_TVG) -> dict:
    """Analiza una escena con `bake2`. No lanza (salvo KeyboardInterrupt): lo que falla queda como hallazgo `error_lectura`."""
    from sightread.lector import Evaluador, abrir
    from sightread.lector.columnas.opaca import ColOpaca, TIPOS_CONOCIDOS_OPACOS
    from sightread.lector.escena import limpiar_cache
    from ..bake2 import constantes as K
    from ..bake2.hornear import hornear

    t_ini = time.perf_counter()
    ac, T = _Acum(), {}
    xs = str(xstage)
    info = {"escena": xs, "n_fotogramas": None, "fotogramas": [], "nodos": None, "motor": "v2"}
    sensibles: set[str] = set(Path(xs).parts) | {Path(xs).stem}
    limpiar_cache()
    err = io.StringIO()
    with contextlib.redirect_stderr(err), _espiar() as leidos:
        e = None
        with _Etapa(ac, T, "abrir"):
            e = abrir(xs)
            info["n_fotogramas"] = e.n_fotogramas
            info["nodos"] = len(e.nodos)
            info["harmony"] = " build ".join(x for x in (e.raiz.get("version"), e.raiz.get("build")) if x) or None
            for n in e.nodos.values():
                sensibles.add(n.nombre)
                sensibles.update(n.ruta.split("/"))
            sensibles.update(str(c) for c in e.columnas)
            for el in e.elementos.values():
                sensibles.update(x for x in (el.nombre, el.carpeta) if x)
            for a in e.avisos:
                ac.add("escena_aviso", normalizar(a), ejemplo=a)
        if e is None:
            info["sensibles"] = sorted(sensibles)
            return _cerrar(info, ac, T, t_ini)

        with _Etapa(ac, T, "tipos"):                                   # la tabla propia de bake2
            for ruta, n in e.nodos.items():
                if n.tipo not in K.TIPOS_MODELADOS:
                    ac.add("nodo_tipo_no_soportado", n.tipo, nodo=ruta, ejemplo=f"{n.tipo} en {ruta}")
        with _Etapa(ac, T, "columnas"):
            for a in e.columnas.avisos:
                ac.add("columna_aviso", normalizar(a), ejemplo=a)
            for nombre in list(e.columnas):
                try:
                    col = e.columnas[nombre]
                except Exception as ex:  # noqa: BLE001
                    ac.add("error_lectura", f"columna: {_corto(ex)}", nodo=nombre, ejemplo=str(ex))
                    continue
                if isinstance(col, ColOpaca):
                    motivo = f" ({TIPOS_CONOCIDOS_OPACOS[col.tipo]})" if col.tipo in TIPOS_CONOCIDOS_OPACOS else ""
                    motivo_txt = re.sub(r"\((\w+): [^)]*\)", r"(\1)", "; ".join(col.avisos))
                    extra = "" if (col.tipo in TIPOS_CONOCIDOS_OPACOS and not col.avisos) else ": " + normalizar(motivo_txt)
                    ac.add("columna_opaca", f"tipo {col.tipo}{motivo}{extra}", nodo=nombre, ejemplo="; ".join(col.avisos) or None)

        try:
            fr = elegir_fotogramas(e.n_fotogramas, fotogramas)
        except ValueError:
            fr = elegir_fotogramas(e.n_fotogramas, "muestra")
        info["fotogramas"] = fr
        ev = None
        evaluados: set[str] = set()
        with _Etapa(ac, T, "evaluador"):
            ev = Evaluador(e, modo="harmony")
        for f in fr:
            with _Etapa(ac, T, "hornear", f):                           # los avisos de bake2: todo lo que no traduce
                h = hornear(xs, f)
                for a in h.avisos:
                    _desde_aviso(ac, a, f, "bake2")
            if ev is not None:
                with _Etapa(ac, T, "evaluar", f):                       # lo que hornear evalua (PEG y READ con dibujo), para juzgar los atributos no leidos
                    for r in ev.nodos(f, tipos=("PEG", "StaticConstraint"), solo_con_dibujo=False) + ev.nodos(f, tipos=("READ",), solo_con_dibujo=True):
                        evaluados.add(r["ruta"])
        with _Etapa(ac, T, "evaluador_avisos"):
            if ev is not None:
                for a in ev.avisos:
                    _desde_aviso(ac, a, None, "evaluador")
            for nombre in list(e.columnas):
                col = e.columnas[nombre]
                if not isinstance(col, ColOpaca):
                    for a in col.avisos:
                        ac.add("columna_aviso", normalizar(a), nodo=nombre, ejemplo=a)
        with _Etapa(ac, T, "atributos"):
            _atributos_no_leidos(ac, e, leidos, evaluados)
    info["sensibles"] = sorted(sensibles)
    return _cerrar(info, ac, T, t_ini)
