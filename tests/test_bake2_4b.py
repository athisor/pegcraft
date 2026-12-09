"""Horneador v2, Paso 4b: `CurveModule` (DF02), `KinematicOutputModule` (DC01), la correccion de DF01 y los avisos de lo abierto (MZ01, DC01 general).

Datos 100 % sinteticos: los casos de Harmony 24.0.2 del paso 4 (`tests/datos/df02_casos.json`: 65 casos, 12 puntos cada uno; `tests/datos/dc01_casos.json`: 24
matrices medidas) y escenas del generador de `sightread/sintetico`. Cada prueba cita su id.

    python -m unittest discover -s tests -p "test_bake2_4b.py"
"""
import math
import sys
import time
import unittest
from pathlib import Path

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import bake2_util as U  # noqa: E402,F401
import df02_util as DU  # noqa: E402
from test_bake2_3b import B  # noqa: E402,F401
from test_bake2_3c import R1920, raiz  # noqa: E402
from test_bake2_4a import Base4a, aplicar  # noqa: E402

from pegcraft.bake2 import afin, curvas as C, degradados as D, deformadores as DF  # noqa: E402

# Costuras: donde dos tramos forman un quiebre los puntos a igual distancia de los dos se reparten (DF02 5): la regla admite 2,3-2,7 px ahi.
COSTURAS = {"DF02-o6b-codo", "DF02-o6b-rodilla", "DF02-o6b-quiebre"}


def px(ir_o_t, pts):
    t = ir_o_t
    return np.stack([t[0] * pts[:, 0] + t[2] * pts[:, 1] + t[4], t[1] * pts[:, 0] + t[3] * pts[:, 1] + t[5]], 1)


# ============================================================================================================ DF02 (casos de Harmony)
class TestDF02Casos(unittest.TestCase):
    def test_df02_65_casos_de_harmony(self):
        """DF02 3: 12 puntos por caso, de reposo a donde los dejo Harmony: mediana <= 0,5 px y maximo <= 1,5 px (costuras: <= 2,7)."""
        casos = DU.casos_df02()
        self.assertEqual(len(casos), 65)
        peor = 0.0
        for c in casos:
            with self.subTest(caso=c["id"]):
                rep, act = DU.cadenas(c["offset"], c["curvas"])
                self.assertEqual(len(rep.tramos), len(c["controles_reposo_px"]))
                for mio, esp in ((rep.tramos, c["controles_reposo_px"]), (act.tramos, c["controles_actual_px"])):       # DF02 2: la construccion de la curva
                    self.assertLessEqual(float(np.abs(np.array(mio) - np.array(esp)).max()), 0.01)
                P = np.array([p["reposo_px"] for p in c["puntos"]])
                H = np.array([p["harmony_px"] for p in c["puntos"]])
                self.assertEqual(len(P), 12)
                e = np.hypot(*(C.Deformador(rep, act)(P) - H).T)
                self.assertLessEqual(float(np.median(e)), 0.5)
                self.assertLessEqual(float(e.max()), 2.7 if c["id"] in COSTURAS else 1.5, f"maximo {e.max():.3f}")
                peor = max(peor, float(e.max()))
        self.assertLess(peor, 1.7)

    def test_df02_reposo_igual_actual_es_la_identidad_exacta(self):
        for c in DU.casos_df02():
            rep, _ = DU.cadenas(c["offset"], c["curvas"])
            P = np.array([p["reposo_px"] for p in c["puntos"]])
            self.assertTrue(np.allclose(C.Deformador(rep, rep)(P), P, atol=1e-9), c["id"])

    def test_df02_a_mano_traslacion_rigida_de_toda_la_cadena(self):
        # Curve local en reposo y el Offset movido +2 campos en x: toda la cadena se traslada 120 px (DF01 = caso particular de DF02)
        off = {"restingOffset.X": -3, "restingOffset.Y": 0, "restingOrientation": 0, "offset.X": -1, "offset.Y": 0, "orientation": 0}
        cv = {"restingOffset.X": 6, "restingOffset.Y": 0, "restLength0": 2, "restingOrientation0": 0, "restLength1": 2, "restingOrientation1": 0,
              "offset.X": 6, "offset.Y": 0, "Length0": 2, "orientation0": 0, "Length1": 2, "orientation1": 0}
        rep, act = DU.cadenas(off, [{**cv, "localReferential": "Y"}])
        P = np.array([[0.0, 0.0], [100.0, 40.0], [-250.0, 90.0], [400.0, -300.0]])
        self.assertTrue(np.allclose(C.Deformador(rep, act)(P), P + [120.0, 0.0], atol=1e-6))

    def test_df02_a_mano_recta_elevada_conserva_el_t_y_la_distancia(self):
        # Recta de reposo (0,0)-(300,0), actual (0,0)-(300,100) (manijas a un tercio: velocidad uniforme). El punto (150, 10): t = 0,5, d = +10.
        # q = (150, 50) + 10 n', n' = (-1, 3)/sqrt(10)  ->  (146,838; 59,487)
        rep = C.Cadena(inicio=np.zeros(2), a_inicio=0.0, tramos=[np.array([[0, 0], [100, 0], [200, 0], [300, 0.0]])], p_fin=np.array([300.0, 0]), a_fin=0.0)
        act = C.Cadena(inicio=np.zeros(2), a_inicio=0.0, tramos=[np.array([[0, 0], [100, 100 / 3], [200, 200 / 3], [300, 100.0]])], p_fin=np.array([300.0, 100]), a_fin=0.0)
        q = C.Deformador(rep, act)(np.array([[150.0, 10.0]]))[0]
        self.assertAlmostEqual(q[0], 150 - 10 / math.sqrt(10), delta=0.05)
        self.assertAlmostEqual(q[1], 50 + 30 / math.sqrt(10), delta=0.05)
        # DF02 3 paso 3: detras del inicio manda el rayo de entrada (distancia perpendicular) y delante del final el de salida
        q = C.Deformador(rep, act)(np.array([[-50.0, 10.0], [350.0, 10.0]]))
        ang = math.atan2(1, 3)
        t = np.array([math.cos(ang), math.sin(ang)])
        n = np.array([-t[1], t[0]])
        self.assertTrue(np.allclose(q[0], np.array([0.0, 0.0]) - 50 * t + 10 * n, atol=0.1), q)
        self.assertTrue(np.allclose(q[1], np.array([300.0, 100.0]) + 50 * t + 10 * n, atol=0.1), q)

    def test_df02_los_rayos_tangentes_de_los_extremos_hacen_falta_en_una_curva_que_se_dobla(self):
        # DF02 3 paso 3: un punto detras del inicio cuyo punto mas cercano de la curva NO es el inicio (la curva se dobla hacia atras): gana el rayo de
        # entrada (distancia perpendicular). Sin rayos el punto se agarra del tramo y sale a ~30 px de ahi.
        tr = np.array([[0, 0], [30, 0], [30, -25], [-60, -25.0]])
        ta = np.array([[0, 0], [30, 10], [30, -15], [-60, -5.0]])
        P = np.array([[-30.0, -5.0], [-20.0, -3.0], [-40.0, -8.0]])
        for invertir in (False, True):                                    # invertida: el mismo gancho al final del tramo (rayo de salida)
            r, a = (tr[::-1], ta[::-1]) if invertir else (tr, ta)
            rep = C.Cadena(inicio=r[0], a_inicio=0.0, tramos=[r], p_fin=r[3])
            act = C.Cadena(inicio=a[0], a_inicio=0.0, tramos=[a], p_fin=a[3])
            con, sin = C.Deformador(rep, act)(P), C.Deformador(rep, act, rayos=False)(P)
            self.assertGreater(float(np.abs(con - sin).max()), 10.0, "los rayos no cambian nada: el caso no los ejercita")
            ext, tg0 = (r[3], (r[3] - r[2])) if invertir else (r[0], (r[1] - r[0]))
            ext_a, tg_a = (a[3], (a[3] - a[2])) if invertir else (a[0], (a[1] - a[0]))
            tg0, tg_a = tg0 / np.hypot(*tg0), tg_a / np.hypot(*tg_a)
            for p, q in zip(P, con):
                rel = p - ext
                esperado = ext_a + (rel @ tg0) * tg_a + (rel @ np.array([-tg0[1], tg0[0]])) * np.array([-tg_a[1], tg_a[0]])
                self.assertTrue(np.allclose(q, esperado, atol=0.1), (invertir, p, q, esperado))

    def test_df02_cuenta_de_tramos_y_lazo_cerrado(self):
        casos = {c["id"]: c for c in DU.casos_df02()}
        self.assertEqual([len(c["curvas"]) for c in casos.values()].count(4), 14)
        rep, act = DU.cadenas(casos["DF02-o7U-todo"]["offset"], casos["DF02-o7U-todo"]["curvas"])        # closePath: el final del ultimo es el inicio actual
        self.assertTrue(np.allclose(act.tramos[-1][3], act.inicio) and np.allclose(rep.tramos[-1][3], rep.inicio))

    def test_df02_rendimiento_muchos_puntos(self):
        casos = {c["id"]: c for c in DU.casos_df02()}
        c = casos["DF02-o7U-todo"]                                       # 4 tramos con closePath
        rep, act = DU.cadenas(c["offset"], c["curvas"])
        P = np.random.default_rng(1).uniform(-500, 500, (20000, 2))
        t0 = time.time()
        q = C.Deformador(rep, act)(P)
        dt = time.time() - t0
        self.assertEqual(q.shape, P.shape)
        self.assertLess(dt, 20.0, f"20 000 puntos en {dt:.2f} s")        # medido en la maquina de desarrollo: ~2 s


# ============================================================================================================ DC01 (24 casos medidos)
class TestDC01Casos(unittest.TestCase):
    def test_dc01_24_casos_de_la_matriz(self):
        """DC01: `M_K = T(P3c) R(Ac - Ar) T(-P3r)`: la traslacion y el angulo de la matriz del READ colgado de DC -> KinematicOutput -> PEG -> READ."""
        n = 0
        for nombre, corrida in DU.casos_dc01().items():
            cadena = {c[0]: (c[1], dict(c[2])) for c in corrida["cadena"]}
            for caso in corrida["casos"]:
                with self.subTest(corrida=nombre, caso=caso["caso"]):
                    actual = {k: (t, dict(a)) for k, (t, a) in cadena.items()}
                    for clave, v in caso["cambios"].items():
                        nodo, atr = clave.split(".", 1)
                        actual[nodo][1][atr] = v
                    off = {k: v for k, v in cadena["O"][1].items()}
                    off_a = actual["O"][1]
                    o = {**{k: off[k] for k in ("restingOffset.X", "restingOffset.Y", "restingOrientation")},
                         "offset.X": off_a["offset.X"], "offset.Y": off_a["offset.Y"], "orientation": off_a["orientation"]}
                    curvas = []
                    for k in cadena:
                        if k == "O":
                            continue
                        r, a = cadena[k][1], actual[k][1]
                        curvas.append({**{x: r[x] for x in ("restingOffset.X", "restingOffset.Y", "restLength0", "restingOrientation0", "restLength1",
                                                              "restingOrientation1", "localReferential")},
                                       **{x: a[x] for x in ("offset.X", "offset.Y", "Length0", "orientation0", "Length1", "orientation1")}})
                    rep, act = DU.cadenas(o, curvas)
                    m = C.matriz_kinematic(rep, act)
                    t_px, ang = caso["medido"]["t_px"], caso["medido"]["angulo"]
                    self.assertAlmostEqual(m[0][2], t_px[0], delta=0.01)
                    self.assertAlmostEqual(m[1][2], t_px[1], delta=0.01)
                    self.assertAlmostEqual(math.degrees(math.atan2(m[1][0], m[0][0])), ang, delta=0.01)
                    self.assertAlmostEqual(math.hypot(m[0][0], m[1][0]), 1.0, places=12)          # sin escala
                    n += 1
        self.assertEqual(n, 24)

    def test_dc01_sin_cambios_es_la_identidad(self):
        for c in DU.casos_df02():
            rep, _ = DU.cadenas(c["offset"], c["curvas"])
            m = C.matriz_kinematic(rep, rep)
            self.assertTrue(all(abs(a - b) < 1e-9 for fa, fb in zip(m, afin.IDENTIDAD) for a, b in zip(fa, fb)), c["id"])


# ============================================================================================================ integracion con el horneador
def xml_curve(d):
    """Atributos de un CurveModule/OffsetModule con nombres de Harmony -> nombres del XML (minuscula, `/`)."""
    out = {}
    for k, v in d.items():
        if k in ("localReferential", "closePath"):
            v = "true" if DU.si(v, False) else "false"
        out[k.lower().replace(".", "/")] = v
    return out


MU_X, MU_Y = 60 / 540, 45 / 540       # mu por campo (1920x1080, metricas por omision): 540 px por mu


def escena_cadena(off, curvas, peg=None, k=False, peg2=None, extra=None):
    """PEG `P` -> Offset `O` -> Curves `C0..` -> DC -> [KinematicOutput `KO` -> PEG `H`] -> READ `R`. `extra`: nodos sueltos en la cadena antes del DC."""
    b = B()
    b.peg("P", **(peg or {}))
    nombres = ["P"]
    if off is not None:
        b.nodo("OffsetModule", "O", **xml_curve(off))
        nombres.append("O")
    for i, c in enumerate(curvas):
        b.nodo("CurveModule", f"C{i}", **xml_curve(c))
        nombres.append(f"C{i}")
    for tipo, nombre, attrs in (extra or []):
        b.nodo(tipo, nombre, **attrs)
        nombres.append(nombre)
    b.nodo("DeformationCompositeModule", "DC")
    nombres.append("DC")
    if k:
        b.nodo("KinematicOutputModule", "KO")
        b.peg("H", **(peg2 or {}))
        nombres += ["KO", "H"]
    b.read("R", **{"scale/x": 1.0, "scale/y": 1.0})
    nombres.append("R")
    b.cadena(*nombres)
    b.salida("R")
    return b


def Wmu(peg):
    """Matriz mu (sin traslacion) de un PEG con `rotation/anglez` y escala uniforme."""
    s = peg.get("scale/x", 1.0)
    return np.array(afin.giro(peg.get("rotation/anglez", 0.0)))[:, :2] * s


class TestIntegracionDF02(Base4a):
    def formas(self, ir, ruta="Top/R"):
        g = [n for n in raiz(ir) if n.get("id") == ruta]
        self.assertTrue(g, f"{ruta} no se dibujo: {self.avisos}")
        pts = []
        for ch in g[0]["children"]:
            pts += D.todos_los_puntos(D.leer_ruta(ch["geometry"]["path"]))
        return g[0]["transform"], np.array(pts, float)

    def a_mu(self, p):
        return np.stack([(p[:, 0] - 960.0) / 540.0, (540.0 - p[:, 1]) / 540.0], 1)

    def a_px(self, m):
        return np.stack([960.0 + 540.0 * m[:, 0], 540.0 - 540.0 * m[:, 1]], 1)

    OFF = {"restingOffset.X": -3, "restingOffset.Y": 0, "restingOrientation": 0, "offset.X": -3, "offset.Y": 0, "orientation": 0}
    CV = {"localReferential": "N", "restingOffset.X": 3, "restingOffset.Y": 0, "restLength0": 2, "restingOrientation0": 0, "restLength1": 2,
          "restingOrientation1": 0, "offset.X": 3, "offset.Y": 0, "Length0": 2, "orientation0": 0, "Length1": 2, "orientation1": 0}
    PEG = {"rotation/anglez": 20.0, "scale/x": 1.3, "scale/y": 1.3}

    def test_df02_deforma_las_formas_en_el_espacio_del_peg_padre_y_la_matriz_no_cambia(self):
        o2 = {**self.OFF, "offset.Y": 1.0}
        cv2 = {**self.CV, "offset.Y": 0.8, "orientation1": 35, "Length0": 3}
        t0, p0 = self.formas(self.ir(escena_cadena(self.OFF, [self.CV], peg=self.PEG), R1920))                  # control: reposo = actual
        t1, p1 = self.formas(self.ir(escena_cadena(o2, [cv2], peg=self.PEG), R1920))
        self.assertTrue(np.allclose(t0, t1, atol=1e-9), "R16: la matriz del READ no cambia por un Curve")
        self.assertEqual(p0.shape, p1.shape)
        self.assertGreater(float(np.abs(p1 - p0).max()), 5.0)                                                     # algo se deformo de verdad
        # esperado, escrito aparte: en px -> mu -> espacio local del PEG (W^-1) -> DF02 (kx, ky de las metricas) -> W -> px
        W = Wmu(self.PEG)
        rep, act = DU.cadenas(o2 | {"restingOffset.X": -3, "restingOffset.Y": 0}, [cv2 | {k: self.CV[k] for k in self.CV if k.startswith(("resting", "restLength"))}],
                              kx=MU_X, ky=MU_Y)
        mu0 = self.a_mu(px(t0, p0))
        esperado = self.a_px((C.Deformador(rep, act)(mu0 @ np.linalg.inv(W).T)) @ W.T)
        self.assertLess(float(np.abs(px(t1, p1) - esperado).max()), 0.02)

    def test_df01_corregido_con_curves_absolutos_la_orientacion_del_offset_no_gira_nada(self):
        base = self.formas(self.ir(escena_cadena(self.OFF, [self.CV]), R1920))
        gira = self.formas(self.ir(escena_cadena({**self.OFF, "orientation": 30}, [self.CV]), R1920))
        self.assertTrue(np.allclose(base[0], gira[0]) and np.allclose(base[1], gira[1], atol=1e-6))     # o5a Oor30: 0,0 px
        # con Curves locales en reposo si gira (la matriz rigida de DF01)
        cl = {**self.CV, "localReferential": "Y"}
        g0 = self.formas(self.ir(escena_cadena(self.OFF, [cl]), R1920))
        g1 = self.formas(self.ir(escena_cadena({**self.OFF, "orientation": 30}, [cl]), R1920))
        self.assertFalse(np.allclose(g0[0], g1[0]))

    def test_df01_corregido_con_curves_absolutos_el_offset_solo_mueve_el_inicio(self):
        # mover el offset del Offset (absoluto): solo cambia el primer tramo; el dibujo lejos de la curva no se mueve donde el rayo de salida lo deja quieto
        base = self.formas(self.ir(escena_cadena(self.OFF, [self.CV]), R1920))
        movido = self.formas(self.ir(escena_cadena({**self.OFF, "offset.X": -2.5}, [self.CV]), R1920))
        self.assertTrue(np.allclose(base[0], movido[0]))                                                  # la matriz es la misma
        self.assertGreater(float(np.abs(movido[1] - base[1]).max()), 1.0)                                 # y las formas cambian
        # el rigido de DF01 desplazaria TODO 0,5 campos = 30 px: con curva absoluta algunos puntos (los del lado del final) casi no se mueven
        d = np.hypot(*(px(movido[0], movido[1]) - px(base[0], base[1])).T)
        self.assertLess(float(d.min()), 29.0)

    def test_df02_sin_deformacion_no_cambia_las_formas(self):
        t0, p0 = self.formas(self.ir(escena_cadena(self.OFF, [self.CV], peg=self.PEG), R1920))
        self.assertTrue(np.isfinite(p0).all())
        self.assertFalse(any("DF02" in a for a in self.avisos), self.avisos)

    def test_df02_avisos_de_lo_no_medido(self):
        cv = {**self.CV, "offset.Y": 0.5, "influencetype": "ELLIPTIC_INFLUENCE", "symmetric": "false", "closePath": "Y"}
        cv2 = {**self.CV, "offset.Y": 0.5}
        self.ir(escena_cadena(self.OFF, [cv, cv2]), R1920)
        self.assertTrue(self.avisa("influenceType 'ELLIPTIC_INFLUENCE'"), self.avisos)
        self.assertTrue(self.avisa("symmetric = N"), self.avisos)
        self.assertTrue(self.avisa("closePath en Top/C0"), self.avisos)
        self.ir(escena_cadena(self.OFF, [{**self.CV, "offset.Y": 0.5}]), R1920, camara=False)
        self.assertFalse(self.avisa("influenceType") or self.avisa("symmetric"), self.avisos)

    def test_df02_el_degradado_y_el_trazo_avisan_cuando_se_deforman_formas_con_degradado(self):
        forma = {"type": "shape", "transform": [100.0, 0.0, 0.0, 50.0, -50.0, -20.0], "geometry": {"path": "M 0 0 L 1 0 L 1 1 L 0 1 Z"},
                 "fill": {"paint": {"type": "linear", "x1": 0, "y1": 0, "x2": 1, "y2": 0, "stops": []}, "rule": "nonzero"}}
        rep = C.Cadena(inicio=np.zeros(2), a_inicio=0.0, tramos=[np.array([[0, 0], [100, 0], [200, 0], [300, 0.0]])], p_fin=np.array([300.0, 0]))
        act = C.Cadena(inicio=np.zeros(2), a_inicio=0.0, tramos=[np.array([[0, 0], [100, 0], [200, 0], [300, 100.0]])], p_fin=np.array([300.0, 100]))
        avisos = []
        out = DF.deformar_formas([forma], afin.IDENTIDAD, C.Deformador(rep, act), avisos, "Top/R")
        self.assertEqual(forma["geometry"]["path"], "M 0 0 L 1 0 L 1 1 L 0 1 Z")           # la lista de entrada (cache) no se toca
        self.assertNotEqual(out[0]["geometry"]["path"], forma["geometry"]["path"])
        self.assertEqual(out[0]["transform"], forma["transform"])                          # el marco del degradado queda
        self.assertTrue(any("degradados" in a for a in avisos), avisos)
        self.assertEqual(DF.deformar_formas([{"type": "shape", "geometry": {"path": "M 0 0 Q 1 1 2 2"}}], afin.IDENTIDAD, C.Deformador(rep, act), avisos)[0]["geometry"]["path"],
                         "M 0 0 Q 1 1 2 2")
        self.assertTrue(any("no se puede leer" in a for a in avisos), avisos)

    def test_df02_se_quitan_los_avisos_del_lector_que_ya_se_cubren(self):
        self.ir(escena_cadena({**self.OFF, "offset.Y": 1.0}, [self.CV]), R1920)
        self.assertFalse(self.avisa("no aplicada"), self.avisos)
        self.assertFalse(self.avisa("DeformationCompositeModule sin regla"), self.avisos)


class TestIntegracionDC01(Base4a):
    OFF = TestIntegracionDF02.OFF
    CVL = {**TestIntegracionDF02.CV, "localReferential": "Y", "restingOffset.X": 6, "offset.X": 6}
    PEG_P = {"rotation/anglez": 20.0, "scale/x": 1.3, "scale/y": 1.3}
    PEG_H = {"rotation/anglez": 15.0, "scale/x": 0.9, "scale/y": 0.9, "position/x": 0.5, "position/y": 0.25}

    def transf_de(self, b):
        ir = self.ir(b, R1920)
        g = [n for n in raiz(ir) if n.get("id") == "Top/R"]
        self.assertTrue(g, self.avisos)
        return g[0]["transform"]

    def test_dc01_la_matriz_de_la_cabeza_sigue_a_la_cadena_en_el_espacio_del_peg_padre(self):
        cv1 = {**self.CVL, "orientation1": 30, "offset.Y": 0.5}
        o1 = {**self.OFF, "offset.Y": 0.7}
        t0 = self.transf_de(escena_cadena(self.OFF, [self.CVL], peg=self.PEG_P, k=True, peg2=self.PEG_H))              # control: reposo
        t1 = self.transf_de(escena_cadena(o1, [cv1], peg=self.PEG_P, k=True, peg2=self.PEG_H))
        rep, act = DU.cadenas(o1 | {"restingOffset.X": -3, "restingOffset.Y": 0}, [cv1 | {k: self.CVL[k] for k in self.CVL if k.startswith(("resting", "restLength"))}],
                              kx=MU_X, ky=MU_Y)
        mk = C.matriz_kinematic(rep, act)
        # esperado, aparte: px = G(W_P M_K W_P^-1 mu0), con mu0 = G^-1(px del control); M_K = giro + traslacion en el espacio del PEG padre
        WP = Wmu(self.PEG_P)
        M = np.array(mk)
        pts = np.array([[0.0, 0.0], [100.0, 50.0], [-300.0, 200.0]])
        mu0 = np.stack([(px(t0, pts)[:, 0] - 960) / 540, (540 - px(t0, pts)[:, 1]) / 540], 1)
        loc = mu0 @ np.linalg.inv(WP).T
        mk_loc = loc @ M[:, :2].T + M[:, 2]
        mu1 = mk_loc @ WP.T
        esperado = np.stack([960 + 540 * mu1[:, 0], 540 - 540 * mu1[:, 1]], 1)
        self.assertLess(float(np.abs(px(t1, pts) - esperado).max()), 1e-6)
        self.assertGreater(float(np.abs(px(t1, pts) - px(t0, pts)).max()), 5.0)

    def test_dc01_el_giro_de_la_tangente_final_y_nada_mas(self):
        # orientation1 = 30 con un Curve local: giro rigido de 30 grados alrededor del final del ultimo tramo, sin escala (medido: o9a or1_30)
        t0 = self.transf_de(escena_cadena(self.OFF, [self.CVL], k=True))
        t1 = self.transf_de(escena_cadena(self.OFF, [{**self.CVL, "orientation1": 30}], k=True))
        a0 = math.degrees(math.atan2(-t0[1], t0[0]))
        a1 = math.degrees(math.atan2(-t1[1], t1[0]))
        self.assertAlmostEqual(a1 - a0, 30.0, places=6)
        self.assertAlmostEqual(math.hypot(t1[0], t1[1]), math.hypot(t0[0], t0[1]), places=9)          # sin escala
        # orientation0 y Length no entran
        for cambio in ({"orientation0": 30}, {"Length0": 3}, {"Length1": 3}):
            t2 = self.transf_de(escena_cadena(self.OFF, [{**self.CVL, **cambio}], k=True))
            self.assertTrue(np.allclose(t0, t2, atol=1e-9), cambio)

    def test_dc01_la_cabeza_no_deforma_el_dibujo(self):
        ir = self.ir(escena_cadena({**self.OFF, "offset.Y": 1.0}, [{**self.CVL, "orientation1": 30}], k=True), R1920)
        g = [n for n in raiz(ir) if n.get("id") == "Top/R"][0]
        self.assertFalse(any("DF02" in a for a in self.avisos), self.avisos)
        pts = []
        for ch in g["children"]:
            pts += D.todos_los_puntos(D.leer_ruta(ch["geometry"]["path"]))
        ir0 = self.ir(escena_cadena(self.OFF, [self.CVL], k=True), R1920)
        g0 = [n for n in raiz(ir0) if n.get("id") == "Top/R"][0]
        pts0 = []
        for ch in g0["children"]:
            pts0 += D.todos_los_puntos(D.leer_ruta(ch["geometry"]["path"]))
        self.assertEqual(pts, pts0)

    def test_dc01_lo_abierto_se_avisa(self):
        # DC02 (paso 5d) cerro el TransformationSwitch: encendido ya no avisa; solo el apagado, que no esta medido
        self.ir(escena_cadena(self.OFF, [self.CVL], k=True, extra=[("TransformationSwitch", "TS", {})]), R1920)
        self.assertFalse(self.avisa("TransformationSwitch"), self.avisos)
        self.ir(escena_cadena(self.OFF, [self.CVL], k=True, extra=[("TransformationSwitch", "TS", {"off": True})]), R1920)
        self.assertTrue(self.avisa("DC02 el TransformationSwitch Top/TS esta apagado"), self.avisos)
        b = escena_cadena(self.OFF, [self.CVL], k=True)
        for n in b.nodos:
            if n["nombre"] == "DC":
                n["attrs"] = {"outputkinematicchain": 2}
        self.ir(b, R1920)
        self.assertTrue(self.avisa("outputKinematicChain = 2"), self.avisos)

    def test_mz01_bezier_mesh_avisa_y_no_se_aplica(self):
        t0 = self.transf_de(escena_cadena(self.OFF, [self.CVL], extra=[("BezierMesh", "Malla", {})]))
        self.assertTrue(self.avisa("MZ01 BezierMesh Top/Malla"), self.avisos)
        self.assertEqual(len(t0), 6)


if __name__ == "__main__":
    unittest.main()
