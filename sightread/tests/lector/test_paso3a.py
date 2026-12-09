"""Reglas medidas en Harmony el 30-11-2026 (paso 3a) que atanen al lector: C02 (pivote implicito del READ en metricas no estandar) y C01, trampa 1
(el pivote de un PEG y los atributos del nodo CAMERA no se evaluan por columna). Los valores salen de la seccion `medicion` de
``tests/fixtures/lector/casos/c30_*.esperado.json`` y ``c31_*.esperado.json`` (matrices de ``getMatrix``) y de la regla C01 (c32).

    python -I -m unittest discover -s tests/lector -p "test_paso3a.py"
"""
import json
import sys
import unittest
from pathlib import Path
from types import SimpleNamespace

sys.dont_write_bytecode = True
RAIZ = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(RAIZ.parent))

from sightread.lector import abrir
from sightread.lector.evaluar import Evaluador

CASOS = RAIZ / "tests" / "fixtures" / "lector" / "casos"
TOL = 1e-5            # el error de lectura de getMatrix en campos es 5,1e-6


def medicion(caso):
    return json.loads((CASOS / f"{caso}.esperado.json").read_text(encoding="utf-8"))["medicion"]


def evaluador(caso, **kw):
    return Evaluador(abrir(str(CASOS / f"{caso}.xstage")), **kw)


def con_metricas(metricas):
    """Evaluador "harmony" sobre una escena de mentira que solo tiene metricas (``abrir`` guarda las escenas: no se modifica la real)."""
    return Evaluador(SimpleNamespace(metricas=metricas), modo="harmony")


def matrices(ev):
    return {r["ruta"]: r["matriz"] for r in ev.nodos(1, tipos=("READ", "PEG"), solo_con_dibujo=False)}


class C02PivoteImplicitoDelRead(unittest.TestCase):
    CASOS = ("c30_read_metricas_16_9", "c31_read_metricas_ny30")

    def test_la_matriz_harmony_del_lector_coincide_con_getMatrix_en_los_dos_casos(self):
        for caso in self.CASOS:
            med = medicion(caso)
            mats = matrices(evaluador(caso, modo="harmony"))
            self.assertEqual(len(med["nodos"]), 8, caso)
            for ruta, datos in med["nodos"].items():
                esperada, dada = datos["fotogramas"]["1"]["matriz"], mats[ruta]
                for i in range(2):
                    for j in range(3):
                        self.assertAlmostEqual(dada[i][j], esperada[i][j], delta=TOL, msg=f"{caso} {ruta} [{i}][{j}]")

    def test_valores_clave_de_la_regla(self):
        """16:9: c_x = -3, R_esc (s=0,5) -> tx = c_x(1-s) = -1,5; R_rot da ty 2,6667. 4:3 con nY=30: c_x = 2,4 -> tx 1,2."""
        m = matrices(evaluador("c30_read_metricas_16_9", modo="harmony"))
        self.assertAlmostEqual(m["Top/R_esc"][0][2], -1.5, delta=TOL)
        self.assertAlmostEqual(m["Top/R_rot"][0][2], -0.4019, delta=1e-4)
        self.assertAlmostEqual(m["Top/R_rot"][1][2], 2.6667, delta=1e-4)
        m = matrices(evaluador("c31_read_metricas_ny30", modo="harmony"))
        self.assertAlmostEqual(m["Top/R_esc"][0][2], 1.2, delta=TOL)
        self.assertAlmostEqual(m["Top/R_rot"][1][2], -1.6, delta=TOL)

    def test_el_peg_no_lleva_el_pivote_implicito(self):
        for caso in self.CASOS:
            m = matrices(evaluador(caso, modo="harmony"))
            self.assertAlmostEqual(m["Top/P_esc"][0][2], 0.0, delta=TOL)
            self.assertAlmostEqual(m["Top/P_rot"][1][2], 0.0, delta=TOL)

    def test_un_read_con_escala_1_y_sin_giro_no_cambia_la_matriz(self):
        """c_x(1-s) = 0 con s = 1: el READ sin transformacion queda en la identidad aunque c_x != 0 (el desplazamiento del render es de quien dibuja)."""
        m = matrices(evaluador("c30_read_metricas_16_9", modo="harmony"))["Top/R_sin"]
        for i in range(2):
            for j in range(3):
                self.assertAlmostEqual(m[i][j], 1.0 if i == j else 0.0, delta=TOL)

    def test_pivote_implicito_x_para_las_metricas_medidas(self):
        """Valores del pivote que devolvio Harmony (medicion_C02, `pivote_implicito`): (aX, aY, nX, nY) -> c_x en campos."""
        medidas = [((4, 3, 24, 24), 0.0), ((16, 9, 24, 24), -3.0), ((1, 1, 24, 24), 4.0), ((2, 1, 24, 24), -4.0), ((3, 2, 24, 24), -4 / 3),
                   ((4, 3, 30, 24), -3.0), ((4, 3, 36, 24), -6.0), ((4, 3, 20, 24), 2.0), ((4, 3, 48, 24), -12.0), ((4, 3, 12, 24), 6.0),
                   ((4, 3, 24, 30), 2.4)]
        for (aX, aY, nX, nY), c_x in medidas:
            m = {"unitAspectRatioX": aX, "unitAspectRatioY": aY, "numberOfUnitsX": nX, "numberOfUnitsY": nY, "numberOfUnitsZ": 12}
            self.assertAlmostEqual(con_metricas(m).pivote_implicito_x(), c_x, places=9, msg=str((aX, aY, nX, nY)))

    def test_no_depende_de_nZ_ni_cae_con_metricas_degeneradas(self):
        m = {"unitAspectRatioX": 16, "unitAspectRatioY": 9, "numberOfUnitsX": 24, "numberOfUnitsY": 24, "numberOfUnitsZ": 12}
        a = con_metricas(m).pivote_implicito_x()
        self.assertEqual(con_metricas({**m, "numberOfUnitsZ": 6}).pivote_implicito_x(), a)
        self.assertEqual(con_metricas({**m, "numberOfUnitsY": 0}).pivote_implicito_x(), 0.0)
        self.assertEqual(con_metricas({}).pivote_implicito_x(), 0.0)          # sin metricas: 4, 3, 24, 24, 12 (P02)


class C01ColumnasQueHarmonyNoEvalua(unittest.TestCase):
    """c32: el pivote x del PEG vale 1 en el XML y 4 en la columna; offset/x de la CAMERA vale 0,5 y 2 en la columna; la escala x (control) vale 1 y 0,5."""

    def test_harmony_usa_el_val_del_pivote_del_peg_y_sigue_evaluando_la_escala(self):
        c = ev = evaluador("c32_columnas_no_evaluadas", modo="harmony").canales("Top/Peg_A", 1)
        self.assertEqual(c["pivote.x"], 1.0)
        self.assertNotIn("pivote.x", c["columnas"])
        self.assertEqual(c["escala.x"], 0.5)
        self.assertEqual(c["columnas"]["escala.x"], "Col_EscX")
        del ev

    def test_harmony_usa_el_val_de_los_atributos_de_la_camara(self):
        ev = evaluador("c32_columnas_no_evaluadas", modo="harmony")
        self.assertEqual(ev.valor("Top/Camara_A", "offset/x", 1), 0.5)
        self.assertEqual(ev.atributos("Top/Camara_A", 1)["offset/x"], 0.5)

    def test_la_matriz_del_peg_usa_el_pivote_del_val(self):
        """Con pivote (1, 1), escala (0,5; 0,5) y sin giro: tx = piv - s*piv = 0,5 campos (con el 4 de la columna daria 2)."""
        m = matrices(evaluador("c32_columnas_no_evaluadas", modo="harmony"))["Top/Peg_A"]
        self.assertAlmostEqual(m[0][2], 0.5, delta=TOL)
        self.assertAlmostEqual(m[1][2], 0.5, delta=TOL)


class GeneradorCamara(unittest.TestCase):
    def test_la_camara_va_antes_de_defaultDisplay_como_en_la_escena_medida(self):
        t = (CASOS / "c32_columnas_no_evaluadas.xstage").read_text(encoding="utf-8")
        self.assertIn('<camera val="Camara_A"/>', t)
        self.assertLess(t.index("<camera val="), t.index("<defaultDisplay"))


if __name__ == "__main__":
    unittest.main()
