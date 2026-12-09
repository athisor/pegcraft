"""Matrices afines 2x3 (en el espacio de matriz `mu`, C01) y la conversion que hace el lector.

Una matriz es `((a, b, e), (c, d, f))`: x' = a*x + b*y + e ; y' = c*x + d*y + f. Composicion por columna: `mul(A, B)` aplica B primero.
Solo biblioteca estandar.
"""
from __future__ import annotations

import math

IDENTIDAD = ((1.0, 0.0, 0.0), (0.0, 1.0, 0.0))


def mul(a, b):
    """Producto A.B (B se aplica primero)."""
    return ((a[0][0] * b[0][0] + a[0][1] * b[1][0], a[0][0] * b[0][1] + a[0][1] * b[1][1], a[0][0] * b[0][2] + a[0][1] * b[1][2] + a[0][2]),
            (a[1][0] * b[0][0] + a[1][1] * b[1][0], a[1][0] * b[0][1] + a[1][1] * b[1][1], a[1][0] * b[0][2] + a[1][1] * b[1][2] + a[1][2]))


def traslacion(tx, ty):
    return ((1.0, 0.0, float(tx)), (0.0, 1.0, float(ty)))


def escala(sx, sy):
    return ((float(sx), 0.0, 0.0), (0.0, float(sy), 0.0))


def giro(grados):
    """Rotacion Rz(theta), theta en grados, positiva en sentido antihorario con y hacia arriba (C01)."""
    t = math.radians(grados)
    c, s = math.cos(t), math.sin(t)
    return ((c, -s, 0.0), (s, c, 0.0))


def sesgo(grados):
    """Ksk(sigma) = [[1, sen sigma], [0, cos sigma]] (C04)."""
    t = math.radians(grados)
    return ((1.0, math.sin(t), 0.0), (0.0, math.cos(t), 0.0))


def determinante(m):
    return m[0][0] * m[1][1] - m[0][1] * m[1][0]


def inversa(m):
    """Inversa de una matriz afin; `None` si es singular."""
    d = determinante(m)
    if not math.isfinite(d) or abs(d) < 1e-300:
        return None
    a, b, e = m[0]
    c, dd, f = m[1]
    ia, ib, ic, id_ = dd / d, -b / d, -c / d, a / d
    return ((ia, ib, -(ia * e + ib * f)), (ic, id_, -(ic * e + id_ * f)))


def aplicar(m, x, y):
    return (m[0][0] * x + m[0][1] * y + m[0][2], m[1][0] * x + m[1][1] * y + m[1][2])


def a_mu(f, kx, ky):
    """Matriz del lector (campos, F = D^-1 M D) -> espacio de matriz: M = D F D^-1 con D = diag(KX, KY) (A4-02)."""
    return ((f[0][0], f[0][1] * kx / ky, f[0][2] * kx),
            (f[1][0] * ky / kx, f[1][1], f[1][2] * ky))


def a_scene_ir(m):
    """Matriz afin -> `transform` de scene_ir `[a, b, c, d, e, f]` (x' = a x + c y + e ; y' = b x + d y + f)."""
    return [m[0][0], m[1][0], m[0][1], m[1][1], m[0][2], m[1][2]]
