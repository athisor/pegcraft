"""Degradados del paso 3d y 5b: GR01 (marco), GR02 (paradas), GR03 (media celda), GR04 (solidario con la forma), GR05b (matriz propia), GR05 y GR07 (limites, avisos).

Reglas medidas en Harmony con escenas sinteticas (entrega de Sala A del paso 3d). Lo que `scene_ir` ya dice (§3.2: interpolacion sin
premultiplicar, extension *pad*) no se repite aqui: el traductor solo escribe paradas RGBA tal cual y el degradado canonico.

  GR01  marco por omision = caja de TODOS los puntos del contorno (los de control Bezier incluidos).
        lineal: `t = (u - x0) / w`; radial: elipse de centro la caja y semiejes `w/2`, `h/2`.
        Se expresa con el contrato sin tocarlo: la forma lleva `transform = marco` y su geometria va en coordenadas normalizadas
        `((u - ox) / xx, (v - oy) / yy)`; el degradado es el canonico (`linear (0,0)->(1,0)`, `radial (0,0) r=1`).
  GR02  paradas RGBA sin premultiplicar, *pad*, cortes duros (dos paradas en el mismo `offset`), hasta 8 paradas: lo que sobra se avisa y se descarta.
  GR03  Harmony muestrea el degradado media celda atras, en el marco del objeto (no en el centro del pixel). `scene_ir` muestrea en el centro:
        se corren los puntos del degradado `delta = B^-1 . (-o)` con `o = -0,5 (n_u + n_v)`, la suma de los vectores unitarios (en el lienzo, `y` abajo)
        de las imagenes de los ejes `+u` y `+v` del dibujo. La geometria no se mueve. Depende de la matriz del dibujo al lienzo: se aplica al emitir.
  GR04  el degradado es solidario con la forma: escala, giro y espejo del PEG (y del READ) llegan solos por la cadena de transformaciones.
        `skew` no esta medido: aviso.
  GR05b la matriz propia del degradado en el `.tvg` (el `TGCO = (xx, xy, yx, yy, ox, oy)`, en unidades del dibujo, `y` hacia arriba) manda sobre el marco por
        omision de GR01: `p = (u, v) M + o` con `M = [[xx, xy], [yx, yy]]` (cada FILA es un eje); lineal `t = u`, radial `t = |(u, v)|`. Se expresa con el
        contrato sin tocarlo: la forma lleva `transform = [xx, xy, yx, yy, ox, oy]` (el `TGCO` tal cual, en el orden de scene_ir) y su geometria va en
        coordenadas `(u, v) = (p - o) M^-1`; el degradado es el canonico. Una unidad del dibujo mide `fieldChart / 1875 * ky` mu, que la cadena de
        transformaciones lleva a px (0,288 px a 1920x1080 con `fieldChart` 12): no se escribe ninguna constante. Fuente: Harmony (render), ajuste sobre
        dibujos existentes; sin escena sintetica: la API de `-batch` no gira el marco (paso 5f, regla ABIERTA: ver docs/informes/paso-5f-r14-co01.md). Sin medir (aviso): sesgo (filas no ortogonales), espejo (`det < 0`), el criterio de
        asociacion de una matriz a su relleno (aqui: por orden de aparicion) y el trazo con degradado (se omite el trazo, GR05).
  GR08  de donde sale el tipo y las paradas de un relleno cuyo id no es un color solido: la fila de la paleta del ELEMENTO, luego las de la escena en el orden de
        `PALETTE_LIST` (la primera gana), luego un archivo de `palette-library` de la escena con el nombre de paleta que el `.tvg` registra para el id (aunque no este
        declarado) y, por ultimo, el registro `TCGC` de la paleta embebida del `.tvg` (tipo y paradas). La fila gana ENTERA (tipo, paradas, alfa; una fila `Solid`
        da un color solido). Con la fila resuelta, el color es el de GR01 a GR05b. Las posiciones fuera de 0..100 % se conservan (`Paradas.eje`: el eje del degradado
        se estira; `scene_ir` pide offsets de 0 a 1). Sin medir (aviso): mas de 8 paradas, un degradado sin matriz `TGCO` y un `TCGC` distinto de la fila.
  GR07  `tGTB` de 29 B y texturas: solo aviso con cuenta, sin implementar.
  TX01  texto (`TGND`): vive en la capa de linea y en el banco no llega al render: no se dibuja; un solo aviso por escena con la cuenta (`hornear`).

Solo biblioteca estandar y la API publica de `sightread.plt` (la paleta con las paradas) y `sightread.tvg` (via `formas.py`).
"""
from __future__ import annotations

import math
import re
from pathlib import Path

from . import afin

MAX_PARADAS = 8                      # GR02: el color de paleta guarda 8 paradas
TOL_IDENTIDAD = 1e-6
_TOKEN = re.compile(r"[MLCZ]|-?\d+(?:\.\d+)?(?:[eE][-+]?\d+)?")
_ARIDAD = {"M": 1, "L": 1, "C": 3, "Z": 0}      # puntos por comando (lo que emite `sightread.tvg.a_svg`)


# ---------------------------------------------------------------------------------------------------- rutas y marco (GR01)
def leer_ruta(d: str):
    """Ruta SVG `M/L/C/Z` (la de `a_svg`) -> lista de `(comando, [(x, y), ...])`; `None` si trae algo que no es eso."""
    cmds, cmd, nums = [], None, []
    for tok in _TOKEN.findall(d):
        if tok in _ARIDAD:
            if cmd is not None and nums:
                return None
            cmd, nums = tok, []
            if tok == "Z":
                cmds.append(("Z", []))
            continue
        if cmd is None or cmd == "Z":
            return None
        nums.append(float(tok))
        if len(nums) == 2 * _ARIDAD[cmd]:
            cmds.append((cmd, list(zip(nums[0::2], nums[1::2]))))
            nums = []
    if nums:
        return None
    return cmds


def todos_los_puntos(cmds):
    """GR01: los puntos del contorno son los extremos Y los de control de las curvas (no el recorrido real de la curva)."""
    return [p for _c, pts in cmds for p in pts]


def caja(puntos):
    xs, ys = [p[0] for p in puntos], [p[1] for p in puntos]
    return min(xs), min(ys), max(xs), max(ys)


def marco(tipo: str, caja_):
    """GR01: `(ox, oy, xx, yy)` del marco por omision de un contorno de caja `(x0, y0, x1, y1)`. `None` si la caja es degenerada para ese tipo."""
    x0, y0, x1, y1 = caja_
    w, h = x1 - x0, y1 - y0
    if tipo == "linear":                 # t = (u - ox) / xx; yy no interviene (se deja igual a xx, como lo lee Harmony)
        return (x0, (y0 + y1) / 2.0, w, w) if w > 0 else None
    return ((x0 + x1) / 2.0, (y0 + y1) / 2.0, w / 2.0, h / 2.0) if w > 0 and h > 0 else None


def _num(v: float) -> str:
    return "%.9g" % v


def ruta_normalizada(cmds, m) -> str:
    """La ruta en las coordenadas del marco `((u - ox) / xx, (v - oy) / yy)`."""
    ox, oy, xx, yy = m
    partes = []
    for c, pts in cmds:
        partes.append(c)
        for x, y in pts:
            partes.append(_num((x - ox) / xx))
            partes.append(_num((y - oy) / yy))
    return " ".join(partes)


def ruta_en_marco(cmds, matriz) -> str:
    """GR05b: la ruta en las coordenadas `(u, v) = (p - o) M^-1` del marco con matriz `(xx, xy, yx, yy, ox, oy)` (`M` singular: no se llama)."""
    xx, xy, yx, yy, ox, oy = matriz
    det = xx * yy - xy * yx
    partes = []
    for c, pts in cmds:
        partes.append(c)
        for x, y in pts:
            dx, dy = x - ox, y - oy
            partes.append(_num((dx * yy - dy * yx) / det))
            partes.append(_num((-dx * xy + dy * xx) / det))
    return " ".join(partes)


def es_identidad(m) -> bool:
    return all(abs(v - i) <= TOL_IDENTIDAD for v, i in zip(m, (1.0, 0.0, 0.0, 1.0, 0.0, 0.0)))


def matriz_del_relleno(mats, k: int, cid: str, etiqueta: str, avisos: list[str]):
    """GR05b: matriz `TGCO` del relleno numero `k` (0, 1, ...; orden de aparicion en el dibujo) con el degradado `cid`, o `None` (marco por omision de GR01).

    `mats` = las matrices de `cid` en el `.tvg` (`modelo["tgco"][cid]`: una por relleno). La identidad (lo que escribe `tvg_minimo`) cuenta como «sin matriz».
    El criterio de asociacion por orden no esta medido (en los casos medidos las instancias se separaban por region): con mas de una matriz se avisa."""
    mats = [tuple(float(v) for v in m) for m in (mats or [])]

    def avisa(texto: str) -> None:
        if texto not in avisos:
            avisos.append(texto)
    if not mats:
        avisa(f"GR08: dibujo {etiqueta}: el degradado {cid} no trae matriz TGCO: se usa el marco por omision de GR01 (no esta medido para un .tvg de Harmony)")
        return None
    if len(mats) == 1:                                               # una sola matriz: vale para todos los rellenos de ese color
        m = mats[0]
        if k >= 1 and not es_identidad(m):
            avisa(f"GR05b: dibujo {etiqueta}: el degradado {cid} trae una sola matriz y se usa en todos sus rellenos (el criterio de asociacion no esta medido)")
    elif k >= len(mats):
        avisa(f"GR05b: dibujo {etiqueta}: el relleno {k + 1} con el degradado {cid} no tiene matriz propia (el .tvg trae {len(mats)}): se usa el marco por omision (GR01)")
        return None
    else:
        avisa(f"GR05b: dibujo {etiqueta}: {len(mats)} matrices para el degradado {cid}: se asocian a los rellenos por orden de aparicion (el criterio no esta medido)")
        m = mats[k]
    if es_identidad(m):
        return None
    xx, xy, yx, yy = m[:4]
    det = xx * yy - xy * yx
    n1, n2 = math.hypot(xx, xy), math.hypot(yx, yy)
    if not all(math.isfinite(v) for v in m) or n1 < 1e-12 or n2 < 1e-12 or abs(det) < 1e-9 * n1 * n2:
        avisa(f"GR05b: dibujo {etiqueta}: la matriz {tuple(round(v, 6) for v in m)} del degradado {cid} es singular: se usa el marco por omision (GR01)")
        return None
    if abs(xx * yx + xy * yy) > 1e-3 * n1 * n2:
        avisa(f"GR05b: dibujo {etiqueta}: la matriz del degradado {cid} tiene sesgo (filas no ortogonales): no esta medido")
    if det < 0:
        avisa(f"GR05b: dibujo {etiqueta}: la matriz del degradado {cid} tiene espejo (determinante negativo): no esta medido")
    return m


# ---------------------------------------------------------------------------------------------------- paradas (GR02)
def paradas_de_fila(fila: dict, etiqueta: str, avisos: list[str]):
    """Fila `Gradient` de una `.plt` (`sightread.plt`) -> `(tipo, stops de scene_ir)`; `None` (con aviso) si no se entiende.

    Las posiciones de la paleta van de 0 a 100; los colores RGBA, tal cual (sin premultiplicar). Hasta `MAX_PARADAS`."""
    extra = (fila.get("extra") or "").strip().lower()
    if extra.startswith("linear"):
        tipo = "linear"
    elif extra.startswith("radial"):
        tipo = "radial"
    else:
        avisos.append(f"dibujo {etiqueta}: degradado {fila['id']} de tipo {fila.get('extra')!r} (solo Linear y Radial estan medidos): se omite la forma")
        return None
    paradas = list(fila.get("paradas") or [])
    if not paradas:
        avisos.append(f"dibujo {etiqueta}: degradado {fila['id']} sin paradas: se omite la forma")
        return None
    if len(paradas) > MAX_PARADAS:
        avisos.append(f"GR02: degradado {fila['id']} con {len(paradas)} paradas: Harmony guarda {MAX_PARADAS}; se descartan las {len(paradas) - MAX_PARADAS} ultimas")
        paradas = paradas[:MAX_PARADAS]
    ordenadas = sorted(paradas, key=lambda p: p[0])
    if ordenadas != paradas:
        avisos.append(f"GR02: las paradas del degradado {fila['id']} no vienen ordenadas por posicion: se ordenan (orden estable)")
    pos = [p / 100.0 for p, _ in ordenadas]
    cols = [tuple(c) for _, c in ordenadas]
    eje = (0.0, 1.0)
    if pos[0] < 0.0 or pos[-1] > 1.0:                                     # GR08: las posiciones fuera de 0..100 % se conservan
        if tipo == "radial":                                              # `t >= 0`: lo que queda antes del centro no se ve; el color en 0 se interpola
            pos, cols = _desde_cero(pos, cols)
            if pos[-1] > 1.0:
                eje = (0.0, pos[-1])
        else:
            a, b = pos[0], pos[-1]
            eje = (a, b) if b - a > 1e-9 else (a - 0.5, a + 0.5)
        stops = Paradas({"offset": max(0.0, min(1.0, (p - eje[0]) / (eje[1] - eje[0]))), "color": "#%02x%02x%02x%02x" % c} for p, c in zip(pos, cols))
    else:
        stops = Paradas({"offset": p, "color": "#%02x%02x%02x%02x" % c} for p, c in zip(pos, cols))
    stops.eje = eje
    return tipo, stops


class Paradas(list):
    """Paradas de `scene_ir` (`offset` de 0 a 1, sin decrecer). `eje = (a, b)`: la posicion de la paleta (fraccion, 100 % = 1) que ocupa el offset 0 y la que ocupa el 1;
    `(0, 1)` salvo que la paleta traiga posiciones fuera de 0..100 % (GR08): entonces `forma_degradada` estira el eje del degradado."""
    eje = (0.0, 1.0)


def _desde_cero(pos: list[float], cols: list[tuple]):
    """Recorta las paradas en `t = 0` (el radial no tiene `t` negativo): quita las anteriores y pone en 0 el color interpolado (sin premultiplicar)."""
    if pos[0] >= 0.0:
        return pos, cols
    j = next((i for i, p in enumerate(pos) if p >= 0.0), None)
    if j is None:
        return [0.0], [cols[-1]]
    if pos[j] == 0.0:
        return pos[j:], cols[j:]
    f = -pos[j - 1] / (pos[j] - pos[j - 1])
    c0 = tuple(int(round(x + (y - x) * f)) for x, y in zip(cols[j - 1], cols[j]))
    return [0.0] + pos[j:], [c0] + cols[j:]


def paletas_declaradas(xstage, carpeta: str, lista=None) -> dict:
    """PL01: `{id_hex16: fila}` (`Solid`, `Gradient` o `Texture`, como las da `sightread.plt`) de las paletas DECLARADAS de la escena y de su elemento
    `carpeta`: la de la escena gana sobre la del elemento y, entre paletas del mismo ambito, la primera (PLT-v0 §7). Una paleta no declarada o sin archivo
    no se carga (PLT-v0 §5). Es la fuente del color de un id de relleno: la copia de paleta que el `.tvg` lleva por dentro solo vale para un id que ninguna
    paleta declarada define. `lista`: `sightread.plt.paletas(xstage)` ya hecho (la cache entre fotogramas lo reutiliza para todos los elementos)."""
    from sightread import plt as _plt
    de_escena: dict = {}
    de_elemento: dict = {}
    sin_declarar = []
    for p in (_plt.paletas(xstage) if lista is None else lista):
        if p["archivo"] is None:
            continue
        if not p["declarada"]:
            if p["ambito"] == "escena":                                       # GR08: el .tvg puede nombrar una paleta que nadie declara
                sin_declarar.append((str(p["clave"]).lower(), p["archivo"]))
            continue
        if p["ambito"] != "escena" and p["ambito"] != f"elemento:{carpeta}":
            continue
        try:
            pal = _plt.leer(Path(p["archivo"]).read_bytes())
        except (OSError, _plt.PaletaIlegible):
            continue
        destino = de_escena if p["ambito"] == "escena" else de_elemento
        for c in pal.colores():
            if c["tipo"] == "Texture":
                c = {**c, "archivo": p["archivo"]}                                 # TX04: el .tga de la imagen vive junto a esta paleta (<paleta>_textures)
            destino.setdefault(c["id"], c)
    out = Declaradas(sin_declarar=sin_declarar)
    out.del_elemento = frozenset(de_elemento)                                 # PL02: los ids que define una paleta del elemento (el id 3 ahi no esta medido)
    for cid in [*de_escena, *(k for k in de_elemento if k not in de_escena)]:
        e, el = de_escena.get(cid), de_elemento.get(cid)
        if e is not None and el is not None and "Gradient" in (e["tipo"], el["tipo"]):
            out[cid] = el                                                     # GR08 (medido con degradados): la del elemento gana a la de la escena
        else:
            out[cid] = e if e is not None else el                             # PL01: la de la escena gana
    return out


class Declaradas(dict):
    """`{id: fila}` de `paletas_declaradas`, mas las paletas de la escena que existen y no se declaran (`sin_declarar`) para la busqueda por nombre de GR08."""

    def __init__(self, *a, sin_declarar=()):
        super().__init__(*a)
        self.sin_declarar = list(sin_declarar)
        self._leidas: dict = {}
        self.del_elemento: frozenset = frozenset()
        self.texturas: dict = {}                          # (paleta, id) -> `_tga_de_textura`: un .tga se busca una vez (la cache entre fotogramas lo comparte)

    def fila_por_nombre(self, nombre: str, cid: str):
        """GR08: la fila del id `cid` en el archivo no declarado de la escena que se llama como la paleta registrada en el `.tvg` (sin distinguir mayusculas); o `None`."""
        from sightread import plt as _plt
        clave = (nombre or "").lower()
        if clave.endswith(".plt"):
            clave = clave[:-4]
        for k, ruta in self.sin_declarar:
            if k != clave:
                continue
            if ruta not in self._leidas:
                try:
                    self._leidas[ruta] = _plt.leer(Path(ruta).read_bytes())
                except (OSError, _plt.PaletaIlegible):
                    self._leidas[ruta] = None
            pal = self._leidas[ruta]
            for c in (pal.colores() if pal is not None else ()):
                if c["id"] == cid:
                    return c
        return None


def tcgc_de_sightread(tcgc):
    """GR08: el `TCGC` que expone `sightread` (`{"tipo": "lineal"|"radial", "paradas": [(pos de 0 a 1, rgba)]}`) en la forma interna del horneador
    (`{"tipo": "Linear"|"Radial", "paradas": [(pos en %, rgba)]}`), o `None` si no hay degradado legible (sin `TCGC`, tipo desconocido o cero paradas)."""
    if not tcgc or not tcgc.get("paradas"):
        return None
    tipo = {"lineal": "Linear", "radial": "Radial"}.get(str(tcgc.get("tipo")))
    if tipo is None:
        return None
    return {"tipo": tipo, "paradas": [(p * 100.0, tuple(c)) for p, c in tcgc["paradas"]]}


def fila_de_tcgc(cid: str, tcgc: dict) -> dict:
    """GR08: el registro `TCGC` de la paleta embebida del `.tvg` (`sightread.tvg`: `{"tipo", "paradas"}`) como una fila `Gradient` de la paleta."""
    return {"tipo": "Gradient", "id": cid, "nombre": "TCGC", "rgba": None, "extra": tcgc["tipo"], "paradas": list(tcgc["paradas"]), "origen": "TCGC"}


def tcgc_difiere(fila: dict, tcgc: dict) -> bool:
    """GR08: la fila de la paleta no es la que el `.tvg` lleva en su `TCGC` (tipo, numero, posicion a 0,1 % y color)."""
    if str(fila.get("extra") or "").strip().lower() != tcgc["tipo"].lower() or len(fila["paradas"]) != len(tcgc["paradas"]):
        return True
    return any(abs(p[0] - q[0]) > 0.1 or tuple(p[1]) != tuple(q[1])
               for p, q in zip(sorted(fila["paradas"], key=lambda x: x[0]), sorted(tcgc["paradas"], key=lambda x: x[0])))


def paradas_de_paleta(xstage, carpeta: str) -> dict:
    """`{id_hex16: fila Gradient}` de las paletas declaradas de la escena y de su elemento `carpeta` (la de la escena gana; luego la primera, PLT-v0 §7)."""
    return solo_degradados(paletas_declaradas(xstage, carpeta))


def solo_degradados(declaradas: dict) -> dict:
    """Las filas `Gradient` de lo que devuelve `paletas_declaradas`."""
    return {cid: c for cid, c in declaradas.items() if c["tipo"] == "Gradient"}


_TGAS: dict = {}                       # (archivo .tga, mtime_ns, tamano) -> imagen; en orden de uso, acotado por bytes
TGAS_MAX_BYTES = 512 * 1024 * 1024


def limpiar_texturas() -> None:
    _TGAS.clear()


def _tga_de_textura(archivo_plt, cid: str):
    """TX04: `(imagen, error)` del `.tga` de la textura `cid` junto a la paleta `archivo_plt` (`sightread.plt.textura`): `(None, None)` si la paleta no se conoce o no
    hay archivo; `(None, motivo)` si el archivo existe y no se lee. Se lee una vez por archivo y version (las texturas de produccion pesan decenas de MB)."""
    if archivo_plt is None:
        return None, None
    from sightread import plt as _plt
    try:
        f = _plt.archivo_textura(archivo_plt, cid)
        if f is None:
            return None, None
        st = f.stat()
        clave = (str(f), st.st_mtime_ns, st.st_size)
        imagen = _TGAS.pop(clave, None)
        if imagen is None:
            img = _plt.leer_tga(f.read_bytes())
            imagen = {"ancho": img["ancho"], "alto": img["alto"], "rgba": img["rgba"]}
            total = len(imagen["rgba"]) + sum(len(v["rgba"]) for v in _TGAS.values())
            while _TGAS and total > TGAS_MAX_BYTES:                  # sale lo usado hace mas tiempo, no la cache entera
                total -= len(_TGAS.pop(next(iter(_TGAS)))["rgba"])
        _TGAS[clave] = imagen                                        # al final del diccionario: lo mas reciente
        return imagen, None
    except (OSError, _plt.TgaIlegible) as ex:
        return None, str(ex)


def modelo_con_paleta_declarada(modelo: dict, declaradas: dict | None) -> dict:
    """PL01: copia de `modelo` (de `sightread.tvg.decodificar`) cuya paleta se resuelve por las paletas DECLARADAS (`paletas_declaradas`) y no por la copia
    interna del `.tvg`: cada id que una paleta declarada define toma su tipo y su color de ella (`Solid` -> solido con su RGBA, `Gradient` -> degradado,
    `Texture` -> textura), tambien si el dibujo no lo traia; un id que ninguna declarada define conserva el de la copia interna (el modelo original no se toca)."""
    por_nombre = getattr(declaradas, "fila_por_nombre", None)
    if not declaradas and por_nombre is None:
        return modelo
    paleta = dict(modelo["paleta"])

    def aplica(cid: str, fila: dict, previo: dict) -> None:
        base = {"nombre": fila["nombre"] if "nombre" in fila else previo.get("nombre", ""), "paleta": previo.get("paleta", "")}
        if "degradado" in previo:
            base["degradado"] = previo["degradado"]                           # GR08: el TCGC del .tvg viaja con el id (fallback y aviso)
        if "textura" in previo:
            base["textura"] = previo["textura"]                               # TX02: la imagen del TCTC del .tvg viaja con el id (la paleta declarada solo dice que es textura)
        if fila["tipo"] == "Solid" and fila.get("rgba") is not None:
            paleta[cid] = {**base, "rgba": tuple(fila["rgba"]), "tipo": "solido"}
        elif fila["tipo"] == "Gradient":
            paleta[cid] = {**base, "rgba": None, "tipo": "degradado", "fila": fila}
        elif fila["tipo"] == "Texture":
            memo = getattr(declaradas, "texturas", None)
            clave = (fila.get("archivo"), cid)
            leida = None if memo is None else memo.get(clave)
            if leida is None:
                leida = _tga_de_textura(*clave)
                if memo is not None:
                    memo[clave] = leida
            tga, error = leida
            paleta[cid] = {**base, "rgba": None, "tipo": "textura", "fila_texture": True, "modo": fila.get("extra"), "textura_tga": tga, "tga_error": error}   # TX04

    for cid, fila in (declaradas or {}).items():
        aplica(cid, fila, paleta.get(cid, {}))
    if por_nombre is not None:                                                # GR08: despues de las declaradas y antes del TCGC
        for cid, previo in modelo["paleta"].items():
            if cid not in (declaradas or {}) and previo.get("tipo") == "degradado":
                fila = por_nombre(previo.get("paleta", ""), cid)
                if fila is not None:
                    aplica(cid, fila, previo)
    return {**modelo, "paleta": paleta}


# ---------------------------------------------------------------------------------------------------- la forma con degradado
def forma_degradada(d: str, regla: str, tipo: str, stops: list[dict], etiqueta: str, avisos: list[str], matriz=None):
    """Un `<path>` relleno con un degradado -> nodo `shape` de `scene_ir` (degradado canonico), o `None` con aviso.

    Sin `matriz`: marco por omision de la caja del contorno (GR01). Con `matriz = (xx, xy, yx, yy, ox, oy)` (GR05b, ya validada con `matriz_del_relleno`):
    el marco es esa matriz."""
    cmds = leer_ruta(d)
    pts = todos_los_puntos(cmds) if cmds else []
    if not pts:
        avisos.append(f"dibujo {etiqueta}: contorno con degradado que no se puede leer: se omite la forma")
        return None
    if sum(1 for c, _ in cmds if c == "M") > 1 and matriz is None:
        avisos.append(f"GR01: dibujo {etiqueta}: un mismo degradado en varios contornos: el marco es la caja del conjunto (un marco por contorno no esta medido)")
    a, b = getattr(stops, "eje", (0.0, 1.0))                                # GR08: el eje se estira si hay posiciones fuera de 0..100 %
    if tipo == "linear":
        paint = {"type": "linear", "x1": a, "y1": 0.0, "x2": b, "y2": 0.0, "stops": [dict(s) for s in stops]}
    else:
        paint = {"type": "radial", "cx": 0.0, "cy": 0.0, "r": b, "stops": [dict(s) for s in stops]}
    if matriz is not None:                                                  # GR05b: p = (u, v) M + o
        xx, xy, yx, yy, ox, oy = matriz
        return {"type": "shape", "transform": [xx, xy, yx, yy, ox, oy], "geometry": {"path": ruta_en_marco(cmds, matriz)},
                "fill": {"paint": paint, "rule": regla or "nonzero"}}
    m = marco(tipo, caja(pts))
    if m is None:
        avisos.append(f"GR01: contorno con degradado de caja degenerada en dibujo {etiqueta} ({tipo}): se omite la forma")
        return None
    ox, oy, xx, yy = m
    return {"type": "shape", "transform": [xx, 0.0, 0.0, yy, ox, oy], "geometry": {"path": ruta_normalizada(cmds, m)},
            "fill": {"paint": paint, "rule": regla or "nonzero"}}


def es_degradado(forma: dict) -> bool:
    fill = forma.get("fill") or {}
    return (fill.get("paint") or {}).get("type") in ("linear", "radial")


# ---------------------------------------------------------------------------------------------------- media celda (GR03) y cadena (GR04)
def media_celda(px):
    """GR03: `(o_img, ortogonales)`. `o_img = -0,5 (n_u + n_v)` (lienzo, `y` abajo) con `n_u`, `n_v` los unitarios de las imagenes de los ejes `+u`, `+v`
    del dibujo (columnas de la parte lineal de `px`, la matriz dibujo -> lienzo). El punto de muestra de un pixel es `centro + o_img`.
    `None` si algun eje se aplasta."""
    (a, c, _e), (b, d, _f) = px
    lu, lv = math.hypot(a, b), math.hypot(c, d)
    if lu < 1e-12 or lv < 1e-12:
        return None
    nu, nv = (a / lu, b / lu), (c / lv, d / lv)
    o = (-0.5 * (nu[0] + nv[0]), -0.5 * (nu[1] + nv[1]))
    return o, abs(nu[0] * nv[0] + nu[1] * nv[1]) < TOL_IDENTIDAD


def con_media_celda(forma: dict, px, avisos: list[str], ruta: str = ""):
    """Copia de `forma` (sin tocar la original, que es cache) con los puntos del degradado corridos `delta = B^-1 (-o_img)`, `B` = `px . T`
    (`T` = la parte lineal del `transform` de la forma: del marco normalizado al dibujo). La geometria no se mueve. Sin degradado (o con un `px` aplastado) devuelve `forma`."""
    if not es_degradado(forma):
        return forma
    mc = media_celda(px)
    inv = afin.inversa(px)
    if mc is None or inv is None:
        return forma
    o, ortogonales = mc
    if not ortogonales:
        aviso = f"GR04: los ejes del dibujo llegan sesgados al lienzo{' en ' + ruta if ruta else ''}: el sesgo (skew) no esta medido; se usa la misma media celda"
        if aviso not in avisos:
            avisos.append(aviso)
    # delta en unidades del dibujo `v = L^-1 (-o_img)`; en el marco `delta_local = T^-1 v` con `T` la parte lineal de la forma (diagonal con GR01; con GR05b, la matriz)
    ta, tb, tc, td = forma["transform"][:4]                         # x' = ta x + tc y ; y' = tb x + td y
    v0, v1 = inv[0][0] * -o[0] + inv[0][1] * -o[1], inv[1][0] * -o[0] + inv[1][1] * -o[1]
    det = ta * td - tb * tc
    dx, dy = (td * v0 - tc * v1) / det, (-tb * v0 + ta * v1) / det
    p = dict(forma["fill"]["paint"])
    if p["type"] == "linear":
        p["x1"], p["y1"], p["x2"], p["y2"] = p["x1"] + dx, p["y1"] + dy, p["x2"] + dx, p["y2"] + dy
    else:
        p["cx"], p["cy"] = p["cx"] + dx, p["cy"] + dy
    nueva = dict(forma)
    nueva["fill"] = {**forma["fill"], "paint": p}
    return nueva


# ---------------------------------------------------------------------------------------------------- GR07: avisos
def avisos_residuales(avisos_lector: list[str], etiqueta: str, texturas: int) -> list[str]:
    """GR07 y TX01: de los avisos del lector (`sightread.tvg`), el texto `TGND` (marca `TX01`, que `hornear` junta) y el `tGTB` de otra forma salen con cuenta; el resto pasa igual."""
    out: list[str] = []
    texto = 0
    perfiles: dict[int, int] = {}
    for a in avisos_lector:
        if a.startswith("capa de texto"):
            texto += 1
            continue
        m = re.match(r"tGTB con forma alternativa \((\d+) B\)", a)
        if m:
            perfiles[int(m.group(1))] = perfiles.get(int(m.group(1)), 0) + 1
            continue
        out.append(f"dibujo {etiqueta}: {a}")
    if texto:
        out.append(f"TX01: dibujo {etiqueta}: {texto} capa(s) de texto (TGND)")                      # `hornear` suma estos avisos en uno por escena
    for tam, n in sorted(perfiles.items()):
        out.append(f"GR07: dibujo {etiqueta}: {n} perfil(es) de grosor tGTB de {tam} B sin interpretar (se usa el ancho constante del lapiz)")
    if texturas:
        out.append(f"GR07: dibujo {etiqueta}: {texturas} forma(s) con relleno de textura sin dibujar (la imagen no se decodifica)")
    return out
