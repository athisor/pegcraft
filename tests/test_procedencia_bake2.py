"""Auditoria de procedencia del horneador (paso 7): toda regla que `pegcraft/bake2/` cita tiene su fila en la tabla de
`docs/informes/paso-7-auditoria.md` (o en `sightread/docs/PROCEDENCIA.md`), con una fuente de las admitidas, y ninguna tiene
«Harmony (render)» como fuente (GR05b, que la tenia, se respaldo con una escena sintetica hecha en la interfaz: GR05c).

    python -I -m unittest discover -s tests -p "test_procedencia_bake2.py"
"""
import re
import unittest
from pathlib import Path

RAIZ = Path(__file__).resolve().parents[1]
INFORME = (RAIZ / "docs" / "informes" / "paso-7-auditoria.md").read_text(encoding="utf-8")
PROCEDENCIA = (RAIZ / "sightread" / "docs" / "PROCEDENCIA.md").read_text(encoding="utf-8")

CITA = re.compile(r"(?<![\w\-])([A-Z]{1,3}\d{2}[a-z]?|A\d{1,2}b?-\d{2}|R\d{1,2})(?![\w])")
PREFIJOS = ("DF", "DC", "BMP", "BI", "Z0", "V0", "LS", "GL", "BL", "BM", "CC", "CU", "PA", "PL", "M0", "AP", "TX", "C0", "GR", "MZ", "P0", "CO", "A", "R")
FUENTES = {
    "Harmony (escena sintética)",
    "Obs (sightread)",
    "Harmony",
    "Obs",
    "Harmony + Compat (A3-01)",
    "Compat",
    "Decisión de alcance (sin regla del formato)",
    "Harmony (escena sintética, interfaz)",
}


def tabla() -> dict[str, tuple[str, str]]:
    """{id: (fuente, estado)} de la tabla delimitada por los comentarios `reglas-bake2`."""
    cuerpo = INFORME.split("<!-- reglas-bake2:inicio -->")[1].split("<!-- reglas-bake2:fin -->")[0]
    filas = {}
    for linea in cuerpo.splitlines():
        celdas = [c.strip() for c in linea.strip().strip("|").split(" | ")]
        if len(celdas) == 5 and re.fullmatch(r"[A-Z]{1,3}\d{2}[a-z]?|A\d{1,2}b?-\d{2}|R\d{1,2}", celdas[0]):
            filas[celdas[0]] = (celdas[3], celdas[4])
    return filas


def citadas() -> dict[str, set[str]]:
    out: dict[str, set[str]] = {}
    for p in (RAIZ / "pegcraft" / "bake2").glob("*.py"):
        for m in CITA.findall(p.read_text(encoding="utf-8", errors="replace")):
            if m.startswith(PREFIJOS):
                out.setdefault(m, set()).add(p.name)
    return out


class TestProcedenciaBake2(unittest.TestCase):
    def test_toda_regla_citada_tiene_fila(self):
        filas = tabla()
        en_sightread = set(re.findall(r"^\| ([A-Za-z0-9\-]+)(?: \([a-z]+\))? \|", PROCEDENCIA, re.M))
        sin = {k: sorted(v) for k, v in citadas().items() if k not in filas and k not in en_sightread}
        self.assertEqual(sin, {}, f"reglas que bake2 cita y nadie respalda: {sin}")

    def test_hay_reglas_que_comprobar(self):
        self.assertGreater(len(citadas()), 50)
        self.assertGreater(len(tabla()), 60)

    def test_cada_fuente_es_de_las_admitidas(self):
        fuera = {i: f for i, (f, _) in tabla().items() if f not in FUENTES}
        self.assertEqual(fuera, {}, f"fuente no admitida: {fuera}")

    def test_ninguna_regla_tiene_un_render_como_fuente_y_gr05b_esta_respaldada_por_la_interfaz(self):
        filas = tabla()
        con_render = {i: f for i, (f, _) in filas.items() if "render" in f.lower()}
        self.assertEqual(con_render, {})
        self.assertEqual(filas["GR05b"][0], "Harmony (escena sintética, interfaz)")
        self.assertIn("GR05c", filas["GR05b"][1])
        self.assertNotIn("ABIERTA", filas["GR05b"][1])

    def test_sightread_no_tiene_filas_con_render_de_produccion(self):
        self.assertNotRegex(PROCEDENCIA, r"(?m)\|\s*Harmony \(render\)[^|]*\|\s*$")


if __name__ == "__main__":
    unittest.main()
