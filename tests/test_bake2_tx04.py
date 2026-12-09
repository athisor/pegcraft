"""Horneador v2, Paso 5n: TX04 (relleno de textura con imagen propia: mosaico, matriz TGCO completa, filtro por eje, reduccion, fuente `.tga`).

Los casos son los de la entrega de Sala A de TX04: `tests/datos/tx04/casos_TX04.json` (medido en Harmony 24 `-batch` con una imagen sintetica de 96x64, que aqui se
genera en codigo: 3 `TGCO` a las escalas del READ 1,0, 0,4 y 0,15, mas controles negativos). La entrega trae numeros (`px_ok` del modelo contra Harmony), no los
pixeles de Harmony: el valor esperado de cada prueba de dibujo sale de un oraculo en numpy escrito aparte del codigo bajo prueba (el pseudocodigo de `regla_TX04.md`), con las
matrices y las escalas de los casos como datos. Se mide la distancia entre el horneado y el oraculo (no contra Harmony).

    python -m unittest discover -s tests -p "test_bake2_tx04.py"      (un Python con numpy y Pillow para las que dibujan)

Las que dibujan necesitan el binario `pegcraft-render` de este arbol (`PEGCRAFT_EXE`) y se saltan sin el.
"""
import base64
import json
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import bake2_util as U  # noqa: E402
from test_bake2_tx02 import AL, AN, HEX_T, K, M0, RES, BaseTX, _recorre, caja_tgco, mundo, px_ok, textura_sintetica, tvg  # noqa: E402

from pegcraft import config  # noqa: E402
from pegcraft.bake2 import degradados as D, formas as FO, texturas as TX  # noqa: E402
from sightread.tvg import decodificar  # noqa: E402

DATOS = Path(__file__).resolve().parent / "datos" / "tx04"
TX04 = json.loads((DATOS / "casos_TX04.json").read_text(encoding="utf-8"))
CASOS = {nombre: v for nombre, v in TX04["tgco"].items() if isinstance(v, dict)}
REGION = (480, 270, 1440, 810)                  # la forma de las pruebas de dibujo, en px del lienzo (a cualquier escala del READ)
ESCALAS = {"1.0": 1.0, "0.4": 0.4, "0.15": 0.15}
SHA_TEXTURA = "f7246adad7c74d264cac51305b573cc3f082d4636284d99f6136ede291571ad0"


def textura_entrega():
    """`(ancho, alto, rgba)` de la imagen sintetica de la entrega (96x64, opaca), generada con la descripcion de `casos_TX04.json` (`textura.nota`): R = x*255/95 y
    G = y*255/63 (division entera), B = 128 o 40 en damero de 8x8 (128 donde `x//8 + y//8` es impar), rojo puro en las 8 filas y 24 columnas de arriba-izquierda y azul
    puro en 8x8 abajo-derecha. Su sha256 es el de los pixeles del PNG de la entrega (`textura_sintetica_96x64.png`, no versionado: un repositorio publico no admite `.png`).
    OJO: el PNG en base64 de `casos_TX04.json` NO es esa imagen (4896 de 6144 pixeles distintos, casi todos transparentes): no se usa."""
    import hashlib
    rgba = bytearray()
    for y in range(64):
        for x in range(96):
            if y < 8 and x < 24:
                rgba += bytes([255, 0, 0, 255])
            elif y >= 56 and x >= 88:
                rgba += bytes([0, 0, 255, 255])
            else:
                rgba += bytes([x * 255 // 95, y * 255 // 63, 128 if (x // 8 + y // 8) % 2 else 40, 255])
    assert hashlib.sha256(rgba).hexdigest() == SHA_TEXTURA, "la imagen generada no es la de la entrega"
    return 96, 64, bytes(rgba)


# ---------------------------------------------------------------------------------------------------- oraculo (regla_TX04.md, aparte del codigo bajo prueba)
def oraculo(textura, M, S, region=REGION, k=K, traspuesta=False, mosaico=True, n_caja=8):
    """RGBA premultiplicado (alto, ancho, 4) en 0..255 (float) del lienzo, con `region` (px) pintada y el resto en 0.

    `X = a u + c v + e`, `Y = b u + d v + f` (`traspuesta`: `X = a u + b v + e`, `Y = c u + d v + f`), `px = (960 + k X S, 540 - k Y S)`, `u` hacia la derecha y `v` hacia arriba
    (la fila 0 de la imagen en `v = 1`); mosaico `u - floor(u)`; por eje de la imagen, afilado `t' = clamp((t - 0,5) s + 0,5, 0, 1)` si `s > 1` y bilineal normal si no, con
    `s = |columna| k S / lado`; con algun `s < 1`, promedio de `n_caja x n_caja` muestras por pixel."""
    import numpy as np
    an, al, rgba = textura
    t = np.frombuffer(rgba, np.uint8).reshape(al, an, 4).astype(np.float64) / 255.0
    t = np.concatenate([t[..., :3] * t[..., 3:], t[..., 3:]], axis=2)
    a, b, c, d, e, f = M
    A = np.array([[a, b], [c, d]]) if traspuesta else np.array([[a, c], [b, d]])
    inv = np.linalg.inv(A)
    su, sv = float(np.hypot(*A[:, 0])) * k * S / an, float(np.hypot(*A[:, 1])) * k * S / al
    x0, y0, x1, y1 = region
    ys, xs = np.mgrid[y0:y1, x0:x1]

    def muestra(ox, oy):
        X = (xs + ox - 960) / (k * S)
        Y = (540 - (ys + oy)) / (k * S)
        u = inv[0, 0] * (X - e) + inv[0, 1] * (Y - f)
        v = inv[1, 0] * (X - e) + inv[1, 1] * (Y - f)
        if mosaico:
            u, v = u - np.floor(u), v - np.floor(v)
        tx, ty = u * an - 0.5, (1 - v) * al - 0.5
        fx, fy = np.floor(tx), np.floor(ty)
        wx = (np.clip((tx - fx - 0.5) * su + 0.5, 0, 1) if su > 1 else tx - fx)[..., None]
        wy = (np.clip((ty - fy - 0.5) * sv + 0.5, 0, 1) if sv > 1 else ty - fy)[..., None]
        i0, j0, i1, j1 = fx.astype(int), fy.astype(int), fx.astype(int) + 1, fy.astype(int) + 1
        if mosaico:
            i0, i1, j0, j1 = i0 % an, i1 % an, j0 % al, j1 % al
        else:
            i0, i1, j0, j1 = np.clip(i0, 0, an - 1), np.clip(i1, 0, an - 1), np.clip(j0, 0, al - 1), np.clip(j1, 0, al - 1)
        arriba = t[j0, i0] * (1 - wx) + t[j0, i1] * wx
        abajo = t[j1, i0] * (1 - wx) + t[j1, i1] * wx
        return arriba * (1 - wy) + abajo * wy

    if min(su, sv) >= 1:
        r = muestra(0.5, 0.5)
    else:
        r = sum(muestra((i + 0.5) / n_caja, (j + 0.5) / n_caja) for j in range(n_caja) for i in range(n_caja)) / (n_caja * n_caja)
    lienzo = np.zeros((RES[1], RES[0], 4))
    lienzo[y0:y1, x0:x1] = r * 255.0
    return lienzo, (su, sv)


def forma_de_region(S, region=REGION, k=K):
    """Rectangulo `(x0, y0, x1, y1)` en unidades del dibujo (y hacia arriba) que el READ de escala `S` lleva a `region` (px) del lienzo."""
    px0, py0, px1, py1 = region
    return ((px0 - 960) / (k * S), (540 - py1) / (k * S), (px1 - 960) / (k * S), (540 - py0) / (k * S))


def hay_exe():
    try:
        import numpy  # noqa: F401
        from PIL import Image  # noqa: F401
    except ImportError:
        return False
    return U.HAY_EXE


@unittest.skipUnless(hay_exe(), "falta el binario pegcraft-render, numpy o Pillow")
class Dibuja(BaseTX):
    def render(self, h):
        import numpy as np
        from PIL import Image
        ruta = self.dir / "ir.json"
        ruta.write_text(json.dumps(h.scene_ir), encoding="utf-8")
        png = self.dir / "o.png"
        r = subprocess.run([str(config.EXE), "scene-ir", str(ruta), "--out", str(png)], capture_output=True, text=True)
        self.assertEqual(r.returncode, 0, r.stderr)
        with Image.open(png) as im:
            a = np.asarray(im.convert("RGBA"), dtype=np.float64)
        a[..., :3] = a[..., :3] * a[..., 3:] / 255.0
        return a

    def hornea_caso(self, nombre, escala):
        S = ESCALAS[escala]
        h = self.hornea(tvg([forma_de_region(S)], tuple(CASOS[nombre]["M"]), textura_entrega()), **{"scale/x": S, "scale/y": S})
        return h, S

    # ------------------------------------------------------------------------------------ los 3 TGCO a las 3 escalas, contra el oraculo
    def test_los_3_tgco_a_las_3_escalas_dan_lo_que_el_oraculo_de_la_regla(self):
        import numpy as np
        peor_ok, peor_dif = 1.0, 0.0
        for nombre in CASOS:
            for escala in ESCALAS:
                with self.subTest(caso=nombre, escala=escala):
                    h, S = self.hornea_caso(nombre, escala)
                    d = self.render(h)
                    esperado, s = oraculo(textura_entrega(), CASOS[nombre]["M"], S)
                    ok = px_ok(d, esperado, tol=2, anillo=REGION)
                    interior = (slice(REGION[1] + 2, REGION[3] - 2), slice(REGION[0] + 2, REGION[2] - 2))
                    dif = float(np.abs(d[interior] - esperado[interior]).max())
                    peor_ok, peor_dif = min(peor_ok, ok), max(peor_dif, dif)
                    if escala == "1.0":                                          # la entrega da `s` de cada caso a escala 1,0
                        self.assertAlmostEqual(s[0], CASOS[nombre]["s"][0], delta=0.01)
                        self.assertAlmostEqual(s[1], CASOS[nombre]["s"][1], delta=0.01)
                    self.assertGreaterEqual(ok, 0.999, (nombre, escala, ok, dif))
                    self.assertGreater(float((d[..., 3] > 0).sum()), 100000.0, "la textura debe verse en el lienzo (si no, el oraculo cierra por vacio)")
        print(f"\nTX04 casos: peor px_ok(tol 2) = {peor_ok:.5f}; mayor diferencia = {peor_dif:.2f} niveles")
        self.assertGreaterEqual(peor_ok, 0.999)

    def test_cada_control_negativo_de_la_entrega_falla_si_se_aplica(self):
        """Convencion traspuesta, sin mosaico y `k` distinto: el horneado (modelo completo) se aleja de cada uno, como en la entrega (0,003 a 0,46; 0,08 a 0,33; 0,02)."""
        for nombre in CASOS:
            h, S = self.hornea_caso(nombre, "1.0")
            d = self.render(h)
            textura = textura_entrega()
            M = CASOS[nombre]["M"]
            malos = {"traspuesta": oraculo(textura, M, S, traspuesta=True)[0], "sin_mosaico": oraculo(textura, M, S, mosaico=False)[0],
                     "k_0.286": oraculo(textura, M, S, k=0.286)[0], "k_0.290": oraculo(textura, M, S, k=0.290)[0]}
            for control, esperado in malos.items():
                with self.subTest(caso=nombre, control=control):
                    self.assertLess(px_ok(d, esperado, tol=8, anillo=REGION), 0.9)

    def test_la_convencion_de_la_entrega_esta_declarada_con_sus_controles(self):
        for nombre, v in TX04["px_ok_tol8_esc1.0"].items():
            self.assertEqual(sorted(v), ["convencion_a_c", "convencion_traspuesta"], nombre)
            self.assertLess(v["convencion_traspuesta"]["mosaico"], 0.5, nombre)
            self.assertLess(v["convencion_a_c"]["sin_mosaico"], 0.5, nombre)
        self.assertLess(TX04["barrido_k_forma_a_esc1.0"]["0.286"], 0.1)

    def test_el_mosaico_continua_la_imagen_mas_alla_de_su_caja(self):
        """El `TGCO` de giro de 68 grados: la caja del `TGCO` es 1 imagen y la forma abarca varias; un punto de la marca roja (arriba-izquierda) y otro de la azul
        (abajo-derecha) de la imagen sintetica, medidos en la imagen base y en repeticiones lejanas (la misma matriz con `u` o `v` mas), dan el mismo color."""
        import numpy as np
        h, S = self.hornea_caso("b_giro_68", "1.0")
        d = self.render(h)
        a, b, c, dd, e, f = CASOS["b_giro_68"]["M"]

        def px_de(u, v):
            X, Y = a * u + c * v + e, b * u + dd * v + f
            return int(round(960 + K * X * S)), int(round(540 - K * Y * S))

        colores = []
        for marca in ((0.12, 0.94), (0.96, 0.06)):                                   # centros de las marcas (24 x 8 texeles de arriba-izquierda; 8 x 8 de abajo-derecha)
            copias = []
            for i in range(-12, 13):
                for j in range(-12, 13):
                    p = px_de(marca[0] + i, marca[1] + j)
                    if REGION[0] + 6 <= p[0] < REGION[2] - 6 and REGION[1] + 6 <= p[1] < REGION[3] - 6:
                        copias.append(p)
            self.assertGreaterEqual(len(copias), 6, "la forma debe abarcar varias repeticiones")
            primero = d[copias[0][1], copias[0][0]]
            self.assertGreater(primero[3], 250.0)
            for p in copias:
                self.assertLessEqual(float(np.abs(d[p[1], p[0]] - primero).max()), 3.0, (marca, p))
            colores.append(primero)
        self.assertGreater(float(np.abs(colores[0] - colores[1]).max()), 100.0)        # control: la marca roja y la azul no son del mismo color


class Estructura(BaseTX):
    """Lo que no necesita dibujar: el nodo que sale, los avisos y la fuente de la imagen."""

    def tex(self):
        return AN, AL, textura_sintetica()

    def formas(self, M, declaradas=None, textura=None, rect=None):
        datos = tvg([rect or caja_tgco(M0)], M, textura or self.tex())
        return FO.por_arte_del_modelo(decodificar(datos), "T", declaradas=declaradas)

    def nodo_imagen(self, M, declaradas=None):
        por_arte, avisos = self.formas(M, declaradas)
        grupo = por_arte["colour"][0]
        return grupo["children"][0], avisos

    # ------------------------------------------------------------------------------------ la matriz completa
    def test_el_transform_del_nodo_image_es_la_matriz_completa(self):
        """`X = a u + c v + e`, `Y = b u + d v + f`, con `u = x/ancho` y `v = 1 - y/alto`: `[a/an, b/an, -c/al, -d/al, e + c, f + d]`."""
        for nombre, v in CASOS.items():
            with self.subTest(nombre):
                a, b, c, d, e, f = v["M"]
                img, _ = self.nodo_imagen(tuple(v["M"]))
                esperado = [a / AN, b / AN, -c / AL, -d / AL, e + c, f + d]
                for x, y in zip(img["transform"], esperado):
                    self.assertAlmostEqual(x, y, delta=1e-9 * max(1.0, abs(y)))
                # y la matriz lleva el texel (x, y) a la misma posicion que la formula de la regla
                for x, y in ((0, 0), (AN, 0), (0, AL), (AN / 2, AL / 3)):
                    u, vv = x / AN, 1 - y / AL
                    tx, ty = img["transform"][0] * x + img["transform"][2] * y + img["transform"][4], img["transform"][1] * x + img["transform"][3] * y + img["transform"][5]
                    self.assertAlmostEqual(tx, a * u + c * vv + e, delta=1e-6)
                    self.assertAlmostEqual(ty, b * u + d * vv + f, delta=1e-6)
                self.assertEqual(img["filter"], "sharp_box")
                self.assertEqual(img["repeat"], "tile")

    def test_la_matriz_completa_ya_no_avisa_giro_ni_eje_negativo_ni_desborde(self):
        for nombre, v in CASOS.items():
            with self.subTest(nombre):
                _, avisos = self.nodo_imagen(tuple(v["M"]))
                self.assertEqual([a for a in avisos if "girada o sesgada" in a or "eje negativo" in a or a.startswith("TX03")], [])

    def test_un_giro_de_90_grados_puro_no_es_singular_ni_avisa(self):
        a, d = 100.0, 60.0
        img, avisos = self.nodo_imagen((0.0, a, -d, 0.0, 5.0, 7.0))
        self.assertEqual([x for x in avisos if x.startswith("TX02")], [])
        self.assertEqual(img["transform"][:2], [0.0, a / AN])

    # ------------------------------------------------------------------------------------ lo que sigue sin medir avisa
    def test_el_espejo_en_y_avisa_y_el_espejo_en_x_no(self):
        _, avisos_x = self.nodo_imagen((-M0[0], 0.0, 0.0, M0[3], M0[4], M0[5]))
        self.assertEqual([a for a in avisos_x if "espejo" in a], [])
        _, avisos_y = self.nodo_imagen((M0[0], 0.0, 0.0, -M0[3], M0[4], M0[5]))
        self.assertTrue(any("espejo que no es el de x" in a for a in avisos_y), avisos_y)

    def test_una_matriz_singular_no_se_dibuja_y_avisa(self):
        por_arte, avisos = self.formas((M0[0], M0[3], M0[0] * 2, M0[3] * 2, 0.0, 0.0))              # columnas proporcionales
        self.assertEqual(por_arte, {})
        self.assertTrue(any("singular" in a for a in avisos), avisos)

    def declaradas(self, extra, archivo=None):
        fila = {"tipo": "Texture", "id": HEX_T, "nombre": "imagen", "rgba": None, "extra": extra}
        if archivo is not None:
            fila["archivo"] = archivo
        return {HEX_T: fila}

    def test_un_modo_distinto_de_tile_se_dibuja_una_vez_y_avisa(self):
        img, avisos = self.nodo_imagen(M0, self.declaradas("Stretch"))
        self.assertNotIn("repeat", img)
        self.assertTrue(any("no esta medido (solo Tile)" in a for a in avisos), avisos)
        img, avisos = self.nodo_imagen(M0, self.declaradas("Tile"))
        self.assertEqual(img["repeat"], "tile")
        self.assertEqual([a for a in avisos if a.startswith("TX03") or "modo" in a or "no tiene fila" in a], [])
        self.assertTrue(any("marcador rojo y transparente" in a for a in avisos), avisos)             # la fila existe pero el .tga no: se usa el TCTC con aviso (ver `Fuente`)

    def test_la_forma_que_desborda_la_imagen_avisa_solo_sin_mosaico(self):
        grande = (-500.0, -500.0, 5000.0, 5000.0)
        _, con_tile = self.formas(M0, self.declaradas("Tile"), rect=grande)
        self.assertEqual([a for a in con_tile if a.startswith("TX03")], [])
        _, sin_tile = self.formas(M0, self.declaradas("Stretch"), rect=grande)
        self.assertTrue(any(a.startswith("TX03") and "no se repite en mosaico" in a for a in sin_tile), sin_tile)

    def test_sin_fila_texture_o_sin_modo_se_asume_tile_con_aviso(self):
        img, avisos = self.nodo_imagen(M0)
        self.assertEqual(img["repeat"], "tile")
        self.assertTrue(any("no tiene fila Texture" in a for a in avisos), avisos)
        img, avisos = self.nodo_imagen(M0, self.declaradas(None))
        self.assertEqual(img["repeat"], "tile")
        self.assertTrue(any("no trae modo" in a for a in avisos), avisos)

    def test_una_textura_con_alfa_menor_que_255_avisa(self):
        rgba = bytearray(textura_sintetica())
        rgba[3] = 200
        _, avisos = self.formas(M0, textura=(AN, AL, bytes(rgba)))
        self.assertTrue(any("alfa menor que 255" in a for a in avisos), avisos)
        _, opaca = self.formas(M0)
        self.assertEqual([a for a in opaca if "alfa menor" in a], [])


class Fuente(BaseTX):
    """De donde sale la imagen: el `.tga` de `<paleta>_textures` manda; sin el, el `TCTC` con aviso (decision de TX04)."""

    def setUp(self):
        super().setUp()
        self.paleta = self.dir / "palette-library" / "mis_colores.plt"
        self.paleta.parent.mkdir(parents=True, exist_ok=True)
        self.paleta.write_bytes(b"ToonBoomAnimationInc PaletteFile 2\n")

    def tga(self, rgba, an=AN, al=AL, nombre=None, datos=None):
        """Escribe `<paleta>_textures/<id>.tga` con un TGA RLE de 32 bit hecho por Pillow (un codificador ajeno al lector bajo prueba)."""
        from PIL import Image
        carpeta = self.paleta.parent / "mis_colores_textures"
        carpeta.mkdir(exist_ok=True)
        ruta = carpeta / (nombre or f"{HEX_T}.tga")
        if datos is not None:
            ruta.write_bytes(datos)
        else:
            Image.frombytes("RGBA", (an, al), rgba).save(ruta, "TGA", compression="tga_rle")
        return ruta

    def formas(self, extra="Tile", tctc=True):
        datos = tvg([caja_tgco(M0)], M0, (AN, AL, textura_sintetica()))
        m = decodificar(datos)
        if not tctc:
            m["paleta"][HEX_T].pop("textura")
        fila = {"tipo": "Texture", "id": HEX_T, "nombre": "imagen", "rgba": None, "extra": extra, "archivo": self.paleta}
        return FO.por_arte_del_modelo(m, "T", declaradas={HEX_T: fila})

    def rgba_de(self, por_arte):
        return base64.b64decode(por_arte["colour"][0]["children"][0]["source"]["rgba"])

    def test_el_tga_manda_sobre_el_tctc_y_avisa_si_no_coinciden(self):
        otra = bytes(reversed(textura_sintetica()))
        self.tga(otra)
        por_arte, avisos = self.formas()
        self.assertEqual(self.rgba_de(por_arte), otra)
        self.assertTrue(any("no coinciden" in a and "se usa el .tga" in a for a in avisos), avisos)

    def test_el_tga_igual_al_tctc_no_avisa(self):
        self.tga(textura_sintetica())
        por_arte, avisos = self.formas()
        self.assertEqual(self.rgba_de(por_arte), textura_sintetica())
        self.assertEqual([a for a in avisos if a.startswith("TX04")], [])

    def test_sin_tga_se_usa_el_tctc_y_se_avisa_que_harmony_pintaria_un_marcador(self):
        por_arte, avisos = self.formas()
        self.assertEqual(self.rgba_de(por_arte), textura_sintetica())
        self.assertTrue(any("marcador rojo y transparente" in a for a in avisos), avisos)

    def test_un_tga_sin_tctc_basta(self):
        otra = bytes(reversed(textura_sintetica()))
        self.tga(otra)
        por_arte, avisos = self.formas(tctc=False)
        self.assertEqual(self.rgba_de(por_arte), otra)
        self.assertEqual([a for a in avisos if a.startswith("GR07")], [])

    def test_un_tga_ilegible_avisa_y_cae_al_tctc(self):
        self.tga(None, datos=b"esto no es un tga")
        por_arte, avisos = self.formas()
        self.assertEqual(self.rgba_de(por_arte), textura_sintetica())
        self.assertTrue(any("no se pudo leer" in a for a in avisos), avisos)

    def test_sin_tga_ni_tctc_sigue_el_aviso_de_gr07(self):
        por_arte, avisos = self.formas(tctc=False)
        self.assertEqual(por_arte, {})
        self.assertTrue(any(a.startswith("GR07") for a in avisos), avisos)

    def test_el_nombre_del_tga_se_encuentra_por_el_valor_del_id(self):
        otra = bytes(reversed(textura_sintetica()))
        self.tga(otra, nombre=f"{HEX_T.upper()}.TGA")
        por_arte, _ = self.formas()
        self.assertEqual(self.rgba_de(por_arte), otra)


class Contrato(unittest.TestCase):
    def test_el_filtro_y_el_mosaico_van_en_el_nodo_y_el_documento_declara_1_2(self):
        n = TX.nodo("M 0 0 L 10 0 L 10 10 L 0 10 Z", "nonzero", HEX_T, {"ancho": 2, "alto": 2, "rgba": bytes(16)}, (10.0, 0, 0, 10.0, 0.0, 0.0), {}, "T", [], True)
        img = n["children"][0]
        self.assertEqual((img["filter"], img["repeat"]), ("sharp_box", "tile"))
        self.assertTrue(TX.hay_imagen([n]))
        n = TX.nodo("M 0 0 L 10 0 L 10 10 L 0 10 Z", "nonzero", HEX_T, {"ancho": 2, "alto": 2, "rgba": bytes(16)}, (10.0, 0, 0, 10.0, 0.0, 0.0), {}, "T", [], False)
        self.assertNotIn("repeat", n["children"][0])


if __name__ == "__main__":
    unittest.main()
