"""Evaluación de una escena en un fotograma: canales, cadena de transformadores, Z, matriz y dibujo (reglas R1-R12 y modos: ver docs/PROCEDENCIA.md).

    ev = Evaluador(abrir(ruta))                   # modo "harmony" (el único)
    ev.nodos(12)                                   # READ con dibujo: ruta, tipo, padre, apagado, dibujable, matriz, z, dibujo, avisos
    ev.canales("Top/G/Peg", 12)                    # escala.x, rotacion, pivote.x, posicion.x ...
    ev.cadena("Top/G/Dibujo")                      # transformadores, del más cercano al más lejano
    ev.cadena_deformacion("Top/G/Dibujo", 12)      # todo lo que cruza, raíz -> punta, con el puerto activo de cada TransformationSwitch
    ev.atributos("Top/G/Curve", 12)                # atributos crudos evaluados (offset/x, restlength0, influencetype...)

Modo: ``"harmony"`` (el único; el modo de compatibilidad «paridad» se retiró, etiqueta ``antes-del-retiro-paridad``). Medido en Harmony sobre escenas
sintéticas (A4-01..A4-05): PEG apagado = identidad (no transforma ni suma su Z), sesgo K(θ)=[[1,sin θ],[0,cos θ]] en orden R·K·S, matriz compuesta en espacio de
matriz y devuelta en campos con F = D⁻¹·M·D. Desde el paso 3a suma además dos reglas medidas (C02, C01): el pivote implícito del READ en métricas no estándar
(``c_x`` campos en x, ver ``pivote_implicito_x``) y las columnas que Harmony no evalúa (pivote de un PEG y atributos del nodo CAMERA: vale el ``val``). El
desplazamiento de RENDER del dibujo (``c_x`` campos sin escala ni giro) no es de la matriz: lo aplica quien dibuja.

Hechos: R1 P21/P33; R3 P21-P24; R4 P41; R5-R7 P42, P44-P46; R9 P48; R10 P49; R11 P18/P20/P30. Solo biblioteca estándar. Solo lectura.
"""
from __future__ import annotations

import math
import re
from typing import Any

from .dibujos import DibujoRef, dibujo_de
from .restriccion import ley_dos_puntos
from .tipos import RAIZ

__all__ = ["Evaluador"]

# R5: se cruzan sin transformar
TRANSPARENTES = frozenset({
    "CurveModule", "OffsetModule", "AutoPatchModule", "GROUP", "MULTIPORT_IN", "MULTIPORT_OUT", "PointConstraint2", "TransformationSwitch",
})
TRANSFORMADORES = frozenset({"PEG", "StaticConstraint"})
_ESTRUCTURA = frozenset({"GROUP", "MULTIPORT_IN", "MULTIPORT_OUT"})     # R13: no cuentan como «cruzado sin aplicar»
_FORMA = frozenset({"CurveModule", "OffsetModule"})                     # R16: medidos contra el juez: deforman la forma del dibujo
_SIN_AVISO = frozenset({"TransformationSwitch", "AutoPatchModule"})     # medidos o sin efecto en la matriz: no avisan
_CORTE = "corte"
_I = ((1.0, 0.0, 0.0), (0.0, 1.0, 0.0))


def _mul(a, b):
    """Producto de matrices afines 2x3 (a·b)."""
    return ((a[0][0] * b[0][0] + a[0][1] * b[1][0], a[0][0] * b[0][1] + a[0][1] * b[1][1], a[0][0] * b[0][2] + a[0][1] * b[1][2] + a[0][2]),
            (a[1][0] * b[0][0] + a[1][1] * b[1][0], a[1][0] * b[0][1] + a[1][1] * b[1][1], a[1][0] * b[0][2] + a[1][1] * b[1][2] + a[1][2]))


def _inv(m):
    """Inversa de una matriz afín 2x3 (``m`` no singular)."""
    det = m[0][0] * m[1][1] - m[0][1] * m[1][0]
    a, b, c, d = m[1][1] / det, -m[0][1] / det, -m[1][0] / det, m[0][0] / det
    return ((a, b, -(a * m[0][2] + b * m[1][2])), (c, d, -(c * m[0][2] + d * m[1][2])))


def _apl(m, p):
    """Aplica una matriz afín 2x3 a un punto."""
    return (m[0][0] * p[0] + m[0][1] * p[1] + m[0][2], m[1][0] * p[0] + m[1][1] * p[1] + m[1][2])


def _num(t):
    try:
        v = float(t)
        return v if math.isfinite(v) else None
    except (TypeError, ValueError):
        return None


class _Fuente:
    """Origen del valor de un atributo: columna (R1), o constante (val, si no defaultValue, si no el defecto)."""
    __slots__ = ("col", "nombre", "k", "tray")

    def __init__(self, col, nombre, k, tray=False):
        self.col, self.nombre, self.k, self.tray = col, nombre, k, tray

    def valor(self, f):
        if self.col is None:
            return self.k
        try:
            v = self.col.valor(f)
        except Exception:  # noqa: BLE001 - nunca lanza
            return self.k
        return self.k if v is None else v


class _Spec:
    """Fuentes de los canales de un nodo transformador o READ (se construye una vez)."""
    __slots__ = ("tipo", "pos", "tray", "esc", "rot", "sesgo", "piv", "pos_col", "esc_col")

    def __init__(self):
        self.tipo = ""
        self.pos = (None, None, None)       # _Fuente x, y, z
        self.tray = None                    # columna de trayectoria 3D, si la posición va por ella
        self.esc = (None, None)
        self.rot = None
        self.sesgo = None
        self.piv = (None, None)
        self.pos_col = ""
        self.esc_col = ""


class Evaluador:
    """Evalúa los nodos de una ``Escena`` en el modo ``"harmony"`` (medido; el único)."""

    def __init__(self, escena, modo: str = "harmony"):
        """``modo`` solo acepta ``"harmony"``: el modo de compatibilidad ``"paridad"`` (y la regla ``peg_apagado="cuenta"``) se retiraron. Un PEG apagado
        no transforma ni suma Z, tampoco en ``volcar_peg`` (medido en Harmony, A4-01/A8-02)."""
        if modo == "paridad":
            raise ValueError("el modo 'paridad' se retiró (etiqueta git antes-del-retiro-paridad): el único modo es 'harmony'")
        if modo != "harmony":
            raise ValueError("modo debe ser 'harmony'")
        self.e = escena
        self.modo = modo
        self.avisos: list[str] = []
        self._spec: dict[str, _Spec] = {}
        self._arr: dict[str, tuple[str, str | None]] = {}
        self._f: float | None = None
        self._cc: dict[str, dict] = {}
        self._loc: dict[str, tuple] = {}
        self._mun: dict[str, tuple] = {}
        self._cruz: dict[str, tuple] = {}
        self._pc2c: dict[str, dict] = {}                 # R14: resultado por PointConstraint2 y fotograma
        self._pc2e: dict[str, str | None] = {}           # R14: PointConstraint2 más cercano aguas arriba de un nodo (estructural)
        self._pc2_en: set[str] = set()
        self._K = self._konstantes()

    # ------------------------------------------------------------ utilidades
    def _konstantes(self):
        m = self.e.metricas
        aX, aY = m.get("unitAspectRatioX", 4.0), m.get("unitAspectRatioY", 3.0)
        nX, nY, nZ = m.get("numberOfUnitsX", 24.0), m.get("numberOfUnitsY", 24.0), m.get("numberOfUnitsZ", 12.0)
        try:
            kx = 2 * aX / (aY * nY)
            return (kx, 2 / nY, kx * nX / nZ)        # P34: campos -> espacio de matriz
        except ZeroDivisionError:
            return (1 / 9, 1 / 12, 2 / 9)

    def pivote_implicito_x(self) -> float:
        """C02: pivote implícito horizontal del READ en campos, ``c_x = 16·aY/aX − 12·nX/nY`` (0 con 4:3, 24, 24, 12; no depende de nZ).

        Solo lo usa el modo ``harmony`` en la matriz del READ (no del PEG). El dibujo del READ sale además desplazado ``c_x`` campos en x sin escala ni giro:
        eso es del render (quien dibuja), no de la matriz."""
        m = self.e.metricas
        aX, aY = m.get("unitAspectRatioX", 4.0), m.get("unitAspectRatioY", 3.0)
        nX, nY = m.get("numberOfUnitsX", 24.0), m.get("numberOfUnitsY", 24.0)
        try:
            return 16 * aY / aX - 12 * nX / nY
        except ZeroDivisionError:
            return 0.0

    def _sin_columna(self, ruta, camino) -> bool:
        """C01 (trampa 1, medido): Harmony ignora la columna del pivote de un PEG y de todo atributo de un nodo CAMERA: vale el ``val``."""
        n = self.e.nodos.get(ruta)
        if n is None:
            return False
        if n.tipo == "CAMERA":
            return True
        return n.tipo == "PEG" and camino in ("pivot/x", "pivot/y")

    def _aviso(self, t):
        if t not in self.avisos:
            self.avisos.append(t)

    def _r(self, ruta):
        return self.e.ruta_norm(ruta)

    def _marco(self, f):
        if self._f != f:
            self._f = f
            self._cc, self._loc, self._mun, self._pc2c = {}, {}, {}, {}

    def _fuente(self, ruta, camino, defecto):
        el = self.e.atributo_elem(ruta, *camino.split("/"))
        if el is None:
            return _Fuente(None, "", defecto)
        k = _num(el.get("val"))
        if k is None:
            k = _num(el.get("defaultValue"))
        if k is None:
            k = defecto
        nombre = el.get("col")
        if nombre and not self._sin_columna(ruta, camino):
            try:
                col = self.e.columnas[nombre]
            except KeyError:
                col = None
            if col is not None and hasattr(col, "valor") and not getattr(col, "vacia", False):   # R1: columna si existe y tiene puntos (A8-07)
                return _Fuente(col, nombre, k)
        return _Fuente(None, "", k)

    def _especificacion(self, ruta) -> _Spec:
        s = self._spec.get(ruta)
        if s is not None:
            return s
        s = self._spec[ruta] = _Spec()
        n = self.e.nodos.get(ruta)
        tipo = n.tipo if n is not None else ""
        s.tipo = tipo
        F = lambda c, d: self._fuente(ruta, c, d)  # noqa: E731
        bool_ = lambda c: (self.e.atributo(ruta, c) == "true")  # noqa: E731
        if tipo == "StaticConstraint":
            s.pos = (F("translate/x", 0.0), F("translate/y", 0.0), F("translate/z", 0.0))
            s.esc = (F("scale/x", 1.0), F("scale/y", 1.0))
            s.rot = F("rotate/anglez", 0.0)
            s.sesgo = _Fuente(None, "", 0.0)
            s.piv = (_Fuente(None, "", 0.0), _Fuente(None, "", 0.0))
            return s
        pre = "offset" if tipo == "READ" else "position"
        s.pos = (F(pre + "/x", 0.0), F(pre + "/y", 0.0), F(pre + "/z", 0.0))
        el3 = self.e.atributo_elem(ruta, pre, "attr3dpath")
        if el3 is not None and el3.get("col") and not bool_(pre + "/separate"):       # R3
            try:
                col = self.e.columnas[el3.get("col")]
            except KeyError:
                col = None
            if col is not None and hasattr(col, "posicion"):
                s.tray, s.pos_col = col, el3.get("col")
        if bool_("scale/separate"):                                                   # R3
            s.esc = (F("scale/x", 1.0), F("scale/y", 1.0))
        else:
            xy = F("scale/xy", 1.0)
            s.esc = (xy, xy)
        s.rot = F("rotation/anglez", 0.0)
        if s.rot.col is None and self.e.atributo_elem(ruta, "rotation", "anglez") is None:
            s.rot = F("angle", 0.0)
        s.sesgo = F("skew", 0.0)
        s.piv = (F("pivot/x", 0.0), F("pivot/y", 0.0))
        return s

    # ------------------------------------------------------------ canales
    def _canales(self, ruta, f) -> dict:
        self._marco(f)
        c = self._cc.get(ruta)
        if c is not None:
            return c
        s = self._especificacion(ruta)
        pre = "offset" if s.tipo == "READ" else "posicion"
        cols: dict[str, str] = {}
        if s.tray is not None:
            try:
                p = s.tray.posicion(f)
            except Exception:  # noqa: BLE001
                p = (0.0, 0.0, 0.0)
            px, py, pz = p
            for k in "xyz":
                cols[f"{pre}.{k}"] = s.pos_col + " (3D path)"
        else:
            px, py, pz = (q.valor(f) for q in s.pos)
            for k, q in zip("xyz", s.pos):
                if q.col is not None:
                    cols[f"{pre}.{k}"] = q.nombre
        sx, sy = s.esc[0].valor(f), s.esc[1].valor(f)
        for k, q in zip("xy", s.esc):
            if q.col is not None:
                cols[f"escala.{k}"] = q.nombre
        rot = s.rot.valor(f)
        if s.rot.col is not None:
            cols["rotacion"] = s.rot.nombre
        sk = s.sesgo.valor(f)
        if s.sesgo.col is not None:
            cols["sesgo"] = s.sesgo.nombre
        ox, oy = s.piv[0].valor(f), s.piv[1].valor(f)
        c = {"escala.x": sx, "escala.y": sy, "rotacion": rot, "sesgo": sk,
             f"{pre}.x": px, f"{pre}.y": py, f"{pre}.z": pz}
        if s.tipo != "StaticConstraint":
            c["pivote.x"], c["pivote.y"] = ox, oy
            for k, q in zip("xy", s.piv):
                if q.col is not None:
                    cols[f"pivote.{k}"] = q.nombre
        c["columnas"] = cols
        self._cc[ruta] = c
        return c

    def canales(self, ruta, f) -> dict:
        """Canales del nodo en ``f`` (R3): ``escala.x|y``, ``rotacion``, ``sesgo``, ``pivote.x|y`` (no en StaticConstraint), ``posicion.x|y|z``
        (``offset.x|y|z`` en un READ) y ``columnas`` (canal -> columna usada)."""
        c = self._canales(self._r(ruta), f)
        return {k: (dict(v) if k == "columnas" else v) for k, v in c.items()}

    def valor(self, ruta, atributo: str, f) -> float | str | None:
        """Valor de un atributo (``"offset.z"``, ``"offset/z"``, ``"opacity"``): columna si la hay, si no ``val``, si no ``defaultValue`` (R1).
        ``None`` si el nodo o el atributo no existen; ``str`` si no es numérico."""
        r = self._r(ruta)
        alias = {"rotacion": "rotation/anglez", "sesgo": "skew"}
        camino = alias.get(atributo, atributo).replace(".", "/").strip("/")
        el = self.e.atributo_elem(r, *camino.split("/"))
        if el is None:
            return None
        nombre = el.get("col")
        if nombre and not self._sin_columna(r, camino):
            try:
                col = self.e.columnas[nombre]
            except KeyError:
                col = None
            if col is not None and hasattr(col, "valor") and not getattr(col, "vacia", False):   # columna sin puntos: cae al val (A8-07)
                try:
                    v = col.valor(f)
                    if v is not None:
                        return v
                except Exception:  # noqa: BLE001
                    pass
        t = el.get("val")
        if t is None:
            t = el.get("defaultValue")
        if t is None:
            return None
        v = _num(t)
        return t if v is None else v

    # ------------------------------------------------------------ cadena
    def _arriba(self, ruta) -> tuple[str, str | None]:
        """Siguiente transformador aguas arriba por el puerto 0 resuelto: ("ok", ruta|None) o ("corte", motivo) (R5)."""
        a = self._arr.get(ruta)
        if a is not None:
            return a
        vistos = {ruta}
        res: tuple[str, str | None] = ("ok", None)
        act = self.e.fuente(ruta, 0)
        while act:
            r = act[0]
            if r in vistos:
                self._aviso(f"ciclo en la cadena de {ruta}")
                res = (_CORTE, r)
                break
            vistos.add(r)
            n = self.e.nodos.get(r)
            t = n.tipo if n is not None else ""
            if t in TRANSFORMADORES:
                res = ("ok", r)
                break
            if t == "READ" or t == "COMPOSITE":
                res = (_CORTE, r)
                break
            act = self.e.fuente(r, 0)                 # transparentes y desconocidos: se cruzan
        self._arr[ruta] = res
        return res

    def cadena(self, ruta, propio: str = "si_transforma") -> tuple[str, ...]:
        """Transformadores aguas arriba (PEG, StaticConstraint), del más cercano al más lejano. ``propio="si_transforma"``: el nodo va primero
        si es un transformador; ``"nunca"``: nunca. Si la cadena llega a un READ o COMPOSITE se corta (R5) y se devuelve lo reunido."""
        if propio not in ("nunca", "si_transforma"):
            raise ValueError("propio debe ser 'nunca' o 'si_transforma'")
        r = self._r(ruta)
        out: list[str] = []
        n = self.e.nodos.get(r)
        if propio == "si_transforma" and n is not None and n.tipo in TRANSFORMADORES:
            out.append(r)
        act = r
        vistos = {r}
        while True:
            est, sig = self._arriba(act)
            if est != "ok" or sig is None or sig in vistos:      # un ciclo corta la cadena
                break
            vistos.add(sig)
            out.append(sig)
            act = sig
        return tuple(out)

    def cruzados(self, ruta) -> tuple[tuple[str, str], ...]:
        """Nodos que la cadena de ``ruta`` atraviesa SIN aplicar (R13): ``(ruta, tipo)`` de todo lo que R5 cruza aguas arriba por el puerto 0,
        salvo la estructura (``GROUP``, ``MULTIPORT_*``), del más cercano al más lejano. Recorre la misma cadena que ``cadena``, hasta el final,
        el corte (READ/COMPOSITE) o un ciclo. Vacío = la matriz no deja nada sin aplicar; no vacío = puede faltarle una deformación o un
        constraint (CurveModule, BendyBoneModule, PointConstraint2...). No interpreta qué hace cada nodo."""
        r = self._r(ruta)
        if r in self._cruz:
            return self._cruz[r]
        out: list[tuple[str, str]] = []
        vistos = {r}
        act = self.e.fuente(r, 0)
        while act:
            s = act[0]
            if s in vistos:
                break
            vistos.add(s)
            n = self.e.nodos.get(s)
            t = n.tipo if n is not None else ""
            if t == "READ" or t == "COMPOSITE":
                break
            if t not in TRANSFORMADORES and t not in _ESTRUCTURA:
                out.append((s, t))
            act = self.e.fuente(s, 0)
        self._cruz[r] = tuple(out)
        return self._cruz[r]

    def pc2_activo(self, ruta, f) -> bool:
        """R14: ¿cambia el render un ``PointConstraint2`` en ``f``? Medido contra el juez: con la entrada 1 en la misma matriz mundo que la
        entrada 0 (o ``active`` = 0) apagarlo no cambia el PNG; con las dos distintas, sí (el personaje se mueve 2-4 px). Sin entrada 1 o sin
        matriz en alguna entrada: ``True`` (no se puede asegurar que no actúe). No dice CUÁNTO mueve: eso no está medido."""
        d = self._pc2_calc(self._r(ruta), f)
        est = d["estado"]
        if est == "aplicado":
            w0 = self._mundo(self.e.fuente(self._r(ruta), 0)[0], f)       # la matriz que daría el nodo transparente (R5, puerto 0)
            return w0 is None or any(abs(a - b) > 1e-9 for fa, fb in zip(w0[0], d["mundo"][0]) for a, b in zip(fa, fb))
        return est in ("sin_entrada", "sin_matriz", "singular", "ciclo", "parcial")     # no se puede asegurar que no actúe

    # ------------------------------------------------------------ PointConstraint2 (R14)
    def _pc2_entre(self, ruta) -> str | None:
        """Primer ``PointConstraint2`` que la cadena de ``ruta`` cruza aguas arriba por el puerto 0 antes de llegar a un transformador, un READ o
        un COMPOSITE (los transparentes se cruzan, como en ``_arriba``); ``None`` si no hay."""
        if ruta in self._pc2e:
            return self._pc2e[ruta]
        res = None
        vistos = {ruta}
        act = self.e.fuente(ruta, 0)
        while act:
            r = act[0]
            if r in vistos:
                break
            vistos.add(r)
            n = self.e.nodos.get(r)
            t = n.tipo if n is not None else ""
            if t == "PointConstraint2":
                res = r
                break
            if t in TRANSFORMADORES or t in ("READ", "COMPOSITE"):
                break
            act = self.e.fuente(r, 0)
        self._pc2e[ruta] = res
        return res

    def _pc2_calc(self, r, f) -> dict:
        """R14: lo que hace el ``PointConstraint2`` ``r`` en ``f``. ``estado``: ``aplicado`` (con ``mundo`` = (matriz, z, sesgo), ``s``, ``k``,
        ``angulo_deg``, ``avisos`` de lo no medido), o el motivo por el que el nodo se cruza sin aplicar: ``apagado``, ``active0``, ``reposo_nulo``
        (los dos pivotes de entrada en el mismo lugar: el nodo no actúa, medido), ``parcial`` (``active`` entre 0 y 100 o mayor: el efecto no es la
        ley, no está cerrado), ``sin_entrada``, ``sin_matriz``, ``singular``, ``ciclo``."""
        self._marco(f)
        d = self._pc2c.get(r)
        if d is None:
            d = self._pc2c[r] = self._pc2_calcular(r, f)
        return d

    def _pc2_calcular(self, r, f) -> dict:
        n = self.e.nodos.get(r)
        if n is None or n.apagado:
            return {"estado": "apagado"}
        act = self.valor(r, "active", f)
        act = 100.0 if not isinstance(act, float) else act
        if act == 0.0:
            return {"estado": "active0"}
        if act != 100.0:
            return {"estado": "parcial", "active": act}
        e0, e1 = self.e.fuente(r, 0), self.e.fuente(r, 1)
        if not e0 or not e1:
            return {"estado": "sin_entrada"}
        pp = self.valor(r, "primaryport", f)
        izq = isinstance(pp, str) and "left" in pp.lower()
        prim, otra = (e1[0], e0[0]) if izq else (e0[0], e1[0])
        if r in self._pc2_en:
            return {"estado": "ciclo"}
        self._pc2_en.add(r)
        try:
            w_prim, w_otra = self._mundo(prim, f), self._mundo(otra, f)
        finally:
            self._pc2_en.discard(r)
        if w_prim is None or w_otra is None:
            return {"estado": "sin_matriz"}
        e_prim = self._local(prim, f)[0]
        if abs(e_prim[0][0] * e_prim[1][1] - e_prim[0][1] * e_prim[1][0]) < 1e-12:
            return {"estado": "singular"}
        pad = _mul(w_prim[0], _inv(e_prim))                      # P: todo lo que hay por encima de la entrada primaria
        if abs(pad[0][0] * pad[1][1] - pad[0][1] * pad[1][0]) < 1e-12:
            return {"estado": "singular"}
        kx, ky, _ = self._K
        cq = lambda ruta: (self._canales(ruta, f).get("pivote.x", 0.0) * kx, self._canales(ruta, f).get("pivote.y", 0.0) * ky)  # noqa: E731
        q_prim, q_otra = cq(prim), cq(otra)
        p_prim = _apl(e_prim, q_prim)
        p_otra = _apl(_mul(_inv(pad), w_otra[0]), q_otra)
        def num(atr, defecto):
            v = self.valor(r, atr, f)
            return v if isinstance(v, float) else defecto

        vm, vmin, vmax = num("volumemod", 75.0), num("volumemin", 25.0), num("volumemax", 200.0)
        ley = ley_dos_puntos(q_prim, q_otra, p_prim, p_otra, vm, vmin, vmax)
        if ley is None:
            return {"estado": "reposo_nulo"}
        a, t = ley["A"], ley["t"]
        local = ((a[0][0], a[0][1], t[0]), (a[1][0], a[1][1], t[1]))
        avisos = []
        for atr in ("smooth", "balance", "skewcontrol", "stretchmax", "stretchmin"):
            v = num(atr, 0.0)
            if v != 0.0:
                avisos.append(f"{atr} = {v:g} no medido: la ley puede no valer")
        if abs(w_prim[1]) > 1e-9 or abs(w_otra[1]) > 1e-9:
            avisos.append("Z distinta de 0 en las entradas: 3D (flattentype) no medido")
        return {"estado": "aplicado", "mundo": (_mul(pad, local), w_prim[1], w_prim[2]), "s": ley["s"], "k": ley["k"],
                "angulo_deg": ley["angulo_deg"], "avisos": avisos}

    def _pc2_aviso(self, s, f) -> list[str]:
        """Avisos de R14 para un ``PointConstraint2`` cruzado por un READ (lista vacía = nada que decir)."""
        d = self._pc2_calc(s, f)
        est = d["estado"]
        if est == "aplicado":
            return [f"PointConstraint2 {s}: {a} (R14)" for a in d["avisos"]]
        if est == "parcial":
            return [f"PointConstraint2 con active = {d['active']:g} (fuera de 0 y 100) no aplicado: el efecto parcial no está cerrado: {s} (R14)"]
        if est in ("sin_entrada", "sin_matriz", "singular", "ciclo"):
            return [f"PointConstraint2 no aplicado ({est.replace('_', ' ')}): {s} (R14)"]
        return []

    # ------------------------------------------------------------ datos crudos de deformadores (R18-R20; sin modelo)
    def atributos(self, ruta, f) -> dict[str, float | str | None]:
        """Todos los atributos hoja de ``attrs`` del nodo, evaluados en ``f`` con R1 (columna con puntos, si no ``val``, si no ``defaultValue``):
        ``{"offset/x": -1.51, "restlength0": 0.29, "influencetype": "INFINITE_INFLUENCE", ...}``. Sin interpretar ni completar con valores por
        omisión que el archivo no trae. Omite ``drawing`` (lo da ``dibujo``/``ts_puerto``). Sirve para Offset, Curve, PointConstraint2,
        DeformationComposite y cualquier otro tipo (R18). Una posición por trayectoria 3D sale con el ``val`` del campo, no evaluada."""
        r = self._r(ruta)
        n = self.e.nodos.get(r)
        a = None if n is None else n.elem.find("attrs")
        out: dict[str, float | str | None] = {}
        if a is None:
            return out

        def rec(el, pre):
            for c in el:
                cam = f"{pre}/{c.tag}" if pre else c.tag
                if cam == "drawing":
                    continue
                if c.get("val") is not None or c.get("defaultValue") is not None or c.get("col"):
                    out[cam] = self.valor(r, cam, f)
                if len(c):
                    rec(c, cam)
        rec(a, "")
        return out

    def ts_puerto(self, ruta, f) -> dict:
        """Entrada activa de un ``TransformationSwitch`` en ``f`` (R19, observado en los archivos; medido solo en parte con escenas sintéticas el 30-11-2026: confirma la
        selección por dibujo; la caída al 0 de un puerto sin cable y el apagado no están respaldados, ver docs/PROCEDENCIA.md): ``dibujo`` = nombre del
        dibujo de su columna ``drawing/element`` en ``f``; ``puerto`` = K si ese nombre está en la lista ``transformationnames/transformationK``
        (``"1;2;3;"``), si no 0. Apagado: 0. Si el puerto K no tiene cable, 0 y ``sin_cable=True``. En los rigs observados el puerto 0 trae el PEG y el
        K el grupo de deformación «K», que sube hasta el mismo PEG: la matriz (R5, por el puerto 0) no cambia."""
        r = self._r(ruta)
        n = self.e.nodos.get(r)
        dib = None
        el = self.e.atributo_elem(r, "drawing", "element")
        if el is not None and el.get("col"):
            try:
                col = self.e.columnas[el.get("col")]
            except KeyError:
                col = None
            fn = getattr(col, "dibujo", None)
            if fn is not None:
                try:
                    d = fn(f)
                except Exception:  # noqa: BLE001
                    d = None
                dib = str(d[0]) if d else None
        puerto, coincide = 0, False
        tn = self.e.atributo_elem(r, "transformationnames")
        if tn is not None and dib is not None:
            for c in tn:
                m = re.fullmatch(r"transformation(\d+)", c.tag)
                if m and dib in [x for x in (c.get("val") or "").split(";") if x]:
                    puerto, coincide = int(m.group(1)), True
                    break
        apag = bool(n.apagado) if n is not None else False
        if apag:
            puerto = 0
        sin_cable = puerto != 0 and self.e.fuente(r, puerto) is None
        if sin_cable:
            puerto = 0
        return {"puerto": puerto, "dibujo": dib, "coincide": coincide, "apagado": apag, "sin_cable": sin_cable}

    def cadena_deformacion(self, ruta, f) -> dict:
        """Cadena aguas arriba de ``ruta`` en ``f``, de la raíz a la punta (``ruta`` es la última fila), con todo lo que cruza (R20). Cada fila:
        ``ruta, tipo, apagado, transforma`` (PEG/StaticConstraint), ``puerto`` (entrada del nodo siguiente, hacia la punta, por la que entra; ``None``
        en la punta), ``salida`` (su puerto de salida) y, si tiene más de una entrada, ``entradas`` = [(puerto, fuente)]. Qué entrada se sigue:
        ``TransformationSwitch`` = ``ts_puerto`` (la fila lleva ``ts``); nodo apagado = puerto 0; el resto, puerto 0. Termina en la raíz, en un READ o
        COMPOSITE (corte de R5, que no entra en la lista) o en un ciclo; un COMPOSITE **apagado** se cruza por el puerto 0 (convención pedida por
        pegcraft, sin medir aquí). ``fin``: ``"raiz"``, ``"corte"`` (con ``corte_en``) o ``"ciclo"``. No aplica ni modela nada."""
        r = self._r(ruta)
        filas: list[dict] = []
        vistos: set[str] = set()
        act, puerto_sig, salida = r, None, None
        fin, corte_en = "raiz", None
        while act:
            if act in vistos:
                fin = "ciclo"
                break
            vistos.add(act)
            n = self.e.nodos.get(act)
            t = n.tipo if n is not None else ""
            apag = bool(n.apagado) if n is not None else False
            if act != r and t in ("READ", "COMPOSITE") and not (t == "COMPOSITE" and apag):
                fin, corte_en = "corte", act
                break
            fila: dict[str, Any] = {"ruta": act, "tipo": t, "apagado": apag, "transforma": t in TRANSFORMADORES,
                                    "puerto": puerto_sig, "salida": salida}
            ent = self.e.entradas(act)
            if len(ent) > 1:
                fila["entradas"] = [(p, self.e.fuente(act, p)) for p in sorted(ent)]
            p = 0
            if t == "TransformationSwitch":
                fila["ts"] = self.ts_puerto(act, f)
                p = fila["ts"]["puerto"]
            filas.append(fila)
            src = self.e.fuente(act, p)
            if src is None:
                break
            act, salida, puerto_sig = src[0], src[1], p
        filas.reverse()
        return {"nodos": filas, "fin": fin, "corte_en": corte_en}

    def entradas_mundo(self, ruta, f) -> dict[int, dict]:
        """Por cada entrada con cable de ``ruta``: ``{puerto: {"fuente", "matriz", "z"}}`` con la matriz mundo (en campos, como ``nodos``) y la Z del
        nodo fuente en ``f``; ``matriz=None`` si su cadena se corta. Para ``PointConstraint2`` (con ``pc2_activo`` y ``atributos``) y cualquier nodo
        de varias entradas. Solo lee: no dice qué hace el nodo con ellas."""
        r = self._r(ruta)
        out: dict[int, dict] = {}
        for p in sorted(self.e.entradas(r)):
            src = self.e.fuente(r, p)
            if src is None:
                out[p] = {"fuente": None, "matriz": None, "z": None}
                continue
            w = self._mundo(src[0], f)
            out[p] = {"fuente": src[0], "matriz": None if w is None else [list(x) for x in self._a_campos(w[0])],
                      "z": None if w is None else w[1]}
        return out

    def kinematic(self, ruta, f) -> dict:
        """De qué cuelga un ``KinematicOutputModule`` en ``f``: ``cadena`` = ``cadena_deformacion`` del nodo (siguiendo el ``TransformationSwitch``
        activo) y ``punta`` = el deformador más cercano aguas arriba (Curve, Offset, DeformationComposite, BendyBone...; ``None`` si no hay). R15
        sigue avisando en ``nodos``. No dice dónde queda la punta deformada: eso es el modelo, que hace quien dibuja."""
        c = self.cadena_deformacion(ruta, f)
        punta = None
        for fila in reversed(c["nodos"][:-1]):
            if fila["tipo"] not in TRANSFORMADORES | _ESTRUCTURA | {"TransformationSwitch", "PointConstraint2", "COMPOSITE"}:
                punta = fila["ruta"]
                break
        return {"cadena": c, "punta": punta}

    def _cortada(self, ruta) -> bool:
        act = ruta
        while True:
            est, sig = self._arriba(act)
            if est == _CORTE:
                return True
            if sig is None:
                return False
            act = sig

    # ------------------------------------------------------------ matriz y Z
    def _apagado_transforma(self, ruta) -> bool:
        n = self.e.nodos.get(ruta)
        return n is not None and n.apagado and n.tipo == "PEG"     # A4-01 (A7b-03), A8-02

    def _local(self, ruta, f):
        """(matriz local, z local, sesgo no nulo) en el espacio de matriz."""
        self._marco(f)
        t = self._loc.get(ruta)
        if t is not None:
            return t
        n = self.e.nodos.get(ruta)
        tipo = n.tipo if n is not None else ""
        if tipo not in ("PEG", "StaticConstraint", "READ"):
            t = (_I, 0.0, False)
        elif self._apagado_transforma(ruta):
            t = (_I, 0.0, False)
        else:
            c = self._canales(ruta, f)
            pre = "offset" if tipo == "READ" else "posicion"          # el READ aplica su propia transformación (R6; A4-03)
            px, py, pz = c[f"{pre}.x"], c[f"{pre}.y"], c[f"{pre}.z"]
            sx, sy, th = c["escala.x"], c["escala.y"], math.radians(c["rotacion"])
            sk = c["sesgo"]
            hay_sesgo = abs(sk) > 1e-9
            vx, vy = c.get("pivote.x", 0.0), c.get("pivote.y", 0.0)
            co, si = math.cos(th), math.sin(th)
            # lineal = R·K·S (A4-05); sin sesgo, R·S
            if hay_sesgo:
                ks = math.radians(sk)
                k00, k01, k11 = 1.0, math.sin(ks), math.cos(ks)
                a00, a01, a10, a11 = co, co * k01 - si * k11, si, si * k01 + co * k11
            else:
                a00, a01, a10, a11 = co, -si, si, co
            L = ((a00 * sx, a01 * sy), (a10 * sx, a11 * sy))
            # A4-02: posición, offset y pivote se escalan por K antes de componer
            if tipo == "READ":
                vx += self.pivote_implicito_x()           # C02: el READ pivota además en (c_x, 0) campos; el PEG no
            kx, ky, _ = self._K
            px, py, vx, vy = px * kx, py * ky, vx * kx, vy * ky
            tx = px + vx - (L[0][0] * vx + L[0][1] * vy)
            ty = py + vy - (L[1][0] * vx + L[1][1] * vy)
            t = (((L[0][0], L[0][1], tx), (L[1][0], L[1][1], ty)), pz, hay_sesgo)
        self._loc[ruta] = t
        return t

    def _mundo(self, ruta, f):
        """(matriz mundo, z, hay_sesgo) o ``None`` si la cadena se corta (R5, R7)."""
        self._marco(f)
        if ruta in self._mun:
            return self._mun[ruta]
        # iterativo hacia arriba para no recursar en cadenas largas
        pila = []
        act = ruta
        base = None
        corte = False
        while True:
            if act in self._mun:
                base = self._mun[act]
                break
            pila.append(act)
            pc = self._pc2_entre(act)
            if pc is not None:                                   # R14: un PointConstraint2 que actúa REEMPLAZA lo que hay por encima de él
                d = self._pc2_calc(pc, f)
                if d["estado"] == "aplicado":
                    base = d["mundo"]
                    break
            est, sig = self._arriba(act)
            if est == _CORTE:
                # R5 (P42/P43; sin medir en Harmony): la cadena termina en el READ/COMPOSITE (no lo cruza). Solo un nodo sin ningún transformador
                # propio ni aguas arriba (un READ cuya entrada es un COMPOSITE/READ) queda sin matriz.
                n = self.e.nodos.get(act)
                if n is None or n.tipo not in TRANSFORMADORES:
                    corte = True
                else:
                    base = (_I, 0.0, False)
                break
            if sig is None or sig in pila:                       # fin de la cadena, o ciclo (se corta)
                base = (_I, 0.0, False)
                break
            act = sig
        for r in reversed(pila):
            if corte or base is None:
                self._mun[r] = None
                base = None
                continue
            m, z, sk = self._local(r, f)
            base = (_mul(base[0], m), base[1] + z, base[2] or sk)
            self._mun[r] = base
        return self._mun[ruta]

    def _a_campos(self, m):
        """Matriz de espacio de matriz a campos: F = D⁻¹·M·D (A4-02, A7b-01)."""
        kx, ky, _ = self._K
        return ((m[0][0], m[0][1] * ky / kx, m[0][2] / kx), (m[1][0] * kx / ky, m[1][1], m[1][2] / ky))

    def _fila(self, ruta, f, dibujo_str) -> dict:
        n = self.e.nodos[ruta]
        w = self._mundo(ruta, f)
        avisos: list[str] = []
        if w is None:
            matriz, z = None, 0.0
        else:
            m, z, sk = w
            matriz = [list(x) for x in self._a_campos(m)]
        forma: list[str] = []
        for s, t in self.cruzados(ruta):
            if t == "PointConstraint2":
                avisos.extend(self._pc2_aviso(s, f))
            elif t == "KinematicOutputModule":
                avisos.append(f"KinematicOutputModule no aplicado: la matriz no sigue la deformación de la que cuelga: {s} (R15)")
            elif t in _FORMA:
                forma.append(s)
            elif t not in _SIN_AVISO:
                avisos.append(f"{t} sin regla, cruzado por el puerto 0: {s} (R17)")
        if forma:
            avisos.append(f"deformación de la forma no aplicada: {len(forma)} CurveModule/OffsetModule, el más cercano {forma[0]} (R16)")
        return {"ruta": ruta, "tipo": n.tipo, "padre": None if n.grupo == RAIZ else n.grupo[len(RAIZ) + 1:], "apagado": bool(n.apagado),
                "dibujable": not self.e.apagado_efectivo(ruta),   # A4-04, A7b-04
                "matriz": matriz, "z": z, "dibujo": dibujo_str, "avisos": avisos}

    def nodos(self, f, tipos=("READ",), solo_con_dibujo: bool = True, max: int | None = None) -> list[dict]:
        """Nodos de los ``tipos`` dados en el fotograma ``f``, en orden de documento (R10). Cada fila: ``ruta, tipo, padre`` (R9), ``apagado``
        (bandera propia, R8), ``dibujable`` (= no ``apagado_efectivo``), ``matriz`` (2x3 en campos o ``None`` si la cadena se corta), ``z`` (R7),
        ``dibujo`` (nombre del dibujo de un READ o ``None``) y ``avisos``. ``solo_con_dibujo`` omite los READ sin dibujo."""
        tipos = {tipos} if isinstance(tipos, str) else set(tipos)
        out: list[dict] = []
        for ruta, n in self.e.nodos.items():
            if n.tipo not in tipos:
                continue
            d = None
            if n.tipo == "READ":
                ref = dibujo_de(self.e, ruta, f)
                if ref is not None:
                    d = ref.dibujo
                elif solo_con_dibujo:
                    continue
            out.append(self._fila(ruta, f, d))
            if max is not None and len(out) >= max:
                break
        return out

    # ------------------------------------------------------------ volcado y dibujo
    def volcar_peg(self, ruta, desde, hasta) -> list[dict]:
        """Posición, escala y rotación de un PEG en cada fotograma de ``desde`` a ``hasta`` (inclusive).
        Un PEG apagado vuelca la identidad (posición 0, escala 1, rotación 0): también el PEG de cámara (A8-02)."""
        r = self._r(ruta)
        out = []
        ident = self._apagado_transforma(r)
        for f in range(int(desde), int(hasta) + 1):
            if ident:
                out.append({"f": f, "posicion.x": 0.0, "posicion.y": 0.0, "posicion.z": 0.0, "escala.x": 1.0, "escala.y": 1.0, "rotacion": 0.0})
                continue
            c = self._canales(r, f)
            out.append({"f": f, "posicion.x": c["posicion.x"], "posicion.y": c["posicion.y"], "posicion.z": c["posicion.z"],
                        "escala.x": c["escala.x"], "escala.y": c["escala.y"], "rotacion": c["rotacion"]})
        return out

    def dibujo(self, ruta, f) -> DibujoRef | None:
        """Dibujo del READ en ``f`` (R11)."""
        return dibujo_de(self.e, self._r(ruta), f)
