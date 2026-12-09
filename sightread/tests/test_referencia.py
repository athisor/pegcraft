"""Pruebas de tools/referencia.py (huella y comparación) con dos escenas sintéticas mínimas.

    python -I -m unittest discover -s tests -p "test_referencia.py"
"""
import importlib.util
import json
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

sys.dont_write_bytecode = True
RAIZ = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(RAIZ.parent))
sys.path.insert(0, str(RAIZ / "tests" / "lector"))

from test_evaluar_ayuda import cable, modulo, read, xstage  # noqa: E402

_spec = importlib.util.spec_from_file_location("referencia_tool", RAIZ / "tools" / "referencia.py")
ref = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(ref)

PUNTOS = ('<column type="3" name="Col_X"><points version="2">'
          '<pt constSeg="false" x="1" yLocal="{a}" y="{a}" /><pt constSeg="false" x="11" yLocal="{b}" y="{b}" /></points></column>')
ATTRS = '<position><separate val="true" /><x col="Col_X" val="7" /><y val="3" /><z val="0" /></position>'


def escena(a, b):
    nodos = [modulo("PEG", "P1", ATTRS), read("Hoja"), modulo("COMPOSITE", "Comp"), modulo("DISPLAY", "Pant")]
    cables = cable("P1", "Hoja") + cable("Hoja", "Comp") + cable("Comp", "Pant")
    return xstage(nodos, cables, columnas=PUNTOS.format(a=a, b=b))


class Referencia(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.tmp = tempfile.TemporaryDirectory()
        cls.dir = Path(cls.tmp.name)
        cls.esc = []
        for i, (a, b) in enumerate([(10, 20), (0, 5)]):
            p = cls.dir / f"e{i}.xstage"
            p.write_text(escena(a, b), encoding="utf-8")
            cls.esc.append(str(p))
        cls.lista = cls.dir / "lista.txt"
        cls.lista.write_text("# comentario\n" + "\n".join(cls.esc) + "\n", encoding="utf-8")

    @classmethod
    def tearDownClass(cls):
        cls.tmp.cleanup()

    def huella(self, nombre, escenas=None, detalle=False):
        sal = self.dir / nombre
        args = ["huella", "--escenas", *(escenas or [str(self.lista)]), "--salida", str(sal)]
        if detalle:
            args.append("--detalle")
        self.assertEqual(ref.main(args), 0)
        return json.loads(sal.read_text(encoding="utf-8"))

    def test_igual_dos_veces(self):
        a = self.huella("a.json")
        b = self.huella("b.json")
        self.assertEqual(sorted(a["escenas"]), ["e0.xstage", "e1.xstage"])
        self.assertIn("Col_X", a["escenas"]["e0.xstage"]["cols"])
        dif, hojas = ref.comparar_huellas(a, b)
        self.assertEqual(dif, 0)
        self.assertGreater(hojas, 0)

    def test_detalle_guarda_valores(self):
        d = self.huella("d.json", detalle=True)
        col = d["escenas"]["e0.xstage"]["cols"]["Col_X"]
        self.assertEqual(col["cls"], "ColFuncion")
        self.assertEqual(len(col["pts"]), 2)

    def test_cambiar_un_pt_da_diferencias(self):
        copia = self.dir / "copia"
        copia.mkdir(exist_ok=True)
        (copia / "e0.xstage").write_text(escena(10, 21), encoding="utf-8")
        (copia / "e1.xstage").write_text(Path(self.esc[1]).read_text(encoding="utf-8"), encoding="utf-8")
        otras = [str(copia / "e0.xstage"), str(copia / "e1.xstage")]
        for detalle in (False, True):
            a = self.huella(f"c_a{detalle}.json", detalle=detalle)
            b = self.huella(f"c_b{detalle}.json", escenas=otras, detalle=detalle)
            self.assertGreater(ref.comparar_huellas(a, b)[0], 0)

    def test_cli_subprocess(self):
        tool = str(RAIZ / "tools" / "referencia.py")
        a, b = self.dir / "s_a.json", self.dir / "s_b.json"
        for sal in (a, b):
            r = subprocess.run([sys.executable, "-I", tool, "huella", "--escenas", str(self.lista), "--salida", str(sal)],
                               capture_output=True, text=True, encoding="utf-8")
            self.assertEqual(r.returncode, 0, r.stderr)
        r = subprocess.run([sys.executable, "-I", tool, "comparar", str(a), str(b)], capture_output=True, text=True, encoding="utf-8")
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        self.assertIn("diferencias: 0", r.stdout)
        h = json.loads(b.read_text(encoding="utf-8"))  # una huella alterada a mano: código 1
        h["escenas"]["e0.xstage"]["cols"]["Col_X"] = "0" * 40
        b.write_text(json.dumps(h), encoding="utf-8")
        r = subprocess.run([sys.executable, "-I", tool, "comparar", str(a), str(b)], capture_output=True, text=True, encoding="utf-8")
        self.assertEqual(r.returncode, 1)


if __name__ == "__main__":
    unittest.main()
