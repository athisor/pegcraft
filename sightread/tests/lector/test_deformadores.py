"""Datos crudos de deformadores (R18-R20): atributos evaluados, puerto activo del TransformationSwitch, cadena de deformación, entradas con su
matriz mundo y de qué cuelga un KinematicOutput. Escenas sintéticas mínimas (nombres inventados)."""
import sys
import unittest
from pathlib import Path

sys.dont_write_bytecode = True
sys.path.insert(0, str(Path(__file__).resolve().parents[3]))
sys.path.insert(0, str(Path(__file__).resolve().parent))

from sightread.lector.evaluar import Evaluador
from test_evaluar_ayuda import Escenas, cable, grupo, modulo, peg, read, xstage

ESC = Escenas()

# dibujo "1" en 1-12 y "2" en 13-24 (elemento 2 de la escena base)
COL_B = ('<column type="0" name="Col_B" id="3"><elementSeq exposures="1-12" id="2" val="1" />'
         '<elementSeq exposures="13-24" id="2" val="2" /></column>')
COL_F = ('<column type="3" name="F_len" id="4"><points><pt x="1" y="0.5" constSeg="false" />'
         '<pt x="24" y="2.5" constSeg="false" /></points></column>')

CURVA = ('<localreferential val="false" /><influencetype val="INFINITE_INFLUENCE" /><restlength0 defaultValue="2" val="0.3" />'
         '<restingoffset><x defaultValue="6" val="-1.5" /><y defaultValue="0" val="-4" /></restingoffset>'
         '<length0 col="F_len" defaultValue="2" val="0.48" /><offset><separate val="true" /><x defaultValue="6" val="-1.5" /></offset>')


def tearDownModule():
    ESC.cerrar()


def ts(nombre, col, t1, t2, apagado=False):
    attrs = (f'<drawing><elementMode val="true" /><element col="{col}"><layer val="" /></element></drawing>'
             f'<transformationnames><size val="2" /><transformation1 val="{t1}" /><transformation2 val="{t2}" /></transformationnames>')
    return modulo("TransformationSwitch", nombre, attrs, apagado)


def rig_con_switch(t1="1;", t2="2;", apagado=False):
    """P -> TS(0); P -> G1(Curva1) -> TS(1); P -> G2(Curva2) -> TS(2); TS -> Hoja -> Comp. Como los rigs observados."""
    g1 = grupo("1", [modulo("MULTIPORT_IN", "In"), modulo("CurveModule", "Curva1", CURVA), modulo("MULTIPORT_OUT", "Out")],
               cable("In", "Curva1") + cable("Curva1", "Out"))
    g2 = grupo("2", [modulo("MULTIPORT_IN", "In"), modulo("CurveModule", "Curva2"), modulo("MULTIPORT_OUT", "Out")],
               cable("In", "Curva2") + cable("Curva2", "Out"))
    nodos = [peg("P", pos=(1, 0, 0)), g1, g2, ts("TS", "Col_B", t1, t2, apagado), read("Hoja"), modulo("COMPOSITE", "Comp")]
    cables = (cable("P", "1") + cable("P", "2") + cable("P", "TS", pi=0) + cable("1", "TS", pi=1) + cable("2", "TS", pi=2)
              + cable("TS", "Hoja") + cable("Hoja", "Comp"))
    return Evaluador(ESC.abrir_xml(xstage(nodos, cables, columnas=COL_B + COL_F)), modo="harmony")


class TestDeformadores(unittest.TestCase):
    def test_atributos_evalua_columnas_y_conserva_textos(self):
        ev = rig_con_switch()
        a1, a24 = ev.atributos("Top/1/Curva1", 1), ev.atributos("Top/1/Curva1", 24)
        self.assertAlmostEqual(a1["length0"], 0.5)
        self.assertAlmostEqual(a24["length0"], 2.5)                  # columna (R1), no el val 0.48
        self.assertEqual(a1["restlength0"], 0.3)
        self.assertEqual(a1["restingoffset/y"], -4)
        self.assertEqual(a1["influencetype"], "INFINITE_INFLUENCE")
        self.assertEqual(a1["localreferential"], "false")
        self.assertNotIn("drawing/element", ev.atributos("Top/TS", 1))

    def test_ts_puerto_segun_el_dibujo_de_su_columna(self):
        ev = rig_con_switch()
        self.assertEqual(ev.ts_puerto("Top/TS", 1), {"puerto": 1, "dibujo": "1", "coincide": True, "apagado": False, "sin_cable": False})
        self.assertEqual(ev.ts_puerto("Top/TS", 13)["puerto"], 2)
        sin = rig_con_switch(t1="7;", t2="8;").ts_puerto("Top/TS", 1)
        self.assertEqual((sin["puerto"], sin["coincide"]), (0, False))
        self.assertEqual(rig_con_switch(apagado=True).ts_puerto("Top/TS", 13)["puerto"], 0)

    def test_cadena_deformacion_sigue_el_puerto_activo(self):
        ev = rig_con_switch()
        c1, c13 = ev.cadena_deformacion("Top/Hoja", 1), ev.cadena_deformacion("Top/Hoja", 13)
        self.assertEqual([f["ruta"] for f in c1["nodos"]], ["Top/P", "Top/1/Curva1", "Top/TS", "Top/Hoja"])
        self.assertEqual([f["ruta"] for f in c13["nodos"]], ["Top/P", "Top/2/Curva2", "Top/TS", "Top/Hoja"])
        self.assertEqual(c1["fin"], "raiz")
        fp, fc, fts, fh = c1["nodos"]
        self.assertTrue(fp["transforma"])
        self.assertEqual(fc["puerto"], 1)                            # Curva1 entra al TS por el puerto 1
        self.assertEqual(fts["ts"]["puerto"], 1)
        self.assertEqual(len(fts["entradas"]), 3)
        self.assertIsNone(fh["puerto"])
        self.assertEqual(ev.nodos(13, solo_con_dibujo=False)[0]["matriz"][0][2], 1)   # la matriz no cambia (R5 por el puerto 0)

    def test_cadena_deformacion_cruza_composite_apagado_y_corta_en_encendido(self):
        for apag, fin in ((True, "raiz"), (False, "corte")):
            nodos = [peg("P"), modulo("COMPOSITE", "C", apagado=apag), modulo("OffsetModule", "Off", apagado=True), read("Hoja"),
                     modulo("COMPOSITE", "Comp")]
            cables = cable("P", "C") + cable("C", "Off") + cable("Off", "Hoja") + cable("Hoja", "Comp")
            c = Evaluador(ESC.abrir_xml(xstage(nodos, cables))).cadena_deformacion("Top/Hoja", 1)
            self.assertEqual(c["fin"], fin)
            off = [f for f in c["nodos"] if f["ruta"] == "Top/Off"][0]
            self.assertTrue(off["apagado"])
            if apag:
                self.assertEqual([f["ruta"] for f in c["nodos"]], ["Top/P", "Top/C", "Top/Off", "Top/Hoja"])
            else:
                self.assertEqual(c["corte_en"], "Top/C")

    def test_entradas_mundo_de_un_point_constraint(self):
        nodos = [peg("A", pos=(1, 0, 0)), peg("B", pos=(0, 2, 0)), modulo("PointConstraint2", "PC", '<active val="1" /><balance val="0.5" />'),
                 read("Hoja"), modulo("COMPOSITE", "Comp")]
        cables = cable("A", "PC", pi=0) + cable("B", "PC", pi=1) + cable("PC", "Hoja") + cable("Hoja", "Comp")
        ev = Evaluador(ESC.abrir_xml(xstage(nodos, cables)))
        em = ev.entradas_mundo("Top/PC", 1)
        self.assertEqual((em[0]["fuente"], em[1]["fuente"]), ("Top/A", "Top/B"))
        self.assertEqual((em[0]["matriz"][0][2], em[1]["matriz"][1][2]), (1, 2))
        self.assertTrue(ev.pc2_activo("Top/PC", 1))
        self.assertEqual(ev.atributos("Top/PC", 1)["balance"], 0.5)

    def test_kinematic_da_su_cadena_y_la_punta(self):
        nodos = [peg("P"), modulo("CurveModule", "C1"), modulo("CurveModule", "C2"), modulo("KinematicOutputModule", "Kin"), peg("Craneo"),
                 read("Hoja"), modulo("COMPOSITE", "Comp")]
        cables = (cable("P", "C1") + cable("C1", "C2") + cable("C2", "Kin") + cable("Kin", "Craneo") + cable("Craneo", "Hoja")
                  + cable("Hoja", "Comp"))
        k = Evaluador(ESC.abrir_xml(xstage(nodos, cables))).kinematic("Top/Kin", 1)
        self.assertEqual(k["punta"], "Top/C2")
        self.assertEqual([f["ruta"] for f in k["cadena"]["nodos"]], ["Top/P", "Top/C1", "Top/C2", "Top/Kin"])


if __name__ == "__main__":
    unittest.main()
