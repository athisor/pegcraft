"""DX01 (Harmony): columnas de dibujo con el mismo nombre. Harmony usa solo la PRIMERA del archivo para todos los READ que citan ese nombre; las demás se
ignoran por completo (sin mezclar exposiciones) y el id del elemento no importa.

Fixture sintético generado por ``sintetico/generador.py`` (``tests/fixtures/lector/dx01/``). Valores esperados: los casos T5, T5r, T6 y T7 medidos en Harmony.

    python -I -m unittest discover -s tests/lector -p "test_dx01.py"
"""
import sys
import unittest
import xml.etree.ElementTree as ET
from pathlib import Path

sys.dont_write_bytecode = True
RAIZ = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(RAIZ.parent))

from sightread.lector import abrir
from sightread.lector.columnas import leer_columnas
from sightread.lector.evaluar import Evaluador
from sightread.sintetico import generador as G

DIR = RAIZ / "tests" / "fixtures" / "lector" / "dx01"
SPEC = DIR / "dx01_columna_repetida.json"
XSTAGE = DIR / "dx01_columna_repetida.xstage"
A, B = "Dibujo_A", "Dibujo_B"
CUADROS = range(1, 9)

# (READ) -> por cuadro 1..8: (elemento, dibujo) o None. Medido en Harmony (casos T5, T5r, T6, T7).
ESPERADO = {
    "T5a": [(A, "1")] * 8,                        # Dup: primera = elemento A (T5)
    "T5b": [(A, "1")] * 8,                        # todos los READ que citan el nombre muestran lo mismo
    "T5r": [(B, "1")] * 8,                        # DupR: primera = elemento B (T5r): el id no importa, manda el orden
    "T6": [(A, "2")] * 4 + [None] * 4,            # Dup3: no se mezclan exposiciones; 5-8 vacíos aunque otra columna homónima los cubra
    "T7a": [(A, "1")] * 8,                        # control: nombres distintos, mismo elemento
    "T7b": [(A, "2")] * 8,
}


def col(nombre, elemento, cuadros, dibujo, extra=""):
    return f"<column type='0' name='{nombre}' id='{elemento}'><elementSeq exposures='{cuadros}' val='{dibujo}' id='{elemento}'/>{extra}</column>"


def escena_xml(*columnas):
    return ET.fromstring(f"<scene name='Top'><columns>{''.join(columnas)}</columns></scene>")


class Dx01Fixture(unittest.TestCase):
    def test_fixture_regenera_byte_a_byte(self):
        self.assertTrue(G.procesar(SPEC, verificar=True))

    def test_hay_nombres_repetidos(self):
        nombres = [c.get("name") for c in ET.parse(XSTAGE).getroot().iter("column")]
        self.assertEqual(sorted(n for n in set(nombres) if nombres.count(n) > 1), ["Dup", "Dup3", "DupR"])


class Dx01Evaluador(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.ev = Evaluador(abrir(str(XSTAGE)))

    def test_dibujo_por_read_y_cuadro(self):
        for read, esperado in ESPERADO.items():
            for f, e in zip(CUADROS, esperado):
                with self.subTest(read=read, cuadro=f):
                    d = self.ev.dibujo(f"Top/{read}", f)
                    self.assertEqual(None if d is None else (d.elemento, d.dibujo), e)


class Dx01Columnas(unittest.TestCase):
    def test_gana_la_primera_columna_de_dibujo(self):
        cols = leer_columnas(escena_xml(col("D", 2, "1-4", "1"), col("D", 3, "1-4", "2")))
        self.assertEqual(len(cols), 1)
        self.assertEqual(cols["D"].dibujo(1), ("1", 2))

    def test_las_demas_se_ignoran_sin_mezclar_exposiciones(self):
        cols = leer_columnas(escena_xml(col("D", 2, "1-2", "1"), col("D", 3, "1-8", "2")))
        self.assertEqual(cols["D"].dibujo(2), ("1", 2))
        for f in (3, 5, 8):
            self.assertIsNone(cols["D"].dibujo(f))

    def test_aviso_de_nombre_repetido(self):
        cols = leer_columnas(escena_xml(col("D", 2, "1", "1"), col("D", 3, "1", "2")))
        self.assertEqual(len(cols.avisos), 1)
        self.assertIn("gana la primera", cols.avisos[0])

    def test_nombres_distintos_son_independientes(self):
        cols = leer_columnas(escena_xml(col("X1", 2, "1", "1"), col("X2", 2, "1", "2")))
        self.assertEqual((cols["X1"].dibujo(1), cols["X2"].dibujo(1)), (("1", 2), ("2", 2)))


class Dx01Escena(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.e = abrir(str(XSTAGE))

    def test_elemento_de_columna_es_el_de_la_primera(self):
        self.assertEqual(self.e.elemento_de_columna("Dup").nombre, A)
        self.assertEqual(self.e.elemento_de_columna("DupR").nombre, B)
        self.assertEqual(self.e.elemento_de_columna("Dup3").nombre, A)

    def test_conteo_de_columnas_de_dibujo_cuenta_nombres(self):
        # 8 columnas en el archivo, 5 nombres: Dup, DupR, Dup3, X1, X2
        self.assertEqual(self.e.n_columnas_de_dibujo(), 5)
        self.assertEqual(len(self.e.columnas), 5)

    def test_indice_y_mapping_coinciden(self):
        self.assertEqual(sorted(self.e._indice_columnas()), sorted(self.e.columnas))
        self.assertEqual(self.e._indice_columnas()["Dup3"].find("elementSeq").get("id"), "2")


if __name__ == "__main__":
    unittest.main()
