"""Horneador v2, Paso 5n: LN01, el trazo (la linea) sale con el perfil de linea y el relleno no lo lleva.

Procedencia: regla LN01, Sala A, medida en Harmony sobre escenas sinteticas.

    python -m unittest discover -s tests -p "test_bake2_ln01.py"
"""
import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import bake2_util as U  # noqa: E402
import tvg_minimo as w  # noqa: E402

from pegcraft.bake2 import formas as FO  # noqa: E402
from sightread.tvg import decodificar  # noqa: E402


class TestPerfilDeLinea(unittest.TestCase):
    def formas(self):
        m = decodificar(w.escribir(U.dibujo_rectangulo()))
        por_arte, _ = FO.por_arte_del_modelo(m, "T", None, None, None)
        return [f for fs in por_arte.values() for f in fs]

    def test_todo_trazo_lleva_el_perfil_de_linea(self):
        con_trazo = [f for f in self.formas() if "stroke" in f]
        self.assertTrue(con_trazo, "el dibujo de prueba debe traer al menos un trazo")
        for f in con_trazo:
            self.assertEqual(f["stroke"]["profile"], "line")

    def test_el_relleno_no_lleva_perfil(self):
        for f in self.formas():
            if "fill" in f:
                self.assertNotIn("profile", f["fill"])
                self.assertNotIn("profile", f)


if __name__ == "__main__":
    unittest.main()
