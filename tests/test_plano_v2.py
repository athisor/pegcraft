"""Paso 5.3 parte 2: `compilar`, `planofmt`, `gpu/render_lote` y `medir/render` sobre `bake2` y `scene_ir` 1.3.

Escenas 100 % sinteticas. El plano v2 (compilar/plano_v2.py) guarda esqueleto + series por pieza + activos; rearmar un cuadro da el documento horneado igual al dedo.

    python -m unittest discover -s tests -p "test_plano_v2.py"      (con un Python que tenga numpy, Pillow y safetensors)
"""
import copy
import json
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import bake2_util as U  # noqa: E402

try:
    import safetensors  # noqa: F401
except ImportError:
    raise unittest.SkipTest("falta el extra opcional 'compilar' (safetensors)")

import numpy as np  # noqa: E402

from pegcraft.bake2 import hornear, procedencia as PR  # noqa: E402
from pegcraft.compilar import avisos as AV, cli as KC, plano as PL, plano_v2 as P2  # noqa: E402
from pegcraft.planofmt import desde_ir, exportar, tensores  # noqa: E402


def _cli(*args):
    return subprocess.run([sys.executable, "-m", "pegcraft", *args], capture_output=True, text=True, cwd=str(U.RAIZ))


def _doc(f, dx, extra_pieza=False, version=1.3):
    """Documento 1.3 sintetico de un fotograma `f`: dos piezas (un grupo con formas y una tarjeta sin `transform`), mas un grupo de efecto (con blur) sin pieza."""
    def piece(key, src, ports, order, depth, m):
        return {"key": key, "source": src, "ports": ports, "matrix": m, "order": order, "depth": depth, "extra": {"tipo": "READ", "artes": ["line"], "avisos": [], "dibujo": "elements/E/E-1.tvg"}}
    forma = {"type": "shape", "geometry": {"rect": {"x": 0, "y": 0, "width": 10, "height": 10}}, "fill": {"paint": {"type": "solid", "color": "#ff0000"}}}
    capas = [{"type": "group", "id": "efecto", "blur": 2.5, "children": [
        {"type": "group", "id": "Top/A", "transform": [0.1 + dx, 0.0, 0.0, -0.1, 100.0 + f, 50.25], "children": [forma],
         "piece": piece("Top/A@0", "Top/A", [0], 0, 0.125, [1.0000001, 0.25, 0.0, 1 / 3, 2.5 + dx, 7.0])}]},
        {"type": "shape", "id": "Top/Tarjeta", "geometry": {"rect": {"x": 0, "y": 0, "width": 64, "height": 32}}, "fill": {"paint": {"type": "solid", "color": "#0000ff80"}},
         "piece": piece("Top/Tarjeta@1", "Top/Tarjeta", [1], 1, -12.0, [1, 0, 0, 1, 0, 0]), "blend": "multiply"}]
    if extra_pieza:
        capas.append({"type": "group", "id": "Top/B", "transform": [1, 0, 0, 1, f, 0], "children": [forma], "piece": piece("Top/B@2", "Top/B", [2], 2, 0.5, [2, 0, 0, 2, 1, 1])})
    return {"scene_ir": version, "canvas": {"width": 64, "height": 32, "background": "#808080"}, "layers": capas}


class TestPlanoV2(unittest.TestCase):
    def setUp(self):
        self._t = tempfile.TemporaryDirectory()
        self.addCleanup(self._t.cleanup)
        self.dir = Path(self._t.name)

    def escribir(self, frames=(5, 6, 7), **kw):
        docs = {f: _doc(f, 0.01 * f, extra_pieza=(f == 7)) for f in frames}
        avisos = {f: ["C01: algo", "BL01: otra cosa"] if f == 5 else ["C01: algo"] for f in frames}
        est = P2.escribir(self.dir / "p", self.dir / "esc.xstage", list(frames), docs, avisos, residual=False, **kw)
        return docs, avisos, est

    def test_ida_y_vuelta_exacta_de_cada_cuadro(self):
        docs, avisos, est = self.escribir()
        P = PL.Plano(self.dir / "p")
        self.assertTrue(P.es_v2)
        for f, d in docs.items():
            self.assertEqual(P.cuadro_ir(f), d, f"cuadro {f}")
            self.assertEqual(P2.avisos_de(P, f), avisos[f])

    def test_no_repite_lo_que_no_cambia(self):
        docs, _, est = self.escribir()
        # f5 y f6 comparten estructura; f7 trae una pieza mas: 2 esqueletos. Los activos son por CONTENIDO: A y B (mismas formas) comparten uno, la tarjeta tiene otro
        self.assertEqual((est["esqueletos"], est["dibujos"], est["piezas"], est["frames"]), (2, 2, 3, 3))
        self.assertEqual(len(list((self.dir / "p" / "plano" / "dibujos").glob("*.json"))), 2)
        # 3 cuadros, 2 cuadros distintos (avisos): f6 y f7 comparten la lista de avisos pero no el esqueleto
        self.assertEqual(est["cuadros"], 3)

    def test_una_pieza_ausente_en_un_cuadro_no_sale(self):
        docs, _, _ = self.escribir()
        P = PL.Plano(self.dir / "p")
        self.assertEqual([p["piece"]["key"] for p in PR.piezas(P.cuadro_ir(5))], ["Top/A@0", "Top/Tarjeta@1"])
        self.assertEqual([p["piece"]["key"] for p in PR.piezas(P.cuadro_ir(7))], ["Top/A@0", "Top/Tarjeta@1", "Top/B@2"])
        self.assertTrue((P.T["extras_idx"][0] >= 0).tolist()[:2] == [True, True] and P.T["extras_idx"][0][2] == -1)

    def test_la_pieza_sin_transform_vuelve_sin_transform(self):
        self.escribir()
        P = PL.Plano(self.dir / "p")
        tarjeta = [n for n in PR.piezas(P.cuadro_ir(6)) if n["piece"]["key"] == "Top/Tarjeta@1"][0]
        self.assertNotIn("transform", tarjeta)
        self.assertEqual(tarjeta["blend"], "multiply")

    def test_f32_solo_pierde_la_matriz_de_origen(self):
        docs, _, _ = self.escribir()
        P = PL.Plano(self.dir / "p", exacto=False)
        d = P.cuadro_ir(6)
        a, b = PR.piezas(d)[0], PR.piezas(docs[6])[0]
        self.assertEqual(a["transform"], b["transform"])                  # el `transform` (lo que se dibuja) viene de `px`, siempre exacto
        self.assertEqual(a["piece"]["matrix"], b["piece"]["matrix"])      # `exacto` (F64) guarda tambien la matriz: `exacto=False` solo afecta al plano v1

    def test_la_cabecera_exige_scene_ir_1_3_y_un_lector_sin_ese_soporte_lo_rechaza(self):
        self.escribir()
        P = PL.Plano(self.dir / "p")
        self.assertEqual(P.formato["requiere"], [P2.REQUIERE])
        self.assertEqual(P.formato["version"], 4)
        antes = PL.REQUIERE_SOPORTADO
        PL.REQUIERE_SOPORTADO = ()
        try:
            with self.assertRaises(PL.PlanoNoSoportado):
                PL.Plano(self.dir / "p")
        finally:
            PL.REQUIERE_SOPORTADO = antes

    def test_conteo_de_avisos_por_codigo_de_regla(self):
        self.escribir()
        self.assertEqual(PL.Plano(self.dir / "p").formato["avisos"], {"BL01": 1, "C01": 3})      # n = avisos de las tablas del plano (3 cuadros distintos), no por fotograma
        self.assertEqual(AV.codigo("DF02/DC01 se midieron"), "DF02")
        self.assertEqual(AV.codigo("lector: sin metricas"), "lector")
        self.assertEqual(AV.codigo("dibujo ausente en disco: x"), "OTRO")

    def test_las_series_de_cada_pieza_estan_en_los_tensores(self):
        docs, _, _ = self.escribir()
        P = PL.Plano(self.dir / "p")
        piezas = [p["nombre"] for p in P.S["piezas"]]
        self.assertEqual(piezas, ["Top/A@0", "Top/Tarjeta@1", "Top/B@2"])
        o = piezas.index("Top/A@0")
        exacto = P.T["exacto"][1].reshape(3, P2.EX)[o]               # fotograma 6
        m = PR.piezas(docs[6])[0]["piece"]["matrix"]
        self.assertEqual([float(x) for x in exacto[:6]], [m[0], m[2], m[4], m[1], m[3], m[5]])      # [a, b, tx, c, d, ty] en filas
        self.assertEqual(float(exacto[7]), 0.125)                       # profundidad
        px = P.T["px"][1].reshape(3, P2.PX)
        self.assertEqual([float(x) for x in px[o]], PR.piezas(docs[6])[0]["transform"])
        self.assertTrue(np.isnan(px[piezas.index("Top/Tarjeta@1")]).all())      # la tarjeta no lleva transform

    def test_un_plano_del_horneador_anterior_no_se_lee(self):
        """El lector de planos ya no entiende los planos de `escena.json` (horneador retirado): `cuadro_ir` da `PlanoNoSoportado` y `cuadro` ya no existe."""
        self.escribir()
        P = PL.Plano(self.dir / "p")
        self.assertFalse(hasattr(P, "cuadro"))
        P.S["motor"] = "v1"                       # asi lo declaraba un plano compilado con el horneador anterior (sin la marca `motor: v2`)
        self.assertFalse(P.es_v2)
        with self.assertRaises(PL.PlanoNoSoportado):
            P.cuadro_ir(5)


class TestCompilarV2(unittest.TestCase):
    def setUp(self):
        self._t = tempfile.TemporaryDirectory()
        self.addCleanup(self._t.cleanup)
        self.dir = Path(self._t.name)
        spec = U.spec_marcadores()
        spec["fotogramas"] = 3
        self.escena = U.escribir_escena(self.dir / "escena", spec)

    def test_compilar_por_omision_es_v2_y_el_cuadro_es_el_horneado(self):
        res = KC.compilar(str(self.escena), [1, 2, 3], self.dir / "out", residual=False)
        self.assertEqual((res["motor"], res["piezas"], res["frames"], res["esqueletos"]), ("v2", 3, 3, 1))
        P = PL.Plano(self.dir / "out")
        for f in (1, 2, 3):
            self.assertEqual(P.cuadro_ir(f), hornear(self.escena, f, procedencia=True).scene_ir)
        fuentes = json.loads((self.dir / "out" / "plano" / "fuentes.json").read_text(encoding="utf-8"))
        (k, v), = fuentes["dibujos"].items()
        self.assertEqual(v["tvg"], "elements/Dibujo_A/Dibujo_A-1.tvg")
        self.assertEqual(len(v["sha256_tvg"]), 64)

    def test_compilar_ya_no_acepta_las_opciones_ni_el_motor_del_anterior(self):
        with self.assertRaises(TypeError):
            KC.compilar(str(self.escena), [1], self.dir / "o", glow_suma=True)
        with self.assertRaises(TypeError):
            KC.compilar(str(self.escena), [1], self.dir / "o", motor="v1")

    def test_cli_compilar_y_render_plano(self):
        r = _cli("compilar", str(self.escena), "--frames", "1:2", "--salida", str(self.dir / "c"), "--sin-residual")
        self.assertEqual(r.returncode, 0, r.stderr)
        self.assertEqual(json.loads(r.stdout)["motor"], "v2")
        if not U.HAY_EXE:
            self.skipTest("falta el binario pegcraft-render")
        png = self.dir / "r.png"
        r = _cli("render-plano", str(self.dir / "c"), "--frame", "2", "--out", str(png))
        self.assertEqual(r.returncode, 0, r.stderr)
        from PIL import Image
        v = self.dir / "v.png"
        r = _cli("ver", str(self.escena), "2", "-o", str(v))
        self.assertEqual(r.returncode, 0, r.stderr)
        a, b = np.asarray(Image.open(png)).astype(int), np.asarray(Image.open(v)).astype(int)
        self.assertEqual(int(np.abs(a - b).max()), 0)          # el cuadro del plano rinde IGUAL que hornear y dibujar de una vez

    def test_conservar_horneado_deja_los_documentos(self):
        KC.compilar(str(self.escena), [1], self.dir / "o", residual=False, conservar_horneado=True)
        doc = json.loads((self.dir / "o" / "_horneado" / "scene_ir_f1.json").read_text(encoding="utf-8"))
        self.assertEqual(doc["scene_ir"], 1.3)


class TestPlanofmtV2(unittest.TestCase):
    def setUp(self):
        self._t = tempfile.TemporaryDirectory()
        self.addCleanup(self._t.cleanup)
        self.dir = Path(self._t.name)
        spec = U.spec_marcadores()
        spec["fotogramas"] = 2
        self.escena = U.escribir_escena(self.dir / "escena", spec)

    def test_exportar_v2_escribe_series_por_pieza_y_activos(self):
        res = exportar.exportar(self.escena, 1, 2, self.dir / "o")
        self.assertEqual((res["pegs"], res["dibujos"]), (3, 1))
        an = json.loads((self.dir / "o" / "plano" / "anim" / "escena.anim.json").read_text(encoding="utf-8"))
        self.assertEqual(len(an["exposure"]), 3)
        nombres = sorted({c["path"][1] for c in an["channels"]})
        self.assertEqual(nombres, ["Top/M0@0", "Top/M1@1", "Top/M2@2"])
        fuentes = json.loads((self.dir / "o" / "biblioteca" / "rigs" / "escena" / "fuentes.json").read_text(encoding="utf-8"))
        (v,) = fuentes["dibujos"].values()
        self.assertEqual(v["tvg"], "elements/Dibujo_A/Dibujo_A-1.tvg")

    def test_exportar_ya_no_acepta_las_opciones_ni_el_motor_del_anterior(self):
        with self.assertRaises(TypeError):
            exportar.exportar(self.escena, 1, 1, self.dir / "o", excluir="x")
        with self.assertRaises(TypeError):
            exportar.exportar(self.escena, 1, 1, self.dir / "o", motor="v1")

    def test_tensores_sobre_la_vista_por_pieza(self):
        exportar.exportar(self.escena, 1, 2, self.dir / "o")
        J = {f: desde_ir.escena_de_ir(hornear(self.escena, f, procedencia=True).scene_ir, [], self.dir / "act") for f in (1, 2)}
        t = tensores.escribir(self.dir / "o" / "plano", J)
        self.assertEqual(t["baked"], [2, 3 * tensores.BK])
        v = tensores.verificar(self.dir / "o" / "plano", J)
        self.assertLess(v["err_baked_f32"], 1e-5)

    def test_escena_de_ir_es_la_forma_por_pieza(self):
        doc = hornear(self.escena, 1, procedencia=True).scene_ir
        e = desde_ir.escena_de_ir(doc, ["x"], self.dir / "act")
        self.assertEqual([p["id"] for p in e["piezas"]], ["Top/M0", "Top/M1", "Top/M2"])
        self.assertEqual([p["puertos"] for p in e["piezas"]], [[0], [1], [2]])
        self.assertEqual([p["orden"] for p in e["piezas"]], [0, 1, 2])
        self.assertEqual(e["tamano"], [1920, 1080])
        self.assertEqual(e["avisos"], ["x"])
        for p in e["piezas"]:
            self.assertTrue((self.dir / "act" / Path(p["dibujo"]).name).is_file())


@unittest.skipUnless(U.HAY_EXE, "falta el binario pegcraft-render")
class TestRenderV2(unittest.TestCase):
    def setUp(self):
        self._t = tempfile.TemporaryDirectory()
        self.addCleanup(self._t.cleanup)
        self.dir = Path(self._t.name)
        self.escena = U.escribir_escena(self.dir / "escena", U.spec_marcadores())

    def test_pieza_sola_dibuja_una_sola_pieza_sobre_fondo_transparente(self):
        from PIL import Image
        from pegcraft.medir.render import renderizar_ir, renderizar_pieza_sola_ir
        ruta = self.dir / "d.json"
        ruta.write_text(json.dumps(hornear(self.escena, 1, procedencia=True).scene_ir), encoding="utf-8")
        todo, una = self.dir / "todo.png", self.dir / "una.png"
        renderizar_ir(ruta, todo, "transparente")
        self.assertEqual(renderizar_pieza_sola_ir(ruta, ["Top/M1"], una), str(una))
        a, b = np.asarray(Image.open(todo))[..., 3].astype(int), np.asarray(Image.open(una))[..., 3].astype(int)
        self.assertEqual(a.shape, b.shape)
        self.assertEqual(int(b[0, 0]), 0)                                  # fondo transparente
        self.assertTrue(0 < int((b > 0).sum()) < int((a > 0).sum()))      # una pieza, no las tres
        self.assertIsNone(renderizar_pieza_sola_ir(ruta, ["no existe"], self.dir / "x.png"))

    def test_render_cli_v2_dibuja_un_scene_ir_y_rechaza_flags_del_crate(self):
        ruta = self.dir / "d.json"
        ruta.write_text(json.dumps(hornear(self.escena, 1).scene_ir), encoding="utf-8")
        r = _cli("render", str(ruta), "--out", str(self.dir / "r.png"))
        self.assertEqual(r.returncode, 0, r.stderr)
        self.assertTrue((self.dir / "r.png").is_file())
        r = _cli("render", str(ruta), "--out", str(self.dir / "r2.png"), "--", "--sin-recorte")
        self.assertEqual(r.returncode, 2)

    def test_diag_solos_v2_con_la_misma_pieza_de_referencia_da_iou_uno(self):
        from PIL import Image
        from pegcraft.diag.solos import solos
        # LN01: una linea de menos de ~1 px no llega a alfa 0,5 (el perfil de linea la reparte en 2-3 px y `solos` cuenta alfa > 0,5): se agranda el marcador M2
        spec = U.spec_marcadores()
        for n in spec["nodos"]:
            if n.get("nombre") == "M2":
                n["attrs"]["scale/x"] = n["attrs"]["scale/y"] = 0.6
        escena = U.escribir_escena(self.dir / "escena_grande", spec)
        ruta = self.dir / "d.json"
        ruta.write_text(json.dumps(hornear(escena, 1, procedencia=True).scene_ir), encoding="utf-8")
        ref = self.dir / "ref"
        ref.mkdir()
        from pegcraft.medir.render import renderizar_pieza_sola_ir
        renderizar_pieza_sola_ir(ruta, ["Top/M2"], ref / "m2-0001.png")      # el "solo de Harmony" de la prueba es la misma pieza
        res = solos(str(ruta), str(ref), str(self.dir / "s"), ["m2=Top/M2"], 1)
        self.assertEqual(res["m2"]["iou"], 1.0)
        with self.assertRaises(TypeError):
            solos(str(ruta), str(ref), str(self.dir / "s"), ["m2=Top/M2"], 1, capas=["line"])

    def test_render_lote_v2_cpu_y_gpu_dibujan_lo_mismo(self):
        from pegcraft.gpu import render_lote as RL
        KC.compilar(str(self.escena), [1], self.dir / "c", residual=False)
        P = PL.Plano(self.dir / "c")
        rutas, _ = RL.escribir_escenas(P, "todos", self.dir / "escenas")
        self.assertEqual([r.name for r in rutas], ["f0001.json"])
        self.assertEqual(json.loads(rutas[0].read_text(encoding="utf-8")), hornear(self.escena, 1, procedencia=True).scene_ir)
        t, _ = RL.render_cpu(rutas, self.dir / "cpu")
        self.assertEqual(len(t), 1)
        self.assertTrue((self.dir / "cpu" / "f0001.png").is_file())
        if not Path(RL.GPU_EXE).is_file():
            self.skipTest("falta pegcraft-gpu")
        try:
            j, _ = RL.render_gpu_ir(rutas, self.dir / "gpu", fallback_cpu=True)
        except RuntimeError as ex:               # sin adaptador wgpu
            self.skipTest(str(ex)[:120])
        self.assertEqual(j["cuadros_por_s"] > 0, True)
        f = RL.comparar(self.dir / "cpu", self.dir / "gpu", ["f0001"])
        self.assertEqual(f[0]["pct_mayor_24"], 0.0)       # GPU y CPU no son bit a bit (antialias): ningun pixel difiere en mas de 24 niveles (la metrica de `comparar`)


class TestNombresDePieza(unittest.TestCase):
    """`planofmt.comun.nombres_piezas` (antes `exportar._nombres`): la misma regla de nombres para el plano y para los tensores."""

    def test_id_arroba_puertos_y_sufijo_si_se_repite(self):
        from pegcraft.planofmt import comun
        piezas = [{"id": "Top/A", "puertos": [0]}, {"id": "Top/A", "puertos": [0]}, {"id": "Top/A", "puertos": [1, 2]}, {"id": "Top/B"}, {"id": "Top/A", "puertos": [0]}]
        self.assertEqual(comun.nombres_piezas(piezas), ["Top/A@0", "Top/A@0#1", "Top/A@1.2", "Top/B@", "Top/A@0#2"])


if __name__ == "__main__":
    unittest.main()
