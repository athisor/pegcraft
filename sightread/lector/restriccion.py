"""R14: ley del ``PointConstraint2`` (Two-Points Constraint), medida en Harmony 24.0.2 ``-batch`` con escenas sintéticas (docs/PROCEDENCIA.md, R14).

Función pura, sin escena ni Harmony: dados los dos puntos de reposo (los pivotes de las entradas) y los dos puntos actuales (los mismos pivotes ya
movidos por sus cadenas), devuelve la transformación afín que el nodo aplica al dibujo. Todo en un mismo espacio plano, con ``y`` hacia arriba (píxeles
o espacio de matriz, que es píxeles/540: la ley es lineal). El evaluador pone cada punto en el espacio del padre de la entrada primaria.

    u = q_otra - q_prim ;  v = p_otra - p_prim ;  s = |v|/|u| ;  ang = angulo(v) - angulo(u)
    k = clamp(1 + volumemod/100 · (1/s - 1), volumemin/100, volumemax/100)
    A = R(ang) · ( s · uh uhᵀ + k · up upᵀ )          uh = u/|u| ,  up = uh girado +90°
    T(x) = p_prim + A · (x - q_prim)

Solo biblioteca estándar.
"""
from __future__ import annotations

import math

__all__ = ["REPOSO_NULO", "ley_dos_puntos"]

REPOSO_NULO = 1e-9      # |u| por debajo de esto: el segmento de reposo mide cero y el nodo no actúa


def ley_dos_puntos(q_prim, q_otra, p_prim, p_otra, volumemod=75.0, volumemin=25.0, volumemax=200.0) -> dict | None:
    """Transformación del nodo: ``{"A": ((a, b), (c, d)), "t": (tx, ty), "s", "k", "angulo_deg"}`` con ``T(x) = A·x + t``, o ``None`` si el
    segmento de reposo mide cero (el nodo no actúa) o el actual se degenera a un punto (``s`` = 0, sin ley medida)."""
    ux, uy = q_otra[0] - q_prim[0], q_otra[1] - q_prim[1]
    vx, vy = p_otra[0] - p_prim[0], p_otra[1] - p_prim[1]
    lu, lv = math.hypot(ux, uy), math.hypot(vx, vy)
    if lu < REPOSO_NULO or lv < REPOSO_NULO:
        return None
    s = lv / lu
    ang = math.atan2(vy, vx) - math.atan2(uy, ux)
    k = min(max(1.0 + (volumemod / 100.0) * (1.0 / s - 1.0), volumemin / 100.0), volumemax / 100.0)
    hx, hy = ux / lu, uy / lu
    px_, py_ = -hy, hx
    b00, b01 = s * hx * hx + k * px_ * px_, s * hx * hy + k * px_ * py_
    b10, b11 = b01, s * hy * hy + k * py_ * py_
    co, si = math.cos(ang), math.sin(ang)
    a = ((co * b00 - si * b10, co * b01 - si * b11), (si * b00 + co * b10, si * b01 + co * b11))
    t = (p_prim[0] - (a[0][0] * q_prim[0] + a[0][1] * q_prim[1]), p_prim[1] - (a[1][0] * q_prim[0] + a[1][1] * q_prim[1]))
    return {"A": a, "t": t, "s": s, "k": k, "angulo_deg": math.degrees(ang)}
