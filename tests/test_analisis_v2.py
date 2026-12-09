"""Paso 5.3 parte 2: `analizar` sobre `bake2` (`--motor v2`, el valor por omision).

Lo no soportado sale de las tablas propias de `bake2` (`constantes.TIPOS_MODELADOS`, con prueba de cobertura) y de los avisos de `bake2.hornear(...)`.
Escenas 100 % sinteticas (`bake2_util`); los casos raros se generan editando la especificacion, nunca copiando firmas de una escena real.

    python -m unittest discover -s tests -p "test_analisis_v2.py"
"""
import ast
import json
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import bake2_util as U  # noqa: E402

from pegcraft.analisis import CATEGORIAS, lote  # noqa: E402
from pegcraft.analisis import escena_v2  # noqa: E402
from pegcraft.analisis.escena import analizar_escena  # noqa: E402
from pegcraft.bake2 import constantes as K, deformadores as DF  # noqa: E402


def claves(r, categoria):
    return sorted(h["clave"] for h in r["hallazgos"] if h["categoria"] == categoria)


class TestTiposModelados(unittest.TestCase):
    """`TIPOS_MODELADOS` se construye de las tablas de `bake2` y cubre todo tipo de nodo que `bake2` consulta."""

    def test_incluye_cada_tabla_propia(self):
        for tabla in (K.TIPOS_RECORTE, K.TIPOS_ARTE, K.TIPOS_EFECTO, K.FUERA_DE_ALCANCE):
            self.assertTrue(set(tabla) <= K.TIPOS_MODELADOS, set(tabla) - K.TIPOS_MODELADOS)
        self.assertTrue(set(K.TIPOS_SALIDA) <= K.TIPOS_MODELADOS)
        for t in (DF.TIPO_OFFSET, DF.TIPO_CURVE, DF.TIPO_KINEMATIC, DF.TIPO_DC, DF.TIPO_SWITCH, DF.TIPO_MESH, K.CC01_MODULO, "READ", "COMPOSITE", "PEG", "CAMERA"):
            self.assertIn(t, K.TIPOS_MODELADOS, t)
        self.assertNotIn("NodoInventadoZZ", K.TIPOS_MODELADOS)

    def test_los_deformadores_son_los_que_bake2_consulta(self):
        self.assertEqual(K.TIPOS_DEFORMADOR, {DF.TIPO_OFFSET, DF.TIPO_CURVE, DF.TIPO_KINEMATIC, DF.TIPO_DC, DF.TIPO_SWITCH, DF.TIPO_MESH})

    def test_ningun_tipo_que_bake2_compara_falta(self):
        """Recorre el codigo de `bake2` buscando cadenas comparadas con un `tipo` (`n.tipo == "X"`, `t == "X"`, `tipo in (...)`, `tipos=(...)`) y exige que esten."""
        raiz = Path(K.__file__).resolve().parent
        encontradas: dict[str, set[str]] = {}

        def cadenas(nodo):
            for x in ast.walk(nodo):
                if isinstance(x, ast.Constant) and isinstance(x.value, str):
                    yield x.value

        def es_tipo(izq, archivo) -> bool:
            if isinstance(izq, ast.Attribute):                                             # n.tipo, h.tipo
                return izq.attr == "tipo"
            if isinstance(izq, ast.Subscript):                                             # r["tipo"]
                return isinstance(izq.slice, ast.Constant) and izq.slice.value == "tipo"
            return archivo == "apilado.py" and isinstance(izq, ast.Name) and izq.id == "t"     # `t = n.tipo` del recorrido del grafo

        for f in sorted(raiz.glob("*.py")):
            if f.name in ("degradados.py", "formas.py", "texto.py", "bitmap.py", "constantes.py", "procedencia.py"):       # tipos de paleta, de texto o de pixel, no de nodo
                continue
            arbol = ast.parse(f.read_text(encoding="utf-8"))
            for n in ast.walk(arbol):
                if isinstance(n, ast.Compare) and es_tipo(n.left, f.name):
                    for c in n.comparators:
                        for v in cadenas(c):
                            encontradas.setdefault(v, set()).add(f.name)
                elif isinstance(n, ast.keyword) and n.arg == "tipos":
                    for v in cadenas(n.value):
                        encontradas.setdefault(v, set()).add(f.name)
        self.assertTrue({"READ", "COMPOSITE", "GROUP", "CAMERA", "PEG"} <= set(encontradas), sorted(encontradas))        # el recorrido encuentra lo que debe
        faltan = {t: sorted(fs) for t, fs in encontradas.items() if t not in K.TIPOS_MODELADOS}
        self.assertEqual(faltan, {})

    def test_ninguno_de_los_tipos_a_mano_sobra(self):
        """Cada tipo escrito a mano en las constantes nuevas aparece en el codigo de `bake2` o del lector (no hay entradas muertas)."""
        raiz = Path(K.__file__).resolve().parent
        texto = "\n".join(f.read_text(encoding="utf-8") for f in raiz.glob("*.py") if f.name != "constantes.py")
        texto += (raiz.parent.parent / "sightread" / "lector" / "tipos.py").read_text(encoding="utf-8")
        for t in sorted((K.TIPOS_TRANSFORMACION | K.TIPOS_ESTRUCTURA) - {"MULTIPORT_IN", "MULTIPORT_OUT"}):
            self.assertIn(f'"{t}"', texto, t)
        for t in ("MULTIPORT_IN", "MULTIPORT_OUT"):
            self.assertIn(t, texto)

    def test_compartible_no_borra_los_tipos_que_bake2_modela(self):
        """`depurar` cambia por `<nombre>` los nombres propios de la escena, salvo los que son tipos modelados (un nodo puede llamarse como su tipo)."""
        from pegcraft.analisis.compartible import depurar
        self.assertEqual(depurar("aviso_otro", "algo con PEG y Inventadisimo", {"PEG", "Inventadisimo"}), "algo con PEG y <nombre>")

    def test_el_analisis_v2_no_importa_el_horneador_anterior(self):
        r = subprocess.run([sys.executable, "-B", "-c",
                            "import sys; import pegcraft.analisis.escena_v2, pegcraft.analisis.compartible, pegcraft.analisis.verificar; "
                            "print(sorted(m for m in sys.modules if m.startswith(('pegcraft.bake.', 'pegcraft.deformador')) or m == 'pegcraft.bake'))"],
                           capture_output=True, text=True, cwd=str(U.RAIZ))
        self.assertEqual(r.returncode, 0, r.stderr)
        self.assertEqual(r.stdout.strip(), "[]")


class TestAnalizarV2(unittest.TestCase):
    def setUp(self):
        self._t = tempfile.TemporaryDirectory()
        self.addCleanup(self._t.cleanup)
        self.dir = Path(self._t.name)

    def escena(self, nombre, spec, **kw):
        return U.escribir_escena(self.dir / nombre, spec, **kw)

    def test_una_escena_conocida_no_tiene_nada_desconocido(self):
        r = analizar_escena(self.escena("limpia", U.spec_marcadores()))
        self.assertEqual(r["motor"], "v2")
        self.assertEqual([(h["categoria"], h["clave"]) for h in r["hallazgos"]], [], r["hallazgos"])

    def test_un_tipo_de_nodo_fuera_de_las_tablas_de_bake2(self):
        spec = U.spec_marcadores()
        spec["nodos"].append({"tipo": "NodoInventadoZZ", "nombre": "Inv"})
        spec["enlaces"].append({"origen": "M0", "destino": "Inv"})
        r = analizar_escena(self.escena("rara", spec))
        self.assertEqual(claves(r, "nodo_tipo_no_soportado"), ["NodoInventadoZZ"])
        self.assertEqual([h["nodos"] for h in r["hallazgos"] if h["categoria"] == "nodo_tipo_no_soportado"], [["Top/Inv"]])

    def test_un_nodo_cruzado_sin_efecto_sale_por_los_avisos_de_bake2(self):
        spec = U.spec_marcadores()
        spec["nodos"].append({"tipo": "NodoInventadoZZ", "nombre": "Inv"})
        spec["enlaces"] = [e for e in spec["enlaces"] if e["origen"] != "M0" or e["destino"] != "Composite"] + [
            {"origen": "M0", "destino": "Inv"}, {"origen": "Inv", "destino": "Composite", "puerto_destino": 0}]
        r = analizar_escena(self.escena("cruce", spec))
        self.assertEqual(claves(r, "nodo_tipo_no_soportado"), ["NodoInventadoZZ"])
        self.assertEqual([h["n"] for h in r["hallazgos"] if h["categoria"] == "nodo_tipo_no_soportado"], [1])

    def test_los_avisos_de_bake2_se_clasifican_por_el_id_de_su_regla(self):
        casos = {
            "C01: la camara declarada 'X' no existe como nodo CAMERA": "matriz_aviso",
            "BL01: desenfoque direccional con Horizontal != Vertical": "efecto_no_soportado",
            "BM01: modo de mezcla sin equivalente": "efecto_no_soportado",
            "DF02/DC01 se midieron con la camara de omision": "deformador_no_soportado",
            "DC01: el PEG P tiene una matriz singular": "deformador_no_soportado",
            "M01: 2 fuentes en el puerto 1 de Top/A": "apilado_aviso",
            "LS01: READ_COLOR = N en Top/A": "apilado_aviso",
            "BMP03: el PEG P esta animado": "efecto_no_soportado",
            "dibujo ilegible a.tvg: x": "tvg_no_reconocido",
            "dibujo ausente en disco: elements/A/A-1.tvg": "dibujo_faltante",
            "dibujo a: degradado 1 sin paradas en las paletas": "plt_no_reconocido",
            "ciclo en el grafo de salida en Top/A: se corta": "apilado_aviso",
            "lector: sin rootgroup": "escena_aviso",
            "cosa que ningun codigo conoce": "aviso_otro",
        }
        for texto, esperada in casos.items():
            self.assertEqual(escena_v2.clasificar_aviso(texto)[0], esperada, texto)
            self.assertIn(esperada, CATEGORIAS)
        self.assertEqual(escena_v2.clasificar_aviso("TransformationSwitch: 2 nodo(s) en el camino de la imagen se cruzan por el puerto 0 sin aplicar su efecto (x)"),
                         ("nodo_tipo_no_soportado", "TransformationSwitch"))

    def test_un_dibujo_ausente_y_una_columna_opaca(self):
        r = analizar_escena(self.escena("sin", U.spec_marcadores(), con_dibujo=False))
        self.assertIn("tvg inexistente en disco", claves(r, "dibujo_faltante"))
        ruta = self.escena("col", U.spec_marcadores())
        texto = ruta.read_text(encoding="utf-8")
        self.assertIn("</columns>", texto)
        ruta.write_text(texto.replace("</columns>", '<column type="77" name="Rara" id="99" /></columns>', 1), encoding="utf-8")
        r = analizar_escena(ruta)
        self.assertTrue(any(k.startswith("tipo 77") for k in claves(r, "columna_opaca")), r["hallazgos"])

    def test_un_atributo_fuera_de_su_defecto_que_nadie_lee(self):
        spec = U.spec_marcadores(peg={"rarezaInventada": {"val": 3, "defaultValue": 0}})
        r = analizar_escena(self.escena("atr", spec))
        self.assertIn("PEG.rarezaInventada", claves(r, "atributo_no_leido"))
        r = analizar_escena(self.escena("atr0", U.spec_marcadores(peg={"rarezaInventada": {"val": 0, "defaultValue": 0}})))
        self.assertNotIn("PEG.rarezaInventada", claves(r, "atributo_no_leido"))

    def test_una_escena_que_no_abre_queda_como_error_de_lectura(self):
        p = self.dir / "rota.xstage"
        p.write_text("<no es xml", encoding="utf-8")
        r = analizar_escena(p)
        self.assertTrue(all(c.startswith("abrir:") for c in claves(r, "error_lectura")), r["hallazgos"])
        self.assertTrue(claves(r, "error_lectura"))

    def test_no_deja_el_espia_puesto(self):
        from sightread.lector.escena import Escena
        antes = Escena.atributo_elem
        analizar_escena(self.escena("espia", U.spec_marcadores()))
        self.assertIs(Escena.atributo_elem, antes)

    def test_analizar_escena_ya_no_tiene_motor(self):
        with self.assertRaises(TypeError):
            analizar_escena(self.escena("m", U.spec_marcadores()), motor="v1")


class TestLoteV2(unittest.TestCase):
    def setUp(self):
        self._t = tempfile.TemporaryDirectory()
        self.addCleanup(self._t.cleanup)
        self.dir = Path(self._t.name)
        spec = U.spec_marcadores()
        spec["nodos"].append({"tipo": "NodoInventadoZZ", "nombre": "Inv"})
        spec["enlaces"].append({"origen": "M0", "destino": "Inv"})
        U.escribir_escena(self.dir / "planos" / "plano_secreto_0420", spec)

    def test_el_lote_compartible_v2_no_filtra_nombres_y_pasa_el_verificador(self):
        from pegcraft.analisis.verificar import verificar
        base = self.dir / "log" / "x"
        res = lote.analizar([self.dir / "planos"], base, compartible=True, salida=lambda s: None)
        comp = json.loads(Path(str(base) + "_compartible.json").read_text(encoding="utf-8"))
        self.assertEqual(comp["escenas"], 1)
        self.assertIn(("nodo_tipo_no_soportado", "NodoInventadoZZ"), {(h["categoria"], h["clave"]) for h in comp["hallazgos"]})
        texto = json.dumps(comp)
        for secreto in ("plano_secreto", "0420", "Top/Inv", "Dibujo_A"):
            self.assertNotIn(secreto, texto)
        self.assertEqual(verificar(str(base) + "_compartible.json", str(self.dir / "planos")), [])
        self.assertTrue(res)

    def test_cli_analizar_por_omision_es_v2(self):
        base = self.dir / "cli" / "x"
        r = subprocess.run([sys.executable, "-m", "pegcraft", "analizar", str(self.dir / "planos"), "--log", str(base)], cwd=str(U.RAIZ), capture_output=True, text=True,
                           encoding="utf-8")
        self.assertEqual(r.returncode, 0, r.stderr)
        filas = [json.loads(l) for l in Path(str(base) + ".jsonl").read_text(encoding="utf-8").splitlines()]
        self.assertTrue(any(f.get("categoria") == "nodo_tipo_no_soportado" and f.get("clave") == "NodoInventadoZZ" for f in filas), filas)


if __name__ == "__main__":
    unittest.main()
