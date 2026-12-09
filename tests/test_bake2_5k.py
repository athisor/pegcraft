"""Horneador v2, Paso 5k: V02c, un grupo apagado es transparente solo si su INTERFAZ es de un puerto de entrada y uno de salida del tipo de la senal (enmienda a V02b).

Fixtures sinteticos: 15 casos abstractos (`tests/datos/v02c/casos_V02c.json`) con la interfaz declarada del grupo B (los puertos de su `MULTIPORT_IN` y de su
`MULTIPORT_OUT`, con su tipo), lo que se apaga y lo que emite B. Los de escala S se hornean sobre la red de `s_g2off` (V02b) con B = `G2` y se comparan con las cajas
medidas; los de escala R (un grupo copiado de otro, imagen a pantalla completa) se comprueban sobre el mismo grafo: B apagado es transparente si y solo si emite imagen.

    python -m unittest discover -s tests -p "test_bake2_5k.py"
"""
import json
import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import bake2_util as U  # noqa: E402

from test_bake2_5d import hornea  # noqa: E402
from test_bake2_5e import spec_de_topologia  # noqa: E402
from test_bake2_5g import apagar  # noqa: E402
from test_bake2_5i import DATOS as DATOS_V02B, _EscenaFalsa, cajas, contraste, topologia_de, Base  # noqa: E402

from pegcraft.bake2 import grupos as GR  # noqa: E402
from sightread.lector import abrir  # noqa: E402
from sightread.lector.modelo import Cable  # noqa: E402

DATOS = json.loads((Path(__file__).resolve().parent / "datos" / "v02c" / "casos_V02c.json").read_text(encoding="utf-8"))
ESPERADO = [814, 431, 1046, 605]            # caja de A (y de lo que B deja pasar) en la red S
A_B = [1, 0, 0, 0, 0], [0, 0, 1, 0, 0]


def red_s(caso: dict) -> dict:
    """Topologia de `s_g2off` (READ(PEG escala .5) -> G1{R1, C1} -> G2{R2, C2} -> raiz, control a la derecha), con las variantes de los dos casos `S_fan_*`."""
    base = next(c for c in DATOS_V02B["casos"] if c["id"] == "s_g2off")
    t = topologia_de(base)
    if caso["id"].startswith("S_fan"):
        t["nodos"]["CX"] = {"tipo": "COMPOSITE", "atributos": {}}          # un segundo consumidor de la salida de A, sin salida propia
        t["enlaces"].append(["C1", 0, "CX", 0])
    if caso["id"] == "S_fan_sin_composite_interno_NO_separa":
        del t["nodos"]["C2"]                                              # B = un solo READ con entrada
        t["grupos"] = [{**g, "nodos": [m for m in g["nodos"] if m != "C2"]} for g in t["grupos"]]
        t["enlaces"] = [[o, po, d, pd] for o, po, d, pd in t["enlaces"] if "C2" not in (o, d)] + [["R2", 0, "RAIZ", 0]]
    return t


def con_interfaz(spec: dict, caso: dict) -> dict:
    """Pone en `Top/G2` los puertos declarados que dice el caso (`[[idx, tipo], ...]` para su MPI y su MPO)."""
    g = next(n for n in spec["nodos"] if n.get("nombre") == "G2")
    for n in g["nodos"]:
        if n["tipo"] == "MULTIPORT_IN":
            n["puertos"] = [{"tipo": t, "idx": int(i)} for i, t in caso["interfaz"]["in"]]
        elif n["tipo"] == "MULTIPORT_OUT":
            n["puertos"] = [{"tipo": t, "idx": int(i)} for i, t in caso["interfaz"]["out"]]
    return spec


def apagados(caso: dict) -> set:
    return {{"B": "G2", "READ de B": "R2"}[a] for a in caso["apagado"]}


class TestCasosMedidos(Base):
    def spec(self, caso: dict) -> dict:
        return apagar(con_interfaz(spec_de_topologia(red_s(caso), *A_B), caso), apagados(caso))

    def test_hay_15_casos_y_3_los_separan(self):
        self.assertEqual((len(DATOS["casos"]), sum(c.get("separa", False) for c in DATOS["casos"])), (15, 3))

    def test_los_casos_de_escala_s_dan_las_cajas_de_harmony(self):
        peor, n = 0.0, 0
        for c in DATOS["casos"]:
            if c["escala"] != "S":
                continue
            with self.subTest(caso=c["id"]):
                type(self).n += 1
                h = hornea(self.raiz / f"k{self.n}", self.spec(c))
                mias = cajas(h.scene_ir, self.t0)
                err = contraste(mias, c["cajas_px"])
                self.assertIsNotNone(err, (c["id"], mias, c["cajas_px"]))
                self.assertLessEqual(err, 1.5, (c["id"], mias, c["cajas_px"]))
                self.assertFalse([a for a in h.avisos if a.startswith("V02c")], h.avisos)       # lo medido no avisa
                peor = max(peor, err)
                n += 1
        self.assertEqual(n, 8)
        print(f"\nV02c: {n} casos de escala S, error maximo contra la caja de Harmony {peor:.3f} px", file=sys.stderr)

    def test_los_casos_de_escala_r_son_transparentes_si_y_solo_si_emiten(self):
        """En los R, B apagado deja pasar la imagen de A solo con la interfaz de un puerto de imagen; con B encendido la regla no interviene."""
        n = 0
        for c in DATOS["casos"]:
            if c["escala"] != "R" or "B" not in c["apagado"]:
                continue
            with self.subTest(caso=c["id"]):
                type(self).n += 1
                e = abrir(str(U.escribir_escena(self.raiz / f"kr{self.n}", self.spec(c))))
                puerto, aviso = GR.analizar(e, "Top/G2")
                self.assertEqual(puerto is not None, c["emite_B"] != "vacio", (c["id"], puerto, aviso))
                self.assertIsNone(aviso)
                n += 1
        self.assertEqual(n, 5)

    def test_los_casos_que_separan_cambian_de_resultado_respecto_de_v02b(self):
        """V02b daba por transparente la red S con cualquier interfaz (los puertos por omision del generador eran PEG de un solo puerto); V02c separa tres."""
        sep = [c for c in DATOS["casos"] if c.get("separa")]
        self.assertEqual({c["id"] for c in sep}, {"R_e3_un_puerto_IMAGE_TRANSPARENTE", "S_t1_puerto_de_entrada_extra_IMAGE", "S_t2_puerto_de_entrada_PEG_con_cable_de_imagen"})
        for c in sep:
            with self.subTest(caso=c["id"]):
                type(self).n += 1
                e = abrir(str(U.escribir_escena(self.raiz / f"ks{self.n}", self.spec(c))))
                puerto, _ = GR.analizar(e, "Top/G2")
                self.assertEqual(puerto is not None, c["id"].startswith("R_e3"))


class TestReglaV02c(unittest.TestCase):
    """La condicion de interfaz sobre un grafo falso (sin dibujar), incluidos sus limites sin medir."""

    def cables(self):
        return [Cable("Top/G", "Top/G/MPI", 0, "Top/G/N", 0), Cable("Top/G", "Top/G/N", 0, "Top/G/MPO", 0),
                Cable("Top", "Top/A", 0, "Top/G", 0), Cable("Top", "Top/G", 0, "Top/B", 0)]

    def analiza(self, entrada=((0, "IMAGE"),), salida=((0, "IMAGE"),), origen="READ"):
        e = _EscenaFalsa(["Top/G/MPI", "Top/G/N", "Top/G/MPO"], self.cables(), entrada, salida)
        e.nodos["Top/A"].tipo = origen
        return GR.analizar(e, "Top/G")

    def test_un_puerto_de_imagen_en_cada_lado_es_transparente(self):
        self.assertEqual(self.analiza(), (0, None))

    def test_un_puerto_de_mas_en_la_entrada_o_en_la_salida_vacia_el_grupo(self):
        self.assertEqual(self.analiza(entrada=((0, "IMAGE"), (1, "IMAGE"))), (None, None))
        self.assertEqual(self.analiza(entrada=((0, "IMAGE"), (1, "PEG"))), (None, None))
        self.assertEqual(self.analiza(salida=((0, "IMAGE"), (1, "IMAGE"))), (None, None))

    def test_el_tipo_del_puerto_de_entrada_tiene_que_ser_el_de_la_senal(self):
        self.assertEqual(self.analiza(entrada=((0, "PEG"),)), (None, None))                                  # una imagen a un puerto PEG
        self.assertEqual(self.analiza(entrada=((0, "PEG"),), salida=((0, "PEG"),)), (None, None))           # idem, con la salida tambien PEG
        self.assertEqual(self.analiza(entrada=((0, "PEG"),), salida=((0, "PEG"),), origen="PEG"), (0, None))   # una cadena de PEG con puertos PEG sigue transparente
        self.assertEqual(self.analiza(origen="PEG"), (None, None))                                           # un PEG a un puerto de imagen

    def test_el_tipo_del_puerto_de_salida_tiene_que_ser_el_de_la_entrada(self):
        self.assertEqual(self.analiza(salida=((0, "PEG"),)), (None, None))

    def test_sin_puertos_declarados_se_deja_como_v02_y_avisa(self):
        puerto, aviso = self.analiza(entrada=())
        self.assertIsNone(puerto)
        self.assertIn("V02c", aviso)

    def test_una_senal_de_un_nodo_no_medido_avisa(self):
        puerto, aviso = self.analiza(origen="CUTTER")
        self.assertIsNone(puerto)
        self.assertIn("V02c", aviso)
        self.assertIn("no medido", aviso)

    def test_un_cable_en_un_puerto_distinto_del_declarado_avisa(self):
        puerto, aviso = self.analiza(entrada=((1, "IMAGE"),))
        self.assertIsNone(puerto)
        self.assertIn("V02c", aviso)


if __name__ == "__main__":
    unittest.main()
