"""Pruebas minimas. Rapidas (sin Harmony ni .xstage): python -m unittest discover -s tests
"""
import os, sys, tempfile, unittest
sys.dont_write_bytecode = True
sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
import numpy as np
from PIL import Image


class TestMetricas(unittest.TestCase):
    def test_identicas(self):
        from pegcraft.medir import metricas as M
        d = tempfile.mkdtemp(); p = os.path.join(d, "a.png")
        im = np.zeros((20, 30, 4), np.uint8); im[5:10, 5:10] = (200, 10, 10, 255)
        Image.fromarray(im).save(p)
        r = M.metricas(p, p, p)
        self.assertEqual(r["px_ok"], 1.0); self.assertEqual(r["px_ok_personajes"], 1.0)
        g = M.metrica_grupo(p, p, caja=(0, 0, 30, 20))
        self.assertEqual(g["iou_alfa"], 1.0)

    def test_distintas(self):
        from pegcraft.medir import metricas as M
        d = tempfile.mkdtemp(); a, b = os.path.join(d, "a.png"), os.path.join(d, "b.png")
        x = np.zeros((10, 10, 4), np.uint8); y = x.copy(); y[:5] = (255, 255, 255, 255)
        Image.fromarray(x).save(a); Image.fromarray(y).save(b)
        self.assertAlmostEqual(M.metricas(a, b)["px_ok"], 0.5)


if __name__ == "__main__":
    unittest.main()
