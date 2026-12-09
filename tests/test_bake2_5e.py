"""Horneador v2, Paso 5e: PA02b, de donde sale la cadena A del Apply-Peg-Transformation.

Fixtures sinteticos: 31 topologias abstractas (`tests/datos/pa02b/casos_PA02b.json`: nodos, enlaces y grupos) con varias filas de parametros de A (el PEG del
READ que dibuja) y de B (el PEG del puerto 2 del Apply). Cada fila trae la caja que dio Harmony y el centro y el ancho que predice la regla; el horneador
tiene que dar el mismo centro y ancho con un error de caja <= 1,5 px.

    python -m unittest discover -s tests -p "test_bake2_5e.py"
"""
import json
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parent))
import bake2_util as U  # noqa: E402

from test_bake2_5d import PA02, _peg, aplicar, hornea, mapa_de, spec_pa02, transformacion_de_grupo  # noqa: E402

import importlib  # noqa: E402

H = importlib.import_module("pegcraft.bake2.hornear")        # `pegcraft.bake2.hornear` a secas es la funcion que reexporta el paquete

DATOS = json.loads((Path(__file__).resolve().parent / "datos" / "pa02b" / "casos_PA02b.json").read_text(encoding="utf-8"))
TOL = 1.5                                      # PA02b: error de caja <= 1,5 px por fila
REF = PA02["referencia"]                       # rectangulo de 463 x 347 px con centro (900,5; 496,5) bajo la cadena identidad
CAMPOS_COMP = {"COMPOSITE_MODE": "compositeMode", "OUTPUT_Z": "outputZ", "OUTPUT_Z_INPUT_PORT": "outputZInputPort"}
PEG_X = {"position.x": "1", "position.y": "0", "scale.x": "0.5", "scale.y": "0.5", "position.z": "2"}       # los PEG fijos de las topologias m*
PEG_Y = {"position.x": "-1", "position.y": "1", "scale.x": "0.25", "scale.y": "0.25", "position.z": "1"}


def _topologia_m34(puerto_a: int, puerto_x: int) -> dict:
    """m3 y m4 vienen descritas con un texto: dos READ (PEG_A y PEG_X) directo a un composite y este al Apply; m4 invierte los puertos."""
    return {"nodos": {"PEG_A": {"tipo": "PEG"}, "PEG_B": {"tipo": "PEG"}, "PEG_X": {"tipo": "PEG", "atributos": PEG_X}, "APPLY": {"tipo": "PEG_APPLY3_V2"},
                      "COMP_1": {"tipo": "COMPOSITE", "atributos": {}},
                      "READ_1": {"tipo": "READ", "dibujo": "rectangulo", "padre_puerto0": "PEG_A"},
                      "READ_1b": {"tipo": "READ", "dibujo": "rectangulo", "padre_puerto0": "PEG_X"}},
            "enlaces": [["READ_1", 0, "COMP_1", puerto_a], ["READ_1b", 0, "COMP_1", puerto_x], ["COMP_1", 0, "APPLY", 0], ["PEG_B", 0, "APPLY", 2], ["APPLY", 0, "SALIDA", 0]],
            "grupos": []}


def _lista_a(a):
    return a if isinstance(a, list) else [a["escala"], a["z"], a["pos"][0], a["pos"][1], a["giro"]]


def _lista_b(b):
    return b if isinstance(b, list) else [b["pos"][0], b["pos"][1], b["escala"], b["giro"], b["z"]]


def _peg_de(nombre, atributos, a=None, b=None):
    if nombre == "PEG_A":
        return _peg(nombre, x=a[2], y=a[3], z=a[1], s=a[0], giro=a[4])
    if nombre == "PEG_B":
        return _peg(nombre, x=b[0], y=b[1], z=b[4], s=b[2], giro=b[3])
    at = atributos or {}
    return _peg(nombre, x=float(at.get("position.x", 0)), y=float(at.get("position.y", 0)), z=float(at.get("position.z", 0)), s=float(at.get("scale.x", 1)))


def _puertos(lista: list, nodos: dict) -> list:
    """V02c: un puerto declarado por cada cable que cruza el grupo (`lista` = [(nodo interior, puerto)]); de tipo PEG si el nodo interior es un PEG y de tipo IMAGE si
    no. Es lo que declara Harmony para una cadena de imagen o de PEG; un nodo ausente de `nodos` (la `RAIZ`) cuenta como imagen."""
    return [{"tipo": "PEG" if nodos.get(n, {}).get("tipo") == "PEG" else "IMAGE", "idx": k} for k, (n, _) in enumerate(lista)]


def spec_de_topologia(topo: dict, a: list, b: list) -> dict:
    """`spec` del generador sintetico para una topologia del archivo de casos. Los enlaces son `[origen, puerto, destino, puerto]`; el `padre_puerto0` de un READ es
    un enlace mas hacia su puerto 0. Cada grupo lleva un `MULTIPORT_IN` y un `MULTIPORT_OUT` con un puerto por cada cable que lo cruza."""
    nodos, enlaces = {}, [tuple(e) for e in topo["enlaces"]]
    for nombre, n in topo["nodos"].items():
        if n["tipo"] == "READ":
            col = "Col_Vacia" if n["dibujo"].startswith("ninguno") else "Col_Dibujo"
            nodos[nombre] = {"tipo": "READ", "nombre": nombre, "attrs": {"drawing/element": {"col": col}, "alignmentRule": {"val": "CENTER_FILL"}}}
            if n.get("padre_puerto0") is not None:               # V02b: un READ puede no tener nada en su puerto 0
                enlaces.append((n["padre_puerto0"], 0, nombre, 0))
        elif n["tipo"] == "PEG":
            nodos[nombre] = _peg_de(nombre, n.get("atributos"), a, b)
        elif n["tipo"] == "COMPOSITE":
            nodos[nombre] = {"tipo": "COMPOSITE", "nombre": nombre, "attrs": {CAMPOS_COMP[k]: v for k, v in n.get("atributos", {}).items()}}
        else:
            nodos[nombre] = {"tipo": n["tipo"], "nombre": nombre, "apagado": False}
    nodos["SALIDA"] = {"tipo": "WRITE", "nombre": "SALIDA"}
    grupo_de = {m: g["nombre"] for g in topo["grupos"] for m in g["nodos"]}
    entradas = {g["nombre"]: [] for g in topo["grupos"]}       # grupo -> [(destino interior, puerto)] por puerto de entrada
    salidas = {g["nombre"]: [] for g in topo["grupos"]}        # grupo -> [(origen interior, puerto)] por puerto de salida
    arriba, dentro = [], {g: [] for g in entradas}             # enlaces del nivel superior; enlaces dentro de cada grupo
    for o, po, d, pd in enlaces:
        go, gd = grupo_de.get(o), grupo_de.get(d)
        if go is not None and go == gd:
            dentro[go].append({"origen": o, "destino": d, "puerto_origen": po, "puerto_destino": pd, "explicito": True})
            continue
        if go is not None:
            dentro[go].append({"origen": o, "destino": "MPO", "puerto_origen": po, "puerto_destino": len(salidas[go]), "explicito": True})
            salidas[go].append((o, po))
            o, po = go, len(salidas[go]) - 1
        if gd is not None:
            dentro[gd].append({"origen": "MPI", "destino": d, "puerto_origen": len(entradas[gd]), "puerto_destino": pd, "explicito": True})
            entradas[gd].append((d, pd))
            d, pd = gd, len(entradas[gd]) - 1
        arriba.append({"origen": o, "destino": d, "puerto_origen": po, "puerto_destino": pd, "explicito": True})
    raiz = [n for nombre, n in nodos.items() if nombre not in grupo_de]
    for g in topo["grupos"]:
        interior = [nodos[m] for m in g["nodos"]] + [{"tipo": "MULTIPORT_IN", "nombre": "MPI", "puertos": _puertos(entradas[g["nombre"]], nodos)},
                                                     {"tipo": "MULTIPORT_OUT", "nombre": "MPO", "puertos": _puertos(salidas[g["nombre"]], nodos)}]
        raiz.append({"tipo": "GROUP", "nombre": g["nombre"], "nodos": interior, "enlaces": dentro[g["nombre"]]})
    return {"nombre": "pa02b", "fotogramas": 1, "evaluar": [1],
            "elementos": [{"id": 2, "nombre": "Dibujo_A", "carpeta": "Dibujo_A", "dibujos": ["1"]}],
            "columnas": [{"nombre": "Col_Dibujo", "tipo": 0, "elemento": 2, "secuencias": [{"cuadros": "1-999", "dibujo": "1"}]},
                         {"nombre": "Col_Vacia", "tipo": 0, "elemento": 2, "secuencias": []}],
            "nodos": raiz, "enlaces": arriba}


def transformaciones(ir) -> list:
    """Transformacion de cada grupo con imagen del `scene_ir` (uno por READ dibujado)."""
    out = []

    def rec(lista):
        for n in lista:
            if n["type"] == "group":
                if "transform" in n:
                    out.append(n["transform"])
                rec(n.get("children", []))
    rec(ir["layers"])
    return out


def cajas(ir, t0) -> list:
    """Caja `[x0, y0, x1, y1]` en px del lienzo (y hacia abajo) de cada imagen del `scene_ir`, mapeando el rectangulo de referencia."""
    out = []
    for t in transformaciones(ir):
        m = mapa_de(t, t0)
        ps = [aplicar(m, (REF["centro"][0] + sx * REF["ancho"] / 2, REF["centro"][1] + sy * REF["alto"] / 2)) for sx in (-1, 1) for sy in (-1, 1)]
        out.append([min(p[0] for p in ps), min(p[1] for p in ps), max(p[0] for p in ps), max(p[1] for p in ps)])
    return out


def union(cs) -> list:
    return [min(c[0] for c in cs), min(c[1] for c in cs), max(c[2] for c in cs), max(c[3] for c in cs)]


def centro_ancho(c):
    return ((c[0] + c[2]) / 2, (c[1] + c[3]) / 2), c[2] - c[0]


@unittest.skipUnless(U.HAY_EXE, "falta el binario de dibujo")
class Base(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls._t = tempfile.TemporaryDirectory()
        cls.raiz = Path(cls._t.name)
        cls.n = 0
        cls.t0 = transformacion_de_grupo(hornea(cls.raiz / "ref", spec_pa02(PA02["casos"][0]["A"], None)).scene_ir)

    @classmethod
    def tearDownClass(cls):
        cls._t.cleanup()

    def hornea_topologia(self, topo, a, b):
        type(self).n += 1
        return hornea(self.raiz / f"c{self.n}", spec_de_topologia(topo, _lista_a(a), _lista_b(b)))


class TestCasosMedidos(Base):
    """Los 31 casos de la entrega: centro y ancho (o la caja unida, o nada) contra lo que midio Harmony."""

    def filas(self):
        for c in DATOS["casos"]:
            topo = c["topologia"] if isinstance(c["topologia"], dict) else _topologia_m34(*((0, 1) if c["id"] == "m3" else (1, 0)))
            for f in c["filas"]:
                yield c, topo, f

    def test_hay_181_filas_de_31_topologias(self):
        self.assertEqual(len(DATOS["casos"]), 31)
        self.assertEqual(sum(len(c["filas"]) for c in DATOS["casos"]), 181)
        self.assertTrue(all(_lista_a(f["A"])[4] == 0 and _lista_b(f["B"])[3] == 0 for _, _, f in self.filas()), "las filas con giro se omiten (no comparables)")

    def test_cada_fila_con_prediccion_da_el_mismo_centro_y_ancho(self):
        """Filas con `pred_centro` y `pred_ancho`: error de caja <= 1,5 px (t0..t9, t4_equiv, m1, m2, m5..m9c)."""
        vistas, peor = 0, 0.0
        for c, topo, f in self.filas():
            if f.get("pred_centro") is None:
                continue
            with self.subTest(caso=c["id"], fila=f["caso"]):
                cs = cajas(self.hornea_topologia(topo, f["A"], f["B"]).scene_ir, self.t0)
                self.assertEqual(len(cs), 1, (c["id"], cs))
                (cx, cy), ancho = centro_ancho(cs[0])
                err = max(abs(cx - f["pred_centro"][0]), abs(cy - f["pred_centro"][1]), abs(ancho - f["pred_ancho"]))
                peor = max(peor, err)
                self.assertLessEqual(err, TOL, (c["id"], f["caso"], (cx, cy, ancho), f["pred_centro"], f["pred_ancho"]))
            vistas += 1
        self.assertEqual(vistas, 163)
        print(f"\nPA02b: {vistas} filas con prediccion, error maximo {peor:.3f} px", file=sys.stderr)

    def test_la_caja_medida_en_harmony_tambien_coincide(self):
        """Mismo cotejo contra la caja entera que dio Harmony (enteros): una caja con error <= 1,5 px en cada borde."""
        vistas, peor = 0, 0.0
        for c, topo, f in self.filas():
            if f.get("pred_centro") is None:
                continue
            with self.subTest(caso=c["id"], fila=f["caso"]):
                caja = cajas(self.hornea_topologia(topo, f["A"], f["B"]).scene_ir, self.t0)[0]
                peor = max(peor, *(abs(mio - harmony) for mio, harmony in zip(caja, f["caja_harmony"])))
                for mio, harmony in zip(caja, f["caja_harmony"]):
                    self.assertAlmostEqual(mio, harmony, delta=TOL)
            vistas += 1
        self.assertEqual(vistas, 163)
        print(f"\nPA02b: {vistas} cajas contra Harmony, diferencia maxima en un borde {peor:.3f} px", file=sys.stderr)

    def test_composite_con_varios_read_directo_al_apply_cada_uno_conserva_su_cadena(self):
        """m3 y m4: la caja es la union de las dos cajas predichas, sin importar el orden de los puertos."""
        vistas = 0
        for c in DATOS["casos"]:
            if c["id"] not in ("m3", "m4"):
                continue
            topo = _topologia_m34(*((0, 1) if c["id"] == "m3" else (1, 0)))
            for f in c["filas"]:
                with self.subTest(caso=c["id"], fila=f["caso"]):
                    cs = cajas(self.hornea_topologia(topo, f["A"], f["B"]).scene_ir, self.t0)
                    self.assertEqual(len(cs), 2, cs)
                    esperada = c["union_predicha"][f"pb_{c['id']}:{f['caso']}"]["union_predicha"]
                    for mio, previsto in zip(union(cs), esperada):
                        self.assertAlmostEqual(mio, previsto, delta=TOL)
                vistas += 1
        self.assertEqual(vistas, 12)

    def test_un_read_con_columna_sin_exposicion_no_dibuja_nada(self):
        """t6m: el READ con imagen de entrada dibuja SU dibujo, no el de arriba: sin exposicion, la imagen sale vacia aunque aguas arriba haya un dibujo."""
        c = next(c for c in DATOS["casos"] if c["id"] == "t6m")
        for f in c["filas"]:
            with self.subTest(fila=f["caso"]):
                self.assertEqual(f["caja_harmony"], None)
                self.assertEqual(transformaciones(self.hornea_topologia(c["topologia"], f["A"], f["B"]).scene_ir), [])


class TestCadenaHeredada(Base):
    """El mecanismo (`_Contexto.heredada`): de donde sale la cadena de un READ cuyo puerto 0 no viene de un PEG."""

    def contexto(self, topo, a=(1, 0, 0, 0, 0), b=(0, 0, 1, 0, 0)):
        type(self).n += 1
        ruta = U.escribir_escena(self.raiz / f"k{self.n}", spec_de_topologia(topo, list(a), list(b)))
        avisos = []
        return H._Contexto(ruta, 1, "transparente", avisos), avisos

    def topo(self, id_):
        return json.loads(json.dumps(next(c["topologia"] for c in DATOS["casos"] if c["id"] == id_)))      # copia: algunas pruebas la modifican

    def test_hereda_a_traves_de_read_composite_y_grupos(self):
        """t3 (composite), t8 (READ -> READ), t9 (dos composites), t4 (dos grupos), t5 y t5c (un grupo): el READ_2 hereda el PEG_A, con su Z."""
        lectores = {"t3": "Top/READ_2", "t8": "Top/READ_2", "t9": "Top/READ_2", "t4": "Top/G2/READ_2", "t5": "Top/READ_2", "t5c": "Top/READ_2"}
        for id_, read in lectores.items():
            with self.subTest(caso=id_):
                cx, _ = self.contexto(self.topo(id_), a=(0.5, 3, 1, 1, 0))
                self.assertEqual(cx.heredada(read), ("Top/PEG_A",))
                self.assertEqual(cx.cadena(read)[1], 3.0)

    def test_un_read_con_su_propio_peg_no_hereda(self):
        cx, _ = self.contexto(self.topo("t0"))
        self.assertEqual(cx.pegs_arriba("Top/READ"), ("Top/PEG_A",))

    def test_solo_los_read_heredan(self):
        """Un nodo que no es READ (aqui el composite) no hereda la cadena de lo que lo alimenta."""
        cx, _ = self.contexto(self.topo("t3"))
        self.assertEqual(cx.pegs_arriba("Top/COMP_1"), ())

    def test_la_entrada_que_manda_la_dicta_output_z(self):
        """m1 con cada `OUTPUT_Z`: LEFTMOST = puerto 1 (PEG_X), RIGHTMOST = puerto 0 (PEG_A), FRONTMOST = mayor Z (PEG_X, z 2), BACKMOST = menor Z (PEG_A)."""
        esperado = {None: "PEG_X", "LEFTMOST": "PEG_X", "RIGHTMOST": "PEG_A", "FRONTMOST": "PEG_X", "BACKMOST": "PEG_A"}
        base = self.topo("m1")
        for modo, peg in esperado.items():
            topo = json.loads(json.dumps(base))
            if modo:
                topo["nodos"]["COMP_1"]["atributos"] = {"OUTPUT_Z": modo}
            with self.subTest(output_z=modo):
                cx, _ = self.contexto(topo, a=(0.5, 1, 0, 0, 0))
                self.assertEqual(cx.heredada("Top/READ_2"), ("Top/" + peg,))

    def test_portnumber_cuenta_desde_1_y_el_0_se_satura_al_primero(self):
        base = self.topo("m6")
        for k, peg in ((0, "PEG_A"), (1, "PEG_A"), (2, "PEG_X"), (3, "PEG_Y")):
            topo = json.loads(json.dumps(base))
            topo["nodos"]["COMP_1"]["atributos"] = {"OUTPUT_Z": "PORTNUMBER", "OUTPUT_Z_INPUT_PORT": str(k)}
            with self.subTest(puerto=k):
                cx, _ = self.contexto(topo, a=(0.5, 1, 0, 0, 0))
                self.assertEqual(cx.heredada("Top/READ_2"), ("Top/" + peg,))

    def test_la_entrada_elegida_gana_aunque_su_cadena_sea_la_identidad(self):
        """m5: el puerto 1 no tiene PEG util (identidad): la imagen sale sin la cadena del puerto 0."""
        cx, _ = self.contexto(self.topo("m5"), a=(0.5, 0, 0, 0, 0))
        self.assertEqual(cx.heredada("Top/READ_2"), ("Top/PEG_ID",))
        self.assertEqual(cx.cadena("Top/READ_2"), (cx.cadena("Top/READ_n")))

    def test_un_ciclo_se_corta_y_se_avisa(self):
        topo = self.topo("t8")
        topo["enlaces"] = topo["enlaces"] + [["READ_2", 0, "READ_1", 0]]
        topo["nodos"]["READ_1"]["padre_puerto0"] = "READ_2"
        cx, avisos = self.contexto(topo)
        self.assertEqual(cx.heredada("Top/READ_2"), ())
        self.assertTrue([a for a in avisos if a.startswith("PA02b: ciclo")], avisos)


if __name__ == "__main__":
    unittest.main()
