"""Utilidades de las pruebas del Paso 4b: lee los casos sinteticos de Harmony (nombres de scripting: `offset.X`, `Length0`, `localReferential`...) y arma las cadenas de
`pegcraft.bake2.curvas` en px del lienzo (kx = 60, ky = 45, y hacia arriba), que es la unidad de la regla."""
import json
import sys
from pathlib import Path

DATOS = Path(__file__).resolve().parent / "datos"
RAIZ = Path(__file__).resolve().parents[1]
if str(RAIZ) not in sys.path:
    sys.path.insert(0, str(RAIZ))

from pegcraft.bake2 import curvas as C  # noqa: E402

KX, KY = 60.0, 45.0          # px por campo de la regla (1920x1080, metricas por omision); en el horneador salen de las metricas


def si(v, defecto=True):
    """Booleano de Harmony ('Y'/'N') o de un XML ('true'/'false'); `None` = el valor por omision."""
    if v is None:
        return defecto
    return str(v).strip().lower() in ("y", "yes", "true", "1", "t")


def offset_de(d):
    """`(reposo, actual)` de un OffsetModule, cada uno `((x, y), orientacion)`; `None` sin Offset."""
    if not d:
        return None, None
    rep = ((d["restingOffset.X"], d["restingOffset.Y"]), d["restingOrientation"])
    act = ((d["offset.X"], d["offset.Y"]), d["orientation"])
    return rep, act


def curva_de(d):
    """`(local, cerrar, reposo6, actual6)` de un CurveModule; los seis son `(ox, oy, L0, a0, L1, a1)`."""
    rep = (d["restingOffset.X"], d["restingOffset.Y"], d["restLength0"], d["restingOrientation0"], d["restLength1"], d["restingOrientation1"])
    act = (d["offset.X"], d["offset.Y"], d["Length0"], d["orientation0"], d["Length1"], d["orientation1"])
    return si(d.get("localReferential")), si(d.get("closePath"), False), rep, act


def cadenas(offset, curvas, kx=KX, ky=KY):
    """-> `(reposo, actual)` (`Cadena` de `curvas.construir`) de un Offset y una lista de Curves con nombres de Harmony."""
    o_rep, o_act = offset_de(offset)
    cs = [curva_de(c) for c in curvas]
    rep = C.construir(o_rep, [(lo, ce, r) for lo, ce, r, _ in cs], kx, ky)
    act = C.construir(o_act, [(lo, ce, a) for lo, ce, _, a in cs], kx, ky)
    return rep, act


def casos_df02():
    return json.loads((DATOS / "df02_casos.json").read_text(encoding="utf-8"))["casos"]


def casos_dc01():
    return json.loads((DATOS / "dc01_casos.json").read_text(encoding="utf-8"))["corridas"]
