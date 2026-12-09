"""Atributos de los nodos de recorte y filtros de arte del Paso 3b (M01-M04, CU01-CU03, AP01-AP01b, LS01-LS02, LS01b, V01-V02, P01).

Los atributos se identifican por su nombre de scripting (`INVERT_MATTE_PORT`, `INVERTED`, `SOFTRENDER`, `READ_LINE_ART`, ...), que es el
que usan las reglas medidas. En el XML de la escena la etiqueta es el mismo nombre en camelCase (`invertMattePort`, `readLineArt`): se
comparan sin guiones bajos y sin distinguir mayusculas. Valor verdadero: `Y`, `yes`, `true` o `1`.

Sin dependencias fuera de este paquete: el grafo lo da `sightread.lector.Escena`.
"""
from __future__ import annotations

# LS01: las cuatro artes de un dibujo, en el orden en que `sightread` las pinta (de atras hacia adelante).
ARTES = ("underlay", "colour", "line", "overlay")

# LS01: bandera de scripting de cada arte, en el READ y en el LAYER_SELECTOR, con su valor por omision.
BANDERAS_READ = {"underlay": ("READ_UNDERLAY", True), "colour": ("READ_COLOR_ART", True),
                 "line": ("READ_LINE_ART", True), "overlay": ("READ_OVERLAY", True)}
BANDERAS_LS = {"underlay": ("READ_UNDERLAY", False), "colour": ("READ_COLOURART", True),
               "line": ("READ_LINEART", True), "overlay": ("READ_OVERLAY", False)}

MODO_DENTRO = "inside"      # M01: el matte del puerto 1 de un READ / COLOR_CARD recorta a `m` por omision
MODO_FUERA = "outside"      # CU01: el CUTTER quita lo que cubre el matte por omision

_VERDADERO = ("y", "yes", "true", "1")


def _norm(texto: str) -> str:
    return texto.replace("_", "").lower()


def atributo(escena, ruta: str, nombre: str) -> str | None:
    """Valor crudo de un atributo (nombre de scripting) del nodo, o `None` si el XML no lo trae."""
    n = escena.nodos.get(ruta)
    a = n.elem.find("attrs") if n is not None else None
    if a is None:
        return None
    clave = _norm(nombre)
    for h in a:
        if h.tag.lower() == clave:
            return h.get("val")
    return None


def atributo_xml(escena, ruta: str, nombre: str, clave: str) -> str | None:
    """Atributo XML `clave` del elemento `nombre` de los atributos del nodo (BM05: `<blendMode val=".." version="2"/>`), o `None`."""
    n = escena.nodos.get(ruta)
    a = n.elem.find("attrs") if n is not None else None
    if a is None:
        return None
    objetivo = _norm(nombre)
    for h in a:
        if h.tag.lower() == objetivo:
            return h.get(clave)
    return None


def bandera(escena, ruta: str, nombre: str, defecto: bool) -> bool:
    v = atributo(escena, ruta, nombre)
    return defecto if v is None else v.strip().lower() in _VERDADERO


def artes_habilitadas(escena, ruta: str, tabla: dict) -> frozenset:
    """Artes que dejan pasar las banderas de un READ (`BANDERAS_READ`) o de un LAYER_SELECTOR (`BANDERAS_LS`)."""
    return frozenset(a for a, (nombre, d) in tabla.items() if bandera(escena, ruta, nombre, d))


def interseccion(a: frozenset | None, b: frozenset | None) -> frozenset | None:
    """`None` = todas las artes. LS01: las banderas solo restan; nunca devuelven lo que otro filtro quito."""
    if a is None:
        return b
    if b is None:
        return a
    return a & b
