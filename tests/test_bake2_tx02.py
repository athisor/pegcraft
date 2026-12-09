"""Horneador v2, Paso 5m: TX02 (relleno de textura `TCTC`) y TX03 (recorte por la forma, asociacion por id).

Los casos son los de las entregas de Sala A: `tests/datos/tx02/casos_TX02.json` (medido en Harmony 24 `-batch`: 10 escalas/desplazamientos de pegs, 2 opacidades,
4 controles negativos y la pila de alfa de la escena completa) y `casos_TX03.json` (DERIVADO del modelo de TX02 y de la huella de un dibujo real, no medido con
una imagen sintetica: se prueban como consistencia). Las entregas traen numeros, no pixeles de Harmony: la textura de aqui es una imagen sintetica generada en
codigo y el valor esperado sale de un oraculo escrito aparte del codigo bajo prueba (el pseudocodigo de `regla_TX02.md` en numpy), con las esquinas y las escalas
de los casos como datos de entrada.

    python -m unittest discover -s tests -p "test_bake2_tx02.py"      (un Python con numpy y Pillow para las que dibujan)

Las que dibujan necesitan el binario `pegcraft-render` de este arbol (`PEGCRAFT_EXE`) y se saltan sin el.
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
from test_bake2_3b import B, Base  # noqa: E402

import tvg_minimo as w  # noqa: E402

from pegcraft import config  # noqa: E402
from pegcraft.bake2 import formas as FO, hornear  # noqa: E402
from sightread.tvg import decodificar  # noqa: E402

DATOS = Path(__file__).resolve().parent / "datos" / "tx02"
TX02 = json.loads((DATOS / "casos_TX02.json").read_text(encoding="utf-8"))
TX03 = json.loads((DATOS / "casos_TX03.json").read_text(encoding="utf-8"))
RES = (1920, 1080)
K = 0.288
ID_T = 0x0D00000000000031
ID_C = 0x0D00000000000032
HEX_T = "%016x" % ID_T
AN, AL = 40, 30                      # la textura sintetica de las pruebas de posicion y filtro


# ---------------------------------------------------------------------------------------------------- fixtures
def textura_sintetica(an=AN, al=AL):
    """RGBA recto de `an x al`: rampa en rojo y verde, tablero de 4 texeles en azul; alfa 255. Sin simetrias (orientacion y esquina se notan)."""
    out = bytearray()
    for j in range(al):
        for i in range(an):
            out += bytes([255 * i // (an - 1), 255 * j // (al - 1), 255 if (i // 4 + j // 4) % 2 else 40, 255])
    return bytes(out)


def tctc(an, al, rgba):
    """Cuerpo de un TCTC: u8 cero + n + ancho + alto + bpp + u16 cero + pixeles (L = n + 19, TX03)."""
    return b"\x00" + struct.pack("<IIIIH", len(rgba), an, al, 32, 0) + rgba


def _tpal_textura(paleta):
    out = struct.pack("<I", len(paleta))
    for c in paleta:
        nom, pal = c["nombre"].encode("utf-16-le"), c.get("paleta", "Paleta").encode("utf-16-le")
        if "textura" in c:
            an, al, rgba = c["textura"]
            out += b"\x7c\x00" + w._reg(b"TCTC", tctc(an, al, rgba))
        else:
            out += b"\x79\x00\x00\x00\x00\x00" + w._reg(b"TCSC", bytes(c["rgba"]))
        out += w._reg(b"TCID", struct.pack("<I", len(nom) // 2) + nom + struct.pack("<Q", c["id"]) + struct.pack("<I", len(pal) // 2) + pal)
    return out


@contextmanager
def _escritor(matrices):
    """`tvg_minimo` con paleta de texturas y la matriz `TGCO` de cada id de `matrices` (6 doubles)."""
    tpal, tgco = w._tpal, w._tgco
    w._tpal = _tpal_textura

    def _tgco(cid):
        m = matrices.get(cid, (1, 0, 0, 1, 0, 0))
        return b"\x01" + struct.pack("<6d", *m) + struct.pack("<Q", cid) + b"\x00" + b"\xff" * 8
    w._tgco = _tgco
    try:
        yield
    finally:
        w._tpal, w._tgco = tpal, tgco


def tvg(rectangulos, matriz, textura, extra=(), lineas=(), matrices_extra=None):
    """`.tvg` con un relleno de textura (id ID_T) por cada rectangulo `(x0, y0, x1, y1)` y la matriz `TGCO` dada."""
    paleta = [{"id": ID_T, "rgba": (0, 0, 0, 255), "nombre": "imagen", "textura": textura}, {"id": ID_C, "rgba": (20, 30, 40, 255), "nombre": "tinta"}, *extra]
    color, linea = [], []
    for r in rectangulos:
        co, _ = w.forma(w.rectangulo(*r), relleno=ID_T)
        color += co
    for r in lineas:
        _, li = w.forma(w.rectangulo(*r), linea=ID_C, grosor=5.0)
        linea += li
    arte = {"colour": color}
    if linea:
        arte["line"] = linea
    with _escritor({ID_T: matriz, **(matrices_extra or {})}):
        return w.escribir({"paleta": paleta, "artes": arte})


def caja_tgco(m):
    a, _b, _c, d, e, f = m
    return (e, f, e + a, f + d)


# ---------------------------------------------------------------------------------------------------- oraculo (regla_TX02.md, aparte del codigo bajo prueba)
def oraculo(an, al, rgba, esquina, esc, lienzo=RES, opacidad=1.0, voltear=False):
    """RGBA premultiplicado (alto, ancho, 4) en 0..255 (float) de la textura con la esquina sup. izq. en `esquina` (px) y `esc` = px por texel (x, y):
    bilineal afilado `t' = clamp((t - 0,5) s + 0,5, 0, 1)` sobre RGBA premultiplicado, bordes repetidos, nada fuera del rectangulo."""
    import numpy as np
    t = np.frombuffer(rgba, np.uint8).reshape(al, an, 4).astype(np.float64) / 255.0
    t = np.concatenate([t[..., :3] * t[..., 3:], t[..., 3:]], axis=2)
    if voltear:
        t = t[::-1]
    W, H = lienzo
    ys, xs = np.mgrid[0:H, 0:W]

    def muestra(ox, oy):
        u, v = (xs + ox - esquina[0]) / esc[0], (ys + oy - esquina[1]) / esc[1]
        dentro = (u >= 0) & (u < an) & (v >= 0) & (v < al)
        tx, ty = u - 0.5, v - 0.5
        fx, fy = np.floor(tx), np.floor(ty)
        # TX04: por eje, afilado si el eje mide mas de 1 px por texel y bilineal normal si no
        wx = (np.clip((tx - fx - 0.5) * esc[0] + 0.5, 0, 1) if esc[0] > 1 else tx - fx)[..., None]
        wy = (np.clip((ty - fy - 0.5) * esc[1] + 0.5, 0, 1) if esc[1] > 1 else ty - fy)[..., None]
        i0, j0 = np.clip(fx, 0, an - 1).astype(int), np.clip(fy, 0, al - 1).astype(int)
        i1, j1 = np.clip(fx + 1, 0, an - 1).astype(int), np.clip(fy + 1, 0, al - 1).astype(int)
        arriba = t[j0, i0] * (1 - wx) + t[j0, i1] * wx
        abajo = t[j1, i0] * (1 - wx) + t[j1, i1] * wx
        r = arriba * (1 - wy) + abajo * wy
        r[~dentro] = 0
        return r

    if min(esc) >= 1:
        r = muestra(0.5, 0.5)
    else:                                                       # TX04: con algun eje bajo 1 px por texel, promedio de caja de 8 x 8 muestras por pixel
        n = 8
        r = sum(muestra((i + 0.5) / n, (j + 0.5) / n) for j in range(n) for i in range(n)) / (n * n)
    return r * opacidad * 255.0


def geometria(m, an, al, S, tx=0.0, ty=0.0, k=K, esquina_f=False):
    """Esquina sup. izq. (px) y px por texel (x, y) segun TX02: `X = e + a x/an`, `Y = (f + d) - d y/al`, `px = (960 + k X S + tx, 540 - k Y S + ty)`."""
    a, _b, _c, d, e, f = m
    y_sup = f if esquina_f else f + d
    return (960 + k * e * S + tx, 540 - k * y_sup * S + ty), (a / an * k * S, d / al * k * S)


def px_ok(a, b, tol=8, anillo=None):
    """Fraccion de pixeles (en la caja de lo que alguno de los dos pinta) cuyos 4 canales premultiplicados difieren en <= `tol` niveles.

    `anillo` (TX04) = `(x0, y0, x1, y1)` en px de la caja de la imagen: con el mosaico la textura ya no termina en su borde, asi que el recorte por la forma (que aqui es la
    caja del TGCO) cae a media celda y los 2 px de cada lado del borde dependen de la cobertura parcial y del vecino que da la vuelta; esos 2 px se dejan fuera de la comparacion."""
    import numpy as np
    if anillo is not None:
        x0, y0, x1, y1 = anillo
        ys, xs = np.mgrid[0:a.shape[0], 0:a.shape[1]]
        fuera = (xs < x0 + 2) | (xs >= x1 - 2) | (ys < y0 + 2) | (ys >= y1 - 2)
        a, b = a.copy(), b.copy()
        a[fuera] = 0
        b[fuera] = 0
    d = np.abs(a - b).max(axis=2)
    vivo = (a[..., 3] > 0) | (b[..., 3] > 0)
    if not vivo.any():
        return 1.0
    ys, xs = np.where(vivo)
    caja = (slice(ys.min(), ys.max() + 1), slice(xs.min(), xs.max() + 1))
    return float((d[caja] <= tol).mean())


def matriz_de_caso(caso):
    """TGCO sintetico `(a, 0, 0, d, e, f)` que reproduce la esquina y la escala del caso neutro del banco con la textura sintetica de `AN x AL` texeles."""
    n = TX02["variantes_en_harmony_vs_modelo"][0]
    sx = n["escala_efectiva_px_por_texel"]
    a, d = sx * AN / K, sx * AL / K
    e = (n["esquina_sup_izq_px"][0] - 960) / K
    f_mas_d = (540 - n["esquina_sup_izq_px"][1]) / K
    return (a, 0.0, 0.0, d, e, f_mas_d - d)


M0 = matriz_de_caso(None)
# La textura del banco mide miles de texeles y su caja cubre el lienzo; la sintetica tiene `AN x AL` y, con la esquina del banco, quedaria fuera del cuadro.
# M1 = la misma escala (a y d) con la imagen centrada en el origen del dibujo: se ve en el lienzo a todas las escalas de los casos.
M1 = (M0[0], 0.0, 0.0, M0[3], -M0[0] / 2, -M0[3] / 2)


def forma_ancha(m, margen=0.25):
    """Rectangulo que contiene la caja del `TGCO` con un margen: el recorte por la forma no toca el borde de la imagen (que es un corte duro)."""
    x0, y0, x1, y1 = caja_tgco(m)
    mx, my = (x1 - x0) * margen, (y1 - y0) * margen
    return (x0 - mx, y0 - my, x1 + mx, y1 + my)


def mundo(ir):
    """Matriz mundo `[a b c d e f]` de cada nodo `image` del `scene_ir`: `[(nodo, matriz)]`."""
    out = []

    def mul(p, q):
        return [p[0] * q[0] + p[2] * q[1], p[1] * q[0] + p[3] * q[1], p[0] * q[2] + p[2] * q[3], p[1] * q[2] + p[3] * q[3],
                p[0] * q[4] + p[2] * q[5] + p[4], p[1] * q[4] + p[3] * q[5] + p[5]]

    def rec(nodos, m):
        for n in nodos:
            mm = mul(m, n["transform"]) if n.get("transform") else m
            if n["type"] == "image":
                out.append((n, mm))
            rec(n.get("children", []), mm)
    rec(ir["layers"], [1, 0, 0, 1, 0, 0])
    return out


class BaseTX(Base):
    def hornea(self, datos, **attrs):
        """Escena con un READ (escala 1 salvo `attrs`) sobre el dibujo `datos`; deja los avisos en `self.avisos`."""
        self._n += 1
        b = B()
        b.read("R", **{"scale/x": 1.0, "scale/y": 1.0, **attrs})
        b.salida("R")
        ruta = U.escribir_escena(self.dir / ("e%d" % self._n), b.spec(), RES, con_dibujo=False)
        d = ruta.parent / "elements" / "Dibujo_A"
        d.mkdir(parents=True, exist_ok=True)
        (d / "Dibujo_A-1.tvg").write_bytes(datos)
        h = hornear(ruta, 1, fondo="transparente")
        self.avisos = h.avisos
        return h

    def tx(self, prefijo):
        return [a for a in self.avisos if a.startswith(prefijo)]


@unittest.skipUnless(U.HAY_EXE, "falta el binario pegcraft-render")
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
        a[..., :3] = a[..., :3] * a[..., 3:] / 255.0              # straight -> premultiplicado
        return a

    def textura(self):
        return AN, AL, textura_sintetica()

    def caso(self, c, m=M1, **attrs):
        """Hornea la textura sintetica (TGCO `m`, la forma la contiene con margen) con el READ del caso de `variantes_en_harmony_vs_modelo`.
        Devuelve `(horneado, esquina, escala)` que da la formula de TX02 para ese `m` (la escala sale de `a` y `d`, igual a la del banco)."""
        S, (tx, ty) = c["escala_peg"], c["desplazamiento_px"]
        ex = {"scale/x": S, "scale/y": S}
        if tx:
            ex["offset/x"] = tx / 60.0                         # 1 unidad de position.x = 60 px
        if ty:
            ex["offset/y"] = -ty / 45.0                        # 1 unidad de position.y = 45 px, hacia arriba
        h = self.hornea(tvg([caja_tgco(m)], m, self.textura()), **ex, **attrs)           # TX04: la forma es la caja (con mosaico, una forma mas ancha mostraria las repeticiones)
        esquina, esc = geometria(m, AN, AL, S, tx, ty)
        self.assertAlmostEqual(esc[0], c["escala_efectiva_px_por_texel"], delta=0.0006 * max(esc[0], 1))
        self.assertAlmostEqual(esc[1], c["escala_efectiva_px_por_texel"], delta=0.0006 * max(esc[0], 1))
        self.anillo = (esquina[0], esquina[1], esquina[0] + AN * esc[0], esquina[1] + AL * esc[1])
        return h, esquina, esc[0]

    # ------------------------------------------------------------------------------------ TX02: posicion y escala
    def test_tx02_los_10_casos_colocan_la_esquina_y_la_escala_del_banco(self):
        casos = TX02["variantes_en_harmony_vs_modelo"]
        self.assertEqual(len(casos), 10)
        for c in casos:
            with self.subTest(c["caso"]):
                S, (tx, ty) = c["escala_peg"], c["desplazamiento_px"]
                h = self.hornea(tvg([caja_tgco(M0)], M0, self.textura()), **{"scale/x": S, "scale/y": S, "offset/x": tx / 60.0, "offset/y": -ty / 45.0})
                (img, m), = mundo(h.scene_ir)
                self.assertAlmostEqual(m[4], c["esquina_sup_izq_px"][0], delta=0.05)           # el JSON da la esquina con 2 decimales
                self.assertAlmostEqual(m[5], c["esquina_sup_izq_px"][1], delta=0.05)
                esc = c["escala_efectiva_px_por_texel"]
                self.assertAlmostEqual(math.hypot(m[0], m[1]), esc, delta=0.0006 * max(esc, 1))
                self.assertAlmostEqual(math.hypot(m[2], m[3]), esc, delta=0.0006 * max(esc, 1))
                self.assertEqual(img["filter"], "sharp_box")                                    # TX04 amplia el afilado de TX02 con el promedio de caja de la reduccion
                self.assertEqual(h.scene_ir["scene_ir"], 1.2)

    def test_tx02_los_10_casos_dan_lo_que_el_oraculo_del_filtro_afilado(self):
        peor = 1.0
        for c in TX02["variantes_en_harmony_vs_modelo"]:
            with self.subTest(c["caso"]):
                h, esquina, esc = self.caso(c)
                (_img, m), = mundo(h.scene_ir)
                self.assertAlmostEqual(m[4], esquina[0], delta=1e-6)                        # la esquina del horneado es la de la formula
                self.assertAlmostEqual(m[5], esquina[1], delta=1e-6)
                d = self.render(h)
                self.assertGreater(float((d[..., 3] > 0).sum()), 100.0, "la textura debe verse en el lienzo (si no, el oraculo cierra por vacio)")
                ok = px_ok(d, oraculo(AN, AL, textura_sintetica(), esquina, (esc, esc)), tol=2, anillo=self.anillo)
                peor = min(peor, ok)
                self.assertGreaterEqual(ok, 0.995, c["caso"])
        self.assertGreaterEqual(peor, 0.995)

    def test_tx02_cada_control_negativo_de_la_entrega_falla_si_se_aplica(self):
        h, esquina, esc = self.caso(TX02["variantes_en_harmony_vs_modelo"][0])
        dibujo = self.render(h)
        self.assertGreaterEqual(px_ok(dibujo, oraculo(AN, AL, textura_sintetica(), esquina, (esc, esc)), tol=2, anillo=self.anillo), 0.995)       # modelo completo
        ge, gs = geometria(M1, AN, AL, 1.0)
        malos = {
            "textura_boca_abajo": oraculo(AN, AL, textura_sintetica(), ge, gs, voltear=True),
            "esquina_f_en_vez_de_f_mas_d": oraculo(AN, AL, textura_sintetica(), geometria(M1, AN, AL, 1.0, esquina_f=True)[0], gs),
            "k_0.30": oraculo(AN, AL, textura_sintetica(), geometria(M1, AN, AL, 1.0, k=0.30)[0], geometria(M1, AN, AL, 1.0, k=0.30)[1]),
            "k_0.28": oraculo(AN, AL, textura_sintetica(), geometria(M1, AN, AL, 1.0, k=0.28)[0], geometria(M1, AN, AL, 1.0, k=0.28)[1]),
        }
        self.assertEqual(sorted(malos), sorted(c["control"].split("_en_vez_de_0")[0] for c in TX02["controles_negativos"] if c["control"] != "modelo_completo"))
        for nombre, esperado in malos.items():
            with self.subTest(nombre):
                self.assertLess(px_ok(dibujo, esperado, tol=8), 0.9, nombre)

    def test_tx02_el_filtro_afilado_no_es_el_bilineal_puro_ni_el_vecino_mas_cercano(self):
        """Con 3,93 px por texel el bilineal puro cae a 0,893 y el vecino mas cercano a <= 0,972 (entrega): aqui el afilado cierra y los otros dos no."""
        import numpy as np
        c = TX02["variantes_en_harmony_vs_modelo"][-1]                 # escala del peg 1,6
        h, esquina, esc = self.caso(c)
        dibujo = self.render(h)
        afilado = oraculo(AN, AL, textura_sintetica(), esquina, (esc, esc))
        # bilineal puro: mismo oraculo con s = 1 en los pesos y la escala real en la posicion
        t = np.frombuffer(textura_sintetica(), np.uint8).reshape(AL, AN, 4).astype(float) / 255.0
        t = np.concatenate([t[..., :3] * t[..., 3:], t[..., 3:]], axis=2)
        W, H = RES
        ys, xs = np.mgrid[0:H, 0:W]
        u, v = (xs + 0.5 - esquina[0]) / esc, (ys + 0.5 - esquina[1]) / esc
        dentro = (u >= 0) & (u < AN) & (v >= 0) & (v < AL)
        tx, ty = u - 0.5, v - 0.5
        fx, fy = np.floor(tx), np.floor(ty)
        wx, wy = (tx - fx)[..., None], (ty - fy)[..., None]
        i0, j0 = np.clip(fx, 0, AN - 1).astype(int), np.clip(fy, 0, AL - 1).astype(int)
        i1, j1 = np.clip(fx + 1, 0, AN - 1).astype(int), np.clip(fy + 1, 0, AL - 1).astype(int)
        puro = ((t[j0, i0] * (1 - wx) + t[j0, i1] * wx) * (1 - wy) + (t[j1, i0] * (1 - wx) + t[j1, i1] * wx) * wy) * 255.0
        puro[~dentro] = 0
        vecino = t[np.clip(np.floor(v), 0, AL - 1).astype(int), np.clip(np.floor(u), 0, AN - 1).astype(int)] * 255.0
        vecino[~dentro] = 0
        self.assertGreaterEqual(px_ok(dibujo, afilado, tol=2, anillo=self.anillo), 0.995)
        self.assertLess(px_ok(dibujo, puro, tol=2, anillo=self.anillo), 0.95)
        self.assertLess(px_ok(dibujo, vecino, tol=2, anillo=self.anillo), 0.97)

    # ------------------------------------------------------------------------------------ TX02: opacidad y pila
    def test_tx02_la_opacidad_del_read_multiplica_el_alfa_y_no_cambia_el_color(self):
        for c in TX02["opacidad_casos"]:
            with self.subTest(c["caso"]):
                h = self.hornea(tvg([caja_tgco(M1)], M1, self.textura()), **{"opacity": {"val": round(c["opacidad_read"] * 100), "defaultValue": 100}})
                d = self.render(h)
                esquina, esc = geometria(M1, AN, AL, 1.0)
                anillo = (esquina[0], esquina[1], esquina[0] + AN * esc[0], esquina[1] + AL * esc[1])
                centro = d[int(esquina[1] + AL * esc[1] / 2), int(esquina[0] + AN * esc[0] / 2)]       # interior opaco de la textura (alfa 255)
                self.assertAlmostEqual(centro[3], c["alfa_en_interior_opaco_0_255"], delta=1)
                esperado = oraculo(AN, AL, textura_sintetica(), esquina, esc, opacidad=c["opacidad_read"])
                self.assertGreaterEqual(px_ok(d, esperado, tol=2, anillo=anillo), 0.995)

    def test_tx02_es_una_capa_mas_de_la_pila_con_composicion_normal_de_alfa(self):
        """La textura al 44 % bajo otra capa al 40 %: alfa `1 - (1 - 0,40)(1 - 0,44) = 0,664` -> 169 (entrega); sin la textura 102 (0,40)."""
        self._n += 1
        b = B()
        b.read("R1", **{"scale/x": 1.0, "scale/y": 1.0, "opacity": {"val": 44, "defaultValue": 100}})
        b.read("R2", **{"scale/x": 1.0, "scale/y": 1.0, "opacity": {"val": 40, "defaultValue": 100}})
        b.salida("R1", "R2")
        ruta = U.escribir_escena(self.dir / "pila", b.spec(), RES, con_dibujo=False)
        d = ruta.parent / "elements" / "Dibujo_A"
        d.mkdir(parents=True, exist_ok=True)
        (d / "Dibujo_A-1.tvg").write_bytes(tvg([forma_ancha(M1)], M1, self.textura()))
        h = hornear(ruta, 1, fondo="transparente")
        a = self.render(h)
        esquina, esc = geometria(M1, AN, AL, 1.0)
        y, x = int(esquina[1] + AL * esc[1] / 2), int(esquina[0] + AN * esc[0] / 2)
        pila = TX02["escena_completa"]["pila_de_alfa"]
        self.assertIn("169", pila["cielo"])
        self.assertAlmostEqual(a[y, x, 3], 169, delta=1)
        self.assertAlmostEqual(255 * (1 - (1 - 0.40) * (1 - 0.44)), 169.32, delta=0.01)

    # ------------------------------------------------------------------------------------ TX03: recorte por la forma
    def test_tx03_el_caso_derivado_pinta_solo_dentro_de_la_forma_en_cada_muestra(self):
        c = TX03["caso_recorte_por_la_forma"]
        im = c["imagen"]
        an, al = im["ancho"], im["alto"]
        rgba = b"".join(bytes([32 * i, 64 * j, 128, 255]) for j in range(al) for i in range(an))
        m = tuple(c["TGCO"])
        h = self.hornea(tvg([(-4000, -2000, 1200, 2000)], m, (an, al, rgba)), **{"scale/x": c["READ"]["escala"], "scale/y": c["READ"]["escala"]})
        d = self.render(h)
        self.assertEqual(len(c["muestras"]), 32)
        for s in c["muestras"]:
            x, y = int(s["px"][0]), int(s["px"][1])
            with self.subTest(texel=s["texel"]):
                pix = d[y, x]
                if s["dentro_de_la_forma"]:
                    self.assertTrue(all(abs(pix[k] - s["rgba_esperado"][k]) <= s["tol_por_canal"] for k in range(4)), (pix, s["rgba_esperado"]))
                else:
                    self.assertEqual(pix[3], 0)
        self.assertEqual(self.tx("TX03"), [])                     # la forma cabe en la imagen: no hay nada que avisar

    def test_tx03_la_forma_que_cubre_toda_la_caja_deja_la_huella_en_la_caja(self):
        c = TX03["caso_forma_dentro_de_la_imagen_o_igual"]["ejemplo"]
        m = tuple(c["TGCO"])
        h = self.hornea(tvg([caja_tgco(m)], m, (2, 2, bytes([255, 0, 0, 255]) * 4)), **{"scale/x": c["S"], "scale/y": c["S"]})
        a = self.render(h)[..., 3]
        import numpy as np
        ys, xs = np.where(a > 0)
        self.assertAlmostEqual(xs.min(), c["caja_px_esperada"]["x"][0], delta=c["tol_px"])
        self.assertAlmostEqual(xs.max() + 1, c["caja_px_esperada"]["x"][1], delta=c["tol_px"])
        self.assertAlmostEqual(ys.min(), c["caja_px_esperada"]["y"][0], delta=c["tol_px"])
        self.assertAlmostEqual(ys.max() + 1, c["caja_px_esperada"]["y"][1], delta=c["tol_px"])


class Estructura(BaseTX):
    """Lo que no necesita dibujar: el nodo que sale, los avisos y la asociacion por id."""

    def tex(self):
        return AN, AL, textura_sintetica()

    def test_un_relleno_de_textura_es_un_grupo_con_la_imagen_y_el_recorte_por_la_forma(self):
        h = self.hornea(tvg([caja_tgco(M0)], M0, self.tex()))
        (img, _m), = mundo(h.scene_ir)
        self.assertEqual(img["source"]["width"], AN)
        self.assertEqual(img["source"]["height"], AL)
        self.assertIn("rgba", img["source"])
        a, _b, _c, d, e, f = M0
        self.assertEqual(img["transform"], [a / AN, 0.0, 0.0, -d / AL, e, f + d])        # X = e + a x/an ; Y = (f + d) - d y/al
        grupo = [n for n in _recorre(h.scene_ir["layers"]) if str(n.get("id", "")).startswith("textura ")][0]
        self.assertEqual(grupo["mattes"][0]["mode"], "inside")
        self.assertEqual(grupo["mattes"][0]["source"]["type"], "shape")
        self.assertEqual(self.tx("GR07"), [])                                           # ya no se omite con el aviso viejo
        self.assertEqual(self.tx("TX03"), [])
        self.assertEqual(h.scene_ir["scene_ir"], 1.2)

    def test_la_textura_sin_imagen_legible_sigue_omitiendose_con_el_aviso_de_gr07(self):
        datos = tvg([(-10, -10, 10, 10)], (2, 0, 0, 2, -10, -10), (2, 2, bytes(16)))
        m = decodificar(datos)
        m["paleta"][HEX_T].pop("textura")
        por_arte, avisos = FO.por_arte_del_modelo(m, "T")
        self.assertEqual(por_arte, {})
        self.assertTrue(any(a.startswith("GR07") and "textura" in a for a in avisos), avisos)

    def test_solo_el_tgco_que_coincide_con_el_tcid_de_una_textura_se_pinta_con_imagen(self):
        """TX03 3: un dibujo con un relleno de color (otro id) y uno de textura: el de color sigue solido y el de textura lleva imagen."""
        co_t, _ = w.forma(w.rectangulo(0, 0, 100, 100), relleno=ID_T)
        co_c, _ = w.forma(w.rectangulo(200, 0, 300, 100), relleno=ID_C)
        paleta = [{"id": ID_T, "rgba": (0, 0, 0, 255), "nombre": "imagen", "textura": (2, 2, bytes([9, 8, 7, 255]) * 4)}, {"id": ID_C, "rgba": (20, 30, 40, 255), "nombre": "tinta"}]
        with _escritor({ID_T: (100.0, 0, 0, 100.0, 0.0, 0.0), ID_C: (198.8, 0, 0, 198.8, -215.3, 92.1)}):
            datos = w.escribir({"paleta": paleta, "artes": {"colour": co_t + co_c}})
        por_arte, avisos = FO.por_arte_del_modelo(decodificar(datos), "T")
        formas = por_arte["colour"]
        self.assertEqual([f["type"] for f in formas], ["group", "shape"])
        self.assertEqual(formas[1]["fill"]["paint"], {"type": "solid", "color": "#141e28"})
        self.assertEqual(formas[0]["children"][0]["transform"], [50.0, 0.0, 0.0, -50.0, 0.0, 100.0])
        self.assertEqual([a for a in avisos if a.startswith("TX02")], [])

    def test_avisos_de_lo_que_la_entrega_declara_sin_medir(self):
        casos = {
            "varios rellenos": (tvg([caja_tgco(M0), (0, 0, 10, 10)], M0, self.tex()), "rellenos de textura"),
            "textura junto a trazos": (tvg([caja_tgco(M0)], M0, self.tex(), lineas=[(0, 0, 50, 50)]), "junto a trazos"),
        }
        for nombre, (datos, trozo) in casos.items():
            with self.subTest(nombre):
                _, avisos = FO.por_arte_del_modelo(decodificar(datos), "T")
                self.assertTrue(any(trozo in a for a in avisos), (trozo, avisos))

    def test_el_tgco_girado_sesgado_o_negativo_se_dibuja_desde_tx04(self):
        """TX04 supera a TX02: la matriz completa se dibuja y ya no hay aviso de `TGCO` girado o de eje negativo (el detalle esta en `test_bake2_tx04.py`)."""
        for nombre, m in {"girado": (M0[0], 5.0, 0.0, M0[3], M0[4], M0[5]), "sesgado": (M0[0], 0.0, 7.0, M0[3], M0[4], M0[5]), "espejo en x": (-M0[0], 0.0, 0.0, M0[3], M0[4], M0[5])}.items():
            with self.subTest(nombre):
                por_arte, avisos = FO.por_arte_del_modelo(decodificar(tvg([caja_tgco(M0)], m, self.tex())), "T")
                self.assertEqual(len(por_arte["colour"]), 1)
                self.assertEqual([a for a in avisos if "girada o sesgada" in a or "eje negativo" in a], [])

    def test_una_textura_reducida_ya_no_avisa_al_emitir_desde_tx04(self):
        """TX02 avisaba por debajo de 0,5 px por texel; TX04 mide hasta 0,15 con el promedio de caja y quita el aviso."""
        self.hornea(tvg([caja_tgco(M0)], M0, self.tex()), **{"scale/x": 0.1, "scale/y": 0.1})
        self.assertEqual(self.tx("TX02: la textura"), [])

    def test_la_paleta_declarada_que_dice_texture_conserva_la_imagen_del_tvg(self):
        from pegcraft.bake2 import degradados as D
        m = decodificar(tvg([caja_tgco(M0)], M0, self.tex()))
        r = D.modelo_con_paleta_declarada(m, {HEX_T: {"tipo": "Texture", "id": HEX_T, "nombre": "imagen", "rgba": None}})
        self.assertEqual(r["paleta"][HEX_T]["tipo"], "textura")
        self.assertEqual(r["paleta"][HEX_T]["textura"]["ancho"], AN)


def _recorre(nodos):
    for n in nodos:
        yield n
        yield from _recorre(n.get("children", []))


if __name__ == "__main__":
    unittest.main()
