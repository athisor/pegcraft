"""Censo de robustez: intenta leer con la API pública de sightread cada `.xstage`, `.tvg` y `.plt` de unas carpetas y anota qué pasó.

Por cada archivo escribe una línea JSON (JSONL) con: ruta, tipo, estado (`ok` | `error` | `timeout`), paso donde falló, excepción (tipo y mensaje
corto), segundos y, en los `.xstage`, los tipos de nodo que el evaluador no reconoce (los cruza como si fueran transparentes, R5) y los atributos de
PEG/READ/StaticConstraint que el evaluador no lee. Solo lee: no copia ni escribe nada fuera del archivo de salida.

Pasos por tipo (API pública):
    .xstage  abrir -> resumen -> columnas (construir todas y evaluar en f=1 y a mitad) -> evaluar (Evaluador.nodos de READ y PEG en f=1 y a mitad,
             modo harmony) -> paletas (plt.paletas y plt.paleta_tvg)
    .tvg     decodificar -> a_svg
    .plt     plt.leer
Un rechazo declarado (`TvgIlegible`, `PaletaIlegible`, `ValueError` de un XML mal formado) también cuenta como `error`: se distingue por `exc`.

Uso (PowerShell 5.1), desde la raíz del repo:
    python -I tools\\censo.py correr CARPETA [CARPETA ...] --salida censo.jsonl [--max N] [--procesos P] [--timeout S] [--tipos xstage,tvg,plt]
    python -I tools\\censo.py informe censo.jsonl [--json resumen.json] [--md tabla.md] [--top 20]
`correr` se reanuda: salta las rutas que ya están en `--salida` (con `--de-nuevo` empieza de cero). Salta respaldos: nombres que terminan en `~`
o contienen `.bak`, en el archivo o en cualquier carpeta de su ruta.
"""
from __future__ import annotations

import argparse
import concurrent.futures as cf
import json
import os
import re
import sys
import time
from collections import Counter
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))

EXTENSIONES = {".xstage": "xstage", ".tvg": "tvg", ".plt": "plt"}
MAX_MSG = 200
MAX_AVISOS = 20


# ---------------------------------------------------------------- recorrido

def es_respaldo(nombre: str) -> bool:
    n = nombre.lower()
    return n.endswith("~") or ".bak" in n


def recorrer(carpetas, tipos=frozenset(EXTENSIONES.values())):
    """Rutas (str) de los archivos de los `tipos` bajo `carpetas`, en orden estable, sin respaldos. Los errores de acceso se ignoran."""
    for base in carpetas:
        base = Path(base)
        if base.is_file():
            if EXTENSIONES.get(base.suffix.lower()) in tipos and not es_respaldo(base.name):
                yield str(base)
            continue
        for raiz, dirs, archivos in os.walk(base, onerror=lambda e: None):
            dirs[:] = sorted(d for d in dirs if not es_respaldo(d))
            for a in sorted(archivos):
                t = EXTENSIONES.get(os.path.splitext(a)[1].lower())
                if t in tipos and not es_respaldo(a):
                    yield os.path.join(raiz, a)


# ---------------------------------------------------------------- normalización de mensajes

_RE_COMILLAS = re.compile(r"'[^']*'|\"[^\"]*\"")
_RE_RUTA = re.compile(r"(?:[A-Za-z]:)?[\\/][^\s:,)]+")
_RE_HEX = re.compile(r"\b0x[0-9a-fA-F]+\b|\b[0-9a-f]{8,}\b")
_RE_NUM = re.compile(r"-?\d+(?:\.\d+)?(?:e-?\d+)?")


def normalizar(msg: str) -> str:
    """Mensaje sin los datos propios del archivo (nombres, rutas, números) para agrupar causas."""
    s = _RE_COMILLAS.sub("'…'", msg)
    s = _RE_RUTA.sub("<ruta>", s)
    s = _RE_HEX.sub("<hex>", s)
    s = _RE_NUM.sub("N", s)
    return s[:MAX_MSG]


def _corto(msg) -> str:
    s = str(msg).replace("\n", " ")
    return s if len(s) <= MAX_MSG else s[:MAX_MSG] + "…"


# ---------------------------------------------------------------- análisis de un archivo

def _atributos(attrs_el, prefijo=""):
    """(camino, animado) de cada atributo hoja bajo `attrs`. Un atributo está animado si él o un hijo tiene `col`."""
    for h in attrs_el:
        camino = f"{prefijo}{h.tag}"
        hijos = list(h)
        if hijos:
            yield from _atributos(h, camino + "/")
            if h.get("col"):
                yield camino, True
        else:
            yield camino, bool(h.get("col"))


# Atributos que lee el evaluador (Evaluador._especificacion y R3): por tipo, el primer componente del camino o el camino entero.
LEIDOS = {
    "PEG": {"position/x", "position/y", "position/z", "position/attr3dpath", "position/separate", "scale/x", "scale/y", "scale/xy",
            "scale/separate", "rotation/anglez", "angle", "skew", "pivot/x", "pivot/y"},
    "READ": {"offset/x", "offset/y", "offset/z", "offset/attr3dpath", "offset/separate", "scale/x", "scale/y", "scale/xy", "scale/separate",
             "rotation/anglez", "angle", "skew", "pivot/x", "pivot/y", "drawing/element"},    # drawing/element: R11 (dibujos.py)
    "StaticConstraint": {"translate/x", "translate/y", "translate/z", "scale/x", "scale/y", "rotate/anglez"},
}


def _leido(tipo: str, camino: str) -> bool:
    leidos = LEIDOS[tipo]
    return camino in leidos or any(camino.startswith(x + "/") for x in leidos)


def analizar_xstage(ruta: str, det: dict) -> None:
    from sightread import plt
    from sightread.lector import Evaluador, abrir, resumen
    from sightread.lector.evaluar import TRANSFORMADORES, TRANSPARENTES

    det["paso"] = "abrir"
    e = abrir(ruta)
    det["paso"] = "resumen"
    r = resumen(e)
    det["nodos"] = r["nodos"]
    det["fotogramas"] = r["fotogramas"]
    avisos = Counter(normalizar(a) for a in e.avisos)

    reconocidos = set(TRANSPARENTES) | set(TRANSFORMADORES) | {"READ", "COMPOSITE"}
    desconocidos = Counter(n.tipo for n in e.nodos.values() if n.tipo not in reconocidos)
    det["tipos_desconocidos"] = dict(desconocidos)
    ignorados, animados = Counter(), Counter()
    for n in e.nodos.values():
        if n.tipo not in LEIDOS:
            continue
        a = n.elem.find("attrs")
        if a is None:
            continue
        for camino, anim in _atributos(a):
            if _leido(n.tipo, camino):
                continue
            clave = f"{n.tipo}:{camino}"
            ignorados[clave] += 1
            if anim:
                animados[clave] += 1
    det["attrs_ignorados"] = dict(ignorados)
    det["attrs_ignorados_animados"] = dict(animados)

    # tipos desconocidos que la cadena de un READ cruza (puerto 0 resuelto, R5)
    en_cadena = Counter()
    for ruta_n, n in e.nodos.items():
        if n.tipo != "READ":
            continue
        act, vistos = e.fuente(ruta_n, 0), {ruta_n}
        while act and act[0] not in vistos:
            vistos.add(act[0])
            m = e.nodos.get(act[0])
            t = m.tipo if m is not None else ""
            if t in TRANSFORMADORES or t in ("READ", "COMPOSITE"):
                break
            if t not in reconocidos:
                en_cadena[t] += 1
            act = e.fuente(act[0], 0)
    det["tipos_desconocidos_en_cadena"] = dict(en_cadena)

    det["paso"] = "columnas"
    cols = e.columnas
    mitad = max(1, e.n_fotogramas // 2)
    for nombre in list(cols):
        c = cols[nombre]
        c.evaluar(1)
        c.evaluar(mitad)
        for a in c.avisos:
            avisos[normalizar(a)] += 1
    for a in getattr(cols, "avisos", ()):
        avisos[normalizar(a)] += 1

    det["paso"] = "evaluar"
    ev = Evaluador(e)
    for f in sorted({1, mitad}):
        ev.nodos(f, tipos=("READ", "PEG"), solo_con_dibujo=False)
    for a in ev.avisos:
        avisos[normalizar(f"[harmony] {a}")] += 1

    det["paso"] = "paletas"
    pals = plt.paletas(ruta)
    det["paletas_declaradas_ausentes"] = sum(1 for p in pals if p["declarada"] and p["archivo"] is None)
    plt.paleta_tvg(ruta)

    det["n_avisos"] = sum(avisos.values())
    det["avisos"] = dict(avisos.most_common(MAX_AVISOS))


def analizar_tvg(ruta: str, det: dict) -> None:
    from sightread.tvg import a_svg, decodificar
    det["paso"] = "leer"
    datos = Path(ruta).read_bytes()
    det["paso"] = "decodificar"
    m = decodificar(datos)
    det["disp"] = m.get("disp")
    det["paso"] = "a_svg"
    a_svg(m)
    av = Counter(normalizar(a) for a in m.get("avisos", ()))
    det["n_avisos"] = sum(av.values())
    det["avisos"] = dict(av.most_common(MAX_AVISOS))


def analizar_plt(ruta: str, det: dict) -> None:
    from sightread import plt
    det["paso"] = "leer"
    p = plt.leer(Path(ruta).read_bytes())
    det["colores"] = len(p)
    det["lineas_desconocidas"] = p.conteo.get("Desconocida", 0)


ANALIZADORES = {"xstage": analizar_xstage, "tvg": analizar_tvg, "plt": analizar_plt}


def analizar(ruta: str) -> dict:
    """Fila del censo para un archivo. Nunca lanza."""
    tipo = EXTENSIONES.get(os.path.splitext(ruta)[1].lower(), "?")
    fila = {"ruta": ruta, "tipo": tipo, "estado": "ok"}
    try:
        fila["bytes"] = os.path.getsize(ruta)
    except OSError:
        pass
    t0 = time.perf_counter()
    det: dict = {}
    try:
        ANALIZADORES[tipo](ruta, det)
        det.pop("paso", None)
    except Exception as ex:  # noqa: BLE001 - el censo anota, no se cae
        fila["estado"] = "error"
        fila["exc"] = type(ex).__name__
        fila["msg"] = _corto(ex)
        fila["causa"] = f"{tipo}:{det.get('paso', '?')}:{type(ex).__name__}: {normalizar(str(ex))}"
        tb = ex.__traceback__
        while tb is not None and tb.tb_next is not None:
            tb = tb.tb_next
        if tb is not None:
            co = tb.tb_frame.f_code
            fila["donde"] = f"{Path(co.co_filename).name}:{tb.tb_lineno} ({co.co_name})"
    fila["seg"] = round(time.perf_counter() - t0, 4)
    fila.update(det)
    return fila


# ---------------------------------------------------------------- correr (en paralelo, reanudable, con tope por archivo)

def ya_hechas(salida: Path) -> set[str]:
    hechas = set()
    if salida.exists():
        with salida.open(encoding="utf-8") as f:
            for linea in f:
                try:
                    hechas.add(json.loads(linea)["ruta"])
                except (ValueError, KeyError):
                    continue
    return hechas


def _matar(ex: cf.ProcessPoolExecutor) -> None:
    for p in list(getattr(ex, "_processes", {}).values()):
        try:
            p.terminate()
        except Exception:  # noqa: BLE001
            pass
    ex.shutdown(wait=False, cancel_futures=True)


def correr(carpetas, salida, maximo=None, procesos=None, timeout=120.0, tipos=frozenset(EXTENSIONES.values()),
           de_nuevo=False, al_avanzar=None) -> dict:
    """Censa y agrega filas a `salida`. Devuelve {nuevas, saltadas, errores, timeouts}. `al_avanzar(hechas)` se llama cada ~200 archivos."""
    salida = Path(salida)
    salida.parent.mkdir(parents=True, exist_ok=True)
    if de_nuevo and salida.exists():
        salida.unlink()
    hechas = ya_hechas(salida)
    pend = []
    saltadas = 0
    for r in recorrer(carpetas, tipos):
        if r in hechas:
            saltadas += 1
            continue
        pend.append(r)
        if maximo is not None and len(pend) >= maximo:
            break
    stats = {"nuevas": 0, "saltadas": saltadas, "errores": 0, "timeouts": 0, "pendientes": len(pend)}
    procesos = procesos or max(1, (os.cpu_count() or 2) - 2)
    with salida.open("a", encoding="utf-8") as out:
        def escribir(fila):
            out.write(json.dumps(fila, ensure_ascii=False) + "\n")
            stats["nuevas"] += 1
            if fila["estado"] != "ok":
                stats["errores" if fila["estado"] == "error" else "timeouts"] += 1
            if al_avanzar and stats["nuevas"] % 200 == 0:
                out.flush()
                al_avanzar(stats["nuevas"])

        if procesos == 1:
            for r in pend:
                escribir(analizar(r))
            return stats

        cola = list(reversed(pend))
        while cola:
            ex = cf.ProcessPoolExecutor(max_workers=procesos)
            vivos: dict[cf.Future, tuple[str, float]] = {}
            reiniciar = False
            try:
                while (cola or vivos) and not reiniciar:
                    while cola and len(vivos) < procesos * 2:
                        r = cola.pop()
                        vivos[ex.submit(analizar, r)] = (r, time.monotonic())
                    hechos, _ = cf.wait(list(vivos), timeout=1.0, return_when=cf.FIRST_COMPLETED)
                    for fu in hechos:
                        r, _t = vivos.pop(fu)
                        try:
                            escribir(fu.result())
                        except Exception as e:  # noqa: BLE001 - un proceso que murió
                            escribir({"ruta": r, "tipo": EXTENSIONES.get(os.path.splitext(r)[1].lower(), "?"), "estado": "error",
                                      "exc": type(e).__name__, "msg": _corto(e), "causa": f"proceso:{type(e).__name__}"})
                            reiniciar = True
                    ahora = time.monotonic()
                    vencidos = [fu for fu, (_r, t) in vivos.items() if ahora - t > timeout]
                    if vencidos:
                        # Un archivo colgado: se anota, se matan los procesos y los demás en vuelo vuelven a la cola.
                        for fu in vencidos:
                            r, _t = vivos.pop(fu)
                            escribir({"ruta": r, "tipo": EXTENSIONES.get(os.path.splitext(r)[1].lower(), "?"), "estado": "timeout",
                                      "seg": round(timeout, 1), "causa": "timeout"})
                        reiniciar = True
            finally:
                if reiniciar:
                    cola.extend(r for r, _t in vivos.values())
                    _matar(ex)
                else:
                    ex.shutdown(wait=True)
    return stats


# ---------------------------------------------------------------- informe

def leer_filas(jsonl):
    with Path(jsonl).open(encoding="utf-8") as f:
        for linea in f:
            linea = linea.strip()
            if linea:
                yield json.loads(linea)


def _raiz_de(ruta: str, raices) -> str:
    r = os.path.normcase(os.path.normpath(ruta))
    for x in raices:
        b = os.path.normcase(os.path.normpath(x))
        if r == b or r.startswith(b.rstrip("\\/") + os.sep):
            return x
    return "(otra)"


def informe(filas, top=20, raices=None) -> dict:
    """Agrega filas del censo: por tipo (total, ok, %), causas de fallo (con un ejemplo), tipos de nodo desconocidos, atributos ignorados.
    Con `raices` (lista de carpetas) también cuenta archivos por carpeta y tipo, y los que no quedaron ok."""
    por_raiz: dict[str, Counter] = {x: Counter() for x in (raices or ())}
    por_tipo: dict[str, Counter] = {}
    causas: Counter = Counter()
    ejemplo: dict[str, dict] = {}
    desconocidos, en_cadena, escenas_desc = Counter(), Counter(), Counter()
    ignorados, animados = Counter(), Counter()
    avisos: Counter = Counter()
    seg: dict[str, float] = {}
    lentos = []
    for f in filas:
        t = f.get("tipo", "?")
        if raices:
            cr = por_raiz.setdefault(_raiz_de(f["ruta"], raices), Counter())
            cr[t] += 1
            if f.get("estado") != "ok":
                cr["no_ok"] += 1
        c = por_tipo.setdefault(t, Counter())
        c["total"] += 1
        c[f.get("estado", "?")] += 1
        seg[t] = seg.get(t, 0.0) + float(f.get("seg") or 0)
        lentos.append((float(f.get("seg") or 0), f["ruta"]))
        if f.get("estado") != "ok":
            k = f.get("causa") or f.get("estado")
            causas[k] += 1
            ejemplo.setdefault(k, {"ruta": f["ruta"], "msg": f.get("msg", ""), "donde": f.get("donde", "")})
        for k, v in (f.get("tipos_desconocidos") or {}).items():
            desconocidos[k] += v
            escenas_desc[k] += 1
        for k, v in (f.get("tipos_desconocidos_en_cadena") or {}).items():
            en_cadena[k] += v
        # se vuelve a filtrar con LEIDOS para que un JSONL viejo se informe con la lista de hoy
        for k, v in (f.get("attrs_ignorados") or {}).items():
            tn, _, cam = k.partition(":")
            if tn not in LEIDOS or not _leido(tn, cam):
                ignorados[k] += v
        for k, v in (f.get("attrs_ignorados_animados") or {}).items():
            tn, _, cam = k.partition(":")
            if tn not in LEIDOS or not _leido(tn, cam):
                animados[k] += v
        for k, v in (f.get("avisos") or {}).items():
            avisos[f"{t}: {k}"] += v
    tabla = {}
    for t, c in sorted(por_tipo.items()):
        tabla[t] = {"total": c["total"], "ok": c["ok"], "error": c["error"], "timeout": c["timeout"],
                    "pct_ok": round(100.0 * c["ok"] / c["total"], 2) if c["total"] else 0.0, "seg_total": round(seg.get(t, 0.0), 1)}
    tot = sum(v["total"] for v in tabla.values())
    ok = sum(v["ok"] for v in tabla.values())
    return {
        "por_tipo": tabla,
        "total": {"total": tot, "ok": ok, "pct_ok": round(100.0 * ok / tot, 2) if tot else 0.0},
        "causas": [{"causa": k, "n": n, **ejemplo[k]} for k, n in causas.most_common(top)],
        "n_causas": len(causas),
        "tipos_desconocidos": [{"tipo": k, "nodos": n, "escenas": escenas_desc[k], "en_cadena_de_read": en_cadena.get(k, 0)}
                               for k, n in desconocidos.most_common()],
        "attrs_ignorados_animados": animados.most_common(top),
        "attrs_ignorados": ignorados.most_common(top),
        "avisos": avisos.most_common(top),
        "mas_lentos": [{"seg": s, "ruta": r} for s, r in sorted(lentos, reverse=True)[:10]],
        "por_raiz": {x: {"xstage": c["xstage"], "tvg": c["tvg"], "plt": c["plt"], "no_ok": c["no_ok"]} for x, c in por_raiz.items()},
    }


def informe_md(inf: dict) -> str:
    L = ["| tipo | archivos | ok | error | timeout | % ok | s total |", "|---|---:|---:|---:|---:|---:|---:|"]
    for t, v in inf["por_tipo"].items():
        L.append(f"| {t} | {v['total']} | {v['ok']} | {v['error']} | {v['timeout']} | {v['pct_ok']} | {v['seg_total']} |")
    T = inf["total"]
    L.append(f"| **todos** | {T['total']} | {T['ok']} | | | **{T['pct_ok']}** | |")
    if inf.get("por_raiz"):
        L += ["", "Por carpeta:", "", "| carpeta | xstage | tvg | plt | no ok |", "|---|---:|---:|---:|---:|"]
        for x, v in inf["por_raiz"].items():
            L.append(f"| `{x}` | {v['xstage']} | {v['tvg']} | {v['plt']} | {v['no_ok']} |")
    L += ["", f"Causas de fallo ({inf['n_causas']} distintas; las más frecuentes):", "", "| n | causa | ejemplo |", "|---:|---|---|"]
    for c in inf["causas"]:
        L.append(f"| {c['n']} | `{c['causa']}` | `{c['ruta']}` {('(' + c['donde'] + ')') if c.get('donde') else ''} |")
    L += ["", "Tipos de nodo que el evaluador no reconoce (los cruza como transparentes):", "",
          "| tipo | nodos | escenas | veces en la cadena de un READ |", "|---|---:|---:|---:|"]
    for d in inf["tipos_desconocidos"]:
        L.append(f"| `{d['tipo']}` | {d['nodos']} | {d['escenas']} | {d['en_cadena_de_read']} |")
    L += ["", "Atributos de PEG/READ/StaticConstraint que el evaluador no lee y están ANIMADOS (con columna):", "", "| atributo | nodos |", "|---|---:|"]
    for k, n in inf["attrs_ignorados_animados"]:
        L.append(f"| `{k}` | {n} |")
    L += ["", "Avisos más frecuentes:", "", "| n | aviso |", "|---:|---|"]
    for k, n in inf["avisos"]:
        L.append(f"| {n} | `{k}` |")
    return "\n".join(L) + "\n"


# ---------------------------------------------------------------- CLI

def main(argv=None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    sub = ap.add_subparsers(dest="orden", required=True)
    c = sub.add_parser("correr", help="censar carpetas (reanudable)")
    c.add_argument("carpetas", nargs="+")
    c.add_argument("--salida", required=True, help="archivo JSONL (se agrega; las rutas ya presentes se saltan)")
    c.add_argument("--max", type=int, default=None, help="máximo de archivos NUEVOS a censar en esta corrida")
    c.add_argument("--procesos", type=int, default=None, help="procesos en paralelo (1 = sin paralelo)")
    c.add_argument("--timeout", type=float, default=120.0, help="segundos por archivo antes de darlo por colgado")
    c.add_argument("--tipos", default="xstage,tvg,plt")
    c.add_argument("--de-nuevo", action="store_true", help="borra la salida y empieza de cero")
    c.add_argument("--progreso", default=None, help="id de tarea del widget de progreso (opcional)")
    i = sub.add_parser("informe", help="resumir un JSONL")
    i.add_argument("jsonl", nargs="+")
    i.add_argument("--json", default=None)
    i.add_argument("--md", default=None)
    i.add_argument("--top", type=int, default=20)
    i.add_argument("--raices", nargs="+", default=None, help="carpetas para contar archivos por carpeta (las mismas de correr)")
    a = ap.parse_args(argv)
    if a.orden == "correr":
        tipos = frozenset(t.strip() for t in a.tipos.split(",") if t.strip())
        avanzar = None
        if a.progreso:
            prog = os.environ.get("SIGHTREAD_PROGRESO_SCRIPT", "").strip()
            if prog:
                import subprocess

                def avanzar(n):
                    subprocess.run([sys.executable, "-I", prog, "avanzar", "--id", a.progreso, "--hecho", str(n)],
                                   stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, check=False)
        st = correr(a.carpetas, a.salida, a.max, a.procesos, a.timeout, tipos, a.de_nuevo, avanzar)
        print(json.dumps(st, ensure_ascii=False))
        return 0
    filas = [f for j in a.jsonl for f in leer_filas(j)]
    inf = informe(filas, a.top, a.raices)
    if a.json:
        Path(a.json).write_text(json.dumps(inf, ensure_ascii=False, indent=1), encoding="utf-8")
    md = informe_md(inf)
    if a.md:
        Path(a.md).write_text(md, encoding="utf-8")
    if not a.json and not a.md:
        sys.stdout.write(md)
    return 0


if __name__ == "__main__":
    sys.exit(main())
