"""Horneador v2, GR05c: el marco girado del degradado (GR05b) confirmado con un dibujo sintetico hecho en la interfaz de Harmony 24.0.2.

Los casos (`datos/gr05c/casos_GR05c.json`, tomados de la entrega de Sala A: solo numeros) traen un `TGCO` abstracto, el tipo, las paradas y 12 puntos con el color
medido en el render (tolerancia 2 por canal). Aqui se hornea un dibujo con ese `TGCO` (`.tvg` escrito con `tvg_minimo`), se rasteriza con `pegcraft-render` y se
compara el pixel de cada punto con el color medido. Ademas se comprueba que el lector acepta un `TGCO` de 66 B (cola `00` + ocho `ff`) y de 114 B.

    python -m unittest discover -s tests -p "test_bake2_gr05c.py"      (un Python con numpy y Pillow; las que dibujan necesitan `pegcraft-render`)
"""
import json
import struct
import subprocess
import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import bake2_util as U  # noqa: E402
import test_bake2_3d as T3  # noqa: E402

import tvg_minimo as w  # noqa: E402
from pegcraft import config  # noqa: E402
from sightread.tests import test_tvg as TT  # noqa: E402
from sightread.tvg import decodificar  # noqa: E402

CASOS = json.loads((Path(__file__).resolve().parent / "datos" / "gr05c" / "casos_GR05c.json").read_text(encoding="utf-8"))["casos"]
PX_POR_UNIDAD = 0.288                                   # 1920 x 1080, fieldChart 12 (regla_GR05c)
TOL = 2.0                                               # por canal, de 255
CUBRE = (-3300, -1850, 3300, 1850)                      # el rectangulo que lleva el degradado: cubre los 12 puntos de cada caso


def plt_de(caso):
    tipo = "Linear" if caso["tipo"] == "lineal" else "Radial"
    return T3.plt_texto(tipo, [(p["t"] * 100.0, (*p["rgb"], 255)) for p in caso["paradas"]])


class TestGR05cMarcoGirado(T3.Escena):
    def setUp(self):
        super().setUp()
        if not U.HAY_EXE:
            self.skipTest("falta el binario pegcraft-render")
        try:
            import numpy  # noqa: F401
            from PIL import Image  # noqa: F401
        except ImportError:
            self.skipTest("faltan numpy y Pillow")

    def rinde(self, h):
        import numpy as np
        from PIL import Image
        ruta = self.dir / ("ir%d.json" % self._n)
        ruta.write_text(json.dumps(h.scene_ir), encoding="utf-8")
        png = self.dir / ("o%d.png" % self._n)
        r = subprocess.run([str(config.EXE), "scene-ir", str(ruta), "--out", str(png)], capture_output=True, text=True)
        self.assertEqual(r.returncode, 0, r.stderr)
        with Image.open(png) as im:
            return np.asarray(im.convert("RGBA"), dtype=float)

    def pixel_de(self, g, X, Y):
        """Pixel (columna, fila) del lienzo del punto `(X, Y)` del dibujo: la inversa del muestreo de GR03 (centro del pixel + `o_img`)."""
        a, b, c, d, e, f = g["transform"]
        o = T3.o_img_de_la_regla(0.0, 1.0, 1.0)
        return X * a + Y * c + e - o[0] - 0.5, X * b + Y * d + f - o[1] - 0.5

    def mide(self, caso, matriz=None):
        """Hornea el caso (con `matriz` en vez de su `TGCO` si se pide) y devuelve `(error maximo por canal, lista de errores)` en sus 12 puntos."""
        m = tuple(caso["TGCO"]) if matriz is None else matriz
        k = PX_POR_UNIDAD / 0.0864                          # el READ del banco escala 0,3 (0,0864 px por unidad): un PEG lo lleva a 0,288
        h = self.hornea(T3.tvg([w.rectangulo(*CUBRE)], matriz=m), plt_de(caso), **{"scale/x": k, "scale/y": k})
        img = self.rinde(h)
        g = self.grupo(h.scene_ir)
        errores = []
        for pt in caso["puntos"]:
            X, Y = pt["p"]
            ux = 960 + PX_POR_UNIDAD * X                  # la formula de la regla: debe caer a menos de 1 px de la de la cadena
            uy = 540 - PX_POR_UNIDAD * Y
            cx, cy = self.pixel_de(g, X, Y)
            self.assertLessEqual(max(abs(cx - ux), abs(cy - uy)), 1.0 + 1e-6, (pt["p"], (cx, cy), (ux, uy)))      # la media celda de GR03 corre 1 px en y
            i, j = int(round(cx)), int(round(cy))
            errores.append(max(abs(float(img[j, i, k]) - pt["rgb"][k]) for k in range(3)))
        return max(errores), errores

    def test_gr05c_hay_dos_casos_de_doce_puntos(self):
        self.assertEqual([c["tipo"] for c in CASOS], ["lineal", "radial"])
        self.assertEqual([len(c["puntos"]) for c in CASOS], [12, 12])
        for c in CASOS:
            self.assertEqual(len(c["TGCO"]), 6)
            self.assertLess(max(abs(p["p"][0]) for p in c["puntos"]), CUBRE[2])
            self.assertLess(max(abs(p["p"][1]) for p in c["puntos"]), CUBRE[3])

    def test_gr05c_lineal_girado_coincide_con_el_color_medido_en_harmony(self):
        peor, errores = self.mide(CASOS[0])
        print("GR05c lineal: error maximo %.2f" % peor, [round(e, 1) for e in errores])
        self.assertLessEqual(peor, TOL)

    def test_gr05c_radial_elipse_girada_y_descentrada_coincide_con_el_color_medido_en_harmony(self):
        peor, errores = self.mide(CASOS[1])
        print("GR05c radial: error maximo %.2f" % peor, [round(e, 1) for e in errores])
        self.assertLessEqual(peor, TOL)

    def test_gr05c_control_la_matriz_transpuesta_y_el_giro_invertido_se_salen_de_la_tolerancia(self):
        for caso in CASOS:
            xx, xy, yx, yy, ox, oy = caso["TGCO"]
            self.assertGreater(self.mide(caso, (xx, yx, xy, yy, ox, oy))[0], TOL)          # leida por columnas
            self.assertGreater(self.mide(caso, (xx, -xy, -yx, yy, ox, oy))[0], TOL)        # signo del giro invertido


# ====================================================================================================== el lector acepta el TGCO de 66 y de 114 B
class TestTgcoDe66y114Bytes(unittest.TestCase):
    """GR05c: tras editar el marco en la interfaz el registro queda de 66 B (cola `00` + ocho `ff`); uno nuevo nace de 114 B. El lector los lee por `len`.
    Ya hay una prueba del de 66 B (`sightread/tests/test_tvg.py::test_relleno_con_tgco_y_referencias`); aqui va con la matriz de un caso y se agrega el de 114 B."""
    CID = TT.ROJO

    def modelo(self, cuerpo_tgco):
        estilo = bytes([0]) + b"\x01\xcd\x00" + TT.reg(b"TGCO", cuerpo_tgco) + b"\x00" + struct.pack("<I", 0) + b"\x00\x00"
        t = TT.tgvs(False, estilo, TT.cuadrado(0, 0, 100, 100))
        a = TT.arte(False, [TT.tgly(False, [t])])
        return decodificar(TT.archivo([TT.arte_vacio(False), a, TT.arte_vacio(False), TT.arte_vacio(False)], TT.PAL))

    def test_el_de_66_bytes_con_cola_00_y_ocho_ff_da_la_matriz_y_el_id(self):
        mat = tuple(CASOS[0]["TGCO"])
        cuerpo = b"\x01" + struct.pack("<6d", *mat) + struct.pack("<Q", self.CID) + b"\x00" + b"\xff" * 8
        self.assertEqual(len(cuerpo), 66)
        self.assertEqual(self.modelo(cuerpo)["tgco"], {"%016x" % self.CID: [mat]})

    def test_el_de_114_bytes_da_la_misma_matriz_y_el_mismo_id(self):
        mat = tuple(CASOS[1]["TGCO"])
        cola = b"\x00" + b"\xff" * 8 + bytes(range(1, 49))               # 57 B de cola: solo importa el largo (la cola es inventada)
        cuerpo = b"\x01" + struct.pack("<6d", *mat) + struct.pack("<Q", self.CID) + cola
        self.assertEqual(len(cuerpo), 114)
        self.assertEqual(self.modelo(cuerpo)["tgco"], {"%016x" % self.CID: [mat]})


if __name__ == "__main__":
    unittest.main()
