"""Pruebas del lector de `.tga` y de la busqueda de `<paleta>_textures/<id>.tga` (`sightread.plt`, regla TX04). Todo se construye en la prueba."""
import struct
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent.parent))

from sightread import plt as P
from sightread.plt.tga import TgaIlegible, leer_tga

AN, AL = 5, 3


def imagen():
    """RGBA recto de 5x3 sin simetrias, con un alfa distinto de 255 en un texel."""
    out = bytearray()
    for j in range(AL):
        for i in range(AN):
            out += bytes([10 + 40 * i, 20 + 70 * j, 200 - 9 * (i + j), 255 if (i, j) != (2, 1) else 90])
    return bytes(out)


def tga(rgba, tipo=2, bpp=32, desc=0x28, rle=False, id_campo=b"", ancho=AN, alto=AL, filas_abajo=False):
    """TGA de color verdadero con `rgba` (fila 0 arriba). `filas_abajo`: escribe las filas de abajo hacia arriba (origen abajo, bit 5 apagado)."""
    filas = [rgba[j * ancho * 4:(j + 1) * ancho * 4] for j in range(alto)]
    if filas_abajo:
        filas = filas[::-1]
    px = []
    for f in filas:
        for i in range(ancho):
            r, g, b, a = f[i * 4:i * 4 + 4]
            px.append(bytes([b, g, r, a]) if bpp == 32 else bytes([b, g, r]))
    cab = struct.pack("<BBBHHBHHHHBB", len(id_campo), 0, tipo + (8 if rle else 0), 0, 0, 0, 0, 0, ancho, alto, bpp, desc & ~0x20 if filas_abajo else desc)
    if not rle:
        return cab + id_campo + b"".join(px)
    datos = bytearray()
    i = 0
    while i < len(px):
        j = i
        while j + 1 < len(px) and px[j + 1] == px[i] and j - i < 127:
            j += 1
        if j > i:                                   # repeticion de j - i + 1 pixeles
            datos += bytes([0x80 | (j - i)]) + px[i]
            i = j + 1
        else:                                       # crudo hasta el siguiente par repetido (como mucho 128)
            k = i + 1
            while k < len(px) and k - i < 128 and not (k + 1 < len(px) and px[k] == px[k + 1]):
                k += 1
            datos += bytes([k - i - 1]) + b"".join(px[i:k])
            i = k
    return cab + id_campo + bytes(datos)


class TestTga(unittest.TestCase):
    def test_sin_compresion_32_bit(self):
        r = leer_tga(tga(imagen()))
        self.assertEqual((r["ancho"], r["alto"]), (AN, AL))
        self.assertEqual(r["rgba"], imagen())

    def test_rle_32_bit_con_repeticiones_y_crudos(self):
        base = bytearray(imagen())
        base[0:4 * 4] = bytes([7, 8, 9, 255]) * 4                         # una repeticion de 4 texeles
        base = bytes(base)
        d = tga(base, rle=True)
        self.assertLess(len(d), len(tga(base)))                           # de verdad comprimio
        self.assertEqual(leer_tga(d)["rgba"], base)

    def test_24_bit_es_opaco(self):
        base = imagen()
        r = leer_tga(tga(base, bpp=24, desc=0x20))
        esperado = b"".join(base[k:k + 3] + b"\xff" for k in range(0, len(base), 4))
        self.assertEqual(r["rgba"], esperado)

    def test_origen_abajo_voltea_las_filas(self):
        self.assertEqual(leer_tga(tga(imagen(), filas_abajo=True))["rgba"], imagen())

    def test_campo_de_identificacion_se_salta(self):
        self.assertEqual(leer_tga(tga(imagen(), id_campo=b"hola"))["rgba"], imagen())

    def test_grises_8_bit(self):
        g = bytes(range(0, 15 * 10, 10))
        cab = struct.pack("<BBBHHBHHHHBB", 0, 0, 3, 0, 0, 0, 0, 0, AN, AL, 8, 0x20)
        r = leer_tga(cab + g)
        self.assertEqual(r["rgba"][0:4], bytes([0, 0, 0, 255]))
        self.assertEqual(r["rgba"][4 * 14:4 * 14 + 4], bytes([140, 140, 140, 255]))

    def test_lo_que_no_se_sabe_leer_lanza(self):
        buena = tga(imagen())
        for nombre, d in {"corto": buena[:10], "datos cortados": buena[:-3], "mapa de color": bytes([0, 1]) + buena[2:],
                          "tipo raro": buena[:2] + bytes([1]) + buena[3:], "rle cortado": tga(imagen(), rle=True)[:-5], "vacio": b""}.items():
            with self.subTest(nombre):
                with self.assertRaises(TgaIlegible):
                    leer_tga(d)


class TestBusqueda(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.dir = Path(self.tmp.name)
        self.addCleanup(self.tmp.cleanup)
        (self.dir / "mis_colores.plt").write_bytes(b"x")

    def poner(self, nombre, datos=None):
        carpeta = self.dir / "mis_colores_textures"
        carpeta.mkdir(exist_ok=True)
        (carpeta / nombre).write_bytes(datos if datos is not None else tga(imagen()))

    def test_encuentra_el_tga_por_el_valor_del_id_sea_cual_sea_su_escritura(self):
        cid = "0d00000000000031"
        for nombre in ("0d00000000000031.tga", "0D00000000000031.TGA", "d00000000000031.tga", "0x0d00000000000031.tga"):
            with self.subTest(nombre):
                self.setUp()
                self.poner(nombre)
                r = P.textura(self.dir / "mis_colores.plt", cid)
                self.assertEqual(r["rgba"], imagen())
                self.assertEqual((r["ancho"], r["alto"]), (AN, AL))
                self.assertEqual(r["archivo"].name, nombre)

    def test_sin_carpeta_o_sin_archivo_da_none(self):
        self.assertIsNone(P.textura(self.dir / "mis_colores.plt", "0d00000000000031"))
        self.poner("0d00000000000099.tga")
        self.assertIsNone(P.textura(self.dir / "mis_colores.plt", "0d00000000000031"))
        self.assertIsNone(P.archivo_textura(self.dir / "mis_colores.plt", "no es hex"))

    def test_un_tga_ilegible_lanza_para_que_quien_llama_avise(self):
        self.poner("0d00000000000031.tga", b"no es un tga")
        with self.assertRaises(TgaIlegible):
            P.textura(self.dir / "mis_colores.plt", "0d00000000000031")


if __name__ == "__main__":
    unittest.main()
