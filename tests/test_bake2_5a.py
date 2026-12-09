"""Horneador v2, Paso 5a: artes del dibujo, AutoPatch con arte de color, CUTTER con capas sueltas y `eMULTIPLY` de la version 1.

Reglas (entrega de Harmony del paso 5a, fixtures 100 % sinteticos): LS01b, AP01b, CU03, BM05. Cada prueba cita su regla. Los dibujos se escriben con
`tvg_minimo` (cuatro artes, un color por arte: underlay amarillo, colour rojo, line azul, overlay verde) y se miden en el render, contando pixeles de cada
color o comparando contra el render de cada pieza sola.

    python -m unittest discover -s tests -p "test_bake2_5a.py"      (con un Python que tenga numpy y Pillow)

Las que dibujan necesitan el binario `pegcraft-render` y se saltan sin el.
"""
import itertools
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import bake2_util as U  # noqa: E402
import test_bake2_3b as T3  # noqa: E402

import tvg_minimo as w  # noqa: E402

from pegcraft.bake2 import hornear  # noqa: E402

B, RES, CENTRO = T3.B, T3.RES, T3.CENTRO
ID = {"u": 0x0D00000000000021, "c": 0x0D00000000000022, "l": 0x0D00000000000023, "o": 0x0D00000000000024, "g": 0x0D00000000000025}
COLORES = {"U": (255, 255, 0), "C": (255, 0, 0), "L": (0, 0, 255), "O": (0, 255, 0)}
ARTE_DE = {"U": "underlay", "C": "colour", "L": "line", "O": "overlay"}


def _pal(alfas=(255, 255, 255, 255)):
    rgb = [COLORES[k] for k in "UCLO"]
    return [{"id": ID[k], "rgba": (*c, a), "nombre": k} for k, c, a in zip("ucl" + "o", rgb, alfas)]


def dib_separado():
    """Una arte en cada rectangulo, sin superponerse (d1 de la entrega): sirve para contar que artes llegan al render."""
    cu, _ = w.forma(w.rectangulo(-900, -300, -500, 300), relleno=ID["u"])
    cc, _ = w.forma(w.rectangulo(-300, -300, 100, 300), relleno=ID["c"])
    _, ll = w.forma(w.rectangulo(300, -300, 700, 300), linea=ID["l"], grosor=150.0)
    co, _ = w.forma(w.rectangulo(900, -300, 1300, 300), relleno=ID["o"])
    return {"paleta": _pal(), "artes": {"underlay": cu, "colour": cc, "line": ll, "overlay": co}}


def dib_apilado(alfas=(255, 255, 255, 255)):
    """Las cuatro artes en el MISMO sitio (el centro de la imagen cae dentro de todas): sirve para el apilado y FLATTEN."""
    cu, _ = w.forma(w.rectangulo(-600, -600, 600, 600), relleno=ID["u"])
    cc, _ = w.forma(w.rectangulo(-600, -600, 600, 600), relleno=ID["c"])
    _, ll = w.forma(w.rectangulo(-600, -600, 600, 600), linea=ID["l"], grosor=1400.0)
    co, _ = w.forma(w.rectangulo(-600, -600, 600, 600), relleno=ID["o"])
    return {"paleta": _pal(alfas), "artes": {"underlay": cu, "colour": cc, "line": ll, "overlay": co}}


def dib_apilado_medio():
    """Underlay opaco y colour, line y overlay de alfa .5 (d90 de FL01)."""
    return dib_apilado((255, 128, 128, 128))


def dib_parche(alfa_linea=255, con_overlay=False, con_linea=True, alfa_color=255):
    """Color rojo con una banda de linea que lo cruza por el borde (AP01b): el centro queda libre de linea, el borde no."""
    rojo = [{"id": ID["c"], "rgba": (255, 0, 0, alfa_color), "nombre": "c"}, {"id": ID["l"], "rgba": (0, 0, 255, alfa_linea), "nombre": "l"},
            {"id": ID["o"], "rgba": (0, 255, 0, 255), "nombre": "o"}]
    cc, _ = w.forma(w.rectangulo(-600, -600, 600, 600), relleno=ID["c"])
    _, ll = w.forma(w.rectangulo(-600, -600, 600, 600), linea=ID["l"], grosor=400.0)
    artes = {"colour": cc}
    if con_linea:
        artes["line"] = ll
    if con_overlay:
        co, _ = w.forma(w.rectangulo(-300, -300, 300, 300), relleno=ID["o"])
        artes["overlay"] = co
    return {"paleta": rojo, "artes": artes}


def dib_guia():
    """Guia de mascara: relleno verde (arte de color) y un marco azul (linea)."""
    cg, _ = w.forma(w.rectangulo(-500, -500, 500, 500), relleno=ID["o"])
    _, marco = w.forma(w.rectangulo(-500, -500, 500, 500), linea=ID["l"], grosor=60.0)
    return {"paleta": _pal(), "artes": {"colour": cg, "line": marco}}


def dib_rect_verde():
    cg, _ = w.forma(w.rectangulo(-600, -600, 600, 600), relleno=ID["o"])
    return {"paleta": _pal(), "artes": {"colour": cg}}


class Base5(T3.Base):
    """Como `Base` del 3b pero el dibujo de la escena lo da `dib` (una funcion que devuelve el dibujo de `tvg_minimo`)."""

    _dib = staticmethod(dib_separado)

    def ir(self, b, res=RES, relleno=False, dib=None):
        self._n += 1
        ruta = U.escribir_escena(self.dir / ("e%d" % self._n), b.spec(), res, con_dibujo=False)
        d = ruta.parent / "elements" / "Dibujo_A"
        d.mkdir(parents=True, exist_ok=True)
        w.escribir_archivo(d / "Dibujo_A-1.tvg", (dib or self._dib)())
        h = hornear(ruta, 1, fondo="transparente")
        self.avisos = h.avisos
        return h.scene_ir

    def rgba(self, b, res=RES, relleno=False, dib=None):
        self._dib = dib or dib_separado
        return super().rgba(b, res, relleno)

    def cuenta(self, b, dib=dib_separado, tol=8):
        """Pixeles de cada color de arte (U, C, L, O) con alfa > 200."""
        a = self.rgba(b, dib=dib)
        out = {}
        for k, (r, g, bl) in COLORES.items():
            m = (abs(a[:, :, 0] - r) < tol) & (abs(a[:, :, 1] - g) < tol) & (abs(a[:, :, 2] - bl) < tol) & (a[:, :, 3] > 200)
            out[k] = int(m.sum())
        return out

    def artes_en(self, b, dib=dib_separado):
        """`"CLOU"` en orden: las artes cuyo color aparece en el render de `b`."""
        c = self.cuenta(b, dib)
        return "".join(k for k in "CLOU" if c[k] > 100)

    def centro(self, b, dib=dib_apilado):
        a = self.rgba(b, dib=dib)
        return tuple(int(v) for v in a[CENTRO[1], CENTRO[0]])


def con(selector=None, read=None, **attrs):
    """READ `I` -> (un nodo `selector` con `attrs`) -> composite -> WRITE."""
    b = B()
    b.read("I", **(read or {}))
    if selector:
        b.nodo(selector, "S", **attrs)
        b.cable("I", "S")
        return b.salida("S")
    return b.salida("I")


def cadena(*tipos, read=None, **attrs):
    b = B()
    b.read("I", **(read or {}))
    previo = "I"
    for i, t in enumerate(tipos):
        n = "S%d" % i
        b.nodo(t, n, **attrs)
        b.cable(previo, n)
        previo = n
    return b.salida(previo)


FLAG_READ = {"U": "readUnderlay", "C": "readColorArt", "L": "readLineArt", "O": "readOverlay"}
FLAG_LS = {"U": "readUnderlay", "C": "readColourArt", "L": "readLineArt", "O": "readOverlay"}
SELECTOR = {"C": "COLOR_ART", "L": "LINE_ART", "O": "OVERLAY", "U": "UNDERLAY"}


# ============================================================================================================ LS01b
class TestLS01b(Base5):
    def test_el_read_dibuja_las_cuatro_artes_y_cada_bandera_en_n_quita_solo_esa(self):
        # rd_def, rdN_*, rdY_all, rdN_all
        self.assertEqual(self.artes_en(con()), "CLOU")
        for k in "CLOU":
            with self.subTest(quita=k):
                self.assertEqual(self.artes_en(con(read={FLAG_READ[k]: False})), "".join(x for x in "CLOU" if x != k))
        self.assertEqual(self.artes_en(con(read={f: True for f in FLAG_READ.values()})), "CLOU")
        self.assertEqual(self.artes_en(con(read={f: False for f in FLAG_READ.values()})), "")

    def test_cada_selector_emite_solo_su_arte(self):
        # sel_L, sel_C, sel_O, sel_U
        for k in "CLOU":
            with self.subTest(selector=SELECTOR[k]):
                self.assertEqual(self.artes_en(con(SELECTOR[k])), k)

    def test_el_arte_de_color_nunca_pasa_por_un_line_art(self):
        # regla: "el arte de color de un dibujo nunca pasa por un LINE_ART": un dibujo de solo color da vacio
        self.assertEqual(self.artes_en(con("LINE_ART"), dib_rect_verde), "")
        self.assertGreater(self.cuenta(con("COLOR_ART"), dib_rect_verde)["O"], 100)

    def test_cadenas_de_selectores_y_banderas(self):
        # ch_LC, ch_CL, ch_OU: dos selectores distintos = vacio; ch_LL: el mismo dos veces pasa
        self.assertEqual(self.artes_en(cadena("LINE_ART", "COLOR_ART")), "")
        self.assertEqual(self.artes_en(cadena("COLOR_ART", "LINE_ART")), "")
        self.assertEqual(self.artes_en(cadena("OVERLAY", "UNDERLAY")), "")
        self.assertEqual(self.artes_en(cadena("LINE_ART", "LINE_ART")), "L")
        # ch_rdNC_selC, ch_rdNL_selL: bandera del READ en N y luego el selector de esa arte = vacio
        self.assertEqual(self.artes_en(cadena("COLOR_ART", read={FLAG_READ["C"]: False})), "")
        self.assertEqual(self.artes_en(cadena("LINE_ART", read={FLAG_READ["L"]: False})), "")
        # ch_C_LS y ch_LS_C: el LAYER_SELECTOR con las cuatro en Y no devuelve lo que el selector quito (en los dos ordenes)
        todas = {f: True for f in FLAG_LS.values()}
        b = B()
        b.read("I")
        b.nodo("COLOR_ART", "S")
        b.nodo("LAYER_SELECTOR", "L", **todas)
        b.cadena("I", "S", "L")
        self.assertEqual(self.artes_en(b.salida("L")), "C")
        b = B()
        b.read("I")
        b.nodo("LAYER_SELECTOR", "L", **todas)
        b.nodo("COLOR_ART", "S")
        b.cadena("I", "L", "S")
        self.assertEqual(self.artes_en(b.salida("S")), "C")

    def test_layer_selector_por_omision_es_color_y_linea(self):
        # ls_def
        self.assertEqual(self.artes_en(con("LAYER_SELECTOR")), "CL")

    def test_layer_selector_las_16_combinaciones_emiten_exactamente_las_artes_en_y(self):
        # ls_CLOU ... ls_xxxx
        for bits in itertools.product((True, False), repeat=4):
            marcadas = "".join(k for k, v in zip("CLOU", bits) if v)
            attrs = {FLAG_LS[k]: v for k, v in zip("CLOU", bits)}
            with self.subTest(marcadas=marcadas):
                self.assertEqual(self.artes_en(con("LAYER_SELECTOR", **attrs)), marcadas)

    def test_el_read_apila_underlay_colour_line_overlay(self):
        # st_*: con las artes en el mismo rectangulo se ve la de mas arriba de las que estan en Y
        colores = {"U": COLORES["U"], "C": COLORES["C"], "L": COLORES["L"], "O": COLORES["O"]}
        for bits in itertools.product((True, False), repeat=4):
            if not any(bits):
                continue
            activas = "".join(k for k, v in zip("UCLO", bits) if v)
            arriba = activas[-1]
            with self.subTest(activas=activas):
                p = self.centro(con(read={FLAG_READ[k]: v for k, v in zip("UCLO", bits)}))
                self.assertEqual(p, (*colores[arriba], 255))

    def test_los_selectores_filtran_tras_un_composite_bitmap_o_passthrough_y_tras_un_cutter(self):
        # SEL02 (sc_bit, sc2_bit, sc3_bit, sc_pass, ..., sc_cut)
        for modo in ("compositeBitmap", "compositePassthrough"):
            for sel, esperado in (("LINE_ART", "L"), ("OVERLAY", "O"), ("COLOR_ART", "C")):
                with self.subTest(modo=modo, selector=sel):
                    b = B()
                    b.read("I")
                    b.read("J")
                    b.nodo("COMPOSITE", "G", compositeMode=modo)
                    b.nodo(sel, "S")
                    b.cable("I", "G", 0)
                    b.cable("J", "G", 1)
                    b.cable("G", "S")
                    self.assertEqual(self.artes_en(b.salida("S")), esperado)
        b = B()                                     # sc_cut: READ -> CUTTER(matte lejano) -> LINE_ART
        b.read("I")
        b.read("M", **{"offset/x": 30.0})
        b.nodo("CUTTER", "C")
        b.nodo("LINE_ART", "S")
        b.cable("I", "C", 0)
        b.cable("M", "C", 1)
        b.cable("C", "S")
        self.assertEqual(self.artes_en(b.salida("S")), "L")
        b = B()                                     # sc_cut_ctl: el mismo CUTTER sin selector deja las cuatro
        b.read("I")
        b.read("M", **{"offset/x": 30.0})
        b.nodo("CUTTER", "C")
        b.cable("I", "C", 0)
        b.cable("M", "C", 1)
        self.assertEqual(self.artes_en(b.salida("C")), "CLOU")

    def test_el_selector_apagado_no_filtra(self):
        b = B()
        b.read("I")
        b.nodo("LINE_ART", "S", off=True)
        b.cable("I", "S")
        self.assertEqual(self.artes_en(b.salida("S")), "CLOU")

    # ---------------------------------------------------------------- FLATTEN (FL01)
    def _centro_con(self, selector, flatten, **attrs):
        b = B()
        b.read("I")
        b.nodo(selector, "S", flatten=flatten, **attrs)
        b.cable("I", "S")
        return self.centro(b.salida("S"), dib_apilado_medio)

    def test_flatten_n_no_cambia_nada_y_flatten_y_multiplica_por_la_transparencia_de_las_artes_superiores(self):
        # f90_COL_100_N/Y, LIN, OVE, UND (alfa del READ 100 %): 128 -> 32 (line y overlay encima), 128 -> 64 (overlay), 128 -> 128, 255 -> 32 (tres encima)
        esperado = {"COLOR_ART": ((255, 0, 0, 128), 32), "LINE_ART": ((0, 0, 255, 128), 64), "OVERLAY": ((0, 255, 0, 128), 128),
                    "UNDERLAY": ((255, 255, 0, 255), 32)}
        for sel, (sin, con_flatten) in esperado.items():
            with self.subTest(selector=sel):
                n = self._centro_con(sel, False)
                y = self._centro_con(sel, True)
                self.assertEqual(n[:3], sin[:3])
                self.assertAlmostEqual(n[3], sin[3], delta=1)
                self.assertEqual(y[:3], sin[:3])
                self.assertAlmostEqual(y[3], con_flatten, delta=1)

    def test_flatten_con_el_layer_selector_por_omision(self):
        # f90_LS_def_100_N/Y: colour + line se ven (85,0,170,192); con FLATTEN = Y el overlay NO seleccionado las multiplica: 192 -> 95
        n = self._centro_con("LAYER_SELECTOR", False)
        y = self._centro_con("LAYER_SELECTOR", True)
        self.assertEqual(n[:3], (85, 0, 170))
        self.assertAlmostEqual(n[3], 192, delta=1)
        for got, esp in zip(y[:3], (85, 0, 170)):
            self.assertAlmostEqual(got, esp, delta=3)              # color recto desde un premultiplicado de 8 bits con alfa 95
        self.assertAlmostEqual(y[3], 95, delta=1.5)

    def test_flatten_con_las_cuatro_seleccionadas_no_cambia_nada(self):
        # "Con las cuatro seleccionadas no cambia nada"
        todas = {f: True for f in FLAG_LS.values()}
        self.assertEqual(self._centro_con("LAYER_SELECTOR", False, **todas), self._centro_con("LAYER_SELECTOR", True, **todas))

    def test_flatten_con_artes_en_posiciones_distintas_no_cambia_nada(self):
        # "Con artes en posiciones distintas tampoco": nada de arriba cubre al arte elegido
        b = B()
        b.read("I")
        b.nodo("COLOR_ART", "S", flatten=True)
        b.cable("I", "S")
        flat = self.rgba(b.salida("S"), dib=dib_separado)
        b = B()
        b.read("I")
        b.nodo("COLOR_ART", "S")
        b.cable("I", "S")
        self.assertEqual(int(abs(flat - self.rgba(b.salida("S"), dib=dib_separado)).max()), 0)

    def test_flatten_en_el_ir_es_un_matte_outside_de_cada_arte_no_elegida(self):
        b = B()
        b.read("I")
        b.nodo("COLOR_ART", "S", flatten=True)
        b.cable("I", "S")
        self._dib = dib_apilado_medio
        ir = self.ir(b.salida("S"))
        envueltos = [n for n in T3.nodos(ir) if n.get("mattes")]
        self.assertEqual(len(envueltos), 1)
        self.assertEqual([m["mode"] for m in envueltos[0]["mattes"]], ["outside"] * 2)          # line y overlay encima del color
        self.assertFalse(any(a.startswith("LS01") and "FLATTEN" in a for a in self.avisos), self.avisos)


# ============================================================================================================ AP01b
def _ap():
    b = B()
    b.read("I")
    b.nodo("AutoPatchModule", "A")
    b.cable("I", "A")
    return b.salida("A")


class TestAP01b(Base5):
    def _solo(self, selector, dib):
        return self.rgba(con(selector), dib=dib)

    def test_alfa_es_el_del_color_por_uno_menos_el_de_la_linea_pixel_a_pixel(self):
        # AP02 / AP03 / AP04: color_salida = color; alfa = alfa_color * (1 - alfa_linea)
        for alfa_l in (255, 128):
            dib = lambda a=alfa_l: dib_parche(alfa_linea=a)      # noqa: E731
            with self.subTest(alfa_linea=alfa_l):
                ap = self.rgba(_ap(), dib=dib)
                color = self._solo("COLOR_ART", dib)
                linea = self._solo("LINE_ART", dib)
                esperado = color[:, :, 3] * (1 - linea[:, :, 3] / 255.0)
                self.assertLessEqual(float(abs(ap[:, :, 3] - esperado).max()), 1.5)
                self.assertGreater(int((ap[:, :, 3] < color[:, :, 3] - 100).sum()), 100)         # la banda de linea si descuenta
                self.assertEqual(tuple(ap[CENTRO[1], CENTRO[0]]), (255, 0, 0, 255))              # fuera de la linea es el color
                self.assertTrue(((ap[:, :, 3] == 0) | (ap[:, :, 0] == 255)).all())               # el color nunca cambia

    def test_valores_de_la_entrega(self):
        # 81: linea opaca sobre el color = 0 en esa zona; 82: linea alfa .5 = 127; 85: color alfa .5 mas linea opaca = 0 (color alfa .5 solo = 128)
        opaca = self.rgba(_ap(), dib=lambda: dib_parche(alfa_linea=255))
        linea = self._solo("LINE_ART", lambda: dib_parche(alfa_linea=255))
        zona = linea[:, :, 3] == 255
        self.assertGreater(int(zona.sum()), 100)
        self.assertEqual(int(opaca[zona][:, 3].max()), 0)
        media = self.rgba(_ap(), dib=lambda: dib_parche(alfa_linea=128))
        zona = (self._solo("LINE_ART", lambda: dib_parche(alfa_linea=128))[:, :, 3] == 128) & (self._solo("COLOR_ART", dib_parche)[:, :, 3] == 255)
        self.assertGreater(int(zona.sum()), 100)
        self.assertTrue((abs(media[zona][:, 3] - 127) <= 1).all())
        medio = self.rgba(_ap(), dib=lambda: dib_parche(alfa_color=128, con_linea=False))
        self.assertEqual(int(medio[CENTRO[1], CENTRO[0], 3]), 128)                                # d8: el color alfa .5 se mantiene
        mixto = self.rgba(_ap(), dib=lambda: dib_parche(alfa_color=128, alfa_linea=255))
        self.assertEqual(int(mixto[zona][:, 3].max()), 0)                                         # 85

    def test_sin_linea_encima_es_identico_a_color_art(self):
        # AP02 e1: donde no hay linea el AutoPatch es el COLOR_ART (diferencia 0)
        dib = lambda: dib_parche(con_linea=False)      # noqa: E731
        self.assertEqual(int(abs(self.rgba(_ap(), dib=dib) - self._solo("COLOR_ART", dib)).max()), 0)

    def test_overlay_y_underlay_no_cuentan(self):
        # AP04 83, 84, 86: el overlay encima del color no lo descuenta; = COLOR_ART
        dib = lambda: dib_parche(con_linea=False, con_overlay=True)      # noqa: E731
        self.assertEqual(int(abs(self.rgba(_ap(), dib=dib) - self._solo("COLOR_ART", dib)).max()), 0)

    def test_sin_arte_de_color_o_con_solo_linea_es_vacio(self):
        # AP01 / AP02 e2
        b = B()
        b.read("I")
        b.nodo("LINE_ART", "L")
        b.nodo("AutoPatchModule", "A")
        b.cadena("I", "L", "A")
        self.assertEqual(int(self.rgba(b.salida("A"), dib=dib_parche)[:, :, 3].max()), 0)

    def test_la_salida_de_un_autopatch_ya_no_es_un_dibujo(self):
        # AutoPatch -> AutoPatch = vacio; COLOR_ART -> AutoPatch y AutoPatch -> COLOR_ART = arte de color; LINE_ART <-> AutoPatch = vacio
        dib = dib_parche
        solo_color = self._solo("COLOR_ART", dib)
        dos = B()
        dos.read("I")
        dos.nodo("AutoPatchModule", "A")
        dos.nodo("AutoPatchModule", "A2")
        dos.cadena("I", "A", "A2")
        self.assertEqual(int(self.rgba(dos.salida("A2"), dib=dib)[:, :, 3].max()), 0)
        for orden in (("COLOR_ART", "AutoPatchModule"), ("AutoPatchModule", "COLOR_ART")):
            with self.subTest(orden=orden):
                b = B()
                b.read("I")
                for i, t in enumerate(orden):
                    b.nodo(t, "N%d" % i)
                b.cadena("I", "N0", "N1")
                self.assertEqual(int(abs(self.rgba(b.salida("N1"), dib=dib) - solo_color).max()), 0)
        for orden in (("LINE_ART", "AutoPatchModule"), ("AutoPatchModule", "LINE_ART")):
            with self.subTest(orden=orden):
                b = B()
                b.read("I")
                for i, t in enumerate(orden):
                    b.nodo(t, "N%d" % i)
                b.cadena("I", "N0", "N1")
                self.assertEqual(int(self.rgba(b.salida("N1"), dib=dib)[:, :, 3].max()), 0)

    def test_apagado_pasa_y_se_dibuja_como_color(self):
        b = B()
        b.read("I")
        b.nodo("AutoPatchModule", "A", off=True)
        b.cable("I", "A")
        self.assertEqual(int(abs(self.rgba(b.salida("A"), dib=dib_parche) - self.rgba(con(), dib=dib_parche)).max()), 0)

    def test_el_ir_lleva_el_matte_outside_de_la_linea_y_no_avisa(self):
        self._dib = dib_parche
        ir = self.ir(_ap())
        con_matte = [n for n in T3.nodos(ir) if n.get("mattes")]
        self.assertEqual(len(con_matte), 1)
        self.assertEqual([m["mode"] for m in con_matte[0]["mattes"]], ["outside"])
        self.assertFalse(any(a.startswith("AP01") for a in self.avisos), self.avisos)


# ============================================================================================================ guias de mascara
class TestGuiasDeMascara(Base5):
    """La topologia del diagnostico: el verde de la guia (arte de color) no debe verse nunca."""

    def _verde(self, b):
        return self.cuenta(b, dib_guia)["O"]

    def test_read_con_color_y_linea_a_line_art_a_un_composite_no_muestra_el_color(self):
        # k1: composite[imagen, LINE_ART(guia)] = la imagen sola (aqui, el marco azul si, el relleno verde no)
        b = B()
        b.card("Fondo", (255, 0, 0, 255), z=-1.0)
        b.read("G")
        b.nodo("LINE_ART", "S")
        b.cable("G", "S")
        b.salida("Fondo", "S")
        c = self.cuenta(b, dib_guia)
        self.assertEqual(c["O"], 0)
        self.assertGreater(c["L"], 20)

    def test_read_a_color_art_a_matte_de_un_cutter_no_se_dibuja(self):
        # k6/t: la guia solo recorta; su verde nunca llega al composite
        b = B()
        b.card("Fondo", (255, 0, 0, 255))
        b.read("G")
        b.nodo("COLOR_ART", "S")
        b.nodo("CUTTER", "C")
        b.cable("G", "S")
        b.cable("Fondo", "C", 0)
        b.cable("S", "C", 1)
        a = self.rgba(b.salida("C"), dib=dib_guia)
        self.assertEqual(self._verde(b), 0)
        self.assertEqual(tuple(a[CENTRO[1], CENTRO[0]]), (0, 0, 0, 0))               # el cutter quito el color bajo el matte
        self.assertEqual(tuple(a[5, 5]), (255, 0, 0, 255))

    def test_control_el_read_entero_a_un_composite_si_muestra_el_verde(self):
        # k2-k5: el verde solo aparece si el READ (o COLOR_ART, LS por omision) llega a un composite
        b = B()
        b.read("G")
        self.assertGreater(self._verde(b.salida("G")), 100)
        b = B()
        b.read("G")
        b.nodo("COLOR_ART", "S")
        b.cable("G", "S")
        self.assertGreater(self._verde(b.salida("S")), 100)


# ============================================================================================================ CU03
A50, B50, M50 = (255, 0, 0, 128), (0, 255, 0, 128), (0, 0, 0, 128)


def _cutter_de(modo, a=A50, b_=B50, m=M50, inverted=False, **extra):
    """composite[A (puerto 0), B (puerto 1)] -> CUTTER, matte M. Las tres son tarjetas (cubren todo el lienzo)."""
    b = B()
    b.card("A", a, z=0.0)
    b.card("B", b_, z=0.0)
    b.card("M", m)
    b.nodo("COMPOSITE", "G", compositeMode=modo)
    b.nodo("CUTTER", "C", **({"inverted": True} if inverted else {}))
    b.cable("A", "G", 0)
    b.cable("B", "G", 1)
    b.cable("G", "C", 0)
    b.cable("M", "C", 1)
    return b.salida("C", **extra)


class TestCU03(Base5):
    def test_composite_bitmap_corta_el_grupo_ya_aplanado(self):
        # v1a: alfa .5 en A y B, matte alfa .5: (aA + aB(1-aA)) * (1-m) = 95, color (85,170,0)
        p = self.punto(_cutter_de("compositeBitmap"))
        self.assertAlmostEqual(p[3], 95, delta=1)
        for got, esp in zip(p[:3], (85, 170, 0)):
            self.assertAlmostEqual(got, esp, delta=3)             # el color recto sale de un premultiplicado de 8 bits con alfa 95

    def test_composite_passthrough_corta_cada_capa_por_separado(self):
        # v2a: capas a' = a(1-m) = .25 y luego una sobre otra: alfa 112, color (109,146,0)
        p = self.punto(_cutter_de("compositePassthrough"))
        self.assertAlmostEqual(p[3], 112, delta=1)
        for got, esp in zip(p[:3], (109, 146, 0)):
            self.assertAlmostEqual(got, esp, delta=3)

    def test_capas_opacas_y_matte_binario_dan_lo_mismo_en_los_dos_modos(self):
        # u1 = u2
        for modo in ("compositeBitmap", "compositePassthrough"):
            with self.subTest(modo=modo):
                self.assertEqual(self.punto(_cutter_de(modo, (255, 0, 0, 255), (0, 255, 0, 255), (0, 0, 0, 255))), (0, 0, 0, 0))
                self.assertEqual(self.punto(_cutter_de(modo, (255, 0, 0, 255), (0, 255, 0, 255), (0, 0, 0, 255), inverted=True)), (0, 255, 0, 255))

    def test_el_ir_corta_cada_capa_de_un_passthrough_y_el_grupo_de_un_bitmap(self):
        pas = self.ir(_cutter_de("compositePassthrough"))
        self.assertEqual(len(T3.con_mattes(pas)), 2)
        bit = self.ir(_cutter_de("compositeBitmap"))
        self.assertEqual(len(T3.con_mattes(bit)), 1)
        self.assertFalse(any(a.startswith("CU01: el CUTTER") for a in self.avisos), self.avisos)

    def _z(self, modo_grupo, modo_exterior):
        """grupo[A z0, B z.2] -> CUTTER; C externa z .1 (tarjeta). B es un rectangulo (READ) para que A se vea fuera de el; M recorta a un lado."""
        b = B()
        b.card("A", ROJO, z=0.0)
        b.read("B", **{"offset/z": 0.2})
        b.card("C", AZUL, z=0.1)
        b.read("M", **{"offset/x": 2.0})                 # 2 campos = 60 px a la derecha de B: su rectangulo no toca el de B
        b.nodo("COMPOSITE", "G", compositeMode=modo_grupo)
        b.nodo("CUTTER", "X")
        b.cable("A", "G", 0)
        b.cable("B", "G", 1)
        b.cable("G", "X", 0)
        b.cable("M", "X", 1)
        a = self.rgba(b.salida("C", "X", compositeMode=modo_exterior), dib=dib_rect_verde)
        return {"B": tuple(a[CENTRO[1], CENTRO[0], :3]), "M": tuple(a[CENTRO[1], CENTRO[0] + 70, :3]), "fuera": tuple(a[10, 10, :3])}

    def test_z_con_passthrough_cada_capa_conserva_su_z(self):
        # z1, z2: C (z .1) queda entre A (z 0) y B (z .2): B se ve sobre C, C sobre A
        for exterior in ("compositeBitmap", "compositePassthrough"):
            with self.subTest(exterior=exterior):
                r = self._z("compositePassthrough", exterior)
                self.assertEqual(r["B"], (0, 255, 0))
                self.assertEqual(r["fuera"], (0, 0, 255))
                self.assertEqual(r["M"], (0, 0, 255))

    def test_z_con_bitmap_el_grupo_entero_queda_en_la_z_de_output_z(self):
        # z3: con grupo bitmap el grupo queda en z .2 y C detras de A y B
        r = self._z("compositeBitmap", "compositeBitmap")
        self.assertEqual(r["B"], (0, 255, 0))
        self.assertEqual(r["fuera"], (255, 0, 0))
        self.assertEqual(r["M"], (0, 0, 255))

    def test_una_capa_sola_conserva_su_z(self):
        # z5, z6: A sola con z 0 queda detras de C (z .1); con z .2 queda delante
        for za, esperado in ((0.0, (0, 0, 255)), (0.2, (255, 0, 0))):
            with self.subTest(z=za):
                b = B()
                b.card("A", ROJO, z=za)
                b.card("C", AZUL, z=0.1)
                b.card("M", (0, 0, 0, 255))
                b.nodo("CUTTER", "X", inverted=True)
                b.cable("A", "X", 0)
                b.cable("M", "X", 1)
                self.assertEqual(self.punto(b.salida("C", "X"))[:3], esperado)

    def test_matte_de_dos_capas_es_la_union_de_sus_alfas(self):
        # m1, m2: cortes sucesivos (1-m1)(1-m2): con m = .5 cada uno, alfa .25 de la imagen opaca = 63; igual en bitmap y passthrough
        for modo in ("compositeBitmap", "compositePassthrough"):
            with self.subTest(modo=modo):
                b = B()
                b.card("I", ROJO)
                b.card("M1", M50)
                b.card("M2", M50)
                b.nodo("COMPOSITE", "G", compositeMode=modo)
                b.nodo("CUTTER", "C")
                b.cable("M1", "G", 0)
                b.cable("M2", "G", 1)
                b.cable("I", "C", 0)
                b.cable("G", "C", 1)
                self.assertAlfa(b.salida("C"), 255 * (1 - M50[3] / 255) ** 2, tol=1.5)


ROJO, AZUL = T3.ROJO, T3.AZUL


# ============================================================================================================ BM05
def _blend_v1(valor, version=None, alfa=255, fuente=(100, 200, 150)):
    b = B()
    b.card("D", (200, 100, 50, 255))
    b.card("S", (*fuente, alfa))
    attrs = {"blendMode": valor} if version is None else {"blendMode": {"val": valor, "version": version}}
    b.nodo("BLEND_MODE_MODULE", "M", **attrs)
    b.cable("S", "M")
    return b.salida("D", "M")


class TestBM05(Base5):
    TOL = 0.4

    def _cerca(self, p, esperado):
        for got, esp in zip(p[:3], esperado):
            self.assertAlmostEqual(got, esp, delta=1)

    def test_emultiply_sin_version_multiplica_incluso_con_alfa_parcial(self):
        # v1_eMULTIPLY_a/h/s: (78,78,29); alfa .5 -> (139,89,40); fuente oscura (40,40,40) -> (31,16,8)
        self._cerca(self.punto(_blend_v1("eMULTIPLY")), (78, 78, 29))
        self._cerca(self.punto(_blend_v1("eMULTIPLY", alfa=128)), (139, 89, 40))
        self._cerca(self.punto(_blend_v1("eMULTIPLY", fuente=(40, 40, 40))), (31, 16, 8))

    def test_emultiply_con_version_1_multiplica(self):
        self._cerca(self.punto(_blend_v1("eMULTIPLY", version=1)), (78, 78, 29))

    def test_emultiply_con_version_2_es_normal(self):
        # v2_eMULTIPLY_a y la trampa `<blendMode val="eMULTIPLY" version="2"/>`: normal; el valido en v2 es eMULTIPLY_OVER
        self.assertEqual(self.punto(_blend_v1("eMULTIPLY", version=2)), (100, 200, 150, 255))
        self._cerca(self.punto(_blend_v1("eMULTIPLY_OVER", version=2)), (78, 78, 29))

    def test_sin_atributo_blendmode_es_normal(self):
        b = B()
        b.card("D", (200, 100, 50, 255))
        b.card("S", (100, 200, 150, 255))
        b.nodo("BLEND_MODE_MODULE", "M")
        b.cable("S", "M")
        self.assertEqual(self.punto(b.salida("D", "M")), (100, 200, 150, 255))

    def test_la_version_1_tambien_conoce_normal_pantalla_y_eMULTIPLY_OVER(self):
        self.assertEqual(self.punto(_blend_v1("eNORMAL_BLEND")), (100, 200, 150, 255))
        self._cerca(self.punto(_blend_v1("eSCREEN")), (222, 222, 171))
        self._cerca(self.punto(_blend_v1("eMULTIPLY_OVER")), (78, 78, 29))

    def test_flash_blend_mode_no_cuenta(self):
        # v1_flash_mul_a: flashBlendMode eMULTIPLY con blendMode eNORMAL_BLEND = normal
        b = B()
        b.card("D", (200, 100, 50, 255))
        b.card("S", (100, 200, 150, 255))
        b.nodo("BLEND_MODE_MODULE", "M", blendMode="eNORMAL_BLEND", flashBlendMode="eMULTIPLY")
        b.cable("S", "M")
        self.assertEqual(self.punto(b.salida("D", "M")), (100, 200, 150, 255))

    def test_el_ir_marca_multiply_y_no_avisa_con_eMULTIPLY_v1(self):
        ir = self.ir(_blend_v1("eMULTIPLY"), dib=dib_rect_verde)
        self.assertTrue(any(n.get("blend") == "multiply" for n in T3.nodos(ir)))
        self.assertFalse(any(a.startswith("BM01") for a in self.avisos), self.avisos)


if __name__ == "__main__":
    unittest.main()
