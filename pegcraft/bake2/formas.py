"""Dibujo `.tvg` -> formas de `scene_ir` en unidades del dibujo (y hacia arriba).

Usa solo la API publica de `sightread` (`decodificar` + `a_svg`: la apariencia ya resuelta del dibujo) y la lee con un parser XML:
cada `<path>` es una forma con relleno solido y/o trazo. Cobertura del paso 3a (READ con dibujos vectoriales simples):

  - relleno solido (con `fill-opacity`) y regla `nonzero`/`evenodd`;
  - trazo redondeado de ancho constante (con `stroke-opacity`).

Paso 3b (LS01): las formas se agrupan por arte (`underlay`, `colour`, `line`, `overlay`) para que el filtro de artes del READ y del
LAYER_SELECTOR pueda quitar unas y dejar otras.

Paso 3d y 5b (GR01-GR07, `degradados.py`): un relleno con degradado es una forma con `transform` = marco del contorno (o la matriz `TGCO` del relleno,
GR05b) y el degradado canonico, con las paradas de la paleta (`sightread.plt`). `sightread.tvg.a_svg` no dibuja los degradados ni las texturas: antes de pedirle el SVG se cambia cada uno de esos
colores de la paleta por un color centinela unico (una copia del modelo, el original no se toca) y la forma que sale con ese color es el degradado. La media
celda de GR03 depende de la matriz al lienzo y la aplica `hornear` al emitir (`degradados.con_media_celda`).

Paso 5c (PL01): el color de un id se resuelve por las paletas DECLARADAS de la escena (la de la escena gana sobre la del elemento) y no por la copia de
paleta que el `.tvg` lleva por dentro (`degradados.modelo_con_paleta_declarada`); la copia interna solo vale para un id que ninguna declarada define.
Paso 5c (CO01): con `colores` (un conjunto de ids) solo se emite lo pintado con esos colores, relleno o linea: para saber que id pinto cada forma, todos los
colores de la paleta se cambian por un centinela unico (como los degradados) y al emitir se restituye el color real; lo que no esta en el conjunto se quita.
Paso 5m (TX02): un relleno con una textura (`TCTC`) de la paleta es un grupo con la imagen colocada por el `TGCO` del relleno, con el filtro afilado y recortada por
la forma del relleno (`texturas.py`); una textura cuya imagen no se pudo leer sigue omitiendose con el aviso de GR07.
Paso 5n (TX04): el `TGCO` se aplica completo (giro, estirado, sesgo, espejo en x), con el filtro por eje y en mosaico si la fila `Texture` de la paleta dice `Tile`; la imagen
sale del `.tga` de `<paleta>_textures` y, sin el, del `TCTC`.

Paso 5n (LN01): el trazo (la linea) se emite con `profile: "line"`: su borde es la region del trazo convolucionada con un gaussiano de sigma 0,36 px (regla LN01,
Sala A, medida en Harmony sobre escenas sinteticas). El borde de un relleno no se toca: no esta medido por separado.

Lo demas se avisa, nunca se ignora en silencio: los avisos del lector (perfiles no descifrados, capa de texto, texturas) y los rellenos que no se
pueden dibujar quedan en la lista de avisos que devuelve `cargar`.
"""
from __future__ import annotations

import xml.etree.ElementTree as ET

from . import degradados as D
from . import texturas as T

_SVG = "{http://www.w3.org/2000/svg}"
_ID_DEFECTO = "0000000000000003"      # TVG-v1 §4: el id por omision se pinta negro opaco sin estar en la paleta


def _color(hexa: str | None, opacidad: str | None) -> str | None:
    """`#rrggbb` + opacidad 0..1 -> `#rrggbbaa` de scene_ir; `None` si no es un color solido."""
    if not hexa or not hexa.startswith("#") or len(hexa) != 7:
        return None
    try:
        int(hexa[1:], 16)
        a = 255 if opacidad is None else max(0, min(255, round(float(opacidad) * 255)))
    except ValueError:
        return None
    return hexa.lower() + ("" if a == 255 else "%02x" % a)


class _Ctx:
    """Lo que `_formas_de` necesita de un dibujo: los colores centinela, las paradas de la paleta y los conteos de GR07."""

    def __init__(self, claves, paradas, tgco, colores=None, paleta=None):
        self.usos: dict[str, int] = {}  # id de color -> cuantos rellenos con ese degradado ya se leyeron (asocia la matriz TGCO por orden, GR05b)
        self.claves = claves            # "#rrggbb" centinela -> ("degradado" | "textura" | "solido", id de color); "solido" solo con el filtro de CO01
        self.paleta = paleta or {}      # id de color -> entrada de paleta del modelo (con su RGBA real): se restituye en lugar de un centinela solido
        self.paradas = paradas          # id de color -> fila `Gradient` de una .plt (o None); puede ser None si no hay paletas
        self.tgco = tgco                # id de color -> matrices TGCO leidas del dibujo (una por relleno, GR05b)
        self.colores = colores          # CO01: conjunto de ids que se dibujan (`None` = todos)
        self.texturas = 0               # GR07: rellenos de textura SIN dibujar (la imagen no se pudo leer)
        self.texturas_dibujadas: dict[str, int] = {}     # TX02: id de textura -> rellenos dibujados
        self.fuentes_textura: dict = {}                  # TX02: id -> `source` base64 (una sola vez por dibujo)
        self.trazos = False                              # TX02: el dibujo trae algun trazo visible
        self.degradados_vistos: set[str] = set()

    def info(self, valor: str):
        """`(tipo, id)` del color centinela `valor`; con filtro de CO01, el negro por omision cuenta como el id por omision."""
        i = self.claves.get(valor)
        if i is None and self.colores is not None and valor.lower() == "#000000":
            return ("solido", _ID_DEFECTO)
        return i

    def real(self, valor: str, info) -> str:
        """`#rrggbb` real: el de la paleta si `valor` es un centinela solido (CO01), si no el mismo."""
        if info is not None and info[0] == "solido":
            c = self.paleta.get(info[1])
            if c is not None and c.get("rgba") is not None:
                return "#%02x%02x%02x" % tuple(c["rgba"][:3])
        return valor

    def elegido(self, cid: str) -> bool:
        return self.colores is None or cid in self.colores


def _centinelas(modelo: dict, todos: bool = False):
    """Copia del modelo con cada color de degradado o de textura (sin RGBA) cambiado por un solido unico que ningun otro color usa. Con `todos` (CO01),
    tambien cada color solido: el centinela conserva el alfa y el RGB real se restituye al emitir (`_Ctx.real`)."""
    usados = set() if todos else {tuple(c["rgba"][:3]) for c in modelo["paleta"].values() if c.get("rgba")}
    paleta, claves, n = dict(modelo["paleta"]), {}, 0
    for cid, c in modelo["paleta"].items():
        sin_color = c.get("rgba") is None and c.get("tipo") in ("degradado", "textura")
        if sin_color or (todos and c.get("rgba") is not None):
            while True:
                n += 1
                rgb = (n >> 16 & 255, n >> 8 & 255, n & 255)
                if rgb not in usados and rgb != (0, 0, 0):
                    break
            usados.add(rgb)
            if sin_color:
                paleta[cid] = {**c, "rgba": rgb + (255,)}
                claves["#%02x%02x%02x" % rgb] = (c["tipo"], cid)
            else:
                paleta[cid] = {**c, "rgba": rgb + (c["rgba"][3],)}
                claves["#%02x%02x%02x" % rgb] = ("solido", cid)
    return {**modelo, "paleta": paleta}, claves


def cargar(datos: bytes, etiqueta: str, paradas=None, colores=None, declaradas=None) -> tuple[list[dict], list[str]]:
    """Bytes de un `.tvg` -> (nodos `shape` de scene_ir en unidades del dibujo, avisos). `etiqueta` es solo para los mensajes.
    `paradas`: `id de color -> fila Gradient de una .plt` (funcion o mapa); sin ella los degradados se omiten con aviso.
    `colores` (CO01) y `declaradas` (PL01): ver `por_arte_del_modelo`."""
    por_arte, avisos = cargar_por_arte(datos, etiqueta, paradas, colores, declaradas)
    return [f for formas in por_arte.values() for f in formas], avisos


def cargar_por_arte(datos: bytes, etiqueta: str, paradas=None, colores=None, declaradas=None) -> tuple[dict[str, list[dict]], list[str]]:
    """Como `cargar`, pero agrupado por arte, en el orden de pintado del dibujo. Solo aparecen las artes con alguna forma."""
    from sightread.tvg import TvgIlegible, decodificar
    try:
        m = decodificar(datos)
    except TvgIlegible as ex:
        return {}, [f"dibujo ilegible {etiqueta}: {ex}"]
    return por_arte_del_modelo(m, etiqueta, paradas, colores, declaradas)


def por_arte_del_modelo(m: dict, etiqueta: str, paradas=None, colores=None, declaradas=None) -> tuple[dict[str, list[dict]], list[str]]:
    """Formas por arte de un modelo de `sightread.tvg.decodificar` (separado de `cargar_por_arte` para poder probarlo con un modelo armado).
    `declaradas` (PL01): `degradados.paletas_declaradas`; el color de cada id sale de ahi y no de la copia interna del dibujo.
    `colores` (CO01): conjunto de ids de color (16 hex minusculas); solo se emite lo pintado con ellos (relleno o linea); `None` = todo."""
    from sightread.tvg import a_svg
    avisos: list[str] = []
    m0 = m
    m = D.modelo_con_paleta_declarada(m, declaradas)
    avisos += _avisos_pl02(m0, m, declaradas, etiqueta)
    m2, claves = _centinelas(m, todos=colores is not None)
    if paradas is not None and not callable(paradas):
        mapa = paradas
        paradas = mapa.get
    ctx = _Ctx(claves, paradas, m.get("tgco", {}), colores, m["paleta"])
    raiz = ET.fromstring(a_svg(m2))
    por_arte: dict[str, list[dict]] = {}
    for g in raiz.iter(_SVG + "g"):
        arte = g.get("id")
        if arte:
            formas = _formas_de(g, etiqueta, avisos, ctx)
            if formas:
                por_arte[arte] = formas
    avisos += D.avisos_residuales(m.get("avisos", []), etiqueta, ctx.texturas)
    T.avisos_del_dibujo(ctx.texturas_dibujadas, ctx.trazos, etiqueta, avisos)
    return por_arte, avisos


def _avisos_pl02(original: dict, resuelto: dict, declaradas, etiqueta: str) -> list[str]:
    """PL02: el id 3 se resuelve por paleta como cualquier otro id; lo que la medicion no cubrio se avisa (nunca se calla): una paleta de ELEMENTO con el id 3,
    el id 3 como TRAZO (lapiz) y un alfa distinto de 255. Solo si el dibujo usa el id."""
    como_relleno = como_trazo = False
    for arte in original.get("artes", {}).values():
        for capa in arte["capas"]:
            for t in capa["trazos"]:
                e = t["estilo"]
                como_relleno = como_relleno or _ID_DEFECTO in (e["izq"], e["der"])
                como_trazo = como_trazo or (e["lapiz"] == _ID_DEFECTO and not e["invisible"])
    if not (como_relleno or como_trazo):
        return []
    avisos = []
    if _ID_DEFECTO in getattr(declaradas, "del_elemento", ()):
        avisos.append(f"PL02: dibujo {etiqueta}: el id 3 viene de una paleta de elemento: no esta medido (se resuelve como cualquier otro id, GR08)")
    if como_trazo:
        avisos.append(f"PL02: dibujo {etiqueta}: el id 3 pinta un trazo: no esta medido (el color sale de la paleta como en un relleno; sin paleta, negro opaco)")
    rgba = (resuelto["paleta"].get(_ID_DEFECTO) or {}).get("rgba")
    if rgba is not None and rgba[3] != 255:
        avisos.append(f"PL02: dibujo {etiqueta}: el id 3 con alfa {rgba[3]} no esta medido")
    return avisos


def _relleno_especial(p, info, etiqueta: str, avisos: list[str], ctx: _Ctx):
    """Relleno con un color centinela: degradado (GR01-GR02, GR05) o textura (GR07). Devuelve el nodo `shape` o `None` (con aviso o cuenta)."""
    tipo, cid = info
    if tipo == "textura":
        return _relleno_textura(p, cid, etiqueta, avisos, ctx)
    fila = ctx.paradas(cid) if ctx.paradas is not None else None
    entrada = ctx.paleta.get(cid) or {}
    tcgc = D.tcgc_de_sightread(entrada.get("degradado"))                                    # GR08: tipo y paradas que el .tvg lleva en su paleta embebida
    if fila is None:
        fila = entrada.get("fila")                                     # GR08: la paleta declarada o el archivo con el nombre registrado en el .tvg
    if fila is None and tcgc is not None:
        fila = D.fila_de_tcgc(cid, tcgc)                               # GR08: ninguna paleta la define: vale el TCGC del .tvg
    elif fila is not None and tcgc is not None and D.tcgc_difiere(fila, tcgc):
        aviso = f"GR08: dibujo {etiqueta}: el degradado {cid} de la paleta difiere del TCGC del .tvg: manda la paleta (no esta medido con la fila escrita en el .tvg)"
        if aviso not in avisos:
            avisos.append(aviso)
    if fila is None:
        avisos.append(f"dibujo {etiqueta}: degradado {cid} sin paradas en las paletas declaradas de la escena: se omite la forma")
        return None
    k = ctx.usos.get(cid, 0)
    ctx.usos[cid] = k + 1
    ctx.degradados_vistos.add(cid)
    matriz = D.matriz_del_relleno(ctx.tgco.get(cid), k, cid, etiqueta, avisos)           # GR05b
    leido = D.paradas_de_fila(fila, etiqueta, avisos)
    if leido is None:
        return None
    return D.forma_degradada(p.get("d"), p.get("fill-rule") or "nonzero", leido[0], leido[1], etiqueta, avisos, matriz)


def _relleno_textura(p, cid: str, etiqueta: str, avisos: list[str], ctx: _Ctx):
    """TX02-TX04: relleno con una textura de la paleta: grupo con la imagen (filtro por eje, colocada por el `TGCO` completo y en mosaico si la fila dice `Tile`) y el recorte
    por la forma. La imagen sale del `.tga` de la paleta o, sin el, del `TCTC` (`texturas.elegir_imagen`).
    `None` si no hay imagen legible (cuenta para el aviso de GR07) o el `TGCO` no permite colocarla (aviso propio)."""
    tex, mosaico = T.elegir_imagen(ctx.paleta.get(cid), cid, etiqueta, avisos)
    if tex is None:
        ctx.texturas += 1
        return None
    k = ctx.usos.get(cid, 0)
    ctx.usos[cid] = k + 1
    matriz = T.matriz_del_relleno(ctx.tgco.get(cid), k, cid, etiqueta, avisos)
    if matriz is None:
        return None
    ctx.texturas_dibujadas[cid] = ctx.texturas_dibujadas.get(cid, 0) + 1
    return T.nodo(p.get("d"), p.get("fill-rule") or "nonzero", cid, tex, matriz, ctx.fuentes_textura, etiqueta, avisos, mosaico)


def _formas_de(grupo, etiqueta: str, avisos: list[str], ctx: _Ctx) -> list[dict]:
    formas: list[dict] = []
    for p in grupo.iter(_SVG + "path"):
        d = p.get("d")
        if not d:
            continue
        nodo: dict = {"type": "shape", "geometry": {"path": d}}
        fill, stroke = p.get("fill"), p.get("stroke")
        if fill and fill != "none":
            info = ctx.info(fill)
            if info is not None and not ctx.elegido(info[1]):             # CO01: pintado con un color fuera de la lista: no se dibuja
                if info[0] in ("degradado", "textura"):
                    ctx.usos[info[1]] = ctx.usos.get(info[1], 0) + 1       # la matriz TGCO se asocia por orden de aparicion: el relleno quitado cuenta
            elif info is not None and info[0] in ("degradado", "textura"):
                nodo = _relleno_especial(p, info, etiqueta, avisos, ctx)
                if nodo is not None:
                    formas.append(nodo)
                continue
            else:
                c = _color(ctx.real(fill, info), p.get("fill-opacity"))
                if c is None:
                    avisos.append(f"dibujo {etiqueta}: relleno no solido {fill!r}; se omite la forma")
                    continue
                nodo["fill"] = {"paint": {"type": "solid", "color": c}, "rule": p.get("fill-rule") or "nonzero"}
        if stroke and stroke != "none":
            info = ctx.info(stroke)
            c = _color(ctx.real(stroke, info), p.get("stroke-opacity"))
            try:
                ancho = float(p.get("stroke-width") or 0)
            except ValueError:
                ancho = 0.0
            if info is not None and not ctx.elegido(info[1]):             # CO01: la linea pintada con un color fuera de la lista tampoco
                pass
            elif info is not None and info[0] in ("degradado", "textura"):
                avisos.append(f"GR05: dibujo {etiqueta}: trazo con {info[0]} {info[1]}: no esta medido (en Harmony el trazo con degradado no se pudo crear); se omite el trazo")
            elif c is None:
                avisos.append(f"dibujo {etiqueta}: trazo no solido {stroke!r}; se omite el trazo")
            elif ancho > 0:
                ctx.trazos = True
                # LN01: el borde de una linea tiene el perfil de linea (caja (*) gaussiano de sigma fijo en px de salida); el relleno no lo lleva
                nodo["stroke"] = {"paint": {"type": "solid", "color": c}, "width": ancho,
                                  "cap": p.get("stroke-linecap") or "butt", "join": p.get("stroke-linejoin") or "miter", "profile": "line"}
        if "fill" in nodo or "stroke" in nodo:
            formas.append(nodo)
    return formas
