"""Camino de horneado de `bake2` sobre los casos sinteticos de sightread/tests/fixtures/lector/casos (A7), con dibujos rectangulares sinteticos
(`bake2_util`): Z de la cadena, matriz, orden por puerto, PEG apagado, fotogramas clave y `hornear_rango`.

Comprueba contra los valores esperados de cada caso (esperado.json): Z, parte lineal de la matriz (cuando no tiene traslacion) y que solo se dibuje lo no apagado.
    python -I -m unittest discover -s tests -p test_horneado_lector.py
"""
import json, os, re, shutil, sys, tempfile, unittest
from pathlib import Path

sys.dont_write_bytecode = True
sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import bake2_util as U  # noqa: E402
from pegcraft.bake2 import hornear, procedencia as PR, rango as R2  # noqa: E402
from pegcraft.keyframes import keyframes  # noqa: E402
from sightread.lector import abrir  # noqa: E402

CASOS = Path(__file__).resolve().parent.parent / "sightread" / "tests" / "fixtures" / "lector" / "casos"
NOMBRES = sorted(p.name[:-len(".xstage")] for p in CASOS.glob("*.xstage"))
TOL = 1e-6
# c09 f=11: el esperado de A7 ("constante entre dos llaves iguales") discrepa de la regla de velocity del lector; se mide en Harmony aparte.
DISCUTIDOS = {("c09_puntos_coincidentes", 11)}


def esperado(nombre):
    return json.loads((CASOS / f"{nombre}.esperado.json").read_text(encoding="utf-8"))


def lecturas(e, f):
    """{ruta: fila esperada} de los READ del fotograma f."""
    return {r: v for r, v in e["evaluacion"][str(f)].items() if v["tipo"] == "READ"}


class Base(unittest.TestCase):
    def setUp(self):
        self._t = tempfile.TemporaryDirectory(prefix="horneado_lector_")
        self.addCleanup(self._t.cleanup)
        self.dir = Path(self._t.name)

    def caso(self, nombre):
        """Copia el caso a una carpeta propia con los dos dibujos que referencian (rectangulos sinteticos)."""
        esc = self.dir / nombre
        xs = esc / f"{nombre}.xstage"
        esc.mkdir(parents=True)
        shutil.copy(CASOS / f"{nombre}.xstage", xs)
        for nom, carpeta in re.findall(r'<element id="\d+" elementName="([^"]+)" elementFolder="([^"]+)"', xs.read_text(encoding="utf-8")):
            (esc / "elements" / carpeta).mkdir(parents=True, exist_ok=True)
            for d in ("1", "2"):
                U.w.escribir_archivo(esc / "elements" / carpeta / f"{nom}-{d}.tvg", U.dibujo_rectangulo())
        return xs

    def piezas(self, xs, f):
        h = hornear(str(xs), f, procedencia=True)
        return {p["piece"]["source"]: p["piece"] for p in PR.piezas(h.scene_ir)}, h


class HorneadoDeLosCasos(Base):
    def test_z_matriz_y_ausencias_de_cada_caso(self):
        """Cada READ no apagado y con dibujo sale con el signo y el orden de la Z de su cadena y la parte lineal de su matriz (sin traslacion ni sesgo); lo apagado no sale."""
        z_vistas = matrices = 0
        for nombre in NOMBRES:
            xs = self.caso(nombre)
            e = esperado(nombre)
            for f in map(int, e["evaluacion"]):
                if (nombre, f) in DISCUTIDOS:
                    continue
                piezas, _ = self.piezas(xs, f)
                esp = lecturas(e, f)
                for ruta, p in piezas.items():
                    self.assertIn(ruta, esp, f"{nombre} f{f}")
                    self.assertFalse(esp[ruta]["apagado"], f"{nombre} f{f} {ruta}")
                    # El esperado de estos casos es el del lector en modo `paridad`, que cuenta un PEG apagado de la cadena. Con un PEG apagado en la cadena el valor
                    # esperado de `harmony` (identidad) no esta medido en Harmony: ni la Z ni la matriz se comparan (lo cubre `test_peg_apagado_no_transforma`).
                    apagada = any(e["evaluacion"][str(f)][c]["apagado"] for c in esp[ruta]["cadena"] if c != ruta and c in e["evaluacion"][str(f)])
                    if esp[ruta]["z"] is not None and not apagada:     # los esperados sin Z calculable (null) no se comparan (ADR-0008)
                        # `depth` es la profundidad de origen del plano (la Z reescalada por la camara): conserva el signo y el orden, no el valor
                        self.assertEqual((p["depth"] > 0) - (p["depth"] < 0), (esp[ruta]["z"] > 0) - (esp[ruta]["z"] < 0), msg=f"{nombre} f{f} {ruta}")
                        z_vistas += 1
                    m = esp[ruta]["matriz"]
                    sesgo = any(abs((v.get("canales") or {}).get("sesgo", 0.0) or 0.0) > 1e-9 for v in e["evaluacion"][str(f)].values())   # el sesgo de la cadena lo trata la camara/matriz propia de bake2 (C04)
                    if m is not None and not apagada and not esp[ruta]["cortada"] and not sesgo and all(abs(x) < 1e-12 for x in (m[0][2], m[1][2])):
                        a, c, b, d = p["matrix"][:4]       # [a, c, b, d, tx, ty] (columnas de la matriz 2x2 del SVG)
                        for got, want in ((a, m[0][0]), (b, m[0][1]), (c, m[1][0]), (d, m[1][1])):
                            self.assertAlmostEqual(got, want, delta=1e-5, msg=f"{nombre} f{f} {ruta}")
                        matrices += 1
                con_z = [(esp[r]["z"], p["depth"]) for r, p in piezas.items() if esp[r]["z"] is not None and not any(e["evaluacion"][str(f)][c]["apagado"] for c in esp[r]["cadena"] if c != r and c in e["evaluacion"][str(f)])]
                for za, da in con_z:
                    for zb, db in con_z:
                        if za < zb - TOL:
                            self.assertLess(da, db, f"{nombre} f{f}: el orden de la Z no se conserva")
        self.assertGreater(z_vistas, 10)
        self.assertGreater(matrices, 10)

    def test_composites_anidados_orden_por_puerto(self):
        """c06: Fondo en el puerto 0; el grupo entrega P1+P2 (composite interior) en el 1 y P3 en el 2: atras -> adelante."""
        piezas, h = self.piezas(self.caso("c06_composites_anidados"), 1)
        orden = sorted(piezas.values(), key=lambda p: p["order"])
        self.assertEqual([p["source"].split("/")[-1] for p in orden], ["Dibujo_Fondo", "Dibujo_P1", "Dibujo_P2", "Dibujo_P3"])
        self.assertEqual(orden[0]["ports"], [0])      # el fondo cuelga del puerto 0 del composite raiz
        for p in orden:
            self.assertEqual(p["matrix"], [1.0, 0.0, 0.0, 1.0, 0.0, 0.0])
        self.assertEqual(h.avisos, [])

    def test_grupo_con_multiport_trae_los_read_de_dentro(self):
        """c04: el caso con grupo y MULTIPORT dibuja los READ de dentro."""
        piezas, _ = self.piezas(self.caso("c04_grupo_multiport"), 1)
        self.assertTrue(any(r.count("/") >= 2 for r in piezas), sorted(piezas))

    def test_peg_apagado_no_transforma(self):
        """c10: Peg_Apagado (apagado, escala x 2, z 0,5) en la cadena del READ. Con el lector en modo `harmony` un PEG apagado no transforma (identidad)."""
        e = esperado("c10_peg_apagado")
        f = int(sorted(e["evaluacion"], key=int)[0])
        piezas, _ = self.piezas(self.caso("c10_peg_apagado"), f)
        self.assertTrue(piezas)
        for ruta, p in piezas.items():
            self.assertAlmostEqual(p["matrix"][0], 1.0, delta=1e-5, msg=ruta)


class RangoIgualQueFotogramaAFotograma(Base):
    def test_rango_igual_que_fotograma_a_fotograma(self):
        """`hornear_rango` da el mismo `scene_ir` que `hornear` por fotograma y avisa el avance por cada uno."""
        xs = self.caso("c06_composites_anidados")
        avance = []
        tot = R2.hornear_rango(str(xs), self.dir / "rango", 1, 3, 1, avance=lambda i, n, f: avance.append((i, n, f)))
        self.assertEqual(avance, [(1, 3, 1), (2, 3, 2), (3, 3, 3)])
        self.assertEqual(tot["fotogramas"], 3)
        for f in (1, 2, 3):
            b = json.loads((self.dir / "rango" / f"f{f:04d}" / R2.NOMBRE_IR).read_text(encoding="utf-8"))
            self.assertEqual(b, hornear(str(xs), f).scene_ir, f)

    def test_sin_dibujo_avisa_y_omite(self):
        """Sin los .tvg en disco el horneado no revienta: avisa y no dibuja la pieza."""
        xs = self.dir / "c02.xstage"
        shutil.copy(CASOS / "c02_read_peg_estatico.xstage", xs)
        piezas, h = self.piezas(xs, 1)
        self.assertEqual(piezas, {})
        self.assertTrue(any(a.startswith("dibujo ausente") for a in h.avisos), h.avisos)


class Keyframes(unittest.TestCase):
    def test_dibujo_fijo_un_solo_cambio(self):
        xs = CASOS / "c02_read_peg_estatico.xstage"
        kf = keyframes(str(xs), 1, 24)
        self.assertEqual(len(kf), 1)
        self.assertEqual(kf[0][0], 1)

    def test_hasta_por_omision_es_nbframes(self):
        xs = CASOS / "c07_columnas_tres_tipos.xstage"
        self.assertEqual(abrir(str(xs)).n_fotogramas, esperado("c07_columnas_tres_tipos")["escena"]["fotogramas"])
        kf = keyframes(str(xs))
        self.assertEqual(kf[0][0], 1)
        self.assertEqual([f for f, _ in kf], sorted({f for f, _ in kf}))


class DibujoIlegible(unittest.TestCase):
    """Un `.tvg` ilegible no aborta el cuadro: la pieza se omite y se avisa (antes `TVG_ILEGIBLE` del horneador anterior)."""

    def test_formas_cargar_avisa_y_devuelve_vacio(self):
        from pegcraft.bake2 import formas
        formas_, avisos = formas.cargar(b"esto no es un tvg", "elements/X/X-1.tvg")
        self.assertEqual(formas_, [])
        self.assertEqual(len(avisos), 1)
        self.assertTrue(avisos[0].startswith("dibujo ilegible elements/X/X-1.tvg: "), avisos)

    def test_el_horneado_completo_no_aborta_y_lo_clasifica_el_analisis(self):
        from pegcraft.analisis.escena_v2 import clasificar_aviso
        with tempfile.TemporaryDirectory(prefix="horneado_ilegible_") as t:
            esc = Path(t) / "escena"
            (esc / "elements" / "Dibujo_A").mkdir(parents=True)
            (esc / "elements" / "Dibujo_A" / "Dibujo_A-1.tvg").write_bytes(b"")
            xs = esc / "c02.xstage"
            shutil.copy(CASOS / "c02_read_peg_estatico.xstage", xs)
            h = hornear(str(xs), 1, procedencia=True)
        self.assertEqual(PR.piezas(h.scene_ir), [])
        malos = [a for a in h.avisos if a.startswith("dibujo ilegible")]
        self.assertEqual(len(malos), 1, h.avisos)
        self.assertEqual(clasificar_aviso(malos[0])[0], "tvg_no_reconocido")


if __name__ == "__main__":
    unittest.main()
