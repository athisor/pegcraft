"""Pruebas de tools/variante.py con escenas y PNG sintéticos generados aquí (nada de producción).

    python -I -m unittest discover -s tests -p "test_variante.py"
"""
import importlib.util
import json
import os
import struct
import subprocess
import sys
import tempfile
import unittest
from unittest import mock
import zlib
from pathlib import Path

sys.dont_write_bytecode = True
RAIZ = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(RAIZ.parent))
sys.path.insert(0, str(Path(__file__).resolve().parent / "lector"))

from test_evaluar_ayuda import modulo, peg, xstage  # noqa: E402

_spec = importlib.util.spec_from_file_location("variante", RAIZ / "tools" / "variante.py")
V = importlib.util.module_from_spec(_spec)
sys.modules["variante"] = V
_spec.loader.exec_module(V)
HERR = RAIZ / "tools" / "variante.py"

# Trayectorias 3D: TRAY_X mueve solo x (y, z quedan en 0); TRAY_Y mueve y.
def _tray(nombre, pt):
    return (f'<column type="2" name="{nombre}"><path3D useVeloX="true" useVeloY="true" useVeloZ="true" constantZ="false"><points>'
            f'<pt val="0,0,0" lockedInTime="1"/><pt val="{pt}" lockedInTime="5"/><pt val="{pt}" lockedInTime="9"/><pt val="{pt}" lockedInTime="13"/>'
            f'</points></path3D><velocity type="3" name="{nombre}-V" anonymous="true"><points version="2">'
            f'<pt constSeg="false" x="1" yLocal="0" y="0"/><pt constSeg="false" x="13" yLocal="1" y="1"/></points></velocity></column>')


def peg_3d(nombre, col, pos_xml):
    attrs = (f'<position><separate val="false" /><attr3dpath col="{col}" /><x col="Cx" defaultValue="0" val="0" /><y val="0" /><z val="0" /></position>')
    return modulo("PEG", nombre, attrs, pos=pos_xml)


def escena_base():
    """Escena con: dos PEG 'Rep' (pos distinta), un PointConstraint2 con options, otro sin options, otro ya apagado, y splineOffset."""
    spl = '<splineOffset><x defaultValue="0" val="2.5" /><y defaultValue="0" val="-1" /><z defaultValue="0" val="0" /></splineOffset>'
    pc_con = ('<module type="PointConstraint2" name="PC1" pos="1,2,3">\n <options>\n  <collapsed val="false" />\n </options>\n'
              f' <attrs><active val="100" />{spl}</attrs>\n</module>')
    pc_sin = f'<module type="PointConstraint2" name="PC2" pos="4,5,6"><attrs>{spl}</attrs></module>'
    pc_off = modulo("PointConstraint2", "PC3", "", apagado=True, pos="7,8,9")
    otro = modulo("Blur", "B1", spl, pos="9,9,9")
    nodos = [peg("Rep", pos=(1, 2, 3)).replace('pos="0,0,0"', 'pos="10,20,30"'),
             peg("Rep", pos=(4, 5, 6)).replace('pos="0,0,0"', 'pos="40,50,60"'),
             pc_con, pc_sin, pc_off, otro]
    return xstage(nodos, "")


def escena_3d(tray_pt):
    n = [peg_3d("Cam", "Tray", "11,22,33"), modulo("PEG", "Otro", "", pos="1,1,1")]
    return xstage(n, "", columnas=_tray("Tray", tray_pt))


class Base(unittest.TestCase):
    def setUp(self):
        self._t = tempfile.TemporaryDirectory()
        self.d = Path(self._t.name)

    def tearDown(self):
        self._t.cleanup()

    def escribir(self, nombre, texto, crlf=False):
        p = self.d / nombre
        p.write_bytes((texto.replace("\n", "\r\n") if crlf else texto).encode("utf-8"))
        return p


class ApagarTipo(Base):
    def test_apaga_los_dos_que_faltaban_y_conserva_el_resto(self):
        o = self.escribir("o.xstage", escena_base())
        r = V.apagar_tipo(o, self.d / "s.xstage", "PointConstraint2")
        self.assertEqual((r["encontrados"], r["apagados"]), (3, 2))
        self.assertEqual((r["lineas_quitadas"], r["lineas_agregadas"]), (1, 2))   # la línea de PC2 (todo en una) y la nueva de PC1
        t = (self.d / "s.xstage").read_text(encoding="utf-8")
        self.assertIn('<options>\n  <disabled val="true"/>\n  <collapsed', t)          # con options: tras la apertura, misma sangría
        self.assertIn('name="PC2" pos="4,5,6"><options><disabled val="true"/></options><attrs>', t)  # sin options: options nuevo
        self.assertEqual(t.count('<disabled val="true"'), 3)
        self.assertEqual(r["avisos"], ["1 módulo(s) ya estaban apagados y no se tocaron"])

    def test_disabled_false_pasa_a_true(self):
        x = escena_base().replace("<module type=\"PointConstraint2\" name=\"PC1\" pos=\"1,2,3\">\n <options>",
                                  "<module type=\"PointConstraint2\" name=\"PC1\" pos=\"1,2,3\">\n <options><disabled val=\"false\"/>")
        o = self.escribir("o.xstage", x)
        V.apagar_tipo(o, self.d / "s.xstage", "PointConstraint2")
        self.assertNotIn('<disabled val="false"', (self.d / "s.xstage").read_text(encoding="utf-8"))

    def test_crlf_se_conserva(self):
        o = self.escribir("o.xstage", escena_base(), crlf=True)
        V.apagar_tipo(o, self.d / "s.xstage", "PointConstraint2")
        b = (self.d / "s.xstage").read_bytes()
        self.assertEqual(b.count(b"\n"), b.count(b"\r\n"))

    def test_tipo_inexistente_y_nada_que_cambiar(self):
        o = self.escribir("o.xstage", escena_base())
        with self.assertRaises(V.ErrorVariante):
            V.apagar_tipo(o, self.d / "s.xstage", "NoExiste")
        V.apagar_tipo(o, self.d / "s.xstage", "PointConstraint2")
        with self.assertRaises(V.ErrorVariante):                      # ya todos apagados
            V.apagar_tipo(self.d / "s.xstage", self.d / "s2.xstage", "PointConstraint2")
        self.assertFalse((self.d / "s2.xstage").exists())


class SplineCero(Base):
    def test_por_nombre(self):
        o = self.escribir("o.xstage", escena_base())
        r = V.spline_cero(o, self.d / "s.xstage", ["PC1"])
        self.assertEqual(r["canales_puestos_en_cero"], 2)               # x=2.5 e y=-1; z ya era 0
        t = (self.d / "s.xstage").read_text(encoding="utf-8")
        self.assertEqual(t.count('<x defaultValue="0" val="0" />'), 1)
        self.assertEqual(t.count('val="2.5"'), 2)                       # PC2 y B1 intactos

    def test_todos(self):
        o = self.escribir("o.xstage", escena_base())
        r = V.spline_cero(o, self.d / "s.xstage", todos=True)
        self.assertEqual(r["canales_puestos_en_cero"], 6)
        self.assertNotIn('val="2.5"', (self.d / "s.xstage").read_text(encoding="utf-8"))

    def test_errores(self):
        o = self.escribir("o.xstage", escena_base())
        with self.assertRaises(V.ErrorVariante):
            V.spline_cero(o, self.d / "s.xstage", [], False)
        with self.assertRaises(V.ErrorVariante):
            V.spline_cero(o, self.d / "s.xstage", ["Nada"])
        with self.assertRaises(V.ErrorVariante):
            V.spline_cero(o, self.d / "s.xstage", ["Rep"])             # sin splineOffset: nada que cambiar


class PegValor(Base):
    def test_por_nombre_y_pos_estatico(self):
        o = self.escribir("o.xstage", escena_base())
        r = V.peg_valor(o, self.d / "s.xstage", "Rep", "40,50,60", "x", "0.5")
        t = (self.d / "s.xstage").read_text(encoding="utf-8")
        self.assertEqual(t.count('<x val="0.5" defaultValue="0"/>'), 1)
        self.assertFalse(r["separate_a_true"])                           # el PEG sintético ya era separate=true
        self.assertEqual(r["trayectoria"]["trayectoria_3d"], False)
        with self.assertRaises(V.ErrorVariante):                         # pos que no existe
            V.peg_valor(o, self.d / "s2.xstage", "Rep", "0,0,0", "x", "0.5")
        with self.assertRaises(V.ErrorVariante):
            V.peg_valor(o, self.d / "s2.xstage", "Rep", "40,50,60", "w", "0.5")
        with self.assertRaises(V.ErrorVariante):
            V.peg_valor(o, self.d / "s2.xstage", "Rep", "40,50,60", "x", "abc")

    def test_trayectoria_que_da_cero_en_los_otros_canales(self):
        o = self.escribir("o.xstage", escena_3d("1,0,0"))                # solo se mueve x
        r = V.peg_valor(o, self.d / "s.xstage", "Cam", "11,22,33", "x", "0", cuadros="1-13")
        self.assertTrue(r["separate_a_true"])
        self.assertTrue(r["trayectoria"]["trayectoria_3d"] and r["trayectoria"]["coincide"])
        t = (self.d / "s.xstage").read_text(encoding="utf-8")
        self.assertNotIn('<separate val="false"', t.split("<position>", 1)[1].split("</position>")[0])
        self.assertNotIn('<x col=', t)                                   # sin columna
        self.assertEqual(r["avisos"], [])

    def test_trayectoria_que_no_da_cero_avisa(self):
        o = self.escribir("o.xstage", escena_3d("0,2,0"))                # se mueve y
        r = V.peg_valor(o, self.d / "s.xstage", "Cam", "11,22,33", "x", "0", cuadros="1,5,13")
        self.assertFalse(r["trayectoria"]["coincide"])
        self.assertEqual(r["trayectoria"]["fallos"][0]["canal"], "y")
        self.assertTrue(any("TRAYECTORIA 3D NO DA" in a for a in r["avisos"]))
        self.assertTrue((self.d / "s.xstage").exists())
        # Cambiando el canal que sí se mueve, los otros dos (x, z) siguen en 0: sin aviso.
        r2 = V.peg_valor(o, self.d / "s2.xstage", "Cam", "11,22,33", "y", "0", cuadros="1,5,13")
        self.assertTrue(r2["trayectoria"]["coincide"])


class Metricas(Base):
    def sin_metricas(self):
        t = escena_base()
        i = t.index("  <metrics")
        j = t.index("\n", i)
        return t[:i] + '  <resolution size="1920,1080"/>' + t[j:]

    def test_inserta_antes_de_resolution(self):
        o = self.escribir("o.xstage", self.sin_metricas(), crlf=True)
        r = V.metricas(o, self.d / "s.xstage", "16:9")
        b = (self.d / "s.xstage").read_bytes().decode("utf-8")
        self.assertIn('  <metrics numberOfUnitsX="24" numberOfUnitsY="24" numberOfUnitsZ="12" unitAspectRatioX="16" unitAspectRatioY="9"/>\r\n'
                      '  <resolution size="1920,1080"/>', b)
        self.assertEqual((r["lineas_quitadas"], r["lineas_agregadas"]), (0, 1))
        self.assertEqual(b.count("\n"), b.count("\r\n"))

    def test_ya_existe(self):
        o = self.escribir("o.xstage", escena_base())
        with self.assertRaises(V.ErrorVariante):
            V.metricas(o, self.d / "s.xstage")
        r = V.metricas(o, self.d / "s.xstage", "16:9", "24,24,12", reemplazar=True)
        self.assertEqual(r["accion"], "reemplazado")
        self.assertIn('unitAspectRatioX="16"', (self.d / "s.xstage").read_text(encoding="utf-8"))

    def test_sin_resolution_o_mal_formado(self):
        o = self.escribir("o.xstage", escena_base().replace("<metrics", "<metricsX"))
        with self.assertRaises(V.ErrorVariante):
            V.metricas(o, self.d / "s.xstage")
        o2 = self.escribir("o2.xstage", self.sin_metricas())
        with self.assertRaises(V.ErrorVariante):
            V.metricas(o2, self.d / "s.xstage", "43")


class Guardas(Base):
    def test_salida_igual_al_original(self):
        o = self.escribir("o.xstage", escena_base())
        with self.assertRaises(V.ErrorVariante):
            V.apagar_tipo(o, o, "PointConstraint2")
        with self.assertRaises(V.ErrorVariante):
            V.apagar_tipo(o, self.d / "." / "o.xstage", "PointConstraint2")
        self.assertEqual(o.read_text(encoding="utf-8"), escena_base())

    def test_carpetas_protegidas(self):
        prot_a = self.d / "protegida"
        prot_b = self.d / "otra_prot"
        libre = self.d / "protegida2" / "x.xstage"
        with mock.patch.object(V, "PROTEGIDAS", (str(prot_a), str(prot_b))):
            self.assertIsNotNone(V.salida_protegida(prot_a / "a" / "b.xstage"))
            self.assertIsNotNone(V.salida_protegida(str(prot_a).upper() + "\\x.xstage"))
            self.assertIsNotNone(V.salida_protegida(prot_b / "x.xstage"))
            self.assertIsNone(V.salida_protegida(libre))
            o = self.escribir("o.xstage", escena_base())
            with self.assertRaises(V.ErrorVariante):
                V.apagar_tipo(o, prot_a / "sub" / "x.xstage", "PointConstraint2")
        with mock.patch.dict(os.environ, {"SIGHTREAD_RUTAS_PROTEGIDAS": str(prot_a)}):
            self.assertIsNotNone(V.salida_protegida(prot_a / "x.xstage"))
            self.assertIsNone(V.salida_protegida(libre))


# ------------------------------------------------------------------ PNG

def _frag(tipo, cuerpo):
    return struct.pack(">I", len(cuerpo)) + tipo + cuerpo + struct.pack(">I", zlib.crc32(tipo + cuerpo))


def codificar_png(w, h, filas, bpp=3, tipos=None, prof=8, ct=None, entr=0):
    """PNG con el filtro indicado por fila (0..4) para ejercitar el lector. ``filas``: lista de bytes (w*bpp)."""
    tipos = tipos or [0] * h
    ct = ct if ct is not None else (2 if bpp == 3 else 6)
    out, prev = bytearray(), bytes(w * bpp)
    for y, f in enumerate(filas):
        ft = tipos[y]
        o = bytearray()
        for i, v in enumerate(f):
            a = f[i - bpp] if i >= bpp else 0
            b = prev[i]
            c = prev[i - bpp] if i >= bpp else 0
            if ft == 0:
                p = 0
            elif ft == 1:
                p = a
            elif ft == 2:
                p = b
            elif ft == 3:
                p = (a + b) >> 1
            else:
                q = a + b - c
                pa, pb, pc = abs(q - a), abs(q - b), abs(q - c)
                p = a if (pa <= pb and pa <= pc) else (b if pb <= pc else c)
            o.append((v - p) & 255)
        out += bytes([ft]) + o
        prev = f
    return (b"\x89PNG\r\n\x1a\n" + _frag(b"IHDR", struct.pack(">IIBBBBB", w, h, prof, ct, 0, 0, entr))
            + _frag(b"IDAT", zlib.compress(bytes(out))) + _frag(b"IEND", b""))


def textura(w, h, bpp=3, semilla=7):
    """Imagen determinista pseudoaleatoria (LCG)."""
    s, filas = semilla, []
    for _ in range(h):
        f = bytearray()
        for _ in range(w * bpp):
            s = (s * 1103515245 + 12345) & 0x7FFFFFFF
            f.append((s >> 16) & 255)
        filas.append(bytes(f))
    return filas


class Png(Base):
    def guardar(self, nombre, w, h, filas, **kw):
        p = self.d / nombre
        p.write_bytes(codificar_png(w, h, filas, **kw))
        return p

    def test_lector_todos_los_filtros(self):
        for bpp in (3, 4):
            filas = textura(9, 10, bpp)
            p = self.guardar(f"f{bpp}.png", 9, 10, filas, bpp=bpp, tipos=[0, 1, 2, 3, 4, 4, 3, 2, 1, 0])
            w, h, c, leidas = V.leer_png(p)
            self.assertEqual((w, h, c), (9, 10, bpp))
            self.assertEqual(leidas, filas)

    def test_errores_claros(self):
        f = textura(4, 4)
        casos = {"16 bits": dict(prof=16), "paleta": dict(ct=3), "entrelazado": dict(entr=1), "gris con alfa": dict(ct=4)}
        for msg, kw in casos.items():
            p = self.guardar("x.png", 4, 4, f, **kw)
            with self.assertRaises(V.ErrorVariante) as cm:
                V.leer_png(p)
            self.assertIn(msg.split()[0], str(cm.exception))
        (self.d / "no.png").write_bytes(b"GIF89a....")
        with self.assertRaises(V.ErrorVariante):
            V.leer_png(self.d / "no.png")
        buenos = codificar_png(4, 4, f)
        (self.d / "crc.png").write_bytes(buenos[:20] + bytes([buenos[20] ^ 1]) + buenos[21:])
        with self.assertRaises(V.ErrorVariante):
            V.leer_png(self.d / "crc.png")

    def test_conteo_caja_y_umbral(self):
        w, h = 20, 12
        base = [bytes([100, 100, 100]) * w for _ in range(h)]
        otra = [bytearray(f) for f in base]
        for y in range(3, 6):
            for x in range(5, 9):
                otra[y][x * 3] = 100 + 9                 # +9 > umbral 8
        otra[0][0] = 100 + 8                              # justo en el umbral: no cuenta
        a = self.guardar("a.png", w, h, base)
        b = self.guardar("b.png", w, h, [bytes(f) for f in otra])
        r = V.comparar_png(a, b, umbral=8)
        self.assertEqual(r["distintos"], 12)
        self.assertEqual(r["caja"], {"x0": 5, "x1": 8, "y0": 3, "y1": 5})
        self.assertEqual(V.comparar_png(a, b, umbral=9)["distintos"], 0)
        self.assertIsNone(V.comparar_png(a, a)["caja"])
        m = self.d / "m.png"
        V.comparar_png(a, b, mascara=m)
        self.assertEqual(m.read_bytes()[:8], bytes([137, 80, 78, 71, 13, 10, 26, 10]))

    def test_alfa(self):
        w, h = 6, 4
        base = [bytes([10, 20, 30, 255]) * w for _ in range(h)]
        otra = [bytearray(f) for f in base]
        otra[2][3 * 4 + 3] = 0
        a = self.guardar("a.png", w, h, base, bpp=4)
        b = self.guardar("b.png", w, h, [bytes(f) for f in otra], bpp=4)
        self.assertEqual(V.comparar_png(a, b)["distintos"], 0)
        self.assertEqual(V.comparar_png(a, b, alfa=True)["distintos"], 1)
        c = self.guardar("c.png", w, h, [bytes([10, 20, 30]) * w] * h)
        with self.assertRaises(V.ErrorVariante):
            V.comparar_png(a, c, alfa=True)

    def test_tamanos_distintos(self):
        a = self.guardar("a.png", 4, 4, textura(4, 4))
        b = self.guardar("b.png", 5, 4, textura(5, 4))
        with self.assertRaises(V.ErrorVariante):
            V.comparar_png(a, b)

    def test_desplazamiento_entero(self):
        w, h, dx, dy = 48, 36, 2, -1
        A = textura(w, h)
        B = [bytearray(bytes(3 * w)) for _ in range(h)]
        for y in range(h):                                  # B[y+dy][x+dx] = A[y][x]
            for x in range(w):
                if 0 <= y + dy < h and 0 <= x + dx < w:
                    B[y + dy][(x + dx) * 3:(x + dx) * 3 + 3] = A[y][x * 3:x * 3 + 3]
        a = self.guardar("a.png", w, h, A)
        b = self.guardar("b.png", w, h, [bytes(f) for f in B])
        r = V.comparar_png(a, b, umbral=0, max_desp=4)
        self.assertEqual((r["desplazamiento"]["dx"], r["desplazamiento"]["dy"]), (dx, dy))
        self.assertLess(r["desplazamiento"]["costo"], r["desplazamiento"]["costo_sin_desplazar"])


# ------------------------------------------------------------------ CLI (una vez por subcomando)

class Cli(Base):
    def correr(self, *args):
        p = subprocess.run([sys.executable, "-I", str(HERR), *map(str, args)], capture_output=True, text=True, encoding="utf-8", timeout=120)
        return p.returncode, p.stdout, p.stderr

    def test_subcomandos(self):
        o = self.escribir("o.xstage", escena_base())
        for args, clave in (
            (["apagar-tipo", o, self.d / "a.xstage", "PointConstraint2"], "apagados"),
            (["spline-cero", o, self.d / "b.xstage", "--nombre", "PC1"], "canales_puestos_en_cero"),
            (["peg-valor", o, self.d / "c.xstage", "--nombre", "Rep", "--pos", "40,50,60", "--canal", "y", "--valor", "1.5"], "canal"),
        ):
            rc, out, err = self.correr(*args, "--json")
            self.assertEqual(rc, 0, err)
            self.assertIn(clave, json.loads(out))
        t = escena_base()
        i = t.index("  <metrics")
        sin = t[:i] + '  <resolution size="1920,1080"/>' + t[t.index("\n", i):]
        o2 = self.escribir("o2.xstage", sin)
        rc, out, err = self.correr("metricas", o2, self.d / "d.xstage", "--aspecto", "16:9", "--json")
        self.assertEqual(rc, 0, err)
        self.assertEqual(json.loads(out)["accion"], "insertado")
        a = self.d / "a.png"
        b = self.d / "b.png"
        a.write_bytes(codificar_png(8, 8, textura(8, 8)))
        b.write_bytes(codificar_png(8, 8, textura(8, 8, semilla=9)))
        rc, out, err = self.correr("png-comparar", a, b, "--json", "--max-desp", "1")
        self.assertEqual(rc, 0, err)
        self.assertGreater(json.loads(out)["distintos"], 0)
        rc, out, _ = self.correr("png-comparar", a, b)                    # texto
        self.assertIn("px distintos", out)

    def test_error_sale_con_codigo_2(self):
        o = self.escribir("o.xstage", escena_base())
        rc, out, err = self.correr("apagar-tipo", o, o, "PointConstraint2")
        self.assertEqual(rc, 2)
        self.assertIn("error:", err)
        rc, out, _ = self.correr("apagar-tipo", o, o, "PointConstraint2", "--json")
        self.assertIn("error", json.loads(out))
        self.assertEqual(o.read_text(encoding="utf-8"), escena_base())


if __name__ == "__main__":
    unittest.main()
