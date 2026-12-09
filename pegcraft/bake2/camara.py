"""Camara -> pixeles: C01 (formula cerrada), C02 (c_x y unidades del dibujo), C03 (recorte) y C04 (sesgo, que viene en las matrices del lector).

Espacio de matriz `mu` (A4-02): KX = 2*aX/(aY*nY), KY = 2/nY, KZ = KX*nX/nZ; un punto en campos (x, y, z) es (KX*x, KY*y, KZ*z).
La camara es

    C = M_cadena_PEG_camara . T(offX*KX, offY*KY) . T(pivC*K) Rz(angC) T(-pivC*K) . T(0, 0, zoff*KZ)        (C01)

Sin nodo CAMERA, zoff = nZ y lo demas es cero (camara de omision). Un punto del mundo `p` (mu) se proyecta con

    v = inv(C) . p ;   prof = -z_v ;   px = W/2 + (H/2) x_v / (t prof) ;   py = H/2 - (H/2) y_v / (t prof)

y `t` sale de `fovFit` (C01). Como todo el dibujo de un READ esta a una sola profundidad, la proyeccion es afin por elemento: aqui se
entrega ya compuesta con la matriz del elemento y se vuelca a un `transform` de scene_ir. Solo biblioteca estandar.
"""
from __future__ import annotations

import math
from dataclasses import dataclass

from . import afin, constantes as K


def _num(texto, defecto=None):
    try:
        v = float(texto)
        return v if math.isfinite(v) else defecto
    except (TypeError, ValueError):
        return defecto


@dataclass(frozen=True)
class Metricas:
    """`<metrics>`: aspecto de la unidad, numero de unidades y las constantes K (A4-02)."""
    aX: float
    aY: float
    nX: float
    nY: float
    nZ: float

    @classmethod
    def de_escena(cls, escena) -> "Metricas":
        m = escena.metricas
        d = K.METRICAS_POR_OMISION
        return cls(m.get("unitAspectRatioX", d["aX"]), m.get("unitAspectRatioY", d["aY"]),
                   m.get("numberOfUnitsX", d["nX"]), m.get("numberOfUnitsY", d["nY"]), m.get("numberOfUnitsZ", d["nZ"]))

    @property
    def kx(self) -> float:
        return 2 * self.aX / (self.aY * self.nY)

    @property
    def ky(self) -> float:
        return 2 / self.nY

    @property
    def kz(self) -> float:
        return self.kx * self.nX / self.nZ

    @property
    def c_x(self) -> float:
        """C02 a): pivote implicito horizontal del READ (campos); 0 con (4, 3, 24, 24, 12). No depende de nZ."""
        return K.C02_A * self.aY / self.aX - K.C02_B * self.nX / self.nY


@dataclass(frozen=True)
class Resolucion:
    ancho: int
    alto: int
    fov_fit: str
    fov_grados: float | None


def leer_resolucion(escena, avisos: list[str]) -> Resolucion:
    """`options/resolution` (C01). Sin ella o ilegible: 1920x1080, ajuste vertical, con aviso."""
    r = escena.raiz.find("options/resolution")
    w, h = K.RESOLUCION_POR_OMISION
    if r is None:
        avisos.append("sin options/resolution: se usa 1920x1080 con ajuste vertical (C01)")
        return Resolucion(w, h, K.FOVFIT_VERTICAL, None)
    try:
        tw, th = (r.get("size") or "").split(",")
        w, h = int(float(tw)), int(float(th))
        if w < 1 or h < 1:
            raise ValueError
    except ValueError:
        avisos.append(f"options/resolution@size ilegible ({r.get('size')!r}): se usa 1920x1080 (C01)")
        w, h = K.RESOLUCION_POR_OMISION
    return Resolucion(w, h, r.get("fovFit") or K.FOVFIT_VERTICAL, _num(r.get("fov")))


class Camara:
    """Camara ya resuelta para un fotograma: `a_inv` (inversa de la parte 2D de C, mu), `z_camara` (mu) y `t`."""

    def __init__(self, metricas: Metricas, res: Resolucion, a_inv, z_camara: float, t: float, origen: str):
        self.metricas, self.res, self.a_inv, self.z_camara, self.t, self.origen = metricas, res, a_inv, z_camara, t, origen

    # ------------------------------------------------------------------ construccion
    @staticmethod
    def tangente(metricas: Metricas, res: Resolucion, sobrescribe: bool, fov_camara: float | None) -> float | None:
        """`t = tan(fov/2)` de C01: el fov del nodo CAMERA si `overrideSceneFov`; si no, el que fija `fovFit` de la resolucion."""
        if sobrescribe and fov_camara is not None:
            return math.tan(math.radians(fov_camara) / 2)
        if res.fov_fit == K.FOVFIT_VERTICAL:
            return 1.0 / (metricas.kx * metricas.nX)
        if res.fov_fit == K.FOVFIT_HORIZONTAL:
            return res.alto / (2.0 * res.ancho)
        if res.fov_grados is not None:
            return math.tan(math.radians(res.fov_grados) / 2)
        return None

    @classmethod
    def construir(cls, metricas: Metricas, res: Resolucion, escena, nodo_camara: str | None, cadena_mu, cadena_z_campos: float,
                  avisos: list[str]) -> "Camara | None":
        """`nodo_camara`: ruta del nodo CAMERA activo o `None` (camara de omision). `cadena_mu`/`cadena_z_campos`: matriz mu y Z (campos) del PEG
        que alimenta al nodo CAMERA (identidad y 0 si no hay). Devuelve `None` (con aviso) si la camara es singular."""
        kx, ky, kz = metricas.kx, metricas.ky, metricas.kz
        if nodo_camara is None:
            zoff, ox, oy, px_, py_, ang, sobre, fov = metricas.nZ, 0.0, 0.0, 0.0, 0.0, 0.0, False, None   # C01: camara de omision
            origen = "omision"
        else:
            def attr(*ruta, defecto=0.0):
                el = escena.atributo_elem(nodo_camara, *ruta)       # C01 trampa 1: las columnas de CAMERA no se evaluan; vale el `val`
                if el is None:
                    return defecto
                v = _num(el.get("val"))
                return _num(el.get("defaultValue"), defecto) if v is None else v
            zoff, ox, oy = attr("offset", "z"), attr("offset", "x"), attr("offset", "y")
            px_, py_, ang = attr("pivot", "x"), attr("pivot", "y"), attr("angle")
            sobre = (escena.atributo(nodo_camara, "overrideSceneFov") or "").lower() == "true"
            fov = attr("fov", defecto=None)
            origen = nodo_camara
        t = cls.tangente(metricas, res, sobre, fov)
        if t is None or not t > 0:
            avisos.append("C01: no se pudo fijar el campo de vision (fovFit desconocido sin fov): no se dibuja nada")
            return None
        piv = afin.traslacion(px_ * kx, py_ * ky)
        c = afin.mul(cadena_mu, afin.mul(afin.traslacion(ox * kx, oy * ky),
                                         afin.mul(piv, afin.mul(afin.giro(ang), afin.traslacion(-px_ * kx, -py_ * ky)))))
        inv = afin.inversa(c)
        if inv is None:
            avisos.append("C01: la camara es singular (escala 0 en su PEG): no se dibuja nada")
            return None
        return cls(metricas, res, inv, cadena_z_campos * kz + zoff * kz, t, origen)

    # ------------------------------------------------------------------ proyeccion
    def prof_campos(self, z_mu: float) -> float:
        """Distancia a la camara en campos (C03): `(z_camara - z) / KZ`."""
        return (self.z_camara - z_mu) / self.metricas.kz

    def visible(self, prof_campos: float, tarjeta: bool = False) -> bool:
        """C03: READ `0 < prof < 1000`; COLOR_CARD `0 <= prof <= 1000` (CC01 5)."""
        if tarjeta:
            return K.C03_CERCA_CAMPOS <= prof_campos <= K.C03_LEJOS_CAMPOS
        return K.C03_CERCA_CAMPOS < prof_campos < K.C03_LEJOS_CAMPOS

    def a_pixeles(self, mundo_mu, z_mu: float):
        """Matriz afin (mu local del elemento -> px del lienzo, y hacia abajo) de un elemento a profundidad `z_mu`; `None` si queda detras de la camara.
        `mundo_mu`: matriz del elemento a mu del mundo. C01: px = W/2 + (H/2) x_v / (t prof), py = H/2 - (H/2) y_v / (t prof)."""
        prof = self.z_camara - z_mu
        if not prof > 0:
            return None
        f = (self.res.alto / 2.0) / (self.t * prof)
        v = afin.mul(self.a_inv, mundo_mu)
        return afin.mul(((f, 0.0, self.res.ancho / 2.0), (0.0, -f, self.res.alto / 2.0)), v)
