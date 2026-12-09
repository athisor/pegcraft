"""Modo "harmony" del Evaluador (medido en Harmony): casos A4-01, A4-03, A4-05 y la regla de unidades A4-02 convertidos a escenas
sintéticas. Valores esperados calculados a mano / tomados de las mediciones (tolerancia de la medición: 5e-6).

    python -I -m unittest discover -s tests/lector -p "test_evaluar_harmony.py"
"""
import math
import sys
import unittest
from pathlib import Path

sys.dont_write_bytecode = True
sys.path.insert(0, str(Path(__file__).resolve().parents[3]))
sys.path.insert(0, str(Path(__file__).resolve().parent))

from sightread.lector.evaluar import Evaluador
from test_evaluar_ayuda import Escenas, cable, grupo, modulo, peg, read, xstage

ESC = Escenas()
KX, KY = 1 / 9, 1 / 12          # 4:3, 24x24x12 (P34)


def tearDownModule():
    ESC.cerrar()


def cadena(*pegs, r=None, **kw):
    nodos = list(pegs) + [r or read("Hoja"), modulo("COMPOSITE", "Comp")]
    nombres = ["P1", "P2", "P3"][: len(pegs)] + ["Hoja"]
    cables = "".join(cable(a, b) for a, b in zip(nombres, nombres[1:])) + cable("Hoja", "Comp")
    return xstage(nodos, cables, **kw)


def fila(texto, modo="harmony", f=1):
    return Evaluador(ESC.abrir_xml(texto), modo=modo).nodos(f)[0]


class Modo(unittest.TestCase):
    def test_modo_invalido(self):
        with self.assertRaises(ValueError):
            Evaluador(ESC.abrir_xml(cadena(peg("P1"))), modo="otro")

    def test_por_omision_es_harmony(self):
        self.assertEqual(Evaluador(ESC.abrir_xml(cadena(peg("P1")))).modo, "harmony")

    def test_el_modo_paridad_esta_retirado(self):
        with self.assertRaises(ValueError) as cm:
            Evaluador(ESC.abrir_xml(cadena(peg("P1"))), modo="paridad")
        self.assertIn("retiró", str(cm.exception))

    def test_peg_apagado_ya_no_es_un_parametro(self):
        with self.assertRaises(TypeError):
            Evaluador(ESC.abrir_xml(cadena(peg("P1"))), peg_apagado="cuenta")


class Q1PegApagado(unittest.TestCase):
    """A4-01: un PEG con marca propia de apagado es una identidad (no transforma ni suma Z)."""

    def textos(self):
        p1 = peg("P1", pos=(1, 0.5, 2), rot=20)
        p2 = peg("P2", pos=(2, 1, 3), rot=30, esc=(2, 3), apagado=True)
        p3 = peg("P3", pos=(-1, 0.25, 5), rot=-10, esc=(1.5, 1.5))
        ref = xstage([peg("P1", pos=(1, 0.5, 2), rot=20), p3, read("Hoja"), modulo("COMPOSITE", "Comp")],
                     cable("P1", "P3") + cable("P3", "Hoja") + cable("Hoja", "Comp"))
        return cadena(p1, p2, p3), ref

    def test_harmony_equivale_a_la_cadena_sin_p2(self):
        con, sin = self.textos()
        a, b = fila(con), fila(sin)
        self.assertAlmostEqual(a["z"], 7.0, delta=1e-9)
        self.assertAlmostEqual(a["z"], b["z"], delta=1e-9)
        for i in range(2):
            for j in range(3):
                self.assertAlmostEqual(a["matriz"][i][j], b["matriz"][i][j], delta=1e-9)

    def test_los_tres_apagados_dan_identidad(self):
        t = cadena(peg("P1", pos=(1, 0.5, 2), apagado=True), peg("P2", pos=(2, 1, 3), apagado=True), peg("P3", pos=(5, 5, 5), apagado=True))
        f = fila(t, "harmony")
        self.assertEqual(f["z"], 0.0)
        self.assertEqual(f["matriz"], [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0]])

    def test_el_apagado_propio_del_peg_no_el_de_grupo(self):
        """A4-04: la marca de un grupo no cambia la matriz; solo decide si se dibuja."""
        g = grupo("G", [modulo("MULTIPORT_IN", "In"), peg("Pg", pos=(1, 0, 4)), modulo("MULTIPORT_OUT", "Out")],
                  cable("In", "Pg") + cable("Pg", "Out"), apagado=True)
        t = xstage([peg("P1", pos=(2, 0, 1)), g, read("Hoja"), modulo("COMPOSITE", "Comp")],
                   cable("P1", "G") + cable("G", "Hoja") + cable("Hoja", "Comp"))
        f = fila(t, "harmony")
        self.assertAlmostEqual(f["z"], 5.0, delta=1e-9)                # el PEG de un grupo apagado sigue transformando
        self.assertTrue(f["dibujable"])                                # el READ está fuera del grupo
        dentro = xstage([grupo("G", [read("Hoja")], "", apagado=True), modulo("COMPOSITE", "Comp")], "")
        self.assertFalse(fila(dentro)["dibujable"])


class Q3ReadPropio(unittest.TestCase):
    """A4-03 y A4-02: READ con offset/pivote/rotación/escala; matriz medida en espacio de matriz y convertida a campos con F = D⁻¹·M·D."""

    def test_todo_el_read(self):
        # medido (espacio de matriz): [[1.732, -1.5, 0.3353], [1.0, 2.598, -0.4191]], z = 4·KZ  (offset 1,5/-0,5/4, pivote 1/2, rot 30, esc 2/3)
        r = read("Hoja", pos=(1.5, -0.5, 4), rot=30, esc=(2, 3), piv=(1, 2))
        f = fila(xstage([r, modulo("COMPOSITE", "Comp")], cable("Hoja", "Comp")), "harmony")
        m_matriz = [[1.732, -1.5, 0.3353], [1.0, 2.598, -0.4191]]
        esperada = [[m_matriz[0][0], m_matriz[0][1] * KY / KX, m_matriz[0][2] / KX],
                    [m_matriz[1][0] * KX / KY, m_matriz[1][1], m_matriz[1][2] / KY]]
        for i in range(2):
            for j in range(3):
                self.assertAlmostEqual(f["matriz"][i][j], esperada[i][j], delta=5e-3)
        self.assertAlmostEqual(f["matriz"][0][1], -1.125, delta=1e-3)       # ejemplo medido (A4-03)
        self.assertAlmostEqual(f["z"], 4.0, delta=1e-9)

    def test_posicion_bajo_padre_girado_no_es_isotropa(self):
        """Hijo con posición x=1 bajo un padre girado 90°: sube 1,333 campos en y (no 1) con 4:3."""
        t = cadena(peg("P1", rot=90), peg("P2", pos=(1, 0, 0)))
        f = fila(t, "harmony")
        self.assertAlmostEqual(f["matriz"][1][2], 4 / 3, delta=1e-9)
        self.assertAlmostEqual(f["matriz"][0][2], 0.0, delta=1e-9)

    def test_metrica_isotropa_es_la_composicion_directa(self):
        """Con métrica isótropa (K = identidad) la matriz es el producto directo T·R·S de la cadena, sin compensar el aspecto."""
        def local(pos, rot, esc):
            c, s = math.cos(math.radians(rot)), math.sin(math.radians(rot))
            return [[c * esc[0], -s * esc[1], pos[0]], [s * esc[0], c * esc[1], pos[1]]]

        def mul(a, b):
            return [[a[i][0] * b[0][j] + a[i][1] * b[1][j] + (a[i][2] if j == 2 else 0.0) for j in range(3)] for i in range(2)]
        t = cadena(peg("P1", pos=(1, 2, 0), rot=33, esc=(2, 1.5)), peg("P2", pos=(0.5, -1, 0), rot=-12), metricas=(1, 1, 24, 24, 12))
        e = mul(local((1, 2), 33, (2, 1.5)), local((0.5, -1), -12, (1, 1)))
        a = fila(t)
        for i in range(2):
            for j in range(3):
                self.assertAlmostEqual(a["matriz"][i][j], e[i][j], delta=1e-9)


class Q5aSesgo(unittest.TestCase):
    """A4-05: K(θ) = [[1, sin θ], [0, cos θ]], orden R·K·S; el READ sesga igual."""

    def lineal(self, f):
        return [row[:2] for row in f["matriz"]]

    def esperado(self, rot, sesgo, esc):
        t, k = math.radians(rot), math.radians(sesgo)
        R = [[math.cos(t), -math.sin(t)], [math.sin(t), math.cos(t)]]
        K = [[1, math.sin(k)], [0, math.cos(k)]]
        S = [[esc[0], 0], [0, esc[1]]]
        mm = lambda a, b: [[sum(a[i][m] * b[m][j] for m in range(2)) for j in range(2)] for i in range(2)]   # noqa: E731
        return mm(mm(R, K), S)

    def test_peg_con_sesgo(self):
        t = cadena(peg("P1", rot=20, sesgo=15, esc=(2, 1.5)), metricas=(1, 1, 24, 24, 12))
        f = fila(t, "harmony")
        e = self.esperado(20, 15, (2, 1.5))
        for i in range(2):
            for j in range(2):
                self.assertAlmostEqual(f["matriz"][i][j], e[i][j], delta=1e-9)
        self.assertEqual(f["avisos"], [])

    def test_read_con_sesgo(self):
        r = read("Hoja", rot=-30, sesgo=25, esc=(1, 3))
        f = fila(xstage([r, modulo("COMPOSITE", "Comp")], cable("Hoja", "Comp"), metricas=(1, 1, 24, 24, 12)), "harmony")
        e = self.esperado(-30, 25, (1, 3))
        for i in range(2):
            for j in range(2):
                self.assertAlmostEqual(f["matriz"][i][j], e[i][j], delta=1e-9)


class Dibujable(unittest.TestCase):
    def test_campo(self):
        t = xstage([read("A"), read("B", apagado=True), modulo("COMPOSITE", "Comp")], "")
        filas = {n["ruta"]: n for n in Evaluador(ESC.abrir_xml(t)).nodos(1)}
        self.assertTrue(filas["Top/A"]["dibujable"])
        self.assertFalse(filas["Top/B"]["dibujable"])
        self.assertTrue(filas["Top/B"]["apagado"])


if __name__ == "__main__":
    unittest.main()
