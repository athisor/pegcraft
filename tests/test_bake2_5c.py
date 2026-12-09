"""Horneador v2, Paso 5c: Apply-Peg-Transformation (BMP03), Colour-Override (CO01) y resolucion de paletas (PL01).

Fixtures 100 % sinteticos. BMP03: las especificaciones del generador de la sala de medicion (`tests/datos/bmp03/*.json`: un READ de mapa de bits o vectorial
bajo cadenas de PEG, con y sin Apply, una escena por caso) y los centroides de cuadrante / cajas medidos en Harmony (`tests/datos/bmp03_medido.json`); la
imagen de prueba se genera aqui (cuatro cuadrantes de colores y una marca blanca de 2 x 2 px arriba a la izquierda). CO01 y PL01: dibujos de rectangulos
escritos con `tvg_minimo`, colores y ids inventados, y las relaciones de la regla (union, interseccion, vacio, antes de apilar) medidas con el render propio.

El error de BMP03 es la distancia entre el centroide de cada cuadrante VISIBLE (sobre el lienzo de 1920 x 1080, con la transformacion del nodo `image`)
y el medido en Harmony: < 0,5 px (el ruido de la mascara predicha en la medicion es de 0,17 px).

    python -m unittest discover -s tests -p "test_bake2_5c.py"      (un Python con numpy y Pillow; las que dibujan necesitan el binario)

La estructura XML del nodo `COLOR_OVERRIDE_TVG` (donde cuelga `selectedColors`) se SUPONIA a partir de la descripcion de la regla CO01; desde el paso 5f la
confirma la medicion sintetica (Sala A escribio el nodo en el `.xstage` y Harmony lo leyo): ver `coloroverride.py` y `TestCO01Sintetica`.
"""
import json
import re
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parent))
import bake2_util as U  # noqa: E402
from test_bake2_3b import B, Base  # noqa: E402
from test_bake2_3d import CAB_LISTA, CAB_PLT, plt_texto  # noqa: E402
from test_bake2_5b import cuadrantes, tga  # noqa: E402

import generador  # noqa: E402
import tvg_minimo as w  # noqa: E402

from pegcraft import config  # noqa: E402
from pegcraft.bake2 import apilado, formas, hornear  # noqa: E402

DATOS = Path(__file__).resolve().parent / "datos"
MEDIDO = json.loads((DATOS / "bmp03_medido.json").read_text(encoding="utf-8"))
TOL_PX = 0.5                      # BMP03: error maximo del centroide de un cuadrante
TOL_CAJA = 2.5                    # BMP03 (vector): error maximo de un borde de la caja medida (el trazo y el borde del pixel se redondean)
MARCA = 2                         # lado (px de archivo) de la marca blanca arriba a la izquierda de la imagen de prueba
ANCHO, ALTO = 192, 108
CUADRANTES = {"rojo": (0, 0), "verde": (96, 0), "azul": (0, 54), "amarillo": (96, 54)}


# ---------------------------------------------------------------------------------------------------- fixtures de BMP03
def imagen_prueba() -> bytes:
    """TGA de 192 x 108: cuatro cuadrantes (rojo, verde / azul, amarillo) y una marca blanca de `MARCA` x `MARCA` px arriba a la izquierda."""
    f = cuadrantes(ANCHO, ALTO)
    for j in range(4):
        for i in range(4):
            f[j][i] = (255, 255, 255) if (i < MARCA and j < MARCA) else (255, 0, 0)
    return tga(f)


def escribir_spec(carpeta: Path, spec: dict) -> Path:
    """Escribe `escena.xstage` y la carpeta `elements/` de una especificacion: cada `ImgN` lleva la imagen de prueba; `Dibujo_A`, un rectangulo de
    linea (`bake2_util.dibujo_rectangulo`)."""
    carpeta.mkdir(parents=True, exist_ok=True)
    ruta = carpeta / "escena.xstage"
    ruta.write_bytes(generador.a_bytes(spec))
    for el in spec["elementos"]:
        d = carpeta / "elements" / el["carpeta"]
        d.mkdir(parents=True, exist_ok=True)
        if el["nombre"] == "Dibujo_A":
            w.escribir_archivo(d / "Dibujo_A-1.tvg", U.dibujo_rectangulo())
        else:
            (d / (el["carpeta"] + "-1.tga")).write_bytes(imagen_prueba())
    return ruta


def centroides_visibles(transform, ancho=1920, alto=1080) -> dict:
    """Centroide (px del lienzo, centros de pixel) de lo visible de cada cuadrante de la imagen de prueba bajo `transform` (la de un nodo `image`).
    La marca blanca no cuenta como rojo. `None` si el cuadrante no deja ningun pixel visible."""
    import numpy as np
    a, b, c, d, e, f = transform
    det = a * d - b * c
    if abs(det) < 1e-12:
        return {k: None for k in CUADRANTES}
    xs, ys = np.meshgrid(np.arange(ancho) + 0.5, np.arange(alto) + 0.5)
    fx = (d * (xs - e) - c * (ys - f)) / det                          # inversa de la afin: px del lienzo -> px del archivo
    fy = (-b * (xs - e) + a * (ys - f)) / det
    out = {}
    for k, (x0, y0) in CUADRANTES.items():
        m = (fx >= x0) & (fx < x0 + 96) & (fy >= y0) & (fy < y0 + 54)
        if k == "rojo":
            m &= ~((fx < MARCA) & (fy < MARCA))
        out[k] = (float(xs[m].mean()), float(ys[m].mean())) if m.any() else None
    return out


def nodos_imagen(ir) -> list:
    out = []

    def rec(lista):
        for n in lista:
            if n["type"] == "image":
                out.append(n)
            elif n["type"] == "group":
                rec(n.get("children", []))
    rec(ir["layers"])
    return out


def transformacion_de_grupo(ir) -> list:
    """`transform` del unico grupo con transformacion (un READ vectorial)."""
    out = []

    def rec(lista):
        for n in lista:
            if n["type"] == "group":
                if "transform" in n:
                    out.append(n["transform"])
                rec(n.get("children", []))
    rec(ir["layers"])
    assert len(out) == 1, out
    return out[0]


class Spec:
    """Una especificacion de `tests/datos/bmp03` escrita una vez; cada caso es un WRITE distinto de la misma escena."""

    def __init__(self, archivo, camara=None):
        self._t = tempfile.TemporaryDirectory()
        spec = json.loads((DATOS / "bmp03" / f"bmpz_{archivo}.json").read_text(encoding="utf-8"))
        if camara:
            spec["camara"] = camara                       # la camara activa se declara en la escena (C01); la especificacion solo trae el nodo
        self.ruta = escribir_spec(Path(self._t.name) / archivo, spec)
        self.casos = [n["nombre"] for n in spec["nodos"] if n["tipo"] == "WRITE"]
        self._cache = {}

    def cerrar(self):
        self._t.cleanup()

    def horneado(self, caso):
        if caso not in self._cache:
            self._cache[caso] = hornear(self.ruta, 1, salida=caso, fondo="transparente")
        return self._cache[caso]

    def imagen(self, caso) -> dict:
        (n,) = nodos_imagen(self.horneado(caso).scene_ir)
        return n


class CasosDeImagen(unittest.TestCase):
    """Base de las pruebas de bitmap: `assertCaso` compara los centroides de cuadrante con los medidos."""
    ARCHIVO = ""
    CAMARA = None

    @classmethod
    def setUpClass(cls):
        cls.S = Spec(cls.ARCHIVO, cls.CAMARA)

    @classmethod
    def tearDownClass(cls):
        cls.S.cerrar()

    def error_centroides(self, caso) -> dict:
        """Distancia (px) de cada centroide visible al medido en Harmony."""
        pred = centroides_visibles(self.S.imagen(caso)["transform"])
        out = {}
        for k, med in MEDIDO[caso]["cuadrantes"].items():
            if pred[k] is not None:
                out[k] = ((pred[k][0] - med[0]) ** 2 + (pred[k][1] - med[1]) ** 2) ** 0.5
        return out

    def assertCaso(self, caso):
        err = self.error_centroides(caso)
        self.assertGreaterEqual(len(err), 3, f"{caso}: casi no hay cuadrantes visibles que comparar: {err}")
        for k, e in err.items():
            self.assertLess(e, TOL_PX, f"{caso} {k}: {e:.3f} px")

    def avisos_de_apply(self, caso):
        return [a for a in self.S.horneado(caso).avisos if "PEG_APPLY3_V2" in a or a.startswith("BMP03")]


# ---------------------------------------------------------------------------------------------------- BMP03 R1: la proyeccion es la de C01
class TestBmp03Cadenas(CasosDeImagen):
    ARCHIVO = "z"

    def test_r1_16_cadenas_de_peg_sobre_un_bitmap_dan_la_proyeccion_de_c01(self):
        casos = [f"z{i:02d}" for i in range(16)]
        self.assertEqual(sorted(self.S.casos), casos)
        for c in casos:
            with self.subTest(caso=c):
                self.assertCaso(c)

    def test_r1_sin_apply_no_hay_aviso_de_apply(self):
        for c in self.S.casos:
            self.assertEqual(self.avisos_de_apply(c), [], c)

    def test_r1_opacidad_40_da_alfa_102_bajo_cadena_con_z(self):
        n = self.S.imagen("z10")
        self.assertAlmostEqual(n["opacity"], 0.4)
        self.assertEqual(round(n["opacity"] * 255), 102)
        self.assertEqual(MEDIDO["z10"]["alfa_max"], 102.0)               # lo medido en Harmony: el alfa es opacity/100 * 255 exacto


class TestBmp03Camara(CasosDeImagen):
    ARCHIVO = "cam"
    CAMARA = "Camara_A"

    def test_r1_con_camara_movida_da_lo_mismo(self):
        """Nodo CAMERA con offset (2, 1), z 9, giro 10 y un PEG de camara con posicion, escala 1,2 y giro 8 (2 cadenas: 16 + 2 = 18)."""
        for c in ("k01", "k02"):
            with self.subTest(caso=c):
                self.assertCaso(c)
                self.assertEqual([a for a in self.S.horneado(c).avisos if "BMP01 se midio" in a], [], "BMP03 midio la camara movida: ya no se avisa")


# ---------------------------------------------------------------------------------------------------- BMP03 R2: Apply-Peg-Transformation
class TestBmp03Apply(CasosDeImagen):
    ARCHIVO = "a"
    CON_APPLY = ["a01", "a02", "a03", "a04", "a05", "a06", "a07", "a08", "a13", "a14", "a15"]

    def test_r2_el_peg_del_puerto_2_se_antepone_a_la_cadena_en_3d(self):
        """Traslacion, escala, giro, sesgo, pivote y Z del PEG del Apply, con y sin PEG en la cadena del READ (a01-a08, a13-a15)."""
        for c in self.CON_APPLY:
            with self.subTest(caso=c):
                self.assertCaso(c)
                self.assertEqual(self.avisos_de_apply(c), [], c)

    def test_r2_la_perspectiva_amplifica_la_traslacion_del_apply(self):
        """a01: con Z 5,696 y escala 0,525 en la cadena, 5,42 campos de traslacion del Apply se ven como 5,42 * 60 * 12 / (12 - 5,696) px (R2)."""
        a, _b, _c, _d, e, _f = self.S.imagen("a01")["transform"]
        self.assertAlmostEqual(e + a * ANCHO / 2 - 960, 5.42 * 60 * 12 / (12 - 5.696), delta=1.0)        # x del centro de la imagen menos el centro del lienzo

    def test_r2_con_o_sin_composite_aplanado_en_medio_es_identico(self):
        """a01 lleva un COMPOSITE entre el READ y el Apply; a02, no: el resultado es el mismo."""
        for x, y in zip(self.S.imagen("a01")["transform"], self.S.imagen("a02")["transform"]):
            self.assertAlmostEqual(x, y, places=9)

    def test_r2_apagado_sin_peg_o_peg_en_el_puerto_1_pasa_la_imagen_sin_cambio(self):
        for c in ("a10", "a11", "a12"):
            with self.subTest(caso=c):
                self.assertCaso(c)
                self.assertEqual(self.avisos_de_apply(c), [], c)
        base = self.S.imagen("a10")["transform"]               # misma cadena, tres formas de que el Apply no actue: las tres son la misma imagen
        for c in ("a11", "a12"):
            for x, y in zip(base, self.S.imagen(c)["transform"]):
                self.assertAlmostEqual(x, y, places=9)

    def test_r2_el_apply_cambia_la_imagen_respecto_del_control(self):
        """Con el PEG de a01 (5,42; 4,03; escala 0,346) la imagen NO es la de a10 (misma cadena, Apply apagado): el v2 de antes las daba iguales."""
        t_on, t_off = self.S.imagen("a01")["transform"], self.S.imagen("a10")["transform"]
        self.assertGreater(abs(t_on[4] - t_off[4]), 100.0)
        self.assertLess(t_on[0], 0.5 * t_off[0])


class TestBmp03ApplyConPadre(CasosDeImagen):
    ARCHIVO = "a2"

    def test_r2_el_peg_del_apply_con_padre_propio_y_con_offset_del_read(self):
        """b01: el PEG del Apply cuelga de otro PEG (posicion, escala, giro y Z propios); b02: el READ lleva offset."""
        for c in ("b01", "b02"):
            with self.subTest(caso=c):
                self.assertCaso(c)
                self.assertEqual(self.avisos_de_apply(c), [], c)


class TestBmp03Vector(unittest.TestCase):
    """Un READ vectorial: la caja medida de cada caso contra la del control `v00` (sin cadena) mapeada por `T_caso . T_v00^-1` con las transformaciones del
    propio horneador (no depende del dibujo: son las mismas matrices). Las cajas se comparan como bbox de las cuatro esquinas mapeadas."""

    @classmethod
    def setUpClass(cls):
        cls.V, cls.A = Spec("v"), Spec("a")

    @classmethod
    def tearDownClass(cls):
        cls.V.cerrar()
        cls.A.cerrar()

    @staticmethod
    def continua(c):
        return (c[0], c[1], c[2] + 1, c[3] + 1)

    def assertCaja(self, caso, h):
        t0 = transformacion_de_grupo(self.V.horneado("v00").scene_ir)
        t = transformacion_de_grupo(h.scene_ir)
        det0 = t0[0] * t0[3] - t0[1] * t0[2]
        i0 = (t0[3] / det0, -t0[1] / det0, -t0[2] / det0, t0[0] / det0)
        e0, f0 = -(i0[0] * t0[4] + i0[2] * t0[5]), -(i0[1] * t0[4] + i0[3] * t0[5])
        x0, y0, x1, y1 = self.continua(MEDIDO["v00"]["caja"])
        pts = []
        for px, py in ((x0, y0), (x1, y0), (x0, y1), (x1, y1)):
            ux, uy = i0[0] * px + i0[2] * py + e0, i0[1] * px + i0[3] * py + f0
            pts.append((t[0] * ux + t[2] * uy + t[4], t[1] * ux + t[3] * uy + t[5]))
        pred = (min(p[0] for p in pts), min(p[1] for p in pts), max(p[0] for p in pts), max(p[1] for p in pts))
        med = self.continua(MEDIDO[caso]["caja"])
        for g, m in zip(pred, med):
            self.assertAlmostEqual(g, m, delta=TOL_CAJA, msg=f"{caso}: caja predicha {pred} contra medida {med}")

    def test_r1_un_vector_bajo_las_mismas_cadenas_da_la_misma_caja(self):
        for c in ("v03", "v05", "v08", "v09"):
            with self.subTest(caso=c):
                self.assertCaja(c, self.V.horneado(c))

    def test_r2_un_vector_bajo_apply_da_la_caja_medida(self):
        for c in ("v10", "v11"):
            with self.subTest(caso=c):
                self.assertCaja(c, self.V.horneado(c))
                self.assertEqual([a for a in self.V.horneado(c).avisos if "PEG_APPLY3_V2" in a or a.startswith("BMP03")], [])

    def test_r2_el_vector_de_a09_es_el_de_a01_con_otro_dibujo(self):
        """a09 (vector) y a01 (bitmap) comparten cadena y Apply: sus transformaciones coinciden (el bitmap lleva ademas la colocacion de BMP01)."""
        self.assertCaja("a09", self.A.horneado("a09"))


# ---------------------------------------------------------------------------------------------------- BMP03: lo no medido se avisa
def spec_apply(lecturas=1, peg_animado=False):
    """READ(s) de mapa de bits -> COMPOSITE -> Apply (PEG en el puerto 2) -> COMPOSITE -> WRITE."""
    elementos = [{"id": 2 + i, "nombre": f"Img{i}", "carpeta": f"Img{i}", "dibujos": ["1"]} for i in range(lecturas)]
    columnas = [{"nombre": f"Col{i}", "tipo": 0, "elemento": 2 + i, "secuencias": [{"cuadros": "1-1", "dibujo": "1"}]} for i in range(lecturas)]
    nodos = [{"tipo": "READ", "nombre": f"R{i}", "attrs": {"drawing/element": {"col": f"Col{i}"}, "alignmentRule": {"val": "CENTER_FILL"}}} for i in range(lecturas)]
    attrs = {"position/x": 1.0, "position/y": 0.5, "position/separate": True, "scale/x": 0.5, "scale/y": 0.5}
    if peg_animado:
        attrs["scale/x"] = {"val": 0.5, "col": "Col_escala"}
        columnas.append({"nombre": "Col_escala", "tipo": 3, "puntos": [{"x": "1", "y": 0.5, "yLocal": 0.5}, {"x": "10", "y": 0.7, "yLocal": 0.7}]})
    nodos += [{"tipo": "COMPOSITE", "nombre": "K1"}, {"tipo": "PEG_APPLY3_V2", "nombre": "AP"}, {"tipo": "PEG", "nombre": "PA", "attrs": attrs},
              {"tipo": "COMPOSITE", "nombre": "K"}, {"tipo": "WRITE", "nombre": "W"}]
    enlaces = [{"origen": f"R{i}", "destino": "K1", "puerto_destino": i} for i in range(lecturas)]
    enlaces += [{"origen": "K1", "destino": "AP"}, {"origen": "PA", "destino": "AP", "puerto_destino": 2}, {"origen": "AP", "destino": "K"}, {"origen": "K", "destino": "W"}]
    return {"nombre": "apply", "fotogramas": 1, "elementos": elementos, "columnas": columnas, "nodos": nodos, "enlaces": enlaces}


class TestBmp03Avisos(unittest.TestCase):
    def setUp(self):
        self._t = tempfile.TemporaryDirectory()
        self.addCleanup(self._t.cleanup)
        self._n = 0

    def hornea(self, spec):
        self._n += 1
        return hornear(escribir_spec(Path(self._t.name) / ("e%d" % self._n), spec), 1, fondo="transparente")

    def test_un_apply_medido_no_avisa(self):
        h = self.hornea(spec_apply())
        self.assertEqual([a for a in h.avisos if "PEG_APPLY3_V2" in a or "BMP03" in a], [], h.avisos)
        self.assertEqual(len(nodos_imagen(h.scene_ir)), 1)

    def test_varios_read_por_el_puerto_0_se_avisa(self):
        h = self.hornea(spec_apply(lecturas=2))
        self.assertTrue([a for a in h.avisos if a.startswith("BMP03") and "varios READ" in a], h.avisos)
        self.assertEqual(len(nodos_imagen(h.scene_ir)), 2)

    def test_un_peg_animado_en_el_puerto_2_se_avisa(self):
        h = self.hornea(spec_apply(peg_animado=True))
        self.assertTrue([a for a in h.avisos if a.startswith("BMP03") and "animado" in a], h.avisos)

    def test_un_apilador_sin_forma_de_aplicar_un_peg_avisa_en_vez_de_ignorar(self):
        """El silencio de antes: si quien arma el apilador no da `aplicar_peg`, el Apply se AVISA (nunca se cruza sin decir nada)."""
        ap_orig = apilado.Apilador.__init__

        def sin_peg(self, *a, **k):
            k["aplicar_peg"] = None
            ap_orig(self, *a, **k)
        with mock.patch.object(apilado.Apilador, "__init__", sin_peg):
            h = self.hornea(spec_apply())
        self.assertTrue([a for a in h.avisos if "PEG_APPLY3_V2" in a and "sin aplicar" in a], h.avisos)

    def test_un_nodo_de_tipo_desconocido_en_la_cadena_de_dibujo_siempre_avisa(self):
        b = B()
        b.read("R")
        b.nodo("TipoInventado", "X")
        b.cadena("R", "X")
        b.salida("X")
        with tempfile.TemporaryDirectory() as t:
            h = hornear(U.escribir_escena(Path(t) / "e", b.spec(), (960, 540)), 1, fondo="transparente")
        self.assertTrue([a for a in h.avisos if "TipoInventado" in a and "sin aplicar su efecto" in a], h.avisos)


# ---------------------------------------------------------------------------------------------------- CO01: Colour-Override
ID_A, ID_B, ID_C, ID_L = 0x0D00000000000031, 0x0D00000000000032, 0x0D00000000000033, 0x0D00000000000034
COL_A, COL_B, COL_C, COL_L = (200, 30, 30), (30, 200, 30), (30, 30, 200), (240, 240, 20)
HEX = {ID_A: "%016x" % ID_A, ID_B: "%016x" % ID_B, ID_C: "%016x" % ID_C, ID_L: "%016x" % ID_L}
RES = (960, 540)
# A: rectangulo grande; C: dentro de A y encima (lo tapa); B: aparte. L: lapiz grueso sobre el borde de A (tapa lo de A que esta bajo la linea).
RECT_A, RECT_B, RECT_C = (-900, -600, 400, 600), (500, -300, 900, 300), (-300, -200, 100, 200)


def dibujo_tres_colores():
    ca, _ = w.forma(w.rectangulo(*RECT_A), relleno=ID_A)
    cb, _ = w.forma(w.rectangulo(*RECT_B), relleno=ID_B)
    cc, _ = w.forma(w.rectangulo(*RECT_C), relleno=ID_C)
    _, lin = w.forma(w.rectangulo(*RECT_A), linea=ID_L, grosor=120.0)
    paleta = [{"id": i, "rgba": c + (255,), "nombre": n} for i, c, n in ((ID_A, COL_A, "a"), (ID_B, COL_B, "b"), (ID_C, COL_C, "c"), (ID_L, COL_L, "l"))]
    return {"paleta": paleta, "artes": {"colour": ca + cb + cc, "line": lin}}


def xml_co(ids, modo="RenderSelectedColors", selected_only="true", matte="false", palette="Paleta"):
    """Opciones del nodo `COLOR_OVERRIDE_TVG` (ver `coloroverride.py`): lo que se inserta dentro de su `<options>`."""
    cols = "".join(f'<color id="{i}" palette="{palette}" name="x"/>' for i in ids)
    return f'<selectedOnly val="{selected_only}"/><renderMode val="{modo}"/><applyToMattePorts val="{matte}"/><selectedColors>{cols}</selectedColors>'


class BaseColorOverride(Base):
    """Arnes de CO01: escribe y hornea READ -> COLOR_OVERRIDE_TVG -> COMPOSITE con un dibujo (`dibujo()`) y cuenta pixeles. Sin pruebas propias."""

    def dibujo(self):
        return dibujo_tres_colores()

    def setUp(self):
        super().setUp()
        if not U.HAY_EXE:
            self.skipTest("falta el binario pegcraft-render")

    def escena(self, filtros, serie=False, apagado=()):
        """Escribe y hornea READ -> filtros -> COMPOSITE. `filtros`: lista de `xml_co(...)`; `serie`: uno detras de otro; si no, cada uno en su camino
        paralelo con su READ. Sin filtros: el dibujo directo. Devuelve el `Horneado`."""
        self._n += 1
        b = B()
        if not filtros:
            b.read("R")
            b.salida("R")
        elif serie:
            b.read("R")
            prev = "R"
            for k in range(len(filtros)):
                b.nodo("COLOR_OVERRIDE_TVG", f"CO{k}", off=k in apagado)
                b.cable(prev, f"CO{k}")
                prev = f"CO{k}"
            b.salida(prev)
        else:
            nombres = []
            for k in range(len(filtros)):
                b.read(f"R{k}")
                b.nodo("COLOR_OVERRIDE_TVG", f"CO{k}", off=k in apagado)
                b.cable(f"R{k}", f"CO{k}")
                nombres.append(f"CO{k}")
            b.salida(*nombres)
        ruta = U.escribir_escena(self.dir / ("e%d" % self._n), b.spec(), RES, con_dibujo=False)
        d = ruta.parent / "elements" / "Dibujo_A"
        d.mkdir(parents=True, exist_ok=True)
        w.escribir_archivo(d / "Dibujo_A-1.tvg", self.dibujo())
        texto = ruta.read_text(encoding="utf-8")
        for k, f in enumerate(filtros):
            texto, n = re.subn(r'(<module type="COLOR_OVERRIDE_TVG" name="CO%d"[^>]*>\s*<options>)(.*?)(</options>)' % k,
                               lambda m, f=f: m.group(1) + m.group(2) + f + m.group(3), texto, count=1, flags=re.S)
            self.assertEqual(n, 1, "no se pudo insertar las opciones del nodo CO%d" % k)
        ruta.write_text(texto, encoding="utf-8")
        h = hornear(ruta, 1, fondo="transparente")
        self.avisos = h.avisos
        return h

    def pinta(self, h):
        import numpy as np
        from PIL import Image
        self._n += 1
        j = self.dir / ("ir%d.json" % self._n)
        j.write_text(json.dumps(h.scene_ir), encoding="utf-8")
        png = self.dir / ("o%d.png" % self._n)
        r = subprocess.run([str(config.EXE), "scene-ir", str(j), "--out", str(png)], capture_output=True, text=True)
        self.assertEqual(r.returncode, 0, r.stderr)
        with Image.open(png) as im:
            return np.asarray(im.convert("RGBA"), dtype=int)

    def rgba(self, filtros, **kw):
        return self.pinta(self.escena(filtros, **kw))

    @staticmethod
    def cuenta(a, rgb):
        return int(((a[:, :, 0] == rgb[0]) & (a[:, :, 1] == rgb[1]) & (a[:, :, 2] == rgb[2]) & (a[:, :, 3] == 255)).sum())

    @staticmethod
    def con_alfa(a):
        return int((a[:, :, 3] > 0).sum())

    def assertCerca(self, x, y, rel=0.04, msg=None):
        self.assertAlmostEqual(x, y, delta=max(8, rel * max(abs(x), abs(y))), msg=msg)

class TestColorOverride(BaseColorOverride):
    """CO01: filtro por id de color (RenderSelectedColors). Cada prueba cita el numero de la regla."""

    def test_co01_1_dibuja_solo_los_colores_elegidos_con_su_rgb_de_paleta(self):
        for cid, vivo in ((ID_A, COL_A), (ID_B, COL_B), (ID_C, COL_C)):
            a = self.rgba([xml_co([HEX[cid]])])
            self.assertGreater(self.cuenta(a, vivo), 100, vivo)
            for otro in (COL_A, COL_B, COL_C, COL_L):
                if otro != vivo:
                    self.assertEqual(self.cuenta(a, otro), 0, (vivo, otro))

    def test_co01_1_no_recolorea_y_quita_la_linea_de_otro_color(self):
        a = self.rgba([xml_co([HEX[ID_A]])])
        self.assertEqual(self.cuenta(a, COL_L), 0)
        self.assertGreater(self.cuenta(a, COL_A), 0)

    def test_co01_1_la_linea_del_color_elegido_se_dibuja(self):
        a = self.rgba([xml_co([HEX[ID_L]])])
        self.assertGreater(self.cuenta(a, COL_L), 0)
        for otro in (COL_A, COL_B, COL_C):
            self.assertEqual(self.cuenta(a, otro), 0)

    def test_co01_5_el_filtro_actua_antes_de_apilar(self):
        """A sola dibuja MAS pixeles de A que el dibujo completo: ya no la tapan C ni la linea (118 793 contra 106 585 en la medicion)."""
        base = self.pinta(self.escena([]))
        a = self.rgba([xml_co([HEX[ID_A]])])
        self.assertGreater(self.cuenta(a, COL_A), self.cuenta(base, COL_A))
        self.assertGreater(self.cuenta(base, COL_L), 0)                      # en el dibujo completo la linea si esta y tapa parte de A

    def test_co01_3_varios_colores_en_una_lista_son_la_union(self):
        solo_a, solo_c = self.rgba([xml_co([HEX[ID_A]])]), self.rgba([xml_co([HEX[ID_C]])])
        ac = self.rgba([xml_co([HEX[ID_A], HEX[ID_C]])])
        self.assertCerca(self.cuenta(ac, COL_C), self.cuenta(solo_c, COL_C))
        self.assertCerca(self.cuenta(ac, COL_A), self.cuenta(solo_a, COL_A) - self.cuenta(solo_c, COL_C))        # C esta dentro de A y encima
        self.assertEqual(self.cuenta(ac, COL_B), 0)

    def test_co01_3_dos_nodos_en_serie_son_la_interseccion_y_con_colores_distintos_no_queda_nada(self):
        self.assertEqual(self.con_alfa(self.rgba([xml_co([HEX[ID_A]]), xml_co([HEX[ID_B]])], serie=True)), 0)
        b = self.rgba([xml_co([HEX[ID_A], HEX[ID_B]]), xml_co([HEX[ID_B], HEX[ID_C]])], serie=True)          # (A, B) y luego (B, C): queda B
        solo_b = self.rgba([xml_co([HEX[ID_B]])])
        self.assertEqual(self.cuenta(b, COL_B), self.cuenta(solo_b, COL_B))
        self.assertEqual(self.cuenta(b, COL_A) + self.cuenta(b, COL_C), 0)

    def test_co01_3_dos_nodos_en_paralelo_hacia_un_composite_son_la_union(self):
        par = self.rgba([xml_co([HEX[ID_A]]), xml_co([HEX[ID_B]])])
        solo_a, solo_b = self.rgba([xml_co([HEX[ID_A]])]), self.rgba([xml_co([HEX[ID_B]])])
        self.assertEqual(self.cuenta(par, COL_A), self.cuenta(solo_a, COL_A))
        self.assertEqual(self.cuenta(par, COL_B), self.cuenta(solo_b, COL_B))

    def test_co01_2_se_compara_por_id_y_el_atributo_palette_no_cuenta(self):
        a = self.rgba([xml_co([HEX[ID_A]])])
        self.assertTrue((a == self.rgba([xml_co([HEX[ID_A]], palette="Otra paleta")])).all())

    def test_co01_4_lista_vacia_o_id_que_el_dibujo_no_usa_da_salida_vacia(self):
        self.assertEqual(self.con_alfa(self.rgba([xml_co([])])), 0)
        self.assertEqual(self.con_alfa(self.rgba([xml_co(["0d00000000009999"])])), 0)

    def test_co01_6_selected_only_y_apply_to_matte_ports_no_cambian_nada_sin_matte(self):
        a = self.rgba([xml_co([HEX[ID_A]])])
        self.assertTrue((a == self.rgba([xml_co([HEX[ID_A]], selected_only="false")])).all())
        self.assertTrue((a == self.rgba([xml_co([HEX[ID_A]], matte="true")])).all())

    def test_co01_6_render_all_but_selected_no_tiene_efecto_medido_se_declara_y_pasa_la_imagen(self):
        base = self.pinta(self.escena([]))
        a = self.rgba([xml_co([HEX[ID_A]], modo="RenderAllButSelectedColors")])
        self.assertTrue((a == base).all())
        self.assertTrue([x for x in self.avisos if x.startswith("CO01") and "RenderAllButSelectedColors" in x], self.avisos)

    def test_un_nodo_sin_lista_reconocible_avisa_y_pasa_la_imagen(self):
        """Si la estructura XML supuesta no es la real, el nodo no vacia la imagen en silencio."""
        base = self.pinta(self.escena([]))
        a = self.rgba(['<selectedOnly val="true"/>'])
        self.assertTrue((a == base).all())
        self.assertTrue([x for x in self.avisos if x.startswith("CO01") and "selectedColors" in x], self.avisos)

    def test_un_filtro_apagado_pasa_la_imagen(self):
        base = self.pinta(self.escena([]))
        self.assertTrue((self.rgba([xml_co([HEX[ID_A]])], serie=True, apagado=(0,)) == base).all())


CO01_SINTETICO = json.loads((DATOS / "co01_sintetico.json").read_text(encoding="utf-8"))["casos_planos"]
# tres cuadrados DISJUNTOS del mismo tamano, sin linea (la medicion sintetica de Sala A: A rojo, B verde, C azul; el rectangulo fino de su plantilla no esta aqui)
CUADRADO_A, CUADRADO_B, CUADRADO_C = (-7500, -1500, -4500, 1500), (-1500, -1500, 1500, 1500), (4500, -1500, 7500, 1500)      # ~120 px de lado a 960 x 540
PALETA_PLANTILLA = "palette-library/vacia.plt"      # el atributo `palette` que escribio Sala A en el nodo (irrelevante, CO01 2)


class TestCO01Sintetica(BaseColorOverride):
    """CO01 confirmada con un dibujo sintetico (medicion_CO01_sintetica.json, paso 5f): los 14 casos planos de Harmony, uno por uno. De Harmony salen que
    colores sobreviven a cada configuracion del nodo; del dibujo de aqui, que el que sobrevive lo hace con su area entera (los tres cuadrados miden lo mismo).
    Los conteos de pixeles de Harmony son de 1920 x 1080 y no se comparan: este render es de 960 x 540."""

    CLAVE = {"A_rojo": (ID_A, COL_A), "B_verde": (ID_B, COL_B), "C_azul": (ID_C, COL_C)}

    def dibujo(self):
        ca, _ = w.forma(w.rectangulo(*CUADRADO_A), relleno=ID_A)
        cb, _ = w.forma(w.rectangulo(*CUADRADO_B), relleno=ID_B)
        cc, _ = w.forma(w.rectangulo(*CUADRADO_C), relleno=ID_C)
        paleta = [{"id": i, "rgba": c + (255,), "nombre": n} for i, c, n in ((ID_A, COL_A, "a"), (ID_B, COL_B, "b"), (ID_C, COL_C, "c"))]
        return {"paleta": paleta, "artes": {"colour": ca + cb + cc}}

    def co(self, ids, **kw):
        return xml_co([HEX[i] for i in ids], palette=PALETA_PLANTILLA, **kw)

    def casos(self):
        """Caso de la medicion -> (filtros, argumentos de `escena`, lo que dice que debe pasar el modo AllBut: nada que filtrar)."""
        A, B, C = ID_A, ID_B, ID_C
        return {
            "e00_base": ([], {}),
            "e01_A": ([self.co([A])], {}), "e02_B": ([self.co([B])], {}), "e03_C": ([self.co([C])], {}),
            "e04_AB": ([self.co([A, B])], {}),
            "e05_serie_A_B": ([self.co([A]), self.co([B])], {"serie": True}),
            "e06_par_A_B": ([self.co([A]), self.co([B])], {}),
            "e07_A_otra_paleta": ([xml_co([HEX[A]], palette="otra/paleta.plt")], {}),
            "e08_id_inexistente": ([xml_co(["0d00000000009999"], palette=PALETA_PLANTILLA)], {}),
            "e09_A_solo_false": ([self.co([A], selected_only="false")], {}),
            "e10_A_todos_menos": ([self.co([A], modo="RenderAllButSelectedColors")], {}),
            "e11_sin_colores": ([self.co([])], {}),
            "e12_A_matte": ([self.co([A], matte="true")], {}),
            "e13_A_y_id_inexistente": ([xml_co([HEX[A], "0d00000000009999"], palette=PALETA_PLANTILLA)], {}),
        }

    def test_los_14_casos_de_la_medicion_estan_cubiertos(self):
        self.assertEqual(sorted(self.casos()), sorted(CO01_SINTETICO))

    def test_cada_caso_deja_vivos_los_mismos_colores_que_harmony(self):
        for nombre, (filtros, kw) in self.casos().items():
            with self.subTest(caso=nombre):
                a = self.rgba(filtros, **kw)
                esperado = CO01_SINTETICO[nombre]
                vivos = {}
                for clave, (_, rgb) in self.CLAVE.items():
                    n = self.cuenta(a, rgb)
                    self.assertEqual(n > 0, esperado[clave] > 0, f"{clave}: {n} px contra {esperado[clave]} de Harmony")
                    if n:
                        vivos[clave] = n
                # nada mas que lo pintado con los colores elegidos: ni otros pixeles opacos ni linea (CO01 1)
                self.assertEqual(self.cuenta(a, COL_A) + self.cuenta(a, COL_B) + self.cuenta(a, COL_C), int((a[:, :, 3] == 255).sum()), nombre)
                # los que sobreviven conservan su area (los tres cuadrados miden lo mismo): igual entre ellos
                if len(vivos) > 1:
                    mayor, menor = max(vivos.values()), min(vivos.values())
                    self.assertLessEqual(mayor - menor, max(8, 0.04 * mayor), vivos)

    def test_la_mezcla_all_but_selected_no_cambia_la_imagen_y_avisa(self):
        """e10: la medicion da la imagen base; aqui lo mismo, con aviso (el modo no esta medido con efecto)."""
        self.assertEqual(CO01_SINTETICO["e10_A_todos_menos"], {**CO01_SINTETICO["e00_base"]})
        base = self.pinta(self.escena([]))
        self.assertTrue((self.rgba([self.co([ID_A], modo="RenderAllButSelectedColors")]) == base).all())
        self.assertTrue([x for x in self.avisos if x.startswith("CO01") and "RenderAllButSelectedColors" in x], self.avisos)

    def test_el_filtro_actua_antes_de_apilar_el_a_se_ve_entero(self):
        """Medicion `solapa_dos_capas`: A (grande, capa 0) y B encima. Con el filtro solo-A se ve A entera (82 940 px) contra los 42 564 visibles sin filtro."""
        solapa = json.loads((DATOS / "co01_sintetico.json").read_text(encoding="utf-8"))["solapa_dos_capas"]
        self.assertGreater(solapa["e01_A"]["A_rojo"], solapa["e00_base"]["A_rojo"])
        # el mismo caso con el dibujo del arnes anterior (C dentro de A y encima): el filtro [A] devuelve el area de A entera
        self.dibujo = dibujo_tres_colores
        a_sin, a_con = self.rgba([]), self.rgba([xml_co([HEX[ID_A]], palette=PALETA_PLANTILLA)])
        self.assertGreater(self.cuenta(a_con, COL_A), self.cuenta(a_sin, COL_A))
        self.assertEqual(self.cuenta(a_con, COL_C), 0)


# ---------------------------------------------------------------------------------------------------- PL01: la paleta declarada manda
ID_P = 0x0D00000000000041
COL_INTERNO, COL_ESCENA, COL_ELEMENTO = (200, 30, 30), (30, 200, 30), (30, 30, 200)


def tvg_un_relleno(con_copia_interna=True):
    """Un rectangulo relleno con el id ID_P; la paleta interna del .tvg lo trae (rojo) o no."""
    co, _ = w.forma(w.rectangulo(-500, -300, 500, 300), relleno=ID_P)
    paleta = ([{"id": ID_P, "rgba": COL_INTERNO + (255,), "nombre": "p"}] if con_copia_interna
              else [{"id": 0x0D00000000000042, "rgba": (1, 2, 3, 255), "nombre": "otro"}])
    return w.escribir({"paleta": paleta, "artes": {"colour": co}})


def fila_plt(rgb, cid=ID_P, alfa=255):
    return "Solid    %-26s 0x%016X %3d %3d %3d %3d\n" % ("p", cid, *rgb, alfa)


class TestPaletaDeclarada(Base):
    """PL01: el color de un id sale de la paleta declarada (la de la escena gana sobre la del elemento), no de la copia interna del .tvg."""

    def hornea(self, tvg, escena=None, elemento=None, declarar_escena=True, declarar_elemento=True, lista=None):
        self._n += 1
        b = B()
        b.read("R")
        b.salida("R")
        carpeta = self.dir / ("e%d" % self._n)
        ruta = U.escribir_escena(carpeta, b.spec(), RES, con_dibujo=False)
        d = carpeta / "elements" / "Dibujo_A"
        d.mkdir(parents=True, exist_ok=True)
        (d / "Dibujo_A-1.tvg").write_bytes(tvg)
        for base, texto, declarar in ((carpeta, escena, declarar_escena), (d, elemento, declarar_elemento)):
            if texto is not None:
                (base / "palette-library").mkdir(exist_ok=True)
                (base / "palette-library" / "Paleta.plt").write_text(CAB_PLT + "\n" + texto, encoding="utf-8")
                if declarar:
                    (base / "PALETTE_LIST").write_text(CAB_LISTA + '\npalette-library/Paleta LINK "x"\n', encoding="utf-8")
        if lista is not None:
            (carpeta / "PALETTE_LIST").write_text(lista, encoding="utf-8")
        h = hornear(ruta, 1, fondo="transparente")
        self.avisos = h.avisos
        return h.scene_ir

    @staticmethod
    def rellenos(ir):
        out = []

        def rec(lista):
            for n in lista:
                if n["type"] == "shape" and "fill" in n:
                    out.append(n["fill"]["paint"])
                rec(n.get("children", []))
        rec(ir["layers"])
        return out

    @staticmethod
    def hexa(rgb):
        return "#%02x%02x%02x" % rgb

    def color(self, *a, **k):
        (p,) = self.rellenos(self.hornea(*a, **k))
        return p["color"]

    def test_pl01_sin_paleta_declarada_vale_la_copia_interna(self):
        self.assertEqual(self.color(tvg_un_relleno()), self.hexa(COL_INTERNO))

    def test_pl01_la_paleta_declarada_de_la_escena_manda_sobre_la_copia_interna_del_tvg(self):
        """Antes: el color no cambiaba aunque se editara la paleta declarada, porque se leia la copia de paleta que lleva el .tvg."""
        self.assertEqual(self.color(tvg_un_relleno(), escena=fila_plt(COL_ESCENA)), self.hexa(COL_ESCENA))

    def test_pl01_editar_la_paleta_declarada_cambia_el_color(self):
        for rgb in ((10, 20, 30), (200, 100, 50)):
            self.assertEqual(self.color(tvg_un_relleno(), escena=fila_plt(rgb)), self.hexa(rgb))

    def test_pl01_la_de_la_escena_gana_sobre_la_del_elemento(self):
        self.assertEqual(self.color(tvg_un_relleno(), escena=fila_plt(COL_ESCENA), elemento=fila_plt(COL_ELEMENTO)), self.hexa(COL_ESCENA))

    def test_pl01_la_del_elemento_vale_si_la_escena_no_define_el_id(self):
        self.assertEqual(self.color(tvg_un_relleno(), escena=fila_plt((9, 9, 9), cid=0x0D00000000000099), elemento=fila_plt(COL_ELEMENTO)), self.hexa(COL_ELEMENTO))

    def test_pl01_un_id_que_el_tvg_no_trae_en_su_paleta_se_pinta_con_la_declarada(self):
        self.assertEqual(self.color(tvg_un_relleno(con_copia_interna=False), escena=fila_plt(COL_ESCENA)), self.hexa(COL_ESCENA))

    def test_pl01_una_paleta_no_declarada_no_se_usa(self):
        """PLT-v0 §5: lo que esta en `palette-library` pero no en `PALETTE_LIST` no se carga."""
        self.assertEqual(self.color(tvg_un_relleno(), escena=fila_plt(COL_ESCENA), declarar_escena=False), self.hexa(COL_INTERNO))

    def test_pl01_una_paleta_declarada_sin_archivo_no_rompe(self):
        self.assertEqual(self.color(tvg_un_relleno(), lista=CAB_LISTA + '\npalette-library/Falta LINK "x"\n'), self.hexa(COL_INTERNO))

    def test_pl01_el_alfa_viene_de_la_paleta_declarada(self):
        self.assertEqual(self.color(tvg_un_relleno(), escena=fila_plt(COL_ESCENA, alfa=128)), self.hexa(COL_ESCENA) + "80")

    def test_pl01_un_degradado_declarado_manda_sobre_un_solido_interno(self):
        """El id es un solido en la copia del .tvg y un `Gradient` en la paleta de la escena: se dibuja el degradado."""
        gr = plt_texto("Linear", [(0.0, (0, 0, 0, 255)), (100.0, (255, 255, 255, 255))], cid="%016x" % ID_P).split("\n", 1)[1]
        self.assertEqual([p["type"] for p in self.rellenos(self.hornea(tvg_un_relleno(), escena=gr))], ["linear"])

    def test_pl01_con_y_sin_filtro_de_co01_el_color_sale_de_la_declarada(self):
        """Los dos caminos de color (con y sin centinelas de CO01) resuelven por la declarada."""
        from sightread.tvg import decodificar
        m = decodificar(tvg_un_relleno())
        decl = {"%016x" % ID_P: {"tipo": "Solid", "id": "%016x" % ID_P, "nombre": "p", "rgba": COL_ESCENA + (255,)}}
        for colores in (None, frozenset({"%016x" % ID_P})):
            por_arte, _ = formas.por_arte_del_modelo(m, "T", None, colores, decl)
            (f,) = por_arte["colour"]
            self.assertEqual(f["fill"]["paint"]["color"], self.hexa(COL_ESCENA), colores)


if __name__ == "__main__":
    unittest.main()
