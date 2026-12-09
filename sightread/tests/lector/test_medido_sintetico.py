"""Reglas de PROCEDENCIA respaldadas por escenas SINTETICAS medidas en Harmony el 30-11-2026 (paso 1 del cierre sintetico): P02, A8-01, A8-02,
A8-03, A8-04, A8-05, A8-07, R14, R15, R16 y R19. Cada clase dice que mide y de donde salen los valores (la seccion `medicion` de
``tests/fixtures/lector/casos/c2*.esperado.json`` o los ``.medicion.json`` de ``tests/fixtures/lector/harmony|mediciones``).

R14 (PointConstraint2) se midio en una segunda entrega de Sala A (paso 5f, 85 filas en ``tests/fixtures/lector/mediciones/R14.medicion.json``): la primera
red minima no lo hizo actuar porque los pivotes de las dos entradas coincidian (ver docs/informes/paso-1-sintetico.md y docs/PROCEDENCIA.md).

    python -I -m unittest discover -s tests/lector -p "test_medido_sintetico.py"
"""
import json
import sys
import tempfile
import unittest
from pathlib import Path

sys.dont_write_bytecode = True
RAIZ = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(RAIZ.parent))

sys.path.insert(0, str(Path(__file__).resolve().parent))

from sightread.lector import abrir, dibujos_de_reads
from sightread.lector.evaluar import Evaluador
from sightread.sintetico import generador as G
from test_evaluar_ayuda import Escenas, cable, modulo, peg, read, xstage

ESC = Escenas()

FIX = RAIZ / "tests" / "fixtures" / "lector"
CASOS = FIX / "casos"
HARMONY = FIX / "harmony"
KX, KY, KZ = 1 / 9, 1 / 12, 2 / 9        # 4:3, 24 x 24 x 12 (P34)
TOL_M = 5e-5                              # error de lectura de Harmony (la Z se cuantiza a 1/65536 en espacio de matriz) mas el redondeo de la trayectoria

_TMP = tempfile.TemporaryDirectory()


def tearDownModule():
    _TMP.cleanup()
    ESC.cerrar()


def medicion(caso):
    return json.loads((CASOS / f"{caso}.esperado.json").read_text(encoding="utf-8"))["medicion"]


def spec(caso):
    return json.loads((CASOS / f"{caso}.json").read_text(encoding="utf-8"))


def escribir(nombre, datos: bytes) -> Path:
    p = Path(_TMP.name) / nombre
    p.write_bytes(datos)
    return p


def ev_de(ruta, **kw):
    return Evaluador(abrir(str(ruta)), **kw)


def fila(ev, ruta, f=1, tipos=("READ", "PEG")):
    return {r["ruta"]: r for r in ev.nodos(f, tipos=tipos, solo_con_dibujo=False)}[ruta]


class P02MetricasPorOmision(unittest.TestCase):
    """P02: sin ``options/metrics`` Harmony usa 4, 3, 24, 24, 12 (c21; las variantes se arman aqui con el generador)."""

    VARIANTES = {"p02_A_4x3_24_24_12_explicito": {"metrics": {}},
                 "p02_B_sin_metrics": {"sin_metrics": True},
                 "p02_C_16x9_24_24_12": {"metrics": {"unitAspectRatioX": 16, "unitAspectRatioY": 9}},
                 "p02_D_4x3_30_24_12": {"metrics": {"numberOfUnitsX": 30}},
                 "p02_E_4x3_24_30_12": {"metrics": {"numberOfUnitsY": 30}},
                 "p02_F_4x3_24_24_6": {"metrics": {"numberOfUnitsZ": 6}}}

    def escena(self, variante):
        s = spec("c21_sin_metrics")
        s.pop("sin_metrics", None)
        s.update(self.VARIANTES[variante])
        return escribir(variante + ".xstage", G.a_bytes(s))

    def test_el_fixture_no_trae_metrics_y_el_lector_usa_los_valores_por_omision(self):
        datos = (CASOS / "c21_sin_metrics.xstage").read_bytes()
        self.assertNotIn(b"<metrics", datos)
        e = abrir(str(CASOS / "c21_sin_metrics.xstage"))
        self.assertEqual([e.metricas[k] for k in ("unitAspectRatioX", "unitAspectRatioY", "numberOfUnitsX", "numberOfUnitsY", "numberOfUnitsZ")],
                         [4, 3, 24, 24, 12])
        self.assertTrue(any("sin options/metrics" in a for a in e.avisos))

    def test_cada_variante_da_las_metricas_y_la_K_que_midio_harmony(self):
        med = medicion("c21_sin_metrics")["variantes"]
        self.assertEqual(set(med), set(self.VARIANTES))
        for nombre, v in med.items():
            with self.subTest(variante=nombre):
                ev = ev_de(self.escena(nombre), modo="harmony")
                m = ev.e.metricas
                self.assertEqual([m[k] for k in ("unitAspectRatioX", "unitAspectRatioY", "numberOfUnitsX", "numberOfUnitsY", "numberOfUnitsZ")],
                                 v["metricas"])
                # Harmony: m03 = x_campos * KX, m13 = y_campos * KY, m23 = z_campos * KZ (Peg_A en (3; 2), Peg_B en (-4; -2; 3))
                kx, ky = v["Peg_A_m03_m13"][0] / 3, v["Peg_A_m03_m13"][1] / 2
                kz = v["Peg_B_m03_m13_m23"][2] / 3
                self.assertAlmostEqual(ev._K[0], kx, delta=1e-9)
                self.assertAlmostEqual(ev._K[1], ky, delta=1e-9)
                self.assertAlmostEqual(ev._K[2], kz, delta=TOL_M)
                # la matriz del modo harmony esta en campos: no depende de las metricas
                a, b = fila(ev, "Top/Peg_A", tipos=("PEG",)), fila(ev, "Top/Peg_B", tipos=("PEG",))
                self.assertEqual(a["matriz"], [[1.0, 0.0, 3.0], [0.0, 1.0, 2.0]])
                self.assertAlmostEqual(b["z"], 3.0, delta=1e-9)

    def test_sin_metrics_y_con_las_mismas_metricas_escritas_dan_lo_mismo(self):
        a = ev_de(self.escena("p02_A_4x3_24_24_12_explicito"), modo="harmony")
        b = ev_de(self.escena("p02_B_sin_metrics"), modo="harmony")
        self.assertEqual(a._K, b._K)
        self.assertEqual([r["matriz"] for r in a.nodos(1, tipos=("READ",), solo_con_dibujo=False)],
                         [r["matriz"] for r in b.nodos(1, tipos=("READ",), solo_con_dibujo=False)])
        med = medicion("c21_sin_metrics")
        self.assertEqual(med["iguales_byte_a_byte"], ["p02_A_4x3_24_24_12_explicito", "p02_B_sin_metrics"])
        v = med["variantes"]
        self.assertEqual(v["p02_A_4x3_24_24_12_explicito"]["render"]["sha256"], v["p02_B_sin_metrics"]["render"]["sha256"])
        for otra in ("p02_C_16x9_24_24_12", "p02_D_4x3_30_24_12", "p02_E_4x3_24_30_12", "p02_F_4x3_24_24_6"):
            self.assertNotEqual(v[otra]["render"]["sha256"], v["p02_B_sin_metrics"]["render"]["sha256"], otra)


def _cuadricula(n, cols):
    """N READ en cuadricula, uno por celda, cada uno con su columna de dibujo (la escena de la medicion A8-01)."""
    W, H, pxf_x, pxf_y, esc = 1920, 1080, 60.0, 45.0, 0.04
    filas = -(-n // cols)
    nodos, enlaces, columnas = [], [], []
    for i in range(n):
        c, f = i % cols, i // cols
        px, py = (c + 0.5) * W / cols, (f + 0.5) * H / filas
        col = f"Col_{i:04d}"
        columnas.append({"nombre": col, "tipo": 0, "elemento": 2, "secuencias": [{"cuadros": "1-2", "dibujo": "1"}]})
        nodos.append({"tipo": "READ", "nombre": f"Dibujo_{i:04d}",
                      "attrs": {"drawing/element": {"col": col}, "offset/x": round((px - W / 2) / pxf_x, 4), "offset/y": round((H / 2 - py) / pxf_y, 4),
                                "scale/x": esc, "scale/y": esc}})
        enlaces.append({"origen": f"Dibujo_{i:04d}", "destino": "Composite", "puerto_destino": i})
    nodos += [{"tipo": "COMPOSITE", "nombre": "Composite"}, {"tipo": "DISPLAY", "nombre": "Pantalla"}]
    enlaces.append({"origen": "Composite", "destino": "Pantalla"})
    return {"nombre": f"a801_n{n}", "fotogramas": 2, "elementos": [{"id": 2, "nombre": "Dibujo_A", "carpeta": "Dibujo_A", "dibujos": ["1"]}],
            "columnas": columnas, "nodos": nodos, "enlaces": enlaces}


class A801SinTopeDeRead(unittest.TestCase):
    """A8-01: Harmony abre, guarda y dibuja todos los READ de una escena de 778 y de 2105; el lector los devuelve todos, sin ``max``."""

    MED = json.loads((FIX / "mediciones" / "A8-01.medicion.json").read_text(encoding="utf-8"))

    def test_sin_tope_por_omision(self):
        import inspect
        self.assertIsNone(inspect.signature(Evaluador.nodos).parameters["max"].default)
        self.assertIsNone(inspect.signature(dibujos_de_reads).parameters["max"].default)

    def _caso(self, clave, cols):
        m = self.MED["casos"][clave]
        n = m["N_pedidos"]
        self.assertEqual(m["reads_en_escena_guardada_por_harmony"], n)
        self.assertEqual(m["reads_con_dibujo_expuesto"], n)
        self.assertEqual(m["celdas_usadas_con_pixeles"], n)
        self.assertEqual(m["celdas_no_usadas_con_pixeles"], 0)
        self.assertEqual(m["cuadricula_columnas_filas"][0], cols)
        ruta = escribir(f"a801_n{n}.xstage", G.a_bytes(_cuadricula(n, cols)))
        esc = abrir(str(ruta))
        self.assertEqual(len(dibujos_de_reads(esc)), n)
        self.assertEqual(len(Evaluador(esc).nodos(1)), n)
        self.assertEqual(len(Evaluador(esc).nodos(1, max=500)), 500)       # `max=` sigue disponible para acotar a proposito
        self.assertEqual(len(dibujos_de_reads(esc, max=500)), 500)

    def test_778_read(self):
        self._caso("n778", 39)

    def test_2105_read(self):
        self._caso("n2105", 55)


class A802PegApagadoEsIdentidad(unittest.TestCase):
    """A8-02: un PEG apagado (tambien el de camara) no aplica posicion, escala, rotacion ni Z. c22 a c27."""

    def test_read_colgado_de_un_peg_apagado_es_como_el_ausente(self):
        for caso in ("c22_peg_a_activo", "c23_peg_a_apagado", "c24_peg_a_ausente"):
            with self.subTest(caso=caso):
                ev = ev_de(CASOS / f"{caso}.xstage")
                r = fila(ev, "Top/Dibujo_A", tipos=("READ",))
                m = medicion(caso)["nodos"]["Top/Dibujo_A"]["fotogramas"]["1"]
                for i in range(2):
                    for j in range(3):
                        self.assertAlmostEqual(r["matriz"][i][j], m["matriz"][i][j], delta=TOL_M, msg=caso)
                self.assertAlmostEqual(r["z"], m["z"], delta=TOL_M, msg=caso)
        # el READ colgado de un PEG apagado queda como el ausente
        a, b = (fila(ev_de(CASOS / f"{c}.xstage"), "Top/Dibujo_A", tipos=("READ",)) for c in ("c23_peg_a_apagado", "c24_peg_a_ausente"))
        self.assertEqual((a["matriz"], a["z"]), (b["matriz"], b["z"]))

    def test_el_peg_apagado_no_suma_z_ni_hay_otra_regla(self):
        ruta = CASOS / "c23_peg_a_apagado.xstage"
        self.assertEqual(fila(ev_de(ruta), "Top/Dibujo_A", tipos=("READ",))["z"], 0.0)               # A8-02 (la regla `cuenta` del modo paridad se retiró)
        self.assertFalse(hasattr(ev_de(ruta), "peg_apagado"))

    def test_el_peg_de_la_camara_apagado_vuelca_la_identidad(self):
        ident = {"posicion.x": 0.0, "posicion.y": 0.0, "posicion.z": 0.0, "escala.x": 1.0, "escala.y": 1.0, "rotacion": 0.0}
        apagado = ev_de(CASOS / "c26_camara_peg_apagado.xstage").volcar_peg("Top/Camara_Peg", 1, 1)[0]
        self.assertEqual({k: v for k, v in apagado.items() if k != "f"}, ident)
        activo = ev_de(CASOS / "c25_camara_peg_activo.xstage").volcar_peg("Top/Camara_Peg", 1, 1)[0]
        self.assertEqual((activo["posicion.x"], activo["posicion.y"], activo["rotacion"], activo["escala.x"]), (2.0, 1.5, 10.0, 1.25))

    def test_los_renders_medidos_coinciden_como_dice_la_regla(self):
        sha = {c: medicion(c)["render"]["sha256"] for c in ("c22_peg_a_activo", "c23_peg_a_apagado", "c24_peg_a_ausente",
                                                            "c25_camara_peg_activo", "c26_camara_peg_apagado", "c27_camara_sin_peg")}
        self.assertEqual(sha["c23_peg_a_apagado"], sha["c24_peg_a_ausente"])
        self.assertNotEqual(sha["c22_peg_a_activo"], sha["c23_peg_a_apagado"])
        self.assertEqual(sha["c26_camara_peg_apagado"], sha["c27_camara_sin_peg"])
        self.assertNotEqual(sha["c25_camara_peg_activo"], sha["c26_camara_peg_apagado"])
        self.assertTrue(all(medicion("c26_camara_peg_apagado")["iguales_byte_a_byte_en_el_render"].values()))

    def test_el_fixture_de_camara_declara_la_camara_y_un_nodo_camera(self):
        t = (CASOS / "c25_camara_peg_activo.xstage").read_text(encoding="utf-8")
        self.assertIn('<camera val="Camara_A"/>', t)
        self.assertIn('<module type="CAMERA" name="Camara_A"', t)
        self.assertNotIn("<camera ", (CASOS / "c22_peg_a_activo.xstage").read_text(encoding="utf-8"))


class A803_A805ManijasBezier(unittest.TestCase):
    """A8-03 (manija ausente = largo cero), A8-04 (sin manijas = recta) y A8-05 (manijas de llave, columnas tipo 3 y velocity): c28."""

    MED = medicion("c28_bezier_manijas")

    @classmethod
    def setUpClass(cls):
        cls.ev = ev_de(CASOS / "c28_bezier_manijas.xstage", modo="harmony")

    def valores(self, caso):
        """{cuadro: (x, y, z)} que da el lector para el PEG del caso."""
        out = {}
        for f, *_ in self.MED["fotogramas"][caso]:
            c = self.ev.canales(f"Top/Peg_{caso}", f)
            out[f] = (c["posicion.x"], c["posicion.y"], c["posicion.z"])
        return out

    def test_el_lector_coincide_con_harmony_en_los_17_casos(self):
        self.assertEqual(len(self.MED["fotogramas"]), 17)
        for caso, filas in self.MED["fotogramas"].items():
            mios = self.valores(caso)
            tol = 1e-6 if caso.startswith("z") else TOL_M
            for f, x, y, z in filas:
                with self.subTest(caso=caso, f=f):
                    for a, b in zip(mios[f], (x, y, z)):
                        self.assertAlmostEqual(a, b, delta=tol)

    def test_a804_sin_manijas_es_una_recta(self):
        z0 = self.valores("z0_sin_manijas")
        for f in range(1, 26):
            self.assertAlmostEqual(z0[f][0], min(10.0, (f - 1) * 0.5), delta=1e-9)
        self.assertAlmostEqual(z0[5][0], 2.0, delta=1e-9)

    def test_a803_manija_ausente_es_largo_cero_y_escribir_el_cero_es_lo_mismo(self):
        z0, z1 = self.valores("z0_sin_manijas"), self.valores("z1_manijas_cero_explicitas")
        self.assertEqual(z0, z1)
        h = self.MED["hipotesis_de_manija_ausente"]
        for k in ("z2_manija_ausente_k2", "z5_manija_ausente_k1"):
            self.assertEqual(h[k]["largo_cero"], 0.0)
            self.assertGreater(h[k]["tercio_horizontal"], 0.8)
            self.assertGreater(h[k]["tercio_sobre_la_recta"], 0.9)
        self.assertEqual(h["z3"]["manija_horizontal_rhy_0"], 0.0)           # una manija con rhx y sin rhy es horizontal
        self.assertGreater(h["z3"]["manija_con_rhy_igual_a_rhx_escalada"], 3.0)

    def test_a803_las_manijas_absolutas_se_ignoran(self):
        recta = self.valores("z0_sin_manijas")
        self.assertEqual(self.valores("z7_absolutas_solas"), recta)                                 # solo absolutas = recta
        self.assertEqual(self.valores("z8_relativas_y_absolutas_coherentes"), self.valores("z9_relativas_y_absolutas_incoherentes"))
        self.assertNotEqual(self.valores("z8_relativas_y_absolutas_coherentes"), recta)

    def test_a805_columnas_con_manijas_propias_y_velocity(self):
        # los casos z2-z6 y z8-z12 tienen manijas propias y los v0-v3 la velocity: el primer test ya los compara con Harmony; aqui, que no son rectas
        recta = self.valores("z0_sin_manijas")
        for caso in ("z2_solo_derecha_k1_completa", "z5_solo_izquierda_k2_completa", "z10_dos_manijas_relativas", "z11_tres_llaves"):
            self.assertNotEqual(self.valores(caso), recta, caso)
        self.assertEqual(self.MED["error_lectura"]["z_campos"], 3.4e-05)


class A807ColumnaVaciaManda_El_val(unittest.TestCase):
    """A8-07: una columna de funcion SIN puntos asignada a un atributo con ``val``: manda el ``val``, no el 0 de la columna (c29)."""

    MED = medicion("c29_columna_vacia_con_val")

    @classmethod
    def setUpClass(cls):
        cls.ev = ev_de(CASOS / "c29_columna_vacia_con_val.xstage", modo="harmony")

    def test_el_lector_coincide_con_harmony_en_los_ocho_casos(self):
        self.assertEqual(len(self.MED["casos"]), 8)
        for caso, filas in self.MED["casos"].items():
            for d in filas:
                with self.subTest(caso=caso, f=d["f"]):
                    c = self.ev.canales(f"Top/Peg_{caso}", d["f"])
                    self.assertAlmostEqual(c["rotacion"], d["angulo_desde_matriz"], delta=1e-4)
                    self.assertAlmostEqual(c["escala.x"], d["escala_x_desde_matriz"], delta=1e-6)
                    self.assertAlmostEqual(c["posicion.x"], d["pos_x_campos"], delta=1e-6)

    def test_valores_clave(self):
        c = lambda caso, f=1: self.ev.canales(f"Top/Peg_{caso}", f)       # noqa: E731
        self.assertAlmostEqual(c("giro_val_5_034_col_vacia_noframes")["rotacion"], 5.034, delta=1e-9)
        self.assertAlmostEqual(c("giro_val_5_034_col_vacia_sin_noframes")["rotacion"], 5.034, delta=1e-9)
        self.assertEqual(c("escala_x_val_2_col_vacia_noframes")["escala.x"], 2.0)
        self.assertEqual(c("posicion_x_val_3_col_vacia_noframes")["posicion.x"], 3.0)
        self.assertEqual(c("giro_val_5_034_col_un_punto_en_cero")["rotacion"], 0.0)          # control: UN punto en 0 si manda

    def test_las_columnas_vacias_se_reconocen(self):
        cols = self.ev.e.columnas
        self.assertTrue(cols["Col_vacia_nf"].vacia)
        self.assertTrue(cols["Col_vacia_pts"].vacia)
        self.assertFalse(cols["Col_un_punto_cero"].vacia)


def _tx(medido):
    return medido["tx_campos"]


class R15KinematicOutput(unittest.TestCase):
    """R15: el nodo no es transparente. Harmony SI incluye su efecto en la matriz del READ; el lector no (R5) y lo avisa. r15_kinematic_output."""

    MED = json.loads((HARMONY / "r15_kinematic_output.medicion.json").read_text(encoding="utf-8"))
    LEIDOS = {"e": "R_e", "cuerpo": "R_cuerpo", "cab_k": "Rh_cab_k", "cab_k_ap": "Rh_cab_k_ap", "cab_sin_k": "Rh_cab_sin_k", "cab_k_reposo": "Rh_cab_k_reposo"}

    @classmethod
    def setUpClass(cls):
        cls.ev = ev_de(HARMONY / "r15_kinematic_output.xstage", modo="harmony")

    def medida(self, cadena):
        return _tx(next(iter(self.MED["matriz_READ"][cadena].values())))

    def desplazamiento_en_reposo(self, cadena):
        """Suma de (offset - reposo) de los Offset/Curve de la cadena: lo que mueve la cabeza respecto del PEG de origen (en campos)."""
        suf = {"cab_k": "cab_k", "cab_k_ap": "cab_k_ap", "cab_sin_k": "cab_sin_k", "cab_k_reposo": "cab_k_reposo"}[cadena]
        total = 0.0
        for pref in ("O_", "C_"):
            a = self.ev.atributos(f"Top/{pref}{suf}", 1)
            total += a["offset/x"] - a["restingoffset/x"]
        return total

    def test_la_matriz_del_lector_es_la_del_peg_de_origen_y_avisa(self):
        for cadena, read in self.LEIDOS.items():
            r = fila(self.ev, f"Top/{read}", tipos=("READ",))
            self.assertEqual(r["matriz"], [[1.0, 0.0, 2.0], [0.0, 1.0, 1.0]], cadena)
            con_nodo = cadena in ("cab_k", "cab_k_ap", "cab_k_reposo")
            self.assertEqual(any("(R15)" in a for a in r["avisos"]), con_nodo, cadena)

    def test_harmony_incluye_el_efecto_del_nodo_solo_si_esta_encendido(self):
        self.assertEqual(self.medida("e"), 2.0)
        self.assertEqual(self.medida("cuerpo"), 2.0)
        self.assertEqual(self.medida("cab_k"), 8.0)            # encendido: 2 (PEG) + 3 (Offset 4 contra 1) + 3 (Curve 9 contra 6)
        self.assertEqual(self.medida("cab_k_reposo"), 5.0)     # Offset en reposo: 2 + 3
        self.assertEqual(self.medida("cab_k_ap"), 2.0)         # apagado: la del PEG de origen
        self.assertEqual(self.medida("cab_sin_k"), 2.0)        # sin el nodo: igual

    def test_la_diferencia_con_R5_es_la_suma_de_desplazamientos_respecto_del_reposo(self):
        """Relacion medida en ESTA red (Offset + Curve, solo traslacion en x): Harmony - lector = suma de (offset - reposo) con el nodo encendido, 0 sin el."""
        for cadena, read in (("cab_k", "Rh_cab_k"), ("cab_k_reposo", "Rh_cab_k_reposo")):
            lector = fila(self.ev, f"Top/{read}", tipos=("READ",))["matriz"][0][2]
            self.assertAlmostEqual(self.medida(cadena) - lector, self.desplazamiento_en_reposo(cadena), delta=1e-9, msg=cadena)
        for cadena, read in (("cab_k_ap", "Rh_cab_k_ap"), ("cab_sin_k", "Rh_cab_sin_k")):
            lector = fila(self.ev, f"Top/{read}", tipos=("READ",))["matriz"][0][2]
            self.assertEqual(self.medida(cadena), lector, cadena)

    def test_el_render_de_la_cabeza_con_el_nodo_se_corre_360_px_rigido(self):
        r = self.MED["render"]
        x0 = lambda c: r[c]["caja"][0]                                                    # noqa: E731
        for cadena in ("cab_k", "cab_k_reposo"):                                          # el borde izquierdo sigue a la matriz: 60 px por campo sobre el control
            self.assertEqual(x0(cadena) - x0("e"), 60 * (self.medida(cadena) - self.medida("e")), cadena)
        self.assertEqual(x0("cab_k") - x0("e"), 360)                                      # 6 campos
        self.assertEqual(r["cab_k"]["px_opacos"], r["e"]["px_opacos"])                    # trasladada sin deformarse: mismos pixeles
        self.assertEqual(r["cab_k_ap"]["sha256"], r["cab_sin_k"]["sha256"])               # apagado = sin nodo, byte a byte


class R16CurveOffset(unittest.TestCase):
    """R16: CurveModule y OffsetModule deforman la forma del dibujo y no cambian la matriz del READ (que el lector entrega y avisa). r16_curva_offset."""

    MED = json.loads((HARMONY / "r16_curva_offset.medicion.json").read_text(encoding="utf-8"))
    CON_DEFORMADOR = {"oa": "R_oa", "ob": "R_ob", "ob_ap": "R_ob_ap", "ca": "R_ca", "cb": "R_cb", "oc": "R_oc", "oc_ap": "R_oc_ap", "od": "R_od", "cb_ap": "R_cb_ap"}

    @classmethod
    def setUpClass(cls):
        cls.ev = ev_de(HARMONY / "r16_curva_offset.xstage", modo="harmony")

    def test_la_matriz_es_la_del_control_en_todas_las_cadenas_y_el_lector_coincide(self):
        self.assertTrue(all(self.MED["matriz_READ_igual_a_la_del_control"].values()))
        control = fila(self.ev, "Top/R_e", tipos=("READ",))["matriz"]
        for cadena in self.MED["matriz_READ_igual_a_la_del_control"]:
            r = fila(self.ev, f"Top/R_{cadena}", tipos=("READ",))
            self.assertEqual(r["matriz"], control, cadena)
        self.assertEqual(control, [[1.0, 0.0, 2.0], [0.0, 1.0, 1.0]])

    def test_el_lector_avisa_la_deformacion_de_forma_donde_Harmony_deforma(self):
        for cadena, read in self.CON_DEFORMADOR.items():
            if "o" not in cadena[:2] and "c" not in cadena[:2]:
                continue
            r = fila(self.ev, f"Top/{read}", tipos=("READ",))
            self.assertEqual(sum("(R16)" in a for a in r["avisos"]), 1, cadena)                # UN aviso por READ
        for cadena in ("e", "dc"):
            r = fila(self.ev, f"Top/R_{cadena}", tipos=("READ",))
            self.assertFalse(any("(R16)" in a for a in r["avisos"]), cadena)

    def test_lo_medido_en_el_render(self):
        r = self.MED["render"]
        for cadena in ("e", "dc", "ca"):                       # en reposo (o sin deformador) no cambia
            self.assertEqual(r[cadena]["px_distintos_del_control"], 0, cadena)
        for cadena in ("cb", "oc", "od"):                      # fuera de reposo: cambia la forma
            self.assertGreater(r[cadena]["px_distintos_del_control"], 0, cadena)
        self.assertEqual(r["oc"]["caja"][0] - r["ca"]["caja"][0], 180)                       # Offset 4 contra 1: 3 campos * 60 px
        self.assertEqual(r["cb"]["caja"][2] - r["ca"]["caja"][2], 42)                        # Curve 9 contra 6: la forma se estira 42 px a la derecha
        for apagado in ("oc_ap", "cb_ap"):                     # con el nodo apagado, igual al control
            self.assertEqual(r[apagado]["px_distintos_del_control"], 0, apagado)
        self.assertEqual(r["oa"]["px_opacos"], 0)              # un Offset directo al DeformationComposite hace desaparecer el dibujo en esta red


class R19TransformationSwitch(unittest.TestCase):
    """R19: la entrada activa depende del dibujo expuesto (CONFIRMADO); lo demas queda como Obs (PARCIAL). r19_transformation_switch."""

    MED = json.loads((HARMONY / "r19_transformation_switch.medicion.json").read_text(encoding="utf-8"))["resultados"]["casos"]

    @classmethod
    def setUpClass(cls):
        cls.ev = ev_de(HARMONY / "r19_transformation_switch.xstage", modo="harmony")

    def test_el_dibujo_en_la_lista_cambia_la_entrada_en_harmony_y_el_lector_lo_reconoce(self):
        for f in (1, 2, 3, 4):
            m = self.MED[f"switch_encendido_f{f}"]
            ts = self.ev.ts_puerto("Top/TS", f)
            self.assertEqual(ts["dibujo"], m["dibujo_expuesto"])
            sale_por_el_0 = m["matriz_tx_campos"] == 2.0         # la cadena del puerto 0 trae el PEG de origen (x = 2)
            self.assertEqual(ts["coincide"], not sale_por_el_0, f)

    def test_brecha_conocida_el_puerto_sin_cable_da_identidad_en_harmony_y_el_lector_vuelve_al_0(self):
        """Harmony escribio las dos listas en transformation3 y transformation4 (size = 4); los puertos 3 y 4 no tienen cable. En los cuadros 2 y 3 la
        matriz medida es la identidad (x = 0); el lector, ante un puerto sin cable, cae al puerto 0 (x = 2). Hipotesis sin cerrar, ver informe."""
        for f in (2, 3):
            ts = self.ev.ts_puerto("Top/TS", f)
            self.assertTrue(ts["sin_cable"])
            self.assertEqual(ts["puerto"], 0)
            self.assertEqual(self.MED[f"switch_encendido_f{f}"]["matriz_tx_campos"], 0.0)
            self.assertEqual(fila(self.ev, "Top/R_ts", f, tipos=("READ",))["matriz"][0][2], 2.0)

    def test_apagado_no_quedo_respaldado(self):
        """El switch 'apagado' dio lo mismo que encendido, pero la medicion registra que setEnable fallo: no prueba nada sobre la regla 'apagado = 0'."""
        for f in (1, 2, 3, 4):
            a, b = self.MED[f"switch_encendido_f{f}"], self.MED[f"switch_apagado_f{f}"]
            self.assertEqual((a["caja"], a["matriz_tx_campos"]), (b["caja"], b["matriz_tx_campos"]))
            self.assertTrue(any("setEnable fallo" in x for x in b["log"]))


class R14PointConstraint2(unittest.TestCase):
    """R14: el ``PointConstraint2`` toma los PIVOTES de sus dos entradas como puntos y su efecto ya esta en ``getMatrix`` del READ (85 filas, 15 series,
    escena sintetica hecha por la API de Harmony el 30-11-2026; ``tests/fixtures/lector/mediciones/R14.medicion.json``). Cada fila arma la red real
    (PM -> PE0, PM|PMB -> PE1, PE0 -> PC.0, PE1 -> PC.1, PC -> HIJO -> READ) y compara la matriz del evaluador con la medida."""

    MED = json.loads((FIX / "mediciones" / "R14.medicion.json").read_text(encoding="utf-8"))["series"]
    TOL_A, TOL_T_PX = 5e-4, 0.01              # 4 decimales en A y 0,01 px en t (la tolerancia de la entrega)
    PX_X, PX_Y, PX_MATRIZ = 60.0, 45.0, 540.0  # px por campo en x e y; espacio de matriz = px / 540
    ATRIBUTOS = {"VOLUMEMOD": "volumemod", "VOLUMEMIN": "volumemin", "VOLUMEMAX": "volumemax", "PRIMARYPORT": "primaryport", "TRANSFORMTYPE": "transformtype"}

    @staticmethod
    def _peg(nombre, pe, piv=(0, 0)):
        (x, y), giro, esc = pe
        return peg(nombre, pos=(x, y, 0), rot=giro, esc=(esc, esc), piv=tuple(piv))

    def red(self, f, nodo, extra_pc=""):
        attrs = "".join(f'<{self.ATRIBUTOS[k]} val="{v}" />' for k, v in nodo.items())
        padre_b = "PMB" if f.get("pmb") else "PM"
        nodos = [self._peg("PM", f["pm"])] + ([self._peg("PMB", f["pmb"])] if f.get("pmb") else [])
        nodos += [self._peg("PE0", f["pe0"], f["piv0"]), self._peg("PE1", f["pe1"], f["piv1"]),
                  modulo("PointConstraint2", "PC", '<active val="100" />' + attrs + extra_pc), peg("HIJO"), read("Hoja"), modulo("COMPOSITE", "Comp")]
        cables = (cable("PM", "PE0") + cable(padre_b, "PE1") + cable("PE0", "PC") + cable("PE1", "PC", pi=1) + cable("PC", "HIJO")
                  + cable("HIJO", "Hoja") + cable("Hoja", "Comp"))
        return Evaluador(ESC.abrir_xml(xstage(nodos, cables)))

    def medida_del_evaluador(self, ev):
        """(A, t en px) de la matriz del READ, devuelta del espacio de campos al de matriz (``F = D⁻¹ M D``)."""
        m = fila(ev, "Top/Hoja", tipos=("READ",))["matriz"]
        kx, ky = self.PX_X / self.PX_MATRIZ, self.PX_Y / self.PX_MATRIZ
        a = ((m[0][0], m[0][1] * kx / ky), (m[1][0] * ky / kx, m[1][1]))
        return a, (m[0][2] * kx * self.PX_MATRIZ, m[1][2] * ky * self.PX_MATRIZ)

    def test_las_85_filas_medidas_en_harmony(self):
        filas = peor_a = peor_t = 0
        for nombre, serie in self.MED.items():
            for f in serie["filas"]:
                with self.subTest(serie=nombre, caso=f["caso"]):
                    a, t = self.medida_del_evaluador(self.red(f, serie["nodo"]))
                    ea = max(abs(a[i][j] - f["medido_A"][i][j]) for i in range(2) for j in range(2))
                    et = max(abs(t[0] - f["medido_t_px"][0]), abs(t[1] - f["medido_t_px"][1]))
                    peor_a, peor_t, filas = max(peor_a, ea), max(peor_t, et), filas + 1
                    self.assertLess(ea, self.TOL_A)
                    self.assertLess(et, self.TOL_T_PX)
        self.assertEqual(filas, 85)

    def test_la_serie_de_reposo_no_cambia_nada(self):
        """Con las dos entradas quietas el nodo deja al dibujo donde esta (A = I, t = 0)."""
        f = self.MED["S1_def"]["filas"][0]
        a, t = self.medida_del_evaluador(self.red(f, {}))
        self.assertEqual((round(a[0][0], 9), round(a[1][1], 9), round(a[0][1], 9), round(t[0], 6)), (1.0, 1.0, 0.0, 0.0))

    def test_sin_avisos_con_los_valores_de_rig(self):
        for nombre in ("S1_def", "S5_izq", "S4_vmax150"):
            serie = self.MED[nombre]
            for f in serie["filas"]:
                ev = self.red(f, serie["nodo"])
                self.assertEqual([x for x in fila(ev, "Top/Hoja", tipos=("READ",))["avisos"] if "R14" in x], [], (nombre, f["caso"]))

    def test_giro_y_escala_propios_de_una_entrada_no_mueven_su_pivote(self):
        """S2: girar o escalar un PEG de entrada sobre su propio pivote no cambia la matriz del READ respecto del reposo."""
        for f in self.MED["S2_def"]["filas"][:4]:                # las cuatro filas sin otro movimiento: matriz identidad, t = 0
            a, t = self.medida_del_evaluador(self.red(f, {}))
            self.assertEqual([round(a[0][0], 9), round(a[1][1], 9), round(a[0][1], 9), round(a[1][0], 9)], [1.0, 1.0, 0.0, 0.0], f["caso"])
            self.assertAlmostEqual(t[0], 0.0, delta=self.TOL_T_PX, msg=f["caso"])
            self.assertAlmostEqual(t[1], 0.0, delta=self.TOL_T_PX, msg=f["caso"])

    def test_saturacion_del_volumen(self):
        """S4: s = 10 da k = 0,325 sin saturar; s = 0,2 y 0,05 saturan en VOLUMEMAX/100 = 2 (con VOLUMEMAX = 150, en 1,5)."""
        k = lambda serie, i: self.medida_del_evaluador(self.red(self.MED[serie]["filas"][i], self.MED[serie]["nodo"]))[0][0][0]  # noqa: E731
        self.assertAlmostEqual(k("S4_def", 2), 0.325, delta=self.TOL_A)
        self.assertAlmostEqual(k("S4_def", 4), 2.0, delta=self.TOL_A)
        self.assertAlmostEqual(k("S4_def", 5), 2.0, delta=self.TOL_A)
        self.assertAlmostEqual(k("S4_vmax150", 5), 1.5, delta=self.TOL_A)

    def test_fuera_de_lo_medido_se_avisa_y_la_ley_se_aplica(self):
        f = self.MED["S1_def"]["filas"][2]
        for atributo in ("smooth", "balance", "skewcontrol", "stretchmax", "stretchmin"):
            ev = self.red(f, {}, extra_pc=f'<{atributo} val="25" />')
            avisos = fila(ev, "Top/Hoja", tipos=("READ",))["avisos"]
            self.assertTrue(any(atributo in x and "R14" in x for x in avisos), (atributo, avisos))
            a, _ = self.medida_del_evaluador(ev)
            self.assertAlmostEqual(a[0][0], f["medido_A"][0][0], delta=self.TOL_A)

    def test_active_parcial_no_se_aplica_y_avisa(self):
        """ACTIVE entre 0 y 100: la entrega solo da una aproximacion (error de matriz <= 0,034): no se inventa; la matriz queda como R5 y avisa."""
        f = self.MED["S1_def"]["filas"][2]
        ev = self.red(f, {})
        completo = self.medida_del_evaluador(ev)
        ev = Evaluador(ESC.abrir_xml(xstage(*self._nodos_y_cables(f, active="50"))))
        fila_ = fila(ev, "Top/Hoja", tipos=("READ",))
        self.assertTrue(any("active = 50" in x and "R14" in x for x in fila_["avisos"]), fila_["avisos"])
        self.assertTrue(ev.pc2_activo("Top/PC", 1))
        self.assertNotEqual(self.medida_del_evaluador(ev)[1], completo[1])

    def _nodos_y_cables(self, f, active="100"):
        nodos = [self._peg("PM", f["pm"]), self._peg("PE0", f["pe0"], f["piv0"]), self._peg("PE1", f["pe1"], f["piv1"]),
                 modulo("PointConstraint2", "PC", f'<active val="{active}" />'), peg("HIJO"), read("Hoja"), modulo("COMPOSITE", "Comp")]
        cables = (cable("PM", "PE0") + cable("PM", "PE1") + cable("PE0", "PC") + cable("PE1", "PC", pi=1) + cable("PC", "HIJO")
                  + cable("HIJO", "Hoja") + cable("Hoja", "Comp"))
        return nodos, cables

    def test_pivotes_iguales_el_nodo_no_actua(self):
        """Seccion 1 de la entrega: con los dos pivotes en el mismo lugar el segmento de reposo mide cero y el nodo no hace nada (las 9 redes de la
        primera medicion): la matriz es la de la cadena por el puerto 0, ``pc2_activo`` es falso y no hay aviso."""
        f = {"pm": [[0, 0], 0, 1], "pmb": None, "pe0": [[1, 0], 0, 1], "pe1": [[2, 1], 30, 1], "piv0": [0, 0], "piv1": [0, 0]}
        ev = self.red(f, {})
        fila_ = fila(ev, "Top/Hoja", tipos=("READ",))
        self.assertEqual(fila_["matriz"][0][2], 1.0)
        self.assertFalse(ev.pc2_activo("Top/PC", 1))
        self.assertEqual([x for x in fila_["avisos"] if "R14" in x], [])

    def test_apagado_y_active_cero_no_actuan(self):
        f = self.MED["S1_def"]["filas"][2]
        nodos, cables = self._nodos_y_cables(f, active="0")
        ev = Evaluador(ESC.abrir_xml(xstage(nodos, cables)))
        self.assertFalse(ev.pc2_activo("Top/PC", 1))
        nodos[3] = modulo("PointConstraint2", "PC", '<active val="100" />', apagado=True)
        ev = Evaluador(ESC.abrir_xml(xstage(nodos, cables)))
        self.assertFalse(ev.pc2_activo("Top/PC", 1))
        t = self.medida_del_evaluador(ev)[1]                      # la de PE0 (0, -1 campo = 0, -45 px): lo cruza como transparente
        self.assertEqual((round(t[0], 6), round(t[1], 6)), (0.0, -45.0))


if __name__ == "__main__":
    unittest.main()
