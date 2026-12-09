"""Las columnas con el mismo contenido comparten el cálculo (`Columnas._memo`) sin cambiar ningún valor ni aviso, y `cargar_todas` equivale a pedirlas una a una.
Escenas mínimas inventadas aquí; la equivalencia contra el código sin memo se midió sobre escenas reales (ver el commit).
"""
import gc
import sys
import unittest
import xml.etree.ElementTree as ET
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[4]))
from sightread.lector.columnas import ColFuncion, ColTrayectoria3D, leer_columnas  # noqa: E402

PTS = "<pt x='1' y='0' rhx='3' continuity='smooth'/><pt x='11,21' y='5' lhx='-2' rhx='2' continuity='smooth'/><pt x='31-33' yLocal='nan' constSeg='true'/>"
TRAY = "<pt val='0,0,0' lockedInTime='1'/><pt val='5,-0.0,0' lockedInTime='5'/><pt val='5,5,1' lockedInTime='9'/>"
VEL = "<velocity type='3' name='v'><points><pt x='1' y='0'/><pt x='5' y='0.5'/><pt x='9' y='1'/></points></velocity>"


def escena(xml):
    return ET.fromstring(f"<scene name='Top'><columns>{xml}</columns></scene>")


def dos(nombre, cuerpo):
    return "".join(cuerpo.format(n=n) for n in (nombre + "1", nombre + "2"))


class TestMemo(unittest.TestCase):
    def test_funciones_iguales_dan_lo_mismo_con_objetos_propios(self):
        cols = leer_columnas(escena(dos("F", "<column type='3' name='{n}'><points>" + PTS + "</points></column>")))
        a, b = cols["F1"], cols["F2"]
        solo = ColFuncion("F", 3, escena("<column type='3' name='F'><points>" + PTS + "</points></column>").find("columns/column"))   # sin memo
        for c in (a, b):
            self.assertEqual([vars_(p) for p in c.puntos], [vars_(p) for p in solo.puntos])
            self.assertEqual(c.avisos, solo.avisos)
            self.assertEqual(c.exacto, solo.exacto)
            self.assertEqual([c.valor(f) for f in (0, 2.5, 15.25, 32, 40)], [solo.valor(f) for f in (0, 2.5, 15.25, 32, 40)])
        self.assertTrue(solo.avisos)                                  # el yLocal nan deja un aviso, y el memo lo repite
        self.assertIsNot(a.puntos[0], b.puntos[0])
        a.puntos[0].y = 99.0                                          # tocar uno no toca al otro
        self.assertNotEqual(b.puntos[0].y, 99.0)
        a.aviso("solo de a")
        self.assertNotIn("solo de a", b.avisos)

    def test_trayectorias_iguales_comparten_curva_pero_no_listas_de_puntos(self):
        cols = leer_columnas(escena(dos("T", "<column type='2' name='{n}'><path3D><points>" + TRAY + "</points></path3D>" + VEL + "</column>")))
        a, b = cols["T1"], cols["T2"]
        self.assertIsInstance(a, ColTrayectoria3D)
        self.assertIsNot(a.P, b.P)
        self.assertIsNot(a.velocidad, b.velocidad)
        self.assertEqual(a.curva.ss, b.curva.ss)
        for f in (1, 2.5, 5, 7.75, 9, 12):
            self.assertEqual(a.posicion(f), b.posicion(f))
            self.assertEqual(repr(a.posicion(f)), repr(b.posicion(f)))

    def test_cero_negativo_no_se_confunde(self):
        t0 = TRAY.replace("-0.0", "0.0")
        cols = leer_columnas(escena(
            "<column type='2' name='A'><path3D><points>" + TRAY + "</points></path3D>" + VEL + "</column>"
            "<column type='2' name='B'><path3D><points>" + t0 + "</points></path3D>" + VEL + "</column>"))
        self.assertEqual(cols["A"].P[1][1], 0.0)
        self.assertEqual(repr(cols["A"].P[1][1]), "-0.0")
        self.assertEqual(repr(cols["B"].P[1][1]), "0.0")
        self.assertIsNot(cols["A"].curva.ss, cols["B"].curva.ss)      # claves distintas: no comparten

    def test_cargar_todas(self):
        xml = dos("F", "<column type='3' name='{n}'><points>" + PTS + "</points></column>") + "<column type='1' name='S'/>"
        c1, c2 = leer_columnas(escena(xml)), leer_columnas(escena(xml))
        activo = gc.isenabled()
        self.assertEqual(c1.cargar_todas(), 3)
        self.assertEqual(gc.isenabled(), activo)                       # deja el recolector como estaba
        for n in c2:
            c2[n]
        for n in c1:
            self.assertEqual(type(c1[n]), type(c2[n]))
            self.assertEqual(c1[n].avisos, c2[n].avisos)


def vars_(p):
    return tuple(getattr(p, k) for k in p.__slots__)


if __name__ == "__main__":
    unittest.main()
