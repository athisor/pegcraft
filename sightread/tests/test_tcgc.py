"""Degradados de la paleta embebida del .tvg (registro TCGC, regla GR08). Los bytes se arman aqui a mano.

    python -I -m unittest tests.test_tcgc -v
"""
import struct
import sys
import unittest
from pathlib import Path

sys.dont_write_bytecode = True
sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
from sightread.tvg.modelo import leer_paleta
from .test_tvg import reg

ID = 0x0D00000000000009


def cuerpo(paradas, n=None):
    """u32 n + n x (f64 pos, RGBA)."""
    n = len(paradas) if n is None else n
    return struct.pack("<I", n) + b"".join(struct.pack("<d", p) + bytes(c) for p, c in paradas)


def paleta(tipo, cuerpo_tcgc, d1=False):
    nombre = "g".encode("utf-16-le")
    entrada = b"\x79\x00" + struct.pack("<I", tipo) + reg(b"TCGC", cuerpo_tcgc, d1)
    entrada += reg(b"TCID", struct.pack("<I", 1) + nombre + struct.pack("<Q", ID) + struct.pack("<I", 0), d1)
    return struct.pack("<I", 1) + entrada


def degradado(tipo, cuerpo_tcgc, d1=False):
    return leer_paleta(paleta(tipo, cuerpo_tcgc, d1), d1)["%016x" % ID]


class TestTcgc(unittest.TestCase):
    def test_lineal_dos_paradas(self):
        p = [(0.0, (186, 225, 252, 255)), (1.0, (114, 168, 237, 255))]
        e = degradado(1, cuerpo(p))
        self.assertEqual(e["degradado"], {"tipo": "lineal", "paradas": p})
        self.assertEqual(e["tipo"], "degradado")
        self.assertIsNone(e["rgba"])

    def test_radial(self):
        p = [(0.0, (1, 2, 3, 4)), (0.5, (5, 6, 7, 8)), (1.0, (9, 10, 11, 12))]
        self.assertEqual(degradado(2, cuerpo(p))["degradado"], {"tipo": "radial", "paradas": p})

    def test_una_parada(self):
        p = [(0.4, (255, 0, 0, 255))]
        self.assertEqual(degradado(1, cuerpo(p))["degradado"]["paradas"], p)

    def test_ocho_paradas(self):
        p = [(k / 7, (k, 2 * k, 3 * k, 255 - k)) for k in range(8)]
        d = degradado(1, cuerpo(p))["degradado"]
        self.assertEqual(len(d["paradas"]), 8)
        self.assertEqual(d["paradas"], p)

    def test_orden_de_canales_es_rgba(self):
        d = degradado(1, cuerpo([(0.0, (10, 20, 30, 40))]))["degradado"]
        self.assertEqual(d["paradas"][0][1], (10, 20, 30, 40))

    def test_posiciones_fuera_de_cero_a_uno_se_conservan(self):
        p = [(-0.2, (255, 0, 0, 255)), (1.2, (0, 0, 255, 255))]
        self.assertEqual(degradado(1, cuerpo(p))["degradado"]["paradas"], p)

    def test_cuerpo_incoherente_no_se_interpreta(self):
        p = [(0.0, (1, 2, 3, 4)), (1.0, (5, 6, 7, 8))]
        # n = 65537 declarado con una sola parada: leido como u16 valdria 1 y pareceria coherente
        n_u16 = struct.pack("<I", 65537) + struct.pack("<d", 0.0) + bytes((1, 2, 3, 4))
        for malo in (n_u16, cuerpo(p, n=3),cuerpo(p, n=1), cuerpo(p) + b"\x00", cuerpo(p)[:-1], b"\x00" * 28, b"\x01\x00"):
            e = degradado(1, malo)
            self.assertNotIn("degradado", e, malo)
            self.assertEqual(e["tipo"], "degradado")

    def test_tipo_desconocido_no_se_interpreta(self):
        p = [(0.0, (1, 2, 3, 4))]
        for t in (0, 3, 99):
            self.assertNotIn("degradado", degradado(t, cuerpo(p)))

    def test_forma_d1(self):
        p = [(0.0, (1, 2, 3, 4)), (1.0, (5, 6, 7, 8))]
        self.assertEqual(degradado(2, cuerpo(p), d1=True)["degradado"], {"tipo": "radial", "paradas": p})

    def test_claves_de_la_entrada(self):
        e = leer_paleta(paleta(1, cuerpo([(0.0, (1, 2, 3, 4))])), False)["%016x" % ID]
        self.assertEqual(set(e), {"nombre", "rgba", "paleta", "tipo", "degradado"})


if __name__ == "__main__":
    unittest.main()
