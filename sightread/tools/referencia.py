"""Huella de resultados de sightread y comparación de dos huellas: verifica que un cambio del lector NO cambia ningún resultado.

Solo biblioteca estándar. Dos subcomandos:

    huella     lee escenas con el sightread de una carpeta y guarda un JSON: por columna de puntos, manijas, tramos, posiciones y velocidades
               en 5-14 cuadros, avisos y dibujos de exposición; y `Evaluador.nodos` en 2 cuadros (modo harmony). Los flotantes van
               con repr() para comparar bit a bit. Por omisión cada columna y cada evaluación se resume en un sha1; `--detalle` guarda todo (pesa mucho).
    comparar   diferencias hoja a hoja entre dos huellas; código de salida 0 si no hay, 1 si las hay.

Para medir el código de OTRA rama o worktree, `--sightread` recibe la carpeta PADRE de la carpeta `sightread` (la del repo): así se compara main contra una rama.

Uso (PowerShell 5.1), desde la raíz del repositorio:
    python -I tools\\referencia.py huella --escenas LISTA.txt --salida base.json [--sightread CARPETA_PADRE] [--detalle] [--procesos N] [--cargar-todas]
    python -I tools\\referencia.py huella --escenas A.xstage B.xstage --salida base.json
    python -I tools\\referencia.py comparar base.json rama.json [--max 15]

`LISTA.txt` tiene una escena por línea (líneas vacías y las que empiezan con `#` se ignoran). No abre Harmony y no escribe más que la salida.
"""
from __future__ import annotations

import argparse
import hashlib
import json
import os
import subprocess
import sys
import time
from pathlib import Path

FORMATO = 2  # versión del contenido de la huella (se compara al comparar)
PADRE_PROPIO = Path(__file__).resolve().parents[2]  # carpeta que contiene `sightread/`


# ------------------------------------------------------------------ huella

def _digest(x):
    return hashlib.sha1(json.dumps(x, sort_keys=True).encode()).hexdigest()


def _rp(v):
    """repr() de los flotantes (comparación bit a bit), recursivo."""
    if isinstance(v, float):
        return repr(v)
    if isinstance(v, (tuple, list)):
        return [_rp(x) for x in v]
    if isinstance(v, dict):
        return {str(k): _rp(x) for k, x in v.items()}
    return v


def _cuadros(c, ColFuncion, ColTrayectoria3D):
    fs = [1.0, 1.5, 7.25, 24.0, 60.5, 101.0, 250.0]
    pts = None
    if isinstance(c, ColFuncion):
        pts = c.puntos
    elif isinstance(c, ColTrayectoria3D) and c.velocidad is not None:
        pts = c.velocidad.puntos
    if pts:
        a, b = pts[0].x, pts[-1].x
        fs += [a, b, (a + b) / 2, (a + b) / 2 + 0.37, a + 0.5, b - 0.25, b + 3]
    return sorted(set(fs))


def _importar(padre):
    """Importa sightread desde la carpeta `padre` y comprueba que sea ese el que se cargó."""
    padre = os.path.abspath(padre)
    sys.path.insert(0, padre)
    import sightread  # noqa: E402
    from sightread.lector import Evaluador, abrir  # noqa: E402
    from sightread.lector.columnas import ColExposicion, ColFuncion, ColTrayectoria3D  # noqa: E402
    if not os.path.abspath(sightread.__file__).lower().startswith(padre.lower()):
        raise SystemExit(f"error: sightread se importó de {sightread.__file__}, no de {padre}")
    return abrir, Evaluador, ColFuncion, ColTrayectoria3D, ColExposicion


def huella_escena(ruta, detalle=False, cargar_todas=False):
    """Huella de una escena. Devuelve (nombre, resultado, nvalores, seg_abrir, seg_columnas, seg_total)."""
    abrir, Evaluador, ColFuncion, ColTrayectoria3D, ColExposicion = _MODULOS
    nval = 0
    t0 = time.perf_counter()
    e = abrir(ruta)
    t1 = time.perf_counter()
    cols = e.columnas
    if cargar_todas and hasattr(cols, "cargar_todas"):  # solo en ramas con columnas perezosas
        cols.cargar_todas()
    res = {"avisos_col": list(cols.avisos), "cols": {}}
    for n in list(cols):
        c = cols[n]
        r = {"cls": type(c).__name__, "tipo": c.tipo}
        fs = _cuadros(c, ColFuncion, ColTrayectoria3D)
        if isinstance(c, ColFuncion):
            r["pts"] = [[_rp(p.x), _rp(p.y), p.cs, p.continuidad, _rp(p.lraw), _rp(p.rraw), _rp(p.lx), _rp(p.ly), _rp(p.rx), _rp(p.ry)]
                        for p in c.puntos]
            r["tramos"] = _rp(c._tramos)
            r["exacto"] = c.exacto
            r["v"] = {repr(f): _rp(c.valor(f)) for f in fs}
        elif isinstance(c, ColTrayectoria3D):
            r["P"] = _rp(c.P)
            r["tcb"] = _rp(c.tcb)
            r["locks"] = _rp(c.locks)
            r["L"] = _rp(c.curva.L) if c.curva else None
            r["v"] = {repr(f): _rp(c.posicion(f)) for f in fs}
            if c.velocidad is not None:
                r["vel"] = {repr(f): _rp(c.velocidad.valor(f)) for f in fs}
                r["vel_pts"] = [[_rp(p.x), _rp(p.y), p.cs, _rp(p.lx), _rp(p.ly), _rp(p.rx), _rp(p.ry)] for p in c.velocidad.puntos]
        elif isinstance(c, ColExposicion):
            r["v"] = {repr(f): _rp(c.dibujo(f)) for f in (1.0, 2.0, 24.0, 60.0, 101.0)}
        r["avisos"] = list(c.avisos)  # tras evaluar: incluye avisos de evaluación
        nval += len(r.get("v", {})) + len(r.get("vel", {})) + len(r.get("pts", [])) * 8
        res["cols"][n] = r if detalle else _digest(r)
    t2 = time.perf_counter()
    res["ev"] = {}
    for modo in ("harmony",):
        ev = Evaluador(e, modo=modo)
        for f in (1, 12):
            filas = ev.nodos(f)
            res["ev"][f"{modo}@{f}"] = _rp(filas) if detalle else _digest(_rp(filas))
            nval += len(filas) * 8
        res["ev"][modo + "_avisos"] = list(ev.avisos)
    return os.path.basename(ruta), res, nval, t1 - t0, t2 - t1, time.perf_counter() - t0


_MODULOS = None


def _iniciar(padre):
    global _MODULOS
    _MODULOS = _importar(padre)


def _trabajo(args):
    ruta, detalle, cargar_todas = args
    try:
        return (ruta,) + huella_escena(ruta, detalle, cargar_todas)
    except Exception as exc:  # una escena rota no tumba el lote: queda registrada y se compara como cualquier otro valor
        return (ruta, os.path.basename(ruta), {"error": f"{type(exc).__name__}: {exc}"}, 0, 0.0, 0.0, 0.0)


def _leer_escenas(items):
    """`items`: rutas de escena o de un .txt con una por línea (# comenta)."""
    out = []
    for it in items:
        p = Path(it)
        if p.suffix.lower() == ".txt":
            for ln in p.read_text(encoding="utf-8").splitlines():
                ln = ln.strip()
                if ln and not ln.startswith("#"):
                    out.append(ln)
        else:
            out.append(str(it))
    return out


def _commit(carpeta):
    try:
        r = subprocess.run(["git", "-C", carpeta, "rev-parse", "HEAD"], capture_output=True, text=True, timeout=20)
        return r.stdout.strip() if r.returncode == 0 else None
    except (OSError, subprocess.SubprocessError):
        return None


def cmd_huella(a):
    padre = os.path.abspath(a.sightread or PADRE_PROPIO)
    if not os.path.isdir(os.path.join(padre, "sightread")):
        raise SystemExit(f"error: {padre} no contiene una carpeta `sightread`")
    escenas = _leer_escenas(a.escenas)
    if not escenas:
        raise SystemExit("error: sin escenas")
    trabajos = [(r, a.detalle, a.cargar_todas) for r in escenas]
    t0 = time.perf_counter()
    if a.procesos > 1:
        import multiprocessing as mp
        with mp.get_context("spawn").Pool(a.procesos, initializer=_iniciar, initargs=(padre,)) as pool:
            filas = pool.map(_trabajo, trabajos, chunksize=1)
    else:
        _iniciar(padre)
        filas = [_trabajo(t) for t in trabajos]
    esc, nval = {}, 0
    for ruta, nombre, res, nv, ta, tc, tt in filas:
        if nombre in esc:  # dos escenas con el mismo nombre de archivo: se distinguen por la ruta completa
            nombre = ruta
        esc[nombre] = res
        nval += nv
        print(f"{nombre}: abrir {ta:.2f}s cols {tc:.2f}s total {tt:.2f}s" + ("  ERROR" if "error" in res else ""), flush=True)
    sal = {"formato": FORMATO, "detalle": bool(a.detalle),
           "sightread": {"carpeta": padre, "commit": _commit(os.path.join(padre, "sightread"))},
           "escenas_lista": escenas, "escenas": esc}
    Path(a.salida).parent.mkdir(parents=True, exist_ok=True)
    Path(a.salida).write_text(json.dumps(sal, sort_keys=True), encoding="utf-8")
    print(f"escenas: {len(esc)}  valores comparables: {nval}  tiempo: {time.perf_counter() - t0:.1f}s  -> {a.salida}")
    return 1 if any("error" in r for r in esc.values()) else 0


# ------------------------------------------------------------------ comparar

class _Cuenta:
    def __init__(self, maximo):
        self.dif = 0
        self.hojas = 0
        self.maximo = maximo

    def avisar(self, *partes):
        self.dif += 1
        if self.dif <= self.maximo:
            print(*partes)


def _cmp(x, y, ruta, c):
    if isinstance(x, dict) and isinstance(y, dict):
        for k in sorted(set(x) | set(y), key=str):
            if k not in x or k not in y:
                c.avisar("falta", f"{ruta}/{k}", "(en A)" if k in x else "(en B)")
            else:
                _cmp(x[k], y[k], f"{ruta}/{k}", c)
    elif isinstance(x, list) and isinstance(y, list):
        if len(x) != len(y):
            c.avisar("largo", ruta, len(x), len(y))
        for i, (p, q) in enumerate(zip(x, y)):
            _cmp(p, q, f"{ruta}[{i}]", c)
    else:
        c.hojas += 1
        if x != y or type(x) is not type(y):
            c.avisar("dif", ruta, x, y)


def comparar_huellas(a, b, maximo=15):
    """Compara dos huellas ya cargadas (solo `escenas`; los metadatos no cuentan). Devuelve (diferencias, hojas)."""
    c = _Cuenta(maximo)
    if a.get("formato") != b.get("formato") or bool(a.get("detalle")) != bool(b.get("detalle")):
        c.avisar("formato distinto", (a.get("formato"), a.get("detalle")), (b.get("formato"), b.get("detalle")))
    _cmp(a.get("escenas", {}), b.get("escenas", {}), "", c)
    return c.dif, c.hojas


def cmd_comparar(a):
    A = json.loads(Path(a.a).read_text(encoding="utf-8"))
    B = json.loads(Path(a.b).read_text(encoding="utf-8"))
    for nombre, h in (("A", A), ("B", B)):
        s = h.get("sightread", {})
        print(f"{nombre}: {s.get('carpeta')}  commit {s.get('commit')}  escenas {len(h.get('escenas', {}))}")
    dif, hojas = comparar_huellas(A, B, a.max)
    print(f"hojas comparadas: {hojas}  diferencias: {dif}")
    return 1 if dif else 0


# ------------------------------------------------------------------ CLI

def main(argv=None):
    p = argparse.ArgumentParser(prog="referencia.py", description=__doc__.split("\n")[0])
    sub = p.add_subparsers(dest="cmd", required=True)
    h = sub.add_parser("huella", help="huella de resultados de unas escenas")
    h.add_argument("--sightread", metavar="CARPETA_PADRE", help="carpeta que contiene `sightread/` (por omisión, este repo)")
    h.add_argument("--escenas", nargs="+", required=True, metavar="LISTA.txt|ESCENA", help="lista .txt (una ruta por línea) y/o .xstage")
    h.add_argument("--salida", required=True, help="JSON de salida")
    h.add_argument("--detalle", action="store_true", help="guardar todo en vez de un sha1 por columna y evaluación (pesa mucho)")
    h.add_argument("--procesos", type=int, default=1, help="escenas en paralelo (procesos)")
    h.add_argument("--cargar-todas", action="store_true", help="llamar a Columnas.cargar_todas() si existe (ramas con columnas perezosas)")
    h.set_defaults(fn=cmd_huella)
    c = sub.add_parser("comparar", help="comparar dos huellas (salida 0 = sin diferencias)")
    c.add_argument("a")
    c.add_argument("b")
    c.add_argument("--max", type=int, default=15, help="máximo de diferencias que se imprimen")
    c.set_defaults(fn=cmd_comparar)
    a = p.parse_args(argv)
    return a.fn(a)


if __name__ == "__main__":
    sys.exit(main())
