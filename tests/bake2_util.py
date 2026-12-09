"""Fixtures 100 % sinteticos del horneador v2: escenas del generador de `sightread/sintetico` y un dibujo rectangular escrito con `tvg_minimo`.

Sin rutas absolutas ni nombres reales. Cada escena se escribe en una carpeta temporal del test (no junto a otras escenas).
"""
import sys
from pathlib import Path

RAIZ = Path(__file__).resolve().parents[1]
for p in (RAIZ, RAIZ / "sightread" / "sintetico"):
    if str(p) not in sys.path:
        sys.path.insert(0, str(p))

import generador  # noqa: E402
import tvg_minimo as w  # noqa: E402

from pegcraft import config  # noqa: E402

HAY_EXE = Path(config.EXE).is_file()

# Rectangulo de lineas finas (lapiz de 5 u.d.): 1594,20 x 1189,61 u.d. con centro (-205,32; 150,96) u.d. (dimensiones de C02 b)).
CENTRO_RECT = (-205.32, 150.96)
_RECT = (CENTRO_RECT[0] - 1594.20 / 2, CENTRO_RECT[1] - 1189.61 / 2, CENTRO_RECT[0] + 1594.20 / 2, CENTRO_RECT[1] + 1189.61 / 2)
_ID = 0x0D00000000000001


def dibujo_rectangulo():
    _, lin = w.forma(w.rectangulo(*_RECT), linea=_ID, grosor=5.0)
    return {"paleta": [{"id": _ID, "rgba": (20, 20, 20, 255), "nombre": "tinta"}], "artes": {"line": lin}}


def escribir_escena(carpeta, spec, resolucion=None, con_dibujo=True):
    """Escribe `<carpeta>/escena.xstage` (+ `elements/Dibujo_A/Dibujo_A-1.tvg`). `resolucion` = (ancho, alto) o un dict con `size`, `fovFit`, `fov`."""
    carpeta = Path(carpeta)
    carpeta.mkdir(parents=True, exist_ok=True)
    texto = generador.a_bytes(spec).decode("utf-8")
    if resolucion is not None:
        if isinstance(resolucion, tuple):
            resolucion = {"size": "%d,%d" % resolucion}
        ant = '<resolution name="HDTV_1080p24" size="1920,1080" fovFit="VerticalFitFov" fov="41.112090439166927"'
        assert ant in texto
        r = {"size": "1920,1080", "fovFit": "VerticalFitFov", "fov": "41.112090439166927", **resolucion}
        texto = texto.replace(ant, '<resolution name="HDTV_1080p24" size="%s" fovFit="%s" fov="%s"' % (r["size"], r["fovFit"], r["fov"]))
    ruta = carpeta / "escena.xstage"
    ruta.write_text(texto, encoding="utf-8")
    if con_dibujo:
        d = carpeta / "elements" / "Dibujo_A"
        d.mkdir(parents=True, exist_ok=True)
        w.escribir_archivo(d / "Dibujo_A-1.tvg", dibujo_rectangulo())
    return ruta


def _peg(nombre, **attrs):
    return {"tipo": "PEG", "nombre": nombre, "attrs": attrs}


def spec_marcadores(peg=None, cam_peg=None, cam_attrs=None, metrics=None, camara_declarada=True):
    """Tres READ marcadores (escalas 0,10 / 0,15 / 0,20) bajo un PEG `P`; opcionalmente una CAMERA alimentada por un PEG."""
    dib = {"drawing/element": {"col": "Col_Dibujo"}}
    nodos = [_peg("P", **(peg or {})),
             {"tipo": "READ", "nombre": "M0", "attrs": {**dib, "offset/x": 0.0, "offset/y": 0.0, "scale/x": 0.1, "scale/y": 0.1}},
             {"tipo": "READ", "nombre": "M1", "attrs": {**dib, "offset/x": 3.0, "offset/y": 0.0, "scale/x": 0.15, "scale/y": 0.15}},
             {"tipo": "READ", "nombre": "M2", "attrs": {**dib, "offset/x": 0.0, "offset/y": 2.5, "scale/x": 0.2, "scale/y": 0.2}},
             {"tipo": "COMPOSITE", "nombre": "Composite"}, {"tipo": "DISPLAY", "nombre": "Pantalla"}]
    enl = [{"origen": "P", "destino": m} for m in ("M0", "M1", "M2")]
    enl += [{"origen": m, "destino": "Composite", "puerto_destino": i} for i, m in enumerate(("M0", "M1", "M2"))]
    enl.append({"origen": "Composite", "destino": "Pantalla"})
    spec = {"nombre": "marcadores", "fotogramas": 1, "elementos": [{"id": 2, "nombre": "Dibujo_A", "carpeta": "Dibujo_A", "dibujos": ["1"]}],
            "columnas": [{"nombre": "Col_Dibujo", "tipo": 0, "elemento": 2, "secuencias": [{"cuadros": "1-999", "dibujo": "1"}]}],
            "nodos": nodos, "enlaces": enl}
    if metrics:
        spec["metrics"] = metrics
    if cam_peg is not None or cam_attrs is not None:
        a = {"offset/x": 0, "offset/y": 0, "offset/z": 12, "pivot/x": 0, "pivot/y": 0, "angle": 0, "overrideSceneFov": False,
             "fov": 41.112, "nearPlane": 1, "farPlane": 1000}
        a.update(cam_attrs or {})
        nodos += [{"tipo": "CAMERA", "nombre": "Camara_A", "attrs": a}, _peg("Camara_Peg", **(cam_peg or {}))]
        enl.append({"origen": "Camara_Peg", "destino": "Camara_A"})
        if camara_declarada:
            spec["camara"] = "Camara_A"
    return spec


def centros(ir):
    """Id del grupo de cada READ -> (x, y) en px del centro del rectangulo, segun la transformacion que escribio el horneador."""
    out = {}
    cx, cy = CENTRO_RECT

    def rec(nodos):
        for n in nodos:
            if n["type"] == "group" and "transform" in n:
                a, b, c, d, e, f = n["transform"]
                out[n["id"].split("/")[-1]] = (a * cx + c * cy + e, b * cx + d * cy + f)
            elif n["type"] == "group":
                rec(n["children"])
    rec(ir["layers"])
    return out


def spec_cartas(cartas, composite_extra=None, modo=None, salida="W"):
    """Cartas opacas bajo un PEG con `position/z` a un COMPOSITE y un WRITE. `cartas`: {nombre: dict(z=, puerto=, color=(r,g,b,a), cadena=[z...])}."""
    nodos, enl = [], []
    colores = {"A": (255, 0, 0, 255), "B": (0, 255, 0, 255), "C": (0, 0, 255, 255)}
    for n, c in cartas.items():
        zs = c.get("cadena") or [c.get("z", 0.0)]
        previo = None
        for i, z in enumerate(zs):
            pn = "P%s%d" % (n, i)
            nodos.append(_peg(pn, **{"position/z": z}))
            if previo:
                enl.append({"origen": previo, "destino": pn})
            previo = pn
        r, g, b, a = c.get("color", colores.get(n, (200, 100, 50, 255)))
        nodos.append({"tipo": "COLOR_CARD", "nombre": "C" + n, "attrs": {
            "depth": 0, "offsetZ": {"val": c.get("offset_z", -12), "defaultValue": -12},
            "color/red": r, "color/green": g, "color/blue": b, "color/alpha": a, "color/preferredUi": "separate"}})
        enl.append({"origen": previo, "destino": "C" + n})
    return nodos, enl


def spec_plana(cartas, extra_attrs=None, apagado=False, nombre="plana"):
    """Un COMPOSITE `K` con las cartas en sus puertos y un WRITE `W`."""
    nodos, enl = spec_cartas(cartas)
    nodos.append({"tipo": "COMPOSITE", "nombre": "K", "attrs": extra_attrs or {}, "apagado": apagado})
    nodos.append({"tipo": "WRITE", "nombre": "W"})
    for n, c in cartas.items():
        enl.append({"origen": "C" + n, "destino": "K", "puerto_destino": c["puerto"]})
    enl.append({"origen": "K", "destino": "W"})
    return {"nombre": nombre, "fotogramas": 1, "nodos": nodos, "enlaces": enl}


def spec_anidada(interior, modo_interior, output_z, fuera, apagar_interior=False):
    """Composite interior `K1` (cartas de `interior`) conectado al puerto `fuera['puerto_k1']` de `K2`, que lleva ademas la carta `fuera` (C)."""
    nodos, enl = spec_cartas({**interior, "C": fuera["carta"]})
    nodos.append({"tipo": "COMPOSITE", "nombre": "K1", "attrs": {"compositeMode": modo_interior, "outputZ": output_z}, "apagado": apagar_interior})
    nodos.append({"tipo": "COMPOSITE", "nombre": "K2"})
    nodos.append({"tipo": "WRITE", "nombre": "W"})
    for n, c in interior.items():
        enl.append({"origen": "C" + n, "destino": "K1", "puerto_destino": c["puerto"]})
    enl.append({"origen": "K1", "destino": "K2", "puerto_destino": fuera["puerto_k1"]})
    enl.append({"origen": "CC", "destino": "K2", "puerto_destino": fuera["carta"]["puerto"]})
    enl.append({"origen": "K2", "destino": "W"})
    return {"nombre": "anidada", "fotogramas": 1, "nodos": nodos, "enlaces": enl}


def frente(ir):
    """Id del ultimo elemento (el que queda arriba) de un scene_ir de cartas, bajando por los grupos."""
    n = ir["layers"][-1]
    while n["type"] == "group" and "transform" not in n:
        n = n["children"][-1]
    return n["id"].split("/")[-1]


def pixel(png, x, y):
    from PIL import Image
    with Image.open(png) as im:
        return im.convert("RGBA").getpixel((x, y))
