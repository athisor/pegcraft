"""Horneador v2, Paso 5g: PA02c, un READ apagado no presta su cadena (enmienda a PA02b).

Fixtures sinteticos: 21 topologias abstractas con sus nodos apagados (`tests/datos/pa02c/casos_PA02c.json`: 126 filas con los parametros de A y de B, la caja
que dio Harmony y el centro y el ancho que predice la regla). Las topologias no vienen en el archivo (solo su descripcion): se arman aqui, con el generador
de `sightread/sintetico`, y los nodos apagados se marcan en la escena. Para cada fila el horneador tiene que dar el mismo centro y ancho con un error de caja
<= 1,5 px (y la misma caja que Harmony), o ninguna imagen si Harmony no dibujo nada.

    python -m unittest discover -s tests -p "test_bake2_5g.py"
"""
import json
import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import bake2_util as U  # noqa: E402

from test_bake2_5d import PA02, hornea, transformacion_de_grupo, spec_pa02  # noqa: E402
from test_bake2_5e import CAMPOS_COMP, H, TOL, Base, cajas, centro_ancho, spec_de_topologia, transformaciones, _lista_a, _lista_b  # noqa: E402

import tempfile  # noqa: E402

DATOS = json.loads((Path(__file__).resolve().parent / "datos" / "pa02c" / "casos_PA02c.json").read_text(encoding="utf-8"))
PASA = {"COMPOSITE_MODE": "compositePassthrough"}


def _read(padre: str) -> dict:
    return {"tipo": "READ", "dibujo": "rectangulo", "padre_puerto0": padre}


def _base(nodos: dict, enlaces: list, grupos=None) -> dict:
    """Topologia con el Apply (`PEG_B` en su puerto 2) y la salida; `nodos` y `enlaces` los pone cada caso."""
    todos = {"PEG_A": {"tipo": "PEG"}, "PEG_B": {"tipo": "PEG"}, "APPLY": {"tipo": "PEG_APPLY3_V2"}, **nodos}
    return {"nodos": todos, "enlaces": enlaces + [["PEG_B", 0, "APPLY", 2], ["APPLY", 0, "SALIDA", 0]], "grupos": grupos or []}


def topo_cadena(comp_attrs=None, grupos=False, con_peg_i=False) -> dict:
    """READ_1(PEG_A) -> COMP_1 -> READ_2 -> COMP_2 -> APPLY.0, con los dos pares en un grupo cada uno si `grupos`, y un PEG identidad entre PEG_A y READ_1."""
    at = {"atributos": dict(comp_attrs or {})}
    nodos = {"COMP_1": {"tipo": "COMPOSITE", **at}, "COMP_2": {"tipo": "COMPOSITE", **at}, "READ_1": _read("PEG_A"), "READ_2": _read("COMP_1")}
    enlaces = [["READ_1", 0, "COMP_1", 0], ["READ_2", 0, "COMP_2", 0], ["COMP_2", 0, "APPLY", 0]]
    if con_peg_i:
        nodos["PEG_I"] = {"tipo": "PEG"}
        nodos["READ_1"] = _read("PEG_I")
        enlaces.append(["PEG_A", 0, "PEG_I", 0])
    gr = [{"nombre": "GRUPO_1", "nodos": ["READ_1", "COMP_1"]}, {"nombre": "GRUPO_2", "nodos": ["READ_2", "COMP_2"]}] if grupos else []
    return _base(nodos, enlaces, gr)


def topo_reads(n: int) -> dict:
    """READ_1(PEG_A) -> READ_2 [-> READ_3] -> APPLY.0, sin composite."""
    nodos = {"READ_1": _read("PEG_A")}
    for i in range(2, n + 1):
        nodos[f"READ_{i}"] = _read(f"READ_{i - 1}")
    return _base(nodos, [[f"READ_{n}", 0, "APPLY", 0]])


def topo_dos_entradas(atributos=None, a_en_puerto0=True) -> dict:
    """COMP_1 con READ_1 en el puerto 0 y READ_1b en el puerto 1; una lleva PEG_A y la otra un PEG identidad (PEG_ID). READ_2 lee COMP_1 y va al Apply."""
    pa, pi = ("PEG_A", "PEG_ID") if a_en_puerto0 else ("PEG_ID", "PEG_A")
    nodos = {"PEG_ID": {"tipo": "PEG"}, "COMP_1": {"tipo": "COMPOSITE", "atributos": dict(atributos or {})}, "COMP_2": {"tipo": "COMPOSITE", "atributos": {}},
             "READ_1": _read(pa), "READ_1b": _read(pi), "READ_2": _read("COMP_1")}
    return _base(nodos, [["READ_1", 0, "COMP_1", 0], ["READ_1b", 0, "COMP_1", 1], ["READ_2", 0, "COMP_2", 0], ["COMP_2", 0, "APPLY", 0]])


TOPOLOGIAS = {
    "c0": lambda: topo_cadena(), "c_r1off": lambda: topo_cadena(), "c_r1off_pass": lambda: topo_cadena(PASA), "c_pa_off": lambda: topo_cadena(),
    "c_c1off": lambda: topo_cadena(), "c_c2off": lambda: topo_cadena(),
    "g0": lambda: topo_cadena(grupos=True), "g_r1off": lambda: topo_cadena(grupos=True), "g_r1off_pass": lambda: topo_cadena(PASA, grupos=True),
    "g_g1off": lambda: topo_cadena(grupos=True), "g_g2off": lambda: topo_cadena(grupos=True),
    "r_r1off": lambda: topo_reads(2), "r_mid_off": lambda: topo_reads(3),
    "pi_on": lambda: topo_cadena(con_peg_i=True), "pi_off": lambda: topo_cadena(con_peg_i=True),
    "d_two_b_on": lambda: topo_dos_entradas(), "d_two_b_off": lambda: topo_dos_entradas(), "d_two_a_off": lambda: topo_dos_entradas(),
    "rm_p0_on": lambda: topo_dos_entradas({"OUTPUT_Z": "RIGHTMOST"}, a_en_puerto0=False), "rm_p0_off": lambda: topo_dos_entradas({"OUTPUT_Z": "RIGHTMOST"}, a_en_puerto0=False),
    "pn_p0_off": lambda: topo_dos_entradas({"OUTPUT_Z": "PORTNUMBER", "OUTPUT_Z_INPUT_PORT": "1"}, a_en_puerto0=False),
}


def apagar(spec: dict, nombres) -> dict:
    """Marca como apagados (`apagado: true`) los nodos de `spec` con esos nombres, dentro de grupos o no."""
    def rec(lista):
        for n in lista:
            if n.get("nombre") in nombres:
                n["apagado"] = True
            if "nodos" in n:
                rec(n["nodos"])
    rec(spec["nodos"])
    return spec


class BasePA02c(Base):
    def spec(self, topo, apagados, a, b):
        return apagar(spec_de_topologia(topo, _lista_a(a), _lista_b(b)), set(apagados))

    def hornea_apagada(self, topo, apagados, a, b):
        type(self).n += 1
        return hornea(self.raiz / f"p{self.n}", self.spec(topo, apagados, a, b))

    def contexto(self, topo, apagados=(), a=(1, 0, 0, 0, 0), b=(0, 0, 1, 0, 0)):
        type(self).n += 1
        ruta = U.escribir_escena(self.raiz / f"q{self.n}", self.spec(topo, apagados, list(a), list(b)))
        avisos = []
        return H._Contexto(ruta, 1, "transparente", avisos), avisos


class TestCasosMedidos(BasePA02c):
    """Los 21 casos de la entrega: centro y ancho (o sin imagen) contra lo que midio Harmony, con el apagado puesto."""

    def test_hay_126_filas_de_21_topologias(self):
        self.assertEqual(len(DATOS["casos"]), 21)
        self.assertEqual(sum(len(c["filas"]) for c in DATOS["casos"]), 126)
        self.assertEqual({c["id"] for c in DATOS["casos"]}, set(TOPOLOGIAS))
        self.assertTrue(all(_lista_a(f["A"])[4] == 0 and _lista_b(f["B"])[3] == 0 for c in DATOS["casos"] for f in c["filas"]))

    def test_cada_fila_da_el_mismo_centro_y_ancho_que_la_regla_y_la_caja_de_harmony(self):
        con_imagen = sin_imagen = 0
        peor = peor_harmony = 0.0
        for c in DATOS["casos"]:
            topo = TOPOLOGIAS[c["id"]]()
            for f in c["filas"]:
                with self.subTest(caso=c["id"], fila=f["caso"]):
                    ir = self.hornea_apagada(topo, c["apagados"], f["A"], f["B"]).scene_ir
                    if f["caja_harmony"] is None:
                        self.assertEqual(transformaciones(ir), [], (c["id"], f["caso"]))
                        sin_imagen += 1
                        continue
                    cs = cajas(ir, self.t0)
                    self.assertEqual(len(cs), 1, (c["id"], cs))
                    (cx, cy), ancho = centro_ancho(cs[0])
                    err = max(abs(cx - f["pred_centro"][0]), abs(cy - f["pred_centro"][1]), abs(ancho - f["pred_ancho"]))
                    peor = max(peor, err)
                    self.assertLessEqual(err, TOL, (c["id"], f["caso"], (cx, cy, ancho), f["pred_centro"], f["pred_ancho"]))
                    for mio, harmony in zip(cs[0], f["caja_harmony"]):
                        peor_harmony = max(peor_harmony, abs(mio - harmony))
                        self.assertAlmostEqual(mio, harmony, delta=TOL)
                    con_imagen += 1
        self.assertEqual((con_imagen, sin_imagen), (120, 6))
        print(f"\nPA02c: {con_imagen} filas con imagen y {sin_imagen} sin imagen; error maximo contra la prediccion {peor:.3f} px, contra la caja de Harmony {peor_harmony:.3f} px", file=sys.stderr)


class TestCadenaViva(BasePA02c):
    """El mecanismo: `heredada` solo cuenta las entradas vivas de un composite; un PEG o un READ apagado en el camino no cortan."""

    def test_sin_entradas_vivas_la_cadena_es_la_identidad_con_composite_bitmap_passthrough_y_grupos(self):
        for nombre, topo, read in (("bitmap", topo_cadena(), "Top/READ_2"), ("passthrough", topo_cadena(PASA), "Top/READ_2"),
                                   ("grupos", topo_cadena(grupos=True), "Top/GRUPO_2/READ_2"), ("grupos pasa", topo_cadena(PASA, grupos=True), "Top/GRUPO_2/READ_2")):
            with self.subTest(topologia=nombre):
                cx, _ = self.contexto(topo, ["READ_1"], a=(0.5, 3, 1, 1, 0))
                self.assertEqual(cx.heredada(read), ())
                self.assertEqual(cx.cadena(read), (H.afin.IDENTIDAD, 0.0))
                cx, _ = self.contexto(topo, [], a=(0.5, 3, 1, 1, 0))
                self.assertEqual(cx.heredada(read), ("Top/PEG_A",))

    def test_sin_entradas_vivas_es_la_identidad_con_cualquier_output_z(self):
        for modo in ("LEFTMOST", "RIGHTMOST", "FRONTMOST", "BACKMOST", "PORTNUMBER"):
            with self.subTest(output_z=modo):
                topo = topo_dos_entradas({"OUTPUT_Z": modo, "OUTPUT_Z_INPUT_PORT": "2"})
                cx, _ = self.contexto(topo, ["READ_1", "READ_1b"], a=(0.5, 3, 1, 1, 0))
                self.assertEqual(cx.heredada("Top/READ_2"), ())

    def test_un_read_apagado_en_una_cadena_read_read_directa_no_corta_la_herencia(self):
        for topo, apagados, read in ((topo_reads(2), ["READ_1"], "Top/READ_2"), (topo_reads(3), ["READ_2"], "Top/READ_3"), (topo_reads(3), ["READ_1", "READ_2"], "Top/READ_3")):
            with self.subTest(apagados=apagados):
                cx, _ = self.contexto(topo, apagados, a=(0.5, 3, 1, 1, 0))
                self.assertEqual(cx.heredada(read), ("Top/PEG_A",))
                self.assertEqual(cx.cadena(read)[1], 3.0)

    def test_un_peg_apagado_es_neutro_y_no_corta_a_sus_padres(self):
        cx, _ = self.contexto(topo_cadena(con_peg_i=True), ["PEG_I"], a=(0.5, 3, 1, 1, 0))
        mu, z = cx.cadena("Top/READ_2")
        cx2, _ = self.contexto(topo_cadena(con_peg_i=True), [], a=(0.5, 3, 1, 1, 0))
        mu2, z2 = cx2.cadena("Top/READ_2")
        self.assertEqual((mu, z), (mu2, z2))
        self.assertNotEqual(mu, H.afin.IDENTIDAD)
        cx3, _ = self.contexto(topo_cadena(), ["PEG_A"], a=(0.5, 3, 1, 1, 0))
        self.assertEqual(cx3.cadena("Top/READ_2"), (H.afin.IDENTIDAD, 0.0))

    def test_apagar_un_composite_del_camino_o_un_grupo_no_cambia_la_cadena(self):
        for topo, apagados, read in ((topo_cadena(), ["COMP_1"], "Top/READ_2"), (topo_cadena(grupos=True), ["GRUPO_1"], "Top/GRUPO_2/READ_2"),
                                     (topo_cadena(grupos=True), ["GRUPO_2"], "Top/GRUPO_2/READ_2")):
            with self.subTest(apagados=apagados):
                cx, _ = self.contexto(topo, apagados, a=(0.5, 3, 1, 1, 0))
                self.assertEqual(cx.heredada(read), ("Top/PEG_A",))

    def test_el_apagado_se_salta_antes_de_elegir_por_output_z(self):
        """LEFTMOST, RIGHTMOST y PORTNUMBER eligen entre las entradas VIVAS: la entrada elegida apagada pasa el turno a la otra."""
        casos = (({"OUTPUT_Z": "LEFTMOST"}, True, ["READ_1b"], "PEG_A"), ({"OUTPUT_Z": "LEFTMOST"}, True, ["READ_1"], "PEG_ID"),
                 ({"OUTPUT_Z": "RIGHTMOST"}, True, ["READ_1"], "PEG_ID"), ({"OUTPUT_Z": "RIGHTMOST"}, True, ["READ_1b"], "PEG_A"),
                 ({"OUTPUT_Z": "PORTNUMBER", "OUTPUT_Z_INPUT_PORT": "1"}, True, ["READ_1"], "PEG_ID"), ({"OUTPUT_Z": "PORTNUMBER", "OUTPUT_Z_INPUT_PORT": "2"}, True, ["READ_1b"], "PEG_A"),
                 ({"OUTPUT_Z": "LEFTMOST"}, True, [], "PEG_ID"), ({"OUTPUT_Z": "RIGHTMOST"}, True, [], "PEG_A"))
        for atributos, a_en_0, apagados, peg in casos:
            with self.subTest(atributos=atributos, apagados=apagados):
                cx, _ = self.contexto(topo_dos_entradas(atributos, a_en_0), apagados, a=(0.5, 1, 0, 0, 0))
                self.assertEqual(cx.heredada("Top/READ_2"), ("Top/" + peg,))

    def test_un_read_en_un_grupo_apagado_sigue_vivo(self):
        """Para la cadena heredada cuenta el apagado del propio READ, no el de su grupo: el grupo de READ_1 es una cadena pura y, apagado, es transparente (V02b), asi
        que la cadena de PEG_A sigue pasando."""
        cx, _ = self.contexto(topo_cadena(grupos=True), ["GRUPO_1"], a=(0.5, 3, 1, 1, 0))
        self.assertEqual(cx.heredada("Top/GRUPO_2/READ_2"), ("Top/PEG_A",))

    def test_caso_de_una_escena_de_produccion_abstracta(self):
        """`caso_real_abstracto`: con READ_1 apagado `getMatrix(READ_2)` es la identidad; encendido, la matriz de PEG_A (escala 0,525 y Z 5,696)."""
        real = DATOS["caso_real_abstracto"]
        self.assertEqual(real["READ_1_apagado"]["getMatrix_READ_2"][:3], [1, 0, 0])
        self.assertEqual(real["READ_1_encendido"]["getMatrix_READ_2"][0], 0.525)
        topo = topo_cadena(grupos=True)
        apagado, _ = self.contexto(topo, ["READ_1"], a=(0.525, 5.696, 0, 0, 0), b=(5.42, 4.03, 0.346, 0, 0))
        encendido, _ = self.contexto(topo, [], a=(0.525, 5.696, 0, 0, 0), b=(5.42, 4.03, 0.346, 0, 0))
        read = "Top/GRUPO_2/READ_2"
        self.assertEqual(apagado.cadena(read), (H.afin.IDENTIDAD, 0.0))
        mu, z = encendido.cadena(read)
        self.assertAlmostEqual(z, 5.696, places=3)
        self.assertNotEqual(mu, H.afin.IDENTIDAD)


class TestLoNoMedido(BasePA02c):
    """Lo que la entrega declara sin medir sale con aviso `PA02c`, con el valor natural (recursion) y sin romper."""

    def avisos_pa02c(self, avisos):
        return [a for a in avisos if a.startswith("PA02c")]

    def test_un_composite_apagado_o_sin_entradas_vivas_como_entrada_de_otro_composite_avisa(self):
        nodos = {"PEG_ID": {"tipo": "PEG"}, "COMP_0": {"tipo": "COMPOSITE", "atributos": {}}, "COMP_1": {"tipo": "COMPOSITE", "atributos": {"OUTPUT_Z": "RIGHTMOST"}},
                 "COMP_2": {"tipo": "COMPOSITE", "atributos": {}}, "READ_1": _read("PEG_A"), "READ_1b": _read("PEG_ID"), "READ_2": _read("COMP_1")}
        topo = _base(nodos, [["READ_1", 0, "COMP_0", 0], ["COMP_0", 0, "COMP_1", 0], ["READ_1b", 0, "COMP_1", 1], ["READ_2", 0, "COMP_2", 0], ["COMP_2", 0, "APPLY", 0]])
        for apagados, peg in ((["COMP_0"], "PEG_A"), (["READ_1"], "PEG_ID"), (["READ_1", "COMP_0"], "PEG_ID")):     # RIGHTMOST: el puerto 0 es COMP_0; sin entradas vivas cede al puerto 1
            with self.subTest(apagados=apagados):
                cx, avisos = self.contexto(topo, apagados, a=(0.5, 3, 1, 1, 0))
                self.assertEqual(cx.heredada("Top/READ_2"), ("Top/" + peg,))
                self.assertTrue(self.avisos_pa02c(avisos), avisos)
        cx, avisos = self.contexto(topo, [], a=(0.5, 3, 1, 1, 0))
        self.assertEqual(cx.heredada("Top/READ_2"), ("Top/PEG_A",))
        self.assertEqual(self.avisos_pa02c(avisos), [])

    def test_un_peg_apagado_conectado_directo_a_un_composite_avisa(self):
        nodos = {"PEG_X": {"tipo": "PEG"}, "COMP_1": {"tipo": "COMPOSITE", "atributos": {}}, "COMP_2": {"tipo": "COMPOSITE", "atributos": {}},
                 "READ_1": _read("PEG_A"), "READ_2": _read("COMP_1")}
        topo = _base(nodos, [["READ_1", 0, "COMP_1", 0], ["PEG_X", 0, "COMP_1", 1], ["READ_2", 0, "COMP_2", 0], ["COMP_2", 0, "APPLY", 0]])
        cx, avisos = self.contexto(topo, ["PEG_X"])
        cx.heredada("Top/READ_2")
        self.assertTrue(self.avisos_pa02c(avisos), avisos)

    def test_portnumber_con_mas_de_dos_puertos_y_el_elegido_apagado_avisa(self):
        nodos = {"PEG_X": {"tipo": "PEG"}, "PEG_Y": {"tipo": "PEG"}, "COMP_1": {"tipo": "COMPOSITE", "atributos": {"OUTPUT_Z": "PORTNUMBER", "OUTPUT_Z_INPUT_PORT": "2"}},
                 "COMP_2": {"tipo": "COMPOSITE", "atributos": {}}, "READ_1": _read("PEG_A"), "READ_1b": _read("PEG_X"), "READ_1c": _read("PEG_Y"), "READ_2": _read("COMP_1")}
        topo = _base(nodos, [["READ_1", 0, "COMP_1", 0], ["READ_1b", 0, "COMP_1", 1], ["READ_1c", 0, "COMP_1", 2], ["READ_2", 0, "COMP_2", 0], ["COMP_2", 0, "APPLY", 0]])
        cx, avisos = self.contexto(topo, ["READ_1b"])
        cx.heredada("Top/READ_2")
        self.assertTrue(self.avisos_pa02c(avisos), avisos)
        cx, avisos = self.contexto(topo, [])
        self.assertEqual(cx.heredada("Top/READ_2"), ("Top/PEG_X",))
        self.assertEqual(self.avisos_pa02c(avisos), [])

    def test_frontmost_y_backmost_con_un_read_apagado_avisan(self):
        for modo in ("FRONTMOST", "BACKMOST"):
            with self.subTest(output_z=modo):
                cx, avisos = self.contexto(topo_dos_entradas({"OUTPUT_Z": modo}), ["READ_1b"], a=(0.5, 1, 0, 0, 0))
                self.assertEqual(cx.heredada("Top/READ_2"), ("Top/PEG_A",))
                self.assertTrue(self.avisos_pa02c(avisos), avisos)
                cx, avisos = self.contexto(topo_dos_entradas({"OUTPUT_Z": modo}), [], a=(0.5, 1, 0, 0, 0))
                cx.heredada("Top/READ_2")
                self.assertEqual(self.avisos_pa02c(avisos), [])


if __name__ == "__main__":
    unittest.main()
