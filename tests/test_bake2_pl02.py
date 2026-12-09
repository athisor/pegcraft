"""Horneador v2, Paso 5l: PL02, el id de color `0x...03` se resuelve por paleta como cualquier otro id (no es un negro fijo).

Los casos (`tests/datos/pl02/casos_PL02.json`) son los 4 de la entrega de Sala A: cada uno trae las paletas de escena en el orden de `PALETTE_LIST` y el color
exacto que leyo Harmony (tolerancia 0). Aqui se escribe cada caso en disco (una escena con su `PALETTE_LIST` y su `palette-library`, y un dibujo con un relleno de
id 3 cuya paleta embebida lo trae en `(0, 198, 203, 255)`), se hornea y se compara el color del relleno. Ademas: el respaldo negro cuando ni la paleta declarada ni
la copia del `.tvg` traen el id, el trazo con id 3, y los avisos de lo que la entrega declara sin medir (paleta de elemento con el id 3, el id 3 como trazo,
alfa distinto de 255).

    python -m unittest discover -s tests -p "test_bake2_pl02.py"
"""
import json
import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import bake2_util as U  # noqa: E402
from test_bake2_3b import B, Base  # noqa: E402
from test_bake2_3d import CAB_LISTA, CAB_PLT  # noqa: E402

import tvg_minimo as w  # noqa: E402

from pegcraft.bake2 import degradados as D, formas as FO, hornear  # noqa: E402
from sightread.tvg import decodificar  # noqa: E402

CASOS = json.loads((Path(__file__).resolve().parent / "datos" / "pl02" / "casos_PL02.json").read_text(encoding="utf-8"))
ID3 = 3
EMBEBIDO = (0, 198, 203, 255)
RES = (1920, 1080)


def hexa(rgba):
    return "#%02x%02x%02x" % tuple(rgba[:3]) + ("" if len(rgba) < 4 or rgba[3] == 255 else "%02x" % rgba[3])


def tvg_id3(embebido=True, como="relleno"):
    """Un rectangulo con el id 3 (relleno o trazo); la paleta del .tvg lo trae (E) o no."""
    if como == "relleno":
        co, li = w.forma(w.rectangulo(-500, -300, 500, 300), relleno=ID3)
    else:
        co, li = w.forma(w.rectangulo(-500, -300, 500, 300), linea=ID3, grosor=40.0)
    paleta = [{"id": ID3, "rgba": EMBEBIDO, "nombre": "Vectorized Line"}] if embebido else [{"id": 0x0D00000000000042, "rgba": (1, 2, 3, 255), "nombre": "otro"}]
    return w.escribir({"paleta": paleta, "artes": {"colour": co, "line": li}})


def fila(rgba, cid=ID3):
    if len(rgba) == 3:
        rgba = tuple(rgba) + (255,)
    return "Solid    %-26s 0x%016X %3d %3d %3d %3d\n" % ("p", cid, *rgba)


def escribir_paletas(base: Path, paletas):
    """`paletas` = [(nombre, texto de filas)] en el orden de `PALETTE_LIST`: archivos en `palette-library` y la lista que las declara."""
    (base / "palette-library").mkdir(parents=True, exist_ok=True)
    lineas = []
    for nombre, texto in paletas:
        (base / "palette-library" / (nombre + ".plt")).write_text(CAB_PLT + "\n" + texto, encoding="utf-8")
        lineas.append('palette-library/%s LINK "x"\n' % nombre)
    (base / "PALETTE_LIST").write_text(CAB_LISTA + "\n" + "".join(lineas), encoding="utf-8")


def paletas_del_caso(caso):
    return [(p["nombre"], "".join(fila(f["rgba"], int(f["id"], 16)) for f in p["filas"])) for p in caso["paletas_en_orden_de_PALETTE_LIST"]]


class BasePL02(Base):
    def hornea(self, tvg, escena=(), elemento=()):
        self._n += 1
        b = B()
        b.read("R")
        b.salida("R")
        carpeta = self.dir / ("e%d" % self._n)
        ruta = U.escribir_escena(carpeta, b.spec(), RES, con_dibujo=False)
        d = carpeta / "elements" / "Dibujo_A"
        d.mkdir(parents=True, exist_ok=True)
        (d / "Dibujo_A-1.tvg").write_bytes(tvg)
        if escena:
            escribir_paletas(carpeta, escena)
        if elemento:
            escribir_paletas(d, elemento)
        h = hornear(ruta, 1, fondo="transparente")
        self.avisos = h.avisos
        return h.scene_ir

    @staticmethod
    def pinturas(ir, clave):
        out = []

        def rec(lista):
            for n in lista:
                if n["type"] == "shape" and clave in n:
                    out.append(n[clave]["paint"]["color"])
                rec(n.get("children", []))
        rec(ir["layers"])
        return out

    def color(self, *a, clave="fill", **k):
        (c,) = self.pinturas(self.hornea(*a, **k), clave)
        return c

    def pl02(self):
        return [a for a in self.avisos if a.startswith("PL02")]


class TestCasosPL02(BasePL02):
    def test_los_4_casos_dan_el_color_de_harmony_con_tolerancia_0(self):
        self.assertEqual(len(CASOS["casos"]), 4)
        for caso in CASOS["casos"]:
            with self.subTest(caso["id"]):
                self.assertEqual(self.color(tvg_id3(), escena=paletas_del_caso(caso)), hexa(caso["rgba_harmony"]))

    def test_ninguno_de_los_casos_avisa_de_nada_sin_medir(self):
        for caso in CASOS["casos"]:
            self.color(tvg_id3(), escena=paletas_del_caso(caso))
            self.assertEqual(self.pl02(), [], caso["id"])

    def test_el_id_3_no_es_negro_con_o_sin_filtro_de_co01(self):
        """Los dos caminos de color (con y sin centinelas de CO01) resuelven el id 3 por la declarada."""
        m = decodificar(tvg_id3())
        decl = {"%016x" % ID3: {"tipo": "Solid", "id": "%016x" % ID3, "nombre": "p", "rgba": (255, 0, 0, 255)}}
        for colores in (None, frozenset({"%016x" % ID3})):
            por_arte, _ = FO.por_arte_del_modelo(m, "T", None, colores, decl)
            (f,) = por_arte["colour"]
            self.assertEqual(f["fill"]["paint"]["color"], "#ff0000", colores)

    def test_el_color_embebido_vale_si_ninguna_paleta_trae_el_id_con_o_sin_filtro_de_co01(self):
        m = decodificar(tvg_id3())
        for colores in (None, frozenset({"%016x" % ID3})):
            por_arte, _ = FO.por_arte_del_modelo(m, "T", None, colores, None)
            (f,) = por_arte["colour"]
            self.assertEqual(f["fill"]["paint"]["color"], hexa(EMBEBIDO), colores)

    def test_sin_paleta_declarada_vale_el_embebido(self):
        self.assertEqual(self.color(tvg_id3()), hexa(EMBEBIDO))

    def test_una_paleta_declarada_sin_el_id_deja_el_embebido(self):
        self.assertEqual(self.color(tvg_id3(), escena=[("P1", fila((9, 9, 9), cid=0x99))]), hexa(EMBEBIDO))

    def test_la_primera_paleta_gana_y_la_ultima_no(self):
        escena = [("P1", fila((10, 20, 30))), ("P2", fila((40, 50, 60))), ("P3", fila((70, 80, 90)))]
        self.assertEqual(self.color(tvg_id3(), escena=escena), hexa((10, 20, 30)))
        self.assertEqual(self.color(tvg_id3(), escena=escena[::-1]), hexa((70, 80, 90)))

    def test_cambiar_la_fila_del_id_3_no_toca_a_los_demas_ids(self):
        """PL02-02: solo cambian los rellenos del id 3."""
        otro = 0x0D00000000000051
        co, _ = w.forma(w.rectangulo(0, 0, 100, 100), relleno=otro)
        co3, _ = w.forma(w.rectangulo(-500, -300, -100, 300), relleno=ID3)
        tvg = w.escribir({"paleta": [{"id": ID3, "rgba": EMBEBIDO, "nombre": "l"}, {"id": otro, "rgba": (7, 8, 9, 255), "nombre": "o"}],
                          "artes": {"colour": co3 + co}})
        for rgb in ((255, 0, 0), (0, 0, 255)):
            colores = sorted(self.pinturas(self.hornea(tvg, escena=[("P1", fila(rgb))]), "fill"))
            self.assertEqual(colores, sorted([hexa(rgb + (255,)), "#070809"]))


class TestRespaldoNegro(BasePL02):
    """Sin ninguna paleta que traiga el id 3 (ni la declarada ni la copia del .tvg) queda el negro opaco por omision (TVG-v1 §4): el lapiz sin paleta."""

    def test_sin_paleta_alguna_el_relleno_con_id_3_es_negro_opaco(self):
        self.assertEqual(self.color(tvg_id3(embebido=False)), "#000000")

    def test_sin_paleta_alguna_el_trazo_con_id_3_es_negro_opaco(self):
        self.assertEqual(self.color(tvg_id3(embebido=False, como="trazo"), clave="stroke"), "#000000")


class TestAvisosPL02(BasePL02):
    """Lo que la entrega declara sin medir se avisa (nunca se calla)."""

    def test_una_paleta_de_elemento_con_el_id_3_avisa(self):
        self.assertEqual(self.color(tvg_id3(), elemento=[("PE", fila((1, 2, 3)))]), "#010203")
        (a,) = self.pl02()
        self.assertIn("paleta de elemento", a)

    def test_el_id_3_como_trazo_avisa_y_se_resuelve_por_paleta(self):
        self.assertEqual(self.color(tvg_id3(como="trazo"), escena=[("P1", fila((1, 2, 3)))], clave="stroke"), "#010203")
        (a,) = self.pl02()
        self.assertIn("trazo", a)

    def test_un_alfa_distinto_de_255_avisa(self):
        self.assertEqual(self.color(tvg_id3(), escena=[("P1", fila((1, 2, 3, 128)))]), "#01020380")
        (a,) = self.pl02()
        self.assertIn("alfa 128", a)

    def test_un_dibujo_sin_el_id_3_no_avisa_aunque_la_paleta_de_elemento_lo_traiga(self):
        co, _ = w.forma(w.rectangulo(0, 0, 100, 100), relleno=0x0D00000000000051)
        tvg = w.escribir({"paleta": [{"id": 0x0D00000000000051, "rgba": (7, 8, 9, 255), "nombre": "o"}], "artes": {"colour": co}})
        self.hornea(tvg, elemento=[("PE", fila((1, 2, 3)))])
        self.assertEqual(self.pl02(), [])

    def test_declaradas_dice_que_ids_trae_la_paleta_del_elemento(self):
        carpeta = self.dir / "e"
        (carpeta / "elements" / "Dibujo_A").mkdir(parents=True)
        escribir_paletas(carpeta / "elements" / "Dibujo_A", [("PE", fila((1, 2, 3)))])
        escribir_paletas(carpeta, [("P1", fila((4, 5, 6), cid=0x77))])
        d = D.paletas_declaradas(carpeta, "Dibujo_A")
        self.assertEqual(d.del_elemento, frozenset({"%016x" % ID3}))


if __name__ == "__main__":
    unittest.main()
