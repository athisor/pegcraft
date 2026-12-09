"""Horneador v2, Paso 4a: `OffsetModule` rigido (DF01) y la correccion del giro del PEG sobre el BurnIn (BI03).

Fixtures 100 % sinteticos (generador de `sightread/sintetico`). Los valores esperados son los de la entrega de Harmony del paso 4 (DF01: angulo de
23,413 grados con 30 nominales, pivote en el reposo, 60 x 45 px por campo) y de la correccion de BI03 (centro 640,9 / 721,3 -> 774,7 / 856,1 con `angle` 30,
etc.); las formulas de las pruebas estan escritas aparte del codigo bajo prueba, en px del lienzo y hacia abajo, como las da la regla. Cada prueba cita su id.

    python -m unittest discover -s tests -p "test_bake2_4a.py"
"""
import math
import os
import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import bake2_util as U  # noqa: E402,F401
from test_bake2_3b import B, Base  # noqa: E402,F401
from test_bake2_3c import Base3c, R1920, _burnin, _fuente_de_juguete, con_camara, raiz  # noqa: E402

from pegcraft.bake2 import deformadores as DF, texto as T  # noqa: E402

CX, CY = 960.0, 540.0


def aplicar(t, x, y):
    return (t[0] * x + t[2] * y + t[4], t[1] * x + t[3] * y + t[5])


def angulo(t):
    """Angulo del primer eje de una transformacion de scene_ir (antihorario visible, y hacia abajo)."""
    return math.degrees(math.atan2(-t[1], t[0]))


def df01_px(p, reposo, reposo_o, offset, o):
    """DF01 tal como la da la regla, en px del lienzo (y hacia abajo), 1920x1080, metricas por omision: 60 y 45 px por campo."""
    pr = (CX + 60 * reposo[0], CY - 45 * reposo[1])
    d = (60 * (offset[0] - reposo[0]), -45 * (offset[1] - reposo[1]))
    phi = lambda g: math.degrees(math.atan2(45 * math.sin(math.radians(g)), 60 * math.cos(math.radians(g))))      # noqa: E731
    th = math.radians(phi(o) - phi(reposo_o))
    dx, dy = p[0] - pr[0], p[1] - pr[1]
    return (pr[0] + d[0] + dx * math.cos(th) + dy * math.sin(th), pr[1] + d[1] - dx * math.sin(th) + dy * math.cos(th))      # antihorario visible, y abajo


def escena_df(reposo=(0, 0), reposo_o=0, offset=(0, 0), o=0, curve=True, dc=True, off_apagado=False, peg=None, read=None):
    """PEG -> OffsetModule -> [CurveModule] -> [DeformationCompositeModule] -> READ -> salida."""
    b = B()
    b.peg("P", **(peg or {}))
    b.nodo("OffsetModule", "O", off=off_apagado, **{"restingOffset/x": reposo[0], "restingOffset/y": reposo[1], "restingOrientation": reposo_o,
                                                     "offset/x": offset[0], "offset/y": offset[1], "orientation": o})
    cadena = ["P", "O"]
    if curve:
        b.nodo("CurveModule", "C")
        cadena.append("C")
    if dc:
        b.nodo("DeformationCompositeModule", "DC")
        cadena.append("DC")
    b.read("R", **(read or {}))
    cadena.append("R")
    b.cadena(*cadena)
    b.salida("R")
    return b


class Base4a(Base3c):
    def transf(self, b, res=R1920, **kw):
        ir = self.ir(b, res, **kw)
        grupos = [n for n in raiz(ir) if n.get("id") == "Top/R"]
        return grupos[0]["transform"] if grupos else None

    def control(self):
        """El mismo READ sin ningun deformador (PEG -> READ)."""
        b = B()
        b.peg("P")
        b.read("R")
        b.cable("P", "R")
        b.salida("R")
        return self.transf(b)

    def assertPunto(self, a, b, tol=0.05, msg=None):
        self.assertAlmostEqual(a[0], b[0], delta=tol, msg=msg)
        self.assertAlmostEqual(a[1], b[1], delta=tol, msg=msg)

    def comparar(self, reposo, reposo_o, offset, o, **kw):
        """Transforma varios puntos del dibujo con la transformacion horneada y con (control + DF01 en px); deben coincidir."""
        t0 = self.control()
        t = self.transf(escena_df(reposo, reposo_o, offset, o, **kw))
        for q in ((0, 0), (500, 300), (-700, 120), (100, -900)):
            esperado = df01_px(aplicar(t0, *q), reposo, reposo_o, offset, o)
            self.assertPunto(aplicar(t, *q), esperado, msg=f"punto {q}, reposo {reposo}/{reposo_o}, offset {offset}/{o}")
        return t0, t


class TestDF01(Base4a):
    def test_df01_reposo_es_identidad_exacta(self):
        t0, t = self.comparar((-2, 1), 20, (-2, 1), 20)
        self.assertEqual(t, t0)                                          # DF01: con orientacion y offset iguales a su reposo, error 0

    def test_df01_traslacion_60_x_45_px_por_campo(self):
        t0, t = self.comparar((1, 0), 0, (3, 0), 0)                      # medido: tx
        self.assertPunto(aplicar(t, 0, 0), (aplicar(t0, 0, 0)[0] + 120, aplicar(t0, 0, 0)[1]), tol=1e-6)      # +2 campos x = +120 px
        t0, t = self.comparar((1, 0), 0, (1, 2), 0)                      # medido: ty
        self.assertPunto(aplicar(t, 0, 0), (aplicar(t0, 0, 0)[0], aplicar(t0, 0, 0)[1] - 90), tol=1e-6)      # +2 campos y = 90 px hacia arriba (y abajo)

    def test_df01_rotacion_rigida_en_px_con_30_nominales_gira_23_413(self):
        t0, t = self.comparar((1, 0), 0, (1, 0), 30)
        self.assertAlmostEqual(angulo(t) - angulo(t0), 23.413, delta=0.01)       # DF01: no 30 (medido 23,417 a 23,422)
        self.assertAlmostEqual(math.hypot(t[0], t[1]), math.hypot(t0[0], t0[1]), places=9)      # rigida: no cambia la escala
        self.assertAlmostEqual(math.hypot(t[2], t[3]), math.hypot(t0[2], t0[3]), places=9)

    def test_df01_el_pivote_es_la_posicion_de_reposo(self):
        import numpy as np
        for reposo, pivote in (((1, 0), (1020, 540)), ((-2, 1), (840, 495)), ((3, -1), (1140, 585))):       # medidos: 1020/540, 840/495, 1140/585
            t0, t = self.comparar(reposo, 0, reposo, 30)
            # el punto del dibujo que con el control cae en el pivote debe quedar quieto
            m0 = np.array([[t0[0], t0[2]], [t0[1], t0[3]]])
            q = np.linalg.solve(m0, np.array(pivote) - np.array([t0[4], t0[5]]))
            self.assertPunto(aplicar(t, *q), pivote, tol=1e-6)

    def test_df01_la_rotacion_de_reposo_cuenta(self):
        t0, t = self.comparar((-2, 1), 20, (-2, 1), 50)
        self.assertAlmostEqual(angulo(t) - angulo(t0), 26.52, delta=0.01)       # phi(50) - phi(20), medido 26,55; no phi(30) = 23,41

    def test_df01_mezcla_y_angulos_negativos_y_rectos(self):
        self.comparar((-2, 1), 0, (0, 2), 30)                            # medido "mix": offset y rotacion a la vez
        t0, t = self.comparar((0, 0), 0, (0, 0), -45)
        self.assertAlmostEqual(angulo(t) - angulo(t0), -36.87, delta=0.01)
        t0, t = self.comparar((0, 0), 0, (0, 0), 90)
        self.assertAlmostEqual(angulo(t) - angulo(t0), 90.0, delta=0.01)

    def test_df01_sin_curve_aguas_abajo_el_read_no_dibuja(self):
        for kw in ({"curve": False, "dc": False}, {"curve": False, "dc": True}):          # PEG->Offset->READ y PEG->Offset->DC->READ
            ir = self.ir(escena_df((0, 0), 0, (2, 0), 0, **kw), R1920)
            self.assertEqual([n for n in ir["layers"] if "Top/R" in str(n)], [], kw)
            self.assertTrue(self.avisa("DF01: el OffsetModule"), self.avisos)

    def test_df01_offset_apagado_no_se_aplica_ni_apaga_el_dibujo(self):
        t0 = self.control()
        t = self.transf(escena_df((0, 0), 0, (3, 0), 30, off_apagado=True))              # R16: apagado = igual al control
        self.assertEqual(t, t0)

    def test_df01_el_curve_en_reposo_no_avisa_ni_se_pierde(self):
        # Paso 4b: el Curve ya tiene regla (DF02); local y en reposo es la cadena rigida de DF01, sin avisos de "sin regla" ni de "no aplicada"
        self.transf(escena_df((0, 0), 0, (1, 0), 0))
        self.assertFalse(any("CurveModule sin regla" in a or "no aplicada" in a for a in self.avisos), self.avisos)

    def test_df01_orden_respecto_del_peg_es_supuesto_avisado(self):
        self.transf(escena_df((0, 0), 0, (0, 0), 0, peg={"scale/x": 2, "scale/y": 2}))
        self.assertFalse(any("DF01 solo se midio" in a for a in self.avisos), self.avisos)      # Offset en reposo: nada que ordenar
        self.transf(escena_df((0, 0), 0, (2, 0), 0, peg={"scale/x": 2, "scale/y": 2}))
        self.assertTrue(any("DF01 solo se midio" in a for a in self.avisos), self.avisos)
        self.transf(escena_df((0, 0), 0, (2, 0), 0, read={"scale/x": 1.0, "scale/y": 1.0}))      # PEG y READ en la identidad (medido): sin aviso
        self.assertFalse(any("DF01 solo se midio" in a for a in self.avisos), self.avisos)

    def test_df01_zoom_de_camara_y_metricas_fuera_de_lo_medido_avisan(self):
        self.ir(con_camara(escena_df((0, 0), 0, (2, 0), 0), 8), R1920, camara=True)
        self.assertTrue(any("DF01 se midio con la camara de omision" in a for a in self.avisos), self.avisos)
        self.ir(escena_df((0, 0), 0, (2, 0), 0), (1280, 1080))           # W/H distinto de (aX/aY)^2: px por campo en x de la regla != kx H/2
        self.assertTrue(any("DF01 con metricas o resolucion distintas" in a for a in self.avisos), self.avisos)
        self.ir(escena_df((0, 0), 0, (2, 0), 0), R1920)                  # lo medido: sin aviso de metricas
        self.assertFalse(any("DF01 con metricas" in a for a in self.avisos), self.avisos)

    def test_df01_funciones_puras(self):
        self.assertAlmostEqual(DF.fase(30, 2 * 4 / (3 * 24), 2 / 24), 23.413, delta=0.001)
        self.assertEqual(DF.matriz_offset(0.1, 0.1, (1, 2), 15, (1, 2), 15), ((1.0, 0.0, 0.0), (0.0, 1.0, 0.0)))


class TestBI03Giro(Base4a):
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

    def t(self, peg):
        """Transformacion del BurnIn con `peg` sobre su fuente. El generador copia `rotation/anglez` a `angle` (P23: comparten columna): el giro 2D de la regla."""
        ir = self.ir(_burnin(peg=peg), R1920)
        return raiz(ir)[0]["transform"]

    def test_bi03_giro_rigido_del_centro_del_bloque(self):
        # centro del bloque base de la regla (640,9; 721,3) -> `angle` 30: (774,7; 856,1), giro antihorario de 30 grados respecto del centro (error < 1 px)
        p = aplicar(self.t({"rotation/anglez": 30}), 640.9, 721.3)
        self.assertPunto(p, (774.7, 856.1), tol=0.5)
        a = math.radians(30)
        self.assertPunto(p, (CX + (640.9 - CX) * math.cos(a) + (721.3 - CY) * math.sin(a), CY - (640.9 - CX) * math.sin(a) + (721.3 - CY) * math.cos(a)), tol=1e-6)
        for ang in (10, 30, 90, -45):                                    # el angulo es el del giro (el 0,8 medido es sesgo del metodo)
            self.assertAlmostEqual(angulo(self.t({"rotation/anglez": ang})), ang, places=9)

    def test_bi03_orden_escala_giro_posicion(self):
        # escala (0,5; 1) y `angle` 30: medido (912,6; 776,5); escala-luego-giro (912,5; 776,8); giro-luego-escala (867,3; 856,6)
        t = self.t({"rotation/anglez": 30, "scale/x": 0.5, "scale/y": 1})
        self.assertPunto(aplicar(t, 640.9, 721.3), (912.6, 776.5), tol=0.5)
        t = self.t({"rotation/anglez": 30, "scale/x": 0.5, "scale/y": 0.5})                          # uniforme: (867,1; 697,8) medido
        self.assertPunto(aplicar(t, 640.9, 721.3), (867.1, 697.8), tol=0.5)
        t = self.t({"rotation/anglez": 30, "position/x": 3})                                         # la posicion va despues del giro: +90 px en x
        self.assertPunto(aplicar(t, 640.9, 721.3), (864.7, 856.1), tol=0.5)

    def test_bi03_sin_giro_la_matriz_es_la_de_antes(self):
        self.assertEqual(T.matriz_cadena(2.0, 1.0, 90.0, 0.0, 1920, 1080), [2.0, 0.0, 0.0, 1.0, 960 * (1 - 2) + 90.0, 0.0])
        self.assertEqual(T.matriz_cadena(1.0, 1.0, 0.0, 0.0, 1920, 1080), [1.0, 0.0, 0.0, 1.0, 0.0, 0.0])

    def test_bi03_pivote_del_peg_o_rotacion_3d_avisan(self):
        self.t({"rotation/anglez": 30})
        self.assertFalse(any("pivote" in a for a in self.avisos), self.avisos)
        self.t({"rotation/anglez": 30, "pivot/x": 1})
        self.assertTrue(any("BI03" in a and "pivote" in a for a in self.avisos), self.avisos)
        self.t({"rotation/anglez": 30, "rotation/separate": True})
        self.assertTrue(any("BI03" in a and "rotation/separate" in a for a in self.avisos), self.avisos)


if __name__ == "__main__":
    unittest.main()
