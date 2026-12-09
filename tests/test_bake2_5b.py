"""Horneador v2, Paso 5b: READ de mapa de bits (BMP01, BMP02), degradados con matriz (GR05b), BurnIn sin imagen de entrada (BI04, BI05) y capa de texto (TX01).

Fixtures 100 % sinteticos: los TGA se generan aqui (cuadrantes de colores con una marca blanca de 4 x 4 px arriba a la izquierda, como la fuente de las
mediciones) y los `.tvg` con degradado con matriz propia se escriben con `tvg_minimo`. Los valores esperados son los de las reglas medidas en Harmony
(entrega de Sala A del «resto»: tablas de colocacion de BMP01, opacidad 40 -> alfa 102, factor 2 de BI04, caja por linea de BI05) o formulas escritas
aparte del codigo bajo prueba (el modelo `p = (u, v) M + o` de GR05b con matrices y colores INVENTADOS).

    python -m unittest discover -s tests -p "test_bake2_5b.py"      (un Python con numpy, Pillow y fontTools para las que dibujan)

Las que dibujan necesitan el binario `pegcraft-render` y se saltan sin el.
"""
import json
import struct
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import bake2_util as U  # noqa: E402
from test_bake2_3b import B  # noqa: E402

from pegcraft import config  # noqa: E402
from pegcraft.bake2 import bitmap as BM, hornear  # noqa: E402

RES = (1920, 1080)
ROJO, VERDE, AZUL, AMARILLO, BLANCO = (255, 0, 0), (0, 255, 0), (0, 0, 255), (255, 255, 0), (255, 255, 255)


# ---------------------------------------------------------------------------------------------------- TGA sinteticos
def cuadrantes(w, h):
    """Filas (arriba -> abajo) de una imagen con cuatro cuadrantes (rojo, verde / azul, amarillo) y una marca blanca de 4 x 4 arriba a la izquierda."""
    filas = []
    for j in range(h):
        fila = []
        for i in range(w):
            c = (ROJO if i < w // 2 else VERDE) if j < h // 2 else (AZUL if i < w // 2 else AMARILLO)
            if i < 4 and j < 4:
                c = BLANCO
            fila.append(c)
        filas.append(fila)
    return filas


def tga_np(arr):
    """TGA de 24 bits sin comprimir de un arreglo numpy (alto, ancho, 3) en RGB: rapido para las imagenes de 1920 x 1080."""
    h, w = arr.shape[:2]
    return struct.pack("<BBBHHBHHHHBB", 0, 0, 2, 0, 0, 0, 0, 0, w, h, 24, 0) + arr[::-1, :, ::-1].astype("uint8").tobytes()


def tga(filas, bpp=24, rle=False, arriba=False, alfa=255, derecha=False):
    """Bytes de un TGA de `filas` (lista de filas de `(r, g, b)`, de arriba hacia abajo)."""
    h, w = len(filas), len(filas[0])
    desc = (0x20 if arriba else 0) | (0x10 if derecha else 0) | (8 if bpp == 32 else 0)
    cab = struct.pack("<BBBHHBHHHHBB", 0, 0, 10 if rle else 2, 0, 0, 0, 0, 0, w, h, bpp, desc)
    orden = filas if arriba else filas[::-1]
    px = []
    for f in orden:
        for r, g, b in (f[::-1] if derecha else f):
            px.append(bytes((b, g, r)) + (bytes((alfa,)) if bpp == 32 else b""))
    if not rle:
        return cab + b"".join(px)
    out, i = [], 0
    while i < len(px):
        j = i
        while j + 1 < len(px) and px[j + 1] == px[i] and j - i < 127:
            j += 1
        if j > i:
            out.append(bytes((0x80 | (j - i),)) + px[i])
            i = j + 1
        else:
            k = i
            while k + 1 < len(px) and px[k + 1] != px[k] and k - i < 127:
                k += 1
            out.append(bytes((k - i,)) + b"".join(px[i:k + 1]))
            i = k + 1
    return cab + b"".join(out)


# ---------------------------------------------------------------------------------------------------- el lector de TGA
class TestLeerTga(unittest.TestCase):
    def setUp(self):
        self.filas = cuadrantes(8, 6)
        self.esperado = b"".join(bytes(c) for f in self.filas for c in f)

    def test_24_y_32_bits_sin_comprimir_con_las_dos_orientaciones(self):
        for bpp in (24, 32):
            for arriba in (False, True):
                m = BM.leer_tga(tga(self.filas, bpp=bpp, arriba=arriba))
                self.assertEqual((m.ancho, m.alto), (8, 6))
                self.assertEqual(m.rgb, self.esperado, (bpp, arriba))

    def test_rle_da_lo_mismo_que_sin_comprimir(self):
        for bpp in (24, 32):
            self.assertEqual(BM.leer_tga(tga(self.filas, bpp=bpp, rle=True)).rgb, self.esperado)

    def test_bmp02_el_alfa_del_archivo_no_se_lee(self):
        self.assertEqual(BM.leer_tga(tga(self.filas, bpp=32, alfa=0)).rgb, self.esperado)

    def test_origen_a_la_derecha(self):
        self.assertEqual(BM.leer_tga(tga(self.filas, derecha=True)).rgb, self.esperado)

    def test_lo_que_no_se_lee_dice_por_que(self):
        buen = tga(self.filas)
        casos = {"cabecera": buen[:10], "truncado": buen[:-5], "paleta": bytes((0, 1)) + buen[2:], "tipo 3": buen[:2] + bytes((3,)) + buen[3:],
                 "16 bits": buen[:16] + bytes((16,)) + buen[17:]}
        for nombre, datos in casos.items():
            with self.assertRaises(BM.TgaIlegible, msg=nombre):
                BM.leer_tga(datos)

    def test_fuente_para_el_contrato(self):
        f = BM.leer_tga(tga(self.filas)).fuente()
        self.assertEqual((f["width"], f["height"]), (8, 6))
        import base64
        self.assertEqual(base64.b64decode(f["rgb"]), self.esperado)


# ---------------------------------------------------------------------------------------------------- BMP01: la tabla de colocacion
def caja_px(nodo, w, h):
    """Caja `(x0, y0, x1, y1)` en px del lienzo de un nodo `image` de `w x h` px de archivo, segun su `transform`."""
    a, b, c, d, e, f = nodo["transform"]
    pts = [(a * x + c * y + e, b * x + d * y + f) for x, y in ((0, 0), (w, 0), (0, h), (w, h))]
    return tuple(round(v, 4) for v in (min(p[0] for p in pts), min(p[1] for p in pts), max(p[0] for p in pts), max(p[1] for p in pts)))


class Escena(unittest.TestCase):
    def setUp(self):
        self._t = tempfile.TemporaryDirectory()
        self.dir = Path(self._t.name)
        self.addCleanup(self._t.cleanup)
        self._n = 0

    def hornea_mapa(self, w, h, regla="CENTER_FILL", fc=None, datos=None, ext="tga", res=RES, **attrs):
        """Escena con un READ (escala 1) cuyo dibujo es un archivo `.<ext>` de `w x h` px; devuelve `Horneado`. `regla=None` no escribe `alignmentRule`."""
        self._n += 1
        a = {"scale/x": 1.0, "scale/y": 1.0, **attrs}
        if regla:
            a["alignmentRule"] = {"val": regla}
        if ext != "tga":
            a["drawing/customName/extension"] = {"val": ext}
        b = B()
        b.read("R", **a)
        b.salida("R")
        ruta = U.escribir_escena(self.dir / ("e%d" % self._n), b.spec(), res, con_dibujo=False)
        if fc is not None:
            ruta.write_text(ruta.read_text(encoding="utf-8").replace('fieldChart="12"', 'fieldChart="%d"' % fc), encoding="utf-8")
        d = ruta.parent / "elements" / "Dibujo_A"
        d.mkdir(parents=True, exist_ok=True)
        (d / ("Dibujo_A-1." + ext)).write_bytes(datos if datos is not None else tga(cuadrantes(w, h)))
        hh = hornear(ruta, 1, fondo="transparente")
        self.avisos = hh.avisos
        return hh

    def imagenes(self, ir):
        out = []

        def rec(lista):
            for n in lista:
                if n["type"] == "image":
                    out.append(n)
                elif n["type"] == "group":
                    rec(n.get("children", []))
        rec(ir["layers"])
        return out

    def caja(self, w, h, regla="CENTER_FILL", **kw):
        hh = self.hornea_mapa(w, h, regla, **kw)
        (n,) = self.imagenes(hh.scene_ir)
        self.assertEqual((n["source"]["width"], n["source"]["height"]), (w, h))
        return caja_px(n, w, h)

    def assertCaja(self, got, esperado, tol=1e-2):
        for g, e in zip(got, esperado):
            self.assertAlmostEqual(g, e, delta=tol, msg=f"{got} != {esperado}")


A, Bi, C = (192, 108), (100, 50), (64, 64)


class TestColocacion(Escena):
    def test_bmp01_center_fill(self):
        self.assertCaja(self.caja(*A, "CENTER_FILL"), (0, 0, 1920, 1080))
        self.assertCaja(self.caja(*Bi, "CENTER_FILL"), (-120, 0, 2040, 1080))            # 2160 x 1080, recortada por el lienzo
        self.assertCaja(self.caja(*C, "CENTER_FILL"), (240, -180, 1680, 1260))           # 1440 x 1440, visible x 240..1679

    def test_bmp01_center_fit(self):
        self.assertCaja(self.caja(*A, "CENTER_FIT"), (240, 135, 1680, 945))              # 1440 x 810
        self.assertCaja(self.caja(*Bi, "CENTER_FIT"), (240, 180, 1680, 900))             # 1440 x 720
        self.assertCaja(self.caja(*C, "CENTER_FIT"), (420, 0, 1500, 1080))               # 1080 x 1080

    def test_bmp01_asis(self):
        self.assertCaja(self.caja(*A, "ASIS"), (0, 0, 1920, 1080))
        self.assertCaja(self.caja(*Bi, "ASIS"), (-120, 0, 2040, 1080))
        self.assertCaja(self.caja(*C, "ASIS"), (420, 0, 1500, 1080))

    def test_bmp01_center_first_page_y_es_el_defecto_si_falta_el_atributo(self):
        esperado = {A: (240, 0, 2160, 1080), Bi: (240, 0, 2400, 1080), C: (240, -180, 1680, 1260)}
        for dim, caja in esperado.items():
            self.assertCaja(self.caja(*dim, "CENTER_FIRST_PAGE"), caja)
            self.assertCaja(self.caja(*dim, None), caja)

    def test_bmp01_un_1920x1080_llega_1_a_1_y_un_1280x720_a_escala_1_5(self):
        self.assertCaja(self.caja(1920, 1080, "CENTER_FILL"), (0, 0, 1920, 1080))
        self.assertCaja(self.caja(1280, 720, "CENTER_FILL"), (0, 0, 1920, 1080))

    def test_bmp01_la_pagina_depende_de_fieldchart(self):
        # fieldChart 16: pagina 1920 x 1440; 6: 720 x 540
        self.assertCaja(self.caja(*A, "CENTER_FIT", fc=16), (0, 0, 1920, 1080))
        self.assertCaja(self.caja(*A, "CENTER_FIT", fc=6), (600, 337.5, 1320, 742.5))     # 720 x 405 centrada
        self.assertCaja(self.caja(*C, "CENTER_FILL", fc=16), (0, -420, 1920, 1500))       # 1920 x 1920
        self.assertCaja(self.caja(*A, "CENTER_FILL", fc=16), (-320, -180, 2240, 1260))       # 2560 x 1440

    def test_bmp01_asis_con_otro_fieldchart_avisa(self):
        self.caja(*A, "ASIS", fc=16)
        self.assertTrue(any("ASIS" in a and "fieldChart 16" in a for a in self.avisos), self.avisos)
        self.caja(*A, "ASIS")
        self.assertFalse(any("ASIS" in a for a in self.avisos), self.avisos)

    def test_bmp01_escala_y_offset_del_read_son_los_de_cualquier_read(self):
        # escala 0,25: 480 x 270 centrada; offset +1 en x = +60 px y +1 en y = +45 px hacia arriba, sin depender de la escala
        self.assertCaja(self._con(A, **{"scale/x": 0.25, "scale/y": 0.25}), (720, 405, 1200, 675))
        self.assertCaja(self._con(A, **{"scale/x": 0.25, "scale/y": 0.25, "offset/x": 1.0}), (780, 405, 1260, 675))
        self.assertCaja(self._con(A, **{"scale/x": 0.25, "scale/y": 0.25, "offset/x": -2.0}), (600, 405, 1080, 675))
        self.assertCaja(self._con(A, **{"scale/x": 0.25, "scale/y": 0.25, "offset/y": 1.0}), (720, 360, 1200, 630))
        self.assertCaja(self._con(A, **{"scale/x": 0.5, "scale/y": 0.5, "offset/x": 1.0}), (540, 270, 1500, 810))
        self.assertCaja(self._con(A, **{"scale/x": 1.0, "scale/y": 0.5}), (0, 270, 1920, 810))      # la escala multiplica por eje

    def _con(self, dim, **attrs):
        hh = self.hornea_mapa(*dim, "CENTER_FILL", **attrs)
        (n,) = self.imagenes(hh.scene_ir)
        return caja_px(n, *dim)

    def test_bmp01_el_origen_es_arriba_a_la_izquierda_y_la_marca_va_ahi(self):
        # la esquina (0, 0) del archivo cae en la esquina superior izquierda de la caja (sin voltear)
        hh = self.hornea_mapa(*A, "CENTER_FIT")
        (n,) = self.imagenes(hh.scene_ir)
        a, b, c, d, e, f = n["transform"]
        self.assertGreater(a, 0)
        self.assertGreater(d, 0)
        self.assertAlmostEqual(b, 0.0, places=9)
        self.assertAlmostEqual(c, 0.0, places=9)
        self.assertAlmostEqual(e, 240.0, places=2)
        self.assertAlmostEqual(f, 135.0, places=2)

    def test_la_escena_con_un_mapa_de_bits_es_scene_ir_1_2_y_sin_el_sigue_siendo_1_1(self):
        self.assertEqual(self.hornea_mapa(*A).scene_ir["scene_ir"], 1.2)
        self.assertEqual(self.hornea_mapa(*A).resumen["dibujados"].get("BITMAP"), 1)
        self._n += 1
        b = B()
        b.read("R")
        b.salida("R")
        ruta = U.escribir_escena(self.dir / ("v%d" % self._n), b.spec(), RES)
        h = hornear(ruta, 1, fondo="transparente")
        self.assertEqual(h.scene_ir["scene_ir"], 1.1)
        self.assertNotIn("BITMAP", h.resumen["dibujados"])

    def test_el_archivo_se_lee_sin_importar_la_orientacion_del_tga(self):
        filas = cuadrantes(*A)
        for kw in ({}, {"arriba": True}, {"bpp": 32, "alfa": 7}, {"rle": True}):
            hh = self.hornea_mapa(*A, datos=tga(filas, **kw))
            (n,) = self.imagenes(hh.scene_ir)
            import base64
            self.assertEqual(base64.b64decode(n["source"]["rgb"]), b"".join(bytes(c) for f in filas for c in f), kw)


class TestAvisos(Escena):
    def test_bmp01_solo_tga_otra_extension_no_se_dibuja_y_avisa(self):
        hh = self.hornea_mapa(*A, ext="png", datos=b"\x89PNG....")
        self.assertEqual(self.imagenes(hh.scene_ir), [])
        self.assertTrue(any("BMP01" in a and "tga" in a and "Dibujo_A-1.png" in a for a in hh.avisos), hh.avisos)

    def test_un_tga_ilegible_avisa_y_no_tumba_el_horneado(self):
        hh = self.hornea_mapa(*A, datos=b"no es un tga")
        self.assertEqual(self.imagenes(hh.scene_ir), [])
        self.assertTrue(any("BMP01" in a and "no se pudo leer" in a for a in hh.avisos), hh.avisos)

    def test_un_dibujo_ausente_sigue_avisando_como_antes(self):
        self._n += 1
        b = B()
        b.read("R")
        b.salida("R")
        ruta = U.escribir_escena(self.dir / "ausente", b.spec(), RES, con_dibujo=False)
        h = hornear(ruta, 1, fondo="transparente")
        self.assertTrue(any("dibujo ausente en disco" in a for a in h.avisos), h.avisos)

    def test_un_mapa_de_bits_junto_a_un_read_vectorial_no_cambia_al_vectorial(self):
        self._n += 1
        b = B()
        b.read("V")
        b.read("M", **{"drawing/element": {"col": "Col_Mapa"}, "scale/x": 1.0, "scale/y": 1.0, "alignmentRule": {"val": "CENTER_FILL"}})
        b.salida("V", "M")
        spec = b.spec()
        spec["elementos"].append({"id": 3, "nombre": "Mapa_A", "carpeta": "Mapa_A", "dibujos": ["1"]})
        spec["columnas"].append({"nombre": "Col_Mapa", "tipo": 0, "elemento": 3, "secuencias": [{"cuadros": "1-999", "dibujo": "1"}]})
        ruta = U.escribir_escena(self.dir / "mixta", spec, RES)
        d = ruta.parent / "elements" / "Mapa_A"
        d.mkdir(parents=True)
        (d / "Mapa_A-1.tga").write_bytes(tga(cuadrantes(*A)))
        h = hornear(ruta, 1, fondo="transparente")
        tipos = [n["type"] for n in h.scene_ir["layers"][0]["children"]] if h.scene_ir["layers"][0].get("children") else [n["type"] for n in h.scene_ir["layers"]]
        self.assertEqual(sorted(tipos), ["group", "image"])
        self.assertEqual(h.scene_ir["scene_ir"], 1.2)


# ---------------------------------------------------------------------------------------------------- BMP01-BMP02: lo que se dibuja de verdad
@unittest.skipUnless(U.HAY_EXE, "falta el binario pegcraft-render")
class TestRender(Escena):
    def render(self, hh):
        import numpy as np
        from PIL import Image
        ruta = self.dir / "ir.json"
        ruta.write_text(json.dumps(hh.scene_ir), encoding="utf-8")
        png = self.dir / "o.png"
        r = subprocess.run([str(config.EXE), "scene-ir", str(ruta), "--out", str(png)], capture_output=True, text=True)
        self.assertEqual(r.returncode, 0, r.stderr)
        with Image.open(png) as im:
            return np.asarray(im.convert("RGBA"), dtype=int)

    def test_bmp01_un_1920x1080_se_copia_pixel_a_pixel(self):
        import numpy as np
        j, i = np.mgrid[0:1080, 0:1920]
        esperado = np.stack([(i * 7 + j * 3) % 256, (i * 5 + j * 11) % 256, (i * 13 + j) % 256], axis=2)
        a = self.render(self.hornea_mapa(1920, 1080, "CENTER_FILL", datos=tga_np(esperado)))
        self.assertEqual(np.abs(a[:, :, :3] - esperado).max(), 0)
        self.assertEqual(a[:, :, 3].min(), 255)

    def test_bmp01_opacity_40_da_alfa_102_y_el_color_no_cambia(self):
        a = self.render(self.hornea_mapa(*A, "CENTER_FILL", datos=tga([[BLANCO] * 192] * 108), **{"opacity": {"val": 40, "defaultValue": 100}}))
        self.assertEqual(tuple(a[0, 0]), (255, 255, 255, 102))
        self.assertEqual(tuple(a[540, 960]), (255, 255, 255, 102))

    def test_bmp02_el_alfa_del_tga_no_se_lee_se_dibuja_opaco(self):
        a = self.render(self.hornea_mapa(*A, "CENTER_FILL", datos=tga(cuadrantes(*A), bpp=32, alfa=0)))
        self.assertEqual(a[:, :, 3].min(), 255)
        self.assertEqual(tuple(a[100, 100])[:3], ROJO)

    def test_bmp02_la_ampliacion_mezcla_solo_el_pixel_de_borde_con_la_fraccion_de_area(self):
        # tablero 13 x 13 de texeles blanco/negro en una pagina de 1440: texel de 110,77 px; cada borde mezcla un solo pixel
        filas = [[BLANCO if (i + j) % 2 == 0 else (0, 0, 0) for i in range(13)] for j in range(13)]
        a = self.render(self.hornea_mapa(13, 13, "CENTER_FIT", datos=tga(filas)))
        # CENTER_FIT: 1080 x 1080 en (420, 0): texel de 1080/13 = 83,077 px; el primer borde cae en x = 420 + 83,077 = 503,077
        y = 40
        self.assertEqual(a[y, 420 + 40, 0], 255)                            # interior blanco
        self.assertEqual(a[y, 503 - 5, 0], 255)
        self.assertEqual(a[y, 503 + 5, 0], 0)                               # interior negro
        self.assertAlmostEqual(a[y, 503, 0], 255 * (1080 / 13 - 83) , delta=1)        # el pixel 503 tiene 0,077 de blanco y 0,923 de negro
        # un pixel interior de cada texel es plano: no hay mezcla fuera de los pixeles de borde
        fila = a[y, 420:1500, 0]
        mezcla = int(((fila > 0) & (fila < 255)).sum())
        self.assertEqual(mezcla, 12)                                         # 12 bordes verticales = 12 pixeles intermedios

    def test_bmp02_la_reduccion_a_la_mitad_de_un_tablero_de_1_px_da_gris_uniforme(self):
        import numpy as np
        j, i = np.mgrid[0:1080, 0:1920]
        tablero = np.repeat(((i + j) % 2 * 255)[:, :, None], 3, axis=2)
        a = self.render(self.hornea_mapa(1920, 1080, "CENTER_FILL", datos=tga_np(tablero), **{"scale/x": 0.5, "scale/y": 0.5}))
        centro = a[270:810, 480:1440, :]
        self.assertTrue((abs(centro[:, :, 0] - 128) <= 1).all())
        self.assertEqual(tuple(a[0, 0]), (0, 0, 0, 0))


# ====================================================================================================== GR05b: degradado con matriz propia
# Matrices y colores INVENTADOS (no son los de ningun dibujo): el modelo es `p = (u, v) M + o`, lineal `t = u`, radial `t = |(u, v)|`.
import math  # noqa: E402

import tvg_minimo as w  # noqa: E402
from test_bake2_3d import Escena as Escena3d, HEX_G, LINEAL, fila, o_img_de_la_regla, plt_texto, tvg  # noqa: E402

from pegcraft.bake2 import degradados as D, formas as FO  # noqa: E402
from sightread.tvg import decodificar  # noqa: E402

C0, C1 = (10, 20, 200), (240, 180, 30)
PARADAS = [(0.0, (*C0, 255)), (100.0, (*C1, 255))]


def matriz_giro(a, b, grados, o):
    """`TGCO` de filas ortogonales: eje u de largo `a`, eje v de largo `b`, giradas `grados`, con origen `o`."""
    t = math.radians(grados)
    c, s = math.cos(t), math.sin(t)
    return (a * c, a * s, -b * s, b * c, o[0], o[1])


def modelo_t(tipo, m, X, Y, transpuesta=False):
    """t en los puntos del dibujo (X, Y) (arreglos): `(u, v) = ((X, Y) - o) M^-1`."""
    xx, xy, yx, yy, ox, oy = m
    if transpuesta:
        xy, yx = yx, xy
    det = xx * yy - xy * yx
    dx, dy = X - ox, Y - oy
    u = (dx * yy - dy * yx) / det
    v = (-dx * xy + dy * xx) / det
    return u if tipo == "linear" else (u * u + v * v) ** 0.5


class TestGR05b(Escena3d):
    def setUp(self):
        super().setUp()
        try:
            import numpy  # noqa: F401
            from PIL import Image  # noqa: F401
        except ImportError:
            self.skipTest("faltan numpy y Pillow")

    # ----------------------------------------------------------------- la forma
    def forma(self, m, tipo="Linear", contornos=None):
        por_arte, av = FO.cargar_por_arte(tvg(contornos or [w.rectangulo(-600, -400, 600, 400)], matriz=m), "T", {HEX_G: fila(tipo, LINEAL)})
        return [x for fs in por_arte.values() for x in fs][0], av

    def test_gr05b_la_forma_lleva_el_tgco_tal_cual_como_transform_y_sin_aviso(self):
        m = matriz_giro(1500.0, 900.0, 25.0, (-120.0, 80.0))
        f, av = self.forma(m)
        self.assertEqual(f["transform"], list(m))                    # (xx, xy, yx, yy, ox, oy) = [a, b, c, d, e, f] de scene_ir
        self.assertEqual([a for a in av if "GR05" in a or "marco" in a], [])
        p = f["fill"]["paint"]
        self.assertEqual((p["type"], p["x1"], p["y1"], p["x2"], p["y2"]), ("linear", 0.0, 0.0, 1.0, 0.0))
        radial, _ = self.forma(m, "Radial")
        self.assertEqual((radial["fill"]["paint"]["type"], radial["fill"]["paint"]["r"]), ("radial", 1.0))

    def test_gr05b_la_geometria_vuelve_a_su_sitio_con_p_igual_uv_por_m_mas_o(self):
        m = matriz_giro(1500.0, 900.0, 25.0, (-120.0, 80.0))
        f, _ = self.forma(m)
        pts = [float(v) for v in f["geometry"]["path"].replace("M", " ").replace("L", " ").replace("Z", " ").split()]
        puntos = list(zip(pts[0::2], pts[1::2]))
        xx, xy, yx, yy, ox, oy = m
        vuelta = sorted({(round(u * xx + v * yx + ox, 3), round(u * xy + v * yy + oy, 3)) for u, v in puntos})       # el contorno repite el punto inicial
        self.assertEqual(vuelta, sorted([(-600.0, -400.0), (600.0, -400.0), (600.0, 400.0), (-600.0, 400.0)]))

    def test_gr05b_la_matriz_manda_sobre_la_caja_y_la_identidad_no_cuenta_como_matriz(self):
        con, _ = self.forma(matriz_giro(1500.0, 900.0, 25.0, (-120.0, 80.0)))
        sin, _ = self.forma(None)
        ident, av = self.forma((1.0, 0.0, 0.0, 1.0, 0.0, 0.0))
        self.assertNotEqual(con["transform"], sin["transform"])
        self.assertEqual(ident, sin)                                  # el .tvg sin matriz propia (lo que escribe tvg_minimo) sigue en GR01
        self.assertEqual(sin["transform"], [1200.0, 0.0, 0.0, 1200.0, -600.0, 0.0])

    # ----------------------------------------------------------------- asociacion por relleno y casos sin medir
    def modelo_dos_rellenos(self, mats):
        m = decodificar(tvg([w.rectangulo(-500, -300, -100, 300), w.rectangulo(100, -300, 500, 300)]))
        m["tgco"] = {HEX_G: list(mats)}
        return FO.por_arte_del_modelo(m, "T", {HEX_G: fila("Linear", LINEAL)})

    def test_gr05b_dos_rellenos_dos_matrices_se_asocian_por_orden_de_aparicion_con_aviso(self):
        m1, m2 = matriz_giro(800.0, 500.0, 10.0, (-300.0, 0.0)), matriz_giro(900.0, 700.0, -40.0, (300.0, 20.0))
        por_arte, av = self.modelo_dos_rellenos([m1, m2])
        f1, f2 = [x for fs in por_arte.values() for x in fs]
        self.assertEqual((f1["transform"], f2["transform"]), (list(m1), list(m2)))
        self.assertTrue(any("GR05b" in a and "por orden de aparicion" in a for a in av), av)

    def test_gr05b_una_sola_matriz_vale_para_todos_los_rellenos_del_color_con_aviso(self):
        m1 = matriz_giro(800.0, 500.0, 10.0, (-300.0, 0.0))
        por_arte, av = self.modelo_dos_rellenos([m1])
        fs = [x for fs in por_arte.values() for x in fs]
        self.assertEqual([f["transform"] for f in fs], [list(m1), list(m1)])
        self.assertTrue(any("una sola matriz" in a for a in av), av)

    def test_gr05b_faltan_matrices_el_relleno_sin_matriz_usa_la_caja_con_aviso(self):
        m1, m2 = matriz_giro(800.0, 500.0, 10.0, (-300.0, 0.0)), matriz_giro(900.0, 700.0, -40.0, (300.0, 20.0))
        m = decodificar(tvg([w.rectangulo(-500, -300, -100, 300), w.rectangulo(100, -300, 500, 300), w.rectangulo(600, -300, 900, 300)]))
        m["tgco"] = {HEX_G: [m1, m2]}
        por_arte, av = FO.por_arte_del_modelo(m, "T", {HEX_G: fila("Linear", LINEAL)})
        f3 = [x for fs in por_arte.values() for x in fs][2]
        self.assertEqual(f3["transform"][1:4], [0.0, 0.0, f3["transform"][3]])      # caja: diagonal
        self.assertTrue(any("relleno 3" in a and "no tiene matriz propia" in a for a in av), av)

    def test_gr05b_singular_sesgo_y_espejo_avisan(self):
        _, av = self.forma((1000.0, 0.0, 500.0, 0.0, 0.0, 0.0))                          # filas paralelas: singular
        self.assertTrue(any("singular" in a for a in av), av)
        f, _ = self.forma((1000.0, 0.0, 500.0, 0.0, 0.0, 0.0))
        self.assertEqual(f["transform"][1:3], [0.0, 0.0])                                 # volvio al marco por omision
        f, av = self.forma((1000.0, 0.0, 300.0, 800.0, 0.0, 0.0))                         # filas no ortogonales
        self.assertEqual(f["transform"], [1000.0, 0.0, 300.0, 800.0, 0.0, 0.0])
        self.assertTrue(any("sesgo" in a for a in av), av)
        f, av = self.forma((1000.0, 0.0, 0.0, -800.0, 0.0, 0.0))                          # espejo: det < 0
        self.assertEqual(f["transform"], [1000.0, 0.0, 0.0, -800.0, 0.0, 0.0])
        self.assertTrue(any("espejo" in a for a in av), av)
        _, av = self.forma(matriz_giro(1000.0, 800.0, 33.0, (0.0, 0.0)))
        self.assertEqual([a for a in av if "GR05b" in a], [])

    def test_gr05b_el_trazo_con_degradado_sigue_omitiendose_con_aviso(self):
        _, lin = w.forma(w.rectangulo(0, 0, 100, 100), linea=0x0D00000000000021, grosor=5.0)
        from test_bake2_3d import ID_G, _escritor
        with _escritor(matriz_giro(1000.0, 800.0, 33.0, (0.0, 0.0))):
            d = w.escribir({"paleta": [{"id": ID_G, "rgba": (0, 0, 0, 255), "nombre": "g", "tipo": "degradado"}], "artes": {"line": lin}})
        fs, av = FO.cargar_por_arte(d, "T", {HEX_G: fila("Linear", LINEAL)})
        self.assertEqual(fs, {})
        self.assertTrue(any("GR05" in a and "trazo" in a for a in av), av)

    # ----------------------------------------------------------------- contra el modelo, de punta a punta
    def rinde(self, h):
        import numpy as np
        from PIL import Image
        ruta = self.dir / ("ir%d.json" % self._n)
        ruta.write_text(json.dumps(h.scene_ir), encoding="utf-8")
        png = self.dir / ("o%d.png" % self._n)
        r = subprocess.run([str(config.EXE), "scene-ir", str(ruta), "--out", str(png)], capture_output=True, text=True)
        self.assertEqual(r.returncode, 0, r.stderr)
        with Image.open(png) as im:
            return np.asarray(im.convert("RGBA"), dtype=float)

    def contra_el_modelo(self, tipo, m, caja=(-600, -400, 600, 400), transpuesta=False, tol=3.0, hornear_con=None):
        """Hornea y rasteriza el dibujo con matriz `m` y devuelve el error maximo contra el modelo analitico en el interior (a 3 px del borde).
        El punto de muestra de un pixel es `centro + o_img` (GR03) y el color, la interpolacion entre las dos paradas."""
        import numpy as np
        x0, y0, x1, y1 = caja
        h = self.hornea(tvg([w.rectangulo(x0, y0, x1, y1)], matriz=m), plt_texto("Linear" if tipo == "linear" else "Radial", PARADAS))
        img = self.rinde(h)
        g = self.grupo(h.scene_ir)
        a, b, c, d, e, f = g["transform"]
        det = a * d - b * c
        H, W = img.shape[:2]
        ys, xs = np.mgrid[0:H, 0:W]
        o = o_img_de_la_regla(0.0, 1.0, 1.0)
        qx, qy = xs + 0.5 + o[0] - e, ys + 0.5 + o[1] - f
        X, Y = (d * qx - c * qy) / det, (-b * qx + a * qy) / det
        t = np.clip(modelo_t(tipo, m, X, Y, transpuesta), 0.0, 1.0)
        esperado = np.stack([C0[k] + (C1[k] - C0[k]) * t for k in range(3)], axis=-1)
        cx, cy = xs + 0.5 - e, ys + 0.5 - f
        uc, vc = (d * cx - c * cy) / det, (-b * cx + a * cy) / det
        m3 = 3.0 / math.sqrt(abs(det))
        dentro = (uc > x0 + m3) & (uc < x1 - m3) & (vc > y0 + m3) & (vc < y1 - m3)
        self.assertGreater(int(dentro.sum()), 1500, "interior demasiado chico: la prueba no mide nada")
        return float(np.abs(img[..., :3] - esperado)[dentro].max())

    def test_gr05b_lineal_con_giro_coincide_con_el_modelo(self):
        m = matriz_giro(1500.0, 900.0, 25.0, (-120.0, 80.0))
        self.assertLessEqual(self.contra_el_modelo("linear", m), 3.0)

    def test_gr05b_lineal_casi_vertical_coincide_con_el_modelo(self):
        # el eje u casi vertical (giro 89,8): el caso que el marco de caja no puede dar
        m = matriz_giro(1100.0, 1100.0, 89.8, (60.0, -500.0))
        self.assertLessEqual(self.contra_el_modelo("linear", m), 3.0)

    def test_gr05b_radial_elipse_girada_coincide_con_el_modelo(self):
        m = matriz_giro(700.0, 400.0, 25.0, (100.0, -50.0))
        self.assertLessEqual(self.contra_el_modelo("radial", m), 3.0)

    def test_gr05b_control_la_matriz_transpuesta_y_el_marco_por_omision_se_apartan_del_modelo(self):
        # la prueba mide algo: con la convencion transpuesta (columnas como ejes) el error pasa de lejos la tolerancia
        m = matriz_giro(1500.0, 900.0, 25.0, (-120.0, 80.0))
        self.assertGreater(self.contra_el_modelo("linear", m, transpuesta=True), 25.0)
        m2 = matriz_giro(700.0, 400.0, 25.0, (100.0, -50.0))
        self.assertGreater(self.contra_el_modelo("radial", m2, transpuesta=True), 25.0)


# ====================================================================================================== BI04 y BI05: BurnIn sin imagen y caja por linea
import os  # noqa: E402
import re  # noqa: E402

from test_bake2_3c import Base3c, _burnin, _fuente_de_juguete, raiz  # noqa: E402


def burnin_con(entrada, **kw):
    """BurnIn alimentado por `entrada`: `nada`, `peg`, `pegpeg`, `read`, `pegtarjeta`. `kw`: atributos del PEG (el primero) y, con `read`, su escala."""
    b = B()
    a = {"drawframenumber": True, "drawtimecode": False, "printinfo": "", "size": 36, "frameoffset": 0, "alignment": "Left", "drawbackgroundbox": False, "font": "arial",
         "textcolor/red": 255, "textcolor/green": 0, "textcolor/blue": 0, "textcolor/alpha": 255}
    a.update(kw.pop("burnin", {}))
    peg = kw.pop("peg", {})
    if entrada == "read":
        b.read("S", **{"scale/x": kw.get("read", 1.0), "scale/y": kw.get("read", 1.0)})
        origen = "S"
        if peg:
            b.peg("P", **peg)
            b.cable("P", "S")
    elif entrada in ("peg", "pegpeg"):
        b.peg("P", **peg)
        origen = "P"
        if entrada == "pegpeg":
            b.peg("P2", **kw.get("peg2", {}))
            b.cable("P", "P2")
            origen = "P2"
    elif entrada == "pegtarjeta":
        b.card("S")
        b.peg("P", **peg)
        b.cable("P", "S")
        origen = "S"
    else:
        origen = None
    b.nodo("BurnIn", "BI", **a)
    if origen:
        b.cable(origen, "BI")
    return b.salida("BI")


class TestBurnIn(Base3c):
    def setUp(self):
        super().setUp()
        try:
            import fontTools  # noqa: F401
        except ImportError:
            self.skipTest("falta fontTools (extra `burnin`)")
        self.fuente = self.dir / "juguete.ttf"
        _fuente_de_juguete(self.fuente)
        self.addCleanup(os.environ.pop, "PEGCRAFT_FUENTE", None)
        os.environ["PEGCRAFT_FUENTE"] = str(self.fuente)

    def transform(self, b):
        ir = self.ir(b, R1920_)
        n = raiz(ir)[0]
        return n.get("transform", [1.0, 0.0, 0.0, 1.0, 0.0, 0.0]), n

    def assertMatriz(self, got, esperado, msg=""):
        for g, e in zip(got, esperado):
            self.assertAlmostEqual(g, e, delta=1e-6, msg=f"{msg}: {got} != {esperado}")

    def test_bi04_con_entrada_nada_un_peg_o_un_peg_de_peg_el_bloque_va_x2_respecto_del_centro(self):
        x2 = [2.0, 0.0, 0.0, 2.0, 960.0 * (1 - 2), 540.0 * (1 - 2)]
        self.assertMatriz(self.transform(burnin_con("nada"))[0], x2, "sin entrada")
        self.assertMatriz(self.transform(burnin_con("peg"))[0], x2, "PEG identidad")
        self.assertMatriz(self.transform(burnin_con("pegpeg", peg={"scale/x": 2, "scale/y": 2}, peg2={"scale/x": 0.5, "scale/y": 0.5}))[0], x2, "PEG(2) -> PEG(0,5)")

    def test_bi04_con_un_peg_de_escala_media_el_bloque_vuelve_a_x1_y_con_escala_2_va_x4(self):
        self.assertMatriz(self.transform(burnin_con("peg", peg={"scale/x": 0.5, "scale/y": 0.5}))[0], [1.0, 0.0, 0.0, 1.0, 0.0, 0.0], "PEG 0,5")
        self.assertMatriz(self.transform(burnin_con("peg", peg={"scale/x": 2, "scale/y": 2}))[0], [4.0, 0.0, 0.0, 4.0, 960.0 * (1 - 4), 540.0 * (1 - 4)], "PEG 2")

    def test_bi04_con_un_read_x2_y_la_tarjeta_anula_el_x2_aunque_haya_un_peg(self):
        x2 = [2.0, 0.0, 0.0, 2.0, -960.0, -540.0]
        self.assertMatriz(self.transform(burnin_con("read", read=1.0))[0], x2, "READ 1")
        self.assertMatriz(self.transform(burnin_con("pegtarjeta"))[0], [1.0, 0.0, 0.0, 1.0, 0.0, 0.0], "PEG -> tarjeta")
        t = self.transform(burnin_con("pegtarjeta", peg={"scale/x": 1.0}))[0]
        self.assertMatriz(t, [1.0, 0.0, 0.0, 1.0, 0.0, 0.0], "PEG identidad -> tarjeta")

    def test_bi04_el_desplazamiento_del_peg_tambien_se_duplica(self):
        # x +3 corre el bloque +180 px (60 px por unidad, el doble que con tarjeta) e y +3 lo sube 135 px (45 px por unidad)
        t = self.transform(burnin_con("peg", peg={"position/x": 3}))[0]
        self.assertAlmostEqual(t[4] - (-960.0), 180.0, delta=1e-6)
        t = self.transform(burnin_con("peg", peg={"position/y": 3}))[0]
        self.assertAlmostEqual(t[5] - (-540.0), -135.0, delta=1e-6)
        t = self.transform(burnin_con("pegtarjeta", peg={"position/x": 3}))[0]                # con tarjeta sigue siendo 30 px por unidad (BI03)
        self.assertAlmostEqual(t[4], 90.0, delta=1e-6)

    def test_bi04_la_referencia_del_banco_ancla_izquierda_y_linea_base(self):
        # `Size 20`, alineacion izquierda, PEG con identidad y Z 0,004: ancla 576 -> 960 + 2 (576 - 960) = 192; linea base 756 -> 540 + 2 (756 - 540) = 972
        b = burnin_con("peg", peg={"position/z": 0.004}, burnin={"size": 20})
        t, n = self.transform(b)
        ink = [x for x in aplanar_ir(n) if "/linea" in x.get("id", "")][0]
        x0, y0, x1, y1 = caja_de_ruta_(ink["geometry"]["path"])
        self.assertAlmostEqual(t[0] * x0 + t[4], 192.0 + 2 * 0.05 * 0.855 * 20, delta=0.01)          # + el apoyo izquierdo del glifo de juguete
        self.assertAlmostEqual(t[3] * y1 + t[5], 972.0, delta=0.01)
        self.assertFalse(any("Z = " in a for a in self.avisos), self.avisos)                            # Z = 0,004 no cuenta

    def test_bi04_un_z_grande_del_peg_sigue_avisando(self):
        self.transform(burnin_con("peg", peg={"position/z": 3}))
        self.assertTrue(any("Z = 3" in a for a in self.avisos), self.avisos)

    # ----------------------------------------------------------------- BI05
    def tres_lineas(self, **extra):
        a = {"drawtimecode": True, "printinfo": "HHHH", "drawbackgroundbox": True, "backgroundcolor/red": 0, "backgroundcolor/green": 0, "backgroundcolor/blue": 0,
             "backgroundcolor/alpha": 160}
        a.update(extra)
        return burnin_con("pegtarjeta", burnin=a)

    def cajas_y_lineas(self, ir):
        formas = [n for n in aplanar_ir(raiz(ir)[0]) if n.get("type") == "shape"]
        (caja,) = [n for n in formas if n["id"].endswith("/caja")]
        cajas = [tuple(float(v) for v in re.findall(r"-?\d+\.\d+", sub)) for sub in caja["geometry"]["path"].split("Z") if sub.strip()]
        cajas = [(c[0], c[1], c[2], c[5]) for c in cajas]                       # (x0, y0, x1, y1) de cada rectangulo
        lineas = [caja_de_ruta_(n["geometry"]["path"]) for n in formas if "/linea" in n["id"]]
        return caja, cajas, lineas

    def test_bi05_una_caja_por_linea_con_el_ancho_de_su_tinta_y_el_paso_de_linea(self):
        caja, cajas, lineas = self.cajas_y_lineas(self.ir(self.tres_lineas(), R1920_))
        sp = 36.0
        self.assertEqual((len(cajas), len(lineas)), (3, 3))
        self.assertEqual(caja["fill"]["rule"], "nonzero")
        for (x0, y0, x1, y1), (tx0, ty0, tx1, ty1) in zip(cajas, lineas):
            self.assertAlmostEqual(x0, tx0 - 0.3 * sp, delta=0.01)              # izquierda: tinta - 0,3 Size'
            self.assertAlmostEqual(x1, tx1 + 0.4 * sp, delta=0.01)              # derecha: tinta + 0,4 Size'
            self.assertAlmostEqual(y1, ty1 + 0.4 * sp, delta=0.01)              # abajo: linea base + 0,4 Size'
        alturas = [c[3] - c[1] for c in cajas]
        for a in alturas[1:]:
            self.assertAlmostEqual(a, alturas[0], delta=1e-3)                   # todas del mismo alto
        for c0, c1 in zip(cajas, cajas[1:]):
            self.assertAlmostEqual(c1[1] - c0[1], 0.79 * sp, delta=0.01)        # la caja i+1 queda 0,79 Size' mas abajo
        self.assertGreater(cajas[0][3], cajas[1][1])                            # y se solapan
        self.assertGreater(cajas[1][2] - cajas[1][0], cajas[0][2] - cajas[0][0])       # el timecode es mas ancho que el numero de cuadro

    def test_bi05_con_centro_y_derecha_cada_caja_sigue_a_su_linea(self):
        for alin in ("Center", "Right"):
            _, cajas, lineas = self.cajas_y_lineas(self.ir(self.tres_lineas(alignment=alin), R1920_))
            for (x0, _, x1, _), (tx0, _, tx1, _) in zip(cajas, lineas):
                self.assertAlmostEqual(x0, tx0 - 0.3 * 36, delta=0.01, msg=alin)
                self.assertAlmostEqual(x1, tx1 + 0.4 * 36, delta=0.01, msg=alin)

    def test_bi05_la_union_escalona_y_el_solape_no_oscurece(self):
        if not U.HAY_EXE:
            self.skipTest("falta el binario pegcraft-render")
        import numpy as np
        from PIL import Image
        ir = self.ir(self.tres_lineas(), R1920_)
        _, cajas, _ = self.cajas_y_lineas(ir)
        ruta = self.dir / "bi05.json"
        ruta.write_text(json.dumps(ir), encoding="utf-8")
        png = self.dir / "bi05.png"
        r = subprocess.run([str(config.EXE), "scene-ir", str(ruta), "--out", str(png)], capture_output=True, text=True)
        self.assertEqual(r.returncode, 0, r.stderr)
        with Image.open(png) as im:
            a = np.asarray(im.convert("RGBA"), dtype=int)
        (a0, b0, c0, d0), (a1, b1, c1, d1) = cajas[0], cajas[1]
        # solape de las cajas 0 y 1 (filas entre el tope de la 1 y el fondo de la 0), en el margen izquierdo, a la izquierda de toda la tinta: un solo color
        y = int((b1 + d0) / 2)
        x = int(a0 + 2)
        self.assertEqual(tuple(a[y, x]), (0, 0, 0, 160))
        # fuera de la caja 0 (a la derecha), en una fila donde solo hay caja 0: transparente (si la caja fuera el rectangulo envolvente estaria pintada)
        ym = int((b0 + b1) / 2)
        xd = int(c0 + 3)
        self.assertLess(xd, c1 - 3)
        self.assertEqual(a[ym, xd, 3], 0)
        self.assertEqual(a[ym, int(c0 - 3), 3], 160)
        # donde solo hay la caja 1 (debajo de la caja 0): pintada; a la derecha de la caja 1 en filas de la caja 2: transparente
        yb = int((d0 + 2 + d1) / 2)
        self.assertGreater(yb, d0)
        self.assertEqual(a[yb, int(c1 - 3), 3], 160)


R1920_ = (1920, 1080)


def aplanar_ir(n):
    out = [n]
    for c in n.get("children", []):
        out += aplanar_ir(c)
    return out


def caja_de_ruta_(path):
    """`(x0, y0, x1, y1)` de los puntos de una ruta SVG con solo M, L, H, V, Q, C y Z absolutos."""
    from test_bake2_3c import caja_de_ruta
    return caja_de_ruta(path)


# ====================================================================================================== TX01: capa de texto
class TestTX01(Escena3d):
    def hornea_dos_dibujos(self, con_texto=True):
        import unittest.mock as mock
        self._n += 1
        b = B()
        b.read("R1")
        b.read("R2", **{"drawing/element": {"col": "Col_B"}})
        b.salida("R1", "R2")
        spec = b.spec()
        spec["elementos"].append({"id": 3, "nombre": "Dibujo_B", "carpeta": "Dibujo_B", "dibujos": ["1"]})
        spec["columnas"].append({"nombre": "Col_B", "tipo": 0, "elemento": 3, "secuencias": [{"cuadros": "1-999", "dibujo": "1"}]})
        ruta = U.escribir_escena(self.dir / ("tx%d" % self._n), spec, RES)
        d = ruta.parent / "elements" / "Dibujo_B"
        d.mkdir(parents=True, exist_ok=True)
        w.escribir_archivo(d / "Dibujo_B-1.tvg", U.dibujo_rectangulo())
        import sightread.tvg as stvg
        real = stvg.decodificar
        llamadas = []

        con_texto_ = con_texto

        def con_texto(datos):
            m = real(datos)
            n = [2, 3][len(llamadas) % 2]
            llamadas.append(n)
            m["avisos"] = list(m.get("avisos", [])) + ["capa de texto (TGND) omitida"] * n
            return m
        if not con_texto_:
            return hornear(ruta, 1, fondo="transparente"), llamadas
        with mock.patch.object(stvg, "decodificar", con_texto):
            return hornear(ruta, 1, fondo="transparente"), llamadas

    def test_tx01_un_solo_aviso_por_escena_con_la_cuenta_de_dibujos_y_capas(self):
        h, llamadas = self.hornea_dos_dibujos()
        self.assertEqual(sorted(llamadas), [2, 3])
        tx = [a for a in h.avisos if "TX01" in a]
        self.assertEqual(len(tx), 1, h.avisos)
        self.assertIn("2 dibujo(s) con 5 capa(s) de texto (TGND)", tx[0])
        self.assertFalse(any("capa de texto" in a and "TX01" not in a for a in h.avisos), h.avisos)
        self.assertFalse(any("GR07" in a and "texto" in a for a in h.avisos), h.avisos)

    def test_tx01_no_se_dibuja_nada_de_mas(self):
        h, _ = self.hornea_dos_dibujos()
        sin, _ = self.hornea_dos_dibujos(con_texto=False)
        self.assertEqual(h.scene_ir, sin.scene_ir)

    def test_tx01_sin_texto_no_hay_aviso(self):
        self._n += 1
        b = B()
        b.read("R")
        b.salida("R")
        h = hornear(U.escribir_escena(self.dir / "sin", b.spec(), RES), 1, fondo="transparente")
        self.assertFalse(any("TX01" in a for a in h.avisos), h.avisos)


if __name__ == "__main__":
    unittest.main()
