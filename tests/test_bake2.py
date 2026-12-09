"""Horneador v2 (Paso 3a): camara -> px (C01-C04), apilado (Z01, Z02) y COLOR_CARD (CC01) sobre escenas sinteticas.

Los valores esperados son las medidas de Harmony de la entrega del Paso 3a (centroides de manchas en px, color de pixel); cada prueba
cita la regla. Las que dibujan necesitan el binario `pegcraft-render` y se saltan sin el.

    python -m unittest discover -s tests -p "test_bake2.py"      (con un Python que tenga numpy y Pillow)
"""
import json
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import bake2_util as U  # noqa: E402

from pegcraft import config  # noqa: E402
from pegcraft.bake2 import hornear  # noqa: E402

TOL_PX = 3.0      # error declarado de la medida de Sala A: <= 2,57 px por la rasterizacion de la linea fina (C01)


def _aplanar(nodos):
    for n in nodos:
        yield n
        yield from _aplanar(n.get("children", []))


class Base(unittest.TestCase):
    def setUp(self):
        self._t = tempfile.TemporaryDirectory()
        self.dir = Path(self._t.name)
        self.addCleanup(self._t.cleanup)
        self._n = 0

    def ir(self, spec, resolucion=None, f=1, **kw):
        self._n += 1
        ruta = U.escribir_escena(self.dir / ("e%d" % self._n), spec, resolucion)
        h = hornear(ruta, f, **kw)
        self.ultimo = h
        return h.scene_ir

    def assertCentros(self, ir, esperado, tol=TOL_PX):
        got = U.centros(ir)
        for m, (ex, ey) in esperado.items():
            self.assertAlmostEqual(got[m][0], ex, delta=tol, msg=m)
            self.assertAlmostEqual(got[m][1], ey, delta=tol, msg=m)

    def render(self, spec, salida=None, bg="gris"):
        ruta = U.escribir_escena(self.dir / "r", spec)
        png = self.dir / "o.png"
        cmd = [sys.executable, "-m", "pegcraft", "ver", str(ruta), "1", "-o", str(png), "--motor", "v2", "--bg", bg]
        if salida:
            cmd += ["--nodo-salida", salida]
        r = subprocess.run(cmd, capture_output=True, text=True, cwd=str(U.RAIZ))
        self.assertEqual(r.returncode, 0, r.stderr)
        return png


class TestCamaraC01(Base):
    # Valores: medicion_C01.json (c01_pos, c04_m_169, c04_r_1280x720, c02_camara_peg); centroides de M0, M1, M2 en px.
    def test_posicion_y_z_de_la_cadena(self):
        casos = [
            ({}, {"M0": (952.92, 536.49), "M1": (1130.71, 533.65), "M2": (948.80, 420.59)}),                       # C01: 60 px/campo en x, 45 en y
            ({"position/x": -6.0}, {"M0": (592.92, 536.49), "M1": (770.71, 533.65), "M2": (588.80, 420.59)}),
            ({"position/y": -3.0}, {"M0": (952.92, 671.49), "M1": (1130.71, 668.65), "M2": (948.80, 555.59)}),
            ({"position/z": 6.0}, {"M0": (948.79, 529.54), "M1": (1301.34, 526.25), "M2": (935.17, 297.57)}),      # z = 6 -> x2 (12/(12-6))
            ({"position/z": -6.0}, {"M0": (955.12, 538.05), "M1": (1072.92, 536.49), "M2": (953.42, 459.80)}),    # z = -6 -> x0,6667
        ]
        for peg, esp in casos:
            with self.subTest(peg=peg):
                self.assertCentros(self.ir(U.spec_marcadores(peg=peg)), esp)

    def test_camara_movida_por_su_peg(self):
        # c02_camara_peg cuadro 2: la camara a +3 en x desplaza la imagen -180 px; cuadro 3: (-3, 2) -> +180, +90 (con z de P = 0, 3 y 0).
        self.assertCentros(self.ir(U.spec_marcadores(cam_peg={"position/x": 3.0})), {"M0": (772.92, 536.49), "M1": (950.71, 533.65)})
        self.assertCentros(self.ir(U.spec_marcadores(cam_peg={"position/x": -3.0, "position/y": 2.0})), {"M0": (1132.92, 626.49), "M2": (1128.80, 510.59)})

    def test_camara_declarada_o_no(self):
        # C01 trampa 2: un nodo CAMERA solo cuenta si la escena lo declara; si no, camara de omision (y aviso).
        spec = U.spec_marcadores(cam_peg={"position/x": 3.0}, camara_declarada=False)
        self.assertCentros(self.ir(spec), {"M0": (952.92, 536.49)})
        self.assertTrue(any("no declara camera" in a for a in self.ultimo.avisos))

    def test_camara_de_omision_equivale_a_offset_z_nz(self):
        # C01: offset.z = nZ se ve identica a la camara de omision.
        a = U.centros(self.ir(U.spec_marcadores()))
        b = U.centros(self.ir(U.spec_marcadores(cam_attrs={"offset/z": 12})))
        self.assertEqual(a, b)

    def test_metricas_16_9_con_pivote_implicito_c02(self):
        # c04_m_169_24_24_12 cuadro 1: c_x = 16*9/16 - 12 = -3 campos; los READ salen corridos -3 * 60 * (3/4 de aspecto) px: M0 en 775,89.
        # La serie fijo el fov por scripting (41,112): fovFit distinto de Vertical/Horizontal -> t = tan(fov/2) (C01).
        m = {"unitAspectRatioX": 16, "unitAspectRatioY": 9}
        res = {"fovFit": "FovFijo", "fov": "41.112"}
        self.assertCentros(self.ir(U.spec_marcadores(metrics=m), resolucion=res), {"M0": (775.89, 535.86), "M1": (954.65, 533.57), "M2": (770.71, 449.81)})

    def test_resolucion_1280x720(self):
        # c04_r_1280x720: VerticalFitFov -> 720/24 = 30 px por campo en y; la imagen se centra en (640, 360).
        self.assertCentros(self.ir(U.spec_marcadores(), resolucion=(1280, 720)), {"M0": (635.12, 358.05), "M1": (752.92, 356.49), "M2": (633.42, 279.80)})
        self.assertEqual(self.ultimo.scene_ir["canvas"]["width"], 1280)

    def test_sesgo_c04(self):
        # c09_sesgo cuadro 5 (sesgo 45 del PEG, K(theta)) y cuadro 8 (sesgo 20, giro -40, escala 1,5 x 0,8).
        self.assertCentros(self.ir(U.spec_marcadores(peg={"skew": 45.0})), {"M0": (956.44, 536.91), "M1": (1136.10, 534.28), "M2": (1035.89, 452.62)})
        peg = {"skew": 20.0, "rotation/anglez": -40.0, "scale/x": 1.5, "scale/y": 0.8}
        self.assertCentros(self.ir(U.spec_marcadores(peg=peg)), {"M0": (956.31, 532.61), "M1": (1161.16, 702.37), "M2": (1030.39, 480.11)})


class TestRecorteC03(Base):
    def _n_capas(self, offset_z):
        spec = U.spec_plana({"A": {"puerto": 0, "offset_z": offset_z, "color": (200, 100, 50, 255)}})
        return sum(1 for n in _aplanar(self.ir(spec)["layers"]) if n["type"] == "shape")

    def test_limites_de_la_tarjeta(self):
        # C03 / CC01 5: visible con prof = 12 - offsetZ en [0, 1000]: 12,0 si; 12,001 no; -988 si; -989 no.
        for oz, visible in ((12.0, True), (12.001, False), (-988.0, True), (-989.0, False), (-12.0, True)):
            with self.subTest(offsetZ=oz):
                self.assertEqual(self._n_capas(oz), 1 if visible else 0)

    def test_read_detras_de_la_camara_no_se_dibuja(self):
        # C03: READ con prof <= 0 no se dibuja (z de P = 12 deja a los marcadores en el plano de la camara).
        self.assertEqual(U.centros(self.ir(U.spec_marcadores(peg={"position/z": 12.0}))), {})
        self.assertGreaterEqual(self.ultimo.resumen["recortados_por_profundidad"], 3)
        self.assertEqual(len(U.centros(self.ir(U.spec_marcadores(peg={"position/z": 11.9})))), 3)       # prof = 0,1: visible (ampliado)


class TestApiladoZ01(Base):
    def _frente(self, cartas):
        return U.frente(self.ir(U.spec_plana(cartas)))

    def test_mayor_z_delante_sea_cual_sea_el_puerto(self):
        import itertools
        zs = {"A": 0.5, "B": 0.0, "C": -0.5}
        for perm in itertools.permutations("ABC"):                      # Z01 1: 6 permutaciones de puertos, gana A (z 0,5)
            cartas = {n: {"z": zs[n], "puerto": i} for i, n in enumerate(perm)}
            with self.subTest(puertos=perm):
                self.assertEqual(self._frente(cartas), "CA")

    def test_igual_z_gana_el_puerto_mayor(self):
        import itertools
        for perm in itertools.permutations("ABC"):                      # Z01 2: en las seis, la carta del puerto 2 queda arriba
            cartas = {n: {"z": 0.0, "puerto": i} for i, n in enumerate(perm)}
            with self.subTest(puertos=perm):
                self.assertEqual(self._frente(cartas), "C" + perm[2])

    def test_umbral_de_empate(self):
        # Z01 3: A (puerto 0) mas cerca que B (puerto 1) por eps campos; en 4:3 24 24 12 KZ = 2/9: 3,3e-5 empata (gana B), 3,4e-5 decide la Z (A).
        for eps, esperado in ((3.3e-5, "CB"), (3.4e-5, "CA"), (1e-3, "CA"), (0.0, "CB")):
            with self.subTest(eps=eps):
                self.assertEqual(self._frente({"A": {"z": eps, "puerto": 0}, "B": {"z": 0.0, "puerto": 1}}), esperado)

    def test_la_z_de_la_cadena_es_la_suma(self):
        # Z01 4: A bajo PEG(0,2) -> PEG(0,2) (0,4) contra B a 0,3 gana A; contra 0,5 gana B; (0,3, -0,3) = 0 contra 0 empata y gana el puerto mayor.
        for cadena, zb, esperado in (([0.2, 0.2], 0.3, "CA"), ([0.2, 0.2], 0.5, "CB"), ([0.3, -0.3], 0.0, "CB")):
            with self.subTest(cadena=cadena, zb=zb):
                self.assertEqual(self._frente({"A": {"cadena": cadena, "puerto": 0}, "B": {"z": zb, "puerto": 1}}), esperado)


class TestComposites(Base):
    # Z02 con las cartas A (z 0,5, puerto 0), B (z -0,5, puerto 1) en el composite interior y C (z 0) afuera.
    INT = {"A": {"z": 0.5, "puerto": 0}, "B": {"z": -0.5, "puerto": 1}}

    def _frente(self, modo, output_z, fuera_puerto_k1=0, apagar=False):
        fuera = {"puerto_k1": fuera_puerto_k1, "carta": {"z": 0.0, "puerto": 1 - fuera_puerto_k1}}
        return U.frente(self.ir(U.spec_anidada(self.INT, modo, output_z, fuera, apagar)))

    def test_bitmap_lleva_la_z_de_salida(self):
        # Z02: LEFTMOST -> Z del puerto 1 (B, -0,5): el interior queda detras de C; RIGHTMOST -> Z del puerto 0 (A, 0,5): delante.
        for ip in (0, 1):
            self.assertEqual(self._frente("compositeBitmap", "LEFTMOST", ip), "CC")
            self.assertEqual(self._frente("compositeBitmap", "RIGHTMOST", ip), "CA")

    def test_passthrough_ordena_con_todas_las_demas(self):
        # Z02: disuelto, manda la Z propia de cada carta: A (0,5) arriba en cualquier disposicion.
        for ip in (0, 1):
            self.assertEqual(self._frente("compositePassthrough", "LEFTMOST", ip), "CA")

    def test_passthrough_en_empate_decide_el_camino_de_puertos(self):
        nodos = {"A": {"z": 0.0, "puerto": 0}, "B": {"z": 0.0, "puerto": 1}}
        for ip, esperado in ((0, "CC"), (1, "CB")):     # exterior: C en el puerto 1-ip; el interior en ip: gana el puerto exterior mayor, luego el interior
            fuera = {"puerto_k1": ip, "carta": {"z": 0.0, "puerto": 1 - ip}}
            self.assertEqual(U.frente(self.ir(U.spec_anidada(nodos, "compositePassthrough", "LEFTMOST", fuera))), esperado)

    def test_bitmap_con_z_empatada_decide_el_puerto_exterior(self):
        nodos = {"A": {"z": 0.0, "puerto": 0}, "B": {"z": 0.0, "puerto": 1}}
        for ip, esperado in ((0, "CC"), (1, "CB")):
            fuera = {"puerto_k1": ip, "carta": {"z": 0.0, "puerto": 1 - ip}}
            self.assertEqual(U.frente(self.ir(U.spec_anidada(nodos, "compositeBitmap", "LEFTMOST", fuera))), esperado)

    def test_composite_apagado_sale_vacio(self):
        spec = U.spec_plana({"A": {"puerto": 0}, "B": {"puerto": 1}, "C": {"puerto": 2}}, apagado=True)
        self.assertEqual(self.ir(spec)["layers"], [])                      # Z02: alfa 0 en todo el lienzo
        spec = U.spec_plana({"A": {"puerto": 0}, "B": {"puerto": 1}, "C": {"puerto": 2}})
        self.assertEqual(U.frente(self.ir(spec)), "CC")                    # control encendido: la del puerto 2

    def test_modo_desconocido_se_lee_como_bitmap(self):
        fuera = {"puerto_k1": 0, "carta": {"z": 0.0, "puerto": 1}}
        self.assertEqual(U.frente(self.ir(U.spec_anidada(self.INT, "compositePassThrough", "LEFTMOST", fuera))), "CC")


class TestColorCard(Base):
    def _rgba(self, cartas, extra=None):
        if not U.HAY_EXE:
            self.skipTest("falta el binario pegcraft-render")
        spec = U.spec_plana(cartas, extra)
        return U.pixel(self.render(spec, "Top/W", "transparente"), 960, 540)

    def test_color_exacto_y_cobertura_total(self):
        # CC01 1-2: (200,100,50,128) sin premultiplicar sobre todo el lienzo; el centro y una esquina valen lo mismo.
        c = {"A": {"puerto": 0, "color": (200, 100, 50, 128)}}
        if not U.HAY_EXE:
            self.skipTest("falta el binario pegcraft-render")
        png = self.render(U.spec_plana(c), "Top/W", "transparente")
        for xy in ((960, 540), (0, 0), (1919, 1079)):
            px = U.pixel(png, *xy)
            for a, b in zip(px, (200, 100, 50, 128)):
                self.assertAlmostEqual(a, b, delta=1)

    def test_over_sobre_lo_de_atras(self):
        # CC01 3: azul opaco con roja alfa 64 encima -> (64, 0, 191, 255); dos cartas alfa 128 (azul abajo) -> (170, 0, 85, 192).
        px = self._rgba({"C": {"puerto": 0, "color": (0, 0, 255, 255)}, "A": {"puerto": 1, "color": (255, 0, 0, 64)}})
        for a, b in zip(px, (64, 0, 191, 255)):
            self.assertAlmostEqual(a, b, delta=1)
        px = self._rgba({"C": {"puerto": 0, "color": (0, 0, 255, 128)}, "A": {"puerto": 1, "color": (255, 0, 0, 128)}})
        for a, b in zip(px, (170, 0, 85, 192)):
            self.assertAlmostEqual(a, b, delta=1)

    def test_no_la_modifican_posicion_escala_ni_giro_de_su_peg(self):
        spec = U.spec_plana({"A": {"puerto": 0, "color": (200, 100, 50, 255)}})
        for n in spec["nodos"]:
            if n["nombre"] == "PA0":
                n["attrs"].update({"position/x": 5.0, "scale/x": 0.1, "scale/y": 0.1, "rotation/anglez": 30.0})
        ir = self.ir(spec)
        self.assertEqual(ir["layers"][0]["children"][0]["geometry"]["rect"], {"x": 0, "y": 0, "width": 1920, "height": 1080})

    def test_lugar_en_el_apilado_con_un_read(self):
        # CC01 4: READ en el puerto 0 y tarjeta (offsetZ 0) en el puerto 1 -> gana la tarjeta; al reves, el READ; con el READ 0,001 mas cerca, el READ.
        def escena(read_puerto, z_read):
            spec = U.spec_marcadores()
            nodos, enl = U.spec_cartas({"A": {"puerto": 0, "offset_z": 0.0}})
            spec["nodos"] = [n for n in spec["nodos"] if n["nombre"] not in ("M1", "M2", "Composite")] + nodos
            spec["nodos"].append({"tipo": "COMPOSITE", "nombre": "K"})
            spec["nodos"].append({"tipo": "WRITE", "nombre": "W"})
            for n in spec["nodos"]:
                if n["nombre"] == "M0":
                    n["attrs"]["offset/z"] = z_read
            spec["enlaces"] = [{"origen": "P", "destino": "M0"}, {"origen": "M0", "destino": "K", "puerto_destino": read_puerto},
                               {"origen": "CA", "destino": "K", "puerto_destino": 1 - read_puerto}, {"origen": "K", "destino": "W"}] + enl
            return U.frente(self.ir(spec))
        self.assertEqual(escena(0, 0.0), "CA")
        self.assertEqual(escena(1, 0.0), "M0")
        self.assertEqual(escena(0, 0.001), "M0")


class TestAvisosYCli(Base):
    def test_lo_no_soportado_se_avisa(self):
        spec = U.spec_marcadores()
        spec["nodos"].append({"tipo": "CurveModule", "nombre": "Curva"})      # el CUTTER es del 3b y el GLOW del 3c; los deformadores son del paso 4
        spec["enlaces"] = [e for e in spec["enlaces"] if e["origen"] != "M0"] + [
            {"origen": "M0", "destino": "Curva"}, {"origen": "Curva", "destino": "Composite", "puerto_destino": 0}]
        self.ir(spec)
        self.assertTrue(any(a.startswith("CurveModule") and "4b" in a for a in self.ultimo.avisos), self.ultimo.avisos)

    def test_sin_salida_es_error_claro(self):
        spec = U.spec_marcadores()
        spec["nodos"] = [n for n in spec["nodos"] if n["tipo"] != "DISPLAY"]
        spec["enlaces"] = [e for e in spec["enlaces"] if e["destino"] != "Pantalla"]
        with self.assertRaises(ValueError):
            self.ir(spec)

    def test_cli_motor_v2_no_escribe_junto_a_la_escena(self):
        if not U.HAY_EXE:
            self.skipTest("falta el binario pegcraft-render")
        ruta = U.escribir_escena(self.dir / "c", U.spec_marcadores())
        antes = sorted(p.name for p in ruta.parent.rglob("*"))
        out = self.dir / "fuera" / "o.png"
        r = subprocess.run([sys.executable, "-m", "pegcraft", "ver", str(ruta), "1", "-o", str(out), "--motor", "v2"],
                           capture_output=True, text=True, cwd=str(U.RAIZ))
        self.assertEqual(r.returncode, 0, r.stderr)
        self.assertTrue(out.is_file())
        self.assertEqual(sorted(p.name for p in ruta.parent.rglob("*")), antes)

    def test_el_motor_por_omision_es_v2_y_v1_esta_retirado(self):
        r = subprocess.run([sys.executable, "-m", "pegcraft", "hornear", "x.xstage", "1", "salida", "--motor", "v1"], capture_output=True, text=True, cwd=str(U.RAIZ))
        self.assertEqual(r.returncode, 2, r.stderr)
        self.assertIn("se retiro", r.stderr)
        r = subprocess.run([sys.executable, "-m", "pegcraft", "hornear", "--help"], capture_output=True, text=True, cwd=str(U.RAIZ))
        self.assertIn("--motor MOTOR", r.stdout)


class TestRasterC01(Base):
    def test_el_rectangulo_cae_donde_mide_harmony(self):
        # Centroide del PNG renderizado de M0 (c01_pos cuadro 1: 952,92; 536,49) dentro del error declarado.
        if not U.HAY_EXE:
            self.skipTest("falta el binario pegcraft-render")
        import numpy as np
        from PIL import Image
        png = self.render(U.spec_marcadores(), "Top/Pantalla", "transparente")
        a = np.asarray(Image.open(png).convert("RGBA"), dtype=float)[510:560, 920:990, 3]     # M0: caja medida 930..977 x 518..553
        ys, xs = np.indices(a.shape)
        cx, cy = 920 + (xs * a).sum() / a.sum() + 0.5, 510 + (ys * a).sum() / a.sum() + 0.5
        self.assertAlmostEqual(cx, 952.92, delta=TOL_PX)
        self.assertAlmostEqual(cy, 536.49, delta=TOL_PX)


if __name__ == "__main__":
    unittest.main()
