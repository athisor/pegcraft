"""Retiro del visor heredado (`pegcraft-viewer-craft`) y del modo `escena.json` de los crates (decision D10, 30-11-2026).

Lo que se comprueba: el visor y `legacy.rs` no existen, `pegcraft-render` y `pegcraft-gpu` solo aceptan el subcomando `scene-ir`, el Python ya no tiene las entradas
del formato anterior y `tools/empaquetar` empaqueta `pegcraft-estudio` (crate `pegcraft-ui-app`). Todo sintetico; los binarios se usan solo si estan compilados.

    python -m unittest discover -s tests -p "test_retiro_crates.py"
"""
import importlib.util
import inspect
import json
import os
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parent))
import bake2_util as U  # noqa: E402

RAIZ = U.RAIZ
EXE_GPU = Path(os.environ["PEGCRAFT_GPU_EXE"]) if os.environ.get("PEGCRAFT_GPU_EXE") else RAIZ / "crates" / "target" / "release" / "pegcraft-gpu.exe"


def _cargar_empaquetar():
    ruta = RAIZ / "tools" / "empaquetar" / "empaquetar.py"
    esp = importlib.util.spec_from_file_location("empaquetar_bajo_prueba", ruta)
    m = importlib.util.module_from_spec(esp)
    esp.loader.exec_module(m)
    return m


class TestCratesSinVisorNiModoHeredado(unittest.TestCase):
    def test_el_visor_heredado_y_legacy_no_existen(self):
        self.assertFalse((RAIZ / "crates" / "pegcraft-viewer-craft").exists())
        self.assertFalse((RAIZ / "crates" / "pegcraft-gpu" / "src" / "legacy.rs").exists())
        self.assertFalse((RAIZ / "scripts" / "grafo_visor.py").exists())    # solo servia a la vista de nodos del visor retirado

    def test_el_workspace_ya_no_excluye_nada(self):
        t = (RAIZ / "crates" / "Cargo.toml").read_text(encoding="utf-8")
        self.assertNotIn("exclude", t)
        self.assertNotIn("viewer-craft", t)

    def test_pegcraft_render_ya_no_depende_de_kurbo_tiny_skia_ni_roxmltree(self):
        t = (RAIZ / "crates" / "pegcraft-render" / "Cargo.toml").read_text(encoding="utf-8")
        # `serde_json` volvio con `lote` (escribe su resumen y las lineas de tiempos); la entrada del modo retirado la rechaza `test_pegcraft_render_rechaza_un_escena_json`
        for dep in ("kurbo", "tiny-skia", "roxmltree"):
            self.assertNotIn(dep, t)

    def test_pegcraft_gpu_no_declara_el_modo_heredado(self):
        self.assertNotIn("legacy", (RAIZ / "crates" / "pegcraft-gpu" / "src" / "lib.rs").read_text(encoding="utf-8"))
        self.assertNotIn("roxmltree", (RAIZ / "crates" / "pegcraft-gpu" / "Cargo.toml").read_text(encoding="utf-8"))

    @unittest.skipUnless(U.HAY_EXE, "falta el binario pegcraft-render")
    def test_pegcraft_render_rechaza_un_escena_json(self):
        with tempfile.TemporaryDirectory() as t:
            ej = Path(t) / "escena.json"
            ej.write_text(json.dumps({"piezas": []}), encoding="utf-8")
            r = subprocess.run([str(U.config.EXE), str(ej), "--out", str(Path(t) / "x.png")], capture_output=True, text=True)
            self.assertEqual(r.returncode, 2, r.stderr)
            self.assertIn("scene-ir", r.stderr)
            self.assertFalse((Path(t) / "x.png").exists())

    @unittest.skipUnless(EXE_GPU.is_file(), "falta el binario pegcraft-gpu")
    def test_pegcraft_gpu_rechaza_un_escena_json_y_no_conoce_el_modo_lote(self):
        with tempfile.TemporaryDirectory() as t:
            ej = Path(t) / "escena.json"
            ej.write_text(json.dumps({"piezas": []}), encoding="utf-8")
            for args in ([str(ej), "--out", str(Path(t) / "x.png")], ["--lote", t, "--outdir", t]):
                r = subprocess.run([str(EXE_GPU), *args], capture_output=True, text=True)
                self.assertEqual(r.returncode, 2, r.stderr)
                self.assertIn("scene-ir", r.stderr)


class TestPythonSinElFormatoAnterior(unittest.TestCase):
    def test_medir_render_solo_tiene_las_entradas_scene_ir(self):
        from pegcraft.medir import render
        for n in ("renderizar", "renderizar_pieza_sola"):
            self.assertFalse(hasattr(render, n), n)
        self.assertTrue(callable(render.renderizar_ir) and callable(render.renderizar_pieza_sola_ir))

    def test_render_lote_ya_no_tiene_el_modo_heredado(self):
        from pegcraft.gpu import render_lote as RL
        self.assertFalse(hasattr(RL, "render_gpu"))
        self.assertFalse(hasattr(RL, "FLAGS"))
        self.assertEqual(list(inspect.signature(RL.render_cpu).parameters), ["rutas", "out"])
        r = subprocess.run([sys.executable, "-m", "pegcraft.gpu.render_lote", "x", "--out", "y", "--flags", "--ss 2"], capture_output=True, text=True, cwd=str(RAIZ))
        self.assertEqual(r.returncode, 2)
        self.assertIn("--flags", r.stderr)

    def test_render_plano_no_acepta_flags_del_crate(self):
        from pegcraft.compilar import plano as PL
        self.assertNotIn("flags", inspect.signature(PL.render_plano).parameters)
        r = subprocess.run([sys.executable, "-m", "pegcraft", "render-plano", "p", "--frame", "1", "--out", "o.png", "--flags", "--ss", "2"], capture_output=True, text=True, cwd=str(RAIZ))
        self.assertEqual(r.returncode, 2)
        self.assertIn("--flags", r.stderr)


class TestEmpaquetarEstudio(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.E = _cargar_empaquetar()

    def test_empaqueta_el_estudio_y_el_render_no_el_visor_heredado(self):
        self.assertEqual(self.E.CRATES, (("pegcraft-ui-app", "pegcraft-estudio.exe"), ("pegcraft-render", "pegcraft-render.exe")))
        self.assertFalse("viewer-craft" in (RAIZ / "tools" / "empaquetar" / "empaquetar.py").read_text(encoding="utf-8"), "empaquetar.py nombra el visor retirado")
        self.assertTrue((RAIZ / "crates" / "pegcraft-ui-app" / "Cargo.toml").is_file())

    def test_el_binario_del_crate_ui_app_se_llama_como_el_empaquetado(self):
        import tomllib
        t = tomllib.loads((RAIZ / "crates" / "pegcraft-ui-app" / "Cargo.toml").read_text(encoding="utf-8"))
        self.assertEqual(t["bin"][0]["name"] + ".exe", self.E.CRATES[0][1])

    def test_compilar_llama_a_cargo_con_el_estudio_y_el_render(self):
        llamadas = []
        with tempfile.TemporaryDirectory() as t, mock.patch.object(self.E, "correr", side_effect=lambda cmd, **k: llamadas.append([str(c) for c in cmd])), \
                mock.patch.object(self.E, "entorno_rust", return_value={}):
            exes = self.E.compilar(Path(t) / "repo", Path(t) / "td")
        self.assertEqual(len(llamadas), 2)
        self.assertIn("pegcraft-ui-app", " ".join(llamadas[0]))
        self.assertIn("pegcraft-render", " ".join(llamadas[1]))
        self.assertEqual([e.name for e in exes], ["pegcraft-estudio.exe", "pegcraft-render.exe"])
        self.assertTrue(all("viewer" not in " ".join(c) for c in llamadas))

    def test_sin_compilar_pide_el_estudio_y_dice_cual_falta(self):
        with tempfile.TemporaryDirectory() as t:
            with self.assertRaises(SystemExit) as cm:
                self.E.exes_existentes(Path(t))
            self.assertIn("pegcraft-estudio.exe", str(cm.exception))
            for c, n in self.E.CRATES:
                d = Path(t) / c / "release"
                d.mkdir(parents=True)
                (d / n).write_bytes(b"")
            self.assertEqual([e.name for e in self.E.exes_existentes(Path(t))], ["pegcraft-estudio.exe", "pegcraft-render.exe"])

    def test_las_licencias_se_piden_del_estudio_y_del_render(self):
        manifiestos = []

        def falso(cmd, **k):
            manifiestos.append(cmd[-1])
            return subprocess.CompletedProcess(cmd, 0, stdout=json.dumps({"resolve": {"nodes": []}, "packages": []}), stderr="")
        with tempfile.TemporaryDirectory() as t, mock.patch.object(self.E.subprocess, "run", side_effect=falso):
            self.E.licencias_crates(Path(t) / "repo", Path(t) / "lic")
        self.assertEqual(len(manifiestos), 2)
        self.assertTrue("pegcraft-ui-app" in manifiestos[0] and "pegcraft-render" in manifiestos[1])

    def test_la_app_no_lleva_el_script_del_visor_y_el_leeme_nombra_el_estudio(self):
        with tempfile.TemporaryDirectory() as t:
            stage = Path(t) / "stage"
            stage.mkdir()
            exe = Path(t) / "r.exe"
            exe.write_bytes(b"")
            app = self.E.preparar_app(RAIZ, stage, exe)
            self.assertFalse((app / "scripts").exists())
            self.assertTrue((app / "bin" / "pegcraft-render.exe").is_file() and (app / "pegcraft" / "__main__.py").is_file())
        leeme = self.E.LEEME.format(version="0")
        self.assertIn("pegcraft-estudio.exe --abrir", leeme)
        self.assertNotIn("visor", leeme.lower())


if __name__ == "__main__":
    unittest.main()
