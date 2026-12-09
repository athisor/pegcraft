"""Horneador v2, Paso 3c: modos de mezcla, GLOW, desenfoques (GAUSSIANBLUR-PLUGIN, MATTE_BLUR, MATTE_RESIZE) y BurnIn.

Fixtures 100 % sinteticos (generador de `sightread/sintetico`: tarjetas, un dibujo rectangular de contorno y, para el BurnIn, una tipografia de
juguete creada aqui con `fontTools`, sin ninguna fuente real). Los valores esperados son los de la entrega de Harmony del paso 3c (las reglas
BM01-BM04, GL01-GL04, BL01-BL06, BI01-BI03 se citan en cada prueba) o formulas escritas aparte del codigo bajo prueba.

    python -m unittest discover -s tests -p "test_bake2_3c.py"      (un Python con numpy, Pillow y fontTools para el BurnIn)

Las que dibujan necesitan el binario `pegcraft-render` y se saltan sin el.
"""
import math
import os
import re
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import bake2_util as U  # noqa: E402
from test_bake2_3b import B, Base, RES  # noqa: E402,F401

from pegcraft.bake2 import efectos as F, texto as T  # noqa: E402

R1920 = (1920, 1080)
DST = (200, 100, 50, 255)
SRC = (100, 200, 150, 255)


def premul(rgba):
    r, g, b, a = (v / 255.0 for v in rgba)
    return (r * a, g * a, b * a, a)


def a_8bits(p):
    """Premultiplicado 0..1 -> straight 8 bits (como el PNG)."""
    a = p[3]
    if a <= 0:
        return (0, 0, 0, 0)
    return tuple(int(round(min(1.0, c / a) * 255)) for c in p[:3]) + (int(round(a * 255)),)


def mezcla(modo, s, d):
    """Formulas del contrato (§6 de scene-ir.md) sobre premultiplicados; `s` y `d` son rgba 0..255 sin premultiplicar."""
    (sr, sg, sb, sa), (dr, dg, db, da) = premul(s), premul(d)
    cs, cd = (sr, sg, sb), (dr, dg, db)
    if modo == "normal":
        co = [cs[i] + cd[i] * (1 - sa) for i in range(3)]
        ao = sa + da * (1 - sa)
    elif modo == "multiply":
        co = [cs[i] * (1 - da) + cd[i] * (1 - sa) + cs[i] * cd[i] for i in range(3)]
        ao = sa + da - sa * da
    elif modo == "screen":
        co = [cs[i] + cd[i] - cs[i] * cd[i] for i in range(3)]
        ao = sa + da - sa * da
    else:
        raise ValueError(modo)
    return a_8bits((*co, ao))


def aplanar(ir):
    def rec(nodos):
        for n in nodos:
            yield n
            yield from rec(n.get("children", []))
            for m in n.get("mattes", []):
                yield from rec([m["source"]])
    return list(rec(ir["layers"]))


def raiz(ir):
    """Nodos de la imagen: los hijos del composite `Top/K` de salida (`B.salida` siempre pone uno)."""
    k = ir["layers"][0]
    return k["children"] if k.get("id") == "Top/K" else ir["layers"]


def blur_de(ir, id_):
    """Sigma del desenfoque del nodo cuyo id contiene `id_` (0 si no lleva)."""
    for n in aplanar(ir):
        if id_ in str(n.get("id", "")) and n.get("type") == "group" and "blur" in n:
            return n["blur"]
    return 0.0


def con_blur(ir):
    return [n["blur"] for n in aplanar(ir) if "blur" in n]


def tarjetas(b, d=DST, s=SRC, **kw):
    b.card("D", d, **kw)
    b.card("S", s, **kw)


def glow(b, n, radio=0.0, color=None, ganancia=1.0, **extra):
    a = {"radius": radio, "colourGain": ganancia, "truckFactor": True, "multiplicative": False, "blurType": "RADIAL"}
    if color is not None:
        a.update({"color/red": color[0], "color/green": color[1], "color/blue": color[2], "color/alpha": color[3]})
    a.update(extra)
    return b.nodo("GLOW", n, **a)


def blend(b, n, modo, off=False, flash=None):
    a = {"blendMode": modo, "clampingMode": "ApplyClampingOnRbgChannels"}
    if flash:
        a["flashBlendMode"] = flash
    return b.nodo("BLEND_MODE_MODULE", n, off=off, **a)


def gauss(b, n, blurriness, **extra):
    a = {"blurriness": blurriness, "directional": False, "iterations": 1, "truckFactor": True}
    a.update(extra)
    return b.nodo("GAUSSIANBLUR-PLUGIN", n, **a)


def con_camara(b, z):
    b.nodo("CAMERA", "Camara_A", **{"offset/x": 0, "offset/y": 0, "offset/z": z, "pivot/x": 0, "pivot/y": 0, "angle": 0,
                                    "overrideSceneFov": False, "fov": 41.112, "nearPlane": 1, "farPlane": 1000})
    return b


class Base3c(Base):
    def spec_de(self, b, camara=False):
        s = b.spec()
        if camara:
            s["camara"] = "Camara_A"
        return s

    def ir(self, b, res=RES, relleno=False, camara=False, fondo="transparente"):
        from pegcraft.bake2 import hornear
        self._n += 1
        ruta = U.escribir_escena(self.dir / ("e%d" % self._n), self.spec_de(b, camara), res, con_dibujo=not relleno)
        h = hornear(ruta, 1, fondo=fondo)
        self.avisos = h.avisos
        return h.scene_ir

    def avisa(self, texto):
        return any(texto in a for a in self.avisos)


# ============================================================================================================ BM
def _bm(modo, d=DST, s=SRC, off=False, flash=None):
    b = B()
    tarjetas(b, d, s)
    blend(b, "M", modo, off=off, flash=flash)
    b.cable("S", "M")
    return b.salida("D", "M")


class TestBM(Base3c):
    # BM01: modos medidos con fuente y destino opacos (par a: destino (200,100,50), fuente (100,200,150)).
    def test_bm01_normal_multiplicar_pantalla_dividir(self):
        self.assertEqual(self.punto(_bm("eNORMAL_BLEND")), SRC)
        self.assertEqual(self.punto(_bm("eMULTIPLY_OVER")), (78, 78, 29, 255))
        self.assertEqual(self.punto(_bm("eSCREEN_OVER")), (222, 222, 171, 255))
        p = self.punto(_bm("eDIVIDE_OVER"))
        for got, esp in zip(p, (255, 128, 85, 255)):                  # min(Cd/Cs, 1): (200/100, 100/200, 50/150)
            self.assertAlmostEqual(got, esp, delta=1)

    def test_bm01_el_valor_del_xml_es_el_de_blendMode_no_el_de_flash(self):
        # BM04: con FLASH_BLEND_MODE = Multiplicar y BLEND_MODE = Normal el resultado es normal; al reves, multiplicar
        self.assertEqual(self.punto(_bm("eNORMAL_BLEND", flash="eMULTIPLY")), SRC)
        self.assertEqual(self.punto(_bm("eSCREEN_OVER", flash="eMULTIPLY")), (222, 222, 171, 255))
        self.assertEqual(self.punto(_bm("eMULTIPLY_OVER", flash="eSCREEN")), (78, 78, 29, 255))

    def test_bm01_un_modo_sin_equivalente_se_avisa_y_se_dibuja_normal(self):
        for modo in ("eLIGHTEN_OVER", "eLUNINOSITY_OVER", "eEXCLUSION_OVER"):
            self.assertEqual(self.punto(_bm(modo)), SRC, modo)
            self.assertTrue(self.avisa(modo), self.avisos)
        self.assertEqual(self.punto(_bm("eMULTIPLY")), (78, 78, 29, 255))        # BM05: sin atributo `version` (como en las escenas reales) multiplica

    def test_bm02_alfa_parcial_sigue_las_formulas_premultiplicadas(self):
        for ad, as_ in ((255, 128), (128, 255), (128, 128), (128, 64)):
            for modo, xml in (("normal", "eNORMAL_BLEND"), ("multiply", "eMULTIPLY_OVER"), ("screen", "eSCREEN_OVER")):
                d, s = DST[:3] + (ad,), SRC[:3] + (as_,)
                got = self.punto(_bm(xml, d, s))
                esp = mezcla(modo, s, d)
                for g, e in zip(got, esp):
                    self.assertAlmostEqual(g, e, delta=1, msg=f"{modo} Ad={ad} As={as_}: {got} vs {esp}")

    def test_bm02_destino_ausente_sale_normal(self):
        b = B()
        b.card("S")
        blend(b, "M", "eMULTIPLY_OVER")
        b.cable("S", "M")
        self.assertEqual(self.punto(b.salida("M")), ROJO_OPACO)

    def test_bm02_nodo_apagado_es_normal(self):
        self.assertEqual(self.punto(_bm("eMULTIPLY_OVER", off=True)), SRC)

    def test_bm02_en_cadena_manda_el_ultimo(self):
        b = B()
        tarjetas(b)
        blend(b, "M1", "eMULTIPLY_OVER")
        blend(b, "M2", "eSCREEN_OVER")
        b.cadena("S", "M1", "M2")
        self.assertEqual(self.punto(b.salida("D", "M2")), (222, 222, 171, 255))

    # BM03: contra que mezcla
    def test_bm03_mezcla_con_todo_lo_de_abajo_del_mismo_composite(self):
        a, bb, s = (200, 100, 50, 255), (30, 220, 120, 128), (100, 200, 150, 255)
        b = B()
        b.card("A", a)
        b.card("Bk", bb)
        b.card("S", s)
        blend(b, "M", "eMULTIPLY_OVER")
        b.cable("S", "M")
        got = self.punto(b.salida("A", "Bk", "M"))
        esp = mezcla("multiply", s, mezcla("normal", bb, a))
        for g, e in zip(got, esp):
            self.assertAlmostEqual(g, e, delta=1)

    def test_bm03_un_composite_anidado_aisla_el_bloque(self):
        a, bb, s = (200, 100, 50, 255), (30, 220, 120, 128), (100, 200, 150, 255)
        b = B()
        b.card("A", a)
        b.card("Bk", bb)
        b.card("S", s)
        blend(b, "M", "eMULTIPLY_OVER")
        b.cable("S", "M")
        b.nodo("COMPOSITE", "Kin")
        b.cable("Bk", "Kin", 0)
        b.cable("M", "Kin", 1)
        got = self.punto(b.salida("A", "Kin"))
        esp = mezcla("normal", mezcla("multiply", s, bb), a)
        plano = mezcla("multiply", s, mezcla("normal", bb, a))
        self.assertGreater(max(abs(x - y) for x, y in zip(esp, plano)), 20)       # el caso discrimina
        for g, e in zip(got, esp):
            self.assertAlmostEqual(g, e, delta=1)

    def test_bm03_a_igual_z_manda_el_puerto_y_la_z_va_primero(self):
        d, s = (200, 100, 50, 200), (100, 200, 150, 255)
        multiplica = mezcla("multiply", s, d)
        detras = mezcla("normal", d, s)
        for z_f, p_f, p_d, esperado in ((-11.0, 0, 1, multiplica),     # fuente con Z mayor (delante) aunque tenga el puerto menor
                                        (-12.0, 0, 1, detras),         # a igual Z la fuente en el puerto 0 queda detras
                                        (-12.0, 1, 0, multiplica)):    # a igual Z la fuente en el puerto 1 queda delante
            b = B()
            b.card("D", d)
            b.card("S", s, z=z_f)
            blend(b, "M", "eMULTIPLY_OVER")
            b.cable("S", "M")
            b.nodos.append({"tipo": "COMPOSITE", "nombre": "K", "attrs": {}})
            b.nodos.append({"tipo": "WRITE", "nombre": "W"})
            b.cable("M", "K", p_f)
            b.cable("D", "K", p_d)
            b.cable("K", "W")
            got = self.punto(b)
            for g, e in zip(got, esperado):
                self.assertAlmostEqual(g, e, delta=1, msg=f"z={z_f} puertos {p_f}/{p_d}: {got} vs {esperado}")

    def test_bm03_la_mezcla_no_ve_el_fondo_de_vista(self):
        # la salida de Harmony es transparente: el gris de `--bg gris` solo esta detras. Con el nodo de mezcla conectado directo al WRITE
        # (sin COMPOSITE que aisle) la fuente multiplicar sin destino sale normal, no multiplicada por el gris.
        if not U.HAY_EXE:
            self.skipTest("falta el binario pegcraft-render")
        import json
        import subprocess
        from pegcraft import config
        b = B()
        b.card("S")
        blend(b, "M", "eMULTIPLY_OVER")
        b.nodo("WRITE", "W")
        b.cadena("S", "M", "W")
        ir = self.ir(b, fondo="gris")
        self.assertEqual(ir["layers"][0]["type"], "group")
        self.assertEqual(ir["layers"][0]["id"], "imagen")
        ruta = self.dir / "gris.json"
        ruta.write_text(json.dumps(ir), encoding="utf-8")
        png = self.dir / "gris.png"
        subprocess.run([str(config.EXE), "scene-ir", str(ruta), "--out", str(png)], check=True, capture_output=True)
        self.assertEqual(U.pixel(png, 480, 270), ROJO_OPACO)


ROJO_OPACO = (255, 0, 0, 255)


# ============================================================================================================ GL
def _glow(color=None, ganancia=1.0, fuente=(30, 220, 120, 255), destino=None, **extra):
    b = B()
    b.card("S", fuente)
    glow(b, "G", color=color, ganancia=ganancia, **extra)
    b.cable("S", "G")
    if destino is None:
        return b.salida("G")
    b.card("D", destino)
    return b.salida("D", "G")


class TestGL(Base3c):
    def assertPx(self, b, esperado, tol=1, **kw):
        got = self.punto(b, **kw)
        for g, e in zip(got, esperado):
            self.assertAlmostEqual(g, e, delta=tol, msg=f"{got} vs {esperado}")

    def test_gl01_la_salida_es_solo_luz_y_no_depende_del_color_de_la_fuente(self):
        for fuente in ((30, 220, 120, 255), (0, 0, 255, 255), (0, 0, 0, 255)):
            self.assertPx(_glow((200, 100, 50, 255), fuente=fuente), (255, 128, 64, 200))
        self.assertPx(_glow((255, 0, 0, 255)), (255, 0, 0, 255))
        self.assertPx(_glow(None), (255, 255, 255, 100))              # COLOR por omision (100, 100, 100, 255)

    def test_gl01_alfa_del_color_ganancia_y_alfa_de_la_fuente(self):
        self.assertPx(_glow((200, 100, 50, 255)), (255, 128, 64, 200))
        self.assertEqual(self.punto(_glow((255, 255, 255, 128)))[3], 128)
        self.assertEqual(self.punto(_glow((255, 255, 255, 255), ganancia=0.5))[3], 128)
        self.assertPx(_glow((200, 100, 50, 255), ganancia=2.0), (255, 200, 100, 255))     # el canal rojo se recorta, el resto no
        self.assertEqual(self.punto(_glow((255, 255, 255, 255), fuente=(30, 220, 120, 128)))[3], 128)
        self.assertEqual(self.punto(_glow((255, 255, 255, 255), fuente=(30, 220, 120, 64)))[3], 64)
        self.assertEqual(self.punto(_glow((0, 0, 0, 255)))[3], 0)

    def test_gl03_se_suma_sobre_el_destino_translucido(self):
        # P = (200,100,50)/255; medido -> predicho: Co = min(Cd + P, 1), Ao = max(Ad, max Co)
        for dest, esp in (((80, 80, 80, 255), (255, 180, 130, 255)), ((80, 80, 80, 128), (255, 149, 96, 240)),
                          ((200, 150, 60, 64), (255, 140, 66, 250)), ((10, 10, 10, 128), (255, 131, 68, 205)),
                          ((120, 60, 30, 200), (255, 147, 74, 255))):
            self.assertPx(_glow((200, 100, 50, 255), destino=dest), esp, tol=2)
        # ganancia 0,5: P = (100, 50, 25)/255 sobre (80,80,80) alfa 128 -> (255, 164, 119, 140)
        self.assertPx(_glow((200, 100, 50, 255), ganancia=0.5, destino=(80, 80, 80, 128)), (255, 164, 119, 140), tol=2)

    def test_gl03_con_destino_vacio_la_salida_es_la_capa(self):
        self.assertPx(_glow((200, 100, 50, 255)), (255, 128, 64, 200))

    def test_gl04_multiplicativo_divide_lo_de_abajo(self):
        for color, g, dest, esp in (((200, 100, 50, 255), 2.0, (80, 80, 80, 255), (51, 102, 204, 255)),
                                    ((128, 128, 128, 255), 1.0, (80, 80, 80, 255), (159, 159, 159, 255)),
                                    ((200, 100, 50, 255), 1.0, (40, 120, 200, 255), (51, 255, 255, 255))):
            self.assertPx(_glow(color, g, destino=dest, multiplicative=True), esp, tol=1)

    def test_gl04_direccional_se_avisa(self):
        self.punto(_glow((200, 100, 50, 255), blurType="DIRECTIONAL"))
        self.assertTrue(self.avisa("GL04"), self.avisos)

    # GL02: RADIUS -> sigma (sobre el scene_ir: el sigma del matte copia de la fuente)
    def sigma_glow(self, radio, res=R1920, fuente="card", camara_z=None, truck=True, peg=None, escala=0.3):
        b = B()
        if camara_z is not None:
            con_camara(b, camara_z)
        if fuente == "card":
            b.card("S")
            if peg:
                b.peg("P", **peg)
                b.cable("P", "S")
        else:
            b.read("S", peg=b.peg("P", **peg) if peg else None, **{"scale/x": escala, "scale/y": escala})
        glow(b, "G", radio=radio, color=(255, 255, 255, 255), truckFactor=truck)
        b.cable("S", "G")
        ir = self.ir(b.salida("G"), res, camara=camara_z is not None)
        return blur_de(ir, "fuente(")

    def test_gl02_tabla_con_tarjeta(self):
        for r, esperado in ((1, 1.775), (2, 3.034), (4, 5.454), (8, 10.226), (12, 14.726), (16, 19.216)):
            self.assertAlmostEqual(self.sigma_glow(r), esperado, delta=1e-6)
        self.assertEqual(self.sigma_glow(0), 0.0)                       # RADIUS = 0 no desenfoca

    def test_gl02_a_960_el_radio_pesa_la_mitad(self):
        for r, esperado in ((2, 1.775 + 0.0), (4, 3.034), (8, 5.454), (16, 10.226)):
            self.assertAlmostEqual(self.sigma_glow(r, res=(960, 540)), esperado, delta=1e-6)

    def test_gl02_la_escala_del_dibujo_y_truck_factor(self):
        # READ de escala 0,3, R = 8: x = 2,4 (medido 3,587 con el dibujo; la interpolacion lineal de la tabla da 3,53)
        self.assertAlmostEqual(self.sigma_glow(8, fuente="read"), 3.587, delta=0.1)
        # bajo un PEG de escala 2: x = 4,8 (medido 6,439)
        self.assertAlmostEqual(self.sigma_glow(8, fuente="read", peg={"scale/x": 2, "scale/y": 2}), 6.439, delta=0.15)
        # READ de escala 1: x = 8 (medido 10,354)
        self.assertAlmostEqual(self.sigma_glow(8, fuente="read", escala=1.0), 10.354, delta=0.2)
        # TRUCK_FACTOR = N: S = 1 en los tres casos (medido 10,226)
        self.assertAlmostEqual(self.sigma_glow(8, fuente="read", truck=False), 10.226, delta=1e-6)
        self.assertAlmostEqual(self.sigma_glow(8, fuente="read", truck=False, peg={"scale/x": 2, "scale/y": 2}), 10.226, delta=1e-6)
        # camara z = 8 (zoom 1,5), READ 0,3: x = 3,6 (medido 4,994)
        self.assertAlmostEqual(self.sigma_glow(8, fuente="read", camara_z=8), 4.994, delta=0.15)
        # con tarjeta (S = 1) la camara no cuenta
        self.assertAlmostEqual(self.sigma_glow(8, camara_z=8), 10.226, delta=1e-6)

    def test_gl01_una_ganancia_mayor_que_uno_parte_la_luz_en_capas(self):
        b = _glow((200, 100, 50, 255), ganancia=2.0)
        ir = self.ir(b)
        luces = [n for n in raiz(ir) if n.get("blend") == "light"]
        self.assertEqual(len(luces), 2)                                  # ceil(1,57) capas iguales


# ============================================================================================================ BL
def _gauss_read(blurriness, escala=0.3, peg=None, truck=True, fuente="read", matte=None, invert=False, **extra):
    b = B()
    if fuente == "read":
        b.read("S", peg=b.peg("P", **peg) if peg else None, **{"scale/x": escala, "scale/y": escala})
    else:
        b.card("S")
        if peg:
            b.peg("P", **peg)
            b.cable("P", "S")
    gauss(b, "G", blurriness, truckFactor=truck, **extra)
    b.cable("S", "G")
    if matte is not None:
        b.card("M", (0, 0, 0, matte))
        b.cable("M", "G", 1)
        if invert:
            for n in b.nodos:
                if n["nombre"] == "G":
                    n["attrs"]["invertMattePort"] = True
    return b.salida("G")


class TestBL(Base3c):
    def sigma(self, b, res=R1920, camara=None):
        if camara is not None:
            con_camara(b, camara)
        ir = self.ir(b, res, camara=camara is not None)
        s = [n["blur"] for n in aplanar(ir) if n.get("id", "").endswith("/G") and "blur" in n or n.get("id") == "Top/G" and "blur" in n]
        return s[0] if s else 0.0

    def test_bl01_blurriness_a_sigma_cuantizado(self):
        # READ de escala 0,3, 1920: Blurriness -> k (tabla de la entrega) -> sigma = 0,9872 k (BL07 reemplaza el 0,985 de BL01; igual hasta k = 40)
        for blur, k in ((0.5, 0), (1, 0), (1.5, 1), (2, 1), (2.5, 2), (3.5, 2), (4, 3), (4.5, 3), (5, 4), (6, 4), (7, 5), (8, 6), (9, 7),
                        (10, 8), (11, 8), (12, 9), (14, 11), (16, 12), (18, 14), (20, 16)):
            self.assertAlmostEqual(self.sigma(_gauss_read(blur)), 0.9872 * k, places=9, msg=f"B={blur}")

    def test_bl01_a_960_y_truck_factor_n(self):
        for blur, k in ((2.5, 1), (5, 2), (8, 3), (10, 4), (14, 5), (16, 6), (18, 7), (20, 8)):              # = floor(0,4 B)
            self.assertAlmostEqual(self.sigma(_gauss_read(blur), res=(960, 540)), 0.9872 * k, places=9, msg=f"B={blur}")
        for blur, k in ((0.5, 1), (1, 2), (1.5, 4), (2, 5), (3, 8), (4, 10), (5, 13), (6, 16)):              # Truck_Factor = N: floor(2,7 B)
            self.assertAlmostEqual(self.sigma(_gauss_read(blur, truck=False)), 0.9872 * k, places=9, msg=f"B={blur}")

    def test_bl01_iteraciones_suman_varianzas(self):
        s1 = self.sigma(_gauss_read(4))
        self.assertAlmostEqual(self.sigma(_gauss_read(4, iterations=4)), s1 * 2, places=9)       # medido 5,709 frente a 5,85 (k = 3: sqrt(4) * 2,955)

    def test_bl01_direccional_ignora_blurriness_y_usa_horizontal_y_vertical(self):
        b = _gauss_read(10, directional=True, horizontal=4, vertical=4)
        self.assertAlmostEqual(self.sigma(b), 0.9872 * 3, places=9)           # Horizontal = Vertical = 4 -> k = 3
        # BL07: con Horizontal != Vertical ya no se omite el desenfoque ni se avisa: `blur` = sigma de H y `blur_v` = sigma de V (aditivo, scene_ir 1.x)
        ir = self.ir(_gauss_read(4, directional=True, horizontal=8, vertical=0), R1920)
        g = [n for n in aplanar(ir) if n.get("id", "").endswith("/G") and "blur" in n or n.get("id") == "Top/G" and "blur" in n][0]
        self.assertAlmostEqual(g["blur"], 0.9872 * 6, places=9)       # k_H = floor(2,7 * 8 * 0,3) = floor(6,48) = 6
        self.assertEqual(g["blur_v"], 0.0)
        self.assertFalse(self.avisa("Horizontal != Vertical"), self.avisos)

    def test_bl01_fuera_de_lo_medido_se_avisa(self):
        self.sigma(_gauss_read(20, truck=False))                              # k = 54: BL07 lo midio (hasta 100): sin aviso
        self.assertFalse(self.avisa("BL07"), self.avisos)
        self.sigma(_gauss_read(40, truck=False))                              # k = 108 > 100: se extrapola la ley, con aviso
        self.assertTrue(self.avisa("BL07: k = 108"), self.avisos)

    def test_bl02_la_escala_del_dibujo(self):
        # B = 4, READ 0,3: S = 0,3 -> k = 3; bajo PEG 2 -> 6; PEG (3, 1) -> media cuadratica sqrt(5) -> 7; (4, 1) -> 9; sin PEG, truck N -> 10
        for peg, k in ((None, 3), ({"scale/x": 2, "scale/y": 2}, 6), ({"scale/x": 3, "scale/y": 1}, 7), ({"scale/x": 1, "scale/y": 3}, 7),
                       ({"scale/x": 4, "scale/y": 1}, 9)):
            self.assertAlmostEqual(self.sigma(_gauss_read(4, peg=peg)), 0.9872 * k, places=9, msg=str(peg))
        self.assertAlmostEqual(self.sigma(_gauss_read(4, truck=False, peg={"scale/x": 2, "scale/y": 2})), 0.9872 * 10, places=9)
        # una tarjeta cuenta S = 1 aunque un PEG la escale: B = 4 -> k = 10
        self.assertAlmostEqual(self.sigma(_gauss_read(4, fuente="card", peg={"scale/x": 2, "scale/y": 2})), 0.9872 * 10, places=9)

    def test_bl02_el_zoom_de_camara(self):
        # B = 10, READ 0,3: z = 12 -> k = 8; z = 8 (zoom 1,5) -> 12; z = 18 (zoom 0,667) -> 5. Truck N: la camara no cuenta.
        for z, k in ((12, 8), (8, 12), (18, 5)):
            self.assertAlmostEqual(self.sigma(_gauss_read(10), camara=z), 0.9872 * k, places=9, msg=f"z={z}")
        self.assertAlmostEqual(self.sigma(_gauss_read(4, truck=False), camara=8), 0.9872 * 10, places=9)

    def test_bl02_la_escala_pasa_por_composite_blend_y_grupos(self):
        # READ 0,3 bajo PEG 2, B = 4: k = 6 por el desenfoque directo y tambien a traves de un composite y de un BLEND_MODE_MODULE
        b = B()
        b.read("S", peg=b.peg("P", **{"scale/x": 2, "scale/y": 2}), **{"scale/x": 0.3, "scale/y": 0.3})
        b.nodo("COMPOSITE", "Kin")
        b.cable("S", "Kin")
        blend(b, "M", "eNORMAL_BLEND")
        b.cable("Kin", "M")
        gauss(b, "G", 4)
        b.cable("M", "G")
        self.assertAlmostEqual(self.sigma(b.salida("G")), 0.9872 * 6, places=9)

    def test_bl03_matte_uniforme_escala_el_sigma(self):
        # tarjeta (S = 1), B = 8: k = 21 -> sigma_0 = 20,685; el matte de alfa m lo escala de forma continua; INVERT_MATTE_PORT usa 1 - m
        s0 = self.sigma(_gauss_read(8, fuente="card"))
        self.assertAlmostEqual(s0, 0.9872 * 21, places=9)
        self.assertAlmostEqual(self.sigma(_gauss_read(8, fuente="card", matte=255)), s0, places=9)
        self.assertAlmostEqual(self.sigma(_gauss_read(8, fuente="card", matte=128)), s0 * 128 / 255, places=9)
        self.assertAlmostEqual(self.sigma(_gauss_read(8, fuente="card", matte=64)), s0 * 64 / 255, places=9)
        self.assertEqual(self.sigma(_gauss_read(8, fuente="card", matte=255, invert=True)), 0.0)         # 1 - 1 = 0: sin desenfoque
        self.assertAlmostEqual(self.sigma(_gauss_read(8, fuente="card", matte=128, invert=True)), s0 * 127 / 255, places=9)

    def test_bl03_un_matte_con_forma_no_es_expresable_y_se_avisa(self):
        b = B()
        b.card("S")
        b.read("M")
        gauss(b, "G", 8)
        b.cable("S", "G")
        b.cable("M", "G", 1)
        self.assertAlmostEqual(self.sigma(b.salida("G")), 0.9872 * 21, places=9)         # se desenfoca sin matte
        self.assertTrue(self.avisa("BL03"), self.avisos)

    def test_bl_el_desenfoque_va_despues_del_matte_propio_de_la_entrada(self):
        # el READ lleva su matte (puerto 1); Harmony desenfoca la salida ya recortada: la capa recortada va DENTRO del grupo desenfocado
        b = B()
        b.card("S")
        b.card("M", (0, 0, 0, 128))
        b.cable("M", "S", 1)
        gauss(b, "G", 2)
        b.cable("S", "G")
        ir = self.ir(b.salida("G"))
        g = raiz(ir)[0]
        self.assertIn("blur", g)
        self.assertIn("mattes", g["children"][0])

    # BL05: MATTE_BLUR
    def test_bl05_matte_blur_usa_la_ley_del_glow(self):
        b = B()
        b.read("S")
        b.nodo("MATTE_BLUR", "MB", radius=8, truckFactor=True, colourGain=1)
        b.cable("S", "MB")
        ir = self.ir(b.salida("MB"), R1920)
        self.assertAlmostEqual(blur_de(ir, "fuente("), F.sigma_radio(8, 0.3, 1920), places=9)     # READ 0,3

    def test_bl05_como_matte_de_una_tarjeta(self):
        b = B()
        b.card("I")
        b.read("S")
        b.nodo("MATTE_BLUR", "MB", radius=8)
        b.cable("S", "MB")
        b.cable("MB", "I", 1)
        ir = self.ir(b.salida("I"), R1920)
        self.assertEqual(len(raiz(ir)[0]["mattes"]), 1)
        self.assertAlmostEqual(blur_de(ir, "fuente("), F.sigma_radio(8, 0.3, 1920), places=9)

    # BL06: MATTE_RESIZE
    def test_bl06_matte_resize_avisa_y_no_cambia_el_matte(self):
        b = B()
        b.card("I")
        b.read("S")
        b.nodo("MATTE_RESIZE", "MR", radius=4)
        b.cable("S", "MR")
        b.cable("MR", "I", 1)
        ir = self.ir(b.salida("I"))
        self.assertTrue(self.avisa("BL06"), self.avisos)
        self.assertEqual(len(raiz(ir)[0]["mattes"]), 1)
        self.assertEqual(con_blur(ir), [])


# ============================================================================================================ BI
def _fuente_de_juguete(ruta):
    """Tipografia sintetica de 1000 unidades por em: rectangulos con los avances de una tipografia sans conocida (H 722, W 944, i 222, digitos 556)."""
    from fontTools.fontBuilder import FontBuilder
    from fontTools.pens.ttGlyphPen import TTGlyphPen
    avances = {".notdef": 500, "space": 278, "H": 722, "W": 944, "i": 222, "colon": 278, "bar": 260, "percent": 889, "e": 556, "j": 222, "s": 500}
    cmap = {32: "space", ord("H"): "H", ord("W"): "W", ord("i"): "i", ord(":"): "colon", ord("|"): "bar", ord("%"): "percent", ord("e"): "e",
            ord("j"): "j", ord("s"): "s"}
    for d in "0123456789":
        avances["d" + d] = 556
        cmap[ord(d)] = "d" + d
    orden = list(avances)
    fb = FontBuilder(1000, isTTF=True)
    fb.setupGlyphOrder(orden)
    fb.setupCharacterMap(cmap)
    glifos = {}
    for n, av in avances.items():
        pen = TTGlyphPen(None)
        if n != "space":
            pen.moveTo((50, 0)), pen.lineTo((50, 716)), pen.lineTo((av - 50, 716)), pen.lineTo((av - 50, 0)), pen.closePath()
        glifos[n] = pen.glyph()
    fb.setupGlyf(glifos)
    fb.setupHorizontalMetrics({n: (av, 50) for n, av in avances.items()})
    fb.setupHorizontalHeader(ascent=900, descent=-200)
    fb.setupNameTable({"familyName": "Juguete", "styleName": "Regular"})
    fb.setupOS2(sTypoAscender=900, usWinAscent=900, usWinDescent=200)
    fb.setupPost()
    fb.save(str(ruta))


def _burnin(**kw):
    """Tarjeta -> BurnIn -> salida. `kw`: atributos del nodo y `peg` (atributos de un PEG sobre la tarjeta) o `read` (escala de un READ como fuente)."""
    b = B()
    peg = kw.pop("peg", None)
    read = kw.pop("read", None)
    fuente = "S"
    if read is not None:
        b.read("S", **{"scale/x": read, "scale/y": read})
    else:
        b.card("S")
    if peg:
        b.peg("P", **peg)
        b.cable("P", "S")
    a = {"drawframenumber": True, "drawtimecode": False, "printinfo": "", "size": 36, "frameoffset": 0, "alignment": "Left",
         "drawbackgroundbox": False, "font": "arial"}
    a.update({"textcolor/red": 255, "textcolor/green": 0, "textcolor/blue": 0, "textcolor/alpha": 255})
    a.update(kw)
    b.nodo("BurnIn", "BI", **a)
    b.cable(fuente, "BI")
    return b.salida("BI")


def caja_de_ruta(path):
    """(x0, y0, x1, y1) de los puntos de una ruta SVG absoluta (M L H V Q C Z; con curvas, el casco de los puntos de control)."""
    xs, ys = [], []
    x = y = 0.0
    n_args = {"M": 2, "L": 2, "H": 1, "V": 1, "Q": 4, "C": 6, "Z": 0}
    for cmd, args in re.findall(r"([MLHVQCZ])([^MLHVQCZ]*)", path):
        v = [float(t) for t in re.findall(r"-?\d+\.?\d*", args)]
        n = n_args[cmd]
        for i in range(0, max(len(v), 1) if n else 0, n or 1):
            c = v[i:i + n]
            if cmd == "H":
                x = c[0]
            elif cmd == "V":
                y = c[0]
            else:
                for j in range(0, n, 2):
                    x, y = c[j], c[j + 1]
                    xs.append(x), ys.append(y)
                continue
            xs.append(x), ys.append(y)
    return min(xs), min(ys), max(xs), max(ys)


class TestBI(Base3c):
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

    def formas(self, ir):
        out = [n for n in aplanar(ir) if n.get("type") == "shape" and "BI" in n.get("id", "")]
        return out

    def lineas(self, ir):
        """[(x0, y0, x1, y1)] de cada linea de texto (en px del lienzo, sin la matriz de la cadena), de arriba a abajo."""
        return [caja_de_ruta(n["geometry"]["path"]) for n in self.formas(ir) if n["id"].endswith(tuple("0123456789")) and "/linea" in n["id"]]

    def test_bi01_una_linea_con_el_ancla_izquierda_y_la_linea_base(self):
        ir = self.ir(_burnin(), R1920)
        (x0, y0, x1, y1), = self.lineas(ir)
        em = 0.855 * 36
        self.assertAlmostEqual(y1, 0.7 * 1080, delta=0.01)                       # la ultima linea cae en la linea base 0,7 H
        self.assertAlmostEqual(y0, 0.7 * 1080 - 0.716 * em, delta=0.01)          # alto de un digito de la fuente de juguete
        self.assertAlmostEqual(x0, 0.3 * 1920 + 0.05 * em, delta=0.01)           # empieza en 0,3 W (+ el apoyo izquierdo del glifo)

    def test_bi01_tres_lineas_paso_079_size_y_se_recoge_hacia_abajo(self):
        ir = self.ir(_burnin(drawtimecode=True, printinfo="HH"), R1920)
        ls = self.lineas(ir)
        self.assertEqual(len(ls), 3)
        pasos = [ls[2][3] - ls[1][3], ls[1][3] - ls[0][3]]
        for p in pasos:
            self.assertAlmostEqual(p, 0.79 * 36, delta=0.01)
        self.assertAlmostEqual(ls[2][3], 0.7 * 1080, delta=0.01)
        ir2 = self.ir(_burnin(printinfo="HH"), R1920)                              # sin el timecode: la ultima linea no se mueve
        ls2 = self.lineas(ir2)
        self.assertEqual(len(ls2), 2)
        self.assertAlmostEqual(ls2[1][3], 0.7 * 1080, delta=0.01)

    def test_bi01_numero_de_cuadro_mas_offset(self):
        ir = self.ir(_burnin(frameoffset=110), R1920)
        # "111" -> tres digitos de 556 unidades: ancho de tinta = 2 * 556 + (556 - 100) unidades
        (x0, _, x1, _), = self.lineas(ir)
        em = 0.855 * 36
        self.assertAlmostEqual(x1 - x0, (2 * 556 + 456) / 1000 * em, delta=0.01)

    def test_bi01_alineacion_centro_y_derecha(self):
        em = 0.855 * 36
        adv = 4 * 0.722 * em
        ir = self.ir(_burnin(drawframenumber=False, drawtimecode=False, printinfo="HHHH", alignment="Center"), R1920)
        (x0, _, x1, _), = self.lineas(ir)
        self.assertAlmostEqual((x0 + x1) / 2, 960, delta=0.01)                     # centrada en 0,5 W
        ir = self.ir(_burnin(drawframenumber=False, drawtimecode=False, printinfo="HHHH", alignment="Right"), R1920)
        (x0, _, x1, _), = self.lineas(ir)
        self.assertAlmostEqual(x1, 0.7 * 1920 - 0.05 * em, delta=0.01)             # termina en 0,7 W (menos el apoyo derecho)
        del adv

    def test_bi01_el_color_es_el_del_texto_con_su_alfa(self):
        ir = self.ir(_burnin(**{"textcolor/alpha": 128}), R1920)
        f = [n for n in self.formas(ir) if "/linea" in n["id"]][0]
        self.assertEqual(f["fill"]["paint"]["color"], "#ff000080")

    def test_bi01_la_salida_no_incluye_la_imagen_de_entrada(self):
        ir = self.ir(_burnin(), R1920)
        self.assertEqual([n["id"] for n in raiz(ir)], ["Top/BI"])
        self.assertEqual([n["type"] for n in raiz(ir)[0]["children"]], ["shape"])        # solo el texto: sin la tarjeta

    def test_bi02_caja_de_fondo(self):
        ir = self.ir(_burnin(drawtimecode=True, printinfo="HHHH", drawbackgroundbox=True,
                             **{"backgroundcolor/red": 0, "backgroundcolor/green": 0, "backgroundcolor/blue": 255, "backgroundcolor/alpha": 128}), R1920)
        caja = [n for n in self.formas(ir) if n["id"].endswith("/caja")][0]
        # BI05 (paso 5b): la caja es la UNION de una caja por linea (ruta con un rectangulo por linea); aqui se comprueba la envolvente, que es la de BI02
        cajas = [tuple(float(v) for v in re.findall(r"-?\d+\.\d+", sub)) for sub in caja["geometry"]["path"].split("Z") if sub.strip()]
        r = {"x": min(c[0] for c in cajas), "y": min(c[1] for c in cajas)}
        r["width"], r["height"] = max(c[2] for c in cajas) - r["x"], max(c[5] for c in cajas) - r["y"]
        self.assertEqual(caja["fill"]["paint"]["color"], "#0000ff80")
        ls = self.lineas(ir)
        ancha = max(ls, key=lambda t: t[2] - t[0])
        sp = 36.0
        self.assertAlmostEqual(r["x"], ancha[0] - 0.3 * sp, delta=0.01)
        self.assertAlmostEqual(r["x"] + r["width"], ancha[2] + 0.4 * sp, delta=0.01)
        self.assertAlmostEqual(r["y"] + r["height"], 0.7 * 1080 + 0.4 * sp, delta=0.01)
        self.assertAlmostEqual(r["y"], ls[0][1] - 0.44 * sp, delta=0.01)
        # la caja va antes del texto (debajo)
        ids = [n["id"] for n in raiz(ir)[0]["children"]]
        self.assertTrue(ids[0].endswith("/caja"), ids)

    def test_bi03_todo_es_proporcional_al_ancho(self):
        a = self.lineas(self.ir(_burnin(), R1920))[0]
        b = self.lineas(self.ir(_burnin(), (960, 540)))[0]
        for u, v in zip(a, b):
            self.assertAlmostEqual(u, 2 * v, delta=0.01)

    def test_bi03_la_camara_no_cuenta(self):
        a = self.lineas(self.ir(_burnin(), R1920))[0]
        ir = self.ir(con_camara(_burnin(), 8), R1920, camara=True)
        self.assertEqual(self.lineas(ir)[0], a)

    def test_bi03_posicion_despues_de_escalar_y_escala_por_eje(self):
        def transformacion(peg, read=None):
            ir = self.ir(_burnin(peg=peg, read=read), R1920)
            return raiz(ir)[0].get("transform")
        self.assertIsNone(transformacion(None))
        t = transformacion({"position/x": 3})
        self.assertAlmostEqual(t[4], 3 * 1920 / 64, delta=1e-6)                 # una unidad de position/x = W/64 px
        t = transformacion({"position/y": 3})
        self.assertAlmostEqual(t[5], -3 * 1080 / 48, delta=1e-6)                # una unidad de position/y = H/48 px (arriba positivo)
        t = transformacion({"scale/x": 2, "scale/y": 2})                       # escala respecto del centro del lienzo
        self.assertEqual((t[0], t[3]), (2, 2))
        self.assertAlmostEqual(t[4], 960 * (1 - 2), delta=1e-6)
        self.assertAlmostEqual(t[5], 540 * (1 - 2), delta=1e-6)
        t = transformacion({"scale/x": 2, "scale/y": 1, "position/x": 3})        # por eje: solo se ensancha; la posicion se suma despues
        self.assertEqual((t[0], t[3]), (2, 1))
        self.assertAlmostEqual(t[4], 960 * (1 - 2) + 90, delta=1e-6)
        t = transformacion({"rotation/anglez": 90})                              # BI03 (correccion, paso 4a): el PEG gira el bloque, ya no se ignora
        self.assertAlmostEqual(t[0], 0.0, delta=1e-9)                           # 90 grados antihorarios visibles, y hacia abajo: [[0, 1], [-1, 0]]
        self.assertAlmostEqual(t[1], -1.0, delta=1e-9)
        self.assertAlmostEqual(t[2], 1.0, delta=1e-9)
        self.assertAlmostEqual(t[3], 0.0, delta=1e-9)

    def test_bi03_con_un_read_el_texto_escala_dos_veces_la_escala_del_read(self):
        ir = self.ir(_burnin(read=1.0), R1920)
        self.assertAlmostEqual(raiz(ir)[0]["transform"][0], 2.0, delta=1e-9)         # READ 1,0 -> x1,98 medido
        ir = self.ir(_burnin(read=0.3), R1920)
        self.assertAlmostEqual(raiz(ir)[0]["transform"][0], 0.6, delta=1e-9)
        ir = self.ir(_burnin(read=0.3, peg={"scale/x": 2, "scale/y": 2}), R1920)
        self.assertAlmostEqual(raiz(ir)[0]["transform"][0], 1.2, delta=1e-9)

    def test_bi01_sin_la_fuente_se_avisa_y_no_hay_texto(self):
        os.environ.pop("PEGCRAFT_FUENTE", None)
        ir = self.ir(_burnin(font="InexistenteXYZ"), R1920)
        self.assertEqual(raiz(ir) if ir["layers"] else [], [])
        self.assertTrue(self.avisa("BI01"), self.avisos)

    def test_bi01_timecode_y_marcadores_de_printinfo(self):
        from pegcraft.bake2.texto import sustituir_info, timecode
        # BI06 corrige lo asumido en 3c: el timecode es el del numero ESCRITO (no de `n - 1`) y `%e`, `%j` valen `Digital` (no vacio)
        self.assertEqual(timecode(1, 24), "00:00:00:01")
        self.assertEqual(timecode(24 * 3661 + 5, 24), "01:01:01:05")
        self.assertEqual(sustituir_info("%e|%j|%s", "mi_escena"), "Digital|Digital|mi_escena")

    def test_bi01_con_arial_real_las_medidas_de_la_entrega(self):
        # solo si la maquina trae una tipografia metricamente compatible (no se empaqueta ninguna); sin ella se salta
        os.environ.pop("PEGCRAFT_FUENTE", None)
        if T.buscar_fuente("arial") is None:
            self.skipTest("no hay una tipografia Arial/Liberation Sans/Arimo en el sistema")
        # BI01: HHHH 84 px de tinta, WWWW 115 px a Size 36 (1920 de ancho)
        for texto, esp in (("HHHH", 84), ("WWWW", 115)):
            ir = self.ir(_burnin(drawframenumber=False, drawtimecode=False, printinfo=texto), R1920)
            (x0, _, x1, _), = [caja_de_ruta(n["geometry"]["path"]) for n in self.formas(ir) if "/linea" in n["id"]]
            self.assertAlmostEqual(x1 - x0, esp, delta=1.5, msg=texto)


if __name__ == "__main__":
    unittest.main()
