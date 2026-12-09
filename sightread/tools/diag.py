"""Diagnóstico de escenas `.xstage` con la API pública de sightread (solo lectura, solo biblioteca estándar).

Cinco subcomandos, todos con `--json` (salida máquina) y texto corto por omisión. `ESCENA` es un `.xstage` o la carpeta que lo contiene.

    reads    estado de los READ en un cuadro: dibujo, .tvg (existe y se decodifica), matriz, dibujable, tipos que su cadena no reconoce;
             `--por-grupo` resume por grupo de primer nivel (cuántos con dibujo, dibujables, con matriz y caja de traslaciones)
    cadena   cadena de transformación de un nodo en un cuadro: canales de cada PEG y atributos con valor no habitual
    arriba   todo lo que hay aguas arriba por la entrada 0 (resuelto por grupos), con tipo y otras entradas
    abajo    caminos aguas abajo hasta WRITE/DISPLAY (o hasta donde mueren), con puerto y apagado
    comparar matrices de sightread contra un JSON externo de piezas {"piezas":[{"id": ruta, "matriz_campo": [[a,b,tx],[c,d,ty]]}]},
             con factor de escala esperado por fila (`--escala-x`, `--escala-y`) y tolerancia

Uso (PowerShell 5.1), desde la raíz del repositorio:
    python -I tools\\diag.py reads ESCENA --cuadro 1 [--filtro REGEX] [--todos] [--por-grupo] [--modo harmony] [--json]
    python -I tools\\diag.py cadena ESCENA Top/Grupo/Nodo --cuadro 1
    python -I tools\\diag.py arriba ESCENA Top/Grupo/Nodo
    python -I tools\\diag.py abajo ESCENA Top/Grupo/Nodo [--max-caminos 6]
    python -I tools\\diag.py comparar ESCENA piezas.json --cuadro 1 [--escala-x 1.3333 --escala-y 1] [--tol 1e-3] [--filtro REGEX]

No abre Harmony ni escribe nada. Procedencia: solo usa la API pública del lector; no añade reglas del formato.
"""
from __future__ import annotations

import argparse
import json
import re
import sys
from collections import defaultdict
from pathlib import Path

# El paquete se llama `sightread`: su carpeta padre (la del repo) va al path, sin rutas fijas.
sys.path.insert(0, str(Path(__file__).resolve().parents[2]))

from sightread import rutas  # noqa: E402
from sightread.lector import Evaluador, abrir  # noqa: E402
from sightread.lector.escena import xstage_de  # noqa: E402
from sightread.lector.evaluar import TRANSFORMADORES, TRANSPARENTES  # noqa: E402
from sightread.tvg import decodificar  # noqa: E402

RECONOCIDOS = set(TRANSPARENTES) | set(TRANSFORMADORES) | {"READ", "COMPOSITE"}
# Nodos de salida: llegar a ellos es lo esperado, no una rareza.
TERMINALES = {"WRITE", "DISPLAY"}
# Valores que un atributo suele tener por omisión: no se informan en `cadena`.
HABITUAL = {"false", "0", "0.0000", "1", "1.0000", "", None}
# Atributos que el evaluador ya lee (se omiten en `cadena` para no repetir lo que muestran los canales).
LEIDOS = {"x", "y", "z", "xy", "anglez", "angle", "skew", "element", "separate"}


# ------------------------------------------------------------------ utilidades

def _abrir(ruta, modo):
    e = abrir(xstage_de(ruta))
    return e, Evaluador(e, modo=modo)


def _nodo(e, ruta):
    r = e.ruta_norm(ruta)
    if r not in e.nodos:
        raise SystemExit(f"error: no existe el nodo {r!r} en la escena")
    return r


def _corto(ruta):
    return ruta.rsplit("/", 1)[-1]


def _m(mat):
    return "None" if mat is None else "[" + ", ".join("%.4g" % v for fila in mat for v in fila) + "]"


# ------------------------------------------------------------------ reads

def estado_tvg(e, ruta, dibujo):
    """Estado del .tvg del dibujo de un READ: `sin dibujo`, `sin elemento`, `NO EXISTE x`, `ILEGIBLE Tipo` o `ok (N trazos)`."""
    if dibujo is None:
        return "sin dibujo"
    a = e.atributo_elem(ruta, "drawing", "element")
    el = e.elemento_de_columna(a.get("col") if a is not None else None)
    if el is None:
        return "sin elemento"
    base = e.ruta.parent
    p = rutas.buscar(base, "elements", el.carpeta, f"{el.nombre}-{dibujo}.tvg")
    if p is None:
        carpeta = rutas.buscar(base, "elements", el.carpeta)
        if carpeta is None:
            return f"NO EXISTE carpeta elements/{el.carpeta}"
        otros = sorted(x.suffix.lower() for x in carpeta.glob(f"{el.nombre}-{dibujo}.*") if x.suffix.lower() != ".tvg")
        if otros:
            return f"no es vectorial (solo {otros[0]})"   # un elemento de mapa de bits no tiene .tvg: no es un fallo
        return f"NO EXISTE {el.nombre}-{dibujo}.tvg"
    try:
        m = decodificar(p.read_bytes())
    except Exception as ex:  # noqa: BLE001 - cualquier rechazo del decodificador se informa, no se propaga
        return f"ILEGIBLE {type(ex).__name__}"
    return f"ok ({sum(len(c['trazos']) for a2 in m['artes'].values() for c in a2['capas'])} trazos)"


def no_reconocidos_arriba(e, ruta):
    """Tipos de nodo que la cadena del READ cruza hacia arriba por la entrada 0 y que el evaluador no reconoce (los trata como transparentes)."""
    out, act, vistos = [], e.fuente(ruta, 0), {ruta}
    while act and act[0] not in vistos:
        vistos.add(act[0])
        n = e.nodos.get(act[0])
        t = n.tipo if n else "?"
        if t not in RECONOCIDOS:
            out.append(f"{t}:{_corto(act[0])}")
        if t in TRANSFORMADORES or t in ("READ", "COMPOSITE"):
            break
        act = e.fuente(act[0], 0)
    return out


def no_reconocidos_abajo(e, ruta, limite=200):
    """Nodos de tipo no reconocido aguas abajo hasta la salida (recorrido por anchura, sin repetir; `limite` nodos como tope)."""
    vistos, pend, raros = {ruta}, [ruta], []
    while pend and len(vistos) < limite:
        r0 = pend.pop()
        for _po, d, pi in e.salidas(r0):
            if d in vistos:
                continue
            vistos.add(d)
            n = e.nodos.get(d)
            t = n.tipo if n else "?"
            if t not in RECONOCIDOS and t not in TERMINALES:
                raros.append(f"{t}:{_corto(d)}@in{pi}")
            pend.append(d)
    return raros


def reads(e, ev, cuadro, filtro=None, todos=False):
    """Filas de diagnóstico de los READ en `cuadro`. Una fila es «rara» si no tiene dibujo, ni matriz, no es dibujable, su .tvg falta o no se
    lee, o su cadena cruza tipos no reconocidos. Sin `todos` ni `filtro` solo salen las raras."""
    pat = re.compile(filtro, re.I) if filtro else None
    filas = []
    for fl in ev.nodos(cuadro, tipos=("READ",), solo_con_dibujo=False):
        ruta = fl["ruta"]
        if pat and not pat.search(ruta):
            continue
        tvg = estado_tvg(e, ruta, fl["dibujo"])
        arriba = no_reconocidos_arriba(e, ruta)
        rara = (fl["dibujo"] is None or fl["matriz"] is None or not fl["dibujable"] or tvg.startswith(("NO", "ILE", "sin el")) or bool(arriba))
        if not (todos or pat or rara):
            continue
        filas.append({"ruta": ruta, "dibujo": fl["dibujo"], "tvg": tvg, "dibujable": fl["dibujable"], "apagado": fl["apagado"], "z": fl["z"],
                      "matriz": fl["matriz"], "arriba_no_reconocidos": arriba, "abajo_no_reconocidos": no_reconocidos_abajo(e, ruta),
                      "avisos": fl["avisos"], "rara": rara})
    return filas


def grupos(ev, cuadro, filtro=None):
    """Resumen por grupo de primer nivel: READ totales, con dibujo, dibujables, con matriz y caja de las traslaciones (tx, ty)."""
    pat = re.compile(filtro, re.I) if filtro else None
    g = defaultdict(lambda: {"read": 0, "con_dibujo": 0, "dibujables": 0, "con_matriz": 0, "x": [], "y": []})
    for fl in ev.nodos(cuadro, tipos=("READ",), solo_con_dibujo=False):
        partes = fl["ruta"].split("/")
        nombre = partes[1] if len(partes) > 2 else "(raiz)"
        if pat and not pat.search(nombre):
            continue
        d = g[nombre]
        d["read"] += 1
        if fl["dibujo"] is None:
            continue
        d["con_dibujo"] += 1
        if fl["dibujable"]:
            d["dibujables"] += 1
            if fl["matriz"] is not None:
                d["con_matriz"] += 1
                d["x"].append(fl["matriz"][0][2])
                d["y"].append(fl["matriz"][1][2])
    out = []
    for nombre, d in g.items():
        caja = {"x": [min(d["x"]), max(d["x"])], "y": [min(d["y"]), max(d["y"])]} if d["x"] else None
        out.append({"grupo": nombre, **{k: d[k] for k in ("read", "con_dibujo", "dibujables", "con_matriz")}, "caja": caja})
    return out


# ------------------------------------------------------------------ cadena

def atributos_raros(nodo):
    """Atributos hoja con valor no habitual o ligados a columna (`tag=valor col=...`), sin los que el evaluador ya muestra como canales."""
    a = nodo.elem.find("attrs")
    out = []
    if a is None:
        return out
    for el in a.iter():
        if el is a or len(el):
            continue
        if el.tag in LEIDOS:
            continue
        v = el.get("val")
        if v not in HABITUAL or el.get("col"):
            out.append(f"{el.tag}={v}" + (f" col={el.get('col')}" if el.get("col") else ""))
    return out


def cadena(e, ev, ruta, cuadro):
    """Nodo propio y su cadena de transformación (de más cercano a más lejano) con canales en `cuadro`, apagado y atributos no habituales."""
    r = _nodo(e, ruta)
    cad = ev.cadena(r)
    filas = []
    for p in (r,) + tuple(x for x in cad if x != r):
        n = e.nodos[p]
        c = ev.canales(p, cuadro)
        cols = sorted(c.pop("columnas", {}) or {})
        filas.append({"ruta": p, "tipo": n.tipo, "apagado": bool(n.apagado),
                      "canales": {k: round(v, 4) for k, v in c.items() if isinstance(v, (int, float))}, "columnas": cols,
                      "atributos": atributos_raros(n)})
    return {"nodo": r, "cuadro": cuadro, "largo_cadena": len(cad), "nodos": filas}


# ------------------------------------------------------------------ arriba / abajo

def arriba(e, ruta, maximo=200):
    """Nodos aguas arriba por la entrada 0, en orden. Cada fila: tipo, ruta, apagado, otras entradas y otras fuentes de la entrada 0
    (un nodo puede tener varias; el recorrido sigue la primera, igual que `Escena.fuente`)."""
    act, vistos, filas = _nodo(e, ruta), set(), []
    while act and act not in vistos and len(filas) < maximo:
        vistos.add(act)
        n = e.nodos.get(act)
        fuentes = e.fuentes(act, 0)
        filas.append({"tipo": n.tipo if n else "?", "ruta": act, "apagado": bool(n.apagado) if n else None,
                      "otras_entradas": {str(p): list(s) for p, s in e.entradas(act).items() if p != 0},
                      "otras_fuentes_entrada0": [list(s) for s in fuentes[1:]]})
        act = fuentes[0][0] if fuentes else None
    return filas


def abajo(e, ruta, max_caminos=6):
    """Hasta `max_caminos` caminos aguas abajo (primero en profundidad). Cada paso: tipo, ruta, puerto de entrada, nº de puertos si es
    COMPOSITE y si está apagado (efectivo). `termina` dice cómo acaba el camino: tipo del último nodo (WRITE/DISPLAY ideal) o `sin salida`."""
    ini = _nodo(e, ruta)
    caminos = []

    def ir(r, cam, vistos):
        if len(caminos) >= max_caminos:
            return
        sal = e.salidas(r)
        if not sal:
            caminos.append(cam)
            return
        for _po, d, pi in sal:
            if d in vistos:
                continue
            n = e.nodos.get(d)
            paso = {"tipo": n.tipo if n else "?", "ruta": d, "entra_por": pi, "apagado": e.apagado_efectivo(d)}
            if n is not None and n.tipo == "COMPOSITE":
                paso["puertos"] = len(e.puertos_composite(d))
            ir(d, cam + [paso], vistos | {d})

    ir(ini, [], {ini})
    return [{"pasos": c, "termina": c[-1]["tipo"] if c else "sin salida"} for c in caminos]


# ------------------------------------------------------------------ comparar

def comparar(e, ev, piezas, cuadro, escala_x=1.0, escala_y=1.0, tol=1e-3, filtro=None):
    """Compara `matriz_campo` de cada pieza con la matriz de sightread: se espera `externa == escala * sightread` (fila x por `escala_x`,
    fila y por `escala_y`), con error absoluto <= `tol` por elemento. Una pieza dos veces se cuenta una. Devuelve conteos, las que no
    cumplen (con el máximo error) y los READ dibujables con dibujo que la lista externa no nombra."""
    pat = re.compile(filtro, re.I) if filtro else None
    sr = {fl["ruta"]: fl for fl in ev.nodos(cuadro, tipos=("READ",), solo_con_dibujo=False)}
    vistos, ok, fuera, sin_matriz, no_estan = set(), 0, [], [], []
    for p in piezas:
        i = e.ruta_norm(p["id"])
        if i in vistos:
            continue
        vistos.add(i)
        fl = sr.get(i)
        if fl is None:
            no_estan.append(i)
            continue
        m, pm = fl["matriz"], p["matriz_campo"]
        if m is None:
            sin_matriz.append(i)
            continue
        esc = (escala_x, escala_y)
        err = max(abs(pm[f][k] - esc[f] * m[f][k]) for f in range(2) for k in range(3))
        if err <= tol:
            ok += 1
            if not (pat and pat.search(i)):
                continue
        fuera.append({"id": i, "error_max": err, "sightread": m, "externa": pm})
    sin_listar = [r for r, fl in sr.items() if fl["dibujo"] is not None and fl["dibujable"] and r not in vistos]
    return {"cuadro": cuadro, "escala": [escala_x, escala_y], "tol": tol, "comparadas": ok + len(fuera), "ok": ok,
            "fuera": fuera, "sin_matriz_sightread": sin_matriz, "no_estan_en_escena_o_no_son_read": no_estan,
            "read_dibujables_no_listados": sin_listar}


# ------------------------------------------------------------------ texto

def _tope(lista, maximo):
    return lista if maximo is None or maximo <= 0 else lista[:maximo]


def texto_reads(filas, maximo):
    out = []
    for f in _tope(filas, maximo):
        out.append(f"{f['ruta']} | dib={f['dibujo']} | tvg={f['tvg']} | dibujable={f['dibujable']} apag={f['apagado']} | z={f['z']} | m={_m(f['matriz'])}"
                   f" | arriba={f['arriba_no_reconocidos']} | abajo={f['abajo_no_reconocidos'][:6]}"
                   + (f" | avisos={f['avisos']}" if f["avisos"] else ""))
    if maximo and len(filas) > maximo:
        out.append(f"... {len(filas) - maximo} filas más (--max 0 para todas)")
    return out


def texto_grupos(gs):
    out = []
    for g in gs:
        c = g["caja"]
        caja = f"x {c['x'][0]:.2f}..{c['x'][1]:.2f} y {c['y'][0]:.2f}..{c['y'][1]:.2f}" if c else "-"
        out.append(f"{g['grupo']:28s} read={g['read']:4d} con_dibujo={g['con_dibujo']:4d} dibujables={g['dibujables']:4d} con_matriz={g['con_matriz']:4d} {caja}")
    return out


def texto_cadena(d):
    out = [f"{d['nodo']} cuadro {d['cuadro']}: cadena de {d['largo_cadena']}"]
    for n in d["nodos"]:
        out.append(f"  {n['tipo']:16s} {n['ruta']}  apag={n['apagado']}")
        out.append(f"      {n['canales']} cols: {n['columnas']}")
        if n["atributos"]:
            out.append(f"      atributos: {n['atributos'][:20]}")
    return out


def texto_arriba(filas):
    return [f"{f['tipo']:28s} {f['ruta']}  apag={f['apagado']}  otras_entradas={f['otras_entradas']}"
            + (f"  otras_fuentes_entrada0={f['otras_fuentes_entrada0']}" if f["otras_fuentes_entrada0"] else "") for f in filas]


def texto_abajo(caminos):
    out = []
    for c in caminos:
        pasos = [f"{p['tipo']}:{p['ruta']}@in{p['entra_por']}" + (f"/{p['puertos']}" if "puertos" in p else "") + ("(APAGADO)" if p["apagado"] else "")
                 for p in c["pasos"]]
        out.append(" -> ".join(pasos) + f"   [termina: {c['termina']}]")
    return out


def texto_comparar(d, maximo):
    out = [f"cuadro {d['cuadro']}: comparadas {d['comparadas']}, dentro de tolerancia {d['ok']} (externa = sightread x {d['escala']}, tol {d['tol']})"]
    if d["no_estan_en_escena_o_no_son_read"]:
        out.append(f"  ids que no son READ de la escena: {len(d['no_estan_en_escena_o_no_son_read'])} p. ej. {d['no_estan_en_escena_o_no_son_read'][:3]}")
    if d["sin_matriz_sightread"]:
        out.append(f"  sightread sin matriz (cadena cortada): {d['sin_matriz_sightread'][:10]}")
    out.append(f"  READ dibujables con dibujo que la lista externa no nombra: {len(d['read_dibujables_no_listados'])} {d['read_dibujables_no_listados'][:20]}")
    for f in _tope(d["fuera"], maximo):
        out.append(f"  {f['id']} error_max={f['error_max']:.4g} sr={f['sightread']} ext={f['externa']}")
    if maximo and len(d["fuera"]) > maximo:
        out.append(f"  ... {len(d['fuera']) - maximo} más (--max 0 para todas)")
    return out


# ------------------------------------------------------------------ CLI

def _parser():
    p = argparse.ArgumentParser(prog="diag.py", description=__doc__.split("\n")[0])
    sub = p.add_subparsers(dest="cmd", required=True)

    def comun(sp, cuadro=True):
        sp.add_argument("escena", help=".xstage o carpeta que lo contiene")
        sp.add_argument("--json", action="store_true", help="salida JSON")
        sp.add_argument("--modo", choices=("harmony",), default="harmony", help="modo del Evaluador (solo harmony: el modo paridad se retiró)")
        if cuadro:
            sp.add_argument("--cuadro", type=int, default=1, help="fotograma (1 = primero)")

    s = sub.add_parser("reads", help="estado de los READ en un cuadro")
    comun(s)
    s.add_argument("--filtro", help="regex (sin distinguir mayúsculas) sobre la ruta del READ (o el grupo con --por-grupo); muestra todo lo que coincida")
    s.add_argument("--todos", action="store_true", help="incluye los READ sin anomalías")
    s.add_argument("--por-grupo", action="store_true", help="resumen por grupo de primer nivel")
    s.add_argument("--max", type=int, default=50, help="tope de filas en texto (0 = sin tope)")

    s = sub.add_parser("cadena", help="cadena de transformación de un nodo")
    comun(s)
    s.add_argument("nodo")

    s = sub.add_parser("arriba", help="nodos aguas arriba por la entrada 0")
    comun(s, cuadro=False)
    s.add_argument("nodo")

    s = sub.add_parser("abajo", help="caminos aguas abajo hasta WRITE/DISPLAY")
    comun(s, cuadro=False)
    s.add_argument("nodo")
    s.add_argument("--max-caminos", type=int, default=6)

    s = sub.add_parser("comparar", help="compara matrices contra un JSON externo de piezas")
    comun(s)
    s.add_argument("piezas", help='JSON {"piezas":[{"id": ruta, "matriz_campo": [[a,b,tx],[c,d,ty]]}]}')
    s.add_argument("--escala-x", type=float, default=1.0, help="factor esperado externa/sightread en la fila x (def. 1)")
    s.add_argument("--escala-y", type=float, default=1.0, help="ídem en la fila y (def. 1)")
    s.add_argument("--tol", type=float, default=1e-3, help="error absoluto máximo por elemento")
    s.add_argument("--filtro", help="regex: muestra también las piezas que coincidan aunque cumplan")
    s.add_argument("--max", type=int, default=15)
    return p


def main(argv=None):
    if hasattr(sys.stdout, "reconfigure"):
        sys.stdout.reconfigure(encoding="utf-8", errors="replace")
    a = _parser().parse_args(argv)
    try:
        e, ev = _abrir(a.escena, a.modo)
    except (FileNotFoundError, ValueError) as ex:
        print(f"error: {ex}", file=sys.stderr)
        return 2
    cab = {"escena": e.ruta.name, "nodos": len(e.nodos), "fotogramas": e.n_fotogramas, "avisos_escena": len(e.avisos)}
    if a.cmd == "reads":
        if a.por_grupo:
            datos = grupos(ev, a.cuadro, a.filtro)
            lineas = texto_grupos(datos)
        else:
            datos = reads(e, ev, a.cuadro, a.filtro, a.todos)
            lineas = texto_reads(datos, a.max)
            cab["read_mostrados"] = len(datos)
    elif a.cmd == "cadena":
        datos = cadena(e, ev, a.nodo, a.cuadro)
        lineas = texto_cadena(datos)
    elif a.cmd == "arriba":
        datos = arriba(e, a.nodo)
        lineas = texto_arriba(datos)
    elif a.cmd == "abajo":
        datos = abajo(e, a.nodo, a.max_caminos)
        lineas = texto_abajo(datos)
    else:
        piezas = json.loads(Path(a.piezas).read_text(encoding="utf-8"))["piezas"]
        datos = comparar(e, ev, piezas, a.cuadro, a.escala_x, a.escala_y, a.tol, a.filtro)
        lineas = texto_comparar(datos, a.max)
    if a.json:
        print(json.dumps({**cab, "avisos_evaluador": ev.avisos[:10], "resultado": datos}, ensure_ascii=False, indent=1))
    else:
        print("escena", cab["escena"], "nodos", cab["nodos"], "fotogramas", cab["fotogramas"], "avisos escena", cab["avisos_escena"])
        print("\n".join(lineas))
        if ev.avisos:
            print("avisos evaluador:", ev.avisos[:10])
    return 0


if __name__ == "__main__":
    sys.exit(main())
