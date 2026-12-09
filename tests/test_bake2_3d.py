"""Horneador v2, Paso 3d: degradados lineales y radiales (GR01-GR04) y residuales del `.tvg` (GR05, GR07).

Fixtures 100 % sinteticos. `sightread/sintetico/tvg_minimo.py` solo escribe colores solidos: para tener un dibujo con degradado se escribe un `.tvg`
real cuya paleta (TPAL) declara un color de degradado (`TCGC`, cuerpo de un byte: el lector solo mira la etiqueta) y las paradas van en una
`.plt` de la escena, como en Harmony. Lo que NO se pudo observar (GR05: como guarda Harmony el degradado en el `.tvg`) queda simulado aqui y asi se
declara: las pruebas verifican la traduccion de la estructura que lee `sightread.tvg`, no el contenido de un `.tvg` de Harmony.

Los valores esperados son los de la entrega de Harmony del paso 3d (tabla de media celda de GR03, marcos de GR01, error de GR04) o formulas escritas
aparte del codigo bajo prueba (el modelo analitico de Harmony: `t` en el punto de muestra `centro + o_img`).

    python -m unittest discover -s tests -p "test_bake2_3d.py"      (un Python con numpy y Pillow para las que dibujan)

Las que dibujan necesitan el binario `pegcraft-render` y se saltan sin el.
"""
import json
import math
import struct
import subprocess
import sys
import tempfile
import unittest
from contextlib import contextmanager
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import bake2_util as U  # noqa: E402
from test_bake2_3b import B, COLUMNA, ELEMENTO  # noqa: E402

import tvg_minimo as w  # noqa: E402

from pegcraft import config  # noqa: E402
from pegcraft.bake2 import afin, degradados as D, formas as FO, hornear  # noqa: E402
from sightread.tvg import decodificar  # noqa: E402

ID_G = 0x0D00000000000021
ID_S = 0x0D00000000000022
HEX_G = "%016x" % ID_G
CAB_PLT = "ToonBoomAnimationInc PaletteFile 2"
CAB_LISTA = "ToonBoomAnimationInc PaletteList 1"
LINEAL = [(0.0, (0, 0, 0, 255)), (100.0, (255, 255, 255, 255))]


# ---------------------------------------------------------------------------------------------------- fixtures
def _tpal_con_tipos(paleta):
    """TPAL como la de `tvg_minimo` pero con entradas `tipo: degradado` (TCGC) o `tipo: textura` (TCTC) cuando se piden."""
    out = struct.pack("<I", len(paleta))
    for c in paleta:
        nom, pal = c["nombre"].encode("utf-16-le"), c.get("paleta", "Paleta").encode("utf-16-le")
        tipo = c.get("tipo")
        if tipo == "degradado":
            out += b"\x79\x00" + struct.pack("<I", 1) + w._reg(b"TCGC", b"\x00")
        elif tipo == "textura":
            out += b"\x7c\x00" + w._reg(b"TCTC", b"\x00")
        else:
            out += b"\x79\x00\x00\x00\x00\x00" + w._reg(b"TCSC", bytes(c["rgba"]))
        out += w._reg(b"TCID", struct.pack("<I", len(nom) // 2) + nom + struct.pack("<Q", c["id"]) + struct.pack("<I", len(pal) // 2) + pal)
    return out


@contextmanager
def _escritor(matriz=None):
    """`tvg_minimo` con paleta de degradados y, opcionalmente, la matriz `matriz` (6 doubles) en el TGCO del degradado."""
    tpal, tgco = w._tpal, w._tgco
    w._tpal = _tpal_con_tipos
    if matriz is not None:
        def _tgco(cid):
            m = matriz if cid == ID_G else (1, 0, 0, 1, 0, 0)
            return b"\x01" + struct.pack("<6d", *m) + struct.pack("<Q", cid) + b"\x00" + b"\xff" * 8
        w._tgco = _tgco
    try:
        yield
    finally:
        w._tpal, w._tgco = tpal, tgco


def tvg(contornos, tipo="degradado", extra_paleta=(), lineas=(), matriz=None):
    """Bytes de un `.tvg` con `contornos` rellenos con el color ID_G (de `tipo`), `lineas` (contornos con lapiz solido) y `extra_paleta`."""
    paleta = [{"id": ID_G, "rgba": (0, 0, 0, 255), "nombre": "degradado", "tipo": tipo},
              {"id": ID_S, "rgba": (20, 30, 40, 255), "nombre": "tinta"}, *extra_paleta]
    color, linea = [], []
    for c in contornos:
        co, _ = w.forma(c, relleno=ID_G)
        color += co
    for c in lineas:
        _, li = w.forma(c, linea=ID_S, grosor=5.0)
        linea += li
    arte = {"colour": color}
    if linea:
        arte["line"] = linea
    with _escritor(matriz):
        return w.escribir({"paleta": paleta, "artes": arte})


def fila(tipo, paradas, cid=HEX_G):
    """Fila `Gradient` como la devuelve `sightread.plt` (`extra` = Linear | Radial, posiciones de 0 a 100)."""
    return {"tipo": "Gradient", "id": cid, "nombre": "g", "rgba": None, "extra": tipo, "paradas": paradas}


def formas_de(datos, filas):
    por_arte, avisos = FO.cargar_por_arte(datos, "T", filas)
    return [f for fs in por_arte.values() for f in fs], avisos


def plt_texto(tipo, paradas, cid=HEX_G):
    fs = []
    for i, (pos, (r, g, b, a)) in enumerate(paradas):
        fs.append(("{" if i == 0 else " ") + "%11.1f %3d %3d %3d %3d" % (pos, r, g, b, a) + (" }" if i == len(paradas) - 1 else ","))
    return "\n".join([CAB_PLT, "Gradient g                          0x%s %s " % (cid, tipo), *fs]) + "\n"


# ---------------------------------------------------------------------------------------------------- GR01: el marco
class TestMarco(unittest.TestCase):
    def test_gr01_lineal_marco_caja_t_de_izquierda_a_derecha(self):
        # GRF01: rectangulo -500..500 x -300..300; marco (ox, oy, xx, yy) = (x0, centro y, w, w)
        d = tvg([w.rectangulo(-500, -300, 500, 300)])
        (f,), av = formas_de(d, {HEX_G: fila("Linear", LINEAL)})
        self.assertEqual(f["transform"], [1000.0, 0.0, 0.0, 1000.0, -500.0, 0.0])
        self.assertEqual(f["fill"]["paint"]["type"], "linear")
        p = f["fill"]["paint"]
        self.assertEqual((p["x1"], p["y1"], p["x2"], p["y2"]), (0.0, 0.0, 1.0, 0.0))
        # en el sistema local el rectangulo es [0, 1] x [-0,3, 0,3]
        pts = [tuple(float(v) for v in par) for par in zip(*[iter(f["geometry"]["path"].replace("M", "").replace("L", "").replace("Z", "").split())] * 2)]
        self.assertAlmostEqual(min(p_[0] for p_ in pts), 0.0, places=6)
        self.assertAlmostEqual(max(p_[0] for p_ in pts), 1.0, places=6)
        self.assertAlmostEqual(min(p_[1] for p_ in pts), -0.3, places=6)
        self.assertAlmostEqual(max(p_[1] for p_ in pts), 0.3, places=6)
        self.assertEqual(av, [])

    def test_gr01_radial_elipse_inscrita_en_la_caja(self):
        # GRF09/GRF10: centro = centro de la caja, semiejes w/2 y h/2; caja descentrada
        d = tvg([w.rectangulo(-200, 100, 800, 700)])
        (f,), _ = formas_de(d, {HEX_G: fila("Radial", LINEAL)})
        self.assertEqual(f["transform"], [500.0, 0.0, 0.0, 300.0, 300.0, 400.0])
        p = f["fill"]["paint"]
        self.assertEqual((p["type"], p["cx"], p["cy"], p["r"]), ("radial", 0.0, 0.0, 1.0))

    def test_gr01_la_caja_incluye_los_puntos_de_control_bezier(self):
        # como GRF19: el arco tiene los controles a y = 500 y su punto mas alto real en y = 425 (los extremos, a 200): la caja llega a 500 (oy = 250, yy = 250)
        puntos = [(0, 0), (1000, 0), (1000, 200), (900, 500), (100, 500), (0, 200), (0, 0)]       # antihorario; el arco es la tercera arista
        anclas = [True, True, True, False, False, True, True]
        d = tvg([(puntos, anclas)])
        (f,), _ = formas_de(d, {HEX_G: fila("Radial", LINEAL)})
        self.assertEqual(f["transform"], [500.0, 0.0, 0.0, 250.0, 500.0, 250.0])

    def test_gr01_triangulo_es_el_rectangulo_circunscrito(self):
        # GRF18
        d = tvg([([(-500, -300), (1000, -300), (250, 600), (-500, -300)], None)])
        (f,), _ = formas_de(d, {HEX_G: fila("Linear", LINEAL)})
        self.assertEqual(f["transform"][4], -500.0)
        self.assertEqual(f["transform"][0], 1500.0)
        self.assertEqual(f["transform"][5], 150.0)            # oy = (y0 + y1) / 2

    def test_gr01_caja_degenerada_se_omite_con_aviso(self):
        stops = [{"offset": 0.0, "color": "#000000"}]
        for tipo, d in (("linear", "M 5 0 L 5 100 Z"), ("radial", "M 0 7 L 100 7 Z")):
            av: list = []
            self.assertIsNone(D.forma_degradada(d, "nonzero", tipo, stops, "T", av))
            self.assertTrue(any("GR01" in a and "degenerada" in a for a in av), av)
        self.assertIsNotNone(D.forma_degradada("M 0 7 L 100 7 L 100 9 Z", "nonzero", "linear", stops, "T", []))   # lineal solo necesita ancho

    def test_gr01_cada_capa_con_su_degradado_tiene_su_marco(self):
        d = tvg([w.rectangulo(0, 0, 100, 100), w.rectangulo(200, 0, 600, 100)])           # dos capas: dos rellenos
        fs, av = formas_de(d, {HEX_G: fila("Linear", LINEAL)})
        self.assertEqual([f["transform"][:1] + f["transform"][4:5] for f in fs], [[100.0, 0.0], [400.0, 200.0]])
        self.assertEqual(av, [])

    def test_gr01_un_degradado_en_varios_contornos_de_una_capa_avisa(self):
        a, b = w.rectangulo(0, 0, 100, 100), w.rectangulo(200, 0, 300, 100)
        trazo = lambda c: {"puntos": c[0], "anclas": c[1], "der": ID_G, "invisible": True}      # noqa: E731
        with _escritor():
            d = w.escribir({"paleta": [{"id": ID_G, "rgba": (0, 0, 0, 255), "nombre": "g", "tipo": "degradado"}], "artes": {"colour": [[trazo(a), trazo(b)]]}})
        fs, av = formas_de(d, {HEX_G: fila("Linear", LINEAL)})
        self.assertEqual(len(fs), 1)
        self.assertEqual(fs[0]["transform"][0], 300.0)                                    # la caja del conjunto
        self.assertTrue(any("GR01" in a and "varios contornos" in a for a in av), av)

    def test_la_forma_conserva_su_lugar_entre_solidas_y_el_centinela_no_colisiona(self):
        # un solido ya usa el color que se tomaria de centinela: se salta al siguiente
        d = tvg([w.rectangulo(-50, -50, 50, 50)], extra_paleta=[{"id": 0x0D00000000000023, "rgba": (0, 0, 1, 255), "nombre": "casi negro"}])
        m = decodificar(d)
        _, claves = FO._centinelas(m)
        self.assertEqual(list(claves), ["#000002"])
        self.assertEqual(claves["#000002"], ("degradado", HEX_G))
        self.assertEqual(m["paleta"][HEX_G]["rgba"], None)           # el modelo original no se toca


# ---------------------------------------------------------------------------------------------------- GR02: paradas
class TestParadas(unittest.TestCase):
    def conv(self, paradas, tipo="Linear"):
        av: list = []
        r = D.paradas_de_fila(fila(tipo, paradas), "T", av)
        return r, av

    def test_gr02_rgba_tal_cual_y_posiciones_de_0_a_100_a_0_1(self):
        # un color de parada con alfa 0 CUENTA (no se premultiplica ni se sustituye)
        (tipo, stops), av = self.conv([(0.0, (255, 0, 0, 0)), (50.0, (0, 255, 0, 128)), (100.0, (0, 0, 255, 255))])
        self.assertEqual(tipo, "linear")
        self.assertEqual([(s["offset"], s["color"]) for s in stops], [(0.0, "#ff000000"), (0.5, "#00ff0080"), (1.0, "#0000ffff")])
        self.assertEqual(av, [])

    def test_gr02_corte_duro_dos_paradas_en_la_misma_posicion(self):
        (_, stops), _ = self.conv([(0.0, (255, 0, 0, 255)), (50.0, (255, 0, 0, 255)), (50.0, (0, 0, 255, 255)), (100.0, (0, 0, 255, 255))])
        self.assertEqual([s["offset"] for s in stops], [0.0, 0.5, 0.5, 1.0])

    def test_gr02_mas_de_8_paradas_se_cortan_con_aviso(self):
        paradas = [(i * 100.0 / 11, (i * 20, 0, 0, 255)) for i in range(12)]
        (_, stops), av = self.conv(paradas)
        self.assertEqual(len(stops), 8)
        self.assertEqual(stops[-1]["color"], "#8c0000ff")                # la 8.a, no la 12.a
        self.assertTrue(any("GR02" in a and "12 paradas" in a and "4 ultimas" in a for a in av), av)

    def test_gr02_exactamente_8_no_avisa(self):
        _, av = self.conv([(i * 100.0 / 7, (i, i, i, 255)) for i in range(8)])
        self.assertEqual(av, [])

    def test_gr02_paradas_desordenadas_se_ordenan_con_aviso(self):
        (_, stops), av = self.conv([(100.0, (255, 255, 255, 255)), (0.0, (0, 0, 0, 255))])
        self.assertEqual([s["offset"] for s in stops], [0.0, 1.0])
        self.assertTrue(any("ordenadas" in a for a in av), av)

    def test_gr02_tipo_desconocido_o_sin_paradas_se_omite_con_aviso(self):
        for f in (fila("Conical", LINEAL), fila("Linear", [])):
            av: list = []
            self.assertIsNone(D.paradas_de_fila(f, "T", av))
            self.assertEqual(len(av), 1)

    def test_gr02_sin_paradas_en_ninguna_paleta_se_omite_con_aviso(self):
        d = tvg([w.rectangulo(0, 0, 100, 100)])
        fs, av = formas_de(d, {})
        self.assertEqual(fs, [])
        self.assertTrue(any(HEX_G in a and "sin paradas" in a for a in av), av)

    def test_gr02_el_contrato_interpola_sin_premultiplicar_no_se_convierte_el_color(self):
        # la forma lleva el color tal cual; la interpolacion es del contrato (scene-ir.md §3.2)
        d = tvg([w.rectangulo(0, 0, 100, 100)])
        (f,), _ = formas_de(d, {HEX_G: fila("Linear", [(0.0, (255, 0, 0, 0)), (100.0, (0, 0, 255, 255))])})
        self.assertEqual([s["color"] for s in f["fill"]["paint"]["stops"]], ["#ff000000", "#0000ffff"])


# ---------------------------------------------------------------------------------------------------- GR03: media celda
def px_peg(giro, sx=1.0, sy=1.0, k=0.1):
    """Matriz dibujo -> lienzo (y hacia abajo) de la convencion del PEG de GR04: `diag(k, -k) . R(giro) . diag(sx, sy)`."""
    return afin.mul(afin.escala(k, -k), afin.mul(afin.giro(giro), afin.escala(sx, sy)))


def o_img_de_la_regla(giro, sx, sy):
    """GR03: `o_up = R(giro) . diag(signo sx, signo sy) . (-0,5; -0,5)`; `o_img = (o_up.x, -o_up.y)`."""
    t = math.radians(giro)
    ex, ey = -math.copysign(0.5, sx), -math.copysign(0.5, sy)
    up = (math.cos(t) * ex - math.sin(t) * ey, math.sin(t) * ex + math.cos(t) * ey)
    return up[0], -up[1]


class TestMediaCelda(unittest.TestCase):
    def test_gr03_tabla_medida_de_cada_caso(self):
        # `q - centro` (lienzo, y abajo) de regla_GR03.md: sin giro (i, j+1); giro 90: (i+1, j+1); 160: (i+1,14; j+0,20);
        # espejo en x: (i+1, j+1); en y: (i, j); ambos: (i+1, j)
        casos = [((0, 1, 1), (-0.5, 0.5)), ((90, 1, 1), (0.5, 0.5)), ((160, 1, 1), (0.64, -0.30)),
                 ((0, -1, 1), (0.5, 0.5)), ((0, 1, -1), (-0.5, -0.5)), ((0, -1, -1), (0.5, -0.5))]
        for (giro, sx, sy), esperado in casos:
            o, _ = D.media_celda(px_peg(giro, sx, sy))
            self.assertAlmostEqual(o[0], esperado[0], delta=0.01, msg=f"giro {giro} sx {sx} sy {sy}")
            self.assertAlmostEqual(o[1], esperado[1], delta=0.01, msg=f"giro {giro} sx {sx} sy {sy}")

    def test_gr03_la_magnitud_de_la_escala_no_interviene(self):
        for giro, sx, sy in [(0, 1, 1), (30, 1.4, 0.6), (160, 0.7, 0.7), (-70, 1.0, 0.5), (30, -1, 1), (20, -2.5, -0.3)]:
            o, _ = D.media_celda(px_peg(giro, sx, sy))
            e = o_img_de_la_regla(giro, sx, sy)
            self.assertAlmostEqual(o[0], e[0], places=9, msg=f"{giro} {sx} {sy}")
            self.assertAlmostEqual(o[1], e[1], places=9, msg=f"{giro} {sx} {sy}")

    def forma_lineal(self, xx=1000.0, yy=1000.0, ox=-500.0, oy=0.0):
        return {"type": "shape", "transform": [xx, 0.0, 0.0, yy, ox, oy], "geometry": {"path": "M 0 0 L 1 0 L 1 1 Z"},
                "fill": {"paint": {"type": "linear", "x1": 0.0, "y1": 0.0, "x2": 1.0, "y2": 0.0, "stops": [{"offset": 0.0, "color": "#000000"}]}, "rule": "nonzero"}}

    def test_gr03_sin_giro_corre_el_degradado_media_celda_a_la_derecha_y_arriba(self):
        # GRF01: px = escala k con y invertida: delta_local = (0,5 / (k xx), 0,5 / (k yy)) en el marco del dibujo (y hacia arriba)
        k = 0.4323
        f = D.con_media_celda(self.forma_lineal(), px_peg(0, k=k), [])
        p = f["fill"]["paint"]
        self.assertAlmostEqual(p["x1"], 0.5 / (k * 1000.0), places=9)
        self.assertAlmostEqual(p["y1"], 0.5 / (k * 1000.0), places=9)
        self.assertAlmostEqual(p["x2"] - p["x1"], 1.0, places=12)
        self.assertEqual(p["y2"], p["y1"])

    def test_gr03_la_original_no_se_toca_y_la_geometria_tampoco(self):
        orig = self.forma_lineal()
        copia = json.loads(json.dumps(orig))
        f = D.con_media_celda(orig, px_peg(30, 1.4, 0.6), [])
        self.assertEqual(orig, copia)
        self.assertIsNot(f, orig)
        self.assertEqual(f["geometry"], orig["geometry"])
        self.assertEqual(f["transform"], orig["transform"])

    def test_gr03_radial_mueve_el_centro(self):
        radial = {"type": "shape", "transform": [500.0, 0.0, 0.0, 300.0, 0.0, 0.0], "geometry": {"path": "M 0 0 L 1 0 L 1 1 Z"},
                  "fill": {"paint": {"type": "radial", "cx": 0.0, "cy": 0.0, "r": 1.0, "stops": [{"offset": 0.0, "color": "#000000"}]}, "rule": "nonzero"}}
        k = 0.4323
        p = D.con_media_celda(radial, px_peg(0, k=k), [])["fill"]["paint"]
        self.assertAlmostEqual(p["cx"], 0.5 / (k * 500.0), places=9)     # GRF12: 0,002313 con k = 0,4323
        self.assertAlmostEqual(p["cy"], 0.5 / (k * 300.0), places=9)
        self.assertEqual(p["r"], 1.0)

    def test_gr03_cuadra_con_el_delta_local_de_las_fixtures_de_harmony(self):
        # GRF12 (meta): delta_local = (0,002313, -0,003846) en el sistema de la fixture, que tiene y hacia abajo: mismo modulo, y de signo contrario
        k = 216.164705882 / 500.0
        radial = {"type": "shape", "transform": [500.0, 0.0, 0.0, 300.0, 0.0, 0.0], "geometry": {"path": "M 0 0 L 1 0 L 1 1 Z"},
                  "fill": {"paint": {"type": "radial", "cx": 0.0, "cy": 0.0, "r": 1.0, "stops": [{"offset": 0.0, "color": "#000000"}]}, "rule": "nonzero"}}
        p = D.con_media_celda(radial, px_peg(0, k=k), [])["fill"]["paint"]
        self.assertAlmostEqual(p["cx"], 0.002313, places=6)
        self.assertAlmostEqual(abs(p["cy"]), 0.003846, delta=3e-5)       # la fixture usa 130,0098 / 300 = 0,4333 para y

    def test_gr03_forma_sin_degradado_pasa_igual(self):
        solida = {"type": "shape", "geometry": {"path": "M 0 0 L 1 0 L 1 1 Z"}, "fill": {"paint": {"type": "solid", "color": "#ff0000"}}}
        self.assertIs(D.con_media_celda(solida, px_peg(30), []), solida)

    def test_gr04_ejes_sesgados_avisan(self):
        av: list = []
        px = afin.mul(afin.escala(0.1, -0.1), afin.sesgo(20))
        D.con_media_celda(self.forma_lineal(), px, av, "R")
        self.assertTrue(any("GR04" in a and "sesgo" in a for a in av), av)
        av2: list = []
        D.con_media_celda(self.forma_lineal(), px_peg(30, 1.4, 0.6), av2, "R")
        self.assertEqual(av2, [])


# ---------------------------------------------------------------------------------------------------- GR05 y GR07: avisos
class TestResiduales(unittest.TestCase):
    def test_gr05b_la_matriz_propia_ya_no_avisa_y_reemplaza_al_marco_por_omision(self):
        # GR05b (paso 5b): el TGCO manda sobre la caja; el detalle de la regla se prueba en test_bake2_5b.py
        base = tvg([w.rectangulo(-500, -300, 500, 300)])
        propia = tvg([w.rectangulo(-500, -300, 500, 300)], matriz=(0.8, 0.2, -0.2, 0.8, 5.0, 7.0))
        fil = {HEX_G: fila("Linear", LINEAL)}
        (f0,), av0 = formas_de(base, fil)
        (f1,), av1 = formas_de(propia, fil)
        self.assertEqual(av0, [])
        self.assertEqual([a for a in av1 if "GR05" in a], [])
        self.assertEqual(f1["transform"], [0.8, 0.2, -0.2, 0.8, 5.0, 7.0])
        self.assertNotEqual(f1, f0)

    def test_gr05_trazo_con_degradado_se_omite_con_aviso(self):
        puntos = w.rectangulo(0, 0, 100, 100)
        paleta = [{"id": ID_G, "rgba": (0, 0, 0, 255), "nombre": "g", "tipo": "degradado"}]
        _, lin = w.forma(puntos, linea=ID_G, grosor=5.0)
        with _escritor():
            d = w.escribir({"paleta": paleta, "artes": {"line": lin}})
        fs, av = formas_de(d, {HEX_G: fila("Linear", LINEAL)})
        self.assertEqual(fs, [])
        self.assertTrue(any("GR05" in a and "trazo" in a for a in av), av)

    def test_gr07_textura_se_cuenta_y_no_se_dibuja(self):
        d = tvg([w.rectangulo(0, 0, 100, 100), w.rectangulo(200, 0, 300, 100)], tipo="textura")
        fs, av = formas_de(d, {})
        self.assertEqual(fs, [])
        self.assertEqual([a for a in av if "GR07" in a], ["GR07: dibujo T: 2 forma(s) con relleno de textura sin dibujar (la imagen no se decodifica)"])

    def test_gr07_texto_y_perfiles_de_29_b_salen_con_cuenta(self):
        d = tvg([w.rectangulo(0, 0, 100, 100)], tipo="solido")
        m = decodificar(d)
        m["avisos"] = ["capa de texto (TGND) omitida"] * 3 + ["tGTB con forma alternativa (29 B)"] * 5 + ["paleta D1 ilegible (texturas)"]
        _, av = FO.por_arte_del_modelo(m, "T", {})
        self.assertIn("TX01: dibujo T: 3 capa(s) de texto (TGND)", av)                   # `hornear` los junta en un solo aviso por escena (test_bake2_5b.py)
        self.assertIn("GR07: dibujo T: 5 perfil(es) de grosor tGTB de 29 B sin interpretar (se usa el ancho constante del lapiz)", av)
        self.assertIn("dibujo T: paleta D1 ilegible (texturas)", av)                       # el resto pasa igual
        self.assertEqual(sum("de texto (TGND)" in a for a in av), 1)


# ---------------------------------------------------------------------------------------------------- la escena completa
RES = (1920, 1080)


class Escena(unittest.TestCase):
    def setUp(self):
        self._t = tempfile.TemporaryDirectory()
        self.dir = Path(self._t.name)
        self.addCleanup(self._t.cleanup)
        self._n = 0

    def hornea(self, datos_tvg, plt=None, **peg):
        """Escena con un READ (escala 0,3) que dibuja `datos_tvg`, opcionalmente bajo un PEG `P`. Devuelve `Horneado`."""
        self._n += 1
        b = B()
        if peg:
            b.peg("P", **peg)
        b.read("R", peg="P" if peg else None)
        b.salida("R")
        carpeta = self.dir / ("e%d" % self._n)
        ruta = U.escribir_escena(carpeta, b.spec(), RES, con_dibujo=False)
        d = carpeta / "elements" / "Dibujo_A"
        d.mkdir(parents=True, exist_ok=True)
        (d / "Dibujo_A-1.tvg").write_bytes(datos_tvg)
        if plt is not None:
            (carpeta / "palette-library").mkdir()
            (carpeta / "palette-library" / "Paleta.plt").write_text(plt, encoding="utf-8")
            (carpeta / "PALETTE_LIST").write_text(CAB_LISTA + '\npalette-library/Paleta LINK "x"\n', encoding="utf-8")
        h = hornear(ruta, 1, fondo="transparente")
        self.avisos = h.avisos
        return h

    @staticmethod
    def grupos_read(ir):
        """Los grupos de los READ (`id` = `Top/<nombre>`), a cualquier profundidad."""
        out = []

        def rec(lista):
            for n in lista:
                if n["type"] == "group":
                    if str(n.get("id", "")).startswith("Top/R"):
                        out.append(n)
                    rec(n.get("children", []))
        rec(ir["layers"])
        return out

    def grupo(self, ir):
        gs = self.grupos_read(ir)
        assert gs, ir
        return gs[0]

    def test_la_escena_con_un_degradado_lo_emite_con_marco_paradas_y_media_celda(self):
        h = self.hornea(tvg([w.rectangulo(-500, -300, 500, 300)]), plt_texto("Linear", LINEAL))
        g = self.grupo(h.scene_ir)
        (forma,) = g["children"]
        self.assertEqual(forma["transform"], [1000.0, 0.0, 0.0, 1000.0, -500.0, 0.0])
        p = forma["fill"]["paint"]
        self.assertEqual([s["color"] for s in p["stops"]], ["#000000ff", "#ffffffff"])
        # la media celda corre el degradado hacia (+x, +y) del dibujo: nunca queda en el canonico exacto
        self.assertGreater(p["x1"], 0.0)
        self.assertGreater(p["y1"], 0.0)
        self.assertFalse([a for a in h.avisos if "degrad" in a.lower() and "omite" in a], h.avisos)

    def test_la_cache_de_formas_no_arrastra_la_media_celda_entre_dos_fotogramas_ni_dos_READ(self):
        # dos READ del mismo dibujo con escalas distintas: cada uno su delta, y el cache intacto
        self._n += 1
        b = B()
        b.read("R1", **{"scale/x": 0.3, "scale/y": 0.3})
        b.read("R2", **{"scale/x": 0.15, "scale/y": 0.15, "offset/x": 3.0})
        b.salida("R1", "R2")
        carpeta = self.dir / "dos"
        ruta = U.escribir_escena(carpeta, b.spec(), RES, con_dibujo=False)
        d = carpeta / "elements" / "Dibujo_A"
        d.mkdir(parents=True)
        (d / "Dibujo_A-1.tvg").write_bytes(tvg([w.rectangulo(-500, -300, 500, 300)]))
        (carpeta / "palette-library").mkdir()
        (carpeta / "palette-library" / "Paleta.plt").write_text(plt_texto("Linear", LINEAL), encoding="utf-8")
        (carpeta / "PALETTE_LIST").write_text(CAB_LISTA + '\npalette-library/Paleta LINK "x"\n', encoding="utf-8")
        gs = self.grupos_read(hornear(ruta, 1, fondo="transparente").scene_ir)
        self.assertEqual(len(gs), 2)
        x1 = sorted(g["children"][0]["fill"]["paint"]["x1"] for g in gs)
        self.assertGreater(x1[0], 0.0)
        self.assertAlmostEqual(x1[1] / x1[0], 2.0, places=3)             # la mitad de escala: el doble de delta local (la misma media celda en px)

    def test_sin_paleta_el_degradado_se_omite_con_aviso_y_el_resto_se_dibuja(self):
        h = self.hornea(tvg([w.rectangulo(-500, -300, 500, 300)], lineas=[w.rectangulo(-500, -300, 500, 300)]))
        g = self.grupo(h.scene_ir)
        self.assertEqual([c["fill"]["paint"]["type"] if "fill" in c else "trazo" for c in g["children"]], ["trazo"])
        self.assertTrue(any(HEX_G in a and "sin paradas" in a for a in h.avisos), h.avisos)

    def test_gr07_los_avisos_llegan_a_horneado(self):
        h = self.hornea(tvg([w.rectangulo(-500, -300, 500, 300)], tipo="textura"))
        self.assertTrue(any(a.startswith("GR07: dibujo ") and "textura" in a for a in h.avisos), h.avisos)

    def test_escena_solida_no_cambia(self):
        # un dibujo sin degradados no pasa por nada nuevo: el resultado es el de siempre (nodos sin `transform`, paint solido)
        h = self.hornea(w.escribir(U.dibujo_rectangulo()))
        g = self.grupo(h.scene_ir)
        for c in g["children"]:
            self.assertNotIn("transform", c)
            self.assertEqual(c["stroke"]["paint"]["type"], "solid")


# ---------------------------------------------------------------------------------------------------- GR01-GR04 contra el modelo de Harmony, de punta a punta
class TestRender(Escena):
    """Hornea, rasteriza con `pegcraft-render` y compara con el modelo analitico de Harmony (GR01-GR04): el parametro `t` se evalua en el punto de
    muestra `centro + o_img` (GR03) del marco de GR01, con `o_img` de la formula de `regla_GR03.md` (independiente del codigo bajo prueba)."""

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

    def espera_t(self, ir, giro, sx, sy, caja, tipo):
        """Matriz `t` (alto, ancho) del modelo de Harmony y mascara del interior (a >= 3 px del borde) para el dibujo `caja` = (x0, y0, x1, y1)."""
        import numpy as np
        g = self.grupo(ir)
        a, b, c, d, e, f = g["transform"]
        det = a * d - b * c
        W, H = RES
        ys, xs = np.mgrid[0:H, 0:W]
        o = o_img_de_la_regla(giro, sx, sy)
        qx, qy = xs + 0.5 + o[0] - e, ys + 0.5 + o[1] - f
        u, v = (d * qx - c * qy) / det, (-b * qx + a * qy) / det
        x0, y0, x1, y1 = caja
        if tipo == "linear":
            t = (u - x0) / (x1 - x0)
        else:
            t = np.hypot((u - (x0 + x1) / 2) / ((x1 - x0) / 2), (v - (y0 + y1) / 2) / ((y1 - y0) / 2))
        # interior: el centro del pixel dentro de la caja con 3 px de margen (en unidades del dibujo)
        cx, cy = xs + 0.5 - e, ys + 0.5 - f
        uc, vc = (d * cx - c * cy) / det, (-b * cx + a * cy) / det
        m3 = 3.0 / math.sqrt(abs(det))
        dentro = (uc > x0 + m3) & (uc < x1 - m3) & (vc > y0 + m3) & (vc < y1 - m3)
        return t, dentro

    def comprueba(self, tipo, caja, paradas, esperado, giro=0.0, sx=1.0, sy=1.0, tol=2.0):
        peg = {}
        if giro:
            peg["rotation/anglez"] = giro
        if sx != 1.0:
            peg["scale/x"] = sx
        if sy != 1.0:
            peg["scale/y"] = sy
        x0, y0, x1, y1 = caja
        h = self.hornea(tvg([w.rectangulo(x0, y0, x1, y1)]), plt_texto("Linear" if tipo == "linear" else "Radial", paradas), **peg)
        img = self.rinde(h)
        t, dentro = self.espera_t(h.scene_ir, giro, sx, sy, caja, tipo)
        self.assertGreater(int(dentro.sum()), 1000, "interior demasiado chico: la prueba no mide nada")
        exp = esperado(t)
        err = abs(img[..., :3] - exp[..., :3])[dentro].max()
        err_a = abs(img[..., 3] - exp[..., 3])[dentro].max()
        self.assertLessEqual(err, tol, f"error de color {err}")
        self.assertLessEqual(err_a, tol, f"error de alfa {err_a}")
        return err

    @staticmethod
    def gris(t):
        import numpy as np
        g = np.clip(t, 0.0, 1.0) * 255.0
        return np.stack([g, g, g, np.full_like(g, 255.0)], -1)

    def test_gr01_gr03_lineal_negro_a_blanco_en_la_caja_con_media_celda(self):
        # rectangulo angosto: pendiente fuerte, donde omitir la media celda pasa de la tolerancia
        self.comprueba("linear", (-350, -400, 350, 400), LINEAL, self.gris)

    def test_gr01_gr03_radial_elipse_oblicua(self):
        self.comprueba("radial", (-450, -300, 350, 450), LINEAL, self.gris)

    def test_gr04_el_degradado_sigue_al_giro_la_escala_y_el_espejo(self):
        for giro, sx, sy in [(30.0, 1.0, 1.0), (0.0, 1.4, 0.6), (160.0, 0.7, 0.7), (30.0, -1.0, 1.0), (0.0, -1.0, -1.0)]:
            with self.subTest(giro=giro, sx=sx, sy=sy):
                self.comprueba("linear", (-350, -400, 350, 400), LINEAL, self.gris, giro, sx, sy)
                self.comprueba("radial", (-450, -300, 350, 450), LINEAL, self.gris, giro, sx, sy)

    def test_gr02_alfa_sin_premultiplicar_en_el_render(self):
        # rojo opaco -> rojo alfa 0: el alfa baja linealmente y el color recto no cambia
        import numpy as np
        paradas = [(0.0, (255, 0, 0, 255)), (100.0, (255, 0, 0, 0))]

        def esperado(t):
            a = (1.0 - np.clip(t, 0.0, 1.0)) * 255.0
            return np.stack([np.full_like(a, 255.0), np.zeros_like(a), np.zeros_like(a), a], -1)
        self.comprueba("linear", (-350, -400, 350, 400), paradas, esperado, tol=3.0)

    def test_gr03_sin_la_media_celda_el_error_pasa_de_la_tolerancia(self):
        # control: el mismo caso sin el corrimiento se aparta mas que la tolerancia (la prueba mide algo)
        import numpy as np
        h = self.hornea(tvg([w.rectangulo(-350, -400, 350, 400)]), plt_texto("Linear", LINEAL))
        sin = json.loads(json.dumps(h.scene_ir))
        p = self.grupo(sin)["children"][0]["fill"]["paint"]
        p["x1"], p["y1"], p["x2"], p["y2"] = 0.0, 0.0, 1.0, 0.0
        h.scene_ir = sin
        img = self.rinde(h)
        t, dentro = self.espera_t(sin, 0.0, 1.0, 1.0, (-350, -400, 350, 400), "linear")
        err = abs(img[..., :3] - self.gris(t)[..., :3])[dentro].max()
        self.assertGreater(err, 2.0, f"error {err}: la pendiente no alcanza para ver la media celda")


if __name__ == "__main__":
    unittest.main()
