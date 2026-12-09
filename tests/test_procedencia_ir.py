"""Paso 5.3 parte 2, D1: `scene_ir` 1.3 con `piece` (procedencia) emitido por `bake2` y su descomposicion en esqueleto + series.

Escenas 100 % sinteticas (`bake2_util`). El contrato esta en docs/formato/scene-ir.md §3.4; las pruebas del lado Rust, en
crates/pegcraft-scene-ir/tests/doradas_v1_3.rs.

    python -m unittest discover -s tests -p "test_procedencia_ir.py"      (con un Python que tenga numpy y Pillow)
"""
import copy
import json
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import bake2_util as U  # noqa: E402

from pegcraft.bake2 import hornear, procedencia as PR  # noqa: E402


def spec_con_matte_repetido():
    """Marcadores M0, M1, M2 y una cuarta imagen `M3` que es la fuente de matte (puerto 1) de M0 Y de M1: la misma fuente aparece dos veces."""
    spec = U.spec_marcadores()
    spec["nodos"].insert(1, {"tipo": "READ", "nombre": "M3", "attrs": {"drawing/element": {"col": "Col_Dibujo"}, "scale/x": 0.05, "scale/y": 0.05}})
    spec["enlaces"] += [{"origen": "M3", "destino": "M0", "puerto_destino": 1}, {"origen": "M3", "destino": "M1", "puerto_destino": 1}]
    return spec


class Base(unittest.TestCase):
    def setUp(self):
        self._t = tempfile.TemporaryDirectory()
        self.addCleanup(self._t.cleanup)
        self.dir = Path(self._t.name)
        self.simple = U.escribir_escena(self.dir / "a", U.spec_marcadores())
        self.matte = U.escribir_escena(self.dir / "b", spec_con_matte_repetido())


class TestEmision(Base):
    def test_sin_procedencia_el_documento_es_el_de_siempre(self):
        ir = hornear(self.simple, 1).scene_ir
        self.assertEqual(ir["scene_ir"], 1.1)
        self.assertEqual(PR.piezas(ir), [])
        self.assertNotIn("piece", json.dumps(ir))

    def test_con_procedencia_es_1_3_y_cada_lectura_lleva_su_pieza(self):
        ir = hornear(self.simple, 1, procedencia=True).scene_ir
        self.assertEqual(ir["scene_ir"], 1.3)
        ps = [n["piece"] for n in PR.piezas(ir)]
        self.assertEqual([p["key"] for p in ps], ["Top/M0@0", "Top/M1@1", "Top/M2@2"])
        self.assertEqual([p["order"] for p in ps], [0, 1, 2])
        self.assertEqual([p["source"] for p in ps], ["Top/M0", "Top/M1", "Top/M2"])
        self.assertEqual([p["ports"] for p in ps], [[0], [1], [2]])
        for p in ps:
            self.assertEqual(len(p["matrix"]), 6)
            self.assertEqual(p["extra"]["tipo"], "READ")
            self.assertEqual(p["extra"]["artes"], ["line"])
            self.assertTrue(p["extra"]["dibujo"].endswith(".tvg"))

    def test_la_matriz_de_origen_es_la_mundo_de_la_pieza(self):
        # los tres marcadores tienen escalas 0,10 / 0,15 / 0,20 y desplazamientos distintos: la matriz mundo las trae
        ps = {n["piece"]["source"]: n["piece"]["matrix"] for n in PR.piezas(hornear(self.simple, 1, procedencia=True).scene_ir)}
        self.assertAlmostEqual(ps["Top/M0"][0], 0.10)
        self.assertAlmostEqual(ps["Top/M1"][0], 0.15)
        self.assertAlmostEqual(ps["Top/M2"][3], 0.20)
        self.assertNotEqual(ps["Top/M1"][4], 0.0)           # el desplazamiento de M1 (3 campos en x) esta en `e`
        self.assertEqual(ps["Top/M0"][4], 0.0)

    def test_la_procedencia_no_cambia_el_dibujo(self):
        # quitando `piece` y bajando la version queda EXACTAMENTE el documento sin procedencia (la misma estructura, los mismos numeros)
        for escena in (self.simple, self.matte):
            plano = hornear(escena, 1).scene_ir
            con = hornear(escena, 1, procedencia=True).scene_ir
            self.assertEqual(PR.sin_procedencia(con), plano)
        # y los mismos avisos
        self.assertEqual(hornear(self.matte, 1).avisos, hornear(self.matte, 1, procedencia=True).avisos)

    @unittest.skipUnless(U.HAY_EXE, "falta el binario pegcraft-render")
    def test_la_procedencia_no_cambia_ni_un_pixel(self):
        from PIL import Image
        import numpy as np
        from pegcraft.medir.render import renderizar_ir
        for i, doc in enumerate((hornear(self.matte, 1).scene_ir, hornear(self.matte, 1, procedencia=True).scene_ir)):
            ruta = self.dir / f"d{i}.json"
            ruta.write_text(json.dumps(doc), encoding="utf-8")
            renderizar_ir(ruta, self.dir / f"d{i}.png")
        a = np.asarray(Image.open(self.dir / "d0.png"))
        b = np.asarray(Image.open(self.dir / "d1.png"))
        self.assertEqual(a.shape, b.shape)
        self.assertEqual(int(np.abs(a.astype(int) - b.astype(int)).max()), 0)

    def test_una_fuente_repetida_lleva_clave_con_numeral(self):
        ir = hornear(self.matte, 1, procedencia=True).scene_ir
        claves = [n["piece"]["key"] for n in PR.piezas(ir)]
        self.assertEqual(len(claves), len(set(claves)), claves)
        self.assertEqual([c for c in claves if c.startswith("Top/M3@")], ["Top/M3@", "Top/M3@#1"])

    def test_la_fuente_de_un_matte_tambien_es_pieza_y_va_antes_que_la_siguiente(self):
        claves = [n["piece"]["key"] for n in PR.piezas(hornear(self.matte, 1, procedencia=True).scene_ir)]
        self.assertEqual(claves, ["Top/M0@0", "Top/M3@", "Top/M1@1", "Top/M3@#1", "Top/M2@2"])

    def test_la_clave_es_estable_entre_fotogramas(self):
        spec = U.spec_marcadores()
        spec["fotogramas"] = 3
        esc = U.escribir_escena(self.dir / "c", spec)
        claves = [[n["piece"]["key"] for n in PR.piezas(hornear(esc, f, procedencia=True).scene_ir)] for f in (1, 2, 3)]
        self.assertEqual(claves[0], claves[1])
        self.assertEqual(claves[1], claves[2])


class TestDescomposicion(Base):
    def docs(self):
        return [hornear(e, 1, procedencia=True).scene_ir for e in (self.simple, self.matte)]

    def test_ida_y_vuelta_exacta(self):
        for doc in self.docs():
            esq, series = PR.descomponer(doc)
            self.assertEqual(PR.rearmar(esq, series), doc)
            # sobrevive a JSON (los activos y el esqueleto se guardan asi): los decimales no cambian
            esq2, series2 = json.loads(json.dumps(esq)), json.loads(json.dumps(series))
            self.assertEqual(PR.rearmar(esq2, series2), doc)

    def test_el_esqueleto_no_lleva_lo_que_cambia_por_fotograma(self):
        esq, series = PR.descomponer(self.docs()[1])
        texto = json.dumps(esq)
        self.assertNotIn("transform", texto)
        self.assertNotIn('"children": [{"type": "shape"', texto)           # el contenido de las piezas va en las series
        self.assertEqual([s["key"] for s in series], ["Top/M0@0", "Top/M3@", "Top/M1@1", "Top/M3@#1", "Top/M2@2"])
        for s in series:
            self.assertEqual(len(s["transform"]), 6)
            self.assertEqual(s["contenido"]["type"], "group")

    def test_un_documento_se_vuelve_a_armar_sin_que_el_original_cambie(self):
        doc = self.docs()[0]
        antes = copy.deepcopy(doc)
        esq, series = PR.descomponer(doc)
        series[0]["transform"][0] += 1.0
        self.assertEqual(doc, antes)

    def test_una_pieza_sin_matriz_no_se_descompone(self):
        doc = self.docs()[0]
        del PR.piezas(doc)[0]["piece"]["matrix"]
        with self.assertRaises(PR.PiezaIncompleta):
            PR.descomponer(doc)

    def test_clave_de_activo_depende_del_contenido(self):
        a, b = PR.clave_activo({"type": "group", "children": []}), PR.clave_activo({"children": [], "type": "group"})
        self.assertEqual(a, b)
        self.assertNotEqual(a, PR.clave_activo({"type": "group", "children": [{}]}))

    def test_solo_piezas_deja_solo_lo_pedido_y_sin_fondo(self):
        doc = hornear(self.simple, 1, procedencia=True).scene_ir
        solo = PR.solo_piezas(doc, {"Top/M1"})
        self.assertEqual([n["piece"]["key"] for n in PR.piezas(solo)], ["Top/M1@1"])
        self.assertNotIn("background", solo["canvas"])
        self.assertEqual(PR.piezas(PR.solo_piezas(doc, {"no existe"})), [])


class TestNumerar(unittest.TestCase):
    def test_numerar_pone_clave_y_orden_en_el_orden_de_recorrido(self):
        capas = [{"type": "group", "children": [{"type": "group", "piece": {"source": "A", "ports": [0]}, "children": []},
                                                {"type": "group", "piece": {"source": "A", "ports": [0]}, "children": []}]},
                 {"type": "group", "piece": {"source": "B", "ports": []}, "children": [],
                  "mattes": [{"mode": "inside", "source": {"type": "group", "piece": {"source": "A", "ports": [0]}, "children": []}}]}]
        self.assertEqual(PR.numerar(capas), 4)
        self.assertEqual([n["piece"]["key"] for n in PR.recorrer(capas) if "piece" in n], ["A@0", "A@0#1", "B@", "A@0#2"])
        self.assertEqual([n["piece"]["order"] for n in PR.recorrer(capas) if "piece" in n], [0, 1, 2, 3])


if __name__ == "__main__":
    unittest.main()
