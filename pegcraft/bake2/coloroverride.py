"""Lectura del nodo `COLOR_OVERRIDE_TVG` (Colour-Override, CO01): modo de render y lista de colores elegidos.

Regla CO01 (medida en Harmony 24.0.2 `-batch` sobre un dibujo vectorial de tres rellenos; fuente: **Harmony, escena sintetica** desde el paso 5f: Sala A la
reprodujo con un dibujo creado por la API, 14 casos mas un solape en dos capas, y las seis reglas se cumplen; antes era Harmony (render) sobre un dibujo
existente. Lo que sigue sin respaldo sintetico: el efecto sobre arte de linea, porque los trazos no se pueden crear en `-batch`). El nodo lleva `selectedOnly`, `renderMode`, `applyToMattePorts` y una lista `selectedColors` de `<color id palette name>`, todo en
sus opciones, sin `attrs`. Con `renderMode = RenderSelectedColors` es un FILTRO por id de color (no recolorea):

  CO01 1  dibuja solo lo pintado con los colores elegidos (relleno o linea) y quita todo lo demas; los elegidos conservan su RGB de paleta;
  CO01 2  se compara por `id` de color: el atributo `palette` no cuenta;
  CO01 3  varios colores en una lista = union; dos nodos en serie = interseccion (vacio si son colores distintos); en paralelo hacia un mismo
          COMPOSITE = union;
  CO01 4  lista vacia o un id que el dibujo no usa: salida vacia;
  CO01 5  el filtro actua antes de apilar (al quitar lo que tapaba se ve lo de debajo);
  CO01 6  `selectedOnly = false` y `applyToMattePorts = true` no cambian nada sin matte; con `renderMode = RenderAllButSelectedColors` la imagen sale sin cambio
          (el valor no se reconoce o no tiene efecto): se declara con un aviso y se deja pasar.

La estructura del XML la confirmo el paso 5f: Sala A escribio el nodo en el `.xstage` con `<selectedOnly val/>`, `<renderMode val/>`, `<applyToMattePorts val/>` y
`<selectedColors><color id name palette/>...</selectedColors>` dentro de sus `options`, y Harmony lo leyo asi. La lectura sigue siendo tolerante
(busca los elementos por nombre en todo el modulo, sin distinguir mayusculas; las opciones tambien pueden venir como atributos) y, si no encuentra la lista, el
nodo se AVISA y la imagen pasa sin filtrar en vez de vaciarse.

Solo biblioteca estandar.
"""
from __future__ import annotations

from dataclasses import dataclass

from . import constantes as K


@dataclass(frozen=True)
class Seleccion:
    modo: str | None                  # valor de `renderMode` (`None` = el XML no lo trae)
    ids: frozenset | None             # ids de color (16 hex minusculas); `None` = no se encontro la lista `selectedColors`


def id_hex(texto: str) -> str:
    """Id de color tal como lo escribe el XML (`0x...` o solo hex, cualquier caja) -> 16 hex minusculas (la forma de `sightread.tvg` y `sightread.plt`)."""
    t = str(texto).strip().lower()
    if t.startswith("0x"):
        t = t[2:]
    return t.zfill(16)


def _hijos_por_nombre(elem, nombre: str):
    return [e for e in elem.iter() if isinstance(e.tag, str) and e.tag.lower() == nombre.lower()]


def leer(escena, ruta: str) -> Seleccion:
    """Modo y lista de colores del nodo `ruta` (un `COLOR_OVERRIDE_TVG`)."""
    n = escena.nodos.get(ruta)
    if n is None:
        return Seleccion(None, None)
    elem = n.elem
    modo = None
    for e in _hijos_por_nombre(elem, "renderMode"):
        modo = e.get("val") or (e.text or "").strip() or None
    if modo is None:
        for e in elem.iter():
            if isinstance(e.tag, str) and e.get("renderMode"):
                modo = e.get("renderMode")
    contenedores = _hijos_por_nombre(elem, "selectedColors")
    if contenedores:
        colores = [c for cont in contenedores for c in cont.iter() if isinstance(c.tag, str) and c.tag.lower() == "color"]
        return Seleccion(modo, frozenset(id_hex(c.get("id")) for c in colores if c.get("id")))
    sueltos = [c for c in _hijos_por_nombre(elem, "color") if c.get("id")]       # sin contenedor reconocible: los `color` del modulo
    if sueltos:
        return Seleccion(modo, frozenset(id_hex(c.get("id")) for c in sueltos))
    return Seleccion(modo, None)


def modo_filtra(modo: str | None) -> bool:
    """CO01 6: solo `RenderSelectedColors` (o un XML sin `renderMode`) filtra."""
    return modo is None or modo == K.CO01_MODO_SELECCIONADOS
