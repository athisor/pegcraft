"""Pruebas de tools/mutar.py con archivos propios en una carpeta temporal (sin tocar el repositorio).

    python -I -m unittest discover -s tools -p "test_mutar.py"
"""
import hashlib
import json
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import mutar as M  # noqa: E402

# La «prueba» es un comando que sale con 1 si el archivo tiene la linea rota.
PRUEBA = [sys.executable, "-c", "import sys; sys.exit(1 if 'x = 2' in open('mod.py', encoding='utf-8').read() else 0)"]
SIEMPRE_VERDE = [sys.executable, "-c", "pass"]


class Base(unittest.TestCase):
    def setUp(self):
        self._t = tempfile.TemporaryDirectory()
        self.addCleanup(self._t.cleanup)
        self.dir = Path(self._t.name)
        self.mod = self.dir / "mod.py"

    def escribir(self, texto: str, crlf: bool = False) -> bytes:
        datos = (texto.replace("\n", "\r\n") if crlf else texto).encode("utf-8")
        self.mod.write_bytes(datos)
        return datos

    def spec(self, **kw):
        return {"id": "m1", "archivo": "mod.py", "viejo": "x = 1", "nuevo": "x = 2", "cmd": PRUEBA, **kw}


class TestMutar(Base):
    def test_una_mutacion_que_la_prueba_ve_da_rojo_y_se_restaura(self):
        antes = self.escribir("x = 1\ny = 5\n")
        fila = M.mutar_una(self.spec(), self.dir)
        self.assertEqual((fila["estado"], fila["rc"], fila["restaurado"]), ("ROJO", 1, True))
        self.assertEqual(self.mod.read_bytes(), antes)

    def test_una_mutacion_que_la_prueba_no_ve_sobrevive(self):
        self.escribir("x = 1\n")
        fila = M.mutar_una(self.spec(cmd=SIEMPRE_VERDE), self.dir)
        self.assertEqual((fila["estado"], fila["restaurado"]), ("SOBREVIVIO", True))
        self.assertFalse(M.todo_en_rojo([fila]))

    def test_texto_viejo_ausente_no_aplica_y_no_toca_el_archivo(self):
        antes = self.escribir("y = 1\n")
        fila = M.mutar_una(self.spec(), self.dir)
        self.assertEqual(fila["estado"], "NO APLICA")
        self.assertEqual(self.mod.read_bytes(), antes)
        self.assertFalse(M.todo_en_rojo([fila]))

    def test_un_viejo_vacio_no_aplica(self):
        self.escribir("x = 1\n")
        self.assertEqual(M.mutar_una(self.spec(viejo=""), self.dir)["estado"], "NO APLICA")

    def test_archivo_con_crlf_acepta_un_patron_de_varias_lineas(self):
        antes = self.escribir("a = 0\nx = 1\nb = 3\n", crlf=True)
        fila = M.mutar_una(self.spec(viejo="a = 0\nx = 1", nuevo="a = 0\nx = 2"), self.dir)
        self.assertEqual((fila["estado"], fila["restaurado"]), ("ROJO", True))
        self.assertEqual(self.mod.read_bytes(), antes)

    def test_si_el_texto_aparece_varias_veces_lo_dice_y_cambia_solo_la_primera(self):
        # la prueba mira que 'x = 2' aparezca una sola vez: con la segunda aparicion intacta sigue habiendo un 'x = 1'
        self.escribir("x = 1\nx = 1\n")
        cmd = [sys.executable, "-c", "import sys; t=open('mod.py',encoding='utf-8').read(); sys.exit(0 if t.count('x = 1')==1 else 1)"]
        fila = M.mutar_una(self.spec(cmd=cmd), self.dir)
        self.assertEqual(fila["veces"], 2)
        self.assertEqual(fila["rc"], 0)   # quedo exactamente un 'x = 1': solo se cambio la primera

    def test_el_archivo_se_restaura_aunque_el_comando_no_exista(self):
        antes = self.escribir("x = 1\n")
        fila = M.mutar_una(self.spec(cmd=["comando-que-no-existe-pegcraft"]), self.dir)
        self.assertEqual(fila["estado"], "ERROR")
        self.assertTrue(fila["restaurado"])
        self.assertEqual(self.mod.read_bytes(), antes)

    def test_el_archivo_se_restaura_si_la_prueba_se_pasa_del_tiempo(self):
        antes = self.escribir("x = 1\n")
        fila = M.mutar_una(self.spec(cmd=[sys.executable, "-c", "import time; time.sleep(30)"]), self.dir, tiempo=1)
        self.assertEqual(fila["estado"], "ERROR")
        self.assertEqual(self.mod.read_bytes(), antes)

    def test_la_restauracion_se_verifica_por_sha256(self):
        antes = self.escribir("x = 1\n")
        # una prueba que ensucia el archivo mientras corre: la restauracion lo deja igual al original
        cmd = [sys.executable, "-c", "open('mod.py','a').write('basura')"]
        fila = M.mutar_una(self.spec(cmd=cmd), self.dir)
        self.assertTrue(fila["restaurado"])
        self.assertEqual(hashlib.sha256(self.mod.read_bytes()).hexdigest(), hashlib.sha256(antes).hexdigest())

    def test_si_el_archivo_no_vuelve_a_ser_igual_lo_dice(self):
        from unittest import mock
        self.escribir("x = 1\n")
        with mock.patch.object(M, "sha256", return_value="otro"):      # simula una restauracion que no coincide
            fila = M.mutar_una(self.spec(), self.dir)
        self.assertFalse(fila["restaurado"])
        self.assertFalse(M.todo_en_rojo([fila]))

    def test_cli_escribe_el_informe_y_el_codigo_de_salida(self):
        self.escribir("x = 1\n")
        spec = self.dir / "spec.json"
        spec.write_text(json.dumps([self.spec(), self.spec(id="m2", cmd=SIEMPRE_VERDE)]), encoding="utf-8")
        out = self.dir / "out.json"
        rc = M.main([str(spec), "--salida", str(out), "--raiz", str(self.dir)])
        self.assertEqual(rc, 1)   # una sobrevivio
        filas = json.loads(out.read_text(encoding="utf-8"))
        self.assertEqual([f["estado"] for f in filas], ["ROJO", "SOBREVIVIO"])
        self.assertEqual(M.main([str(spec), "--raiz", str(self.dir)]), 1)
        spec.write_text(json.dumps([self.spec()]), encoding="utf-8")
        self.assertEqual(M.main([str(spec), "--raiz", str(self.dir)]), 0)


if __name__ == "__main__":
    unittest.main()
