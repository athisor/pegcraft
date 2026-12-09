"""Paso 5.3: los consumidores que solo necesitan la escena horneada aceptan `--motor v2` (bake2), sin cambiar el comportamiento por omision.

Escenas 100 % sinteticas (generador de `sightread/sintetico`). Inventario completo y brechas: docs/informes/paso-5-3-consumidores.md.

    python -m unittest discover -s tests -p "test_motor_v2_consumidores.py"      (con un Python que tenga numpy y Pillow)
"""
import json
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import bake2_util as U  # noqa: E402

from pegcraft import keyframes as KF  # noqa: E402
from pegcraft.bake2 import hornear, rango as R2  # noqa: E402


def _cli(*args):
    return subprocess.run([sys.executable, "-m", "pegcraft", *args], capture_output=True, text=True, cwd=str(U.RAIZ))


def _spec_con_m1_apagado():
    spec = U.spec_marcadores()
    for n in spec["nodos"]:
        if n["nombre"] == "M1":
            n["apagado"] = True
    return spec


class Base(unittest.TestCase):
    def setUp(self):
        self._t = tempfile.TemporaryDirectory()
        self.dir = Path(self._t.name)
        self.addCleanup(self._t.cleanup)
        self.escena = U.escribir_escena(self.dir / "escena", U.spec_marcadores())

    def listar(self, carpeta):
        return sorted(p.relative_to(carpeta).as_posix() for p in Path(carpeta).rglob("*"))


class TestHornearV2(Base):
    def test_cli_escribe_el_scene_ir_en_la_salida_y_no_junto_a_la_escena(self):
        antes = self.listar(self.escena.parent)
        salida = self.dir / "fuera"
        r = _cli("hornear", str(self.escena), "1", str(salida), "--motor", "v2")
        self.assertEqual(r.returncode, 0, r.stderr)
        ir = json.loads((salida / "scene_ir.json").read_text(encoding="utf-8"))
        self.assertEqual(ir, hornear(self.escena, 1).scene_ir)         # el mismo documento que da la API
        self.assertEqual(self.listar(salida), ["scene_ir.json"])         # sin escena.json ni svg del horneador anterior
        self.assertEqual(self.listar(self.escena.parent), antes)
        res = json.loads(r.stdout)
        self.assertEqual((res["motor"], Path(res["scene_ir"]).name), ("v2", "scene_ir.json"))

    def test_nombre_explicito(self):
        salida = self.dir / "o"
        r = _cli("hornear", str(self.escena), "1", str(salida), "--motor", "v2", "--nombre", "otro.json")
        self.assertEqual(r.returncode, 0, r.stderr)
        self.assertEqual(self.listar(salida), ["otro.json"])

    def test_las_opciones_del_horneador_anterior_ya_no_existen_y_no_se_escribe_nada(self):
        salida = self.dir / "o"
        r = _cli("hornear", str(self.escena), "1", str(salida), "--motor", "v2", "--z", "bitmap", "--excluir", "x")
        self.assertEqual(r.returncode, 2)
        self.assertIn("--z", r.stderr)
        self.assertIn("--excluir", r.stderr)
        self.assertFalse(salida.exists())


class TestHornearRangoV2(Base):
    def test_una_carpeta_por_fotograma(self):
        salida = self.dir / "rango"
        r = _cli("hornear-rango", str(self.escena), str(salida), "--motor", "v2", "--desde", "1", "--hasta", "1")
        self.assertEqual(r.returncode, 0, r.stderr)
        self.assertEqual(self.listar(salida), ["f0001", "f0001/scene_ir.json"])
        res = json.loads(r.stdout.strip().splitlines()[-1])
        self.assertEqual((res["motor"], res["fotogramas"]), ("v2", 1))

    def test_todos_llega_al_ultimo_fotograma_de_la_escena(self):
        spec = U.spec_marcadores()
        spec["fotogramas"] = 3
        ruta = U.escribir_escena(self.dir / "tres", spec)
        self.assertEqual(R2.fotogramas(ruta, 1, "todos"), [1, 2, 3])
        self.assertEqual(R2.fotogramas(ruta, 1, None, 2), [1, 3])
        with self.assertRaises(ValueError):
            R2.fotogramas(ruta, 1, 3, 0)
        res = R2.hornear_rango(ruta, self.dir / "r", 1, "todos", 2)
        self.assertEqual([f["fotograma"] for f in res["filas"]], [1, 3])
        self.assertTrue((self.dir / "r" / "f0003" / "scene_ir.json").is_file())

    def test_rechaza_opciones_v1(self):
        r = _cli("hornear-rango", str(self.escena), str(self.dir / "r"), "--motor", "v2", "--gradientes", "no")
        self.assertEqual(r.returncode, 2)
        self.assertIn("--gradientes", r.stderr)
        self.assertFalse((self.dir / "r").exists())


class TestKeyframesV2(Base):
    def test_cuenta_los_read_con_dibujo(self):
        self.assertEqual(KF.keyframes(self.escena, 1, 1), [(1, 3)])

    def test_un_read_apagado_no_cuenta(self):
        ruta = U.escribir_escena(self.dir / "apagado", _spec_con_m1_apagado())
        self.assertEqual(KF.keyframes(ruta, 1, 1), [(1, 2)])

    def test_patron(self):
        self.assertEqual(KF.keyframes(self.escena, 1, 1, patron="M0$"), [(1, 1)])

    def test_cli(self):
        r = _cli("keyframes", str(self.escena), "--desde", "1", "--hasta", "1", "--motor", "v2")
        self.assertEqual(r.returncode, 0, r.stderr)
        self.assertIn("(1, 3)", r.stdout)


class TestHorneadorAnteriorRetirado(Base):
    """Paso 5.3 parte 3: el horneador anterior ya no existe en el arbol y ningun consumidor lo carga."""

    def test_los_modulos_del_horneador_anterior_no_existen(self):
        import importlib.util
        for nombre in ("pegcraft.bake", "pegcraft.deformador", "pegcraft.ver", "pegcraft.compilar.almacen", "sightread.lector.compat"):
            self.assertIsNone(importlib.util.find_spec(nombre), nombre)

    PRUEBA = (
        "import sys\n"
        "from pegcraft import keyframes\n"
        "from pegcraft.bake2 import rango\n"
        "keyframes.keyframes(sys.argv[1], 1, 1)\n"
        "rango.hornear_a_archivo(sys.argv[1], 1, sys.argv[2])\n"
        "malos = sorted(m for m in sys.modules if m.startswith(('pegcraft.bake.', 'pegcraft.deformador')) or m in ('pegcraft.bake', 'sightread.lector.compat'))\n"
        "print(','.join(malos) or 'limpio')\n"
    )

    def test_modulos_cargados(self):
        r = subprocess.run([sys.executable, "-c", self.PRUEBA, str(self.escena), str(self.dir / "o")], capture_output=True, text=True, cwd=str(U.RAIZ))
        self.assertEqual(r.returncode, 0, r.stderr)
        self.assertEqual(r.stdout.strip(), "limpio")


class TestMotorUnico(unittest.TestCase):
    """`--motor` solo acepta v2 (por compatibilidad con los scripts que lo pasan); v1 da un error que dice que se retiro."""

    SUBCOMANDOS = {"hornear": ["x.xstage", "1", "o"], "hornear-rango": ["x.xstage", "o"], "ver": ["x.xstage", "1", "-o", "o.png"], "render": ["ir.json", "--out", "o.png"],
                   "keyframes": ["x.xstage"], "diag-solos": ["ir.json", "solos", "o", "a=Top/M0"], "compilar": ["x.xstage", "--frames", "1", "--salida", "o"],
                   "analizar": ["x.xstage", "--log", "l"]}

    def test_v1_da_un_error_claro_en_todos_los_subcomandos(self):
        for cmd, args in self.SUBCOMANDOS.items():
            r = _cli(cmd, *args, "--motor", "v1")
            self.assertEqual(r.returncode, 2, cmd)
            self.assertIn("se retiro", r.stderr, cmd)
            self.assertIn("antes-del-retiro-v1", r.stderr, cmd)

    def test_motor_desconocido(self):
        r = _cli("hornear", "x.xstage", "1", "o", "--motor", "v3")
        self.assertEqual(r.returncode, 2)
        self.assertIn("el unico es v2", r.stderr)

    def test_v2_se_sigue_aceptando_y_es_el_valor_por_omision(self):
        import argparse
        from pegcraft import __main__ as M
        self.assertEqual(M._motor("v2"), "v2")
        with self.assertRaises(argparse.ArgumentTypeError):
            M._motor("v1")
        for cmd in self.SUBCOMANDOS:
            self.assertIn("--motor MOTOR", _cli(cmd, "--help").stdout, cmd)

    def test_keyframes_ya_no_tiene_parametro_motor(self):
        import inspect
        self.assertNotIn("motor", inspect.signature(KF.keyframes).parameters)

    def test_el_subcomando_censo_ya_no_existe(self):
        r = _cli("censo", "x.xstage", "1")
        self.assertEqual(r.returncode, 2)
        self.assertIn("invalid choice", r.stderr)


if __name__ == "__main__":
    unittest.main()
