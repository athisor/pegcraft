"""Pruebas de tools/sincronizar_sightread.py con un repositorio de git de juguete en una carpeta temporal (sin red).

    python -I -m unittest discover -s tools -p "test_sincronizar_sightread.py"
"""
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import sincronizar_sightread as S  # noqa: E402


def git(repo: Path, *args: str) -> str:
    cfg = ["-c", "user.name=prueba", "-c", "user.email=prueba@example.invalid", "-c", "commit.gpgsign=false", "-c", "core.autocrlf=false"]
    return subprocess.run(["git", "-C", str(repo), *cfg, *args], check=True, capture_output=True, text=True).stdout.strip()


class Base(unittest.TestCase):
    def setUp(self):
        self._t = tempfile.TemporaryDirectory()
        self.addCleanup(self._t.cleanup)
        raiz = Path(self._t.name)
        self.sr = raiz / "sr"            # «sightread» de juguete
        self.pg = raiz / "pg"            # «pegcraft» de juguete
        self.sr.mkdir()
        git(self.sr, "init", "-q")
        self.poner(self.sr / "lector" / "a.py", b"a = 1\n")
        self.poner(self.sr / "tests" / "t.py", b"t = 1\n")
        git(self.sr, "add", "-A")
        git(self.sr, "commit", "-q", "-m", "uno")
        self.ref = git(self.sr, "rev-parse", "HEAD")

    @staticmethod
    def poner(ruta: Path, datos: bytes):
        ruta.parent.mkdir(parents=True, exist_ok=True)
        ruta.write_bytes(datos)

    def arbol(self, base: Path) -> dict:
        return {p.relative_to(base).as_posix(): p.read_bytes() for p in base.rglob("*") if p.is_file()}


class TestSincronizar(Base):
    def test_destino_nuevo_queda_igual_al_arbol_commiteado(self):
        r = S.sincronizar(self.sr, self.ref, self.pg)
        self.assertEqual(self.arbol(self.pg / "sightread"), {"lector/a.py": b"a = 1\n", "tests/t.py": b"t = 1\n"})
        self.assertEqual((r["origen"], r["escritos"], r["borrados"]), (2, 2, 0))

    def test_no_copia_lo_que_no_esta_commiteado(self):
        self.poner(self.sr / "lector" / "a.py", b"a = 99\n")        # cambio sin commitear
        self.poner(self.sr / "suelto.txt", b"no versionado\n")        # archivo sin versionar
        S.sincronizar(self.sr, self.ref, self.pg)
        arbol = self.arbol(self.pg / "sightread")
        self.assertEqual(arbol["lector/a.py"], b"a = 1\n")
        self.assertNotIn("suelto.txt", arbol)

    def test_borra_lo_que_ya_no_existe_y_quita_carpetas_vacias(self):
        S.sincronizar(self.sr, self.ref, self.pg)
        self.poner(self.pg / "sightread" / "viejo" / "x.py", b"x\n")    # sobra en la copia
        self.poner(self.pg / "sightread" / "lector" / "a.py", b"a = 7\n")  # difiere
        r = S.sincronizar(self.sr, self.ref, self.pg)
        self.assertEqual(self.arbol(self.pg / "sightread"), {"lector/a.py": b"a = 1\n", "tests/t.py": b"t = 1\n"})
        self.assertFalse((self.pg / "sightread" / "viejo").exists())
        self.assertEqual((r["escritos"], r["borrados"], r["iguales"]), (1, 1, 1))

    def test_una_segunda_pasada_no_cambia_nada(self):
        S.sincronizar(self.sr, self.ref, self.pg)
        r = S.sincronizar(self.sr, self.ref, self.pg)
        self.assertEqual((r["escritos"], r["borrados"], r["iguales"]), (0, 0, 2))

    def test_en_seco_cuenta_pero_no_escribe_ni_borra(self):
        S.sincronizar(self.sr, self.ref, self.pg)
        self.poner(self.pg / "sightread" / "viejo.py", b"x\n")
        self.poner(self.pg / "sightread" / "lector" / "a.py", b"a = 7\n")
        antes = self.arbol(self.pg / "sightread")
        r = S.sincronizar(self.sr, self.ref, self.pg, en_seco=True)
        self.assertEqual((r["escritos"], r["borrados"]), (1, 1))
        self.assertEqual(self.arbol(self.pg / "sightread"), antes)

    def test_sigue_una_referencia_distinta_de_head(self):
        self.poner(self.sr / "lector" / "a.py", b"a = 2\n")
        git(self.sr, "commit", "-q", "-am", "dos")
        S.sincronizar(self.sr, self.ref, self.pg)                       # la primera, no HEAD
        self.assertEqual(self.arbol(self.pg / "sightread")["lector/a.py"], b"a = 1\n")
        S.sincronizar(self.sr, "HEAD", self.pg)
        self.assertEqual(self.arbol(self.pg / "sightread")["lector/a.py"], b"a = 2\n")

    def test_referencia_inexistente_falla_sin_tocar_el_destino(self):
        S.sincronizar(self.sr, self.ref, self.pg)
        antes = self.arbol(self.pg / "sightread")
        with self.assertRaises(subprocess.CalledProcessError):
            S.sincronizar(self.sr, "no-existe", self.pg)
        self.assertEqual(self.arbol(self.pg / "sightread"), antes)

    def test_los_blobs_no_se_convierten_a_crlf_aunque_el_repositorio_tenga_autocrlf(self):
        git(self.sr, "config", "core.autocrlf", "true")
        S.sincronizar(self.sr, self.ref, self.pg)
        self.assertEqual(self.arbol(self.pg / "sightread")["lector/a.py"], b"a = 1\n")

    def test_rechaza_rutas_que_salen_del_destino(self):
        for mala in ("../fuera.py", "a/../../fuera.py", "/abs.py", r"a\..\fuera.py"):
            with self.assertRaises(ValueError, msg=mala):
                S._ruta_segura(mala)
        for buena in ("lector/a.py", "tests/t..py", "x/.hidden"):
            S._ruta_segura(buena)

    def test_cli_imprime_el_resumen(self):
        rc = S.main([str(self.sr), self.ref, "--destino", str(self.pg), "--en-seco"])
        self.assertEqual(rc, 0)
        self.assertFalse((self.pg / "sightread").exists())


if __name__ == "__main__":
    unittest.main()
