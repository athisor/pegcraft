"""Paso 4b: `CurveModule` (DF02) y `KinematicOutputModule` (DC01). Geometria pura, sin XML: las cadenas ya vienen leidas (`deformadores.py` las lee).

DF02 (Harmony 24.0.2, influencia Infinito, la unica de los rigs). Cada `CurveModule` es UN tramo de Bezier cubica que empieza donde termina el nodo
anterior (el `OffsetModule` o el Curve previo): `offset` es su punto FINAL, `Length0`/`orientation0` la manija de salida y `Length1`/`orientation1` la de
llegada. Unidades: `kx` (60 px por campo en x con 1920x1080) y `ky` (45 en y); aqui no se escribe ninguna de las dos: llegan de las metricas, y el
resultado queda en la misma unidad (`mu` en el horneador, px en las pruebas con kx = 60 y ky = 45). Y hacia arriba.

    inicio = (kx ox, ky oy) del Offset;  A = phi(orientation del Offset)           phi(o) = atan2(ky sen o, kx cos o)
    Curve con localReferential = Y:   P3 = P + R(A) (kx ox, kx oy);  h0 = kx L0 u(A + a0);  h1 = kx L1 u(A + a1);  A = A + a1
    Curve con localReferential = N:   P3 = (kx ox, ky oy);  h0 = L0 (kx cos a0, ky sen a0);  h1 = L1 (kx cos a1, ky sen a1);  A = phi(a1)
    el ultimo Curve con closePath = Y:  P3 = inicio (su offset se ignora)
    tramo = Bezier (P, P + h0, P3 - h1, P3);  P = P3

Mapeo de un punto `p` del dibujo (espacio local del PEG padre, antes de su matriz): poligonal de N = 256 pasos de t por tramo, de reposo y actual; tramo
elegido = el mas cercano a `p` en reposo (empate: el primero); dentro de el, segmento mas cercano, fraccion `f` en [0, 1], `r = p - punto`, `a = r . tg`
(solo no nulo en los extremos), `d = r . n` y `q = Bc[s] + f (Bc[s+1] - Bc[s]) + a tg' + d n'`. En el primer tramo compite el rayo de entrada (desde el
inicio hacia atras) y en el ultimo el de salida, por distancia perpendicular. Reposo = actual es la identidad exacta.

DC01: `M_K = T(P3c) R(Ac - Ar) T(-P3r)` con el final y el angulo de la tangente final del ULTIMO tramo, de reposo (r) y actual (c): giro rigido mas traslacion,
sin escala. Solo numpy.
"""
from __future__ import annotations

import math
from dataclasses import dataclass, field

import numpy as np

from . import afin

N_PASOS = 256            # DF02 3: segmentos por tramo (t uniforme): 64 daba 8 px, 128 3 px, 256 0,6 px, 400 empeora

_TOL_RELATIVA = 2e-9     # empate entre tramos: la regla dice < 1e-6 px; con ~500 px de recorrido son 1e-6 px


def fase(grados: float, kx: float, ky: float) -> float:
    """DF01/DF02: `phi(o) = atan2(ky sen o, kx cos o)` en grados (con 1920x1080: `atan2(45 sen o, 60 cos o)`): un angulo en campos pasado a px."""
    t = math.radians(grados)
    return math.degrees(math.atan2(ky * math.sin(t), kx * math.cos(t)))


def _u(grados: float) -> np.ndarray:
    t = math.radians(grados)
    return np.array([math.cos(t), math.sin(t)])


def _giro(v, grados: float) -> np.ndarray:
    t = math.radians(grados)
    c, s = math.cos(t), math.sin(t)
    return np.array([c * v[0] - s * v[1], s * v[0] + c * v[1]])


@dataclass
class Cadena:
    """Una cadena Offset + Curves ya construida: `inicio`, `a_inicio` (angulo del Offset en px), `tramos` (lista de 4 puntos de control `(4, 2)`),
    `p_fin` y `a_fin` (final y angulo de la tangente final del ultimo tramo; sin Curves, el inicio y el angulo del Offset)."""
    inicio: np.ndarray
    a_inicio: float
    tramos: list = field(default_factory=list)
    p_fin: np.ndarray = None
    a_fin: float = 0.0


def construir(offset, curvas, kx: float, ky: float) -> Cadena:
    """DF02 2: la cadena de tramos. `offset` = `((x, y), orientacion)` en campos y grados, o `None` (sin Offset: parte de (0, 0) con angulo 0).
    `curvas` = lista de `(local, cerrar, (ox, oy, L0, a0, L1, a1))`. Se llama dos veces: con los valores de reposo (`resting*`/`rest*`) y con los actuales."""
    if offset is None:
        p, a = np.zeros(2), 0.0
    else:
        (ox, oy), o = offset
        p, a = np.array([kx * ox, ky * oy], float), fase(o, kx, ky)
    ini = p.copy()
    c = Cadena(inicio=ini, a_inicio=a)
    n = len(curvas)
    for i, (local, cerrar, (ox, oy, l0, a0, l1, a1)) in enumerate(curvas):
        if local:                                             # DF02 2: isotropico (kx en x y en y), relativo y girando con la tangente del tramo previo
            p3 = p + _giro((kx * ox, kx * oy), a)
            h0, h1 = kx * l0 * _u(a + a0), kx * l1 * _u(a + a1)
            a = a + a1                                        # el tramo siguiente usa la tangente final
        else:                                                 # absoluto, en el espacio de la cadena, con las unidades del Offset
            p3 = np.array([kx * ox, ky * oy], float)
            h0 = l0 * np.array([kx * math.cos(math.radians(a0)), ky * math.sin(math.radians(a0))])
            h1 = l1 * np.array([kx * math.cos(math.radians(a1)), ky * math.sin(math.radians(a1))])
            a = fase(a1, kx, ky)
        if cerrar and i == n - 1:                             # closePath: el final del ultimo se pega al inicio y su offset se ignora
            p3 = ini.copy()
        c.tramos.append(np.array([p, p + h0, p3 - h1, p3]))
        p = p3
    c.p_fin, c.a_fin = p, a
    return c


def bezier(ctl, n: int = N_PASOS) -> np.ndarray:
    """Poligonal de `n + 1` puntos (t = s / n) de la Bezier cubica `ctl` `(4, 2)`."""
    t = np.linspace(0.0, 1.0, n + 1)[:, None]
    u = 1.0 - t
    return u ** 3 * ctl[0] + 3 * u ** 2 * t * ctl[1] + 3 * u * t ** 2 * ctl[2] + t ** 3 * ctl[3]


def sin_cambio(rep: Cadena, act: Cadena, tol: float = 1e-12) -> bool:
    """Reposo = actual (los tramos coinciden): la deformacion es la identidad y no hace falta mapear."""
    return len(rep.tramos) == len(act.tramos) and all(np.allclose(a, b, rtol=0.0, atol=tol) for a, b in zip(rep.tramos, act.tramos))


def matriz_kinematic(rep: Cadena, act: Cadena):
    """DC01: `M_K = T(P3c) R(Ac - Ar) T(-P3r)` (afin 2x3 de `afin`): giro rigido y traslacion, sin escala; identidad si actual = reposo."""
    return afin.mul(afin.traslacion(*act.p_fin), afin.mul(afin.giro(act.a_fin - rep.a_fin), afin.traslacion(-rep.p_fin[0], -rep.p_fin[1])))


class Deformador:
    """DF02 3: lleva puntos de reposo a su sitio en la forma actual. `Deformador(rep, act)(P)` con `P` `(n, 2)` devuelve `(n, 2)`.
    Un tramo de reposo sin longitud (los cuatro puntos iguales) no compite. Sin tramos validos `util` es False y los puntos no se mueven."""

    def __init__(self, rep: Cadena, act: Cadena, pasos: int = N_PASOS, tol: float | None = None, rayos: bool = True):
        self.T, self.N, self.rayos = len(rep.tramos), pasos, rayos      # `rayos=False` solo para probar que los rayos del paso 3 hacen falta
        br = np.stack([bezier(c, pasos) for c in rep.tramos])                       # (T, N+1, 2)
        bc = np.stack([bezier(c, pasos) for c in act.tramos])
        self.A = br[:, :-1].reshape(-1, 2)                                          # inicio de cada segmento de reposo
        self.V = (br[:, 1:] - br[:, :-1]).reshape(-1, 2)
        self.L2 = (self.V ** 2).sum(1)
        L = np.sqrt(self.L2)
        self.tg = np.where(L[:, None] > 0, self.V / np.where(L > 0, L, 1.0)[:, None], 0.0)
        self.nr = np.stack([-self.tg[:, 1], self.tg[:, 0]], 1)                      # n = R(90) tg
        self.Ac = bc[:, :-1].reshape(-1, 2)
        self.Vc = (bc[:, 1:] - bc[:, :-1]).reshape(-1, 2)
        Lc = np.sqrt((self.Vc ** 2).sum(1))
        self.tgc = np.where(Lc[:, None] > 1e-12, self.Vc / np.where(Lc > 1e-12, Lc, 1.0)[:, None], self.tg)   # segmento actual sin longitud: la direccion de reposo
        self.nc = np.stack([-self.tgc[:, 1], self.tgc[:, 0]], 1)
        self.valido_seg = self.L2 > 0
        self.valido_tramo = self.valido_seg.reshape(self.T, self.N).any(1)
        self.util = bool(self.valido_tramo.any())
        ext = float(np.abs(br).max()) if br.size else 1.0
        self.tol = _TOL_RELATIVA * max(ext, 1e-12) if tol is None else tol
        self.br0, self.brN = br[0, 0], br[-1, -1]
        self.bc0, self.bcN = bc[0, 0], bc[-1, -1]
        self._safe = np.where(self.L2 > 0, self.L2, 1.0)
        self._av = (self.A * self.V).sum(1)
        self._aa = (self.A * self.A).sum(1)

    def __call__(self, P) -> np.ndarray:
        return self.con_distancia(P)[0]

    def con_distancia(self, P) -> tuple[np.ndarray, np.ndarray]:
        """`(q, d)`: los puntos deformados y la distancia de cada punto de reposo a la curva de reposo (solo la curva: sin los rayos de los extremos).
        `d` es `inf` donde no hay un tramo con longitud. DC02 elige con esa distancia la cadena que sigue cada punto."""
        P = np.asarray(P, float).reshape(-1, 2)
        out = P.copy()
        dist = np.full(len(P), np.inf)
        if not self.util or len(P) == 0:
            return out, dist
        S = self.T * self.N
        paso = max(1, int(2_000_000 // S))
        for i in range(0, len(P), paso):
            out[i:i + paso], dist[i:i + paso] = self._trozo(P[i:i + paso])
        return out, dist

    def _trozo(self, P: np.ndarray) -> tuple[np.ndarray, np.ndarray]:
        T, N = self.T, self.N
        m = len(P)
        # distancia al cuadrado de cada punto a cada segmento por producto de matrices (rapido); el segmento ganador de cada tramo se recalcula exacto
        pv, pa = P @ self.V.T, P @ self.A.T                                          # (m, S)
        tp = np.clip((pv - self._av) / self._safe, 0.0, 1.0)
        d2 = (P * P).sum(1)[:, None] - 2.0 * pa + self._aa - 2.0 * tp * (pv - self._av) + tp * tp * self.L2
        d2[:, ~self.valido_seg] = np.inf
        js = d2.reshape(m, T, N).argmin(2)                                          # primer segmento mas cercano de cada tramo
        ar = np.arange(m)
        sj = np.arange(T)[None, :] * N + js                                          # (m, T) segmento ganador de cada tramo
        w = P[:, None, :] - self.A[sj]
        tj = np.clip(np.einsum("mtk,mtk->mt", w, self.V[sj]) / self._safe[sj], 0.0, 1.0)
        dx = w - tj[..., None] * self.V[sj]
        dm = np.sqrt(np.einsum("mtk,mtk->mt", dx, dx))
        dm[:, ~self.valido_tramo] = np.inf
        mn = dm.min(1)
        k = (dm <= mn[:, None] + self.tol).argmax(1)                                # empate: el primero de la cadena
        s = sj[ar, k]
        f = tj[ar, k]
        r = P - (self.A[s] + f[:, None] * self.V[s])
        a = np.einsum("mk,mk->m", r, self.tg[s])
        d = np.einsum("mk,mk->m", r, self.nr[s])
        q = self.Ac[s] + f[:, None] * self.Vc[s] + a[:, None] * self.tgc[s] + d[:, None] * self.nc[s]
        mejor = dm[ar, k].copy()
        # rayo de entrada: primer tramo, semirrecta desde el inicio hacia atras; la distancia es la perpendicular
        s0 = 0
        if self.rayos and self.valido_seg[s0]:
            rel = P - self.br0
            a0, d0 = rel @ self.tg[s0], rel @ self.nr[s0]
            gana = (k == 0) & (a0 <= 0) & (np.abs(d0) < mejor)
            if gana.any():
                q[gana] = self.bc0 + a0[gana, None] * self.tgc[s0] + d0[gana, None] * self.nc[s0]
                mejor[gana] = np.abs(d0[gana])
        # rayo de salida: ultimo tramo, semirrecta desde el final hacia delante
        s1 = T * N - 1
        if self.rayos and self.valido_seg[s1]:
            rel = P - self.brN
            a1, d1 = rel @ self.tg[s1], rel @ self.nr[s1]
            gana = (k == T - 1) & (a1 >= 0) & (np.abs(d1) < mejor)
            if gana.any():
                q[gana] = self.bcN + a1[gana, None] * self.tgc[s1] + d1[gana, None] * self.nc[s1]
        return q, mn


class DeformadorVarios:
    """DC02: un `DeformationCompositeModule` con varias cadenas (una por puerto de entrada). Cada punto sigue SOLO la cadena mas cercana a su curva de
    REPOSO (la misma distancia de DF02 entre tramos) y se desplaza como si el DC tuviera esa cadena sola; las cadenas no se suman ni se promedian entre
    si. En un empate (distancias iguales dentro de `tol_empate`, p. ej. el eje de simetria de dos cadenas que salen del mismo Offset) el resultado es el
    PROMEDIO de las cadenas empatadas. Los rayos tangentes de los extremos NO compiten cuando hay varias cadenas: cada una se evalua sin ellos."""

    def __init__(self, cadenas: list, tol_empate: float, pasos: int = N_PASOS):
        """`cadenas`: lista de `(reposo, actual)` (`Cadena`). `tol_empate`: en la unidad de las cadenas (la regla mide ~0,5 px)."""
        self.defs = [d for d in (Deformador(r, a, pasos, rayos=False) for r, a in cadenas) if d.util]
        self.tol = float(tol_empate)
        self.util = bool(self.defs)

    def __call__(self, P) -> np.ndarray:
        P = np.asarray(P, float).reshape(-1, 2)
        if not self.util or len(P) == 0:
            return P.copy()
        qs, ds = zip(*(d.con_distancia(P) for d in self.defs))
        q, d = np.stack(qs), np.stack(ds)                                    # (cadenas, n, 2), (cadenas, n)
        elegida = d <= d.min(0)[None, :] + self.tol                          # la mas cercana y las que empatan con ella
        w = elegida / elegida.sum(0)[None, :]
        return (w[..., None] * q).sum(0)
