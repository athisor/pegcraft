"""Horneador v2, Paso 3b: mattes de imagen, CUTTER, AutoPatchModule, LAYER_SELECTOR, VISIBILITY, nodos apagados y precedencia.

Fixtures 100 % sinteticos (generador de `sightread/sintetico`; tarjetas de color y un dibujo rectangular de contorno). Los valores esperados
son los de la entrega de Harmony del paso 3b (alfa y color en puntos, o el producto de los renders de cada pieza sola, que es como se midio);
cada prueba cita la regla: M01-M04, CU01-CU02, AP01, LS01-LS02, V01-V02, P01 (las reglas del paso 5a, LS01b, AP01b, CU03 y BM05, en test_bake2_5a.py).

    python -m unittest discover -s tests -p "test_bake2_3b.py"      (con un Python que tenga numpy y Pillow)

Las que dibujan necesitan el binario `pegcraft-render` y se saltan sin el.
"""
import json
import random
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import bake2_util as U  # noqa: E402

import tvg_minimo as w  # noqa: E402

from pegcraft import config  # noqa: E402
from pegcraft.bake2 import hornear  # noqa: E402

RES = (960, 540)
CENTRO = (480, 270)            # un pixel dentro de una tarjeta (plano infinito) y en el interior hueco del rectangulo de contorno
COLUMNA = {"nombre": "Col_Dibujo", "tipo": 0, "elemento": 2, "secuencias": [{"cuadros": "1-999", "dibujo": "1"}]}
ELEMENTO = {"id": 2, "nombre": "Dibujo_A", "carpeta": "Dibujo_A", "dibujos": ["1"]}
ROJO, AZUL = (255, 0, 0, 255), (0, 0, 255, 255)
A128 = 128 / 255            # alfa de la tarjeta de matte medida en Harmony


def nodos(ir):
    """Nodos de un scene_ir en orden de pintado, bajando por los grupos (sin entrar en las fuentes de matte)."""
    def rec(lista):
        for n in lista:
            yield n
            yield from rec(n.get("children", []))
    return list(rec(ir["layers"]))


def con_mattes(ir):
    return [n for n in nodos(ir) if "mattes" in n]


class B:
    """Constructor de escenas: nodos y cables con nombres cortos; `salida` cierra con un COMPOSITE y un WRITE."""

    def __init__(self):
        self.nodos, self.enlaces = [], []

    def card(self, n, rgba=ROJO, z=-12.0, off=False):
        r, g, b, a = rgba
        self.nodos.append({"tipo": "COLOR_CARD", "nombre": n, "apagado": off, "attrs": {
            "depth": 0, "offsetZ": {"val": z, "defaultValue": -12}, "color/red": r, "color/green": g, "color/blue": b, "color/alpha": a,
            "color/preferredUi": "separate"}})
        return n

    def read(self, n, off=False, peg=None, **attrs):
        a = {"drawing/element": {"col": "Col_Dibujo"}, "scale/x": 0.3, "scale/y": 0.3, **attrs}
        self.nodos.append({"tipo": "READ", "nombre": n, "apagado": off, "attrs": a})
        if peg:
            self.cable(peg, n)
        return n

    def peg(self, n, **attrs):
        self.nodos.append({"tipo": "PEG", "nombre": n, "attrs": attrs})
        return n

    def nodo(self, tipo, n, off=False, **attrs):
        d = {"tipo": tipo, "nombre": n, "apagado": off}
        if attrs:
            d["attrs"] = attrs
        self.nodos.append(d)
        return n

    def cable(self, origen, destino, puerto=0):
        self.enlaces.append({"origen": origen, "destino": destino, "puerto_destino": puerto})

    def cadena(self, *nombres):
        for a, b in zip(nombres, nombres[1:]):
            self.cable(a, b)
        return nombres[-1]

    def salida(self, *entradas, **kw):
        """`salida("A")` o `salida("A", "B")` (puertos 0, 1, ...); `kw`: atributos del COMPOSITE."""
        self.nodos.append({"tipo": "COMPOSITE", "nombre": "K", "attrs": kw})
        self.nodos.append({"tipo": "WRITE", "nombre": "W"})
        for i, n in enumerate(entradas):
            self.cable(n, "K", i)
        self.cable("K", "W")
        return self

    def spec(self):
        return {"nombre": "r3b", "fotogramas": 1, "elementos": [ELEMENTO], "columnas": [COLUMNA], "nodos": self.nodos, "enlaces": self.enlaces}


def dibujo_con_relleno():
    """Dibujo de dos artes (color y linea) para AutoPatchModule y filtros de arte."""
    idr, idt = 0x0D00000000000011, 0x0D00000000000012
    c, lin = w.forma(w.rectangulo(-900, -600, 900, 600), relleno=idr, linea=idt, grosor=5.0)
    return {"paleta": [{"id": idr, "rgba": (200, 30, 30, 255), "nombre": "relleno"}, {"id": idt, "rgba": (20, 20, 20, 255), "nombre": "tinta"}],
            "artes": {"colour": c, "line": lin}}


class Base(unittest.TestCase):
    def setUp(self):
        self._t = tempfile.TemporaryDirectory()
        self.dir = Path(self._t.name)
        self.addCleanup(self._t.cleanup)
        self._n = 0

    def ir(self, b, res=RES, relleno=False):
        """Hornea la escena de `b` y devuelve el `scene_ir`; deja los avisos en `self.avisos`."""
        self._n += 1
        ruta = U.escribir_escena(self.dir / ("e%d" % self._n), b.spec(), res, con_dibujo=not relleno)
        if relleno:
            d = ruta.parent / "elements" / "Dibujo_A"
            d.mkdir(parents=True, exist_ok=True)
            w.escribir_archivo(d / "Dibujo_A-1.tvg", dibujo_con_relleno())
        h = hornear(ruta, 1, fondo="transparente")
        self.avisos = h.avisos
        return h.scene_ir

    def rgba(self, b, res=RES, relleno=False):
        """Renderiza la escena de `b` y devuelve un arreglo (alto, ancho, 4) de enteros 0..255, alfa straight."""
        if not U.HAY_EXE:
            self.skipTest("falta el binario pegcraft-render")
        import numpy as np
        from PIL import Image
        ir = self.ir(b, res, relleno)
        ruta = self.dir / ("ir%d.json" % self._n)
        ruta.write_text(json.dumps(ir), encoding="utf-8")
        png = self.dir / ("o%d.png" % self._n)
        r = subprocess.run([str(config.EXE), "scene-ir", str(ruta), "--out", str(png)], capture_output=True, text=True)
        self.assertEqual(r.returncode, 0, r.stderr)
        with Image.open(png) as im:
            return np.asarray(im.convert("RGBA"), dtype=int)

    def punto(self, b, **kw):
        a = self.rgba(b, **kw)
        return tuple(int(v) for v in a[a.shape[0] // 2, a.shape[1] // 2])

    def alfa_suma(self, b, **kw):
        return float(self.rgba(b, **kw)[:, :, 3].sum())

    def assertAlfa(self, b, esperado, tol=1, **kw):
        """Alfa del pixel central de la escena de `b` = `esperado` (0..255) dentro de `tol`."""
        got = self.punto(b, **kw)[3]
        self.assertAlmostEqual(got, esperado, delta=tol, msg=f"alfa {got}, esperado {esperado}")

    def assertProducto(self, real, *factores, tol=1):
        """El alfa de `real` (arreglo RGBA) es, pixel a pixel, el producto de los alfas de `factores` (arreglos RGBA de cada pieza sola) / 255^(n-1)."""
        import numpy as np
        pred = np.ones(real.shape[:2])
        for f in factores:
            pred = pred * (f[:, :, 3] / 255.0)
        pred = pred * 255.0
        err = np.abs(real[:, :, 3] - pred).max()
        self.assertLessEqual(err, tol, f"error maximo de alfa {err:.2f} > {tol}")


def _imagen_con_matte(modo_invert=False, fuente="matte", **kw):
    """Tarjeta roja `I` con una fuente de matte en su puerto 1 (tarjeta negra de alfa 128 `M`)."""
    b = B()
    b.card("I", **kw.pop("imagen", {}))
    if fuente == "matte":
        b.card("M", (0, 0, 0, 128))
    if modo_invert:
        b.nodos[0]["attrs"]["invertMattePort"] = True
    b.cable("M", "I", 1)
    return b.salida("I")


class TestM01(Base):
    # M01: puerto 1 de READ / COLOR_CARD. Medido: `Ai*m` (inside); INVERT_MATTE_PORT = Y: `Ai*(1-m)`; el color es el de la imagen.
    def test_inside_por_omision_y_color_intacto(self):
        self.assertEqual(self.punto(_imagen_con_matte()), (255, 0, 0, 128))

    def test_invert_matte_port_es_outside(self):
        self.assertEqual(self.punto(_imagen_con_matte(modo_invert=True)), (255, 0, 0, 127))

    def test_solo_cuenta_el_alfa_de_la_fuente(self):
        # a128 / a128w: una tarjeta blanca y otra negra de alfa 128 dan lo mismo.
        b = B()
        b.card("I")
        b.card("M", (255, 255, 255, 128))
        b.cable("M", "I", 1)
        self.assertEqual(self.punto(b.salida("I")), (255, 0, 0, 128))

    def test_alfa_de_imagen_y_matte_se_multiplican(self):
        # cA128: imagen de alfa 128 con matte de alfa 128 -> 64 (255 * 128/255 * 128/255 = 64,25).
        self.assertAlfa(_imagen_con_matte(imagen={"rgba": (255, 0, 0, 128)}), 64.25)

    def test_matte_de_contorno_reproduce_su_alfa(self):
        # `in` / `inv` con una fuente READ de contorno: alfa = alfa del matte (inside) y 255 - alfa (INVERT), pixel a pixel.
        def escena(invert):
            b = B()
            b.card("I")
            b.read("M")
            if invert:
                b.nodos[0]["attrs"]["invertMattePort"] = True
            b.cable("M", "I", 1)
            return b.salida("I")
        solo = B()
        solo.read("M")
        m = self.rgba(solo.salida("M"))
        self.assertGreater(m[:, :, 3].sum(), 100)
        self.assertProducto(self.rgba(escena(False)), m)
        inv = self.rgba(escena(True))
        import numpy as np
        self.assertLessEqual(np.abs(inv[:, :, 3] - (255 - m[:, :, 3])).max(), 1)

    def test_opacity_de_la_fuente_escala_su_alfa_no_hay_color(self):
        # El matte puede venir de una tarjeta de alfa parcial de cualquier color; la imagen conserva su color.
        b = B()
        b.card("I", (10, 200, 30, 255))
        b.card("M", (255, 0, 255, 51))
        b.cable("M", "I", 1)
        self.assertEqual(self.punto(b.salida("I")), (10, 200, 30, 51))

    def test_ir_matte_con_modo_y_fuente(self):
        ir = self.ir(_imagen_con_matte())
        capa = con_mattes(ir)[0]
        self.assertEqual(capa["mattes"][0]["mode"], "inside")
        self.assertEqual(capa["mattes"][0]["source"]["type"], "group")
        self.assertEqual(con_mattes(self.ir(_imagen_con_matte(modo_invert=True)))[0]["mattes"][0]["mode"], "outside")

    def test_puerto_0_no_recorta(self):
        # p0: un READ enlazado en el puerto 0 (el del padre) no recorta nada.
        b = B()
        b.card("I")
        b.read("M")
        b.cable("M", "I", 0)
        self.assertEqual(self.punto(b.salida("I")), (255, 0, 0, 255))


class TestM02(Base):
    # M02: la fuente es un nodo completo con su propia cadena; mattes anidados; INVERT recursivo; el PEG comun mueve imagen y matte.
    def _imagen_movida(self):
        b = B()
        b.peg("Pi", **{"position/x": 0.4, "position/separate": True})
        b.read("I", peg="Pi")
        b.read("M")
        b.cable("M", "I", 1)
        return b.salida("I")

    def test_la_fuente_no_sigue_a_la_imagen(self):
        # r_idx: imagen con PEG (dx) y matte sin PEG = interseccion de la imagen movida con el matte fijo (producto de los renders por separado).
        b = B()
        b.peg("P", **{"position/x": 0.4, "position/separate": True})
        b.read("I", peg="P")
        sola_i = self.rgba(b.salida("I"))
        b = B()
        b.read("M")
        sola_m = self.rgba(b.salida("M"))
        real = self.rgba(self._imagen_movida())
        self.assertProducto(real, sola_i, sola_m)
        self.assertLess(real[:, :, 3].sum(), 0.5 * sola_i[:, :, 3].sum())       # si el matte siguiera a la imagen quedaria toda (425 de 425)

    def test_peg_comun_mueve_imagen_y_matte(self):
        # gr_pg: un PEG por encima de los dos los mueve a los dos: el resultado es el de la escena sin PEG, trasladado.
        import numpy as np

        def escena(con_peg):
            b = B()
            if con_peg:
                b.peg("P", **{"position/x": 0.4, "position/separate": True})
            b.read("I", peg="P" if con_peg else None)
            b.read("M", peg="P" if con_peg else None)
            b.cable("M", "I", 1)
            return b.salida("I")
        quieta, movida = self.rgba(escena(False)), self.rgba(escena(True))
        self.assertGreater(quieta[:, :, 3].sum(), 100)
        self.assertAlmostEqual(movida[:, :, 3].sum(), quieta[:, :, 3].sum(), delta=0.02 * quieta[:, :, 3].sum())
        cx = lambda a: (a[:, :, 3].sum(0) * np.arange(a.shape[1])).sum() / a[:, :, 3].sum()      # noqa: E731
        self.assertAlmostEqual(cx(movida) - cx(quieta), 0.4 * 960 / 32.0, delta=1.0)          # 0,4 campos a 960/32 = 30 px por campo en x

    def test_matte_anidado(self):
        # n2: la fuente tiene su propio matte -> m_total = m_fuente * m_propio = (128/255)^2 -> alfa 64,25.
        b = B()
        b.card("I")
        b.card("M", (0, 0, 0, 128))
        b.card("N", (0, 0, 0, 128))
        b.cable("N", "M", 1)
        b.cable("M", "I", 1)
        self.assertAlfa(b.salida("I"), 255 * A128 * A128)
        ir = self.ir(b)
        self.assertEqual(len(con_mattes(ir)[0]["mattes"][0]["source"]["children"][0]["mattes"]), 1)      # el anidado es un matte de scene-ir

    def test_invert_recursivo(self):
        # n3: imagen INVERT con fuente INVERT (matte alfa 128): alfa = Ai*(1 - Am*(1 - 128/255)) = 128.
        b = B()
        b.card("I")
        b.card("M")
        b.card("N", (0, 0, 0, 128))
        b.nodos[0]["attrs"]["invertMattePort"] = True
        b.nodos[1]["attrs"]["invertMattePort"] = True
        b.cable("N", "M", 1)
        b.cable("M", "I", 1)
        self.assertAlfa(b.salida("I"), 255 * (1 - 1.0 * (1 - A128)))

    def test_la_z_de_la_fuente_no_decide_el_apilado(self):
        # mz01: la salida de un nodo con matte propio tiene la Z de la imagen. Imagen roja delante (z 0,5) de una tarjeta azul en z 0 sea cual sea la Z del matte.
        for zm in (-0.5, 0.0, 0.5):
            for zi, delante in ((0.5, True), (-0.5, False)):
                with self.subTest(z_matte=zm, z_imagen=zi):
                    b = B()
                    b.card("A", AZUL, z=0.0)
                    b.card("I", ROJO, z=zi)
                    b.card("M", (0, 0, 0, 255), z=zm)
                    b.cable("M", "I", 1)
                    b.salida("A", "I")
                    self.assertEqual(self.punto(b)[:3], (255, 0, 0) if delante else (0, 0, 255))


class TestM03(Base):
    # M03: matte VACIO (alfa 0) frente a matte AUSENTE (apagado, VISIBILITY soft-off, sin conectar): ausente = imagen intacta.
    def _con_fuente(self, preparar, invert=False, cutter=None):
        """Imagen roja con la fuente que arma `preparar(b)` (devuelve su ultimo nodo) en el puerto 1, o en un CUTTER si `cutter` es dict de atributos."""
        b = B()
        b.card("I")
        fuente = preparar(b)
        if cutter is None:
            if invert:
                b.nodos[0]["attrs"]["invertMattePort"] = True
            b.cable(fuente, "I", 1)
            return b.salida("I")
        b.nodo("CUTTER", "C", **cutter)
        b.cable("I", "C", 0)
        b.cable(fuente, "C", 1)
        return b.salida("C")

    def _ausente(self, preparar):
        for invert in (False, True):
            with self.subTest(modo="outside" if invert else "inside"):
                self.assertAlfa(self._con_fuente(preparar, invert=invert), 255)
        for cutter in ({}, {"inverted": True}):
            with self.subTest(cutter=cutter):
                self.assertAlfa(self._con_fuente(preparar, cutter=cutter), 255)

    def _vacio(self, preparar):
        # vacio (m = 0): inside borra, outside deja pasar; CUTTER normal deja pasar, INVERTED borra.
        self.assertAlfa(self._con_fuente(preparar), 0)
        self.assertAlfa(self._con_fuente(preparar, invert=True), 255)
        self.assertAlfa(self._con_fuente(preparar, cutter={}), 255)
        self.assertAlfa(self._con_fuente(preparar, cutter={"inverted": True}), 0)

    def test_fuente_apagada_es_ausente(self):
        self._ausente(lambda b: b.read("M", off=True))
        self._ausente(lambda b: b.card("M", (0, 0, 0, 128), off=True))

    def test_visibility_soft_off_en_la_ruta_del_matte_es_ausente(self):
        def preparar(b):
            b.card("M", (0, 0, 0, 255))
            b.nodo("VISIBILITY", "V", softRender=False)
            return b.cadena("M", "V")
        self._ausente(preparar)

    def test_sin_matte_conectado_no_cambia_nada(self):
        b = B()
        b.card("I")
        b.nodos[0]["attrs"]["invertMattePort"] = True
        self.assertAlfa(b.salida("I"), 255)
        b = B()
        b.card("I")
        b.nodo("CUTTER", "C", inverted=True)
        b.cable("I", "C")
        self.assertAlfa(b.salida("C"), 255)

    def test_arte_filtrada_es_vacio(self):
        self._vacio(lambda b: b.read("M", readLineArt=False))

    def test_layer_selector_sin_arte_es_vacio(self):
        def preparar(b):
            b.read("M")
            b.nodo("LAYER_SELECTOR", "L", readLineArt=False, readColourArt=False)
            return b.cadena("M", "L")
        self._vacio(preparar)

    def test_tarjeta_fuera_de_profundidad_es_vacio(self):
        self._vacio(lambda b: b.card("M", (0, 0, 0, 255), z=-1500.0))

    def test_autopatch_sin_arte_de_color_es_vacio(self):
        def preparar(b):
            b.read("M")
            b.nodo("AutoPatchModule", "A")
            return b.cadena("M", "A")
        self._vacio(preparar)

    def test_ir_distingue_vacio_de_ausente(self):
        vacio = self.ir(self._con_fuente(lambda b: b.read("M", readLineArt=False)))
        self.assertEqual(con_mattes(vacio)[0]["mattes"][0]["source"]["children"], [])         # vacio = grupo sin hijos
        ausente = self.ir(self._con_fuente(lambda b: b.read("M", off=True)))
        self.assertEqual(con_mattes(ausente), [])                                              # ausente = no se emite la entrada


class TestM04(Base):
    def test_apply_matte_to_color_no_cambia_el_render(self):
        # M04: "Premultiplicado con negro" (omision) y "con blanco" dan el mismo color y alfa; alfa straight.
        res = []
        for valor in (None, "Premultiplicado con blanco", "Premultiplicado con negro"):
            b = _imagen_con_matte()
            if valor:
                b.nodos[0]["attrs"]["applyMatteToColor"] = valor
            res.append(self.punto(b))
        self.assertEqual(res[0], (255, 0, 0, 128))
        self.assertEqual(res[0], res[1])
        self.assertEqual(res[0], res[2])


class TestCU01(Base):
    # CU01: puerto 0 imagen, 1 matte; por omision QUITA (1-m); INVERTED = Y conserva (m); apagado pasa; solo imagen: intacta; solo matte: vacio.
    def _cutter(self, matte=(0, 0, 0, 128), off=False, **attrs):
        b = B()
        b.card("I")
        b.card("M", matte)
        b.nodo("CUTTER", "C", off=off, **attrs)
        b.cable("I", "C", 0)
        b.cable("M", "C", 1)
        return b.salida("C")

    def test_por_omision_quita(self):
        self.assertEqual(self.punto(self._cutter()), (255, 0, 0, 127))             # 1 - m
        self.assertEqual(self.punto(self._cutter(matte=(0, 0, 0, 255)))[3], 0)

    def test_inverted_conserva(self):
        self.assertEqual(self.punto(self._cutter(inverted=True)), (255, 0, 0, 128))     # m
        self.assertEqual(self.punto(self._cutter(matte=(0, 0, 0, 255), inverted=True))[3], 255)

    def test_polaridad_opuesta_a_la_del_puerto_de_matte(self):
        ir = self.ir(self._cutter())
        self.assertEqual(con_mattes(ir)[0]["mattes"][0]["mode"], "outside")
        self.assertEqual(con_mattes(self.ir(self._cutter(inverted=True)))[0]["mattes"][0]["mode"], "inside")
        self.assertEqual(con_mattes(self.ir(_imagen_con_matte()))[0]["mattes"][0]["mode"], "inside")

    def test_puertos_invertidos_dan_vacio(self):
        # cu_b: un READ en el puerto 0 y una tarjeta de alfa 1 en el 1: el contorno se corta entero.
        b = B()
        b.read("I")
        b.card("M", (0, 0, 0, 255))
        b.nodo("CUTTER", "C")
        b.cable("I", "C", 0)
        b.cable("M", "C", 1)
        self.assertEqual(int(self.rgba(b.salida("C"))[:, :, 3].max()), 0)

    def test_apagado_deja_pasar_la_imagen_aun_con_inverted(self):
        for attrs in ({}, {"inverted": True}):
            self.assertEqual(self.punto(self._cutter(off=True, **attrs)), (255, 0, 0, 255))

    def test_puertos_sin_conectar(self):
        b = B()
        b.card("I")
        b.nodo("CUTTER", "C", inverted=True)
        b.cable("I", "C", 0)
        self.assertAlfa(b.salida("C"), 255)          # solo imagen: intacta aun con INVERTED
        b = B()
        b.card("M", (0, 0, 0, 255))
        b.nodo("CUTTER", "C")
        b.cable("M", "C", 1)
        self.assertAlfa(b.salida("C"), 0)            # solo matte: vacia

    def test_cadena_de_cutters_aplica_los_dos_recortes(self):
        # cu_ch: Ai*(1-m1)*(1-m2) = 255 * (127/255)^2 = 63,25.
        b = B()
        b.card("I")
        b.card("M1", (0, 0, 0, 128))
        b.card("M2", (0, 0, 0, 128))
        b.nodo("CUTTER", "C1")
        b.nodo("CUTTER", "C2")
        b.cable("I", "C1", 0)
        b.cable("M1", "C1", 1)
        b.cable("C1", "C2", 0)
        b.cable("M2", "C2", 1)
        self.assertAlfa(b.salida("C2"), 255 * (1 - A128) ** 2)
        self.assertEqual(len(con_mattes(self.ir(b))[0]["mattes"]), 2)

    def test_imagen_con_matte_propio_y_cutter(self):
        # cu_mp: Ai * m_propio * (1 - m) = 255 * (128/255) * (127/255) = 63,75.
        b = B()
        b.card("I")
        b.card("P", (0, 0, 0, 128))
        b.cable("P", "I", 1)
        b.card("M", (0, 0, 0, 128))
        b.nodo("CUTTER", "C")
        b.cable("I", "C", 0)
        b.cable("M", "C", 1)
        self.assertAlfa(b.salida("C"), 255 * A128 * (1 - A128))

    def test_la_fuente_puede_ser_otro_cutter(self):
        # cu_nm: matte = salida de un CUTTER (alfa de la tarjeta M * (1 - m2)).
        b = B()
        b.card("I")
        b.card("M", (0, 0, 0, 255))
        b.card("N", (0, 0, 0, 128))
        b.nodo("CUTTER", "Cm")
        b.cable("M", "Cm", 0)
        b.cable("N", "Cm", 1)
        b.nodo("CUTTER", "C")
        b.cable("I", "C", 0)
        b.cable("Cm", "C", 1)
        m = 1 * (1 - A128)
        self.assertAlfa(b.salida("C"), 255 * (1 - m))

    def test_la_imagen_puede_ser_un_composite(self):
        # cu_compimg: color del composite, alfa Ac*(1-m). El matte se evalua en el espacio del padre del composite.
        b = B()
        b.card("A", AZUL, z=-12.0)
        b.card("I", (0, 255, 0, 128), z=-11.0)
        b.card("M", (0, 0, 0, 128))
        b.nodo("COMPOSITE", "Ci")
        b.cable("A", "Ci", 0)
        b.cable("I", "Ci", 1)
        b.nodo("CUTTER", "C")
        b.cable("Ci", "C", 0)
        b.cable("M", "C", 1)
        sola = B()
        sola.card("A", AZUL, z=-12.0)
        sola.card("I", (0, 255, 0, 128), z=-11.0)
        sola.nodo("COMPOSITE", "Ci")
        sola.cable("A", "Ci", 0)
        sola.cable("I", "Ci", 1)
        base = self.punto(sola.salida("Ci"))
        got = self.punto(b.salida("C"))
        for c in range(3):
            self.assertAlmostEqual(got[c], base[c], delta=2, msg="el color es el del composite (straight; +-2 por el redondeo de dos pasos)")
        self.assertAlmostEqual(got[3], base[3] * (1 - A128), delta=1.0)


class TestCU02(Base):
    # CU02: la salida del CUTTER tiene la Z de la imagen (puerto 0); la Z del matte no cuenta. Con Z de imagen 0 hay empate y gana el puerto mayor.
    def test_nueve_combinaciones(self):
        for zi, esperado in ((0.5, (255, 0, 0)), (-0.5, (0, 0, 255)), (0.0, (255, 0, 0))):
            for zm in (-0.5, 0.0, 0.5):
                with self.subTest(z_imagen=zi, z_matte=zm):
                    b = B()
                    b.card("A", AZUL, z=0.0)
                    b.card("I", ROJO, z=zi)
                    b.card("M", (0, 0, 0, 255), z=zm)
                    b.nodo("CUTTER", "C", inverted=True)
                    b.cable("I", "C", 0)
                    b.cable("M", "C", 1)
                    b.salida("A", "C")
                    self.assertEqual(self.punto(b)[:3], esperado)

    def test_el_matte_no_reordena_en_el_ir(self):
        b = B()
        b.card("A", AZUL, z=0.0)
        b.card("I", ROJO, z=-0.5)
        b.card("M", (0, 0, 0, 255), z=0.5)
        b.nodo("CUTTER", "C", inverted=True)
        b.cable("I", "C", 0)
        b.cable("M", "C", 1)
        ir = self.ir(b.salida("A", "C"))
        orden = [n["id"] for n in nodos(ir) if n["type"] == "shape" or "mattes" in n]
        self.assertEqual(orden[-1], "Top/A")     # la imagen (detras, z -0,5) no pasa al frente por la Z del matte (+0,5)


class TestAP01(Base):
    # AP01: AutoPatchModule sin arte de color emite VACIO (no pasa la entrada); apagado pasa. Con arte de color: sin medir (aviso).
    def _ap(self, imagen, off=False, **kw):
        b = B()
        imagen(b)
        b.nodo("AutoPatchModule", "A", off=off)
        b.cable("I", "A")
        return b.salida("A")

    def test_contorno_y_tarjeta_emiten_vacio(self):
        self.assertEqual(int(self.rgba(self._ap(lambda b: b.read("I")))[:, :, 3].max()), 0)
        self.assertEqual(self.punto(self._ap(lambda b: b.card("I")))[3], 0)

    def test_apagado_deja_pasar_la_entrada(self):
        solo = B()
        solo.read("I")
        esperado = self.rgba(solo.salida("I"))
        real = self.rgba(self._ap(lambda b: b.read("I"), off=True))
        self.assertEqual(int(abs(real - esperado).max()), 0)

    def test_en_la_imagen_de_un_cutter_y_en_la_ruta_de_un_matte(self):
        b = B()
        b.read("I")
        b.nodo("AutoPatchModule", "A")
        b.cable("I", "A")
        b.card("M", (0, 0, 0, 255))
        b.nodo("CUTTER", "C", inverted=True)
        b.cable("A", "C", 0)
        b.cable("M", "C", 1)
        self.assertEqual(int(self.rgba(b.salida("C"))[:, :, 3].max()), 0)             # imagen vacia -> salida vacia
        b = B()
        b.card("I")
        b.read("S")
        b.nodo("AutoPatchModule", "A")
        b.cable("S", "A")
        b.nodo("CUTTER", "C")
        b.cable("I", "C", 0)
        b.cable("A", "C", 1)
        self.assertAlfa(b.salida("C"), 255)                                             # matte vacio con CUTTER normal: intacta

    def test_con_arte_de_color_emite_el_color(self):
        b = self._ap(lambda b: b.read("I"))
        ir = self.ir(b, relleno=True)
        self.assertTrue(ir["layers"], "con arte de color el AutoPatch emite el color (AP01b)")
        self.assertFalse(any(a.startswith("AP01") for a in self.avisos), self.avisos)       # AP01b: la forma del parche esta medida


class TestLS(Base):
    # LS01 / LS02: LAYER_SELECTOR y banderas del READ.
    def _ls(self, off=False, **attrs):
        b = B()
        b.read("I")
        b.nodo("LAYER_SELECTOR", "L", off=off, **attrs)
        b.cable("I", "L")
        return b.salida("L")

    def _vacio(self, b):
        return int(self.rgba(b)[:, :, 3].max()) == 0

    def test_trazo_en_line_art_y_bandera_del_ls(self):
        for attrs in ({"readLineArt": False}, {"readLineArt": False, "readColourArt": True}, {"readLineArt": False, "readOverlay": True},
                      {"readLineArt": False, "readColourArt": False, "readUnderlay": True}, {"readLineArt": False, "readColourArt": False}):
            with self.subTest(attrs=attrs):
                self.assertTrue(self._vacio(self._ls(**attrs)))

    def test_ls_por_omision_pasa_igual_que_el_read_solo(self):
        solo = B()
        solo.read("I")
        esperado = self.rgba(solo.salida("I"))
        self.assertEqual(int(abs(self.rgba(self._ls()) - esperado).max()), 0)
        self.assertEqual(int(abs(self.rgba(self._ls(readOverlay=True, readUnderlay=True)) - esperado).max()), 0)

    def test_bandera_del_read_y_ls_no_resucita(self):
        b = B()
        b.read("I", readLineArt=False)
        self.assertTrue(self._vacio(b.salida("I")))
        b = B()
        b.read("I", readLineArt=False)
        b.nodo("LAYER_SELECTOR", "L", readOverlay=True, readUnderlay=True)
        b.cable("I", "L")
        self.assertTrue(self._vacio(b.salida("L")))

    def test_apagado_no_filtra(self):
        solo = B()
        solo.read("I")
        esperado = self.rgba(solo.salida("I"))
        self.assertEqual(int(abs(self.rgba(self._ls(off=True, readLineArt=False)) - esperado).max()), 0)

    def test_la_tarjeta_pasa_intacta(self):
        b = B()
        b.card("I")
        b.nodo("LAYER_SELECTOR", "L", readLineArt=False, readColourArt=False)
        b.cable("I", "L")
        self.assertEqual(self.punto(b.salida("L")), (255, 0, 0, 255))

    def test_filtro_de_artes_del_dibujo_con_color_y_trazo(self):
        # Mecanismo: el IR lleva solo las formas de las artes que se dejan pasar (el contenido de cada arte esta medido en TestLS01b).
        def formas(**attrs):
            b = B()
            b.read("I")
            b.nodo("LAYER_SELECTOR", "L", **attrs)
            b.cable("I", "L")
            ir = self.ir(b.salida("L"), relleno=True)
            return sum(1 for n in nodos(ir) if n["type"] == "shape" and "path" in n["geometry"])
        todas = formas()
        self.assertFalse(any(a.startswith("LS01") for a in self.avisos), self.avisos)         # LS01b: color + trazo ya no avisa
        self.assertGreater(todas, 1)
        self.assertEqual(formas(readLineArt=False) + formas(readColourArt=False), todas)
        self.assertEqual(formas(readLineArt=False, readColourArt=False), 0)

    def test_ls_en_la_ruta_del_matte_siempre_filtra(self):
        # ls_matte / ls_cutmatte: fuente -> LS(sin arte) -> matte = vacio: imagen borrada con inside, intacta con CUTTER normal.
        def preparar(b):
            b.read("M")
            b.nodo("LAYER_SELECTOR", "L", readLineArt=False, readColourArt=False)
            return b.cadena("M", "L")
        b = B()
        b.card("I")
        b.cable(preparar(b), "I", 1)
        self.assertAlfa(b.salida("I"), 0)
        b = B()
        b.card("I")
        b.nodo("CUTTER", "C")
        b.cable("I", "C", 0)
        b.cable(preparar(b), "C", 1)
        self.assertAlfa(b.salida("C"), 255)

    def test_apply_to_matte_ports(self):
        # lsmN / lsmY: tarjeta con matte READ -> LS(sin arte): N => Ai*m (el matte conserva su contorno); Y => vacio (matte vaciado).
        def escena(apply):
            b = B()
            b.card("I")
            b.read("M")
            b.cable("M", "I", 1)
            b.nodo("LAYER_SELECTOR", "L", readLineArt=False, readColourArt=False, applyToMattePorts=apply)
            b.cable("I", "L")
            return b.salida("L")
        solo = B()
        solo.read("M")
        m = self.rgba(solo.salida("M"))
        self.assertProducto(self.rgba(escena(False)), m)                      # N: el filtro solo afecta a la imagen (la tarjeta pasa)
        self.assertEqual(int(self.rgba(escena(True))[:, :, 3].max()), 0)        # Y: el matte queda vacio

    def test_apply_to_matte_ports_con_cutter(self):
        # lscN / lscY: CUTTER(tarjeta, matte READ) -> LS: N => Ai*(1-m); Y => tarjeta intacta (matte vaciado, 1 - 0).
        def escena(apply):
            b = B()
            b.card("I")
            b.read("M")
            b.nodo("CUTTER", "C")
            b.cable("I", "C", 0)
            b.cable("M", "C", 1)
            b.nodo("LAYER_SELECTOR", "L", readLineArt=False, readColourArt=False, applyToMattePorts=apply)
            b.cable("C", "L")
            return b.salida("L")
        n, y = self.rgba(escena(False)), self.rgba(escena(True))
        self.assertLess(n[:, :, 3].sum(), y[:, :, 3].sum())
        self.assertEqual(int(y[:, :, 3].min()), 255)

    def test_ls_con_trazo_conservado_no_cambia_el_matte(self):
        # lsrN / lsrY: si el LS conserva LINE_ART (COLOURART = N solamente) el contorno del matte se mantiene en N y en Y.
        def escena(apply):
            b = B()
            b.card("I")
            b.read("M")
            b.cable("M", "I", 1)
            b.nodo("LAYER_SELECTOR", "L", readColourArt=False, applyToMattePorts=apply)
            b.cable("I", "L")
            return b.salida("L")
        a, c = self.rgba(escena(False)), self.rgba(escena(True))
        self.assertEqual(int(abs(a - c).max()), 0)
        self.assertGreater(a[:, :, 3].sum(), 100)


class TestV(Base):
    # V01 / V02: VISIBILITY y nodos apagados.
    def _solo(self, nodos_extra):
        b = B()
        b.read("I")
        return nodos_extra(b) or b

    def _alfa_max(self, b):
        return int(self.rgba(b)[:, :, 3].max())

    def test_softrender_no_se_dibuja_oglrender_no_cuenta(self):
        def vis(**attrs):
            b = B()
            b.read("I")
            b.nodo("VISIBILITY", "V", **attrs)
            b.cable("I", "V")
            return b.salida("V")
        self.assertEqual(self._alfa_max(vis(softRender=False)), 0)
        self.assertEqual(self._alfa_max(vis(softRender=False, oglRender=False)), 0)
        self.assertGreater(self._alfa_max(vis(oglRender=False)), 0)

    def test_visibility_apagado_pasa(self):
        b = B()
        b.read("I")
        b.nodo("VISIBILITY", "V", off=True, softRender=False)
        b.cable("I", "V")
        self.assertGreater(self._alfa_max(b.salida("V")), 0)

    def test_visibility_en_la_imagen_de_un_cutter_la_borra(self):
        b = B()
        b.card("I")
        b.nodo("VISIBILITY", "V", softRender=False)
        b.cable("I", "V")
        b.card("M", (0, 0, 0, 128))
        b.nodo("CUTTER", "C")
        b.cable("V", "C", 0)
        b.cable("M", "C", 1)
        self.assertAlfa(b.salida("C"), 0)

    def test_visibility_en_un_grupo_y_fuera_de_el(self):
        grupo = {"tipo": "GROUP", "nombre": "G", "nodos": [
            {"tipo": "MULTIPORT_OUT", "nombre": "sal", "puertos": [{"tipo": "IMAGE", "idx": 0}]},
            {"tipo": "READ", "nombre": "Ri", "attrs": {"drawing/element": {"col": "Col_Dibujo"}, "scale/x": 0.3, "scale/y": 0.3}},
            {"tipo": "VISIBILITY", "nombre": "Vi", "attrs": {"softRender": False}}],
            "enlaces": [{"origen": "Ri", "destino": "Vi"}, {"origen": "Vi", "destino": "sal"}]}
        b = B()
        b.nodos.append(grupo)
        self.assertEqual(self._alfa_max(b.salida("G")), 0)

    def test_nodos_apagados(self):
        solo = B()
        solo.read("I")
        esperado = self.rgba(solo.salida("I"))
        # READ y COMPOSITE apagados: vacios.
        b = B()
        b.read("I", off=True)
        self.assertEqual(self._alfa_max(b.salida("I")), 0)
        b = B()
        b.read("I")
        b.nodo("COMPOSITE", "Ci", off=True)
        b.cable("I", "Ci")
        self.assertEqual(self._alfa_max(b.salida("Ci")), 0)
        # CUTTER, LAYER_SELECTOR, VISIBILITY y AutoPatchModule apagados: pasan.
        for tipo, attrs in (("CUTTER", {"inverted": True}), ("LAYER_SELECTOR", {"readLineArt": False}), ("VISIBILITY", {"softRender": False}),
                            ("AutoPatchModule", {})):
            with self.subTest(tipo=tipo):
                b = B()
                b.read("I")
                b.nodo(tipo, "N", off=True, **attrs)
                b.cable("I", "N")
                self.assertEqual(int(abs(self.rgba(b.salida("N")) - esperado).max()), 0)

    def test_grupo_apagado_emite_vacio(self):
        grupo = {"tipo": "GROUP", "nombre": "G", "apagado": True, "nodos": [
            {"tipo": "MULTIPORT_OUT", "nombre": "sal", "puertos": [{"tipo": "IMAGE", "idx": 0}]},
            {"tipo": "READ", "nombre": "Ri", "attrs": {"drawing/element": {"col": "Col_Dibujo"}, "scale/x": 0.3, "scale/y": 0.3}}],
            "enlaces": [{"origen": "Ri", "destino": "sal"}]}
        b = B()
        b.nodos.append(grupo)
        self.assertEqual(self._alfa_max(b.salida("G")), 0)

    def test_cutter_dentro_de_un_grupo_apagado_emite_vacio_no_pasa(self):
        grupo = {"tipo": "GROUP", "nombre": "G", "apagado": True, "nodos": [
            {"tipo": "MULTIPORT_OUT", "nombre": "sal", "puertos": [{"tipo": "IMAGE", "idx": 0}]},
            {"tipo": "COLOR_CARD", "nombre": "Ci", "attrs": {"depth": 0, "offsetZ": {"val": -12, "defaultValue": -12}, "color/red": 255,
                                                                "color/green": 0, "color/blue": 0, "color/alpha": 255}},
            {"tipo": "CUTTER", "nombre": "Cu"}],
            "enlaces": [{"origen": "Ci", "destino": "Cu"}, {"origen": "Cu", "destino": "sal"}]}
        b = B()
        b.nodos.append(grupo)
        self.assertAlfa(b.salida("G"), 0)

    def test_fuente_de_matte_apagada_sea_cual_sea_su_tipo_es_ausente(self):
        for hacer in (lambda b: b.read("M", off=True), lambda b: b.card("M", off=True),
                      lambda b: (b.read("M"), b.nodo("COMPOSITE", "Km", off=True), b.cable("M", "Km"), "Km")[-1]):
            b = B()
            b.card("I")
            b.cable(hacer(b), "I", 1)
            self.assertAlfa(b.salida("I"), 255)


class TestP01(Base):
    # P01: la precedencia es un producto de factores de alfa: matte propio, CUTTERs, LS y VISIBILITY multiplican y conmutan. Escenas aleatorias
    # (semilla fija) contra un modelo escrito aparte, de las reglas medidas.
    RES = (192, 108)

    def _escena(self, rnd):
        b = B()
        ai = rnd.choice([255, 255, 200])
        b.card("I", (255, 0, 0, ai))
        prod = ai / 255.0
        n_src = [0]

        def fuente():
            """(nombre de la fuente, m, ausente) con m = alfa de la fuente si cuenta como matte."""
            n_src[0] += 1
            n = "S%d" % n_src[0]
            tipo = rnd.choice(["card128", "ausente", "vacio", "card255"])
            if tipo == "card128":
                b.card(n, (0, 0, 0, 128))
                return n, A128, False
            if tipo == "card255":
                b.card(n, (0, 0, 0, 255))
                return n, 1.0, False
            if tipo == "ausente":
                b.read(n, off=True)
                return n, 0.0, True
            b.read(n, readLineArt=False)
            return n, 0.0, False

        if rnd.random() < 0.5:                                      # matte propio (puerto 1)
            n, m, ausente = fuente()
            invert = rnd.random() < 0.5
            if invert:
                b.nodos[0]["attrs"]["invertMattePort"] = True
            b.cable(n, "I", 1)
            prod *= 1.0 if ausente else ((1 - m) if invert else m)
        previo = "I"
        for i in range(rnd.randint(1, 3)):
            tipo = rnd.choice(["cutter", "cutter", "cutter_off", "ls", "vis"])
            nombre = "E%d" % i
            if tipo == "cutter":
                n, m, ausente = fuente()
                inv = rnd.random() < 0.5
                b.nodo("CUTTER", nombre, **({"inverted": True} if inv else {}))
                b.cable(previo, nombre, 0)
                b.cable(n, nombre, 1)
                prod *= 1.0 if ausente else (m if inv else (1 - m))
            elif tipo == "cutter_off":
                b.nodo("CUTTER", nombre, off=True, inverted=rnd.random() < 0.5)
                b.cable(previo, nombre, 0)
            elif tipo == "ls":
                b.nodo("LAYER_SELECTOR", nombre, readLineArt=False)       # sobre una tarjeta (no vectorial) no cambia nada
                b.cable(previo, nombre, 0)
            else:
                b.nodo("VISIBILITY", nombre, softRender=False)
                b.cable(previo, nombre, 0)
                prod *= 0.0
            previo = nombre
        return b.salida(previo), 255.0 * prod

    def test_setenta_escenas_aleatorias(self):
        rnd = random.Random(7)
        for i in range(70):
            b, esperado = self._escena(rnd)
            with self.subTest(escena=i):
                self.assertAlfa(b, esperado, tol=1.5, res=self.RES)

    def test_el_orden_de_las_etapas_no_importa(self):
        def escena(orden):
            b = B()
            b.card("I")
            b.card("M1", (0, 0, 0, 128))
            b.card("M2", (0, 0, 0, 128))
            previo = "I"
            for n, m in orden:
                b.nodo("CUTTER", "C" + n, **({"inverted": True} if n == "2" else {}))
                b.cable(previo, "C" + n, 0)
                b.cable(m, "C" + n, 1)
                previo = "C" + n
            return b.salida(previo)
        a = self.punto(escena([("1", "M1"), ("2", "M2")]))
        c = self.punto(escena([("2", "M2"), ("1", "M1")]))
        self.assertAlmostEqual(a[3], c[3], delta=1)
        self.assertAlmostEqual(a[3], 255 * (1 - A128) * A128, delta=1.0)


class TestAvisos3b(Base):
    def test_lo_no_medido_se_avisa(self):
        b = _imagen_con_matte()
        b.nodos[0]["attrs"]["matteBlur"] = 3
        self.ir(b)
        self.assertTrue(any(a.startswith("MATTE_BLUR") for a in self.avisos), self.avisos)
        bl = B()
        bl.read("I")
        bl.nodo("LAYER_SELECTOR", "L", flatten=True)
        bl.cable("I", "L")
        self.ir(bl.salida("L"))
        self.assertFalse(any("FLATTEN" in a for a in self.avisos), self.avisos)       # LS01b: FLATTEN ya esta medido
        ab = B()
        ab.read("I")
        ab.nodo("AutoPatchModule", "A")
        ab.cable("I", "A")
        self.ir(ab.salida("A"), relleno=True)
        self.assertFalse(any(a.startswith(("AP01:", "LS01:")) for a in self.avisos), self.avisos)       # AP01b y LS01b: ya no avisan

    def test_los_recortes_ya_no_se_cruzan_en_silencio(self):
        b = B()
        b.read("I")
        b.nodo("VISIBILITY", "V")
        b.cable("I", "V")
        self.ir(b.salida("V"))
        self.assertFalse(any("se cruzan por el puerto 0" in a and a.startswith("VISIBILITY") for a in self.avisos), self.avisos)


if __name__ == "__main__":
    unittest.main()
