"""Cache entre fotogramas (`pegcraft.bake2.cache.CacheEscena`) y horneado de un rango en N procesos (`rango.hornear_rango`).

La cache no puede cambiar el `scene_ir`: cada prueba compara contra el horneado sin cache. Lo que se cambia en disco (dibujo, paleta, textura, mapa de bits)
tiene que notarse en el fotograma siguiente, y una cache no se puede usar con otra escena. Escenas 100 % sinteticas.

    python -m pytest -q tests/test_bake2_cache_rango.py
"""
import base64
import json
import os
import struct
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parent))
import bake2_util as U  # noqa: E402

from pegcraft import config  # noqa: E402
from pegcraft.bake2 import cache as C, degradados as D, formas as FO, hornear, rango as R2  # noqa: E402
from sightread import plt as PLT  # noqa: E402

ID = 0x0D00000000000001
FOTOGRAMAS = 5


def spec():
    s = U.spec_marcadores()
    s["fotogramas"] = FOTOGRAMAS
    return s


def tga(ancho, alto, bgr):
    return struct.pack("<BBBHHBHHHHBB", 0, 0, 2, 0, 0, 0, 0, 0, ancho, alto, 24, 0x20) + bytes(bgr) * (ancho * alto)


def escribir_plt(carpeta: Path, nombre: str, filas, prefijo: str = ""):
    """`<carpeta>/palette-library/<nombre>.plt` declarada en `<carpeta>/PALETTE_LIST` (con `prefijo` la paleta vive fuera de la escena)."""
    lib = (carpeta / (prefijo or ".") / "palette-library").resolve()
    lib.mkdir(parents=True, exist_ok=True)
    plt = lib / f"{nombre}.plt"
    plt.write_text("ToonBoomAnimationInc PaletteFile 2\n" + "".join(f + "\n" for f in filas), encoding="utf-8")
    (carpeta / "PALETTE_LIST").write_text(f"ToonBoomAnimationInc PaletteList 1\n{prefijo}palette-library/{nombre} LINK x\n", encoding="utf-8")
    return plt


def solido(r, g, b):
    return f"Solid tinta 0x{ID:016x} {r} {g} {b} 255"


def tocar(ruta: Path, texto: bytes):
    """Escribe y adelanta la fecha: el cambio no depende de la resolucion del reloj del sistema de archivos."""
    antes = ruta.stat().st_mtime_ns if ruta.exists() else 0
    ruta.write_bytes(texto)
    if ruta.stat().st_mtime_ns <= antes:
        os.utime(ruta, ns=(antes + 10_000_000, antes + 10_000_000))


class Base(unittest.TestCase):
    def setUp(self):
        self._tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self._tmp.cleanup)
        self.dir = Path(self._tmp.name)

    def escena(self, nombre="e"):
        return U.escribir_escena(self.dir / nombre, spec())

    def ir(self, xs, f, cache=None):
        return json.dumps(hornear(str(xs), f, cache=cache).scene_ir, ensure_ascii=False)

    def igual_que_sin_cache(self, xs, f, cache):
        con = self.ir(xs, f, cache)
        self.assertEqual(con, self.ir(xs, f))
        return con


class CacheNoCambiaElResultado(Base):
    def test_ir_igual_con_y_sin_cache_en_todos_los_fotogramas(self):
        xs = self.escena()
        cache = C.CacheEscena(xs)
        for f in range(1, FOTOGRAMAS + 1):
            self.igual_que_sin_cache(xs, f, cache)

    def test_avisos_iguales_con_y_sin_cache(self):
        xs = self.escena()
        cache = C.CacheEscena(xs)
        for f in (1, 2, 3):
            self.assertEqual(hornear(str(xs), f, cache=cache).avisos, hornear(str(xs), f).avisos, f)

    def test_el_dibujo_se_convierte_una_sola_vez(self):
        xs = self.escena()
        cache = C.CacheEscena(xs)
        from pegcraft.bake2 import hornear as H
        modulo = sys.modules["pegcraft.bake2.hornear"]
        with mock.patch.object(modulo, "cargar_formas", wraps=modulo.cargar_formas) as m, \
                mock.patch.object(D, "paletas_declaradas", wraps=D.paletas_declaradas) as p:
            for f in (1, 2, 3):
                H(str(xs), f, cache=cache)
        self.assertEqual(m.call_count, 1)
        self.assertEqual(p.call_count, 1)


class CacheSeInvalida(Base):
    def prueba_cambio(self, xs, cambiar):
        """Hornea con cache, cambia algo en disco y exige que el siguiente fotograma lo vea."""
        cache = C.CacheEscena(xs)
        antes = self.igual_que_sin_cache(xs, 1, cache)
        cambiar()
        despues = self.igual_que_sin_cache(xs, 2, cache)
        self.assertNotEqual(antes, despues, "el cambio en disco no cambia el resultado: la prueba no mide nada")
        return despues

    def test_cambia_el_dibujo(self):
        xs = self.escena()
        tvg = xs.parent / "elements" / "Dibujo_A" / "Dibujo_A-1.tvg"

        def cambiar():
            _, lin = U.w.forma(U.w.rectangulo(0, 0, 300, 300), linea=ID, grosor=9.0)
            U.w.escribir_archivo(tvg, {"paleta": [{"id": ID, "rgba": (20, 20, 20, 255), "nombre": "tinta"}], "artes": {"line": lin}})
        self.prueba_cambio(xs, cambiar)

    def test_cambia_la_paleta_de_la_escena(self):
        xs = self.escena()
        plt = escribir_plt(xs.parent, "p", [solido(200, 0, 0)])
        ir = self.prueba_cambio(xs, lambda: tocar(plt, ("ToonBoomAnimationInc PaletteFile 2\n" + solido(0, 200, 0) + "\n").encode()))
        self.assertIn("#00c800", ir)

    def test_aparece_una_paleta_donde_no_habia(self):
        xs = self.escena()
        self.prueba_cambio(xs, lambda: escribir_plt(xs.parent, "p", [solido(0, 0, 200)]))

    def test_cambia_una_paleta_de_fuera_de_la_escena(self):
        xs = self.escena()
        plt = escribir_plt(xs.parent, "p", [solido(200, 0, 0)], prefijo="../")
        self.assertEqual(plt.parent.parent, xs.parent.parent.resolve())
        self.prueba_cambio(xs, lambda: tocar(plt, ("ToonBoomAnimationInc PaletteFile 2\n" + solido(0, 200, 0) + "\n").encode()))

    def test_cambia_la_paleta_de_un_elemento(self):
        xs = self.escena()
        el = xs.parent / "elements" / "Dibujo_A"
        plt = escribir_plt(el, "q", [solido(200, 0, 0)])
        self.prueba_cambio(xs, lambda: tocar(plt, ("ToonBoomAnimationInc PaletteFile 2\n" + solido(0, 200, 0) + "\n").encode()))

    def test_cambia_el_mapa_de_bits(self):
        xs = self.escena()
        el = xs.parent / "elements" / "Dibujo_A"
        (el / "Dibujo_A-1.tvg").unlink()
        mapa = el / "Dibujo_A-1.tga"
        mapa.write_bytes(tga(8, 4, (10, 20, 30)))
        ir = self.prueba_cambio(xs, lambda: tocar(mapa, tga(8, 4, (40, 50, 60))))
        self.assertIn('"image"', ir)

    def test_cambia_una_variable_de_entorno_del_motor(self):
        xs = self.escena()
        cache = C.CacheEscena(xs)
        self.ir(xs, 1, cache)
        antes = cache.invalidaciones
        with mock.patch.dict(os.environ, {"PEGC_CUALQUIERA": "1"}):
            self.ir(xs, 2, cache)
        self.assertEqual(cache.invalidaciones, antes + 1)

    def test_sin_cambios_no_se_invalida(self):
        xs = self.escena()
        escribir_plt(xs.parent, "p", [solido(200, 0, 0)])
        cache = C.CacheEscena(xs)
        for f in (1, 2, 3):
            self.ir(xs, f, cache)
        self.assertEqual(cache.invalidaciones, 0)

    def test_no_se_cruza_entre_escenas(self):
        a, b = self.escena("a"), self.escena("b")
        cache = C.CacheEscena(a)
        self.ir(a, 1, cache)
        with self.assertRaisesRegex(ValueError, "otra escena"):
            self.ir(b, 1, cache)


class Texturas(Base):
    def paleta_con_texturas(self, n):
        ids = [0x0E00000000000000 + k for k in range(1, n + 1)]
        plt = escribir_plt(self.dir, "t", [f"Texture t{k} 0x{c:016x} Tile" for k, c in enumerate(ids)])
        carpeta = plt.parent / "t_textures"
        carpeta.mkdir()
        for c in ids:
            (carpeta / f"{c:016x}.tga").write_bytes(tga(4, 4, (1, 2, 3)))
        (self.dir / "x.xstage").write_text("", encoding="utf-8")
        return plt, [f"{c:016x}" for c in ids]

    def test_mas_de_ocho_texturas_se_leen_una_vez_cada_una(self):
        """Con mas texturas que la cache vieja (8, que se vaciaba entera) cada dibujo volvia a leer todos los .tga."""
        _, ids = self.paleta_con_texturas(12)
        D.limpiar_texturas()
        modelo = {"paleta": {}, "artes": {}}
        with mock.patch.object(PLT, "leer_tga", wraps=PLT.leer_tga) as leer, mock.patch.object(PLT, "archivo_textura", wraps=PLT.archivo_textura) as busca:
            declaradas = D.paletas_declaradas(self.dir / "x.xstage", "nada")
            for _ in range(3):
                m = D.modelo_con_paleta_declarada(modelo, declaradas)
        self.assertEqual(leer.call_count, len(ids))
        self.assertEqual(busca.call_count, len(ids))
        self.assertTrue(all(m["paleta"][c]["textura_tga"] for c in ids))

    def test_la_textura_cambiada_se_relee(self):
        plt, ids = self.paleta_con_texturas(2)
        D.limpiar_texturas()
        a = D._tga_de_textura(plt, ids[0])[0]
        tocar(plt.parent / "t_textures" / f"{ids[0]}.tga", tga(4, 4, (9, 9, 9)))
        b = D._tga_de_textura(plt, ids[0])[0]
        self.assertNotEqual(a["rgba"], b["rgba"])

    def test_la_cache_de_texturas_tiene_tope_en_bytes(self):
        plt, ids = self.paleta_con_texturas(4)
        D.limpiar_texturas()
        with mock.patch.object(D, "TGAS_MAX_BYTES", 4 * 4 * 4 * 2):
            for c in ids:
                D._tga_de_textura(plt, c)
            self.assertEqual(len(D._TGAS), 2)

    def test_la_escena_ve_el_tga_cambiado(self):
        xs = self.escena()
        cache = C.CacheEscena(xs)
        plt = escribir_plt(xs.parent, "t", [f"Texture t 0x{ID:016x} Tile"])
        carpeta = plt.parent / "t_textures"
        carpeta.mkdir()
        f = carpeta / f"{ID:016x}.tga"
        f.write_bytes(tga(4, 4, (1, 2, 3)))
        self.ir(xs, 1, cache)
        antes = cache.invalidaciones
        tocar(f, tga(4, 4, (7, 8, 9)))
        self.igual_que_sin_cache(xs, 2, cache)
        self.assertEqual(cache.invalidaciones, antes + 1)


def archivos(carpeta: Path):
    return {p.relative_to(carpeta).as_posix(): p.read_bytes() for p in sorted(carpeta.rglob("*")) if p.is_file()}


class Rango(Base):
    def a_mano(self, xs, destino):
        for f in range(1, FOTOGRAMAS + 1):
            R2.hornear_a_archivo(str(xs), f, destino / f"f{f:04d}")

    def test_rango_en_procesos_byte_a_byte_igual_que_fotograma_a_fotograma(self):
        xs = self.escena()
        self.a_mano(xs, self.dir / "uno")
        avance = []
        res = R2.hornear_rango(str(xs), self.dir / "dos", 1, "todos", procesos=2, bloque=2, avance=lambda i, n, f: avance.append((i, n, f)))
        self.assertEqual(archivos(self.dir / "uno"), archivos(self.dir / "dos"))
        self.assertEqual(res["procesos"], 2)
        self.assertEqual([r["fotograma"] for r in res["filas"]], [1, 2, 3, 4, 5])
        self.assertEqual([i for i, _, _ in avance], [1, 2, 3, 4, 5])
        self.assertEqual(sorted(f for _, _, f in avance), [1, 2, 3, 4, 5])

    def test_rango_usa_de_verdad_otros_procesos(self):
        xs = self.escena()
        res = R2.hornear_rango(str(xs), self.dir / "r", procesos=2, hasta="todos", bloque=1)
        self.assertNotIn(os.getpid(), res["pids"])

    def test_un_proceso_usa_la_cache(self):
        xs = self.escena()
        modulo = sys.modules["pegcraft.bake2.hornear"]
        with mock.patch.object(modulo, "cargar_formas", wraps=modulo.cargar_formas) as m:
            R2.hornear_rango(str(xs), self.dir / "r", hasta="todos")
        self.assertEqual(m.call_count, 1)

    def test_un_error_en_un_proceso_llega_al_que_llama(self):
        xs = self.escena()
        with self.assertRaisesRegex(ValueError, "fuera de 1"):
            R2.hornear_rango(str(xs), self.dir / "r", 1, FOTOGRAMAS + 3, procesos=2, bloque=2)

    def test_procesos_automaticos(self):
        self.assertEqual(R2.procesos_automaticos(1), 1)
        self.assertGreaterEqual(R2.procesos_automaticos(500), 1)
        self.assertLessEqual(R2.procesos_automaticos(500), R2.PROCESOS_MAX)
        self.assertLessEqual(R2.procesos_automaticos(3), 3)

    def test_cli_con_procesos(self):
        xs = self.escena()
        self.a_mano(xs, self.dir / "uno")
        r = subprocess.run([sys.executable, "-m", "pegcraft", "hornear-rango", str(xs), str(self.dir / "cli"), "--procesos", "2"],
                           cwd=str(U.RAIZ), capture_output=True, text=True, timeout=300)
        self.assertEqual(r.returncode, 0, r.stderr)
        self.assertEqual(json.loads(r.stdout.strip().splitlines()[-1])["procesos"], 2)
        self.assertEqual(archivos(self.dir / "uno"), archivos(self.dir / "cli"))


class ImagenesPorReferencia(Base):
    def escena_con_mapa(self):
        xs = self.escena()
        el = xs.parent / "elements" / "Dibujo_A"
        (el / "Dibujo_A-1.tvg").unlink()
        pixeles = bytes((i * 7) % 256 for i in range(16 * 8 * 3))
        (el / "Dibujo_A-1.tga").write_bytes(struct.pack("<BBBHHBHHHHBB", 0, 0, 2, 0, 0, 0, 0, 0, 16, 8, 24, 0x20) + pixeles)
        return xs

    def imagenes(self, nodo):
        if isinstance(nodo, dict):
            if nodo.get("type") == "image":
                yield nodo
            for v in nodo.values():
                yield from self.imagenes(v)
        elif isinstance(nodo, list):
            for v in nodo:
                yield from self.imagenes(v)

    def test_por_omision_van_incrustadas(self):
        xs = self.escena_con_mapa()
        R2.hornear_rango(str(xs), self.dir / "r", 1, 2)
        ir = json.loads((self.dir / "r" / "f0001" / R2.NOMBRE_IR).read_text(encoding="utf-8"))
        self.assertTrue(all("rgb" in n["source"] for n in self.imagenes(ir["layers"])))

    def test_por_referencia_los_mismos_pixeles_y_un_solo_png(self):
        from PIL import Image
        xs = self.escena_con_mapa()
        R2.hornear_rango(str(xs), self.dir / "i", 1, 2)
        R2.hornear_rango(str(xs), self.dir / "r", 1, 2, imagenes="referencia")
        for f in ("f0001", "f0002"):
            a = json.loads((self.dir / "i" / f / R2.NOMBRE_IR).read_text(encoding="utf-8"))
            b = json.loads((self.dir / "r" / f / R2.NOMBRE_IR).read_text(encoding="utf-8"))
            na, nb = list(self.imagenes(a["layers"])), list(self.imagenes(b["layers"]))
            self.assertEqual(len(na), len(nb))
            self.assertTrue(nb)
            for x, y in zip(na, nb):
                ruta = y["source"]["path"]
                self.assertNotIn("..", ruta)
                with Image.open(self.dir / "r" / f / ruta) as im:
                    self.assertEqual((im.mode, im.size), ("RGB", (x["source"]["width"], x["source"]["height"])))
                    self.assertEqual(im.tobytes(), base64.b64decode(x["source"]["rgb"]))
        self.assertEqual(len(list((self.dir / "r" / R2.CARPETA_IMAGENES).glob("*.png"))), 1)

    @unittest.skipUnless(U.HAY_EXE, "falta el binario pegcraft-render")
    def test_por_referencia_rinde_el_mismo_png(self):
        xs = self.escena_con_mapa()
        R2.hornear_rango(str(xs), self.dir / "i", 1, 1)
        R2.hornear_rango(str(xs), self.dir / "r", 1, 1, imagenes="referencia")
        png = {}
        for n in ("i", "r"):
            png[n] = self.dir / f"{n}.png"
            r = subprocess.run([str(config.EXE), "scene-ir", str(self.dir / n / "f0001" / R2.NOMBRE_IR), "--out", str(png[n])], capture_output=True, text=True)
            self.assertEqual(r.returncode, 0, r.stderr)
        self.assertEqual(png["i"].read_bytes(), png["r"].read_bytes())

    def test_modo_desconocido(self):
        xs = self.escena()
        with self.assertRaisesRegex(ValueError, "imagenes"):
            R2.hornear_rango(str(xs), self.dir / "r", imagenes="otra")


if __name__ == "__main__":
    unittest.main()
