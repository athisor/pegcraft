"""Pruebas de tools/censo.py sobre una carpeta temporal con archivos sintéticos (nada de producción).

    python -I -m unittest discover -s . -t .. -p "test_censo.py"
"""
import json
import shutil
import sys
import tempfile
import unittest
from pathlib import Path

sys.dont_write_bytecode = True
RAIZ = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(RAIZ.parent))
sys.path.insert(0, str(RAIZ / "tools"))
sys.path.insert(0, str(RAIZ / "sintetico"))
import censo  # noqa: E402
import tvg_minimo as w  # noqa: E402

CASOS = RAIZ / "tests" / "fixtures" / "lector" / "casos"

XSTAGE_RARO = """<?xml version="1.0" encoding="UTF-8"?>
<project source="sintetico"><options><metrics unitAspectRatioX="4" unitAspectRatioY="3" numberOfUnitsX="24" numberOfUnitsY="24" numberOfUnitsZ="12"/></options>
<scenes><scene name="Top" nbframes="2"><columns/><rootgroup name="Top"><nodeslist>
<module type="READ" name="Dib" pos="0,0,0"><attrs><offset><x val="0"/></offset><opacity val="50" col="OP"/></attrs></module>
<module type="BLUR_RARO" name="Raro" pos="0,0,0"/>
<module type="PEG" name="Peg" pos="0,0,0"/>
</nodeslist><linkedlist><link out="Peg" in="Raro"/><link out="Raro" in="Dib"/></linkedlist></rootgroup></scene></scenes></project>
"""

PLT = "ToonBoomAnimationInc PaletteFile 2\nSolid rojo 0x0d00000000000001 255 0 0 255\n"


class TestCenso(unittest.TestCase):
    def setUp(self):
        self.tmp = Path(tempfile.mkdtemp(prefix="censo_"))
        d = self.tmp / "escena"
        d.mkdir()
        shutil.copy(CASOS / "c02_read_peg_estatico.xstage", d / "buena.xstage")
        (d / "rara.xstage").write_text(XSTAGE_RARO, encoding="utf-8")
        (d / "rota.xstage").write_text("<project><scenes>", encoding="utf-8")
        (d / "buena.xstage~").write_text("respaldo", encoding="utf-8")
        (d / "vieja.bak").mkdir()
        (d / "vieja.bak" / "x.xstage").write_text("respaldo", encoding="utf-8")
        c, l = w.forma(w.rectangulo(-10, -10, 10, 10), relleno=1, linea=2, grosor=1)
        w.escribir_archivo(d / "d.tvg", {"paleta": [], "artes": {"colour": c, "line": l}})
        (d / "basura.tvg").write_bytes(b"no es un tvg")
        (d / "p.plt").write_text(PLT, encoding="utf-8")
        self.salida = self.tmp / "out" / "censo.jsonl"

    def tearDown(self):
        shutil.rmtree(self.tmp, ignore_errors=True)

    def filas(self):
        return {Path(f["ruta"]).name: f for f in censo.leer_filas(self.salida)}

    def test_recorrer_salta_respaldos(self):
        nombres = sorted(Path(r).name for r in censo.recorrer([self.tmp]))
        self.assertEqual(nombres, ["basura.tvg", "buena.xstage", "d.tvg", "p.plt", "rara.xstage", "rota.xstage"])

    def test_correr_registra_estados_y_desconocidos(self):
        st = censo.correr([self.tmp], self.salida, procesos=1)
        self.assertEqual(st["nuevas"], 6)
        f = self.filas()
        self.assertEqual(f["buena.xstage"]["estado"], "ok")
        self.assertEqual(f["d.tvg"]["estado"], "ok")
        self.assertEqual(f["p.plt"]["estado"], "ok")
        self.assertEqual(f["p.plt"]["colores"], 1)
        self.assertEqual(f["rota.xstage"]["estado"], "error")
        self.assertEqual(f["rota.xstage"]["exc"], "ValueError")
        self.assertTrue(f["rota.xstage"]["causa"].startswith("xstage:abrir:ValueError"))
        self.assertEqual(f["basura.tvg"]["estado"], "error")
        rara = f["rara.xstage"]
        self.assertEqual(rara["estado"], "ok")
        self.assertEqual(rara["tipos_desconocidos"], {"BLUR_RARO": 1})
        self.assertEqual(rara["tipos_desconocidos_en_cadena"], {"BLUR_RARO": 1})
        self.assertEqual(rara["attrs_ignorados_animados"], {"READ:opacity": 1})
        self.assertNotIn("READ:offset/x", rara["attrs_ignorados"])

    def test_reanuda_y_limita(self):
        st = censo.correr([self.tmp], self.salida, maximo=2, procesos=1)
        self.assertEqual(st["nuevas"], 2)
        st = censo.correr([self.tmp], self.salida, procesos=1)
        self.assertEqual((st["nuevas"], st["saltadas"]), (4, 2))
        self.assertEqual(len(self.filas()), 6)

    def test_paralelo_igual_que_secuencial(self):
        censo.correr([self.tmp], self.salida, procesos=2)
        f = self.filas()
        self.assertEqual(len(f), 6)
        self.assertEqual(sorted(k for k, v in f.items() if v["estado"] != "ok"), ["basura.tvg", "rota.xstage"])

    def test_informe(self):
        censo.correr([self.tmp], self.salida, procesos=1)
        inf = censo.informe(censo.leer_filas(self.salida))
        self.assertEqual(inf["total"]["total"], 6)
        self.assertEqual(inf["total"]["ok"], 4)
        self.assertEqual(inf["por_tipo"]["xstage"]["pct_ok"], 66.67)
        self.assertEqual({c["causa"].split(":")[0] for c in inf["causas"]}, {"xstage", "tvg"})
        self.assertIn("BLUR_RARO", censo.informe_md(inf))

    def test_informe_por_carpeta(self):
        censo.correr([self.tmp], self.salida, procesos=1)
        otra = str(self.tmp / "no_existe")
        inf = censo.informe(censo.leer_filas(self.salida), raices=[str(self.tmp / "escena"), otra])
        self.assertEqual(inf["por_raiz"][str(self.tmp / "escena")], {"xstage": 3, "tvg": 2, "plt": 1, "no_ok": 2})
        self.assertEqual(inf["por_raiz"][otra], {"xstage": 0, "tvg": 0, "plt": 0, "no_ok": 0})
        self.assertIn("Por carpeta", censo.informe_md(inf))

    def test_normalizar_agrupa(self):
        r1 = "X:" + "\\x\\y.xstage"
        r2 = "Y:" + "\\z.xstage"
        a = censo.normalizar(f"nodo repetido: 'Top/A_12' en {r1} linea 33")
        b = censo.normalizar(f"nodo repetido: 'Top/B' en {r2} linea 7")
        self.assertEqual(a, b)


if __name__ == "__main__":
    unittest.main()
