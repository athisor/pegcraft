"""Relleno de textura (TX02, TX03, TX04): un relleno cuyo color de paleta es una entrada de textura se dibuja con su imagen.

Reglas medidas en Harmony 24 `-batch` (entregas de Sala A de TX02, TX03 y TX04; `docs/formato/scene-ir.md` §3.3 para el contrato del nodo):

  - La imagen es RGBA de 8 bit con alfa recto. El `TGCO` del relleno `(a, b, c, d, e, f)` es una matriz afin completa (TX04), con `u` hacia la derecha de la imagen y `v`
    hacia arriba desde su fila inferior (la fila 0 esta en `v = 1`):

        X = a u + c v + e          Y = b u + d v + f          (X, Y en unidades del dibujo, Y hacia arriba)

    Con `b = c = 0` es TX02: la caja de esquina inferior izquierda `(e, f)` y tamano `(a, d)`. Eso es el `transform` `[a/ancho, b/ancho, -c/alto, -d/alto, e + c, f + d]`
    de un nodo `image` (texel `(x, y)` desde la esquina superior izquierda) dentro del grupo del dibujo; la cadena de transformaciones lleva las unidades del dibujo a px
    (0,288 px por unidad a 1920x1080 con `fieldChart` 12): aqui no se escribe ninguna constante. `a < 0` es un espejo horizontal (determinante negativo) y se dibuja igual.
  - Filtro por eje de la imagen (TX04), con `s` px de lienzo por texel en ese eje (`|(a, b)| k S / ancho` y `|(c, d)| k S / alto`): `s > 1` es el bilineal afilado de TX02,
    `t' = clamp((t - 0,5) s + 0,5, 0, 1)`; con algun eje bajo 1 px por texel, promedio de caja del pixel (8 x 8 muestras), sin mipmaps. Es el filtro `sharp_box` del nodo `image`.
  - Mosaico (TX04): con la fila `Texture <nombre> <id> Tile` de la paleta, la imagen se repite fuera de su caja con la misma matriz (sin espejo alterno ni estirado): `repeat: "tile"`.
  - Alfa final = alfa de la textura x opacidad del READ: lo hace la composicion de `scene_ir` (la opacidad del grupo del READ multiplica el resultado).
    No tiene modo de mezcla propio: es una capa mas de la pila, en el orden de pintado del dibujo.
  - TX03: la imagen se pinta solo dentro de la forma del relleno, no en toda la caja: un matte `inside` con la misma ruta del relleno. El `TGCO` se asocia a la textura por el id
    (el mismo del `TCID`), que es la clave de `modelo["tgco"]`.
  - TX04, de donde sale la imagen: en `-batch` Harmony la lee de `<paleta>_textures/<id>.tga` (con la fila `Texture ... Tile` de la `.plt`), no de la copia `TCTC` del `.tvg`.
    Decision (`elegir_imagen`): manda el `.tga`; sin el, se usa la imagen del `TCTC` y se avisa (Harmony pintaria un marcador rojo y transparente que no esta medido como dibujo).

Sin medir (se avisa, nunca se calla):
  - espejo en vertical (determinante negativo con `a >= 0`);
  - un modo de la fila `Texture` distinto de `Tile` (se dibuja una vez y se avisa si la forma desborda la imagen), y una textura sin fila `Texture` o con la fila sin modo (se asume `Tile`);
  - una imagen con alfa menor que 255;
  - un `.tga` y un `TCTC` que no coinciden, y un `.tga` que no se puede leer;
  - varios rellenos o varias texturas en un mismo dibujo: la asociacion id -> `TGCO` (aqui, por orden de aparicion, igual que GR05b);
  - textura junto a trazos del mismo dibujo, y el filtro de artes del READ (`readColorArt = false`) no tienen un aviso propio: pasan por el mismo camino que cualquier forma;
  - la deformacion DF02 no mueve la imagen (se avisa).

Solo biblioteca estandar.
"""
from __future__ import annotations

import base64
import math

PREFIJO_ID = "textura "
MODO_MEDIDO = "tile"            # TX04: el unico modo de la fila `Texture` que se midio


def es_textura(forma: dict) -> bool:
    """`True` si `forma` es el grupo que `nodo` arma para un relleno de textura."""
    return forma.get("type") == "group" and str(forma.get("id", "")).startswith(PREFIJO_ID)


def hay_imagen(nodos: list) -> bool:
    """`True` si algun nodo del arbol (hijos y fuentes de matte) es una `image`: el documento exige `scene_ir` 1.2."""
    for n in nodos:
        if n.get("type") == "image" or hay_imagen(n.get("children", [])) or hay_imagen([m["source"] for m in n.get("mattes", [])]):
            return True
    return False


def _avisa(avisos: list[str], texto: str) -> None:
    if texto not in avisos:
        avisos.append(texto)


def _fuente(tex: dict, cache: dict, cid: str) -> dict:
    """`source` `rgba` del nodo `image` (base64 estandar con relleno); se calcula una sola vez por id y dibujo."""
    if cid not in cache:
        cache[cid] = {"rgba": base64.b64encode(tex["rgba"]).decode("ascii"), "width": tex["ancho"], "height": tex["alto"]}
    return dict(cache[cid])


def _igual(a: dict, b: dict) -> bool:
    return a["ancho"] == b["ancho"] and a["alto"] == b["alto"] and a["rgba"] == b["rgba"]


def elegir_imagen(entrada: dict | None, cid: str, etiqueta: str, avisos: list[str]):
    """`(imagen, mosaico)` de la textura `cid` de un dibujo, o `(None, False)` si no hay imagen (cuenta para el aviso de GR07).

    `entrada` es la de `paleta[cid]` del modelo: `textura` (el `TCTC` del `.tvg`), `textura_tga` (el `.tga` de la carpeta `<paleta>_textures`), `tga_error`,
    `fila_texture` (la paleta declarada trae una fila `Texture`) y `modo` (su ultimo campo). Prioridad (TX04): el `.tga`, que es lo que Harmony lee; sin el, el `TCTC`."""
    e = entrada or {}
    tctc, tga, fila = e.get("textura"), e.get("textura_tga"), bool(e.get("fila_texture"))
    if e.get("tga_error"):
        _avisa(avisos, f"TX04: dibujo {etiqueta}: el .tga de la textura {cid} no se pudo leer ({e['tga_error']}): no esta medido")
    if tga is not None:
        img = tga
        if tctc is not None and not _igual(tga, tctc):
            _avisa(avisos, f"TX04: dibujo {etiqueta}: la imagen del .tga de la textura {cid} ({tga['ancho']}x{tga['alto']}) y la del TCTC del .tvg ({tctc['ancho']}x{tctc['alto']}) "
                           "no coinciden: se usa el .tga, que es la que Harmony lee en -batch")
    elif tctc is not None:
        img = tctc
        if fila:
            _avisa(avisos, f"TX04: dibujo {etiqueta}: la textura {cid} tiene fila Texture pero no su archivo <paleta>_textures/<id>.tga: en -batch Harmony pinta entonces un marcador rojo y "
                           "transparente (no esta medido como dibujo); aqui se usa la imagen del TCTC del .tvg, que no es lo que Harmony dibuja")
    else:
        return None, False
    modo = e.get("modo")
    if not fila:
        mosaico = True
        _avisa(avisos, f"TX04: dibujo {etiqueta}: la textura {cid} no tiene fila Texture en una paleta declarada: se asume el modo Tile (no esta medido)")
    elif modo is None or not str(modo).strip():
        mosaico = True
        _avisa(avisos, f"TX04: dibujo {etiqueta}: la fila Texture de {cid} no trae modo: se asume Tile (no esta medido)")
    elif str(modo).strip().lower() == MODO_MEDIDO:
        mosaico = True
    else:
        mosaico = False
        _avisa(avisos, f"TX04: dibujo {etiqueta}: el modo {str(modo).strip()!r} de la fila Texture de {cid} no esta medido (solo Tile): la imagen se dibuja una vez, sin repetirse")
    if img["rgba"][3::4].count(255) != img["ancho"] * img["alto"]:
        _avisa(avisos, f"TX04: dibujo {etiqueta}: la textura {cid} tiene alfa menor que 255: no esta medido (se asume alfa recto, como en TX02)")
    return img, mosaico


def matriz_del_relleno(mats, k: int, cid: str, etiqueta: str, avisos: list[str]):
    """`TGCO` `(a, b, c, d, e, f)` del relleno numero `k` con la textura `cid`, o `None` (con aviso) si no se puede colocar.

    Una sola matriz vale para todos los rellenos de ese id; con varias se asocian por orden de aparicion (no medido)."""
    mats = [tuple(float(v) for v in m) for m in (mats or [])]
    if not mats:
        _avisa(avisos, f"TX02: dibujo {etiqueta}: la textura {cid} no trae matriz TGCO: no se puede colocar la imagen; no se dibuja")
        return None
    if len(mats) == 1:
        if k >= 1:
            _avisa(avisos, f"TX02: dibujo {etiqueta}: varios rellenos con la textura {cid} y una sola matriz TGCO: se usa en todos (la asociacion no esta medida)")
        m = mats[0]
    elif k >= len(mats):
        _avisa(avisos, f"TX02: dibujo {etiqueta}: el relleno {k + 1} con la textura {cid} no tiene matriz propia (el .tvg trae {len(mats)}): no se dibuja")
        return None
    else:
        _avisa(avisos, f"TX02: dibujo {etiqueta}: {len(mats)} matrices para la textura {cid}: se asocian a los rellenos por orden de aparicion (el criterio no esta medido)")
        m = mats[k]
    a, b, c, d, e, f = m
    if not all(math.isfinite(v) for v in m):
        _avisa(avisos, f"TX02: dibujo {etiqueta}: la matriz TGCO de la textura {cid} no es finita: no se dibuja")
        return None
    det = a * d - b * c
    if abs(det) <= 1e-12 * max(1.0, math.hypot(a, b) * math.hypot(c, d)):
        _avisa(avisos, f"TX02: dibujo {etiqueta}: la matriz TGCO {tuple(round(v, 6) for v in m)} de la textura {cid} es singular: no se dibuja")
        return None
    if det < 0 and a >= 0:                                                    # TX04: solo se midio el espejo con a < 0 (en x)
        _avisa(avisos, f"TX04: dibujo {etiqueta}: la matriz TGCO de la textura {cid} es un espejo que no es el de x (a={a:g}, d={d:g}, determinante {det:g}): no esta medido; se usa la misma formula")
    return m


def _desborda(path: str, matriz) -> bool:
    """`True` si la caja de la forma (con sus puntos de control) sale de la caja de la imagen colocada por `matriz` (el rectangulo de las cuatro esquinas), o si la ruta no
    se puede leer. Con una matriz girada la caja es la envolvente del paralelogramo (puede quedarse corta)."""
    from . import degradados as D
    cmds = D.leer_ruta(path or "")
    pts = D.todos_los_puntos(cmds) if cmds else []
    if not pts:
        return True
    a, b, c, d, e, f = matriz
    xs = [e, e + a, e + c, e + a + c]
    ys = [f, f + b, f + d, f + b + d]
    x0, y0, x1, y1 = D.caja(pts)
    tol = 1e-6 * max(abs(a), abs(b), abs(c), abs(d))
    return x0 < min(xs) - tol or x1 > max(xs) + tol or y0 < min(ys) - tol or y1 > max(ys) + tol


def nodo(path: str, regla: str, cid: str, tex: dict, matriz, cache: dict, etiqueta: str, avisos: list[str], mosaico: bool = False) -> dict:
    """Grupo `scene_ir` de un relleno de textura: el nodo `image` colocado por el `TGCO` completo (filtro `sharp_box`; con `mosaico`, repetido fuera de su caja) y recortado
    por la forma del relleno (`path`, en unidades del dibujo). `matriz` ya viene validada por `matriz_del_relleno`."""
    a, b, c, d, e, f = matriz
    # X = a u + c v + e, Y = b u + d v + f con u = x/ancho, v = 1 - y/alto (x, y en texeles desde la esquina sup. izq.)
    imagen = {"type": "image", "id": f"{PREFIJO_ID}{cid}/imagen", "source": _fuente(tex, cache, cid), "filter": "sharp_box",
              "transform": [a / tex["ancho"], b / tex["ancho"], -c / tex["alto"], -d / tex["alto"], e + c, f + d]}
    if mosaico:
        imagen["repeat"] = "tile"
    recorte = {"type": "shape", "geometry": {"path": path}, "fill": {"paint": {"type": "solid", "color": "#000000"}, "rule": regla or "nonzero"}}
    if not mosaico and _desborda(path, matriz):
        _avisa(avisos, f"TX03: dibujo {etiqueta}: la forma del relleno de textura {cid} desborda la imagen y la textura no se repite en mosaico: lo que pasa fuera de la imagen no esta medido; aqui no se pinta nada")
    return {"type": "group", "id": f"{PREFIJO_ID}{cid}", "children": [imagen], "mattes": [{"source": recorte, "mode": "inside"}]}


def avisos_del_dibujo(ids: dict[str, int], hay_trazos: bool, etiqueta: str, avisos: list[str]) -> None:
    """Avisos de un dibujo con rellenos de textura (`ids`: id -> rellenos dibujados): varios rellenos o varias texturas, y textura junto a trazos."""
    if not ids:
        return
    total = sum(ids.values())
    if total > 1:
        _avisa(avisos, f"TX02: dibujo {etiqueta}: {total} rellenos de textura ({len(ids)} id(s)): la asociacion id -> TGCO no esta medida (en la medicion habia uno)")
    if hay_trazos:
        _avisa(avisos, f"TX02: dibujo {etiqueta}: relleno de textura junto a trazos del mismo dibujo: no esta medido")
