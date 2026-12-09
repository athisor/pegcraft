"""Leyes numericas de los efectos de composicion del Paso 3c: desenfoque, resplandor (GLOW) y sus capas de luz.

Cada funcion cita la regla medida de la que sale (entrega de Sala A del paso 3c: BL01-BL05, GL01-GL04). Solo biblioteca estandar.
"""
from __future__ import annotations

import math

# --- BL01: GAUSSIANBLUR-PLUGIN, modo normal --------------------------------------------------------------------------------------------
BL01_FACTOR_K = 2.7            # k = floor(2,7 * Blurriness * S * W/1920)
BL01_SIGMA_POR_K = 0.985       # BL01 original (k <= 21). Reemplazada por la ley por tramos de BL07 (`sigma_de_k`); se conserva solo como referencia
BL01_K_VALIDO = 21             # hasta aqui BL01 midio todo (Iterations, 960x540, mattes); mas alla solo BL07 con Iterations = 1 a 1920x1080

# --- BL07: sigma(k) fuera de lo medido por BL01 (Harmony 24.0.2, 1920x1080) -------------------------------------------------------
BL07_SIGMA_K40 = 0.9872        # k <= 40: sigma = 0,9872 k (residuo maximo 0,10 px)
BL07_SIGMA_K41 = (0.9873, -1.166)   # k >= 41: sigma = 0,9873 k - 1,166 (residuo maximo 0,22 px); hay una meseta k = 40 -> 41
BL07_K_ISOTROPICO = 100        # medido hasta k = 100 (isotropico) ...
BL07_K_DIRECCIONAL = 162       # ... y k = 162 por eje (direccional)
BL01_EPS = 1e-9                # el piso se toma sobre `x + eps` para que un producto exacto (p. ej. 2,7*10 = 27) no caiga un entero abajo

# --- GL02 / BL05: GLOW y MATTE_BLUR, RADIUS -> sigma, sigma = f(RADIUS * S * W/1920) -----------------------------------------------------
# Tabla medida con tarjeta recortada (S = 1, 1920x1080). El primer tramo sale de la medicion con S = 0,3 (x = 0,3 -> 1,22): para
# cualquier R > 0 el sigma no baja de ~1,2.
GL02_TABLA = ((0.3, 1.22), (0.5, 1.421), (1.0, 1.775), (1.5, 2.518), (2.0, 3.034), (3.0, 4.265), (4.0, 5.454), (5.0, 6.677),
              (6.0, 7.860), (8.0, 10.226), (10.0, 12.475), (12.0, 14.726), (16.0, 19.216))
GL02_X_MAXIMO = 16.0           # mas alla no se midio: se extrapola con la pendiente del ultimo tramo (aviso)
MAX_CAPAS_LUZ = 8              # GL01: un color con ganancia > 1 se parte en `ceil(max k)` capas de luz; mas alla se recorta


def k_gauss(blurriness: float, S: float, W: float) -> int:
    """BL01: `k = floor(2,7 * B * S * W/1920)`; `k = 0` es sin desenfoque."""
    return max(0, math.floor(BL01_FACTOR_K * blurriness * S * W / 1920.0 + BL01_EPS))


def sigma_de_k(k: int) -> float:
    """BL07: sigma en px del lienzo de un desenfoque de `k` (ley por tramos; con k <= 21 coincide con BL01 dentro de su ruido)."""
    if k <= 0:
        return 0.0
    if k <= 40:
        return BL07_SIGMA_K40 * k
    return BL07_SIGMA_K41[0] * k + BL07_SIGMA_K41[1]


def sigma_gauss(blurriness: float, S: float, W: float, iteraciones: int = 1) -> float:
    """BL01/BL07: sigma en px del lienzo. `Iterations = n` suma varianzas: `sqrt(n) * sigma_1` (medido entre -1,4 y -2,4 % del modelo, solo k <= 21)."""
    s = sigma_de_k(k_gauss(blurriness, S, W))
    return s * math.sqrt(max(1, int(iteraciones))) if s > 0 else 0.0


def sigma_radio(radio: float, S: float, W: float) -> float:
    """GL02: `sigma = f(x)`, `x = RADIUS * S * W/1920`, interpolacion lineal de `GL02_TABLA`. `RADIUS <= 0` no desenfoca."""
    x = radio * S * W / 1920.0
    if radio <= 0 or x <= 0:
        return 0.0
    t = GL02_TABLA
    if x <= t[0][0]:
        return t[0][1]
    for (x0, y0), (x1, y1) in zip(t, t[1:]):
        if x <= x1:
            return y0 + (y1 - y0) * (x - x0) / (x1 - x0)
    (x0, y0), (x1, y1) = t[-2], t[-1]
    return y1 + (y1 - y0) / (x1 - x0) * (x - x1)


def fuera_de_lo_medido_gauss(blurriness: float, S: float, W: float, direccional: bool = False) -> bool:
    """BL07: `True` si `k` pasa de lo medido (100 isotropico, 162 por eje en el direccional): ahi se extrapola la ley."""
    return k_gauss(blurriness, S, W) > (BL07_K_DIRECCIONAL if direccional else BL07_K_ISOTROPICO)


def fuera_de_lo_medido_radio(radio: float, S: float, W: float) -> bool:
    return radio * S * W / 1920.0 > GL02_X_MAXIMO


def _canal(v, defecto=0.0) -> float:
    try:
        return float(v)
    except (TypeError, ValueError):
        return defecto


def producto_luz(color_rgba, ganancia: float) -> tuple[float, float, float]:
    """GL01: `k_c = C_c * A * G` por canal (sin recortar), `C = COLOR.rgb/255`, `A = COLOR.alpha/255`, `G = COLOUR_GAIN`."""
    r, g, b, a = (_canal(v) for v in color_rgba)
    f = max(0.0, a / 255.0) * max(0.0, _canal(ganancia, 1.0))
    return (max(0.0, r / 255.0 * f), max(0.0, g / 255.0 * f), max(0.0, b / 255.0 * f))


def capas_de_luz(k: tuple[float, float, float]) -> tuple[list[dict], bool]:
    """GL01 + GL03: capas `light` cuya suma por canal es `min(1, k_c * a)`.

    Cada capa es `{"rgb": (r, g, b) 0..255 sin premultiplicar, "opacidad": 0..1}` y vale `k/n * a` por canal: apiladas con `blend: light`
    (`Co = min(Cs + Cd, 1)`) dan `min(1, Cd + k*a)`, igual que una sola capa recortada a 1 (con un solo canal por encima de 1 el
    recorte posterior a `a` no se obtiene con un relleno fijo: se parte en `n = ceil(max k)` capas iguales). Devuelve (capas, recortado):
    `recortado` es True si `n` superaba `MAX_CAPAS_LUZ`."""
    m = max(k)
    if m <= 0:
        return [], False
    n = max(1, math.ceil(m - 1e-9))
    recortado = n > MAX_CAPAS_LUZ
    n = min(n, MAX_CAPAS_LUZ)
    base = tuple(c / n for c in k)
    mb = max(base)
    if mb > 1.0:                                   # solo con `recortado`: se recorta el relleno a 1 (GL01)
        base = tuple(min(1.0, c) for c in base)
        mb = 1.0
    rgb = tuple(255.0 * c / mb for c in base)
    return [{"rgb": rgb, "opacidad": mb} for _ in range(n)], recortado


def capas_divide(k: tuple[float, float, float]) -> list[dict]:
    """GL04 (`MULTIPLICATIVE = Y`): `Co = min(1, Cd * ((1 - a) + a / C))`, `C = k` sin recortar.

    `divide` (scene_ir 1.1) solo aclara (`c <= 1`); donde `C > 1` oscurece, y eso es `multiply` con color `1/C` (misma formula con destino
    opaco). Los canales con `C <= 1` van en una capa `divide` (los demas valen 1: sin efecto) y los de `C > 1` en una capa `multiply`
    (los demas valen 1). Devuelve `[{"modo": "divide"|"multiply", "rgb": 0..255}]`, vacio si `C = (1, 1, 1)`."""
    capas = []
    if any(c < 1.0 - 1e-9 for c in k):
        capas.append({"modo": "divide", "rgb": tuple(255.0 * min(1.0, c) for c in k)})
    if any(c > 1.0 + 1e-9 for c in k):
        capas.append({"modo": "multiply", "rgb": tuple(255.0 / max(1.0, c) for c in k)})
    return capas


def hex_rgb(rgb) -> str:
    """`(r, g, b)` 0..255 (decimales) -> `#rrggbb`."""
    return "#%02x%02x%02x" % tuple(max(0, min(255, int(round(v)))) for v in rgb)
