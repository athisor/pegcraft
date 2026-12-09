"""Horneador v2, Paso 5i: V02b, un grupo apagado que es una cadena pura es transparente (enmienda a V02 y a PA02c).

Fixtures sinteticos: 59 casos de topologia abstracta (`tests/datos/v02b/casos_V02b.json`: nodos, cables `[origen, puerto, destino, puerto]`, grupos, que se apaga y
como, y las cajas que dio Harmony) mas 4 casos con Apply-Peg de 6 filas cada uno. El horneador tiene que dar las mismas cajas (error <= 1,5 px por borde), incluida la
del READ de control que siempre aparece, y ninguna imagen donde Harmony no dibujo nada.

    python -m unittest discover -s tests -p "test_bake2_5i.py"
"""
import json
import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import bake2_util as U  # noqa: E402

from test_bake2_5e import TOL, Base, _lista_a, _lista_b, cajas, spec_de_topologia  # noqa: E402
from test_bake2_5d import hornea  # noqa: E402
from test_bake2_5g import apagar, topo_cadena  # noqa: E402

from pegcraft.bake2 import grupos as GR  # noqa: E402
from sightread.lector import abrir  # noqa: E402
from sightread.lector.modelo import Cable  # noqa: E402


class _Nodo:
    def __init__(self, tipo, ruta=""):
        self.tipo = tipo
        self.ruta = ruta


class _EscenaFalsa:
    """Lo minimo de `Escena` que lee `grupos.analizar`: un grupo `Top/G` con MPI, un nodo y MPO (los cables los pone cada prueba), un READ `Top/A` que lo alimenta
    y los puertos declarados de MPI y MPO (V02c: por omision uno de imagen cada uno)."""

    def __init__(self, hijos, cables, entrada=((0, "IMAGE"),), salida=((0, "IMAGE"),)):
        self._hijos = hijos
        self.cables = cables
        self.nodos = {hijos[0]: _Nodo("MULTIPORT_IN", hijos[0]), hijos[1]: _Nodo("COMPOSITE", hijos[1]), hijos[2]: _Nodo("MULTIPORT_OUT", hijos[2]),
                      "Top/A": _Nodo("READ", "Top/A"), "Top/D": _Nodo("READ", "Top/D")}
        self.puertos = {hijos[0]: list(entrada), hijos[2]: list(salida)}

    def hijos(self, grupo):
        return list(self._hijos)

    def puertos_declarados(self, ruta):
        return list(self.puertos.get(ruta, []))

DATOS = json.loads((Path(__file__).resolve().parent / "datos" / "v02b" / "casos_V02b.json").read_text(encoding="utf-8"))
CONTROL = [1269, 323, 1732, 670]


def topologia_de(caso: dict) -> dict:
    """Topologia de `spec_de_topologia` desde los cables de un caso: un cable al puerto 0 de un READ es su `padre_puerto0`; `RAIZ` va a la salida."""
    t = caso["topologia"]
    padre = {d: o for o, po, d, pd in t["cables_de_salida_puerto_a_entrada_puerto"] if t["nodos"].get(d) == "READ" and pd == 0}
    nodos = {}
    for nombre, tipo in t["nodos"].items():
        if tipo == "READ":
            nodos[nombre] = {"tipo": "READ", "dibujo": "rectangulo", "padre_puerto0": padre.get(nombre)}
        elif tipo == "PEG":
            nodos[nombre] = {"tipo": "PEG", "atributos": (t.get("atributos_de_peg_en_campos") or {}).get(nombre, {})}
        else:
            nodos[nombre] = {"tipo": "COMPOSITE", "atributos": dict((t.get("atributos_de_peg_en_campos") or {}).get(nombre, {}))}
    enlaces = [list(c) for c in t["cables_de_salida_puerto_a_entrada_puerto"] if not (t["nodos"].get(c[2]) == "READ" and c[3] == 0)]
    enlaces.append(["RAIZ", 0, "SALIDA", 0])
    return {"nodos": nodos, "enlaces": enlaces, "grupos": [{"nombre": g, "nodos": m} for g, m in t["grupos"].items()]}


def apagados_de(caso: dict) -> list[str]:
    """Nombres de nodo apagados con efecto: `setEnable` sobre un grupo que aun no existe no hace nada (V02b 2)."""
    grupos = set(caso["topologia"]["grupos"])
    return [a["nodo"].split("/")[-1] for a in caso["apagado"] if not (a["nodo"] in grupos and "ANTES" in a["como"])]


def contraste(obtenidas: list, esperadas: list, tol: float = TOL) -> float | None:
    """Error maximo por borde entre dos listas de cajas emparejadas por orden (las repetidas se unen); `None` si no coinciden en numero."""
    def unicas(cs):
        out = []
        for c in sorted(cs):
            if not out or max(abs(a - b) for a, b in zip(c, out[-1])) > tol:
                out.append(c)
        return out
    a, b = unicas([[round(v, 3) for v in c] for c in obtenidas]), unicas([list(c) for c in esperadas])
    if len(a) != len(b):
        return None
    return max([abs(x - y) for c, d in zip(a, b) for x, y in zip(c, d)] or [0.0])


class TestCasosMedidos(Base):
    def test_hay_59_casos_y_4_con_apply(self):
        self.assertEqual((len(DATOS["casos"]), len(DATOS["casos_con_apply_peg"])), (59, 4))
        self.assertEqual(sum(len(c["filas"]) for c in DATOS["casos_con_apply_peg"]), 24)

    def hornea_caso(self, c: dict):
        type(self).n += 1
        spec = apagar(spec_de_topologia(topologia_de(c), [1, 0, 0, 0, 0], [0, 0, 1, 0, 0]), set(apagados_de(c)))
        return hornea(self.raiz / f"v{self.n}", spec)

    def test_cada_caso_de_grupos_y_nodos_da_las_cajas_de_harmony(self):
        peor, con_cajas, vacios = 0.0, 0, 0
        for c in DATOS["casos"]:
            with self.subTest(caso=c["id"]):
                h = self.hornea_caso(c)
                mias = cajas(h.scene_ir, self.t0)
                err = contraste(mias, c["cajas_px"])
                self.assertIsNotNone(err, (c["id"], c["descripcion"], mias, c["cajas_px"]))
                self.assertLessEqual(err, TOL, (c["id"], mias, c["cajas_px"]))
                peor = max(peor, err)
                con_cajas += 1
                vacios += c["contenido_emitido"] == []
        self.assertEqual((con_cajas, vacios), (59, 29))
        print(f"\nV02b: {con_cajas} casos ({vacios} sin contenido emitido), error maximo contra la caja de Harmony {peor:.3f} px", file=sys.stderr)

    def test_el_control_aparece_siempre(self):
        for c in DATOS["casos"]:
            with self.subTest(caso=c["id"]):
                self.assertIn(CONTROL, c["cajas_px"])
                self.assertIsNotNone(contraste(cajas(self.hornea_caso(c).scene_ir, self.t0), c["cajas_px"]))

    def test_las_filas_con_apply_peg(self):
        """Los cuatro casos de la red PEG_A -> READ_1 -> grupo A -> READ_2 -> grupo B -> Apply (PEG_B en el puerto 2) con A y B apagados de las cuatro formas."""
        nombre = {"grupo A": "GRUPO_1", "grupo B": "GRUPO_2", "READ_1": "READ_1"}
        filas, peor = 0, 0.0
        for c in DATOS["casos_con_apply_peg"]:
            apagados = {nombre[a["nodo"]] for a in c["apagado"]}
            for f in c["filas"]:
                with self.subTest(caso=c["id"], fila=f["caso"]):
                    type(self).n += 1
                    spec = apagar(spec_de_topologia(topo_cadena(grupos=True), _lista_a(f["A"]), _lista_b(f["B"])), apagados)
                    mias = cajas(hornea(self.raiz / f"a{self.n}", spec).scene_ir, self.t0)
                    esperadas = [] if f["caja_px"] is None else [f["caja_px"]]
                    err = contraste(mias, esperadas)
                    self.assertIsNotNone(err, (c["id"], f["caso"], mias, esperadas))
                    self.assertLessEqual(err, TOL, (c["id"], f["caso"], mias, esperadas))
                    peor = max(peor, err)
                filas += 1
        self.assertEqual(filas, 24)
        print(f"\nV02b con Apply-Peg: {filas} filas, error maximo contra la caja de Harmony {peor:.3f} px", file=sys.stderr)


class TestRegla(Base):
    """La regla y sus limites sin medir, sobre el grafo (sin dibujar)."""

    def escena(self, caso_id: str, apagados=None):
        c = next(c for c in DATOS["casos"] if c["id"] == caso_id)
        type(self).n += 1
        spec = apagar(spec_de_topologia(topologia_de(c), [1, 0, 0, 0, 0], [0, 0, 1, 0, 0]), set(apagados_de(c) if apagados is None else apagados))
        return abrir(str(U.escribir_escena(self.raiz / f"r{self.n}", spec)))

    def test_las_cadenas_puras_son_transparentes_y_su_puerto_de_entrada_es_el_unico(self):
        for caso, grupo in (("s3d_g2off", "Top/G2"), ("s_g2off", "Top/G2"), ("s3_g2off", "Top/G2"), ("s4_g2off", "Top/G2"), ("c1_g2off", "Top/G2"), ("c9b_g2off", "Top/G2")):
            with self.subTest(caso=caso):
                self.assertEqual(GR.analizar(self.escena(caso), grupo), (0, None))

    def test_las_casi_cadenas_no_lo_son_y_no_avisan(self):
        for caso, grupo in (("pa_off", "Top/G"), ("q1_off", "Top/G"), ("s3b_g2off", "Top/G2"), ("m1_g2off", "Top/G2"), ("m4_g2off", "Top/G2"), ("m5_g2off", "Top/G2"),
                            ("k1_g2off", "Top/G2"), ("k2_g2off", "Top/G2"), ("k4_g2off", "Top/G2"), ("b_post", "Top/G"), ("i_in", "Top/G")):
            with self.subTest(caso=caso):
                self.assertEqual(GR.analizar(self.escena(caso), grupo), (None, None))

    def test_el_grupo_apagado_mas_externo_manda_y_la_bandera_propia_no_cuenta(self):
        e = self.escena("s_g2_r1off")
        self.assertEqual(GR.grupo_apagado_de(e, "Top/G2/R2"), "Top/G2")
        self.assertIsNone(GR.grupo_apagado_de(e, "Top/G1/R1"))        # R1 esta apagado el mismo, pero su grupo no
        self.assertIsNone(GR.grupo_apagado_de(e, "Top/RC"))

    def test_un_composite_apagado_dentro_de_una_cadena_no_avisa_ni_cambia_nada(self):
        self.assertEqual(GR.analizar(self.escena("c1_g2off", ["C2a", "C2b"]), "Top/G2"), (0, None))

    def test_una_cadena_con_un_nodo_sin_medir_avisa_y_emite_vacio(self):
        """Un CUTTER, un nodo de efecto o un grupo anidado en la cadena no estan medidos: se deja como V02 y se avisa."""
        c = next(c for c in DATOS["casos"] if c["id"] == "s3d_g2off")
        topo = topologia_de(c)
        topo["nodos"]["C2"] = {"tipo": "CUTTER"}
        type(self).n += 1
        spec = apagar(spec_de_topologia(topo, [1, 0, 0, 0, 0], [0, 0, 1, 0, 0]), {"G2"})
        e = abrir(str(U.escribir_escena(self.raiz / f"x{self.n}", spec)))
        puerto, aviso = GR.analizar(e, "Top/G2")
        self.assertIsNone(puerto)
        self.assertIn("V02b", aviso)
        self.assertIn("CUTTER", aviso)
        h = hornea(self.raiz / f"y{self.n}", spec)
        self.assertEqual(len(cajas(h.scene_ir, self.t0)), 1)          # solo el control: el grupo apagado emite vacio
        self.assertTrue(any(a.startswith("V02b") and "CUTTER" in a for a in h.avisos), h.avisos)

    def test_una_cadena_por_un_puerto_distinto_del_0_avisa(self):
        c = next(c for c in DATOS["casos"] if c["id"] == "s3d_g2off")
        topo = topologia_de(c)
        topo["enlaces"] = [[o, po, d, 1 if (o, d) == ("R1", "C2") else pd] for o, po, d, pd in topo["enlaces"]]
        type(self).n += 1
        e = abrir(str(U.escribir_escena(self.raiz / f"z{self.n}", apagar(spec_de_topologia(topo, [1, 0, 0, 0, 0], [0, 0, 1, 0, 0]), {"G2"}))))
        puerto, aviso = GR.analizar(e, "Top/G2")
        self.assertIsNone(puerto)
        self.assertIn("puerto distinto del 0", aviso)

    def test_una_salida_del_grupo_que_llega_a_dos_consumidores_no_es_la_cadena_medida(self):
        """La entrega define la cadena pura con UN cable de salida: con dos no esta medido y el grupo se queda como V02 (sin aviso: la forma no es la medida)."""
        e = _EscenaFalsa(["Top/G/MPI", "Top/G/N", "Top/G/MPO"], [Cable("Top/G", "Top/G/MPI", 0, "Top/G/N", 0), Cable("Top/G", "Top/G/N", 0, "Top/G/MPO", 0),
                                                                 Cable("Top", "Top/A", 0, "Top/G", 0), Cable("Top", "Top/G", 0, "Top/B", 0)])
        self.assertEqual(GR.analizar(e, "Top/G"), (0, None))                  # la forma de referencia: un cable entra y uno sale
        e.cables.append(Cable("Top", "Top/G", 0, "Top/C", 0))                  # el mismo puerto de salida a un segundo consumidor
        self.assertEqual(GR.analizar(e, "Top/G"), (None, None))
        e.cables.pop()
        e.cables.append(Cable("Top", "Top/D", 0, "Top/G", 1))                  # una segunda entrada
        self.assertEqual(GR.analizar(e, "Top/G"), (None, None))

    def test_rightmost_dentro_de_un_grupo_apagado_se_lee_como_leftmost_y_avisa(self):
        """`h_g2off`: el unico caso medido; no esta explicado, y lo declara el aviso."""
        c = next(c for c in DATOS["casos"] if c["id"] == "h_g2off")
        type(self).n += 1
        spec = apagar(spec_de_topologia(topologia_de(c), [1, 0, 0, 0, 0], [0, 0, 1, 0, 0]), {"G2"})
        h = hornea(self.raiz / f"w{self.n}", spec)
        self.assertTrue(any(a.startswith("V02b") and "RIGHTMOST" in a for a in h.avisos), h.avisos)
        type(self).n += 1
        h = hornea(self.raiz / f"w{self.n}", apagar(spec_de_topologia(topologia_de(c), [1, 0, 0, 0, 0], [0, 0, 1, 0, 0]), set()))
        self.assertFalse(any(a.startswith("V02b") for a in h.avisos), h.avisos)

    def test_los_apagados_de_dentro_no_cuentan_en_una_cadena_pura(self):
        """`s_g2off` con todos los nodos de G2 tambien apagados: la imagen sale igual (V02b 4)."""
        c = next(c for c in DATOS["casos"] if c["id"] == "s_g2off")
        type(self).n += 1
        spec = apagar(spec_de_topologia(topologia_de(c), [1, 0, 0, 0, 0], [0, 0, 1, 0, 0]), {"G2", "R2", "C2"})
        mias = cajas(hornea(self.raiz / f"v{self.n}", spec).scene_ir, self.t0)
        self.assertIsNotNone(contraste(mias, c["cajas_px"]), (mias, c["cajas_px"]))


if __name__ == "__main__":
    unittest.main()
