"""READ de mapa de bits (BMP01, BMP02): el dibujo de un elemento `.tga` como nodo `image` de `scene_ir` 1.2.

Regla BMP01 (medida en Harmony 24 con imagenes sinteticas, entrega de Sala A del «resto»):

  - Un READ con una columna cuyo dibujo no existe como `.tvg` pero si como `elements/<carpeta>/<carpeta>-<dibujo>.<ext>`, con `<ext>` la
    extension del READ (`drawing/customName/extension`, por omision `tga`), dibuja ese archivo. **Solo `.tga`**: el mismo contenido como `.png`
    no se dibuja (alfa 0 en todo el cuadro): otros formatos salen con aviso y sin dibujo.
  - Pagina `P = (2 f x 2 f)` campos (`f` = `fieldChart` del elemento; a 1920x1080 con metricas estandar 120 f x 90 f px: `fieldChart` 12 da
    1440x1080, 16 da 1920x1440, 6 da 720x540). El centro de `P` es el origen local del READ; la imagen mide `w x h` px de archivo y la
    colocacion es una escala uniforme `u` (mu por px de archivo) segun `alignmentRule`:

      CENTER_FILL        u = max(Px/w, Py/h)    centrada en la pagina (cubre la pagina)
      CENTER_FIT         u = min(Px/w, Py/h)    centrada
      ASIS               u = 2/h                alto = alto del lienzo (2 mu), centrada
      CENTER_FIRST_PAGE  u = max(Px/w, Py/h)    borde izquierdo en el borde izquierdo de la pagina, centrada en vertical (defecto si falta)

    El origen de la imagen es arriba a la izquierda; sin voltear. `scale`, `offset` (60 px / 45 px por unidad, el mismo `offset` de cualquier READ),
    `angle` y la cadena de PEG y la camara se aplican como a cualquier READ: aqui solo se calcula la matriz archivo-px -> mu local.
  - `opacity` (0..100) del READ: alfa = opacity/100 y el color queda sin cambiar.

Regla BMP02: el filtrado es el promedio de area exacto y el alfa del archivo no se lee: lo implementa el rasterizador de `scene_ir` 1.2.

`ASIS` solo esta medido con `fieldChart` 12 (a otros valores se avisa). Cual de los dos `fieldChart` (el del elemento o el de `customName` del READ) manda
no se distinguio en las mediciones: se usa el del elemento, como con los dibujos vectoriales.

Solo biblioteca estandar. No lleva ni lee ninguna imagen de produccion: lee el archivo que la escena nombra.
"""
from __future__ import annotations

import base64
import struct
from dataclasses import dataclass

from . import afin

REGLAS = ("CENTER_FILL", "CENTER_FIT", "ASIS", "CENTER_FIRST_PAGE")
REGLA_POR_OMISION = "CENTER_FIRST_PAGE"      # BMP01: «defecto si falta el atributo»
ASIS_FIELDCHART_MEDIDO = 12.0
MAX_LADO = 16384
MAX_TEXELES = 1 << 26                         # los mismos limites que el contrato


class TgaIlegible(ValueError):
    """El archivo no es un TGA de los que se leen (sin comprimir o RLE, 24 o 32 bits, sin paleta)."""


@dataclass(frozen=True)
class Mapa:
    """Imagen RGB opaca: `rgb` = `ancho * alto * 3` bytes, filas de arriba hacia abajo."""
    ancho: int
    alto: int
    rgb: bytes

    def fuente(self) -> dict:
        """`source` de un nodo `image` de scene_ir 1.2 (RGB embebido en base64)."""
        return {"rgb": base64.b64encode(self.rgb).decode("ascii"), "width": self.ancho, "height": self.alto}


def leer_tga(datos: bytes) -> Mapa:
    """TGA de 24 o 32 bits, tipo 2 (sin comprimir) o 10 (RLE), sin paleta. El alfa de 32 bits no se lee (BMP02): se descarta."""
    if len(datos) < 18:
        raise TgaIlegible("menos de 18 bytes: no hay cabecera TGA")
    id_len, cmap, tipo = datos[0], datos[1], datos[2]
    ancho, alto, bpp, desc = struct.unpack_from("<HHBB", datos, 12)
    if cmap != 0:
        raise TgaIlegible("TGA con paleta: no se lee")
    if tipo not in (2, 10):
        raise TgaIlegible(f"TGA de tipo {tipo}: solo se leen el 2 (sin comprimir) y el 10 (RLE)")
    if bpp not in (24, 32):
        raise TgaIlegible(f"TGA de {bpp} bits: solo se leen 24 y 32")
    if ancho < 1 or alto < 1 or ancho > MAX_LADO or alto > MAX_LADO or ancho * alto > MAX_TEXELES:
        raise TgaIlegible(f"TGA de {ancho}x{alto}: fuera de rango")
    n, nb = ancho * alto, bpp // 8
    pos = 18 + id_len
    if tipo == 2:
        crudo = datos[pos:pos + n * nb]
        if len(crudo) != n * nb:
            raise TgaIlegible("TGA truncado")
    else:
        trozos, vistos = [], 0
        while vistos < n:
            if pos >= len(datos):
                raise TgaIlegible("TGA RLE truncado")
            cab = datos[pos]
            pos += 1
            cuenta = (cab & 0x7F) + 1
            if cab & 0x80:
                px = datos[pos:pos + nb]
                if len(px) != nb:
                    raise TgaIlegible("TGA RLE truncado")
                pos += nb
                trozos.append(px * cuenta)
            else:
                px = datos[pos:pos + cuenta * nb]
                if len(px) != cuenta * nb:
                    raise TgaIlegible("TGA RLE truncado")
                pos += cuenta * nb
                trozos.append(px)
            vistos += cuenta
        crudo = b"".join(trozos)
        if len(crudo) != n * nb:
            raise TgaIlegible("TGA RLE: una racha cruza el fin de la imagen")
    rgb = bytearray(n * 3)
    rgb[0::3] = crudo[2::nb]            # BGR(A) -> RGB
    rgb[1::3] = crudo[1::nb]
    rgb[2::3] = crudo[0::nb]
    fila = ancho * 3
    filas = [bytes(rgb[j * fila:(j + 1) * fila]) for j in range(alto)]
    if desc & 0x10:                      # origen a la derecha: se invierte cada fila
        filas = [b"".join(f[i:i + 3] for i in range(fila - 3, -3, -3)) for f in filas]
    if not desc & 0x20:                  # origen abajo (lo habitual): la primera fila del archivo es la de abajo
        filas.reverse()
    return Mapa(ancho, alto, b"".join(filas))


def colocacion(ancho: int, alto: int, regla: str | None, fieldchart: float, kx: float, ky: float, avisos: list[str] | None = None):
    """BMP01: matriz afin (px de archivo, y hacia abajo -> mu local del READ) de una imagen de `ancho x alto` px.

    `regla` ausente = `CENTER_FIRST_PAGE`. Una regla desconocida avisa y usa la del defecto. Devuelve `((a, b, e), (c, d, f))` de `afin`."""
    avisos = avisos if avisos is not None else []
    r = (regla or REGLA_POR_OMISION).strip().upper()
    if r not in REGLAS:
        avisos.append(f"BMP01: alignmentRule {regla!r} desconocida: se usa {REGLA_POR_OMISION}")
        r = REGLA_POR_OMISION
    px, py = 2.0 * fieldchart * kx, 2.0 * fieldchart * ky            # la pagina, en mu
    if r == "CENTER_FIT":
        u = min(px / ancho, py / alto)
    elif r == "ASIS":
        u = 2.0 / alto
        if abs(fieldchart - ASIS_FIELDCHART_MEDIDO) > 1e-9:
            avisos.append(f"BMP01: ASIS con fieldChart {fieldchart:g}: solo esta medido con 12")
    else:
        u = max(px / ancho, py / alto)
    dx = (-px / 2.0 + ancho * u / 2.0) if r == "CENTER_FIRST_PAGE" else 0.0
    return ((u, 0.0, -ancho * u / 2.0 + dx), (0.0, -u, alto * u / 2.0))
