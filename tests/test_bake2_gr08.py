"""Horneador v2, Paso 5h: GR08, el tipo y las paradas de un relleno cuyo id no es un color solido.

Los casos (`tests/datos/gr08_casos.json`) son los 21 de la entrega de Sala A: cada uno trae las paletas en el orden de `PALETTE_LIST`, el `TCGC` del `.tvg`,
el marco de prueba y 8 muestras con el color que leyo Harmony (tolerancia 1 nivel). Aqui se escribe cada caso en disco (una escena con su `PALETTE_LIST`, su
`palette-library`, un dibujo con un relleno de degradado cuyo `TCGC` y cuyo `TGCO` son los del caso), se resuelve la fila con el mismo codigo que usa el
horneador (`degradados.paletas_declaradas`, `modelo_con_paleta_declarada` y `formas.por_arte_del_modelo`) y se compara el color de la forma resultante, en
cada punto de muestra, con el de Harmony. El color en un punto lo calcula esta prueba aparte del codigo bajo prueba (la regla de la entrega: `(u, v) =
(p - o) M^-1`, `t = u` o `|(u, v)|`, interpolacion por canal sin premultiplicar, *pad*).

    python -m unittest discover -s tests -p "test_bake2_gr08.py"
"""
import json
import math
import struct
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import bake2_util as U  # noqa: E402
from test_bake2_3b import B, Base  # noqa: E402
from test_bake2_3d import CAB_LISTA, CAB_PLT, HEX_G, ID_G  # noqa: E402

import tvg_minimo as w  # noqa: E402

from pegcraft.bake2 import degradados as D, formas as FO, hornear  # noqa: E402
from sightread.tvg import decodificar  # noqa: E402

CASOS = json.loads((Path(__file__).resolve().parent / "datos" / "gr08_casos.json").read_text(encoding="utf-8"))
NOMBRE_TVG = "PaletaDelTvg"                       # el nombre de paleta que el .tvg registra para el id (segundo nombre de su TCID)
CARPETA = "Dibujo_A"


# ---------------------------------------------------------------------------------------------------- el .tvg con TCGC real y la matriz del caso
def tpal_con_tcgc(tcgc):
    """`tpal` de `tvg_minimo` con el id degradado escrito como `TCGC` real (`u32` tipo antes de la etiqueta; cuerpo `u32 n` + `n` x (`f64` posicion, RGBA))."""
    def tpal(paleta):
        out = struct.pack("<I", len(paleta))
        for c in paleta:
            nom, pal = c["nombre"].encode("utf-16-le"), c["paleta"].encode("utf-16-le")
            if c["id"] == ID_G:
                cuerpo = struct.pack("<I", len(tcgc["paradas"])) + b"".join(struct.pack("<d", p / 100.0) + bytes(rgba) for p, *rgba in tcgc["paradas"])
                out += b"\x79\x00" + struct.pack("<I", tcgc["tipo"]) + w._reg(b"TCGC", cuerpo)
            else:
                out += b"\x79\x00\x00\x00\x00\x00" + w._reg(b"TCSC", bytes(c["rgba"]))
            out += w._reg(b"TCID", struct.pack("<I", len(nom) // 2) + nom + struct.pack("<Q", c["id"]) + struct.pack("<I", len(pal) // 2) + pal)
        return out
    return tpal


def tvg_degradado(tcgc, matriz):
    """Un rectangulo enorme relleno con el id ID_G, con el `TCGC` y la matriz `TGCO` dados."""
    co, _ = w.forma(w.rectangulo(-4000, -2500, 4000, 2500), relleno=ID_G)
    paleta = [{"id": ID_G, "rgba": (0, 0, 0, 255), "nombre": "g", "paleta": NOMBRE_TVG}]
    tpal0, tgco0 = w._tpal, w._tgco
    w._tpal = tpal_con_tcgc(tcgc)
    w._tgco = lambda cid: b"\x01" + struct.pack("<6d", *matriz) + struct.pack("<Q", cid) + b"\x00" + b"\xff" * 8
    try:
        return w.escribir({"paleta": paleta, "artes": {"colour": co}})
    finally:
        w._tpal, w._tgco = tpal0, tgco0


# ---------------------------------------------------------------------------------------------------- las paletas del caso en disco
def texto_fila(f):
    if f["clase"] == "Solid":
        return "Solid g 0x%s %d %d %d %d\n" % (HEX_G, *f["rgba"])
    lineas = []
    for i, (pos, r, g, b, a) in enumerate(f["paradas"]):
        lineas.append(("{" if i == 0 else " ") + "%11.1f %3d %3d %3d %3d" % (pos, r, g, b, a) + (" }" if i == len(f["paradas"]) - 1 else ","))
    return "\n".join(["Gradient g                          0x%s %s " % (HEX_G, f["clase"]), *lineas]) + "\n"


def escribir_paletas(carpeta: Path, paletas):
    """`paletas` = lista del caso, en el orden de `PALETTE_LIST`. Escribe `palette-library/*.plt` y los `PALETTE_LIST` de la escena y del elemento."""
    listas = {"escena": [], "elemento": []}
    for i, p in enumerate(paletas):
        base = carpeta if p["donde"] == "escena" else carpeta / "elements" / CARPETA
        nombre = NOMBRE_TVG if p["nombre_igual_al_registrado_en_el_tvg"] else "P%d" % (len(paletas) - i)    # orden alfabetico distinto del de PALETTE_LIST
        (base / "palette-library").mkdir(parents=True, exist_ok=True)
        (base / "palette-library" / (nombre + ".plt")).write_text(CAB_PLT + "\n" + "".join(texto_fila(f) for f in p["filas"]), encoding="utf-8")
        if p["declarada_en_PALETTE_LIST"]:
            listas[p["donde"]].append('palette-library/%s LINK "x"\n' % nombre)
    for donde, filas in listas.items():
        if filas:
            base = carpeta if donde == "escena" else carpeta / "elements" / CARPETA
            (base / "PALETTE_LIST").write_text(CAB_LISTA + "\n" + "".join(filas), encoding="utf-8")


def marco(caso_json):
    m, o = caso_json["marco_de_prueba"]["M"], caso_json["marco_de_prueba"]["o"]
    return (m[0][0], m[0][1], m[1][0], m[1][1], o[0], o[1])


def formas_del_caso(carpeta: Path, caso):
    """El mismo recorrido del horneador: las paletas declaradas de la escena y del elemento, el modelo del dibujo y `por_arte_del_modelo`."""
    carpeta.mkdir(parents=True, exist_ok=True)
    escribir_paletas(carpeta, caso["paletas_en_orden_de_PALETTE_LIST"])
    tcgc = caso["tcgc_del_tvg"]
    datos = tvg_degradado({"tipo": tcgc["tipo"], "paradas": tcgc["paradas"]}, marco(CASOS))
    declaradas = D.paletas_declaradas(carpeta, CARPETA)
    paradas = D.paradas_de_paleta(carpeta, CARPETA)
    por_arte, avisos = FO.por_arte_del_modelo(decodificar(datos), "T", paradas.get, None, declaradas)
    (forma,) = [f for fs in por_arte.values() for f in fs]
    return forma, avisos


# ---------------------------------------------------------------------------------------------------- el color en un punto (formula de la entrega)
def _rgba(hexa):
    h = hexa.lstrip("#")
    return [int(h[i:i + 2], 16) for i in range(0, len(h), 2)] + ([255] if len(h) == 6 else [])


def color_en(forma, X, Y):
    """Color RGBA (flotantes) de `forma` en el punto del dibujo (X, Y), sin usar el horneador: marco inverso, `t`, interpolacion por canal, *pad*."""
    paint = forma["fill"]["paint"]
    if paint["type"] == "solid":
        return [float(v) for v in _rgba(paint["color"])]
    xx, xy, yx, yy, ox, oy = forma["transform"]
    det = xx * yy - xy * yx
    dx, dy = X - ox, Y - oy
    u, v = (dx * yy - dy * yx) / det, (-dx * xy + dy * xx) / det
    if paint["type"] == "linear":
        ex, ey = paint["x2"] - paint["x1"], paint["y2"] - paint["y1"]
        t = ((u - paint["x1"]) * ex + (v - paint["y1"]) * ey) / (ex * ex + ey * ey)
    else:
        t = math.hypot(u - paint["cx"], v - paint["cy"]) / paint["r"]
    paradas = [(s["offset"], _rgba(s["color"])) for s in paint["stops"]]
    if t <= paradas[0][0]:
        return [float(c) for c in paradas[0][1]]
    if t >= paradas[-1][0]:
        return [float(c) for c in paradas[-1][1]]
    for (o0, c0), (o1, c1) in zip(paradas, paradas[1:]):
        if o0 <= t <= o1 and o1 > o0:
            f = (t - o0) / (o1 - o0)
            return [a + (b - a) * f for a, b in zip(c0, c1)]
    raise AssertionError(f"t = {t} fuera de las paradas {paradas}")


def error_de(forma, muestras):
    """Mayor diferencia (niveles de 8 bits) entre el color de la forma y el de Harmony en las muestras; el RGB no cuenta donde Harmony da alfa 0."""
    peor = 0.0
    for m in muestras:
        mio, real = color_en(forma, m["x_unidades"], m["y_unidades"]), m["rgba_harmony"]
        canales = range(4) if real[3] > 0 else (3,)
        peor = max(peor, max(abs(mio[c] - real[c]) for c in canales))
    return peor


class TestCasosGR08(unittest.TestCase):
    """Los 21 casos de la entrega, con su tolerancia."""

    def test_los_21_casos_dan_el_color_de_harmony_en_sus_8_muestras(self):
        self.assertEqual(len(CASOS["casos"]), 21)
        errores = {}
        with tempfile.TemporaryDirectory() as t:
            for caso in CASOS["casos"]:
                forma, _ = formas_del_caso(Path(t) / caso["id"], caso)
                self.assertEqual(len(caso["muestras"]), 8, caso["id"])
                errores[caso["id"]] = error_de(forma, caso["muestras"])
        fuera = {k: round(v, 3) for k, v in errores.items() if v > CASOS["casos"][0]["tolerancia_niveles"]}
        self.assertEqual(fuera, {}, f"casos fuera de tolerancia: {fuera}")
        print(f"\nGR08: error maximo {max(errores.values()):.3f} niveles en {len(errores)} casos")

    def test_cada_caso_se_resuelve_por_su_fuente_esperada(self):
        """Los casos que cambian de fuente cambian de color: la fuente esperada no es un detalle (si no, todos darian lo mismo con el mismo TCGC)."""
        con = {}
        with tempfile.TemporaryDirectory() as t:
            for caso in CASOS["casos"]:
                forma, _ = formas_del_caso(Path(t) / caso["id"], caso)
                con[caso["id"]] = [round(c) for c in color_en(forma, 0.0, 482.54)]
        tcgc = con["GRP02"]                                                   # sin paletas: el color del TCGC
        self.assertEqual(con["GRP01"], tcgc)                                  # la fila = el TCGC
        self.assertEqual(con["GRP20"], tcgc)                                  # archivo sin declarar y con otro nombre: no se usa
        for sin_tcgc in ("GRP03", "GRP13", "GRP16", "GRP17", "GRP19"):
            self.assertNotEqual(con[sin_tcgc], tcgc, sin_tcgc)
        self.assertEqual(con["GRP13"], [255, 0, 0, 255])                      # la fila Solid da un color solido

    def test_los_casos_de_orden_dan_colores_distintos_entre_si(self):
        """GRP14 y GRP15 son las mismas dos paletas en orden invertido; GRP16 y GRP17 el mismo par con los colores cambiados."""
        with tempfile.TemporaryDirectory() as t:
            c = {}
            for caso in CASOS["casos"]:
                if caso["id"] in ("GRP14", "GRP15", "GRP16", "GRP17"):
                    forma, _ = formas_del_caso(Path(t) / caso["id"], caso)
                    c[caso["id"]] = [round(v) for v in color_en(forma, 0.0, 482.54)]
        self.assertNotEqual(c["GRP14"], c["GRP15"])
        self.assertNotEqual(c["GRP16"], c["GRP17"])


class TestAvisosGR08(unittest.TestCase):
    """Lo que la entrega declara sin medir sale con aviso."""

    def caso(self, id_):
        return next(c for c in CASOS["casos"] if c["id"] == id_)

    def avisos(self, id_):
        with tempfile.TemporaryDirectory() as t:
            return formas_del_caso(Path(t) / id_, self.caso(id_))[1]

    def test_el_tcgc_distinto_de_la_fila_avisa_y_manda_la_paleta(self):
        self.assertTrue([a for a in self.avisos("GRP03") if a.startswith("GR08") and "difiere del TCGC" in a])

    def test_la_fila_igual_al_tcgc_no_avisa(self):
        self.assertEqual([a for a in self.avisos("GRP01") if "difiere" in a], [])
        self.assertEqual([a for a in self.avisos("GRP02") if "difiere" in a], [])          # solo el TCGC: nada con que comparar

    def test_un_dibujo_sin_matriz_tgco_avisa_y_usa_el_marco_por_omision(self):
        av: list = []
        self.assertIsNone(D.matriz_del_relleno(None, 0, HEX_G, "T", av))
        self.assertEqual(len(av), 1)
        self.assertTrue(av[0].startswith("GR08") and "TGCO" in av[0], av)
        av2: list = []
        self.assertIsNone(D.matriz_del_relleno([(1.0, 0.0, 0.0, 1.0, 0.0, 0.0)], 0, HEX_G, "T", av2))      # la identidad (tvg_minimo) sigue sin aviso
        self.assertEqual(av2, [])

    def test_mas_de_8_paradas_avisa_y_se_queda_con_8(self):
        fila = {"tipo": "Gradient", "id": HEX_G, "nombre": "g", "rgba": None, "extra": "Linear",
                "paradas": [(10.0 * i, (i * 20, 0, 0, 255)) for i in range(10)]}
        av: list = []
        tipo, stops = D.paradas_de_fila(fila, "T", av)
        self.assertEqual(len(stops), 8)
        self.assertTrue([a for a in av if "GR02" in a and "10 paradas" in a], av)

    def test_un_tcgc_que_no_se_lee_no_inventa_paradas(self):
        """Un cuerpo de `TCGC` que no mide `4 + 12 n` (los dibujos de prueba) no da paradas: la forma se omite con aviso, como antes."""
        paleta = [{"id": ID_G, "rgba": (0, 0, 0, 255), "nombre": "g", "paleta": NOMBRE_TVG}]
        co, _ = w.forma(w.rectangulo(-500, -300, 500, 300), relleno=ID_G)
        tpal0 = w._tpal
        w._tpal = lambda p: struct.pack("<I", 1) + b"\x79\x00" + struct.pack("<I", 1) + w._reg(b"TCGC", b"\x00" * 28) + w._reg(
            b"TCID", struct.pack("<I", 1) + "g".encode("utf-16-le") + struct.pack("<Q", ID_G) + struct.pack("<I", 0))
        try:
            datos = w.escribir({"paleta": paleta, "artes": {"colour": co}})
        finally:
            w._tpal = tpal0
        m = decodificar(datos)
        self.assertNotIn("degradado", m["paleta"][HEX_G])
        por_arte, av = FO.por_arte_del_modelo(m, "T", None)
        self.assertEqual(por_arte, {})
        self.assertTrue([a for a in av if "sin paradas" in a], av)

    def test_el_tcgc_de_sightread_pasa_a_la_forma_interna(self):
        """sightread da `lineal`/`radial` y la posicion de 0 a 1; el horneador usa `Linear`/`Radial` y porcentaje. Sin paradas o sin tipo: sin degradado."""
        t = D.tcgc_de_sightread({"tipo": "radial", "paradas": [(0.0, (1, 2, 3, 255)), (1.25, (4, 5, 6, 255))]})
        self.assertEqual(t, {"tipo": "Radial", "paradas": [(0.0, (1, 2, 3, 255)), (125.0, (4, 5, 6, 255))]})
        self.assertEqual(D.tcgc_de_sightread({"tipo": "lineal", "paradas": [(0.5, (0, 0, 0, 255))]})["tipo"], "Linear")
        self.assertIsNone(D.tcgc_de_sightread({"tipo": "lineal", "paradas": []}))
        self.assertIsNone(D.tcgc_de_sightread({"tipo": "otro", "paradas": [(0.0, (0, 0, 0, 255))]}))
        self.assertIsNone(D.tcgc_de_sightread(None))


class TestParadasFueraDeRango(unittest.TestCase):
    """GRP09: las posiciones fuera de 0..100 % se conservan (scene_ir pide offsets de 0 a 1: el eje del degradado se estira)."""

    def fila(self, tipo, paradas):
        return {"tipo": "Gradient", "id": HEX_G, "nombre": "g", "rgba": None, "extra": tipo, "paradas": paradas}

    def test_lineal_conserva_el_color_en_medio_de_las_posiciones(self):
        # -20 % rojo, 120 % azul: en t = 0 (el 20/140 del camino) el color no es el del extremo
        fila = self.fila("Linear", [(-20.0, (255, 0, 0, 255)), (120.0, (0, 0, 255, 255))])
        tipo, stops = D.paradas_de_fila(fila, "T", [])
        f = D.forma_degradada("M 0 0 L 1 0 L 1 1 Z", "nonzero", tipo, stops, "T", [], (1.0, 0.0, 0.0, 1.0, 0.0, 0.0))
        for t, rojo in ((0.0, 255 * (1 - 20 / 140)), (0.5, 255 * (1 - 70 / 140)), (1.0, 255 * (1 - 120 / 140)), (-1.0, 255.0), (2.0, 0.0)):
            self.assertAlmostEqual(color_en(f, t, 0.0)[0], rojo, delta=0.01, msg=f"t = {t}")

    def test_dentro_de_rango_el_eje_no_cambia(self):
        tipo, stops = D.paradas_de_fila(self.fila("Linear", [(25.0, (0, 0, 0, 255)), (75.0, (255, 255, 255, 255))]), "T", [])
        self.assertEqual(stops.eje, (0.0, 1.0))
        self.assertEqual([s["offset"] for s in stops], [0.25, 0.75])

    def test_radial_recorta_en_el_centro_con_el_color_interpolado(self):
        fila = self.fila("Radial", [(-50.0, (0, 0, 0, 255)), (50.0, (200, 200, 200, 255))])
        tipo, stops = D.paradas_de_fila(fila, "T", [])
        f = D.forma_degradada("M 0 0 L 1 0 L 1 1 Z", "nonzero", tipo, stops, "T", [], (1.0, 0.0, 0.0, 1.0, 0.0, 0.0))
        self.assertAlmostEqual(color_en(f, 0.0, 0.0)[0], 100.0, delta=1.0)      # a mitad de camino entre -50 % y 50 %
        self.assertAlmostEqual(color_en(f, 0.5, 0.0)[0], 200.0, delta=0.01)
        self.assertAlmostEqual(color_en(f, 3.0, 0.0)[0], 200.0, delta=0.01)

    def test_radial_mas_alla_del_100_estira_el_radio(self):
        fila = self.fila("Radial", [(0.0, (0, 0, 0, 255)), (200.0, (200, 200, 200, 255))])
        tipo, stops = D.paradas_de_fila(fila, "T", [])
        f = D.forma_degradada("M 0 0 L 1 0 L 1 1 Z", "nonzero", tipo, stops, "T", [], (1.0, 0.0, 0.0, 1.0, 0.0, 0.0))
        self.assertAlmostEqual(color_en(f, 1.0, 0.0)[0], 100.0, delta=0.01)


class TestEnElHorneador(Base):
    """El recorrido completo (`hornear`): la fila resuelta llega a `scene_ir` con el tipo y las paradas de la fuente que manda."""

    def hornea(self, caso):
        self._n += 1
        b = B()
        b.read("R")
        b.salida("R")
        carpeta = self.dir / ("e%d" % self._n)
        ruta = U.escribir_escena(carpeta, b.spec(), (1920, 1080), con_dibujo=False)
        d = carpeta / "elements" / CARPETA
        d.mkdir(parents=True, exist_ok=True)
        tcgc = caso["tcgc_del_tvg"]
        (d / (CARPETA + "-1.tvg")).write_bytes(tvg_degradado({"tipo": tcgc["tipo"], "paradas": tcgc["paradas"]}, marco(CASOS)))
        escribir_paletas(carpeta, caso["paletas_en_orden_de_PALETTE_LIST"])
        h = hornear(ruta, 1, fondo="transparente")
        self.avisos = h.avisos
        out = []

        def rec(lista):
            for n in lista:
                if n["type"] == "shape" and "fill" in n:
                    out.append(n["fill"]["paint"])
                rec(n.get("children", []))
        rec(h.scene_ir["layers"])
        return out

    def colores(self, paint):
        return [s["color"] for s in paint["stops"]]

    def test_la_del_elemento_gana_a_la_de_la_escena_en_el_horneador(self):
        caso = next(c for c in CASOS["casos"] if c["id"] == "GRP16")
        (p,) = self.hornea(caso)
        elemento = [f for pal in caso["paletas_en_orden_de_PALETTE_LIST"] if pal["donde"] == "elemento" for f in pal["filas"]][0]
        self.assertEqual(self.colores(p), ["#%02x%02x%02x%02x" % tuple(c) for _, *c in elemento["paradas"]])

    def test_sin_paletas_el_horneador_pinta_el_tcgc_del_tvg(self):
        caso = next(c for c in CASOS["casos"] if c["id"] == "GRP02")
        (p,) = self.hornea(caso)
        self.assertEqual((p["type"], self.colores(p)), ("linear", ["#%02x%02x%02x%02x" % tuple(c) for _, *c in caso["tcgc_del_tvg"]["paradas"]]))
        self.assertEqual([a for a in self.avisos if "difiere" in a], [])

    def test_un_tcgc_radial_da_un_degradado_radial(self):
        caso = json.loads(json.dumps(next(c for c in CASOS["casos"] if c["id"] == "GRP02")))
        caso["tcgc_del_tvg"]["tipo"] = 2
        (p,) = self.hornea(caso)
        self.assertEqual(p["type"], "radial")

    def test_el_archivo_sin_declarar_con_el_nombre_del_tvg_se_usa_y_con_otro_nombre_no(self):
        usado = next(c for c in CASOS["casos"] if c["id"] == "GRP19")
        ignorado = next(c for c in CASOS["casos"] if c["id"] == "GRP20")
        (pu,) = self.hornea(usado)
        (pi,) = self.hornea(ignorado)
        fila = usado["paletas_en_orden_de_PALETTE_LIST"][0]["filas"][0]
        self.assertEqual(self.colores(pu), ["#%02x%02x%02x%02x" % tuple(c) for _, *c in fila["paradas"]])
        self.assertEqual(self.colores(pi), ["#%02x%02x%02x%02x" % tuple(c) for _, *c in ignorado["tcgc_del_tvg"]["paradas"]])
        self.assertNotEqual(self.colores(pu), self.colores(pi))


if __name__ == "__main__":
    unittest.main()
