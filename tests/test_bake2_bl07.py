"""Horneador v2, Paso 5j: BL07 (desenfoque gaussiano fuera de lo medido, direccional con `Angle` y `Bidirectional`) y WR01 (varios WRITE encendidos).

Los casos de `tests/datos/bl07_casos.json` y `tests/datos/wr01_casos.json` son la entrega de Sala A (Harmony 24.0.2, escenas sinteticas abstractas); los
valores esperados salen de ahi y las pruebas cargan el caso por su id. Lo que no se pudo reproducir sin Harmony (el error de imagen contra el render de
Harmony) se sustituye por una comprobacion independiente: momentos de la respuesta del desenfoque (corrimiento del centroide y covarianza) contra los
numeros medidos, y `crates/pegcraft-scene-ir/tests/desenfoque_bl07.rs` + `layer.rs` contra el nucleo 2D directo.

    python -m unittest discover -s tests -p "test_bake2_bl07.py"      (con un Python que tenga numpy y Pillow)

Las que dibujan necesitan el binario `pegcraft-render` (de este arbol: `PEGCRAFT_EXE`) y se saltan sin el.
"""
import json
import math
import subprocess
import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import bake2_util as U  # noqa: E402
from test_bake2_3b import COLUMNA, ELEMENTO, Base  # noqa: E402
from test_bake2_3c import R1920, Base3c, _gauss_read, aplanar  # noqa: E402

from pegcraft import config  # noqa: E402
from pegcraft.bake2 import efectos as F, hornear  # noqa: E402

DATOS = Path(__file__).resolve().parent / "datos"
BL07 = json.loads((DATOS / "bl07_casos.json").read_text(encoding="utf-8"))
WR01 = json.loads((DATOS / "wr01_casos.json").read_text(encoding="utf-8"))
ISO = {c["id"]: c for c in BL07["casos_isotropicos"]}
DIR = {c["id"]: c for c in BL07["casos_direccionales"]}
WR = {c["id"]: c for c in WR01["casos"]}


def perilla(k):
    """Blurriness que da exactamente `k` con Truck_Factor = N, S = 1, 1920 px (`k = floor(2,7 B)`): la de la fuente de los casos, (k + 0,5) / 2,7."""
    return (k + 0.5) / 2.7


class TestBL07Sigma(unittest.TestCase):
    def test_ley_de_sigma_contra_la_tabla_medida(self):
        for c in ISO.values():
            k = c["k"]
            self.assertEqual(F.k_gauss(perilla(k), 1.0, 1920), k, c["id"])
            s = F.sigma_gauss(perilla(k), 1.0, 1920)
            self.assertAlmostEqual(s, c["sigma_ley_px"], delta=0.01, msg=c["id"])
            self.assertAlmostEqual(s, c["sigma_medido_px"], delta=c["tolerancia_sigma_px"], msg=c["id"])

    def test_los_dos_tramos_y_la_meseta(self):
        self.assertAlmostEqual(F.sigma_de_k(40), 0.9872 * 40, places=9)
        self.assertAlmostEqual(F.sigma_de_k(41), 0.9873 * 41 - 1.166, places=9)
        self.assertAlmostEqual(F.sigma_de_k(162), 0.9873 * 162 - 1.166, places=9)
        self.assertEqual(F.sigma_de_k(0), 0.0)
        # meseta_40_41: el sigma medido es el mismo (39,521); la ley por tramos los deja a menos de la tolerancia de sigma
        self.assertLess(abs(F.sigma_de_k(41) - F.sigma_de_k(40)), ISO["iso_k41"]["tolerancia_sigma_px"])
        # desde k = 42 vuelve a subir ~0,99 por unidad
        self.assertAlmostEqual(F.sigma_de_k(43) - F.sigma_de_k(42), 0.9873, places=9)

    def test_truck_factor_y_n_dan_el_mismo_sigma_con_el_mismo_k(self):
        # truck_Y_igual_N: Blurriness 31, 37,1, 53,1, 74,2, 100 con S = 0,3 equivalen a k = 25, 30, 43, 60, 81 con Truck N
        for b, k in ((31, 25), (37.1, 30), (53.1, 43), (74.2, 60), (100, 81)):
            self.assertEqual(F.k_gauss(b, 0.3, 1920), k, b)
            self.assertEqual(F.sigma_gauss(b, 0.3, 1920), F.sigma_gauss(perilla(k), 1.0, 1920), b)

    def test_los_limites_de_lo_medido(self):
        self.assertFalse(F.fuera_de_lo_medido_gauss(perilla(100), 1.0, 1920))
        self.assertTrue(F.fuera_de_lo_medido_gauss(perilla(101), 1.0, 1920))
        self.assertFalse(F.fuera_de_lo_medido_gauss(perilla(162), 1.0, 1920, direccional=True))
        self.assertTrue(F.fuera_de_lo_medido_gauss(perilla(163), 1.0, 1920, direccional=True))


def _direccional(c, **extra):
    """Escena de un READ con el desenfoque de las `opciones` de un caso direccional (Truck_Factor N, S = 1)."""
    o = c["opciones"]
    attrs = {"directional": True, "horizontal": o["Horizontal"], "vertical": o["Vertical"], "angle": o.get("Angle", 0)}
    if o.get("Bidirectional") == "N":
        attrs["bidirectional"] = False
    attrs.update(extra)
    return _gauss_read(1, truck=False, **attrs)


class TestBL07Direccional(Base3c):
    def nodo_blur(self, c, **extra):
        ir = self.ir(_direccional(c, **extra), R1920)
        return [n for n in aplanar(ir) if "blur" in n][0]

    def test_sigma_por_eje_contra_los_casos(self):
        for c in DIR.values():
            n = self.nodo_blur(c)
            if "sigma_x_ley" in c:                        # Angle 0, sin Bidirectional: sigma x = H, sigma y = V
                self.assertAlmostEqual(n["blur"], c["sigma_x_ley"], delta=c["sigma_x_ley"] * c["tolerancia_sigma_rel"] + 0.01, msg=c["id"])
                self.assertAlmostEqual(n.get("blur_v", n["blur"]), c["sigma_y_ley"], delta=c["sigma_y_ley"] * c["tolerancia_sigma_rel"] + 0.01, msg=c["id"])
            else:
                sh, sv = c["sigma_H_V_ley"]
                self.assertAlmostEqual(n["blur"], sh, delta=sh * 0.015 + 0.01, msg=c["id"])
                self.assertAlmostEqual(n.get("blur_v", n["blur"]), sv, delta=sv * 0.015 + 0.01, msg=c["id"])

    def test_angulo_y_bidireccional_se_emiten_en_el_documento(self):
        for c in DIR.values():
            o = c["opciones"]
            n = self.nodo_blur(c)
            iso = o["Horizontal"] == o["Vertical"] and o.get("Bidirectional") != "N"
            if o.get("Bidirectional") == "N":
                self.assertTrue(n.get("blur_one_sided"), c["id"])
            else:
                self.assertNotIn("blur_one_sided", n, c["id"])
            if iso:
                self.assertNotIn("blur_v", n, c["id"])              # el angulo no cuenta con H = V simetrico: el documento queda isotropico
                self.assertNotIn("blur_angle", n, c["id"])
            elif o.get("Angle", 0) % 360 != 0:
                self.assertAlmostEqual(n["blur_angle"], math.radians(o["Angle"]), places=12, msg=c["id"])
            else:
                self.assertNotIn("blur_angle", n, c["id"])

    def test_bidirectional_n_sin_directional_no_cambia_nada(self):
        # bidireccional_N_sin_directional (BL01): sin Directional = Y, `Bidirectional` y `Angle` no hacen nada
        n = [m for m in aplanar(self.ir(_gauss_read(1, truck=False, bidirectional=False, angle=30), R1920)) if "blur" in m][0]
        self.assertNotIn("blur_one_sided", n)
        self.assertNotIn("blur_angle", n)
        self.assertNotIn("blur_v", n)

    def test_un_eje_en_cero_deja_su_sigma_en_cero(self):
        n = self.nodo_blur(DIR["d_h60v0"])
        self.assertEqual(n["blur_v"], 0.0)

    def test_avisos_de_lo_no_medido(self):
        self.nodo_blur(DIR["d_h20v8"])
        self.assertFalse(self.avisa("BL07"), self.avisos)                                   # medido: sin aviso
        self.ir(_gauss_read(1, truck=False, directional=True, horizontal=70, vertical=8, angle=0), R1920)      # k = 189 > 162
        self.assertTrue(self.avisa("BL07: k = 189"), self.avisos)
        self.ir(_gauss_read(30, truck=False, iterations=2), R1920)                          # Iterations > 1 con k = 81
        self.assertTrue(self.avisa("BL07: Iterations = 2"), self.avisos)
        self.ir(_gauss_read(20, truck=False), (960, 540))                                   # k = 27 a 960 de ancho
        self.assertTrue(self.avisa("a 960 px de ancho"), self.avisos)
        self.ir(_gauss_read(2, truck=False, iterations=2), R1920)                           # k = 5 <= 21: BL01 lo midio
        self.assertFalse(self.avisa("BL07"), self.avisos)


@unittest.skipUnless(U.HAY_EXE, "falta el binario pegcraft-render")
class TestBL07Imagen(Base3c):
    """Del XML a la imagen (alfa del render): corrimiento y orientacion, medidos contra los numeros de los casos."""

    def alfa(self, c, **extra):
        """Alfa del render de la placa (cuadrado de 100 px, alfa 0,7: como la fuente medida, de pico alto para que el 8 bits no recorte las colas)
        con el desenfoque que el horneador deduce de las opciones de `c`; `c = None` es la placa sin desenfocar."""
        import numpy as np
        from PIL import Image
        if c is None:
            nodo = {"blur": 0.0}
        else:
            nodo = [n for n in aplanar(self.ir(_direccional(c, **extra), R1920)) if "blur" in n][0]
        placa = {"type": "shape", "id": "placa", "geometry": {"rect": {"x": 910, "y": 490, "width": 100, "height": 100}},
                 "fill": {"paint": {"type": "solid", "color": "#ffffffb2"}}}
        grupo = {"type": "group", "id": "g", "children": [placa], **{k: v for k, v in nodo.items() if k.startswith("blur")}}
        self._n += 1
        ir = {"scene_ir": 1.3, "canvas": {"width": 1920, "height": 1080}, "layers": [grupo]}
        ruta = self.dir / ("ir%d.json" % self._n)
        ruta.write_text(json.dumps(ir), encoding="utf-8")
        png = self.dir / ("ir%d.png" % self._n)
        r = subprocess.run([str(config.EXE), "scene-ir", str(ruta), "--out", str(png)], capture_output=True, text=True)
        self.assertEqual(r.returncode, 0, r.stderr[-300:])
        with Image.open(png) as im:
            return np.asarray(im.convert("RGBA"), dtype=np.float64)[:, :, 3] / 255.0

    @staticmethod
    def momentos(a):
        import numpy as np
        ys, xs = np.mgrid[0:a.shape[0], 0:a.shape[1]]
        m = a.sum()
        cx, cy = (a * xs).sum() / m, (a * ys).sum() / m
        return m, cx, cy, (a * (xs - cx) ** 2).sum() / m, (a * (ys - cy) ** 2).sum() / m, (a * (xs - cx) * (ys - cy)).sum() / m

    def test_el_corrimiento_del_unilateral_va_hacia_mas_u(self):
        base = self.momentos(self.alfa(None))
        for id_ in ("bi_a0_h20v0", "bi_a90_h20v0", "bi_a180_h20v0", "bi_a270_h20v0", "bi_a45_h20v0", "bi_a135_h20v0", "bi_a30_h20v0", "bi_a0_h20v8", "bi_a45_h20v20"):
            c = DIR[id_]
            m = self.momentos(self.alfa(c))
            dx, dy = m[1] - base[1], m[2] - base[2]
            ex, ey = c["desplazamiento_centroide_px"]
            self.assertAlmostEqual(dx, ex, delta=2.5, msg=f"{id_}: dx {dx:.2f} frente a {ex}")
            self.assertAlmostEqual(dy, ey, delta=2.5, msg=f"{id_}: dy {dy:.2f} frente a {ey}")
            self.assertAlmostEqual(m[0] / base[0], 1.0, delta=0.02, msg=f"{id_}: masa")

    def test_la_covarianza_de_un_giro_tiene_la_orientacion_medida(self):
        base = self.momentos(self.alfa(None))
        for id_ in ("a30_h20v8", "am45_h20v8", "a180_h20v8", "a45_h14v14", "d_h20v8", "d_h8v20"):
            c = DIR[id_]
            m = self.momentos(self.alfa(c))
            añadida = (m[3] - base[3], m[4] - base[4], m[5] - base[5])
            for obt, esp, nombre in zip(añadida, c.get("varianza_anadida_xx_yy_xy", (None,) * 3), ("xx", "yy", "xy")):
                if esp is None:
                    continue
                self.assertAlmostEqual(obt, esp, delta=0.06 * max(abs(esp), 400.0), msg=f"{id_} {nombre}: {obt:.1f} frente a {esp}")

    def test_angle_90_intercambia_los_ejes(self):
        # angle90_intercambia: Angle 90 con (H, V) = (20, 8) es identico a Angle 0 con (8, 20)
        a = self.alfa({"opciones": {"Horizontal": 20, "Vertical": 8, "Angle": 90}})
        b = self.alfa({"opciones": {"Horizontal": 8, "Vertical": 20, "Angle": 0}})
        self.assertEqual(float(abs(a - b).max()), 0.0)
        # angle 180 con el nucleo simetrico equivale a 0
        c = self.alfa({"opciones": {"Horizontal": 20, "Vertical": 8, "Angle": 180}})
        d = self.alfa({"opciones": {"Horizontal": 20, "Vertical": 8, "Angle": 0}})
        self.assertEqual(float(abs(c - d).max()), 0.0)


# ============================================================================================================ WR01
def _spec_write(escritos, fuera=(), grupos=()):
    """Tarjeta de color -> COMPOSITE -> WRITE por rama. `escritos`: [(rama, color, nombre_del_write, apagado, drawingName)] en el orden del archivo;
    las ramas de `grupos` van dentro de un grupo `G<rama>`; `fuera`: ramas sin WRITE (solo tarjeta y composite)."""
    nodos = []
    for rama, color, nombre, apagado, dibujo in escritos:
        sub = [{"tipo": "COLOR_CARD", "nombre": "c" + rama, "attrs": {"depth": 0, "offsetZ": {"val": -12.0, "defaultValue": -12}, "color/red": color[0],
               "color/green": color[1], "color/blue": color[2], "color/alpha": 255, "color/preferredUi": "separate"}},
               {"tipo": "COMPOSITE", "nombre": "k" + rama},
               {"tipo": "WRITE", "nombre": nombre, "apagado": apagado, "attrs": {"drawingName": dibujo, "leadingZeros": 4, "drawingType": "PNG4"}}]
        enl = [{"origen": "c" + rama, "destino": "k" + rama, "puerto_destino": 0}, {"origen": "k" + rama, "destino": nombre}]
        if rama in grupos:
            nodos.append({"tipo": "GROUP", "nombre": "G" + rama, "nodos": sub, "enlaces": enl})
        else:
            nodos.extend(sub)
    enlaces = []
    for rama, color, nombre, apagado, dibujo in escritos:
        if rama not in grupos:
            enlaces += [{"origen": "c" + rama, "destino": "k" + rama, "puerto_destino": 0}, {"origen": "k" + rama, "destino": nombre}]
    return {"nombre": "wr01", "fotogramas": 1, "elementos": [ELEMENTO], "columnas": [COLUMNA], "nodos": nodos, "enlaces": enlaces}


ROJO, VERDE, AZUL = (255, 0, 0), (0, 255, 0), (0, 0, 255)


def _w(rama, nombre=None, apagado=False, dibujo=None):
    color = {"a": ROJO, "b": VERDE, "c": AZUL}[rama]
    return (rama, color, nombre or "w" + rama, apagado, dibujo or "frames/" + rama + "-")


class TestWR01(Base):
    def hornea(self, spec, **kw):
        self._n += 1
        ruta = U.escribir_escena(self.dir / ("e%d" % self._n), spec, (960, 540))
        h = hornear(ruta, 1, fondo="transparente", **kw)
        self.avisos = h.avisos
        return h

    def color(self, h):
        """Color de la tarjeta que llega a la salida elegida (`#rrggbb...` del primer relleno solido del documento)."""
        fills = [n["fill"]["paint"]["color"][:7] for n in aplanar(h.scene_ir) if n.get("fill")]
        self.assertTrue(fills, "sin relleno en el documento")
        return {"#ff0000": "rojo", "#00ff00": "verde", "#0000ff": "azul"}[fills[0]]

    def avisa(self, texto):
        return any(texto in a for a in self.avisos)

    def test_cada_write_se_renderiza_solo_desde_su_cadena(self):
        # orden_abc / orden_cba: cada salida tiene el color de su rama, en cualquier orden del archivo
        for orden in ("abc", "cba"):
            spec = _spec_write([_w(r) for r in orden])
            for r, esperado in (("a", "rojo"), ("b", "verde"), ("c", "azul")):
                self.assertEqual(self.color(self.hornea(spec, salida="w" + r)), esperado, f"{orden} w{r}")

    def test_la_referencia_es_el_primer_write_del_archivo(self):
        self.assertEqual(self.color(self.hornea(_spec_write([_w("a"), _w("b"), _w("c")]))), "rojo")        # orden_abc
        self.assertEqual(self.color(self.hornea(_spec_write([_w("c"), _w("b"), _w("a")]))), "azul")        # orden_cba: getNodes = [c, b, a]
        # nombres_invertidos: el nombre no ordena
        h = self.hornea(_spec_write([_w("a", "zz"), _w("b", "mm"), _w("c", "aa")]))
        self.assertEqual(self.color(h), "rojo")

    def test_un_write_apagado_no_cuenta(self):
        self.assertEqual(self.color(self.hornea(_spec_write([_w("a", apagado=True), _w("b"), _w("c")]))), "verde")        # apagado_a
        self.assertEqual(self.color(self.hornea(_spec_write([_w("a", apagado=True), _w("b", apagado=True), _w("c")]))), "azul")        # apagado_ab
        with self.assertRaises(ValueError) as e:                                                                         # todos_apagados
            self.hornea(_spec_write([_w("a", apagado=True), _w("b", apagado=True), _w("c", apagado=True)]))
        self.assertIn("no tiene un nodo WRITE", str(e.exception))

    def test_los_write_de_la_raiz_van_antes_que_los_de_los_grupos(self):
        # write_en_grupo_a: GA/wa primero en el archivo, wb y wc en la raiz: getNodes = [wb, wc, GA/wa]
        spec = _spec_write([_w("a"), _w("b"), _w("c")], grupos=("a",))
        self.assertEqual(self.color(self.hornea(spec)), "verde")
        self.assertEqual(self.color(self.hornea(spec, salida="Top/Ga/wa")), "rojo")                                      # y el del grupo se renderiza con su color
        # write_en_grupo_todos: [GA/wa, GB/wb, GC/wc]
        self.assertEqual(self.color(self.hornea(_spec_write([_w("c"), _w("b"), _w("a")], grupos=("a", "b", "c")))), "azul")
        self.assertEqual(self.color(self.hornea(_spec_write([_w("a"), _w("b"), _w("c")], grupos=("a", "b", "c")))), "rojo")

    def test_un_display_conectado_no_cambia_nada(self):
        # display_conectado: dos WRITE y un DISPLAY conectado al composite de b
        spec = _spec_write([_w("a"), _w("b")])
        spec["nodos"].append({"tipo": "DISPLAY", "nombre": "Pantalla"})
        spec["enlaces"].append({"origen": "kb", "destino": "Pantalla"})
        self.assertEqual(self.color(self.hornea(spec)), "rojo")
        # solo_display: sin WRITE se mantiene lo de hoy (el primer DISPLAY; Harmony -batch no escribe nada)
        solo = _spec_write([_w("b")])
        solo["nodos"] = [n for n in solo["nodos"] if n["tipo"] != "WRITE"] + [{"tipo": "DISPLAY", "nombre": "Pantalla"}]
        solo["enlaces"] = [{"origen": "cb", "destino": "kb", "puerto_destino": 0}, {"origen": "kb", "destino": "Pantalla"}]
        self.assertEqual(self.color(self.hornea(solo)), "verde")

    def test_el_aviso_de_varios_write_es_informativo_y_cita_el_primero(self):
        self.hornea(_spec_write([_w("a", "Write"), _w("b", "Write_1")]))                                   # referencia_banco_primer_write
        self.assertTrue(self.avisa("WR01: 2 nodos WRITE encendidos: la referencia es la del primero"), self.avisos)
        self.assertFalse(self.avisa("no se llama Write"), self.avisos)
        self.hornea(_spec_write([_w("a")]))                                                                # uno solo: sin aviso
        self.assertFalse(self.avisa("WR01"), self.avisos)

    def test_el_limite_primero_del_archivo_contra_nombre_write_va_con_aviso(self):
        # real_primero_vs_nombre: el primero NO se llama Write; no se distinguen y se usa el primero
        h = self.hornea(_spec_write([_w("a", "Write_1"), _w("b", "Write")]))
        self.assertEqual(self.color(h), "rojo")
        self.assertTrue(self.avisa("no se llama Write"), self.avisos)

    def test_dos_write_con_la_misma_ruta_de_salida_no_son_reproducibles(self):
        # mismo_drawingName_3
        h = self.hornea(_spec_write([_w("a", dibujo="frames/x-"), _w("b", dibujo="frames/x-"), _w("c", dibujo="frames/x-")]))
        self.assertTrue(self.avisa("misma ruta de salida"), self.avisos)
        self.assertEqual(self.color(h), "rojo")
        self.hornea(_spec_write([_w("a"), _w("b")]))
        self.assertFalse(self.avisa("misma ruta de salida"), self.avisos)

    def test_los_casos_del_banco_estan_todos_cubiertos(self):
        # cada id de casos_WR01.json tiene su prueba: lo que depende del script de Harmony (render de un WRITE apagado) o no tiene dato no se prueba aqui
        cubiertos = {"orden_abc", "orden_cba", "nombres_invertidos", "apagado_a", "apagado_ab", "todos_apagados", "mismo_drawingName_3", "write_en_grupo_a",
                     "write_en_grupo_todos", "display_conectado", "solo_display", "referencia_banco_primer_write", "real_primero_vs_nombre"}
        sin_prueba = {"render_script_de_apagado"}        # `render.renderNodes` por script de Harmony: este motor no rinde un WRITE apagado (se omite, como la CLI)
        self.assertEqual(set(WR) - cubiertos - sin_prueba, set())
        self.assertTrue(sin_prueba <= set(WR))


if __name__ == "__main__":
    unittest.main()
