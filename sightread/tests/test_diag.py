"""Pruebas de tools/diag.py sobre una escena sintética mínima escrita en una carpeta temporal (sin escenas de producción).

    python -I -m unittest discover -s tests -t .. -p "test_diag.py"
"""
import json
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

sys.dont_write_bytecode = True
RAIZ = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(RAIZ.parent))
sys.path.insert(0, str(RAIZ / "sintetico"))
sys.path.insert(0, str(RAIZ / "tools"))

import diag  # noqa: E402
import generador  # noqa: E402
import tvg_minimo  # noqa: E402
from sightread.lector import Evaluador, abrir  # noqa: E402

SPEC = {
    "nombre": "diag_sintetica",
    "fotogramas": 12,
    "elementos": [
        {"id": 2, "nombre": "Dib_A", "carpeta": "Dib_A", "dibujos": ["1"]},
        {"id": 3, "nombre": "Dib_B", "carpeta": "Dib_B", "dibujos": ["1"]},    # sin .tvg en disco
        {"id": 4, "nombre": "Dib_C", "carpeta": "Dib_C", "dibujos": ["1"]},    # .tvg ilegible
        {"id": 5, "nombre": "Dib_D", "carpeta": "Dib_D", "dibujos": ["1"]},    # READ apagado
    ],
    "columnas": [
        {"nombre": f"Col_{k}", "tipo": 0, "elemento": i, "secuencias": [{"cuadros": "1-12", "dibujo": "1"}]}
        for k, i in (("A", 2), ("B", 3), ("C", 4), ("D", 5))
    ],
    "nodos": [
        {"tipo": "PEG", "nombre": "Peg_Raiz", "attrs": {"scale/x": 2, "position/x": 3}},
        {"tipo": "GROUP", "nombre": "Grupo_A", "nodos": [
            {"tipo": "MULTIPORT_OUT", "nombre": "Salida", "puertos": [{"tipo": "IMAGE", "idx": 0}]},
            {"tipo": "MULTIPORT_IN", "nombre": "Multi-Port-In", "puertos": [{"tipo": "PEG", "idx": 0}]},
            {"tipo": "PEG", "nombre": "Peg_G", "attrs": {"scale/y": 0.5}},
            {"tipo": "GlowModule", "nombre": "Brillo"},                       # tipo que el evaluador no reconoce
            {"tipo": "READ", "nombre": "Dib_A", "attrs": {"drawing/element": {"col": "Col_A"}}},
        ], "enlaces": [
            {"origen": "Multi-Port-In", "destino": "Peg_G"},
            {"origen": "Peg_G", "destino": "Brillo"},
            {"origen": "Brillo", "destino": "Dib_A"},
            {"origen": "Dib_A", "destino": "Salida"},
        ]},
        {"tipo": "READ", "nombre": "Dib_B", "attrs": {"drawing/element": {"col": "Col_B"}}},
        {"tipo": "READ", "nombre": "Dib_C", "attrs": {"drawing/element": {"col": "Col_C"}}},
        {"tipo": "READ", "nombre": "Dib_D", "apagado": True, "attrs": {"drawing/element": {"col": "Col_D"}}},
        {"tipo": "COMPOSITE", "nombre": "Composite"},
        {"tipo": "DISPLAY", "nombre": "Pantalla"},
    ],
    "enlaces": [
        {"origen": "Peg_Raiz", "destino": "Grupo_A"},
        {"origen": "Peg_Raiz", "destino": "Dib_B"},
        {"origen": "Grupo_A", "destino": "Composite"},
        {"origen": "Dib_B", "destino": "Composite"},
        {"origen": "Dib_C", "destino": "Composite"},
        {"origen": "Dib_D", "destino": "Composite"},
        {"origen": "Composite", "destino": "Pantalla"},
    ],
}


class EscenaTemporal(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.tmp = tempfile.TemporaryDirectory()
        cls.dir = Path(cls.tmp.name)
        cls.xstage = cls.dir / "diag_sintetica.xstage"
        cls.xstage.write_bytes(generador.a_bytes(SPEC))
        for nombre in ("Dib_A", "Dib_D"):
            (cls.dir / "elements" / nombre).mkdir(parents=True)
            tvg_minimo.escribir_archivo(cls.dir / "elements" / nombre / f"{nombre}-1.tvg", tvg_minimo.demo())
        (cls.dir / "elements" / "Dib_C").mkdir(parents=True)
        (cls.dir / "elements" / "Dib_C" / "Dib_C-1.tvg").write_bytes(b"no es un tvg")
        cls.e, cls.ev = diag._abrir(cls.dir, "harmony")     # una carpeta también vale

    @classmethod
    def tearDownClass(cls):
        cls.tmp.cleanup()

    def cli(self, *args):
        r = subprocess.run([sys.executable, "-I", str(RAIZ / "tools" / "diag.py"), *args], capture_output=True, text=True, encoding="utf-8")
        return r.returncode, r.stdout, r.stderr


class TestReads(EscenaTemporal):
    def test_estado_tvg(self):
        filas = {f["ruta"]: f for f in diag.reads(self.e, self.ev, 1, todos=True)}
        self.assertTrue(filas["Top/Grupo_A/Dib_A"]["tvg"].startswith("ok ("))
        self.assertTrue(filas["Top/Dib_B"]["tvg"].startswith("NO EXISTE"))
        self.assertTrue(filas["Top/Dib_C"]["tvg"].startswith("ILEGIBLE"))

    def test_raras_y_no_reconocidos(self):
        raras = {f["ruta"]: f for f in diag.reads(self.e, self.ev, 1)}
        self.assertEqual(set(raras), {"Top/Grupo_A/Dib_A", "Top/Dib_B", "Top/Dib_C", "Top/Dib_D"})
        self.assertEqual(raras["Top/Grupo_A/Dib_A"]["arriba_no_reconocidos"], ["GlowModule:Brillo"])
        self.assertFalse(raras["Top/Dib_D"]["dibujable"])
        self.assertEqual(raras["Top/Dib_B"]["abajo_no_reconocidos"], [])

    def test_filtro(self):
        filas = diag.reads(self.e, self.ev, 1, filtro="dib_[bc]$")
        self.assertEqual(sorted(f["ruta"] for f in filas), ["Top/Dib_B", "Top/Dib_C"])

    def test_grupos(self):
        g = {x["grupo"]: x for x in diag.grupos(self.ev, 1)}
        self.assertEqual(g["Grupo_A"]["read"], 1)
        self.assertEqual(g["(raiz)"]["read"], 3)
        self.assertEqual(g["(raiz)"]["dibujables"], 2)          # Dib_D apagado
        self.assertEqual(diag.grupos(self.ev, 1, filtro="^grupo")[0]["grupo"], "Grupo_A")

    def test_cli_json_y_texto(self):
        rc, out, err = self.cli("reads", str(self.xstage), "--cuadro", "1", "--json")
        self.assertEqual(rc, 0, err)
        d = json.loads(out)
        self.assertEqual(d["escena"], "diag_sintetica.xstage")
        self.assertEqual(len(d["resultado"]), 4)
        rc, out, _ = self.cli("reads", str(self.dir), "--por-grupo")
        self.assertEqual(rc, 0)
        self.assertIn("Grupo_A", out)

    def test_cli_error(self):
        rc, _, err = self.cli("reads", str(self.dir / "no_existe"))
        self.assertEqual(rc, 2)
        self.assertIn("error", err)


class TestCadena(EscenaTemporal):
    def test_cadena(self):
        d = diag.cadena(self.e, self.ev, "Grupo_A/Dib_A", 1)
        self.assertEqual(d["nodo"], "Top/Grupo_A/Dib_A")
        rutas = [n["ruta"] for n in d["nodos"]]
        self.assertEqual(rutas[0], "Top/Grupo_A/Dib_A")
        self.assertIn("Top/Grupo_A/Peg_G", rutas)
        self.assertIn("Top/Peg_Raiz", rutas)
        peg = {n["ruta"]: n for n in d["nodos"]}["Top/Peg_Raiz"]
        self.assertAlmostEqual(peg["canales"]["escala.x"], 2.0)

    def test_nodo_inexistente(self):
        with self.assertRaises(SystemExit):
            diag.cadena(self.e, self.ev, "Top/Nada", 1)

    def test_cli(self):
        rc, out, err = self.cli("cadena", str(self.xstage), "Top/Grupo_A/Dib_A", "--cuadro", "1", "--json", "--modo", "harmony")
        self.assertEqual(rc, 0, err)
        self.assertEqual(json.loads(out)["resultado"]["nodo"], "Top/Grupo_A/Dib_A")


class TestArribaAbajo(EscenaTemporal):
    def test_arriba(self):
        filas = diag.arriba(self.e, "Top/Grupo_A/Dib_A")
        self.assertEqual([f["ruta"] for f in filas], ["Top/Grupo_A/Dib_A", "Top/Grupo_A/Brillo", "Top/Grupo_A/Peg_G", "Top/Peg_Raiz"])
        self.assertEqual(filas[1]["tipo"], "GlowModule")

    def test_abajo(self):
        caminos = diag.abajo(self.e, "Top/Dib_B")
        self.assertEqual(len(caminos), 1)
        self.assertEqual([p["tipo"] for p in caminos[0]["pasos"]], ["COMPOSITE", "DISPLAY"])
        self.assertEqual(caminos[0]["termina"], "DISPLAY")
        self.assertEqual(caminos[0]["pasos"][0]["puertos"], len(self.e.puertos_composite("Top/Composite")))
        self.assertFalse(caminos[0]["pasos"][0]["apagado"])

    def test_abajo_atraviesa_grupo(self):
        caminos = diag.abajo(self.e, "Top/Grupo_A/Dib_A")
        self.assertEqual(caminos[0]["pasos"][0]["ruta"], "Top/Composite")

    def test_abajo_tope_de_caminos(self):
        self.assertEqual(len(diag.abajo(self.e, "Top/Peg_Raiz", max_caminos=2)), 2)

    def test_cli(self):
        rc, out, err = self.cli("abajo", str(self.xstage), "Top/Dib_B", "--max-caminos", "1")
        self.assertEqual(rc, 0, err)
        self.assertIn("DISPLAY", out)
        rc, out, err = self.cli("arriba", str(self.xstage), "Top/Grupo_A/Dib_A", "--json")
        self.assertEqual(rc, 0, err)
        self.assertEqual(len(json.loads(out)["resultado"]), 4)


class TestComparar(EscenaTemporal):
    def piezas(self, factor=(1.0, 1.0), mover=None):
        out = []
        for f in self.ev.nodos(1, tipos=("READ",)):
            m = [[v * factor[0] for v in f["matriz"][0]], [v * factor[1] for v in f["matriz"][1]]]
            if mover == f["ruta"]:
                m[0][2] += 0.5
            out.append({"id": f["ruta"], "matriz_campo": m})
        return out

    def test_identicas(self):
        d = diag.comparar(self.e, self.ev, self.piezas(), 1)
        self.assertEqual(d["fuera"], [])
        self.assertEqual(d["comparadas"], d["ok"])
        self.assertGreaterEqual(d["ok"], 3)

    def test_escala_esperada(self):
        piezas = self.piezas((4 / 3, 1.0))
        malo = diag.comparar(self.e, self.ev, piezas, 1)
        self.assertGreater(len(malo["fuera"]), 0)               # sin declarar la escala, no coincide
        bueno = diag.comparar(self.e, self.ev, piezas, 1, escala_x=4 / 3, escala_y=1.0)
        self.assertEqual(bueno["fuera"], [])

    def test_pieza_movida_y_no_listados(self):
        piezas = [p for p in self.piezas(mover="Top/Dib_B") if p["id"] != "Top/Grupo_A/Dib_A"]
        d = diag.comparar(self.e, self.ev, piezas, 1)
        self.assertEqual([f["id"] for f in d["fuera"]], ["Top/Dib_B"])
        self.assertAlmostEqual(d["fuera"][0]["error_max"], 0.5)
        self.assertEqual(d["read_dibujables_no_listados"], ["Top/Grupo_A/Dib_A"])

    def test_ids_ajenos_y_repetidos(self):
        piezas = self.piezas() + self.piezas()[:1] + [{"id": "Top/Composite", "matriz_campo": [[1, 0, 0], [0, 1, 0]]}]
        d = diag.comparar(self.e, self.ev, piezas, 1)
        self.assertEqual(d["no_estan_en_escena_o_no_son_read"], ["Top/Composite"])
        self.assertEqual(d["fuera"], [])

    def test_cli(self):
        p = self.dir / "piezas.json"
        p.write_text(json.dumps({"piezas": self.piezas((4 / 3, 1.0))}), encoding="utf-8")
        rc, out, err = self.cli("comparar", str(self.xstage), str(p), "--cuadro", "1", "--escala-x", "1.3333333333", "--json")
        self.assertEqual(rc, 0, err)
        d = json.loads(out)["resultado"]
        self.assertEqual(d["fuera"], [])
        rc, out, _ = self.cli("comparar", str(self.xstage), str(p), "--cuadro", "1")
        self.assertEqual(rc, 0)
        self.assertIn("comparadas", out)


if __name__ == "__main__":
    unittest.main()
