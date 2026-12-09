"""Auditoria de procedencia (paso 7): todo identificador de regla que el codigo cita tiene fila propia en docs/PROCEDENCIA.md,
y ninguna fila declara por fuente un render de produccion.

Un identificador citado sin fila es un hecho del formato que el codigo asume y nadie respalda; una fila con fuente `Harmony (render)`
es una regla medida contra renders ya existentes de planos reales (no sintetica), que la sala limpia no admite.

    python -I -m unittest discover -s sightread/tests -t . -p "test_procedencia_cubre_citas.py"
"""
import re
import unittest
from pathlib import Path

RAIZ = Path(__file__).resolve().parent.parent
PROCEDENCIA = (RAIZ / "docs" / "PROCEDENCIA.md").read_text(encoding="utf-8")
CITA = re.compile(r"(?<![\w\-])(P\d{2}|A\d{1,2}b?-\d{2}|R\d{1,2}|C\d{2}|CC\d{2}|Z\d{2}|EL\d{2}|CENSO-R?\d+|TVG-v\d)(?![\w])")
FILA = re.compile(r"^\| ([A-Za-z0-9\-]+)(?: \([a-z]+\))? \|", re.M)
FUENTE_RENDER = re.compile(r"\|\s*Harmony \(render\)[^|]*\|\s*$", re.M)
CARPETAS = ("lector", "tvg", "plt", "sintetico", "tools")


def citados() -> dict[str, set[str]]:
    out: dict[str, set[str]] = {}
    for sub in CARPETAS:
        for p in (RAIZ / sub).rglob("*.py"):
            for m in CITA.findall(p.read_text(encoding="utf-8", errors="replace")):
                out.setdefault(m, set()).add(f"{sub}/{p.name}")
    return out


class TestProcedenciaCubreCitas(unittest.TestCase):
    def test_todo_identificador_citado_tiene_su_fila(self):
        filas = set(FILA.findall(PROCEDENCIA))
        sin_fila = {k: sorted(v)[:3] for k, v in citados().items() if k not in filas}
        self.assertEqual(sin_fila, {}, f"identificadores citados en el codigo y sin fila en PROCEDENCIA.md: {sin_fila}")

    def test_hay_citas_que_comprobar(self):
        # guarda contra un patron roto que no encuentre nada y deje pasar la prueba de arriba
        self.assertGreater(len(citados()), 50)
        self.assertGreater(len(set(FILA.findall(PROCEDENCIA))), 80)

    def test_ninguna_fila_tiene_por_fuente_un_render_de_produccion(self):
        self.assertEqual(FUENTE_RENDER.findall(PROCEDENCIA), [])


if __name__ == "__main__":
    unittest.main()
