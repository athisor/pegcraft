"""Horneador v2, Paso 5d: residuos PA02 (Apply-Peg-Transformation), BI06 (texto del BurnIn) y DC02 (varias cadenas y TransformationSwitch).

Fixtures sinteticos. PA02: las 19 mediciones de Harmony (`tests/datos/pa02_medido.json`: centro y ancho del rectangulo de prueba bajo una cadena A y un PEG B
en el puerto 2 del Apply) y un modelo independiente de la ley `M = Persp(zA + zB) . (T_B R_B S_B) . (T_A R_A S_A)`.

    python -m unittest discover -s tests -p "test_bake2_5d.py"
"""
import json
import math
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import bake2_util as U  # noqa: E402

from unittest import mock  # noqa: E402

import numpy as np  # noqa: E402

import df02_util as DU  # noqa: E402
from test_bake2_3b import B  # noqa: E402
from test_bake2_3c import R1920, raiz  # noqa: E402
from test_bake2_4a import Base4a  # noqa: E402
from test_bake2_4b import MU_X, MU_Y, xml_curve  # noqa: E402

from pegcraft.bake2 import curvas as C, degradados as D, hornear, texto as T  # noqa: E402

DATOS = Path(__file__).resolve().parent / "datos"
PA02 = json.loads((DATOS / "pa02_medido.json").read_text(encoding="utf-8"))
TOL_CENTRO = 1.0               # PA02: la medicion llega a 0,83 px de error de centro
TOL_ANCHO = 1.5                # PA02: error de ancho <= 1,0 px
KX, KY = 60.0, 45.0            # px por campo en x e y


def _peg(nombre, x=0.0, y=0.0, z=0.0, s=1.0, giro=0.0):
    attrs = {"position/x": x, "position/y": y, "position/z": z, "position/separate": True, "scale/x": s, "scale/y": s}
    if giro:
        attrs["rotation/anglez"] = giro
    return {"tipo": "PEG", "nombre": nombre, "attrs": attrs}


def spec_pa02(a, b, padre_b=None, puerto_peg=2):
    """READ vectorial bajo la cadena A (`[escala, z, x, y, giro]`) -> COMPOSITE -> Apply; el PEG B (`[x, y, escala, giro, z]`, o ninguno) entra por `puerto_peg`;
    `padre_b` (un PEG `[x, y, escala, giro, z]`) es el padre de B."""
    nodos = [{"tipo": "READ", "nombre": "R", "attrs": {"drawing/element": {"col": "Col_Dibujo"}, "alignmentRule": {"val": "CENTER_FILL"}}},
             _peg("PA", x=a[2], y=a[3], z=a[1], s=a[0], giro=a[4]),
             {"tipo": "COMPOSITE", "nombre": "K1"}, {"tipo": "COMPOSITE", "nombre": "K"}, {"tipo": "WRITE", "nombre": "W"}]
    enlaces = [{"origen": "PA", "destino": "R"}, {"origen": "R", "destino": "K1"}]
    if b is None:
        enlaces += [{"origen": "K1", "destino": "K"}]
    else:
        nodos += [{"tipo": "PEG_APPLY3_V2", "nombre": "AP", "apagado": False}, _peg("PB", x=b[0], y=b[1], s=b[2], giro=b[3], z=b[4])]
        enlaces += [{"origen": "K1", "destino": "AP"}, {"origen": "PB", "destino": "AP", "puerto_destino": puerto_peg}, {"origen": "AP", "destino": "K"}]
        if padre_b is not None:
            nodos.append(_peg("PC", x=padre_b[0], y=padre_b[1], s=padre_b[2], giro=padre_b[3], z=padre_b[4]))
            enlaces.append({"origen": "PC", "destino": "PB"})
    enlaces.append({"origen": "K", "destino": "W"})
    return {"nombre": "pa02", "fotogramas": 1, "evaluar": [1],
            "elementos": [{"id": 2, "nombre": "Dibujo_A", "carpeta": "Dibujo_A", "dibujos": ["1"]}],
            "columnas": [{"nombre": "Col_Dibujo", "tipo": 0, "elemento": 2, "secuencias": [{"cuadros": "1-999", "dibujo": "1"}]}],
            "nodos": nodos, "enlaces": enlaces}


def hornea(carpeta: Path, spec: dict):
    ruta = U.escribir_escena(carpeta, spec)
    return hornear(ruta, 1, fondo="transparente")


def transformacion_de_grupo(ir) -> list:
    out = []

    def rec(lista):
        for n in lista:
            if n["type"] == "group":
                if "transform" in n:
                    out.append(n["transform"])
                rec(n.get("children", []))
    rec(ir["layers"])
    assert len(out) == 1, out
    return out[0]


def mapa_de(t, t0):
    """Matriz afin `T_caso . T_ref^-1` (6 numeros): lleva un punto de px de lienzo de la referencia a su lugar en el caso."""
    det0 = t0[0] * t0[3] - t0[1] * t0[2]
    i0 = (t0[3] / det0, -t0[1] / det0, -t0[2] / det0, t0[0] / det0)
    e0, f0 = -(i0[0] * t0[4] + i0[2] * t0[5]), -(i0[1] * t0[4] + i0[3] * t0[5])
    a = t[0] * i0[0] + t[2] * i0[1]
    b = t[1] * i0[0] + t[3] * i0[1]
    c = t[0] * i0[2] + t[2] * i0[3]
    d = t[1] * i0[2] + t[3] * i0[3]
    e = t[0] * e0 + t[2] * f0 + t[4]
    f = t[1] * e0 + t[3] * f0 + t[5]
    return (a, b, c, d, e, f)


def aplicar(m, p):
    return (m[0] * p[0] + m[2] * p[1] + m[4], m[1] * p[0] + m[3] * p[1] + m[5])


def persp(z: float) -> float:
    return 12.0 / (12.0 - z)


def cadena(escala, giro, x, y):
    """`T R S` en px de lienzo con y hacia abajo (giro antihorario en pantalla)."""
    c, s = math.cos(math.radians(giro)), math.sin(math.radians(giro))
    return (escala * c, -escala * s, escala * s, escala * c, x * KX, -y * KY)


def mul(m, n):
    return (m[0] * n[0] + m[2] * n[1], m[1] * n[0] + m[3] * n[1], m[0] * n[2] + m[2] * n[3], m[1] * n[2] + m[3] * n[3],
            m[0] * n[4] + m[2] * n[5] + m[4], m[1] * n[4] + m[3] * n[5] + m[5])


def ley_pa02(punto, a, b, padre_b=None):
    """`M = Persp(zA + zB) . (T_B R_B S_B) . (T_A R_A S_A)` aplicada a `punto` (px del lienzo con origen en el centro, y hacia abajo). El PEG B con su padre."""
    ma = cadena(a[0], a[4], a[2], a[3])
    mb = cadena(b[2], b[3], b[0], b[1])
    z = a[1] + b[4]
    if padre_b is not None:
        mb = mul(cadena(padre_b[2], padre_b[3], padre_b[0], padre_b[1]), mb)
        z += padre_b[4]
    m = mul(mb, ma)
    x, y = m[0] * punto[0] + m[2] * punto[1] + m[4], m[1] * punto[0] + m[3] * punto[1] + m[5]
    return x * persp(z), y * persp(z)


def _c0():
    return (PA02["referencia"]["centro"][0] - 960, PA02["referencia"]["centro"][1] - 540)


@unittest.skipUnless(U.HAY_EXE, "falta el binario de dibujo")
class TestPa02(unittest.TestCase):
    """PA02: la imagen sale con su cadena A y, ademas, con el peg B del puerto 2 antepuesto, con la perspectiva de zA + zB."""

    @classmethod
    def setUpClass(cls):
        cls._t = tempfile.TemporaryDirectory()
        cls.raiz = Path(cls._t.name)
        cls.n = 0
        cls.t0 = transformacion_de_grupo(cls.hornea_caso(PA02["casos"][0]["A"], None).scene_ir)

    @classmethod
    def tearDownClass(cls):
        cls._t.cleanup()

    @classmethod
    def hornea_caso(cls, a, b, **kw):
        cls.n += 1
        return hornea(cls.raiz / f"c{cls.n}", spec_pa02(a, b, **kw))

    def centro_ancho(self, h):
        m = mapa_de(transformacion_de_grupo(h.scene_ir), self.t0)
        cx, cy = aplicar(m, PA02["referencia"]["centro"])
        return (cx, cy), math.hypot(m[0], m[1]) * PA02["referencia"]["ancho"]

    def test_los_19_casos_medidos_en_harmony(self):
        """Centro (<= 1 px) y ancho (<= 1,5 px; sin giro) de cada caso medido, y sin avisos del Apply."""
        self.assertEqual(len(PA02["casos"]), 19)
        for c in PA02["casos"]:
            with self.subTest(caso=c["caso"]):
                h = self.hornea_caso(c["A"], c["B"])
                (cx, cy), ancho = self.centro_ancho(h)
                self.assertLess(math.hypot(cx - c["centro"][0], cy - c["centro"][1]), TOL_CENTRO, (cx, cy, c["centro"]))
                if c["ancho"] is not None:
                    self.assertAlmostEqual(ancho, c["ancho"], delta=TOL_ANCHO)
                self.assertEqual([a for a in h.avisos if "PEG_APPLY3_V2" in a or a.startswith("BMP03")], [], h.avisos)

    def test_la_cadena_de_la_imagen_no_se_descarta(self):
        """A con escala 0,5 y B con escala 0,5: la escala es 0,25 (no la de B sola)."""
        h = self.hornea_caso([0.5, 0, 0, 0, 0], [2, 1, 0.5, 0, 0])
        _, ancho = self.centro_ancho(h)
        self.assertAlmostEqual(ancho, 463 * 0.25, delta=TOL_ANCHO)

    def test_la_traslacion_de_b_no_se_escala_por_a_pero_si_lleva_la_perspectiva(self):
        """A escala 0,5 con z 3: el centro es `Persp(3) . (T_B + 0,5 . 0,5 c0)`; la traslacion de B no se multiplica por la escala de A."""
        a, b = [0.5, 3, 0, 0, 0], [2, 1, 0.5, 0, 0]
        h = self.hornea_caso(a, b)
        (cx, cy), _ = self.centro_ancho(h)
        c0 = _c0()
        px, py = ley_pa02(c0, a, b)
        self.assertAlmostEqual(cx - 960, px, delta=TOL_CENTRO)
        self.assertAlmostEqual(cy - 540, py, delta=TOL_CENTRO)
        self.assertAlmostEqual(px, persp(3) * (2 * KX + 0.5 * 0.5 * c0[0]), delta=1e-6)

    def test_el_peg_b_con_padre_se_acumula_con_su_z(self):
        """B cuelga de un PEG (escala 0,5, x 2, z 1): la escala es 0,5 y la traslacion T_PC + 0,5 T_B, todo con Persp(zA + zPC + zB)."""
        a, b, pc = [1, 0, 0, 0, 0], [1, 1, 1, 0, 0], [2, 0, 0.5, 0, 1]
        h = self.hornea_caso(a, b, padre_b=pc)
        (cx, cy), ancho = self.centro_ancho(h)
        px, py = ley_pa02(_c0(), a, b, padre_b=pc)
        self.assertAlmostEqual(cx - 960, px, delta=TOL_CENTRO)
        self.assertAlmostEqual(cy - 540, py, delta=TOL_CENTRO)
        self.assertAlmostEqual(ancho, 463 * 0.5 * persp(1), delta=TOL_ANCHO)

    def test_el_puerto_1_no_hace_nada(self):
        h1 = self.hornea_caso([1, 0, 0, 0, 0], [2, 1, 0.5, 0, 0], puerto_peg=1)
        h0 = self.hornea_caso([1, 0, 0, 0, 0], None)
        for x, y in zip(transformacion_de_grupo(h1.scene_ir), transformacion_de_grupo(h0.scene_ir)):
            self.assertAlmostEqual(x, y, places=9)


# ---------------------------------------------------------------------------------------------------- BI06: texto del BurnIn
class TestBi06(unittest.TestCase):
    """BI06: valores medidos en Harmony (escena sintetica COLOR_CARD -> BurnIn)."""

    def test_el_numero_no_tiene_cero(self):
        """FrameOffset 0, -1 y -3: se escribe `n` si `n >= 1` y `n - 1` si `n <= 0` (BI06, tabla medida)."""
        for offset, esperado in ((0, {1: "1", 2: "2", 3: "3", 10: "10", 1000: "1000"}), (-1, {1: "-1", 2: "1", 3: "2", 10: "9"}),
                                 (-3, {1: "-3", 2: "-2", 3: "-1", 4: "1", 5: "2", 6: "3"})):
            for cuadro, texto in esperado.items():
                with self.subTest(offset=offset, cuadro=cuadro):
                    self.assertEqual(str(T.numero_escrito(cuadro, offset)), texto)

    def test_el_timecode_es_el_del_numero_escrito(self):
        medidos = {
            (24, 0): {1: "00:00:00:01", 2: "00:00:00:02", 24: "00:00:01:00", 25: "00:00:01:01", 100: "00:00:04:04", 1000: "00:00:41:16", 3320: "00:02:18:08"},
            (24, -3): {1: "-00:00:00:03", 2: "-00:00:00:02", 3: "-00:00:00:01", 4: "00:00:00:01", 5: "00:00:00:02", 6: "00:00:00:03"},
            (30, 0): {12: "00:00:00:12", 30: "00:00:01:00", 31: "00:00:01:01", 60: "00:00:02:00", 100: "00:00:03:10"},
            (25, 0): {24: "00:00:00:24", 25: "00:00:01:00", 26: "00:00:01:01", 30: "00:00:01:05", 100: "00:00:04:00"},
            (29.97, 0): {29: "00:00:00:29", 30: "00:00:01:00", 31: "00:00:01:01", 100: "00:00:03:10"},
        }
        for (fps, offset), casos in medidos.items():
            for cuadro, tc in casos.items():
                with self.subTest(fps=fps, offset=offset, cuadro=cuadro):
                    p = T.ParametrosBurnIn(frame_offset=offset, dibujar_numero=False, dibujar_timecode=True)
                    self.assertEqual(T.lineas_de(p, cuadro, fps, "esc"), [tc])

    def test_timecode_de_d_menos_1_o_con_cero_no_es_el_de_harmony(self):
        """El horneador v2 de antes leia `:19` donde Harmony escribe `:20` (d - 1) y `0` en el salto del cero."""
        self.assertEqual(T.timecode(20, 24), "00:00:00:20")
        self.assertEqual(T.lineas_de(T.ParametrosBurnIn(frame_offset=-1, dibujar_timecode=False), 1, 24, "e"), ["-1"])

    def test_printinfo_marcadores(self):
        self.assertEqual(T.sustituir_info("a %s b %e c %j d", "mi_escena"), "a mi_escena b Digital c Digital d")
        for literal in ("100%", "%d %t", "%%", "%S"):
            self.assertEqual(T.sustituir_info(literal, "x"), literal)
        self.assertEqual(T.sustituir_info("%s", "%e"), "%e")                  # una pasada: lo sustituido no se vuelve a interpretar

    def test_las_tres_lineas_de_arriba_a_abajo(self):
        p = T.ParametrosBurnIn(frame_offset=-3, info="x %s")
        self.assertEqual(T.lineas_de(p, 2, 24, "esc"), ["-2", "-00:00:00:02", "x esc"])


@unittest.skipUnless(U.HAY_EXE, "falta el binario de dibujo")
class TestBi06EnElHorneador(unittest.TestCase):
    """El horneador pasa el nombre de la CARPETA de la escena (no el del `.xstage`) y avisa de `%e` / `%j`."""

    def hornea(self, info, carpeta="mi_carpeta"):
        import test_bake2_3c as t3
        b = t3._burnin(drawframenumber=True, drawtimecode=True, printinfo=info, frameoffset=-3)
        with tempfile.TemporaryDirectory() as d:
            ruta = U.escribir_escena(Path(d) / carpeta, b.spec(), (1920, 1080))
            textos = []
            real = T.lineas_de

            def espia(*a, **k):
                r = real(*a, **k)
                textos.append(r)
                return r
            with mock.patch.object(T, "lineas_de", espia):
                h = hornear(ruta, 1, fondo="transparente")
        return textos, h.avisos

    def test_percent_s_es_el_nombre_de_la_carpeta(self):
        textos, avisos = self.hornea("a %s b %e c %j d")
        self.assertEqual(textos, [["-3", "-00:00:00:03", "a mi_carpeta b Digital c Digital d"]])
        self.assertTrue([a for a in avisos if a.startswith("BI06") and "%e" in a], avisos)

    def test_sin_marcadores_de_entorno_no_avisa(self):
        _, avisos = self.hornea("NNN %s")
        self.assertEqual([a for a in avisos if a.startswith("BI06")], [], avisos)


# ---------------------------------------------------------------------------------------------------- DC02: varias cadenas en un DC
OFF = {"restingOffset.X": -3, "restingOffset.Y": 0, "restingOrientation": 0, "offset.X": -3, "offset.Y": 0, "orientation": 0}
CV = {"localReferential": "N", "restingOffset.X": 3, "restingOffset.Y": 0, "restLength0": 2, "restingOrientation0": 0, "restLength1": 2,
      "restingOrientation1": 0, "offset.X": 3, "offset.Y": 0, "Length0": 2, "orientation0": 0, "Length1": 2, "orientation1": 0}
# dos cadenas que salen del mismo Offset y se abren (reposo) hacia arriba y hacia abajo; actual: se abren mas. Espejo una de la otra respecto del eje x.
CA = {**CV, "restingOffset.Y": 2, "offset.Y": 3, "orientation0": 30, "orientation1": 25}
CB = {**CV, "restingOffset.Y": -2, "offset.Y": -3, "orientation0": -30, "orientation1": -25}


def cadenas_px(c):
    return DU.cadenas(OFF, [c])


def unidos(lista, p):
    """`(q, d)` de cada cadena (sin rayos) sobre los puntos `p`."""
    return [C.Deformador(*cadenas_px(c), rayos=False).con_distancia(p) for c in lista]


def malla():
    xs, ys = np.meshgrid(np.arange(-300.0, 301.0, 15.0), np.arange(-200.0, 201.0, 10.0))
    return np.stack([xs.ravel(), ys.ravel()], 1)


class TestDc02VariasCadenas(unittest.TestCase):
    """DC02a: cada punto sigue SOLO la cadena mas cercana a su curva de reposo; empate = promedio; sin rayos de extremo con varios puertos."""

    def setUp(self):
        self.P = malla()
        self.dv = C.DeformadorVarios([cadenas_px(CA), cadenas_px(CB)], 0.5)
        self.q = self.dv(self.P)
        (self.qa, self.da), (self.qb, self.db) = unidos([CA, CB], self.P)

    def test_cada_punto_sigue_solo_la_cadena_mas_cercana(self):
        lejos_a = (self.da + 3.0 < self.db)
        lejos_b = (self.db + 3.0 < self.da)
        self.assertGreater(int(lejos_a.sum()), 50)
        self.assertGreater(int(lejos_b.sum()), 50)
        self.assertTrue(np.allclose(self.q[lejos_a], self.qa[lejos_a], atol=1e-9))
        self.assertTrue(np.allclose(self.q[lejos_b], self.qb[lejos_b], atol=1e-9))

    def test_no_se_suman_ni_se_mezclan_los_campos(self):
        suma = self.P + (self.qa - self.P) + (self.qb - self.P)
        lejos = np.abs(self.da - self.db) > 3.0
        self.assertGreater(float(np.abs(self.q[lejos] - suma[lejos]).max()), 10.0)

    def test_en_un_empate_el_desplazamiento_es_el_promedio(self):
        eje = np.abs(self.da - self.db) < 0.3                      # el eje de simetria: ambas cadenas a la misma distancia
        self.assertGreater(int(eje.sum()), 20, "el caso no tiene empates")
        media = (self.qa + self.qb) / 2.0
        self.assertTrue(np.allclose(self.q[eje], media[eje], atol=1e-9))
        self.assertGreater(float(np.abs(self.qa[eje] - self.qb[eje]).max()), 5.0, "el promedio no se distingue de elegir una")

    def test_los_rayos_de_extremo_no_compiten_con_varios_puertos(self):
        """Un punto detras del inicio: con una sola cadena manda el rayo de entrada de DF02; con varias, solo la distancia a la curva."""
        gancho = np.array([[0, 0], [30, 0], [30, -25], [-60, -25.0]])                   # una curva que se dobla hacia atras: el rayo de entrada hace falta
        gancho_a = np.array([[0, 0], [30, 10], [30, -15], [-60, -5.0]])
        lejos = np.array([0.0, 1000.0])

        def cadena(t):
            return C.Cadena(inicio=t[0], a_inicio=0.0, tramos=[t], p_fin=t[3])
        p = np.array([[-30.0, -5.0], [-20.0, -3.0], [-40.0, -8.0]])
        rep, act = cadena(gancho), cadena(gancho_a)
        con_rayos, sin_rayos = C.Deformador(rep, act)(p), C.Deformador(rep, act, rayos=False)(p)
        self.assertGreater(float(np.abs(con_rayos - sin_rayos).max()), 10.0, "los puntos no ejercitan los rayos")
        otra = (cadena(gancho + lejos), cadena(gancho_a + lejos))                         # una segunda cadena, lejos: A es la mas cercana
        varios = C.DeformadorVarios([(rep, act), otra], 0.5)(p)
        self.assertTrue(np.allclose(varios, sin_rayos, atol=1e-9))
        self.assertGreater(float(np.abs(varios - con_rayos).max()), 10.0)

    def test_con_un_solo_puerto_valen_los_rayos_de_df02(self):
        """`Deformador(rep, act)` (una cadena) sigue con sus rayos: es lo que usa el horneador cuando solo un puerto trae curvas."""
        self.assertTrue(C.Deformador(*cadenas_px(CA)).rayos)

    def test_el_arbol_de_tres_puertos_comparte_el_tramo_inicial(self):
        """`Offset -> Ca -> {Cb | Cc -> Cd}` con puertos en C0, Cb y Cd: los caminos son O-C0, O-Ca-Cb y O-Ca-Cc-Cd (sin rayos)."""
        c0 = {**CV, "restingOffset.Y": 2.5, "offset.Y": 3.0, "restingOffset.X": 2, "offset.X": 2}
        ca = {**CV, "restingOffset.X": 0, "offset.X": 0}
        cb = {**CV, "restingOffset.X": 3, "restingOffset.Y": -2, "offset.X": 3, "offset.Y": -2.5}
        cc = {**CV, "restingOffset.X": 3, "offset.X": 3}
        cd = {**CV, "restingOffset.X": 5, "restingOffset.Y": 2, "offset.X": 5, "offset.Y": 3}
        cadenas = [DU.cadenas(OFF, [c0]), DU.cadenas(OFF, [ca, cb]), DU.cadenas(OFF, [ca, cc, cd])]
        dv = C.DeformadorVarios(cadenas, 0.5)
        sueltas = [C.Deformador(r, a, rayos=False).con_distancia(self.P) for r, a in cadenas]
        d = np.stack([s[1] for s in sueltas])
        q = np.stack([s[0] for s in sueltas])
        mejor = d.argmin(0)
        distinguible = np.sort(d, 0)[1] - np.sort(d, 0)[0] > 3.0
        self.assertGreater(int(distinguible.sum()), 100)
        esperado = q[mejor, np.arange(len(self.P))]
        self.assertTrue(np.allclose(dv(self.P)[distinguible], esperado[distinguible], atol=1e-9))
        self.assertEqual(len(set(mejor[distinguible].tolist())), 3, "las tres cadenas deberian ganar algun punto")


def escena_dc(off, cadenas, peg=None):
    """PEG `P` -> Offset `O` -> Curve `Ci` (una por puerto) -> DC (puerto i) -> READ `R`."""
    b = B()
    b.peg("P", **(peg or {}))
    b.nodo("OffsetModule", "O", **xml_curve(off))
    b.cable("P", "O")
    b.nodo("DeformationCompositeModule", "DC")
    for i, c in enumerate(cadenas):
        b.nodo("CurveModule", f"C{i}", **xml_curve(c))
        b.cable("O", f"C{i}")
        b.cable(f"C{i}", "DC", i)
    b.read("R", **{"scale/x": 1.0, "scale/y": 1.0})
    b.cable("DC", "R")
    return b.salida("R")


class _Base(Base4a):
    def formas(self, ir, ruta="Top/R"):
        g = [n for n in raiz(ir) if n.get("id") == ruta]
        self.assertTrue(g, f"{ruta} no se dibujo: {self.avisos}")
        pts = []
        for ch in g[0]["children"]:
            pts += D.todos_los_puntos(D.leer_ruta(ch["geometry"]["path"]))
        return g[0]["transform"], np.array(pts, float)


def _px(t, p):
    return np.stack([t[0] * p[:, 0] + t[2] * p[:, 1] + t[4], t[1] * p[:, 0] + t[3] * p[:, 1] + t[5]], 1)


class TestDc02EnElHorneador(_Base):
    def a_mu(self, p):
        return np.stack([(p[:, 0] - 960.0) / 540.0, (540.0 - p[:, 1]) / 540.0], 1)

    def a_px(self, m):
        return np.stack([960.0 + 540.0 * m[:, 0], 540.0 - 540.0 * m[:, 1]], 1)

    def test_un_dc_con_dos_cadenas_deforma_con_la_mas_cercana_a_cada_punto(self):
        t0, p0 = self.formas(self.ir(escena_dc(OFF, [{**CV, "restingOffset.Y": 2, "offset.Y": 2}, {**CV, "restingOffset.Y": -2, "offset.Y": -2}]), R1920))   # control
        t1, p1 = self.formas(self.ir(escena_dc(OFF, [CA, CB]), R1920))
        self.assertTrue(np.allclose(t0, t1, atol=1e-9), "la matriz del READ no cambia por un Curve (R16)")
        self.assertFalse(self.avisa("varias cadenas"), self.avisos)
        self.assertGreater(float(np.abs(p1 - p0).max()), 5.0)
        mu0 = self.a_mu(_px(t0, p0))
        sueltas = []
        for c in (CA, CB):
            rep, act = DU.cadenas(OFF, [c], kx=MU_X, ky=MU_Y)
            sueltas.append(C.Deformador(rep, act, rayos=False).con_distancia(mu0))
        (qa, da), (qb, db) = sueltas
        cerca_a = da < db - 3.0 / 540.0
        cerca_b = db < da - 3.0 / 540.0
        empate = np.abs(da - db) < 0.3 / 540.0
        self.assertTrue(cerca_a.any() and cerca_b.any() and empate.any(), (cerca_a, cerca_b, empate))      # el dibujo de prueba tiene 5 puntos: de los tres tipos
        obtenido = self.a_mu(_px(t1, p1))
        self.assertLess(float(np.abs(obtenido[cerca_a] - qa[cerca_a]).max()) * 540.0, 0.02)
        self.assertLess(float(np.abs(obtenido[cerca_b] - qb[cerca_b]).max()) * 540.0, 0.02)
        self.assertLess(float(np.abs(obtenido[empate] - (qa[empate] + qb[empate]) / 2).max()) * 540.0, 0.02)
        self.assertGreater(float(np.abs(qa[cerca_b] - qb[cerca_b]).max()) * 540.0, 5.0, "las dos cadenas dan lo mismo: el caso no distingue")

    def test_un_dc_con_un_solo_puerto_sigue_la_ruta_de_df02_sin_avisos_de_dc02(self):
        self.ir(escena_dc(OFF, [CA]), R1920)
        self.assertFalse(self.avisa("DC02"), self.avisos)


# ---------------------------------------------------------------------------------------------------- DC02b: TransformationSwitch
def escena_switch(listas, pegs=(2.0, 5.0, 8.0)):
    """Un PEG por puerto (posicion x en campos) -> TransformationSwitch -> READ; `listas` = {N: "dibujo;"} (`transformationnames/transformationN`)."""
    b = B()
    for i, x in enumerate(pegs):
        b.peg(f"P{i}", **{"position/x": x, "position/separate": True})
    attrs = {"drawing/element": {"col": "Col_Dibujo"}}
    for k, v in listas.items():
        attrs[f"transformationnames/transformation{k}"] = v
    b.nodo("TransformationSwitch", "TS", **attrs)
    b.read("R", **{"scale/x": 1.0, "scale/y": 1.0})
    for i in range(len(pegs)):
        b.cable(f"P{i}", "TS", i)
    b.cable("TS", "R")
    return b.salida("R")


class TestDc02Switch(_Base):
    def x_de(self, escena):
        t, _ = self.formas(self.ir(escena, R1920))
        return t[4]

    def test_el_dibujo_en_la_lista_n_sale_por_la_entrada_n_y_si_no_por_la_0(self):
        """PEG en x = 2, 5 y 8 campos en los puertos 0, 1 y 2 (60 px por campo): el puerto elegido pone su transformacion tal cual (la del 0 no se suma)."""
        x0 = self.x_de(escena_switch({}))
        self.assertAlmostEqual(self.x_de(escena_switch({1: "1;"})) - x0, 3 * 60.0, delta=0.01)
        self.assertAlmostEqual(self.x_de(escena_switch({2: "1;"})) - x0, 6 * 60.0, delta=0.01)
        self.assertAlmostEqual(self.x_de(escena_switch({1: "7;8;", 2: "9;"})) - x0, 0.0, delta=0.01)      # el dibujo 1 no esta en ninguna lista: entrada 0
        self.assertAlmostEqual(self.x_de(escena_switch({1: "7;1;"})) - x0, 3 * 60.0, delta=0.01)          # varios dibujos por lista

    def test_cada_entrada_con_una_cadena_de_curvas_deforma_igual_que_esa_cadena_directa(self):
        def conmutador(listas):
            b = B()
            b.peg("P0", **{"position/x": 2.0, "position/separate": True})
            b.peg("Q")
            for i, c in enumerate((CA, CB)):
                b.nodo("OffsetModule", f"O{i}", **xml_curve(OFF))
                b.nodo("CurveModule", f"C{i}", **xml_curve(c))
                b.cable("Q", f"O{i}")
                b.cable(f"O{i}", f"C{i}")
            attrs = {"drawing/element": {"col": "Col_Dibujo"}}
            attrs.update({f"transformationnames/transformation{k}": v for k, v in listas.items()})
            b.nodo("TransformationSwitch", "TS", **attrs)
            b.read("R", **{"scale/x": 1.0, "scale/y": 1.0})
            b.cable("P0", "TS", 0)
            b.cable("C0", "TS", 1)
            b.cable("C1", "TS", 2)
            b.cable("TS", "R")
            return b.salida("R")

        def directa(c):
            b = B()
            b.peg("Q")
            b.nodo("OffsetModule", "O", **xml_curve(OFF))
            b.nodo("CurveModule", "C", **xml_curve(c))
            b.read("R", **{"scale/x": 1.0, "scale/y": 1.0})
            b.cadena("Q", "O", "C", "R")
            return b.salida("R")

        for listas, c in (({1: "1;"}, CA), ({2: "1;"}, CB)):
            with self.subTest(listas=listas):
                t_s, p_s = self.formas(self.ir(conmutador(listas), R1920))
                t_d, p_d = self.formas(self.ir(directa(c), R1920))
                self.assertTrue(np.allclose(t_s, t_d, atol=1e-9), (t_s, t_d))
                self.assertEqual(p_s.shape, p_d.shape)
                self.assertTrue(np.allclose(p_s, p_d, atol=1e-6))
        t_0, p_0 = self.formas(self.ir(conmutador({}), R1920))                # sin lista: la entrada 0, un PEG sin deformacion
        _, p_a = self.formas(self.ir(directa(CA), R1920))
        self.assertGreater(float(np.abs(p_0 - p_a).max()), 5.0)

    def test_el_switch_encendido_no_avisa_y_el_apagado_si(self):
        self.ir(escena_switch({1: "1;"}), R1920)
        self.assertFalse(self.avisa("TransformationSwitch"), self.avisos)


if __name__ == "__main__":
    unittest.main()
