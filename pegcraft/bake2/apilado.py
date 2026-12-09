"""Orden de apilado y recortes de los elementos que llegan a la salida (Z01, Z02, CC01 4; Paso 3b: M01-M04, CU01-CU02, AP01, LS01-LS02, V01-V02, P01).

Cada elemento dibujable (READ, COLOR_CARD) tiene una Z total en mu (suma de la Z de su cadena de PEG, mas su `offset.z` o `offsetZ`) y un
*camino de puertos*: el puerto por el que entra a cada COMPOSITE desde la salida hasta el.

  Z01 1  mayor Z (mas cerca de la camara) va delante;
  Z01 2  a igual Z manda el puerto: el de mayor indice va delante (el puerto 0 es lo de mas atras);
  Z01 3  dos Z que difieren menos que `Z01_TOLERANCIA_EMPATE_MU` estan empatadas;
  Z02    COMPOSITE `compositePassthrough`: sus entradas se ordenan con todas las demas por su propia Z (el camino va primero por el puerto
         exterior y luego por el interior);
  Z02    COMPOSITE bitmap (por omision; cualquier otra cadena): se resuelve primero y entra al exterior como UNA capa cuya Z es la de la
         entrada del puerto de mayor indice (`outputZ = LEFTMOST`, por omision) o de menor indice (`RIGHTMOST`);
  Z02    COMPOSITE apagado: salida vacia.

Recortes (3b). Una capa lleva una lista de `mattes` (modo, fuente) y su resultado es el producto de los factores de alfa (P01: no hay
precedencia entre ellos, el orden no importa):

  M01    puerto 1 de un READ / COLOR_CARD: `inside` (`m`); `INVERT_MATTE_PORT` -> `outside` (`1 - m`). El puerto 0 (padre) no recorta;
  M02    la fuente es un nodo completo (su cadena, su Z, sus propios mattes): una capa `Entrada` con sus propios `mattes`;
  M03    fuente apagada, con VISIBILITY SOFTRENDER = N o sin conectar = AUSENTE (la entrada no se emite, imagen intacta); fuente sin
         nada que dibujar (arte filtrado, fuera de profundidad, AutoPatch sin arte de color) = VACIO (grupo sin hijos, alfa 0);
  M04    `APPLY_MATTE_TO_COLOR` no cambia el render: se ignora;
  CU01   CUTTER: puerto 0 imagen, puerto 1 matte; por omision `outside`, `INVERTED = Y` `inside`; apagado deja pasar el puerto 0;
         sin matte conectado, imagen intacta; solo matte, salida vacia;
  CU02   la Z (y el camino) de la salida de un nodo con matte es la de la imagen: el matte no reordena;
  AP01   AutoPatchModule: sin arte de color en la entrada emite vacio; apagado pasa. Con arte de color: sin medir (aviso, pasa);
  LS01   LAYER_SELECTOR y banderas de arte del READ: solo restan artes; la tarjeta (sin vectores) pasa intacta; apagado pasa;
  LS02   `APPLY_TO_MATTE_PORTS = Y` propaga el filtro a las fuentes de matte aguas arriba; un LS en la ruta del matte siempre filtra;
  V01    VISIBILITY `SOFTRENDER = N` no se dibuja (en la ruta directa de un matte: AUSENTE); apagado pasa;
  V02    apagado: READ, grupo y COMPOSITE vacios; CUTTER, LS, VISIBILITY y AutoPatch pasan; fuente de matte apagada = AUSENTE;
  V02b   un grupo apagado cuyo interior es una cadena pura de 1 entrada a 1 salida (`grupos.analizar`) es TRANSPARENTE: sale la imagen de su entrada, y los
         apagados de los nodos de dentro no cuentan; cualquier otro grupo apagado sigue emitiendo vacio;
  V02c   y solo si su interfaz declara 1 puerto de entrada y 1 de salida, del tipo de la senal (`grupos.analizar`, paso 5k).


Artes y recortes del paso 5a (se cita cada regla en el metodo que la aplica):

  LS01b  COLOR_ART / LINE_ART / OVERLAY / UNDERLAY emiten SOLO su arte (un filtro por arte sobre todo lo que llega, tambien tras un composite o un
         CUTTER); LAYER_SELECTOR por omision = colour + line y sus combinaciones emiten exactamente las artes en Y; las banderas solo restan;
         `FLATTEN = Y` multiplica lo seleccionado por (1 - alfa) de las artes superiores NO seleccionadas (`Entrada.aplanar`, lo resuelve `hornear`);
  AP01b  AutoPatchModule emite el arte de color de su entrada con alfa `alfa_color * (1 - alfa_linea)` (matte `outside` de la linea); su salida ya no es un
         dibujo (AutoPatch -> AutoPatch = vacio);
  CU03   CUTTER sobre un composite bitmap corta el grupo aplanado (una capa, con la Z de `outputZ`); sobre uno passthrough corta cada capa por separado
         conservando su Z; un matte de varias capas es la union de sus alfas.

Efectos de composicion (3c, `apilado_fx.Efectos`): BLEND_MODE_MODULE marca el `blend` de la capa (BM01-BM03); GLOW, GAUSSIANBLUR-PLUGIN, MATTE_BLUR y
BurnIn producen capas con `fx` que `hornear` convierte en nodos de scene_ir (BL01-BL05, GL01-GL04, BI01-BI03); MATTE_RESIZE avisa y pasa (BL06).

Paso 5c: `PEG_APPLY3_V2` antepone el PEG de su puerto 2 a la cadena de la imagen (BMP03, `_peg_apply`) y `COLOR_OVERRIDE_TVG` filtra el dibujo por id de color antes de
apilar (CO01, `_color_override`; la lectura del nodo esta en `coloroverride.py`).
Paso 5e (PA02b, Harmony 24 `-batch`, escenas sinteticas): la cadena A que el Apply antepone no siempre es la del READ de su puerto 0; un READ cuyo puerto 0 no viene de un PEG
hereda la de lo que lo alimenta (`hornear._Contexto.heredada`: otro READ, o un composite por su `outputZ`, atravesando grupos). El apilador no cambia.
Paso 5g (PA02c): un composite solo ofrece sus entradas VIVAS (un READ apagado no cuenta; sin ninguna viva, la cadena heredada es la identidad); en READ -> READ directo el apagado
no corta y un PEG apagado es neutro. El apagado de un grupo no cambia esa cadena: lo que se dibuja con un grupo apagado lo decide V02b (paso 5i), en el apilador.
Paso 5i (V02b): el grupo apagado que es una cadena pura es transparente (`_transparente`: la imagen de su entrada pasa tal cual); si no, emite vacio como en V02.

Lo que no es READ, COLOR_CARD, COMPOSITE ni lo de arriba se cruza por el puerto 0 y se cuenta para avisar (deformadores: paso 4): NINGUN nodo de un tipo sin regla
se cruza sin aviso (`avisos_de_cruce`, con el tipo y cuantos).
Sin dependencias fuera de este paquete: el grafo lo da `sightread.lector.Escena`.
"""
from __future__ import annotations

import functools
from collections import Counter
from dataclasses import dataclass, field, replace
from typing import Callable

from sightread.lector.evaluar import TRANSFORMADORES

from . import artes as A, constantes as K, coloroverride as CO, grupos as GR
from .apilado_fx import Efectos


@dataclass(eq=False)
class Hoja:
    """Un elemento dibujable ya evaluado: `tipo` es `READ` o `COLOR_CARD`; `datos` lo rellena quien construye (`artes`: las que se dibujan)."""
    tipo: str
    ruta: str
    z_mu: float
    datos: dict = field(default_factory=dict)


@dataclass(eq=False)
class Entrada:
    """Una capa del apilado: una hoja, o un COMPOSITE bitmap ya ordenado (`hijos`, de atras hacia adelante).

    `mattes`: lista de `(modo, entradas)`; `entradas` es la fuente completa ordenada de atras hacia adelante (puede estar vacia: matte VACIO, M03).
    `artes`: artes con alguna forma que llegan a esta capa (para AutoPatchModule, AP01)."""
    z: float
    camino: tuple
    ruta: str
    hoja: Hoja | None = None
    hijos: list | None = None
    mattes: list = field(default_factory=list)
    artes: frozenset = frozenset()
    aplanar: bool = False                  # LS01b: algun selector con FLATTEN = Y por encima de esta hoja (lo aplica `hornear.nodo_ir`)
    blend: str = "normal"                  # 3c BM01-BM03: modo de mezcla de scene_ir con el que esta capa se compone sobre lo de debajo
    fx: dict | None = None                 # 3c: capa generada por un efecto (desenfoque, luz, BurnIn); `fx["fuente"]` = capas que alimentan al efecto


@dataclass(frozen=True)
class Ctx:
    """Lo que baja por el grafo desde la salida hacia los READ: filtros de arte de los LAYER_SELECTOR ya cruzados (`None` = todas las artes).

    `artes`: filtro para la imagen que se esta evaluando; `artes_m`: filtro que llega a las fuentes de matte (LS02: solo el de los LS con
    `APPLY_TO_MATTE_PORTS = Y`). `en_matte`: se evalua una fuente de matte; `directa`: sin composites ni recortes de por medio (V01)."""
    artes: frozenset | None = None
    artes_m: frozenset | None = None
    en_matte: bool = False
    directa: bool = False
    aplanar: bool = False                   # LS01b: un selector con FLATTEN = Y esta por encima (solo vale para la imagen, nunca para las fuentes de matte)


class _Ausente(Exception):
    """V01 / M03: la fuente de un matte cuenta como ausente (no como vacia)."""


def _comparar(a: Entrada, b: Entrada) -> int:
    dz = a.z - b.z
    if abs(dz) >= K.Z01_TOLERANCIA_EMPATE_MU:        # Z01 1, 3: decide la Z
        return -1 if dz < 0 else 1
    return (a.camino > b.camino) - (a.camino < b.camino)      # Z01 2: empate -> el puerto mayor va delante


def ordenar(entradas: list[Entrada]) -> list[Entrada]:
    """De atras hacia adelante (el primero se pinta primero), segun Z01. Con tres o mas elementos encadenados dentro de la tolerancia el orden
    depende de la comparacion por pares (no medido, Z01 3 solo midio pares)."""
    return sorted(entradas, key=functools.cmp_to_key(_comparar))


def _artes_de(entradas: list[Entrada]) -> frozenset:
    return frozenset().union(*(e.artes for e in entradas)) if entradas else frozenset()


class Apilador(Efectos):
    """Recorre el grafo desde un nodo de salida y arma las entradas. `hoja_de(ruta, artes)` devuelve la `Hoja` de un READ o COLOR_CARD (o `None`
    si no se dibuja: apagado o sin dibujo en el fotograma); `artes` es el filtro de los LAYER_SELECTOR cruzados (`None` = todas).
    `valor(ruta, clave)` evalua un atributo en el fotograma (columna, `val` o `defaultValue`); lo usan los efectos del paso 3c."""

    def __init__(self, escena, hoja_de: Callable[[str, frozenset | None], Hoja | None], avisos: list[str],
                 valor: Callable[[str, str], object] | None = None, aplicar_peg: Callable[[Hoja, str, str], Hoja] | None = None):
        self.e = escena
        self.hoja_de = hoja_de
        self.aplicar_peg = aplicar_peg          # BMP03: `(hoja, ruta del PEG, ruta del Apply) -> hoja` con el PEG antepuesto; sin el, el Apply se avisa y se cruza
        self.avisos = avisos
        self.valor = valor or (lambda ruta, clave: escena.atributo(ruta, *clave.split("/")))
        self.cruzados: Counter = Counter()      # tipo -> cuantos nodos se cruzaron sin aplicar su efecto
        self._pila: list[str] = []
        self._transparentes: dict[str, int | None] = {}     # V02b: grupo -> puerto de entrada si es una cadena pura (transparente apagado), `None` si no

    def desde_salida(self, salida: str) -> list[Entrada]:
        """Entradas de lo que llega al puerto 0 del nodo de salida, ordenadas de atras hacia adelante."""
        return ordenar(self._puerto(salida, 0, (), Ctx()))

    # ------------------------------------------------------------------
    def _aviso(self, texto: str) -> None:
        if texto not in self.avisos:
            self.avisos.append(texto)

    def _puerto(self, ruta: str, puerto: int, camino: tuple, ctx: Ctx) -> list[Entrada]:
        out: list[Entrada] = []
        for s in self.e.fuentes(ruta, puerto):
            out += self._desde(s[0], camino, ctx)
        return out

    def _apagado(self, ruta: str) -> str | None:
        """V02: `propio` si el nodo esta apagado, `ancestro` si lo esta un grupo que lo contiene (el grupo apagado emite vacio)."""
        n = self.e.nodos.get(ruta)
        if n is None:
            return None
        a = self.e.nodos.get(n.grupo)
        while a is not None:
            if a.apagado:
                return "ancestro"
            a = self.e.nodos.get(a.grupo)
        return "propio" if n.apagado else None

    def _grupo_transparente(self, ruta: str) -> tuple[str, int] | None:
        """V02b: `(grupo, puerto de entrada)` si `ruta` esta dentro de un grupo apagado que es una cadena pura (transparente); `None` si no esta en un grupo apagado
        o si el grupo no es una cadena pura (emite vacio, V02)."""
        g = GR.grupo_apagado_de(self.e, ruta)
        if g is None:
            return None
        if g not in self._transparentes:
            puerto, aviso = GR.analizar(self.e, g)
            self._transparentes[g] = puerto
            if aviso:
                self._aviso(aviso)
        puerto = self._transparentes[g]
        return None if puerto is None else (g, puerto)

    def _transparente(self, grupo: str, puerto: int, camino: tuple, ctx: Ctx) -> list[Entrada]:
        """V02b: un grupo apagado que es una cadena pura deja pasar lo que llega a su entrada. Un cable de transformacion (PEG) no lleva imagen."""
        if grupo in self._pila:
            self.avisos.append(f"ciclo en el grafo de salida en {grupo}: se corta")
            return []
        self._pila.append(grupo)
        try:
            out: list[Entrada] = []
            for s, _ in self.e.fuentes(grupo, puerto):
                if self.e.nodos[s].tipo not in TRANSFORMADORES:
                    out += self._desde(s, camino, ctx)
            return out
        finally:
            self._pila.pop()

    def _desde(self, ruta: str, camino: tuple, ctx: Ctx) -> list[Entrada]:
        n = self.e.nodos.get(ruta)
        if n is None:
            return []
        if ruta in self._pila:
            self.avisos.append(f"ciclo en el grafo de salida en {ruta}: se corta")
            return []
        t = n.tipo
        gt = self._grupo_transparente(ruta)
        if gt is not None:                                               # V02b: dentro de un grupo apagado que es una cadena pura
            return self._transparente(*gt, camino, ctx)
        if t in ("READ", K.CC01_MODULO):
            return self._imagen(ruta, camino, ctx)
        self._pila.append(ruta)
        try:
            if t == "COMPOSITE":
                return self._composite(ruta, camino, ctx)
            if t == "GROUP":                      # grupo sin MULTIPORT_OUT con fuente: no hay nada que seguir
                self.avisos.append(f"grupo {ruta} sin salida conectada: no aporta capas")
                return []
            if t in K.TIPOS_ARTE:                                          # LS01b: COLOR_ART, LINE_ART, OVERLAY, UNDERLAY
                return self._selector_arte(ruta, camino, ctx)
            if t in K.TIPOS_RECORTE:
                return getattr(self, "_" + K.TIPOS_RECORTE[t])(ruta, camino, ctx)
            if t in K.TIPOS_EFECTO:                                       # 3c: blend, glow, desenfoques, BurnIn
                return getattr(self, "_fx_" + K.TIPOS_EFECTO[t])(ruta, camino, ctx)
            # Cualquier otro nodo en el camino de la imagen: se cruza por el puerto 0 y se cuenta (efectos: etapas 3c-3d, sin aplicar).
            self.cruzados[t] += 1
            return self._puerto(ruta, 0, camino, ctx)
        finally:
            self._pila.pop()

    # ------------------------------------------------------------------ imagen con su matte propio (M01, M02)
    def _imagen(self, ruta: str, camino: tuple, ctx: Ctx) -> list[Entrada]:
        h = self.hoja_de(ruta, ctx.artes)
        if h is None:
            return []
        ent = Entrada(h.z_mu, camino, ruta, hoja=h, artes=h.datos.get("artes", frozenset()), aplanar=ctx.aplanar)
        modo = A.MODO_FUERA if A.bandera(self.e, ruta, "INVERT_MATTE_PORT", False) else A.MODO_DENTRO     # M01
        ent.mattes = self._mattes(ruta, 1, modo, ctx)
        return [ent]

    def _mattes(self, ruta: str, puerto: int, modo: str, ctx: Ctx) -> list:
        """`[(modo, entradas)]` con la fuente del `puerto` de `ruta`; `[]` si no hay fuente o esta ausente (M03). La fuente se evalua con su
        propia cadena y atributos (M02), sin heredar el filtro de arte de la imagen salvo el de `artes_m` (LS02)."""
        fuentes = self.e.fuentes(ruta, puerto)
        if not fuentes:
            return []
        for atr in ("MATTE_BLUR", "MATTE_RESIZE"):          # atributo de la imagen (no el nodo, BL05-BL06): sin medir
            v = A.atributo(self.e, ruta, atr)
            if v not in (None, "", "0", "0.0"):
                self._aviso(f"{atr} = {v} en {ruta}: como atributo de la imagen no esta medido (los nodos MATTE_BLUR y MATTE_RESIZE si, BL05-BL06); el matte se usa sin desenfocar ni cambiar de tamano")
        if len(fuentes) > 1:
            self._aviso(f"M01: {len(fuentes)} fuentes en el puerto {puerto} de {ruta}: no medido, se componen juntas como una sola fuente")
        cm = Ctx(artes=ctx.artes_m, artes_m=ctx.artes_m, en_matte=True, directa=True)         # `aplanar` no baja a las fuentes de matte (no medido)
        ents: list[Entrada] = []
        hubo = False
        for s, _ in fuentes:
            if self._apagado(s) is not None or self.e.apagado_efectivo(s):      # M03 / V02: apagada = ausente
                if self._grupo_transparente(s) is not None:
                    self._aviso(f"V02b: la fuente de matte {s} esta en un grupo apagado que es una cadena pura (transparente): como fuente de matte no esta medido, se trata como ausente")
                continue
            try:
                ents += self._desde(s, (), cm)
            except _Ausente:                                                 # V01: VISIBILITY SOFTRENDER = N en su ruta
                continue
            hubo = True
        if not hubo:
            return []
        return [(modo, ordenar(ents))]

    # ------------------------------------------------------------------ nodos de recorte (3b)
    def _pasa(self, ruta: str, camino: tuple, ctx: Ctx) -> list[Entrada] | None:
        """V02: un nodo de transformacion de contenido apagado deja pasar su puerto 0; con un grupo apagado por encima emite vacio.
        `None` = el nodo esta encendido y hay que aplicarlo."""
        a = self._apagado(ruta)
        if a == "ancestro":
            return []
        if a == "propio":
            return self._puerto(ruta, 0, camino, ctx)
        return None

    def _cutter(self, ruta: str, camino: tuple, ctx: Ctx) -> list[Entrada]:
        pasa = self._pasa(ruta, camino, ctx)
        if pasa is not None:
            return pasa                                     # CU01 / V02: apagado = la imagen sin cortar
        ents = self._puerto(ruta, 0, camino, replace(ctx, directa=False))
        if not ents:
            return []                                       # CU01: solo matte (o imagen vacia) = salida vacia
        modo = A.MODO_DENTRO if A.bandera(self.e, ruta, "INVERTED", False) else A.MODO_FUERA       # CU01: polaridad opuesta a la del READ
        mattes = self._mattes(ruta, 1, modo, ctx)
        if not mattes:
            return ents                                     # CU01 / M03: sin matte o matte ausente = imagen intacta
        if len(ents) > 1:                                    # CU03: composite passthrough = cada capa se corta por separado y conserva su Z y su camino
            for e in ents:
                e.mattes = e.mattes + mattes                 # P01: los factores se multiplican; el orden no importa
            return ents
        destino = ents[0]                                    # CU02: la Z y el camino de la salida son los de la imagen; CU03: un composite bitmap llega como UNA capa
        destino.mattes = destino.mattes + mattes
        return [destino]

    def _filtrar(self, ruta: str, camino: tuple, ctx: Ctx, habilitadas: frozenset) -> list[Entrada]:
        """LS01 / LS01b: deja pasar solo `habilitadas` (se cruza con lo que ya filtraron los selectores de aguas abajo y las banderas del READ: solo restan).
        `FLATTEN = Y` marca la imagen para que `hornear` multiplique lo seleccionado por la transparencia de las artes superiores no seleccionadas."""
        propaga = A.bandera(self.e, ruta, "APPLY_TO_MATTE_PORTS", False)          # LS02
        nuevo = replace(ctx, artes=A.interseccion(ctx.artes, habilitadas),
                        artes_m=A.interseccion(ctx.artes_m, habilitadas) if propaga else ctx.artes_m,
                        aplanar=ctx.aplanar or A.bandera(self.e, ruta, "FLATTEN", False))
        return self._puerto(ruta, 0, camino, nuevo)

    def _layer_selector(self, ruta: str, camino: tuple, ctx: Ctx) -> list[Entrada]:
        pasa = self._pasa(ruta, camino, ctx)
        if pasa is not None:
            return pasa                                     # LS01 / V02: apagado = no filtra
        return self._filtrar(ruta, camino, ctx, A.artes_habilitadas(self.e, ruta, A.BANDERAS_LS))      # LS01b: por omision colour + line

    def _selector_arte(self, ruta: str, camino: tuple, ctx: Ctx) -> list[Entrada]:
        """LS01b: COLOR_ART, LINE_ART, OVERLAY y UNDERLAY emiten SOLO su arte. Dos selectores distintos en cadena dan vacio (interseccion vacia),
        el mismo dos veces pasa, y una bandera del READ en N seguida de su selector da vacio."""
        pasa = self._pasa(ruta, camino, ctx)
        if pasa is not None:
            return pasa                                     # apagado = no filtra (como el LAYER_SELECTOR, V02; sin medir en el selector suelto)
        return self._filtrar(ruta, camino, ctx, frozenset({K.TIPOS_ARTE[self.e.nodos[ruta].tipo]}))

    def _visibility(self, ruta: str, camino: tuple, ctx: Ctx) -> list[Entrada]:
        pasa = self._pasa(ruta, camino, ctx)
        if pasa is not None:
            return pasa                                     # V01 / V02: apagado = pasa
        if not A.bandera(self.e, ruta, "SOFTRENDER", True):         # V01: OGLRENDER no cuenta
            if ctx.en_matte and ctx.directa:
                raise _Ausente(ruta)                        # M03 / V01: en la ruta de un matte la fuente cuenta como ausente
            return []
        return self._puerto(ruta, 0, camino, ctx)

    def _reevaluar(self, ruta: str, camino: tuple, ctx: Ctx) -> list[Entrada]:
        """Vuelve a evaluar el puerto 0 con otro filtro de arte sin contar dos veces los nodos que se cruzan sin aplicar (`cruzados`)."""
        cuenta = Counter(self.cruzados)
        try:
            return self._puerto(ruta, 0, camino, ctx)
        finally:
            self.cruzados = cuenta

    def _autopatch(self, ruta: str, camino: tuple, ctx: Ctx) -> list[Entrada]:
        """AP01 / AP01b: el arte de color de la entrada con el area cubierta por el arte de linea descontada, `alfa = alfa_color * (1 - alfa_linea)`: las formas
        de color con un matte `outside` de las formas de linea. Overlay y underlay no cuentan. Sin arte de color: vacio. Su salida ya no es un dibujo:
        sus capas no declaran artes, asi que un AutoPatch que lo siga no encuentra arte de color. Un selector de aguas abajo llega hasta la entrada:
        AutoPatch -> COLOR_ART ve solo color (sin descontar la linea) y AutoPatch -> LINE_ART no ve arte de color (vacio)."""
        pasa = self._pasa(ruta, camino, ctx)
        if pasa is not None:
            return pasa                                     # AP01 / V02: apagado = pasa
        ctx = replace(ctx, aplanar=False)                    # la salida no es un dibujo: no hay artes superiores que descontar
        entrada = self._puerto(ruta, 0, camino, ctx)         # un selector de aguas abajo llega hasta aqui: AutoPatch -> COLOR_ART ve solo color (sin descontar la linea),
        arte = _artes_de(entrada)                            # AutoPatch -> LINE_ART / OVERLAY / UNDERLAY no ve arte de color: vacio
        if "colour" not in arte:
            return []                                       # AP01: sin arte de color no hay parche: salida vacia (tambien AutoPatch -> AutoPatch y LINE_ART -> AutoPatch)
        color = self._reevaluar(ruta, camino, replace(ctx, artes=A.interseccion(ctx.artes, frozenset({"colour"}))))
        linea = self._reevaluar(ruta, camino, replace(ctx, artes=A.interseccion(ctx.artes, frozenset({"line"})))) if "line" in arte else []
        if len(color) > 1:
            self._aviso(f"AP01b: AutoPatchModule {ruta} recibe {len(color)} capas sueltas: no medido, la linea de todas descuenta el color de todas")
        if "line" in _artes_de(linea):
            fuente = ordenar(linea)
            for e in color:
                e.mattes = e.mattes + [(A.MODO_FUERA, fuente)]       # AP01b: alfa_color * (1 - alfa_linea)
        for e in color:
            e.artes = frozenset()                                    # AP01b: la salida de un AutoPatch ya no es un dibujo
        return color

    # ------------------------------------------------------------------ BMP03 y CO01 (paso 5c)
    def _mapear(self, e: Entrada, f) -> tuple[Entrada, float]:
        """Copia de `e` con `f(hoja) -> (hoja, dz_mu)` aplicada a cada hoja de su arbol (composites bitmap y efectos incluidos); `dz` es lo que sube la Z de
        la capa (la mayor de sus hojas). Los mattes de `e` no se tocan."""
        dz = 0.0
        hoja, hijos, fx = e.hoja, e.hijos, e.fx
        if hoja is not None:
            hoja, dz = f(hoja)
        if hijos is not None:
            pares = [self._mapear(h, f) for h in hijos]
            hijos, dz = [p[0] for p in pares], max((p[1] for p in pares), default=0.0)
        if fx is not None:
            pares = [self._mapear(h, f) for h in fx.get("fuente", [])]
            fx, dz = {**fx, "fuente": [p[0] for p in pares]}, max((p[1] for p in pares), default=0.0)
        return replace(e, z=e.z + dz, hoja=hoja, hijos=hijos, fx=fx), dz

    @staticmethod
    def _hojas(e: Entrada):
        """Hojas (READ / COLOR_CARD) del arbol de `e`, composites y efectos incluidos."""
        if e.hoja is not None:
            yield e.hoja
        for h in e.hijos or []:
            yield from Apilador._hojas(h)
        if e.fx is not None:
            for h in e.fx.get("fuente", []):
                yield from Apilador._hojas(h)

    @staticmethod
    def _con_mattes(e: Entrada) -> bool:
        return bool(e.mattes) or any(Apilador._con_mattes(h) for h in (e.hijos or [])) or (e.fx is not None and any(Apilador._con_mattes(h) for h in e.fx.get("fuente", [])))

    def _peg_apply(self, ruta: str, camino: tuple, ctx: Ctx) -> list[Entrada]:
        """BMP03 R2: Apply-Peg-Transformation (`PEG_APPLY3_V2`): puerto 0 = imagen, puerto 2 = PEG. El PEG se ANTEPONE a la cadena de la imagen
        (`M = M_peg . M_cadena . M_read`, en 3D, con su Z) y vale igual para bitmap y vector, con o sin un COMPOSITE aplanado entre el READ y el Apply.
        Apagado, sin PEG en el puerto 2 o con el PEG solo en el puerto 1: la imagen pasa sin cambio (lo mide la propia regla). No medido, y se avisa: varios READ
        o composites no aplanados en el puerto 0, un PEG animado, un matte de la imagen."""
        pasa = self._pasa(ruta, camino, ctx)
        if pasa is not None:
            return pasa                                     # BMP03 / V02: apagado = la imagen sin cambio
        ents = self._puerto(ruta, 0, camino, ctx)
        fuentes = self.e.fuentes(ruta, K.BMP03_PUERTO_PEG)
        if not ents or not fuentes:
            return ents                                     # BMP03: sin PEG en el puerto 2 (el del puerto 1 no cuenta) pasa sin cambio
        if self.aplicar_peg is None:
            self._aviso(f"BMP03: {ruta} (PEG_APPLY3_V2) sin aplicar: este apilador no sabe aplicar un PEG (la imagen pasa sin el Apply)")
            return ents
        if len(fuentes) > 1:
            self._aviso(f"BMP03: {len(fuentes)} fuentes en el puerto 2 de {ruta}: no medido, se usa la primera")
        peg = fuentes[0][0]
        if sum(1 for e in ents for h in self._hojas(e) if h.tipo == "READ") > 1:
            self._aviso(f"BMP03: {ruta} recibe varios READ por el puerto 0: no medido (se mediria como una sola imagen aplanada), el PEG se aplica a cada uno")
        if any(self._con_mattes(e) for e in ents):
            self._aviso(f"BMP03: la imagen que entra a {ruta} lleva un matte: no medido, el matte no se transforma con el Apply")

        def f(h: Hoja):
            if h.tipo != "READ":                             # una tarjeta es un plano infinito: el PEG no la mueve (CC01)
                self._aviso(f"BMP03: {ruta} recibe la tarjeta {h.ruta}: no medido, se deja como esta")
                return h, 0.0
            n = self.aplicar_peg(h, peg, ruta)
            return n, n.z_mu - h.z_mu
        return [self._mapear(e, f)[0] for e in ents]

    def _color_override(self, ruta: str, camino: tuple, ctx: Ctx) -> list[Entrada]:
        """CO01: `COLOR_OVERRIDE_TVG` con `RenderSelectedColors` es un filtro por id de color que actua ANTES de apilar: la hoja se dibuja solo con lo pintado
        con los colores elegidos (relleno y linea). Dos nodos en serie = interseccion de sus listas; en paralelo, cada camino lleva su copia filtrada y los
        composites suman = union. Lista vacia o id que el dibujo no usa: vacio. `RenderAllButSelectedColors` no tiene efecto medido: se avisa y pasa. Un mapa de bits
        o una tarjeta no tienen ids de color de dibujo: no medido, se avisa y pasan."""
        pasa = self._pasa(ruta, camino, ctx)
        if pasa is not None:
            return pasa                                     # V02: apagado = pasa
        ents = self._puerto(ruta, 0, camino, ctx)
        if not ents:
            return ents
        sel = CO.leer(self.e, ruta)
        if not CO.modo_filtra(sel.modo):
            self._aviso(f"CO01: {ruta} con renderMode = {sel.modo}: sin efecto medido (la imagen sale sin cambio); solo {K.CO01_MODO_SELECCIONADOS} filtra")
            return ents
        if sel.ids is None:
            self._aviso(f"CO01: no se encontro la lista selectedColors en {ruta}: el filtro no se aplica (la imagen pasa sin cambio)")
            return ents

        def f(h: Hoja):
            if h.tipo != "READ" or h.datos.get("mapa") is not None:
                self._aviso(f"CO01: {ruta} recibe {h.ruta}, que no es un dibujo vectorial: el filtro por color no esta medido, pasa sin cambio")
                return h, 0.0
            previo = h.datos.get("colores")
            return Hoja(h.tipo, h.ruta, h.z_mu, {**h.datos, "colores": sel.ids if previo is None else previo & sel.ids}), 0.0     # CO01 3: en serie = interseccion
        return [self._mapear(e, f)[0] for e in ents]

    # ------------------------------------------------------------------ composites (Z02)
    def _composite(self, ruta: str, camino: tuple, ctx: Ctx) -> list[Entrada]:
        if self.e.apagado_efectivo(ruta):         # Z02: COMPOSITE apagado -> salida vacia
            return []
        ctx = replace(ctx, directa=False)
        modo = self.e.atributo(ruta, "compositeMode") or K.Z02_BITMAP_POR_OMISION
        puertos = self.e.puertos_composite(ruta)
        if modo == K.Z02_PASSTHROUGH:             # Z02: se disuelve en el exterior; su camino va por el puerto exterior y luego por el interior
            out: list[Entrada] = []
            for p in puertos:
                for s in self.e.fuentes(ruta, p):
                    out += self._desde(s[0], camino + (p,), ctx)
            return out
        por_puerto: list[tuple[int, list[Entrada]]] = []
        for p in puertos:
            ents: list[Entrada] = []
            for s in self.e.fuentes(ruta, p):
                ents += self._desde(s[0], (p,), ctx)   # caminos relativos a este composite: se ordena aqui dentro
            if ents:
                por_puerto.append((p, ents))
        if not por_puerto:
            return []
        regla = self.e.atributo(ruta, "outputZ") or K.Z02_LEFTMOST
        if regla not in (K.Z02_LEFTMOST, K.Z02_RIGHTMOST):
            self.avisos.append(f"Z02: outputZ {regla!r} sin medir en {ruta}: se lee como {K.Z02_LEFTMOST}")
            regla = K.Z02_LEFTMOST
        _, ents = max(por_puerto, key=lambda x: x[0]) if regla == K.Z02_LEFTMOST else min(por_puerto, key=lambda x: x[0])
        z_salida = ordenar(ents)[-1].z            # entrada del puerto elegido; si es un composite disuelto, la mas adelantada (no medido)
        todas = [e for _, ents_p in por_puerto for e in ents_p]
        return [Entrada(z_salida, camino, ruta, hijos=ordenar(todas), artes=_artes_de(todas))]

    def avisos_de_cruce(self) -> list[str]:
        out = []
        for t, n in sorted(self.cruzados.items()):
            etapa = K.FUERA_DE_ALCANCE.get(t)
            motivo = f"etapa {etapa} del plan" if etapa else "sin regla en bake2"
            out.append(f"{t}: {n} nodo(s) en el camino de la imagen se cruzan por el puerto 0 sin aplicar su efecto ({motivo})")
        return out
