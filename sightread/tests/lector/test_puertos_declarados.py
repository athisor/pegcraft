"""P53: `Escena.puertos_declarados` lee los puertos declarados de un MULTIPORT_IN/MULTIPORT_OUT (con o sin cable). Escenas sinteticas.

    python -I -m unittest discover -s tests/lector -p "test_puertos_declarados.py"
"""
import sys
import tempfile
import unittest
from pathlib import Path

sys.dont_write_bytecode = True
sys.path.insert(0, str(Path(__file__).resolve().parents[3]))

from sightread.lector import abrir
from sightread.sintetico import generador as G


def escena_con(entrada, salida):
    """Top: A(READ) -> Grupo(MPI -> N(COMPOSITE) -> MPO) -> W; `entrada`/`salida` son las listas de puertos declarados de MPI y MPO."""
    interior = [{"tipo": "MULTIPORT_IN", "nombre": "MPI", "puertos": entrada}, {"tipo": "COMPOSITE", "nombre": "N"},
                {"tipo": "MULTIPORT_OUT", "nombre": "MPO", "puertos": salida}]
    spec = {"nombre": "pt", "nodos": [{"tipo": "READ", "nombre": "A"},
                                      {"tipo": "GROUP", "nombre": "Grupo", "nodos": interior,
                                       "enlaces": [{"origen": "MPI", "destino": "N"}, {"origen": "N", "destino": "MPO"}]},
                                      {"tipo": "WRITE", "nombre": "W"}],
            "enlaces": [{"origen": "A", "destino": "Grupo"}, {"origen": "Grupo", "destino": "W"}]}
    d = tempfile.mkdtemp()
    p = Path(d) / "pt.xstage"
    p.write_bytes(G.a_bytes(spec))
    return abrir(str(p))


class TestPuertosDeclarados(unittest.TestCase):
    def test_un_puerto_de_imagen(self):
        e = escena_con([{"tipo": "IMAGE", "idx": 0}], [{"tipo": "IMAGE", "idx": 0}])
        self.assertEqual(e.puertos_declarados("Top/Grupo/MPI"), [(0, "IMAGE")])
        self.assertEqual(e.puertos_declarados("Top/Grupo/MPO"), [(0, "IMAGE")])

    def test_cuenta_los_puertos_sin_cable_y_conserva_el_tipo_y_el_orden(self):
        e = escena_con([{"tipo": "PEG", "idx": 0}, {"tipo": "IMAGE", "idx": 1}], [{"tipo": "IMAGE", "idx": 0}, {"tipo": "PEG", "idx": 1}])
        self.assertEqual(e.puertos_declarados("Top/Grupo/MPI"), [(0, "PEG"), (1, "IMAGE")])
        self.assertEqual(e.puertos_declarados("Top/Grupo/MPO"), [(0, "IMAGE"), (1, "PEG")])
        self.assertEqual(len(e.cables), 4)          # solo hay cable en el puerto 0 de cada lado: los demas puertos no tienen cable

    def test_otros_nodos_y_rutas_desconocidas_dan_lista_vacia(self):
        e = escena_con([{"tipo": "IMAGE", "idx": 0}], [{"tipo": "IMAGE", "idx": 0}])
        self.assertEqual(e.puertos_declarados("Top/Grupo/N"), [])
        self.assertEqual(e.puertos_declarados("Top/A"), [])
        self.assertEqual(e.puertos_declarados("Top/NoExiste"), [])

    def test_un_idx_ilegible_se_salta_y_avisa(self):
        e = escena_con([{"tipo": "IMAGE", "idx": 0}], [{"tipo": "IMAGE", "idx": 0}])
        for p in e.nodos["Top/Grupo/MPI"].elem.find("ports"):
            p.set("idx", "x")
        self.assertEqual(e.puertos_declarados("Top/Grupo/MPI"), [])
        self.assertTrue(any("ilegible" in a for a in e.avisos), e.avisos)


if __name__ == "__main__":
    unittest.main()
