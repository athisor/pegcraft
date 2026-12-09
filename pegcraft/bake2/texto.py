"""BurnIn (BI01-BI05): texto de cuadro, timecode e informacion convertidos a rutas de `scene_ir`.

El nodo solo emite texto (y una caja): aqui se calcula su geometria con las medidas de la entrega del paso 3c (y BI04 y BI05, del paso 5b: factor x2 sin
tarjeta y caja por linea) y se pasan los glifos a
contornos con `fontTools` (extra `burnin`). **No se incluye ni se copia ninguna fuente**: el archivo se busca en el sistema en tiempo de
ejecucion (`buscar_fuente`); si no esta, el horneador avisa y no dibuja el texto.

Todo lo medido va por unidades de `Size' = Size * W / 1920` (BI01, BI03). Lo que no esta medido y se asume (declarado, con aviso):
  - sin kerning (solo avances horizontales de la fuente).
Paso 5d, BI06 (medido): el numero escrito es `n = cuadro + FrameOffset` si `n >= 1` y `n - 1` si `n <= 0` (no hay cero); el timecode es el del numero ESCRITO
(`-` si es negativo, `HH:MM:SS:FF` de su valor absoluto con base `round(fps)`); en `PrintInfo`, `%s` es el nombre de la CARPETA de la escena y `%e`, `%j` valen
`Digital` (dependen de la instalacion de Harmony: el horneador lo avisa), cualquier otro `%x` queda literal.
"""
from __future__ import annotations

import math
import os
import re
import sys
from dataclasses import dataclass, field
from pathlib import Path

# --- BI01 -------------------------------------------------------------------------------------------------------------------------------
BI01_EM_POR_SIZE = 0.855       # em ~ 0,855 * Size' (medido con la fuente `Arial`)
BI01_PASO_LINEA = 0.79         # paso de linea = 0,79 * Size'
BI01_ANCLA_X = {"left": 0.3, "center": 0.5, "right": 0.7}      # fraccion de W: inicio, centro y fin de las lineas
BI01_ANCLA_Y = 0.7             # fraccion de H de la linea base de la ultima linea
# --- BI02 (caja de fondo), en unidades de Size' ---------------------------------------------------------------------------------------
BI02_IZQUIERDA = 0.3
BI02_DERECHA = 0.4
BI02_ABAJO = 0.4
BI02_ARRIBA = 0.44
BI02_ALTURA_MAYUSCULA = 0.716  # altura de una mayuscula/digito en em (la usa la caja si la primera linea no tiene tinta)
# BI05: la caja es POR LINEA (cada una con el ancho de su propia tinta: izquierda -0,3 Size', derecha +0,4 Size') y se UNEN; la caja de la linea i+1 queda
# 0,79 Size' (el paso de linea) mas abajo que la i. Con alineacion izquierda el contorno escalona; con centro y derecha cada caja sigue a su linea.
# --- BI03 (cadena de transformacion): unidad de posicion en px ----------------------------------------------------------------------
# 1 unidad de `position/y` = H/48 px y de `position/x` = W/64 px con metricas estandar: H / (2 nY) y, en x, por la relacion aX/aY de la unidad.
BI03_READ_FACTOR = 2.0         # con un READ como fuente el texto escala 2 x la escala propia del READ
# BI04: con entrada NADA, un PEG, un PEG de PEG o un READ (todo lo que no sea una tarjeta) el bloque se escala x2 respecto del centro del lienzo y el desplazamiento del
# PEG tambien se duplica (matriz total = 2 x cadena); una tarjeta en la cadena anula el x2. En el banco el PEG padre lleva Z = 0,004 y no cuenta.
BI04_FACTOR_SIN_TARJETA = 2.0
BI04_Z_DESPRECIABLE = 0.01

ALINEACIONES = {"left": "left", "izquierda": "left", "center": "center", "centrar": "center", "right": "right", "derecha": "right"}
PRINTINFO_POR_OMISION = "%e|%j|%s"        # asumido: la entrega solo dice que el defecto lleva los marcadores %e, %j y %s

# fuentes candidatas (nombre del atributo `font` en minusculas -> archivos metricamente equivalentes, por orden)
_ARCHIVOS = {"arial": ("arial.ttf", "Arial.ttf", "LiberationSans-Regular.ttf", "Arimo-Regular.ttf", "Arimo[wght].ttf")}
_CARPETAS = {"win32": [os.path.join(os.environ.get("SystemRoot") or os.environ.get("WINDIR") or "", "Fonts")] if (os.environ.get("SystemRoot") or os.environ.get("WINDIR")) else [],
             "darwin": ["/System/Library/Fonts/Supplemental", "/Library/Fonts", "/System/Library/Fonts"],
             "linux": ["/usr/share/fonts", "/usr/local/share/fonts", os.path.expanduser("~/.fonts")]}


def buscar_fuente(nombre: str = "arial") -> Path | None:
    """Ruta del archivo de la fuente `nombre`: `PEGCRAFT_FUENTE` (ruta a un .ttf), o las carpetas de fuentes del sistema (no se empaqueta ninguna)."""
    env = os.environ.get("PEGCRAFT_FUENTE")
    if env and Path(env).is_file():
        return Path(env)
    nombres = _ARCHIVOS.get(nombre.lower(), (nombre + ".ttf",))
    carpetas = [Path(c) for c in os.environ.get("PEGCRAFT_CARPETAS_FUENTES", "").split(os.pathsep) if c]
    carpetas += [Path(c) for c in _CARPETAS.get(sys.platform if sys.platform in _CARPETAS else "linux", [])]
    for c in carpetas:
        if not c.is_dir():
            continue
        for n in nombres:
            if (c / n).is_file():
                return c / n
    for c in carpetas:           # ultimo recurso: un nivel de subcarpetas (Linux reparte las fuentes por familias)
        if c.is_dir():
            for n in nombres:
                for p in c.rglob(n):
                    return p
    return None


@dataclass
class Fuente:
    """Metricas y contornos de una fuente TrueType/OpenType (via fontTools)."""
    upem: int
    _glyphs: object
    _cmap: dict
    _hmtx: object
    _cache: dict = field(default_factory=dict)

    @classmethod
    def abrir(cls, ruta) -> "Fuente":
        import io
        from fontTools.ttLib import TTFont
        f = TTFont(io.BytesIO(Path(ruta).read_bytes()))          # en memoria: no deja el archivo abierto
        return cls(int(f["head"].unitsPerEm), f.getGlyphSet(), f.getBestCmap() or {}, f["hmtx"])

    def glifo(self, c: str):
        """`(nombre, avance)` en unidades de la fuente; un caracter ausente cae a `.notdef`."""
        n = self._cmap.get(ord(c), ".notdef")
        if n not in self._glyphs:
            n = ".notdef"
        return n, (self._hmtx[n][0] if n in self._hmtx.metrics else self.upem // 2)

    def dibujar(self, texto: str, x_px: float, y_px: float, escala: float) -> tuple[str, float, tuple | None]:
        """Ruta SVG (`d`) en px del lienzo del texto con el origen del primer glifo en `(x_px, y_px)` (linea base) y `escala` px por unidad de
        la fuente (y hacia abajo en el lienzo). Devuelve (d, avance_px, tinta) con `tinta = (x0, y0, x1, y1)` en px (`None` si no hay trazo)."""
        from fontTools.pens.boundsPen import BoundsPen
        from fontTools.pens.svgPathPen import SVGPathPen
        from fontTools.pens.transformPen import TransformPen
        svg = SVGPathPen(self._glyphs, ntos=lambda v: ("%.3f" % v).rstrip("0").rstrip("."))
        x_u = 0.0
        caja = [None, None, None, None]
        for c in texto:
            nombre, av = self.glifo(c)
            g = self._glyphs[nombre]
            m = (escala, 0, 0, -escala, x_px + x_u * escala, y_px)
            g.draw(TransformPen(svg, m))
            bp = BoundsPen(self._glyphs)
            g.draw(TransformPen(bp, m))
            if bp.bounds:
                x0, y0, x1, y1 = bp.bounds
                caja = [x0 if caja[0] is None else min(caja[0], x0), y0 if caja[1] is None else min(caja[1], y0),
                        x1 if caja[2] is None else max(caja[2], x1), y1 if caja[3] is None else max(caja[3], y1)]
            x_u += av
        return svg.getCommands(), x_u * escala, (tuple(caja) if caja[0] is not None else None)

    def avance(self, texto: str) -> float:
        return sum(self.glifo(c)[1] for c in texto)


def numero_escrito(cuadro: int, frame_offset: int = 0) -> int:
    """BI06: `n = cuadro + FrameOffset`; la numeracion no tiene cero (`..., -2, -1, 1, 2, ...`): se escribe `n` si `n >= 1` y `n - 1` si `n <= 0`."""
    n = int(cuadro) + int(frame_offset)
    return n if n >= 1 else n - 1


def timecode(escrito: int, fps: float | None) -> str:
    """BI06: timecode del numero ESCRITO (no de `escrito - 1`): `-` delante si es negativo y `HH:MM:SS:FF` de su valor absoluto, con la base de segundo
    `round(fps)` (29,97 -> 30; sin caida de cuadros). Sin `fps` en la escena se asumen 24."""
    f = int(round(fps)) if fps and fps > 0 else 24
    d = int(escrito)
    n = abs(d)
    return ("-" if d < 0 else "") + "%02d:%02d:%02d:%02d" % (n // (f * 3600), n // (f * 60) % 60, n // f % 60, n % f)


PRINTINFO_ENTORNO = "Digital"          # BI06: valor de `%e` y `%j` medido en la instalacion de Harmony 24.0.2; no esta en la escena


def sustituir_info(info: str, carpeta_escena: str) -> str:
    """BI06, `PrintInfo`: `%s` -> nombre de la CARPETA de la escena (no del `.xstage`); `%e` y `%j` -> `Digital`; cualquier otro `%x` (incluido `100%`) queda literal.
    Una sola pasada: el texto sustituido no se vuelve a interpretar."""
    return re.sub(r"%[sej]", lambda m: carpeta_escena if m.group(0) == "%s" else PRINTINFO_ENTORNO, info)


@dataclass
class ParametrosBurnIn:
    size: float = 36.0
    frame_offset: int = 0
    dibujar_numero: bool = True
    dibujar_timecode: bool = True
    info: str = ""
    alineacion: str = "left"
    caja: bool = False
    color_texto: tuple = (255, 255, 255, 255)
    color_caja: tuple = (255, 255, 255, 255)


def _hex(rgba) -> str:
    r, g, b, a = (max(0, min(255, int(round(v)))) for v in rgba)
    return "#%02x%02x%02x" % (r, g, b) + ("" if a == 255 else "%02x" % a)


def lineas_de(p: ParametrosBurnIn, fotograma: int, fps: float | None, carpeta_escena: str) -> list[str]:
    """BI01 + BI06: de arriba a abajo, numero de cuadro (sin cero), su timecode e informacion; cada una se enciende por separado."""
    out = []
    n = numero_escrito(fotograma, p.frame_offset)
    if p.dibujar_numero:
        out.append(str(n))
    if p.dibujar_timecode:
        out.append(timecode(n, fps))
    info = sustituir_info(p.info, carpeta_escena).strip("\n")
    if info:
        out.append(info)
    return out


def nodos_burnin(fuente: Fuente, p: ParametrosBurnIn, textos: list[str], W: int, H: int, id_: str) -> list[dict]:
    """Nodos `shape` (en px del lienzo, sin transformar por la cadena) de la caja y de las lineas de texto. Vacio si no hay lineas."""
    if not textos:
        return []
    s_p = p.size * W / 1920.0                                  # Size'
    em = BI01_EM_POR_SIZE * s_p
    esc = em / fuente.upem
    paso = BI01_PASO_LINEA * s_p
    alin = ALINEACIONES.get(str(p.alineacion).strip().lower(), "left")
    n = len(textos)
    y_ult = BI01_ANCLA_Y * H
    ancla = BI01_ANCLA_X[alin] * W
    lineas = []
    for i, t in enumerate(textos):
        yb = y_ult - (n - 1 - i) * paso                         # BI01: el bloque se recoge hacia abajo, la ultima linea no se mueve
        av = fuente.avance(t) * esc
        x0 = ancla if alin == "left" else (ancla - av / 2 if alin == "center" else ancla - av)
        d, _, tinta = fuente.dibujar(t, x0, yb, esc)
        lineas.append((d, tinta, yb))
    out: list[dict] = []
    tintas = [l[1] for l in lineas if l[1]]
    if p.caja and tintas:                                       # BI02 + BI05: una caja por linea, unidas (nunca sumadas)
        arriba_0 = (lineas[0][1][1] if lineas[0][1] else lineas[0][2] - BI02_ALTURA_MAYUSCULA * em)
        sobre_la_base = lineas[0][2] - arriba_0 + BI02_ARRIBA * s_p        # de la linea base de la caja hacia arriba: igual para todas las lineas
        cajas = []
        for i, (d, tinta, yb) in enumerate(lineas):
            if tinta:
                izq, der = tinta[0] - BI02_IZQUIERDA * s_p, tinta[2] + BI02_DERECHA * s_p
            else:                                               # una linea sin tinta (solo espacios): se usa su avance
                av = fuente.avance(textos[i]) * esc
                x0 = ancla if alin == "left" else (ancla - av / 2 if alin == "center" else ancla - av)
                izq, der = x0 - BI02_IZQUIERDA * s_p, x0 + av + BI02_DERECHA * s_p
            cajas.append((izq, yb - sobre_la_base, der, yb + BI02_ABAJO * s_p))
        out.append({"type": "shape", "id": id_ + "/caja", "geometry": {"path": union_de_cajas(cajas)},
                    "fill": {"paint": {"type": "solid", "color": _hex(p.color_caja)}, "rule": "nonzero"}})
    for i, (d, tinta, _) in enumerate(lineas):
        if d:
            out.append({"type": "shape", "id": f"{id_}/linea{i}", "geometry": {"path": d},
                        "fill": {"paint": {"type": "solid", "color": _hex(p.color_texto)}, "rule": "nonzero"}})
    return out


def union_de_cajas(cajas) -> str:
    """BI05: ruta SVG con un rectangulo por caja `(x0, y0, x1, y1)`, todos con el mismo sentido; con la regla `nonzero` el relleno es la UNION (donde dos
    cajas se solapan el color no se suma ni se oscurece: es un solo color, tambien en el solape)."""
    return " ".join("M %.4f %.4f L %.4f %.4f L %.4f %.4f L %.4f %.4f Z" % (x0, y0, x1, y0, x1, y1, x0, y1) for x0, y0, x1, y1 in cajas)


def matriz_cadena(sx: float, sy: float, tx: float, ty: float, W: int, H: int, giro: float = 0.0) -> list[float]:
    """BI03 (correccion): `p' = c + R(theta) S (p - c) + T` en px de imagen (y hacia abajo), `c` = centro del lienzo.

    Escala por eje de pantalla (`S`), luego giro rigido (`theta` = `giro` grados, antihorario visible, sin correccion de aspecto) y al final la posicion.
    `transform` de scene_ir `[a, b, c, d, e, f]`. Con `giro = 0` es la matriz de antes (escala y posicion)."""
    cx, cy = W / 2.0, H / 2.0
    t = math.radians(giro)
    co, si = (math.cos(t), math.sin(t)) if giro else (1.0, 0.0)
    a, b, c, d = sx * co, -sx * si + 0.0, sy * si, sy * co                # y hacia abajo: el giro antihorario visible es [[co, si], [-si, co]]
    return [a, b, c, d, cx - (a * cx + c * cy) + tx, cy - (b * cx + d * cy) + ty]
