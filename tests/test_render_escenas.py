"""`python -m pegcraft render-escenas`: de varias `.xstage` a PNG + MP4 en una carpeta nueva. Escenas 100 % sinteticas.

Las que dibujan necesitan `pegcraft-render` de este arbol (`PEGCRAFT_EXE`) y `ffmpeg` / `ffprobe`; sin ellos se saltan.

    python -m pytest -q tests/test_render_escenas.py
"""
import contextlib
import io
import json
import shutil
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parent))
import bake2_util as U  # noqa: E402

from pegcraft import __main__ as CLI, escenas as E  # noqa: E402

HAY_TODO = U.HAY_EXE and bool(shutil.which("ffmpeg")) and bool(shutil.which("ffprobe"))
N = 5
FPS = 12


def foto(carpeta: Path):
    """Contenido y fecha de todo lo que hay en una carpeta: para saber que nadie escribio alli."""
    return sorted((str(p.relative_to(carpeta)), p.stat().st_size if p.is_file() else -1, p.stat().st_mtime_ns) for p in carpeta.rglob("*"))


class Base(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        self.dir = Path(self.tmp.name)
        self.salida = self.dir / "salida"

    def escena(self, nombre="plano_a", fotogramas=N, fps=FPS):
        s = U.spec_marcadores()
        s["fotogramas"] = fotogramas
        s["fps"] = fps
        xs = U.escribir_escena(self.dir / "escenas" / nombre, s)
        return xs.rename(xs.with_name(nombre + ".xstage"))

    def rota(self, nombre="rota"):
        d = self.dir / "escenas" / nombre
        d.mkdir(parents=True)
        (d / f"{nombre}.xstage").write_text("esto no es una escena", encoding="utf-8")
        return d / f"{nombre}.xstage"

    def cli(self, *args):
        out, err = io.StringIO(), io.StringIO()
        with contextlib.redirect_stdout(out), contextlib.redirect_stderr(err):
            try:
                rc = CLI.main(["render-escenas", *[str(a) for a in args]])
            except SystemExit as ex:
                rc = ex.code
        return rc, out.getvalue() + err.getvalue()


class Entradas(Base):
    def test_lista_con_bom_comentarios_comillas_y_rutas_relativas(self):
        carpeta = self.dir / "listas"
        carpeta.mkdir()
        lista = carpeta / "lista.txt"
        absoluta = self.dir / "otra" / "b.xstage"
        relativa = "\\".join(["..", "escenas", "a.xstage"])          # ruta relativa al estilo de Windows, escrita por partes
        lista.write_text(f'# comentario\n\n{relativa}\n"{absoluta}"\n', encoding="utf-8-sig")
        self.assertEqual(E.leer_lista(lista), [self.dir / "escenas" / "a.xstage", absoluta])

    def test_lista_utf16_de_powershell(self):
        lista = self.dir / "lista.txt"
        lista.write_text("año.xstage\r\n", encoding="utf-16")
        self.assertEqual(E.leer_lista(lista), [self.dir / "año.xstage"])

    def test_sin_escenas_es_error_de_uso(self):
        rc, texto = self.cli("--salida", self.salida)
        self.assertEqual(rc, 2, texto)
        self.assertFalse(self.salida.exists())

    def test_sin_rasterizador_es_error_de_uso_antes_de_hornear(self):
        xs = self.escena()
        with mock.patch.object(E.config, "EXE", self.dir / "no_existe.exe"):
            rc, texto = self.cli(xs, "--salida", self.salida)
        self.assertEqual(rc, 2, texto)
        self.assertIn("cargo build", texto)
        self.assertFalse(self.salida.exists())

    def test_sin_ffmpeg_es_error_de_uso_antes_de_hornear(self):
        xs = self.escena()
        with mock.patch.dict("os.environ", {"PEGCRAFT_FFMPEG": str(self.dir / "no_hay_ffmpeg.exe")}):
            rc, texto = self.cli(xs, "--salida", self.salida)
        self.assertEqual(rc, 2, texto)
        self.assertIn("ffmpeg", texto)
        self.assertFalse(self.salida.exists())


@unittest.skipUnless(HAY_TODO, "faltan pegcraft-render (PEGCRAFT_EXE) o ffmpeg/ffprobe")
class DeExtremoAExtremo(Base):
    def test_png_mp4_y_el_ir_se_borra(self):
        xs = self.escena()
        antes = foto(xs.parent)
        rc, texto = self.cli(xs, "--salida", self.salida, "--procesos", "1")
        self.assertEqual(rc, 0, texto)
        d = self.salida / "plano_a"
        self.assertEqual(sorted(p.name for p in (d / "png").iterdir()), [f"f{i:04d}.png" for i in range(1, N + 1)])
        v = E.medir_mp4(d / "plano_a.mp4")
        self.assertEqual(v["fotogramas"], N)
        self.assertAlmostEqual(v["fps"], FPS)
        self.assertAlmostEqual(v["duracion_s"], N / FPS, delta=0.5 / FPS)
        self.assertFalse((d / "ir").exists(), "el IR intermedio se borra")
        self.assertEqual([p.name for p in self.salida.iterdir() if p.is_dir()], ["plano_a"], "no quedan carpetas parciales")
        self.assertEqual(foto(xs.parent), antes, "no se escribe en la carpeta de la escena")
        self.assertEqual(json.loads((d / "resumen.json").read_text(encoding="utf-8"))["fotogramas"], N)

    def test_conservar_ir(self):
        rc, texto = self.cli(self.escena(), "--salida", self.salida, "--procesos", "1", "--conservar-ir")
        self.assertEqual(rc, 0, texto)
        self.assertEqual(len(list((self.salida / "plano_a" / "ir").glob("f*/scene_ir.json"))), N)

    def test_una_escena_que_falla_no_detiene_la_cola(self):
        a, mala, b = self.escena("a"), self.rota(), self.escena("b")
        lista = self.dir / "lista.txt"
        lista.write_text(f"{mala}\n{b}\n", encoding="utf-8")
        rc, texto = self.cli(a, "--lista", lista, "--salida", self.salida, "--procesos", "1")
        self.assertEqual(rc, 1, texto)
        self.assertTrue((self.salida / "a" / "a.mp4").is_file())
        self.assertTrue((self.salida / "b" / "b.mp4").is_file(), "la escena posterior a la que falla se hace igual")
        self.assertFalse((self.salida / "rota").exists(), "una escena fallida no deja una carpeta con su nombre")
        self.assertIn("FALLO", texto)
        self.assertIn(str(mala), texto)
        resumen = json.loads(next(self.salida.glob("resumen-*.json")).read_text(encoding="utf-8"))
        self.assertEqual([r["ok"] for r in resumen["escenas"]], [True, False, True])
        self.assertEqual(resumen["fallos"], 1)
        self.assertEqual(list(self.salida.rglob("scene_ir.json")), [])

    def test_nunca_pisa_una_carpeta_existente(self):
        a, b = self.escena("a"), self.escena("b")
        (self.salida / "a").mkdir(parents=True)
        (self.salida / "a" / "mio.txt").write_text("no tocar", encoding="utf-8")
        antes = foto(self.salida / "a")
        rc, texto = self.cli(a, b, "--salida", self.salida, "--procesos", "1")
        self.assertEqual(rc, 1, texto)
        self.assertIn("ya existe", texto)
        self.assertEqual(foto(self.salida / "a"), antes)
        self.assertTrue((self.salida / "b" / "b.mp4").is_file())

    def test_dos_escenas_con_el_mismo_nombre_no_se_pisan(self):
        a = self.escena("a")
        otra = self.dir / "otra"
        shutil.copytree(a.parent, otra)
        rc, texto = self.cli(a, otra / "a.xstage", "--salida", self.salida, "--procesos", "1")
        self.assertEqual(rc, 1, texto)
        resumen = json.loads(next(self.salida.glob("resumen-*.json")).read_text(encoding="utf-8"))
        self.assertEqual([r["ok"] for r in resumen["escenas"]], [True, False])

    def test_no_escribe_dentro_de_la_carpeta_de_ninguna_escena(self):
        a, b = self.escena("a"), self.escena("b")
        antes = foto(b.parent)
        rc, texto = self.cli(a, b, "--salida", b.parent / "render", "--procesos", "1")
        self.assertEqual(rc, 2, texto)
        self.assertEqual(foto(b.parent), antes)

    def test_un_png_que_falta_es_un_fallo(self):
        xs = self.escena()
        real = E._rasterizar

        def con_hueco(ir, png, log, trabajadores):
            real(ir, png, log, trabajadores)
            (png / "f0003.png").unlink()

        with mock.patch.object(E, "_rasterizar", con_hueco):
            rc, texto = self.cli(xs, "--salida", self.salida, "--procesos", "1")
        self.assertEqual(rc, 1, texto)
        self.assertIn("PNG", texto)
        self.assertFalse((self.salida / "plano_a").exists())
        self.assertTrue((self.salida / "plano_a.fallo" / "error.txt").is_file())
        self.assertFalse((self.salida / "plano_a.fallo" / "ir").exists(), "tambien al fallar se borra el IR")

    def test_un_mp4_corto_es_un_fallo(self):
        xs = self.escena()
        real = E._codificar

        def corto(png, mp4, fps, n, log):
            real(png, mp4, fps, n - 1, log)

        with mock.patch.object(E, "_codificar", corto):
            rc, texto = self.cli(xs, "--salida", self.salida, "--procesos", "1")
        self.assertEqual(rc, 1, texto)
        self.assertIn("MP4", texto)
        self.assertFalse((self.salida / "plano_a").exists())

    def test_un_fallo_se_puede_reintentar_sin_borrar_nada(self):
        mala = self.rota("a")
        self.assertEqual(self.cli(mala, "--salida", self.salida)[0], 1)
        self.assertEqual(self.cli(mala, "--salida", self.salida)[0], 1)
        self.assertTrue((self.salida / "a.fallo" / "error.txt").is_file())
        self.assertTrue((self.salida / "a.fallo-2" / "error.txt").is_file())
        self.assertEqual(len(list(self.salida.glob("resumen-*.json"))), 2)


class VerificacionDelMp4(unittest.TestCase):
    def test_compara_fotogramas_y_duracion(self):
        bien = {"fotogramas": 24, "fps": 24.0, "duracion_s": 1.0}
        E.comprobar_mp4(bien, 24, 24.0)
        for mal in ({**bien, "fotogramas": 23}, {**bien, "duracion_s": 0.9}, {**bien, "duracion_s": 1.1}, {**bien, "fps": 25.0}):
            with self.assertRaises(E.FalloEscena, msg=str(mal)):
                E.comprobar_mp4(mal, 24, 24.0)


if __name__ == "__main__":
    unittest.main()
