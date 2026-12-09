"""Deformadores de la cadena de un READ: `OffsetModule` (DF01), `CurveModule` (DF02), `KinematicOutputModule` (DC01) y los avisos de lo abierto (MZ01).

DF01 (Harmony 24.0.2, 1920x1080, metricas por omision; error <= 0,03 grados y <= 0,5 px). En px del lienzo, y hacia abajo, c = centro:

    Prest = (cx + 60 rx, cy - 45 ry)        rx, ry = restingOffset.X/Y (campos)
    D     = (60 (ox - rx), -45 (oy - ry))   ox, oy = offset.X/Y (campos)
    phi(o) = atan2(45 sen o, 60 cos o)      o en grados; phi en px
    dth   = phi(orientation) - phi(restingOrientation)       (positivo = antihorario visible)
    p'    = R_px(dth) (p - Prest) + Prest + D

La rotacion es **rigida en px** (no en campos) y el pivote es la posicion de reposo. Aqui se escribe en el espacio de matriz `mu` (isotropo, y hacia
arriba): 60 px por campo en x y 45 en y son `kx` y `ky` de las metricas (`2 aX / (aY nY)` y `2 / nY`), asi que 60 / 45 salen de las metricas de la
escena y no se escriben como numeros; con 1920x1080 y metricas por omision dan exactamente 60 y 45 (DF01).

**Correccion del Paso 4b (regla DF02, tercera pasada):** el giro rigido de DF01 vale solo cuando los `CurveModule` aguas abajo son **locales**
(`localReferential` Y) y estan en reposo: entonces toda la cadena se mueve como un cuerpo y la deformacion es una matriz 2x3 (`matriz_offset`).
Con Curves **absolutos** (`localReferential` N, 30 215 de 30 331 nodos de los rigs) la `orientation` del Offset no gira nada y su `offset` solo mueve el
inicio del primer tramo: no es una matriz, es una deformacion por punto (DF02, `curvas.py`). La matriz del READ no cambia nunca por un Curve (R16): lo que
se deforma son los puntos de control de cada contorno, que `deformar_formas` emite ya deformados.

Cadenas (DF01, tabla de la regla):
  PEG -> Offset -> Curve -> DC -> READ     dibuja; la cadena deforma el dibujo (DF01 si es rigida, si no DF02)
  PEG -> Offset -> READ, PEG -> Offset -> DC -> READ     el READ no dibuja nada (0 px): sin `CurveModule` aguas abajo del Offset se apaga el dibujo

DC01: un `KinematicOutputModule` entre la cadena y el PEG de la cabeza (DC -> K -> PEG -> READ) no deforma el dibujo: mueve la matriz de la pieza que
recibe la cadena, `M_K = T(P3c) R(Ac - Ar) T(-P3r)` (`curvas.matriz_kinematic`), sin escala. Va entre el PEG padre de la cadena y el de la cabeza.

Lo que NO esta medido y se avisa (nunca se descarta en silencio):
  - `influenceType` Eliptico o Forma, `symmetric` falso y `closePath` en un Curve que no es el ultimo (DF02 6);
  - DC01 abierto: `outputKinematicChain` 2..n, varios KinematicOutput en la misma cadena; DC02 (paso 5d): varias cadenas en un DC por un KinematicOutput,
    un `TransformationSwitch` apagado y un puerto sin Curves;
  - MZ01: `BezierMesh` (la ley de la superficie esta sin cerrar; no se aplica);
  - el orden del Offset respecto de una transformacion propia del READ o de un PEG intermedio (DF01 se midio con ambos en reposo);
  - mas de un Offset en la cadena, PEG con sesgo o con 3D, metricas o resolucion con otro px por campo (P02), camara con zoom distinto de 1;
  - el ancho del trazo y el degradado de una forma deformada (no se deforman).
"""
from __future__ import annotations

import math
import re
from dataclasses import dataclass, field

import numpy as np

from . import afin, curvas as C
from . import degradados as D
from .curvas import fase  # noqa: F401  (DF01/DF02: `phi`; tambien lo usan las pruebas desde aqui)

TIPO_OFFSET = "OffsetModule"
TIPO_CURVE = "CurveModule"
TIPO_KINEMATIC = "KinematicOutputModule"
TIPO_DC = "DeformationCompositeModule"
TIPO_SWITCH = "TransformationSwitch"
TIPO_MESH = "BezierMesh"
TRANSFORMA = ("PEG", "StaticConstraint")

# Valores por omision de Harmony 24.0.2 (`atributos_tipos_harmony.json` de la entrega del paso 4) para lo que el XML no trae.
OFFSET_POR_OMISION = {"restingoffset/x": 1.0, "restingoffset/y": 0.0, "restingorientation": 0.0, "offset/x": 1.0, "offset/y": 0.0, "orientation": 0.0}
CURVE_POR_OMISION = {"restingoffset/x": 6.0, "restingoffset/y": 0.0, "restlength0": 2.0, "restingorientation0": 0.0, "restlength1": 2.0,
                     "restingorientation1": 0.0, "offset/x": 6.0, "offset/y": 0.0, "length0": 2.0, "orientation0": 0.0, "length1": 2.0, "orientation1": 0.0}


def matriz_offset(kx: float, ky: float, reposo_xy, reposo_o: float, xy, o: float):
    """DF01: matriz afin (mu, y arriba) del Offset: `T(D) T(Prest) R(dth) T(-Prest)`. Identidad exacta si offset y orientacion son los de reposo.
    Es la deformacion completa de una cadena de Curves locales en reposo (DF02 5)."""
    rx, ry = reposo_xy
    ox, oy = xy
    dth = fase(o, kx, ky) - fase(reposo_o, kx, ky)
    px_, py_ = rx * kx, ry * ky                                   # Prest en mu (y arriba)
    d = ((ox - rx) * kx, (oy - ry) * ky)                          # D en mu
    return afin.mul(afin.traslacion(*d), afin.mul(afin.traslacion(px_, py_), afin.mul(afin.giro(dth), afin.traslacion(-px_, -py_))))


def _num(v, defecto=0.0):
    try:
        x = float(v)
    except (TypeError, ValueError):
        return defecto
    return x if math.isfinite(x) else defecto


def _bool(v, defecto: bool) -> bool:
    """Un booleano de un `.xstage` (`true`/`false`, `Y`/`N`); `None` o ilegible = el valor por omision."""
    if v is None:
        return defecto
    t = str(v).strip().lower()
    if t in ("true", "y", "yes", "1", "t"):
        return True
    if t in ("false", "n", "no", "0", "f"):
        return False
    return defecto


def atributos(ev, ruta: str, f: int) -> dict:
    """Atributos hoja del nodo en `f` con los nombres en minuscula (`offset/x`, `restlength0`, `localreferential`...): el XML de Harmony los escribe asi."""
    return {k.lower().replace(".", "/"): v for k, v in ev.atributos(ruta, f).items()}


def leer_offset(ev, ruta: str, f: int) -> dict:
    """Valores del `OffsetModule` en `f`: `reposo` (campos), `reposo_o`, `offset` (campos), `o` (grados). Lo que el XML no trae vale el de Harmony."""
    a = atributos(ev, ruta, f)
    g = lambda k: _num(a.get(k), OFFSET_POR_OMISION[k])      # noqa: E731
    return {"reposo": (g("restingoffset/x"), g("restingoffset/y")), "reposo_o": g("restingorientation"), "offset": (g("offset/x"), g("offset/y")),
            "o": g("orientation")}


def leer_curve(ev, ruta: str, f: int) -> dict:
    """Valores del `CurveModule` en `f`: `local`, `cerrar`, `reposo` y `actual` (`(ox, oy, L0, a0, L1, a1)`), `influencia`, `simetrico`."""
    a = atributos(ev, ruta, f)
    g = lambda k: _num(a.get(k), CURVE_POR_OMISION[k])       # noqa: E731
    return {"local": _bool(a.get("localreferential"), True), "cerrar": _bool(a.get("closepath"), False),
            "reposo": (g("restingoffset/x"), g("restingoffset/y"), g("restlength0"), g("restingorientation0"), g("restlength1"), g("restingorientation1")),
            "actual": (g("offset/x"), g("offset/y"), g("length0"), g("orientation0"), g("length1"), g("orientation1")),
            "influencia": a.get("influencetype"), "simetrico": _bool(a.get("symmetric"), True)}


@dataclass
class Deformacion:
    """Resultado para un READ: `matriz` (mu) a componer entre el PEG y el READ cuando la cadena es rigida (DF01; `None` = identidad), `deformar`
    (`curvas.Deformador` en el espacio local del PEG padre: DF02; `None` = ninguna), `k` (`(ruta del PEG padre de la cadena o None, M_K)`: DC01),
    `visible` (False = DF01 apaga el dibujo) y los avisos: `locales` (por READ, sin ': ' dentro) y `globales` (con la ruta)."""
    matriz: tuple | None = None
    deformar: object | None = None
    k: tuple | None = None
    visible: bool = True
    locales: list = field(default_factory=list)
    globales: list = field(default_factory=list)


def _es_identidad(m, tol=1e-9) -> bool:
    return all(abs(a - b) <= tol for fa, fb in zip(m, afin.IDENTIDAD) for a, b in zip(fa, fb))


def _cadena_de(ev, filas: list, f: int, kx: float, ky: float, avisos: list):
    """DF02: arma las cadenas de reposo y actual de un tramo de la cadena (filas de `cadena_deformacion`: Offsets y Curves, de la raiz a la punta).
    Devuelve `(rep, act, offset_leido, curvas_leidas)` o `None` si no hay nada que construir. Varios Offset o un Offset tras un Curve se avisan."""
    offsets = [(i, r) for i, r in enumerate(filas) if r["tipo"] == TIPO_OFFSET]
    curves = [(i, r) for i, r in enumerate(filas) if r["tipo"] == TIPO_CURVE]
    if not offsets and not curves:
        return None
    primer_curve = curves[0][0] if curves else len(filas)
    antes = [r for i, r in offsets if i < primer_curve]
    despues = [r for i, r in offsets if i > primer_curve]
    elegidos = antes or [r for _, r in offsets]
    inicio = elegidos[-1] if elegidos else None
    if len(offsets) > 1:
        avisos.append(f"{len(offsets)} OffsetModule en la cadena: solo el ultimo anterior al primer CurveModule fija el inicio, los demas no estan medidos (DF02)")
    if despues:
        avisos.append("OffsetModule despues de un CurveModule, sin regla (DF02), no se aplica")
    off = leer_offset(ev, inicio["ruta"], f) if inicio is not None else None
    cs = [leer_curve(ev, r["ruta"], f) for _, r in curves]
    for (_, r), c in zip(curves, cs):
        if c["influencia"] is not None and "infinit" not in str(c["influencia"]).lower():
            avisos.append(f"DF02 influenceType {c['influencia']!r} en {r['ruta']}, solo Infinito esta medido (los rigs usan 24 794 de 24 794), se trata como Infinito")
        if not c["simetrico"]:
            avisos.append(f"DF02 symmetric = N en {r['ruta']}: sin medir, se ignora")
    for (_, r), c in list(zip(curves, cs))[:-1]:
        if c["cerrar"]:
            avisos.append(f"DF02 closePath en {r['ruta']}, que no es el ultimo Curve de la cadena, sin modelar (no aparece en los rigs), se ignora")
    ultimo = len(cs) - 1
    o_rep = (off["reposo"], off["reposo_o"]) if off else None
    o_act = (off["offset"], off["o"]) if off else None
    rep = C.construir(o_rep, [(c["local"], c["cerrar"] and i == ultimo, c["reposo"]) for i, c in enumerate(cs)], kx, ky)
    act = C.construir(o_act, [(c["local"], c["cerrar"] and i == ultimo, c["actual"]) for i, c in enumerate(cs)], kx, ky)
    return rep, act, off, cs


def _avisos_de_cadena(ev, filas: list, f: int, locales: list) -> None:
    """DC01 / MZ01: lo abierto que cruza la cadena (se avisa; nada se aplica de lo que no esta medido)."""
    for r in filas:
        if r["tipo"] == TIPO_DC:
            a = atributos(ev, r["ruta"], f)
            n = _num(a.get("outputkinematicchain"), 1.0)
            if n != 1:
                locales.append(f"DC01 outputKinematicChain = {n:g} en {r['ruta']}, solo la cadena 1 esta medida (se usa la cadena que llega al DC)")
        elif r["tipo"] == TIPO_MESH:
            locales.append(f"MZ01 BezierMesh {r['ruta']} en la cadena, la superficie de la malla no tiene regla (parcial), no se aplica")


def _cadenas_del_dc(ev, escena, dc: dict, f: int, kx: float, ky: float, avisos: list) -> list:
    """DC02: una cadena por puerto de entrada de `dc`, cada una desde su Offset hasta el nodo que llega a ese puerto (los tramos compartidos, como
    `Offset -> Curve_1 -> {Curve_2 | Curve_3 -> Curve_4}`, forman parte de los caminos que los cruzan; una Curve que solo alimenta a otras no necesita puerto
    propio). Devuelve `[(rep, act, off, curvas)]`; un puerto sin Curves se avisa y no cuenta."""
    hechas = []
    for puerto, fuente in dc["entradas"]:
        if fuente is None:
            continue
        filas = [r for r in ev.cadena_deformacion(fuente[0], f)["nodos"] if not escena.apagado_efectivo(r["ruta"])]
        if any(r["tipo"] == TIPO_KINEMATIC for r in filas):
            avisos.append(f"DC02 el puerto {puerto} de {dc['ruta']} pasa por un KinematicOutputModule, no medido, la cadena se toma desde el KinematicOutput")
            filas = filas[max(i for i, r in enumerate(filas) if r["tipo"] == TIPO_KINEMATIC) + 1:]
        h = _cadena_de(ev, [r for r in filas if r["tipo"] in (TIPO_OFFSET, TIPO_CURVE)], f, kx, ky, avisos)
        if h is None or not h[3]:
            avisos.append(f"DC02 el puerto {puerto} de {dc['ruta']} no trae un CurveModule, no compite por ningun punto")
            continue
        hechas.append(h)
    return hechas


TOL_EMPATE_PX = 0.5          # DC02: dos cadenas a igual distancia del punto dentro de ~0,5 px empatan (el desplazamiento es el promedio)


def _varias_cadenas(ev, escena, dc: dict, f: int, kx: float, ky: float, px_por_mu: float, local, out: Deformacion) -> bool:
    """DC02: un DC con varias cadenas deforma el READ con `curvas.DeformadorVarios`: cada punto sigue SOLO la cadena mas cercana a su curva de reposo (sin
    rayos tangentes de extremo), con el promedio en los empates. Devuelve `False` si menos de dos puertos traen curvas: entonces vale la cadena unica de
    DF02 (con sus rayos). Con todas las curvas locales y en reposo y el mismo Offset, la cadena entera se mueve como un cuerpo (DF01, como en DF02 5)."""
    avisos: list = []
    hechas = _cadenas_del_dc(ev, escena, dc, f, kx, ky, avisos)
    out.locales.extend(a for a in dict.fromkeys(avisos) if a not in out.locales)
    if len(hechas) < 2:
        return False
    if all(c["local"] and c["reposo"] == c["actual"] for h in hechas for c in h[3]) and all(h[2] == hechas[0][2] for h in hechas):
        off = hechas[0][2]
        if off is not None:
            m = matriz_offset(kx, ky, off["reposo"], off["reposo_o"], off["offset"], off["o"])
            if not _es_identidad(m):
                out.matriz = m
        return True
    if all(C.sin_cambio(rep, act) for rep, act, _, _ in hechas):
        return True
    d = C.DeformadorVarios([(rep, act) for rep, act, _, _ in hechas], TOL_EMPATE_PX / px_por_mu)
    if not d.util:
        out.locales.append("DF02 las cadenas de curvas de reposo del DC no tienen longitud, no se deforma")
        return True
    out.deformar = d
    if not _es_identidad(local):
        out.locales.append("DF02 se midio con el READ en la identidad: el orden de la deformacion respecto de la matriz propia del READ es un supuesto")
    return True


def analizar(ev, escena, ruta_read: str, f: int, kx: float, ky: float, cadena_mu, local, px_por_mu: float = 540.0) -> Deformacion:
    """Lee la cadena aguas arriba de un READ y calcula su deformacion (DF01/DF02) y la matriz de DC01. `cadena_mu` = matriz del PEG; `local` = matriz
    propia del READ (ambas en mu). `Deformacion.k` lleva la ruta del PEG padre de la cadena que alimenta al KinematicOutput (o `None`: el mundo).
    DC02: un DC con varias cadenas (`curvas.DeformadorVarios`, empate dentro de `TOL_EMPATE_PX` px de lienzo = `px_por_mu` px por mu) y un
    `TransformationSwitch` (la entrada elegida entrega su transformacion: `Evaluador.cadena_deformacion` ya sigue esa entrada)."""
    out = Deformacion()
    todas = ev.cadena_deformacion(ruta_read, f)["nodos"]
    for r in todas:
        if r["tipo"] == TIPO_SWITCH and (r["apagado"] or escena.apagado_efectivo(r["ruta"])):
            out.locales.append(f"DC02 el TransformationSwitch {r['ruta']} esta apagado, no medido (se toma la entrada 0)")
    filas = todas
    activos = [r for r in filas if r["ruta"] != ruta_read and not escena.apagado_efectivo(r["ruta"])]
    _avisos_de_cadena(ev, activos, f, out.locales)
    # La cadena se parte en los KinematicOutput: lo que queda aguas arriba de uno es su cadena (DC01); lo que queda aguas abajo del ultimo deforma el READ.
    segmento, ks, peg, peg_seg, dc_varios = [], [], None, None, None
    for r in activos:
        if r["tipo"] in TRANSFORMA:
            peg = r["ruta"]
        elif r["tipo"] == TIPO_DC and len(r.get("entradas") or []) > 1:
            dc_varios = r
        elif r["tipo"] == TIPO_KINEMATIC:
            if dc_varios is not None:
                out.locales.append(f"DC02 {dc_varios['ruta']} con varias cadenas aguas arriba de un KinematicOutputModule, no medido (se usa la cadena del puerto 0)")
                dc_varios = None
            ks.append({"ruta": r["ruta"], "filas": segmento, "peg": peg_seg})
            segmento, peg_seg = [], None
        elif r["tipo"] in (TIPO_OFFSET, TIPO_CURVE):
            if not segmento:
                peg_seg = peg
            segmento.append(r)
    if len(ks) > 1:
        out.locales.append(f"DC01 {len(ks)} KinematicOutputModule en la cadena, solo uno esta medido, ninguno se aplica")
    elif ks:
        k = ks[0]
        hecha = _cadena_de(ev, k["filas"], f, kx, ky, out.locales)
        if hecha is not None:
            mk = C.matriz_kinematic(hecha[0], hecha[1])
            if not _es_identidad(mk, 1e-12):
                out.k = (k["peg"], mk)
    if dc_varios is not None and _varias_cadenas(ev, escena, dc_varios, f, kx, ky, px_por_mu, local, out):
        return out                                                      # DC02: el DC con varias cadenas ya fijo la deformacion del READ
    if not segmento:
        return out
    # Offset sin Curve aguas abajo: Harmony no dibuja el READ (DF01)
    if any(r["tipo"] == TIPO_OFFSET for r in segmento) and not any(r["tipo"] == TIPO_CURVE for r in segmento):
        o = next(r for r in segmento if r["tipo"] == TIPO_OFFSET)
        out.visible = False
        out.globales.append(f"DF01: el OffsetModule {o['ruta']} no tiene un CurveModule aguas abajo: Harmony no dibuja {ruta_read} (0 px)")
        return out
    hecha = _cadena_de(ev, segmento, f, kx, ky, out.locales)
    if hecha is None:
        return out
    rep, act, off, cs = hecha
    if all(c["local"] and c["reposo"] == c["actual"] for c in cs):
        # DF02 5: Curves locales en reposo = la cadena entera se mueve como un cuerpo: el giro rigido de DF01 (matriz, sin tocar las formas)
        if off is not None:
            m = matriz_offset(kx, ky, off["reposo"], off["reposo_o"], off["offset"], off["o"])
            if not _es_identidad(m):
                out.matriz = m
                if not (_es_identidad(cadena_mu) and _es_identidad(local)):
                    out.locales.append("DF01 solo se midio con el PEG y el READ en la identidad, el orden del Offset respecto de ellos (PEG por fuera, READ por dentro) es un supuesto")
        return out
    if C.sin_cambio(rep, act):
        return out
    d = C.Deformador(rep, act)
    if not d.util:
        out.locales.append("DF02 la cadena de curvas de reposo no tiene longitud, no se deforma")
        return out
    out.deformar = d
    if not _es_identidad(local):
        out.locales.append("DF02 se midio con el READ en la identidad: el orden de la deformacion respecto de la matriz propia del READ es un supuesto")
    return out


_SOLO_MLCZ = re.compile(r"[MLCZ0-9eE+\-.\s]*")      # las rutas de `a_svg`: otros comandos (Q, A, relativos) no se leen y se avisan


def _numero(v: float) -> str:
    s = ("%.6f" % v).rstrip("0").rstrip(".")
    return "0" if s in ("-0", "") else s


def deformar_formas(formas: list, a, deformador, avisos: list, ruta: str = "") -> list:
    """DF02: devuelve las `formas` (nodos `shape` en unidades del dibujo) con los puntos de control (anclas y manijas) deformados; la lista de entrada
    (cache) no se toca. `a` = matriz dibujo -> espacio local del PEG padre (mu: la del READ por la escala del dibujo): se deforma `q = a^-1 D(a p)`, asi la
    matriz del READ no cambia (R16). No se subdivide: Harmony deforma los puntos de control del trazo (DF02 6). Una forma con degradado lleva la ruta en
    el marco de su contorno (`transform`): se deforma igual y el degradado queda en el marco sin deformar (aviso). El ancho del trazo no se deforma."""
    leidas, pts, sin_leer = [], [], 0
    for fm in formas:
        geo = fm.get("geometry") or {}
        cmds = D.leer_ruta(geo["path"]) if "path" in geo and _SOLO_MLCZ.fullmatch(geo["path"]) else None
        m = None
        if cmds is not None:
            t = fm.get("transform")
            marco = afin.IDENTIDAD if t is None else ((t[0], t[2], t[4]), (t[1], t[3], t[5]))      # `scene_ir` [a b c d e f] -> 2x3
            m = afin.mul(a, marco)
            if afin.inversa(m) is None:
                cmds = None
        if cmds is None:
            sin_leer += 1 if "path" in geo else 0
            leidas.append(None)
            continue
        p = np.array(D.todos_los_puntos(cmds), float).reshape(-1, 2)
        pts.append(np.stack([m[0][0] * p[:, 0] + m[0][1] * p[:, 1] + m[0][2], m[1][0] * p[:, 0] + m[1][1] * p[:, 1] + m[1][2]], 1))
        leidas.append((cmds, m))
    q = deformador(np.concatenate(pts)) if pts else np.zeros((0, 2))
    out, k, degradado = [], 0, False
    for fm, ley in zip(formas, leidas):
        if ley is None:
            out.append(fm)
            continue
        cmds, m = ley
        n = sum(len(p) for _, p in cmds)
        inv = afin.inversa(m)
        qq = q[k:k + n]
        k += n
        x = inv[0][0] * qq[:, 0] + inv[0][1] * qq[:, 1] + inv[0][2]
        y = inv[1][0] * qq[:, 0] + inv[1][1] * qq[:, 1] + inv[1][2]
        partes, j = [], 0
        for c, p in cmds:
            partes.append(c)
            for _ in p:
                partes.append(_numero(x[j]))
                partes.append(_numero(y[j]))
                j += 1
        out.append({**fm, "geometry": {**fm["geometry"], "path": " ".join(partes)}})
        degradado = degradado or D.es_degradado(fm)
    if sin_leer:
        avisos.append(f"DF02: {sin_leer} forma(s) de {ruta} con una ruta que no se puede leer (solo M/L/C/Z): quedan sin deformar")
    if degradado:
        avisos.append(f"DF02: {ruta} tiene degradados sobre una forma deformada: el degradado y el ancho del trazo no se deforman (no medido)")
    return out


def aviso_metricas(m, res, id_: str = "DF01") -> str | None:
    """DF01: fuera de las medidas (1920x1080, `kx` del Offset = `W aY / (aX nY)` px por campo en x) devuelve el aviso; si no, `None`."""
    esperado = res.ancho * m.aY / (m.aX * m.nY)                 # px por campo en x de DF01 / P02
    real = m.kx * res.alto / 2.0                                 # lo que usa la matriz mu con ajuste vertical
    if abs(esperado - real) > 1e-6 * max(1.0, abs(esperado)) or res.fov_fit != "VerticalFitFov":
        return (f"{id_} con metricas o resolucion distintas de las medidas (px por campo en x: regla {esperado:g}, aqui {real:g}; "
                f"ajuste {res.fov_fit}), se usa kx y ky de las metricas")
    return None
