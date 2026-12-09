"""Lector de imagenes TGA (Targa) para las texturas de una paleta (`<paleta>_textures/<id>.tga`). Solo biblioteca estandar.

    leer_tga(datos: bytes) -> {"ancho": int, "alto": int, "rgba": bytes}      # RGBA de 8 bit, alfa recto, fila 0 arriba
    TgaIlegible                                                                 # el contenido no es un TGA que se sepa leer

Cada hecho del formato lleva su cita `# TGA-v0 §n` (convencion publica del formato Targa; no es una medicion de Harmony: ver la fila TX04 de `docs/PROCEDENCIA.md`).
Se leen los tipos de imagen 2 y 10 (color verdadero, sin y con RLE) y 3 y 11 (grises, sin y con RLE), con 8, 24 o 32 bit por pixel. Con 32 bit el cuarto byte es el alfa
y se toma tal cual (recto), tenga o no declarados los bits de atributo. No se leen mapas de color, 15 o 16 bit ni el area de extension.
"""
import struct

__all__ = ["leer_tga", "TgaIlegible"]

MAX_TEXELES = 1 << 26                                    # el mismo tope que el resto de lectores de imagen del proyecto


class TgaIlegible(ValueError):
    """El contenido no es un TGA legible (cabecera, tipo o tamano no soportado, o datos cortados)."""


def leer_tga(datos):
    d = bytes(datos)
    if len(d) < 18:
        raise TgaIlegible("cabecera corta")
    id_largo, tipo_mapa, tipo, _c0, _c1, _c2, _x0, _y0, ancho, alto, bpp, desc = struct.unpack("<BBBHHBHHHHBB", d[:18])     # TGA-v0 §1: 18 B
    if tipo_mapa != 0:
        raise TgaIlegible("TGA con mapa de color: no soportado")
    if tipo not in (2, 3, 10, 11):                                                 # TGA-v0 §1: 2 color verdadero, 3 grises, +8 = RLE
        raise TgaIlegible(f"tipo de imagen {tipo} no soportado")
    if bpp not in (8, 24, 32) or (tipo in (3, 11)) != (bpp == 8):
        raise TgaIlegible(f"{bpp} bit por pixel no soportado para el tipo {tipo}")
    if ancho == 0 or alto == 0 or ancho * alto > MAX_TEXELES:
        raise TgaIlegible(f"imagen de {ancho}x{alto} fuera de rango")
    n = ancho * alto
    por = bpp // 8
    pos = 18 + id_largo                                                            # TGA-v0 §1: el campo de identificacion va entre la cabecera y los datos
    if tipo in (2, 3):
        crudo = d[pos:pos + n * por]
    else:                                                                          # TGA-v0 §3: paquetes RLE; bit 7 = repeticion, el resto + 1 = cuenta
        piezas, total = [], 0
        while total < n:
            if pos >= len(d):
                raise TgaIlegible("datos RLE cortados")
            h = d[pos]
            pos += 1
            cuenta = (h & 0x7F) + 1
            if h & 0x80:
                px = d[pos:pos + por]
                if len(px) != por:
                    raise TgaIlegible("datos RLE cortados")
                pos += por
                piezas.append(px * cuenta)
            else:
                trozo = d[pos:pos + cuenta * por]
                if len(trozo) != cuenta * por:
                    raise TgaIlegible("datos RLE cortados")
                pos += cuenta * por
                piezas.append(trozo)
            total += cuenta
        crudo = b"".join(piezas)[:n * por]
    if len(crudo) != n * por:
        raise TgaIlegible("datos de imagen cortados")
    rgba = bytearray(n * 4)
    if bpp == 8:
        rgba[0::4] = rgba[1::4] = rgba[2::4] = crudo
        rgba[3::4] = b"\xff" * n
    else:                                                                          # TGA-v0 §2: los pixeles van en orden B, G, R (, A)
        rgba[0::4] = crudo[2::por]
        rgba[1::4] = crudo[1::por]
        rgba[2::4] = crudo[0::por]
        rgba[3::4] = crudo[3::por] if bpp == 32 else b"\xff" * n
    if not desc & 0x20:                                                            # TGA-v0 §1: bit 5 del descriptor = origen arriba; si no, las filas van de abajo hacia arriba
        fila = ancho * 4
        rgba = bytearray(b"".join(bytes(rgba[j * fila:(j + 1) * fila]) for j in range(alto - 1, -1, -1)))
    if desc & 0x10:                                                                # TGA-v0 §1: bit 4 = origen a la derecha: se espeja cada fila
        fila = ancho * 4
        rgba = bytearray(b"".join(b"".join(bytes(rgba[j * fila + i * 4:j * fila + i * 4 + 4]) for i in range(ancho - 1, -1, -1)) for j in range(alto)))
    return {"ancho": ancho, "alto": alto, "rgba": bytes(rgba)}
