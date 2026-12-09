"""EL01 (Obs): el archivo de un dibujo es ``elements/<elementFolder>/<elementName>-<dibujo>.tvg``, no ``<carpeta>/<carpeta>-<dibujo>.tvg``.

Cuando la carpeta del elemento no coincide con su nombre (``Drawing`` en ``Drawing.2``), el lector armaba una ruta que no existe. El respaldo
(la ruta antigua) solo se usa si la nueva no existe en disco y la antigua si, y lo avisa.

    python -I -m unittest discover -s tests/lector -p "test_el01.py"
"""
import shutil
import sys
import tempfile
import unittest
from pathlib import Path

sys.dont_write_bytecode = True
RAIZ = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(RAIZ.parent))

from sightread.lector import abrir
from sightread.lector.evaluar import Evaluador

CASO = RAIZ / "tests" / "fixtures" / "lector" / "casos" / "c33_elemento_carpeta_distinta.xstage"
NUEVA = "elements/Drawing.2/Drawing-1.tvg"
VIEJA = "elements/Drawing.2/Drawing.2-1.tvg"


class El01RutaDeDibujos(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        self.dir = Path(self.tmp.name)
        shutil.copy(CASO, self.dir / CASO.name)

    def _dibujo(self):
        return Evaluador(abrir(str(self.dir / CASO.name))).dibujo("Top/Dibujo_A", 1)

    def _crear(self, rel):
        p = self.dir / rel
        p.parent.mkdir(parents=True, exist_ok=True)
        p.write_bytes(b"x")

    def test_ruta_por_carpeta_y_nombre(self):
        d = self._dibujo()
        self.assertEqual((d.elemento, d.carpeta, d.ruta_relativa, d.aviso), ("Drawing", "Drawing.2", NUEVA, ""))

    def test_archivo_existente_con_la_ruta_nueva(self):
        self._crear(NUEVA)
        d = self._dibujo()
        self.assertEqual((d.ruta_relativa, d.aviso), (NUEVA, ""))
        self.assertTrue((self.dir / d.ruta_relativa).is_file())

    def test_respaldo_a_la_ruta_vieja_con_aviso(self):
        self._crear(VIEJA)
        d = self._dibujo()
        self.assertEqual(d.ruta_relativa, VIEJA)
        self.assertIn("EL01", d.aviso)
        self.assertIn(NUEVA, d.aviso)

    def test_si_existen_las_dos_manda_la_nueva(self):
        self._crear(NUEVA)
        self._crear(VIEJA)
        self.assertEqual(self._dibujo().ruta_relativa, NUEVA)


if __name__ == "__main__":
    unittest.main()
