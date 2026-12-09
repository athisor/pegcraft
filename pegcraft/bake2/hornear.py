"""Horneador v2: `.xstage` + fotograma -> `scene_ir` (docs/formato/scene-ir.md).

Construido solo sobre `Evaluador(escena, modo="harmony")` de `sightread` y las reglas medidas del Paso 3a (C01-C04, Z01-Z02, CC01); no usa
ni conoce el horneador anterior. Estructura:

  camara.py   C01-C04: campos -> px (K, camara, `fovFit`, resolucion, recorte de profundidad)
  apilado.py  Z01-Z02: orden de los elementos y composites; apilado_fx.py + efectos.py + texto.py: efectos de composicion (paso 3c)
  formas.py   dibujo .tvg -> formas
  este modulo: une las tres, calcula la matriz de cada READ (C01/C02) y emite el JSON.

Todo lo que no se traduce queda en `Horneado.avisos`; nunca se descarta algo en silencio (salvo lo que una regla dice que no se ve: recorte C03).
"""
from __future__ import annotations

import re
from collections import Counter
from dataclasses import dataclass, field
from pathlib import Path

from sightread.lector import Evaluador, abrir
from sightread.lector.dibujos import dibujo_de
from sightread.lector.evaluar import TRANSFORMADORES

import math

from . import afin, artes as A, bitmap as BM, constantes as K, efectos as F, texto as T
from .apilado import Apilador, Entrada, Hoja
from .camara import Camara, Metricas, leer_resolucion
from . import degradados as D, deformadores as DF, grupos as GR, procedencia as PR
from .cache import firma
from . import texturas as TX
from .formas import cargar_por_arte as cargar_formas

FONDOS = {"gris": "#808080", "transparente": None}


@dataclass
class Horneado:
    """Resultado de un fotograma: el documento `scene_ir`, los avisos (todo lo no traducido) y un resumen para los informes."""
    scene_ir: dict
    avisos: list[str] = field(default_factory=list)
    resumen: dict = field(default_factory=dict)


def _num(texto, defecto=0.0):
    try:
        return float(texto)
    except (TypeError, ValueError):
        return defecto


def elegir_salida(escena, salida: str | None, avisos: list[str]) -> str:
    """Nodo cuya entrada 0 es la imagen. Por omision: el primer WRITE encendido; si no, el primer DISPLAY.

    WR01 (Harmony 24.0.2): cada WRITE encendido es una salida independiente que se renderiza solo desde su cadena; la referencia de una escena con
    varios es la del **primero en el orden del archivo**, y en ese orden (el de `node.getNodes`) los WRITE de la raiz van antes que los de los
    grupos (por profundidad y, dentro de ella, en el orden del documento). Con `salida=` se elige otro. Un WRITE apagado no cuenta; sin WRITE
    encendido se usa el primer DISPLAY (como siempre)."""
    if salida:
        r = escena.ruta_norm(salida)
        if r not in escena.nodos:
            raise ValueError(f"el nodo de salida {salida!r} no existe")
        return r
    for tipo in K.TIPOS_SALIDA:
        c = [r for r, n in escena.nodos.items() if n.tipo == tipo and not escena.apagado_efectivo(r)]
        if tipo == "WRITE":
            c = sorted(c, key=lambda r: r.count("/"))            # WR01: estable -> (profundidad, orden del documento): la raiz antes que los grupos
        if c:
            if len(c) > 1:
                avisos.extend(_avisos_varios_write(escena, c))
            return c[0]
    raise ValueError("la escena no tiene un nodo WRITE ni DISPLAY encendido: no se sabe que imagen dibujar")


def _avisos_varios_write(escena, c: list[str]) -> list[str]:
    """WR01: varios WRITE encendidos. El primero es informativo (no es una perdida: el segundo nunca es la referencia); lo que la entrega
    declara sin medir o no reproducible va aparte."""
    out = [f"WR01: {len(c)} nodos WRITE encendidos: la referencia es la del primero en el orden del archivo ({c[0]}); "
           f"cada WRITE se renderiza solo desde su cadena (informativo; elegir otro con salida=)"]
    if c[0].rsplit("/", 1)[-1] != "Write":
        out.append(f"WR01: el primer WRITE ({c[0]}) no se llama Write: 'primero en el archivo' y 'WRITE llamado Write' no se distinguieron al medir; se usa el primero")
    if any(r.count("/") > 2 for r in c):
        out.append("WR01: hay un WRITE en un grupo dentro de otro grupo: solo se midio el orden raiz antes que un nivel de grupos, el resto se ordena por profundidad")
    claves: dict[tuple, list[str]] = {}
    for r in c:
        k = tuple(str(escena.atributo(r, a) or "") for a in ("drawingName", "leadingZeros", "drawingType"))
        if k[0]:
            claves.setdefault(k, []).append(r)
    for k, rs in claves.items():
        if len(rs) > 1:
            out.append(f"WR01: {', '.join(rs)} escriben en la misma ruta de salida ({k[0]!r}): Harmony deja un contenido al azar entre ellos y a veces ilegible, la referencia no es reproducible")
    return out


def elegir_camara(escena, avisos: list[str]) -> str | None:
    """C01 trampa 2: Harmony usa el nodo CAMERA solo si la escena lo declara en `options/camera`; si no, la camara de omision."""
    el = escena.escena_xml.find("options/camera")
    nombre = el.get("val") if el is not None else None
    camaras = [r for r, n in escena.nodos.items() if n.tipo == "CAMERA"]
    if not nombre:
        if camaras:
            avisos.append(f"C01: hay {len(camaras)} nodo(s) CAMERA pero la escena no declara camera: se usa la camara de omision")
        return None
    c = [r for r in camaras if escena.nodos[r].nombre == nombre]
    if not c:
        avisos.append(f"C01: la camara declarada {nombre!r} no existe como nodo CAMERA: se usa la camara de omision")
        return None
    return min(c, key=lambda r: r.count("/"))


class _Contexto:
    """Todo lo que se calcula una vez por fotograma."""

    def __init__(self, xstage, fotograma, fondo, avisos, procedencia=False, cache=None):
        self.procedencia = procedencia                          # scene_ir 1.3: cada pieza lleva `piece` (identidad estable entre fotogramas)
        self.escena = abrir(str(xstage))
        self.cache = cache                                      # CacheEscena (entre fotogramas de la misma escena) o None
        if cache is not None:
            cache.comenzar_fotograma(self.escena.ruta)
        self.f = int(fotograma)
        n = self.escena.n_fotogramas
        if n and not 1 <= self.f <= n:
            raise ValueError(f"fotograma {self.f} fuera de 1..{n}")
        self.ev = Evaluador(self.escena, modo="harmony")
        self.avisos = avisos
        self.m = Metricas.de_escena(self.escena)
        self.res = leer_resolucion(self.escena, avisos)
        self.transf = {r["ruta"]: r for r in self.ev.nodos(self.f, tipos=("PEG", "StaticConstraint"), solo_con_dibujo=False)}
        self.filas_read = {r["ruta"]: r for r in self.ev.nodos(self.f, tipos=("READ",), solo_con_dibujo=True)}
        self.avisos_read: Counter = Counter()
        self.formas: dict[tuple, tuple[dict[str, list[dict]], list[str]]] = {}      # (archivo del dibujo, colores de CO01 o None) -> (formas por arte, avisos)
        self.paradas: dict[str, dict] = {}                      # carpeta del elemento -> {id: fila Gradient} (3d, GR02), se lee al primer degradado
        self.declaradas: dict[str, dict] = {}                   # carpeta del elemento -> {id: fila de paleta} de las paletas declaradas (PL01), se lee al primer dibujo
        self.dibujados = {"READ": 0, "COLOR_CARD": 0}
        self.recortados = 0
        self.aviso_df01 = False
        self.tx01: dict[Path, int] = {}                         # TX01: dibujo -> capas de texto (TGND)
        self.hay_switch = any(n.tipo == "TransformationSwitch" for n in self.escena.nodos.values())      # DC02: elegir el PEG de la entrada activa
        self.heredadas: dict[str, tuple] = {}                   # PA02b: READ -> cadena heredada de lo que alimenta su puerto 0
        self.hay_imagen = False                                 # BMP01: algun nodo `image` (exige scene_ir 1.2)
        self.mapas: dict[Path, "BM.Mapa | bool"] = {}            # archivo .tga -> imagen leida (o False si no se pudo)
        if cache is not None:                                    # las paletas no dependen del fotograma; la cache las tira si cambian en disco
            self.paradas, self.declaradas = cache.paradas, cache.declaradas

    # ------------------------------------------------------------------ cadena de PEG
    def pegs_arriba(self, ruta: str) -> tuple:
        """Transformadores aguas arriba de `ruta`, del mas cercano al mas lejano (`Evaluador.cadena` con `propio="nunca"`). DC02: si la cadena cruza un
        `TransformationSwitch` cuya entrada elegida en este fotograma no es la 0, el switch ENTREGA la transformacion de esa entrada tal cual: el PEG mas
        cercano aguas arriba POR ESA ENTRADA (con sus propios padres) es el que cuenta, no el del puerto 0 (la matriz de la entrada 0 no se suma)."""
        if self.hay_switch:
            filas = self.ev.cadena_deformacion(ruta, self.f)["nodos"]
            if any(r["tipo"] == "TransformationSwitch" and (r.get("ts") or {}).get("puerto", 0) != 0 for r in filas):
                return tuple(r["ruta"] for r in reversed(filas[:-1]) if r["transforma"])
        arriba = self.ev.cadena(ruta, propio="nunca")
        n = self.escena.nodos.get(ruta)
        if not arriba and n is not None and n.tipo == "READ":
            return self.heredada(ruta)                          # PA02b: el puerto 0 no viene de un PEG
        return arriba

    # ------------------------------------------------------------------ PA02b: la cadena de un READ cuyo puerto 0 no viene de un PEG
    def heredada(self, ruta: str) -> tuple:
        """PA02b: un READ cuyo puerto 0 no viene de un PEG hereda la cadena de lo que lo alimenta: otro READ, o un composite (la entrada que dicta su
        `outputZ`), atravesando grupos y nodos transparentes. Solo hereda la cadena (matriz y Z), no los pixeles: el READ dibuja su propio dibujo."""
        if ruta not in self.heredadas:
            self.heredadas[ruta] = self._cadena_de_salida(ruta, frozenset(), propia=True)
        return self.heredadas[ruta]

    def _cadena_de_salida(self, ruta: str, vistos: frozenset, propia: bool = False) -> tuple:
        """Transformadores (el mas cercano primero) con los que sale la imagen de `ruta`; `propia`: `ruta` es el READ que hereda (su propio PEG ya se descarto)."""
        if ruta in vistos:
            self.aviso_unico(f"PA02b: ciclo en la cadena heredada de {ruta}: se corta")
            return ()
        vistos = vistos | {ruta}
        n = self.escena.nodos.get(ruta)
        if n is None:
            return ()
        if not propia:
            if n.tipo in TRANSFORMADORES:
                return self.ev.cadena(ruta, propio="si_transforma")
            if n.tipo == "READ":
                arriba = self.ev.cadena(ruta, propio="nunca")
                if arriba:
                    return arriba
            elif n.tipo == "COMPOSITE":
                p = self._entrada_elegida(ruta, vistos)
                if p is None:
                    return ()
                return self._cadena_de_salida(self.escena.fuentes(ruta, p)[0][0], vistos)
        fuente = self.escena.fuente(ruta, 0)                    # READ sin PEG, o un nodo transparente: lo que lo alimenta por el puerto 0
        return self._cadena_de_salida(fuente[0], vistos) if fuente else ()

    def _z_de_cadena(self, cadena: tuple) -> float:
        fila = self.transf.get(cadena[0]) if cadena else None
        return fila["z"] if fila is not None and fila["matriz"] is not None else 0.0

    def _viva(self, origen: str, vistos: frozenset) -> bool:
        """PA02c: ¿ofrece su cadena el nodo `origen`, conectado a una entrada de un composite? Un READ apagado (el propio READ: aqui el apagado de su grupo no lo apaga; lo que un
        grupo apagado deja pasar o no lo decide V02b en el apilador) no ofrece nada. Un composite ofrece la de sus entradas vivas (recursion natural: sin entradas vivas no ofrece nada). Un PEG, un composite u otro nodo APAGADO
        conectado directo a una entrada no se midio: se avisa y se trata como vivo (el PEG apagado es neutro, el composite apagado no cambia nada)."""
        n = self.escena.nodos.get(origen)
        if n is None:
            return True
        if n.tipo == "READ":
            return not n.apagado
        if n.tipo == "COMPOSITE" and origen not in vistos:
            hay = any(self._viva(self.escena.fuentes(origen, p)[0][0], vistos | {origen})
                      for p in self.escena.puertos_composite(origen) if self.escena.fuentes(origen, p))
            if n.apagado or not hay:
                self.aviso_unico(f"PA02c: {origen} (composite {'apagado' if n.apagado else 'sin entradas vivas'}) es la entrada de otro composite: no medido, "
                                 f"{'ofrece sus entradas vivas' if hay else 'no ofrece nada'}")
            return hay
        if n.apagado:
            self.aviso_unico(f"PA02c: {origen} ({n.tipo} apagado) conectado directo a una entrada de un composite: no medido, se trata como vivo")
        return True

    def _entrada_elegida(self, ruta: str, vistos: frozenset) -> int | None:
        """PA02b / PA02c: puerto del COMPOSITE `ruta` cuya cadena sale por el (segun `outputZ`) ENTRE SUS ENTRADAS VIVAS (un READ apagado no cuenta, `_viva`); `None` si
        no tiene entradas conectadas o no le queda ninguna viva (la cadena heredada es la identidad). LEFTMOST (omision): el de mayor numero; RIGHTMOST: el de menor;
        FRONTMOST / BACKMOST: la de mayor / menor Z acumulada de su cadena; PORTNUMBER: el puerto `outputZInputPort - 1`."""
        conectados = [p for p in self.escena.puertos_composite(ruta) if self.escena.fuentes(ruta, p)]
        puertos = [p for p in conectados if self._viva(self.escena.fuentes(ruta, p)[0][0], vistos)]
        if not puertos:
            return None
        regla = self.escena.atributo(ruta, "outputZ") or K.Z02_LEFTMOST
        if regla != K.Z02_LEFTMOST and GR.grupo_apagado_de(self.escena, ruta) is not None:      # V02b: con el grupo apagado el outputZ de dentro no se respeta
            if regla == K.Z02_RIGHTMOST:
                self.aviso_unico(f"V02b: {ruta} (RIGHTMOST) esta en un grupo apagado: el unico caso medido eligio la entrada como LEFTMOST, sin explicar; se elige como LEFTMOST")
                regla = K.Z02_LEFTMOST
            else:
                self.aviso_unico(f"V02b: {ruta} ({regla}) esta en un grupo apagado: no medido (con RIGHTMOST el outputZ no se respeto), se respeta")
        if regla == K.Z02_RIGHTMOST:
            return puertos[0]
        if regla in (K.PA02B_FRONTMOST, K.PA02B_BACKMOST):
            if len(puertos) < len(conectados):
                self.aviso_unico(f"PA02c: {ruta} ({regla}) con un READ apagado entre sus entradas: no medido, se elige entre las vivas")
            zs = [(self._z_de_cadena(self._cadena_de_salida(self.escena.fuentes(ruta, p)[0][0], vistos)), p) for p in puertos]
            mejor = max(z for z, _ in zs) if regla == K.PA02B_FRONTMOST else min(z for z, _ in zs)
            empate = [p for z, p in zs if abs(z - mejor) < K.PA02B_TOLERANCIA_EMPATE_Z]
            if len(empate) > 1:
                self.aviso_unico(f"PA02b: {ruta} ({regla}) con {len(empate)} entradas empatadas en Z: no medido, se toma el puerto {empate[-1]}")
            return empate[-1]
        if regla == K.PA02B_PORTNUMBER:
            try:
                k = int(float(self.escena.atributo(ruta, "outputZInputPort") or 1))
            except ValueError:
                k = 1
            if (max(k, 1) - 1) in puertos:                       # k = 0 se comporta como 1
                return max(k, 1) - 1
            if (max(k, 1) - 1) in conectados:                    # PA02c: el puerto elegido esta conectado pero su READ esta apagado
                if len(conectados) > 2:
                    self.aviso_unico(f"PA02c: {ruta} (PORTNUMBER {k}) con el puerto elegido apagado y {len(conectados)} entradas: no medido (con dos elige la otra), "
                                     f"se toma la viva de mayor numero")
                return puertos[-1]
            self.aviso_unico(f"PA02b: {ruta} (PORTNUMBER {k}) sin entrada en ese puerto: no medido, se toma el de mayor numero")
            return puertos[-1]
        if regla != K.Z02_LEFTMOST:
            self.aviso_unico(f"PA02b: outputZ {regla!r} sin medir en {ruta}: se lee como {K.Z02_LEFTMOST}")
        return puertos[-1]

    def cadena(self, ruta: str):
        """(matriz mu, Z en campos) del PEG mas cercano aguas arriba (su matriz ya incluye toda la cadena, R5/A4-05); identidad si no hay."""
        arriba = self.pegs_arriba(ruta)
        if not arriba:
            return afin.IDENTIDAD, 0.0
        fila = self.transf.get(arriba[0])
        if fila is None or fila["matriz"] is None:
            self.avisos.append(f"la cadena de {ruta} no tiene matriz en {arriba[0]}: se usa la identidad")
            return afin.IDENTIDAD, 0.0
        return afin.a_mu(fila["matriz"], self.m.kx, self.m.ky), fila["z"]

    def cadena_campos(self, ruta: str):
        """Matriz (campos) del PEG mas cercano aguas arriba, `((a, b, e), (c, d, f))`, y su Z en campos; identidad si no hay (BI03, BL02)."""
        arriba = self.pegs_arriba(ruta)
        fila = self.transf.get(arriba[0]) if arriba else None
        if fila is None or fila["matriz"] is None:
            return afin.IDENTIDAD, 0.0
        return fila["matriz"], fila["z"]

    @staticmethod
    def cubierto(aviso: str) -> bool:
        """Avisos del lector (R15-R17) sobre deformadores que bake2 ya traduce (DF01, DF02, DC01): se quitan; lo que bake2 no cubre lo avisa `deformadores`."""
        return aviso.startswith(("KinematicOutputModule no aplicado", "DeformationCompositeModule sin regla")) or (aviso.startswith("deformaci") and "no aplicada" in aviso)

    def mu_de_peg(self, ruta: str | None):
        """Matriz mu del PEG `ruta` (con toda su cadena, R5); identidad si `ruta` es `None` (el mundo) o no tiene matriz."""
        fila = self.transf.get(ruta) if ruta else None
        if fila is None or fila["matriz"] is None:
            return afin.IDENTIDAD
        return afin.a_mu(fila["matriz"], self.m.kx, self.m.ky)

    def con_kinematic(self, cadena, k):
        """DC01: `M_K` se inserta en el espacio local del PEG padre de la cadena: `W(P) M_K W(P)^-1 W(H)`, con `W(H)` = `cadena` (la matriz que el lector
        da a la cabeza, que no sigue la deformacion: R15) y `W(P)` la del PEG padre (identidad si la cadena cuelga del mundo)."""
        peg, mk = k
        w = self.mu_de_peg(peg)
        inv = afin.inversa(w)
        if inv is None:
            self.avisos.append(f"DC01: el PEG {peg} tiene una matriz singular: no se aplica el KinematicOutput")
            return cadena
        return afin.mul(w, afin.mul(mk, afin.mul(inv, cadena)))

    @staticmethod
    def escala_rms(m) -> float:
        """BL02: escala isotropica de una matriz con escalas distintas por eje: media cuadratica `sqrt((sx^2 + sy^2)/2)` (Frobenius / raiz de 2).
        Se calcula sobre la matriz en `mu` (isotropa): ahi un giro no cambia el resultado."""
        return math.sqrt((m[0][0] ** 2 + m[0][1] ** 2 + m[1][0] ** 2 + m[1][1] ** 2) / 2.0)

    # ------------------------------------------------------------------ hojas
    def hoja_read(self, ruta: str, artes: frozenset | None = None) -> Hoja | None:
        """`artes`: filtro de los LAYER_SELECTOR aguas abajo (LS01); se cruza con las banderas del propio READ (solo restan)."""
        if self.escena.apagado_efectivo(ruta):                         # A4-04: un READ apagado no se dibuja
            return None
        ref = dibujo_de(self.escena, ruta, self.f)
        if ref is None:
            return None
        mapa = self.mapa_de(ruta, ref)                                  # BMP01: el dibujo es un archivo de mapa de bits, no un .tvg
        if mapa is False:
            return None
        if mapa is None:
            del_read = A.artes_habilitadas(self.escena, ruta, A.BANDERAS_READ)
            habilitadas = A.interseccion(artes, del_read)
            dibujadas = self.formas_por_arte(ref)
            presentes = frozenset(a for a in dibujadas if a in habilitadas)
            sin_elegir = frozenset(a for a in dibujadas if a in del_read and a not in habilitadas)        # LS01b FLATTEN: las que un selector dejo fuera
            self.avisar_artes(ruta, ref, presentes)
        else:                                                           # las artes del .tvg no existen en una imagen: ningun filtro de arte la toca
            presentes = sin_elegir = frozenset()
        c = self.ev.canales(ruta, self.f)
        m, kx, ky = self.m, self.m.kx, self.m.ky
        cadena, z_cadena = self.cadena(ruta)
        # C01: M = T(off*K) T(piv*K) Rz Ksk S T(-piv*K); C02 a): el RENDER del READ lleva ademas c_x campos en x, sin escala ni giro.
        off = afin.traslacion((c["offset.x"] + self.ev.pivote_implicito_x()) * kx, c["offset.y"] * ky)
        piv = (c["pivote.x"] * kx, c["pivote.y"] * ky)
        lineal = afin.mul(afin.giro(c["rotacion"]), afin.mul(afin.sesgo(c["sesgo"]), afin.escala(c["escala.x"], c["escala.y"])))
        local = afin.mul(off, afin.mul(afin.traslacion(*piv), afin.mul(lineal, afin.traslacion(-piv[0], -piv[1]))))
        df = DF.analizar(self.ev, self.escena, ruta, self.f, kx, ky, cadena, local, self.res.alto / 2.0)     # DF01/DF02: deformacion de la cadena; DC01: matriz del KinematicOutput
        for a in df.globales:
            if a not in self.avisos:
                self.avisos.append(a)
        if not df.visible:
            return None
        if df.k is not None:
            cadena = self.con_kinematic(cadena, df.k)                    # DC01: M_K entre el PEG padre de la cadena y el de la cabeza
        if df.matriz is not None:
            local = afin.mul(df.matriz, local)                          # DF01: la deformacion va entre el PEG y el READ
        if df.matriz is not None or df.deformar is not None or df.k is not None:
            if not self.aviso_df01:
                self.aviso_df01 = True
                a = DF.aviso_metricas(m, self.res, "DF01" if df.matriz is not None else "DF02/DC01")
                if a:
                    self.avisos.append(a)
        z_mu = (z_cadena + c["offset.z"]) * m.kz                        # Z01 4: la Z de la cadena es la suma
        fila = self.filas_read.get(ruta)
        campos, _ = self.cadena_campos(ruta)
        propia = (c["escala.x"], c["escala.y"])
        S = math.hypot(*propia) / math.sqrt(2.0) * self.escala_rms(cadena)       # BL02: escala propia del READ x PEG (el zoom de camara se aplica al emitir)
        return Hoja("READ", ruta, z_mu, {"mundo": afin.mul(cadena, local), "ref": ref, "avisos": [x for x in (fila["avisos"] if fila else []) if not self.cubierto(x)] + df.locales, "df01": df.matriz is not None,
                                         "artes": presentes, "sin_elegir": sin_elegir, "S": S, "campos": campos, "cadena_mu": cadena, "escala_propia": propia,
                                         "df02": df.deformar, "dc01": df.k is not None, "local": local, "mapa": mapa})

    # ------------------------------------------------------------------ BMP01: READ de mapa de bits
    def mapa_de(self, ruta: str, ref):
        """BMP01. `None` si el dibujo del READ es un `.tvg` (o no hay ningun archivo de mapa de bits: lo avisa el camino vectorial);
        el `Mapa` leido si la extension del READ es `tga` y el archivo existe; `False` (con aviso) si no se puede dibujar."""
        raiz = self.escena.ruta.parent
        if (raiz / ref.ruta_relativa).is_file():
            return None
        el = self.escena.atributo_elem(ruta, "drawing", "customName", "extension")
        ext = (el.get("val") if el is not None else None) or "tga"
        ext = ext.strip().lstrip(".").lower()
        archivo = raiz / ref.ruta_relativa.rsplit(".", 1)[0]
        archivo = archivo.with_name(archivo.name + "." + ext)
        if not archivo.is_file():
            return None
        if ext != "tga":
            self.aviso_unico(f"BMP01: {ruta} dibuja {archivo.name}: solo la extension tga esta medida (otro formato no se dibuja); se omite el READ")
            return False
        if archivo not in self.mapas:
            try:
                self.mapas[archivo] = self._leer_bits("tga", archivo, lambda: BM.leer_tga(archivo.read_bytes()))
            except (BM.TgaIlegible, OSError) as ex:
                self.mapas[archivo] = False
                self.aviso_unico(f"BMP01: {archivo.name} no se pudo leer ({ex}): se omite el READ {ruta}")
        return self.mapas[archivo]

    def _leer_bits(self, clase: str, archivo: Path, leer):
        return leer() if self.cache is None else self.cache.leer_bits(clase, archivo, leer)

    def aviso_unico(self, texto: str) -> None:
        if texto not in self.avisos:
            self.avisos.append(texto)

    def fieldchart_de(self, ref) -> float:
        el = self.escena.raiz.find(f"elements/element[@id='{ref.elemento_id}']")
        return _num(el.get("fieldChart") if el is not None else None, K.FIELDCHART_POR_OMISION) or K.FIELDCHART_POR_OMISION

    def nodo_mapa(self, h: Hoja, cam: Camara) -> dict | None:
        """BMP01-BMP02: nodo `image` con la matriz archivo-px -> lienzo: `cadena . local . colocacion` pasada por la camara."""
        ref, mapa = h.datos["ref"], h.datos["mapa"]
        if h.datos.get("df02") is not None or h.datos.get("dc01"):
            self.aviso_unico(f"BMP01: {h.ruta} es un mapa de bits bajo una deformacion de curvas (DF02/DC01): no se deforma una imagen, se dibuja sin deformar")
        avisos: list[str] = []                                                # BMP03 R1: con camara movida (offset, z 9, giro y PEG de camara) da lo mismo: sin aviso de zoom
        a_mu = BM.colocacion(mapa.ancho, mapa.alto, A.atributo(self.escena, h.ruta, "alignmentRule"), self.fieldchart_de(ref), self.m.kx, self.m.ky, avisos)
        for a in avisos:
            self.aviso_unico(a)
        px = cam.a_pixeles(afin.mul(h.datos["mundo"], a_mu), h.z_mu)
        if px is None:
            return None
        for a in h.datos["avisos"]:
            self.avisos_read[a.split(": ")[0]] += 1
        self.dibujados["BITMAP"] = self.dibujados.get("BITMAP", 0) + 1
        self.hay_imagen = True
        n = {"type": "image", "id": h.ruta, "source": mapa.fuente(), "transform": afin.a_scene_ir(px)}
        op = _num(A.atributo(self.escena, h.ruta, "opacity"), 100.0)
        if abs(op - 100.0) > 1e-9:
            n["opacity"] = max(0.0, min(1.0, op / 100.0))                    # BMP01: alfa = opacity/100, el color no cambia
        return n

    def paradas_de(self, carpeta: str) -> dict:
        """Paradas de los degradados de las paletas declaradas de la escena y del elemento `carpeta` (GR02)."""
        if carpeta not in self.paradas:
            self.paradas[carpeta] = (D.paradas_de_paleta(self.escena.ruta, carpeta) if self.cache is None else         # con cache: lo mismo, sin releer las paletas
                                     D.solo_degradados(self.declaradas_de(carpeta)))
        return self.paradas[carpeta]

    def declaradas_de(self, carpeta: str) -> dict:
        """PL01: filas de las paletas declaradas de la escena y del elemento `carpeta` (la de la escena gana): de ahi sale el color de cada id."""
        if carpeta not in self.declaradas:
            if self.cache is None:
                self.declaradas[carpeta] = D.paletas_declaradas(self.escena.ruta, carpeta)
            else:
                if self.cache.paletas is None:
                    from sightread import plt as _plt
                    self.cache.paletas = _plt.paletas(self.escena.ruta)
                d = D.paletas_declaradas(self.escena.ruta, carpeta, lista=self.cache.paletas)
                d.texturas = self.cache.texturas                      # las texturas son de la escena: se comparten entre elementos y fotogramas
                self.declaradas[carpeta] = d
        return self.declaradas[carpeta]

    def formas_por_arte(self, ref, colores: frozenset | None = None) -> dict[str, list[dict]]:
        """Formas por arte del dibujo `ref`. `colores` (CO01): ids de color que se dibujan (`None` = todos)."""
        ruta = self.escena.ruta.parent / ref.ruta_relativa
        clave = (ruta, colores)
        if clave not in self.formas:
            if not ruta.is_file():
                self.formas[clave] = ({}, [f"dibujo ausente en disco: {ref.ruta_relativa}"])
            else:
                self.formas[clave] = self._convertir(ruta, ref, colores)
        por_arte, avisos = self.formas[clave]
        for a in avisos:
            m = re.match(r"TX01: dibujo .*: (\d+) capa\(s\) de texto", a)
            if m:                                                           # TX01: se suman en un solo aviso por escena (`aviso_tx01`)
                self.tx01[ruta] = int(m.group(1))
            elif a not in self.avisos:
                self.avisos.append(a)
        return por_arte

    def _convertir(self, ruta: Path, ref, colores: frozenset | None):
        """`(formas por arte, avisos)` del `.tvg`; de la cache entre fotogramas si el archivo no cambio."""
        clave = f = None
        if self.cache is not None:
            clave, f = (str(ruta), colores, ref.carpeta, ref.ruta_relativa), firma(ruta)      # la firma se toma ANTES de leer
            guardado = self.cache.formas_de(clave, f)
            if guardado is not None:
                return guardado
        res = cargar_formas(ruta.read_bytes(), ref.ruta_relativa, lambda cid, c=ref.carpeta: self.paradas_de(c).get(cid),
                            colores=colores, declaradas=self.declaradas_de(ref.carpeta))
        if self.cache is not None:
            self.cache.guardar_formas(clave, f, *res)
        return res

    def aviso_tx01(self) -> str | None:
        """TX01: el texto `TGND` vive en la capa de linea y no se dibuja (en el banco no llega al render): un solo aviso por escena, con la cuenta."""
        if not self.tx01:
            return None
        return (f"TX01: {len(self.tx01)} dibujo(s) con {sum(self.tx01.values())} capa(s) de texto (TGND) en la capa de linea: no se dibujan "
                "(en las referencias del banco el rotulo no llega al render)")

    def avisar_artes(self, ruta: str, ref, presentes: frozenset) -> None:
        """LS01b: las cuatro artes y su apilado estan medidos; solo `READ_COLOR` y `READ_TRANSPARENCY` en N siguen sin medir con colores y alfas intermedios."""
        for banderaN in ("READ_COLOR", "READ_TRANSPARENCY"):
            if A.atributo(self.escena, ruta, banderaN) is not None and not A.bandera(self.escena, ruta, banderaN, True):
                aviso = f"LS01: {banderaN} = N en {ruta}: sin medir con colores y alfas intermedios (no cambia nada con un contorno negro)"
                if aviso not in self.avisos:
                    self.avisos.append(aviso)

    def hoja_tarjeta(self, ruta: str, artes: frozenset | None = None) -> Hoja | None:
        """La tarjeta no es un vector: los filtros de arte la dejan intacta (LS01)."""
        if self.escena.apagado_efectivo(ruta):
            return None
        v = lambda k, d: _num(self.ev.valor(ruta, k, self.f), d)      # noqa: E731
        canal = lambda k: max(0, min(255, round(v("color/" + k, 0.0))))   # noqa: E731
        _, z_cadena = self.cadena(ruta)
        z_mu = (z_cadena + v("offsetZ", K.CC01_OFFSET_Z_POR_OMISION)) * self.m.kz          # CC01 4
        campos, _ = self.cadena_campos(ruta)
        return Hoja(K.CC01_MODULO, ruta, z_mu, {"rgba": (canal("red"), canal("green"), canal("blue"), canal("alpha")),
                                                "S": 1.0, "campos": campos, "cadena_mu": self.cadena(ruta)[0], "escala_propia": (1.0, 1.0)})      # BL02: una tarjeta cuenta S = 1

    def hoja_de(self, ruta: str, artes: frozenset | None = None) -> Hoja | None:
        return (self.hoja_read if self.escena.nodos[ruta].tipo == "READ" else self.hoja_tarjeta)(ruta, artes)

    # ------------------------------------------------------------------ BMP03: Apply-Peg-Transformation
    def peg_animado(self, peg: str) -> bool:
        """`True` si el PEG o alguno de sus padres lleva un atributo con columna (animado): BMP03 solo midio PEG estaticos en el puerto 2."""
        for r in self.ev.cadena(peg, propio="si_transforma"):
            n = self.escena.nodos.get(r)
            a = n.elem.find("attrs") if n is not None else None
            if a is not None and any(e.get("col") for e in a.iter()):
                return True
        return False

    def hoja_con_peg(self, h: Hoja, peg: str, ruta_apply: str) -> Hoja:
        """BMP03 (R2): `M = M_peg_apply . M_cadena . M_read`. El PEG del puerto 2 del Apply (con sus propios padres y su Z) es el padre MAS EXTERNO de la cadena
        del READ: su matriz se multiplica por la izquierda y su Z se suma a la de la cadena, de modo que la perspectiva de C01 (`12 / (12 - z)`, con la Z
        total) amplifica tambien su traslacion. Vale igual para un READ de mapa de bits que vectorial. Lo que no se pudo aplicar se avisa y la hoja queda igual."""
        fila = self.transf.get(peg)
        if fila is None:
            self.aviso_unico(f"BMP03: el puerto 2 de {ruta_apply} trae {peg}, que no es un PEG: no medido, la imagen pasa sin el Apply")
            return h
        if fila["matriz"] is None:
            self.aviso_unico(f"BMP03: la cadena del PEG {peg} (puerto 2 de {ruta_apply}) no tiene matriz: la imagen pasa sin el Apply")
            return h
        if self.peg_animado(peg):
            self.aviso_unico(f"BMP03: el PEG {peg} del puerto 2 de {ruta_apply} esta animado: solo se midio un PEG estatico, se evalua en el fotograma {self.f}")
        m_peg = afin.a_mu(fila["matriz"], self.m.kx, self.m.ky)
        d = dict(h.datos)
        d["mundo"] = afin.mul(m_peg, h.datos["mundo"])
        d["cadena_mu"] = afin.mul(m_peg, h.datos["cadena_mu"])
        d["campos"] = afin.mul(fila["matriz"], h.datos["campos"])
        propia = h.datos["escala_propia"]
        d["S"] = math.hypot(*propia) / math.sqrt(2.0) * self.escala_rms(d["cadena_mu"])         # BL02: la escala del Apply tambien cuenta
        return Hoja(h.tipo, h.ruta, h.z_mu + fila["z"] * self.m.kz, d)

    # ------------------------------------------------------------------ emision
    def formas_de(self, ref, artes: frozenset, colores: frozenset | None = None) -> list[dict]:
        """Formas de las artes que se dibujan (LS01), en el orden de pintado del dibujo. `colores`: filtro de CO01."""
        por_arte = self.formas_por_arte(ref, colores)
        return [f for a in A.ARTES if a in artes for f in por_arte.get(a, [])]

    def formas_aplanadas(self, ref, artes: frozenset, sin_elegir: frozenset, procesar, id_base: str, colores: frozenset | None = None) -> list[dict]:
        """LS01b `FLATTEN = Y`: las artes elegidas, de atras hacia adelante; cada arte NO elegida que queda por encima de lo ya apilado lo multiplica por
        `1 - su alfa` (un matte `outside` sobre todo lo de abajo; varias artes superiores se multiplican, P01). Las no elegidas que quedan debajo no cuentan.
        Medido con todas las artes superpuestas; con una arte no elegida entre dos elegidas solo se extrapola. `procesar` aplica a cada lista de formas lo mismo
        que a las formas sin aplanar (deformacion y media celda)."""
        por_arte = self.formas_por_arte(ref, colores)
        acum: list[dict] = []
        encima: list[dict] = []                                    # mattes de las artes no elegidas que cubren lo apilado hasta ahora
        n_grupo = 0

        def cerrar() -> None:
            nonlocal acum, encima, n_grupo
            if encima and acum:
                n_grupo += 1
                acum = [{"type": "group", "id": f"{id_base}#aplanar{n_grupo}", "children": acum, "mattes": encima}]
            encima = []
        for a in A.ARTES:
            formas = procesar(por_arte.get(a, []))
            if a in artes:
                cerrar()
                acum = acum + formas
            elif a in sin_elegir and acum and formas:
                encima.append({"source": {"type": "group", "id": f"{id_base}#{a}", "children": formas}, "mode": A.MODO_FUERA})
        cerrar()
        return acum

    def escala_dibujo(self, ref) -> float:
        """C02 b): un punto del dibujo mide `fieldChart / 1875` campos-y, es decir `s_u * KY` en mu (isotropo en mu)."""
        return self.fieldchart_de(ref) / K.C02_UNIDADES_POR_CAMPO_Y * self.m.ky

    def nodo_ir(self, h: Hoja, cam: Camara, aplanar: bool = False) -> dict | None:
        tarjeta = h.tipo == K.CC01_MODULO
        if not cam.visible(cam.prof_campos(h.z_mu), tarjeta=tarjeta):          # C03
            self.recortados += 1
            return None
        if tarjeta:                                                          # CC01 1-2: plano infinito, color sin premultiplicar
            r, g, b, a = h.datos["rgba"]
            self.dibujados[K.CC01_MODULO] += 1
            return {"type": "shape", "id": h.ruta, "geometry": {"rect": {"x": 0, "y": 0, "width": cam.res.ancho, "height": cam.res.alto}},
                    "fill": {"paint": {"type": "solid", "color": "#%02x%02x%02x%02x" % (r, g, b, a)}}}
        ref = h.datos["ref"]
        if h.datos.get("mapa") is not None:                                  # BMP01: un archivo de mapa de bits
            return self.nodo_mapa(h, cam)
        if abs(self.zoom(cam) - 1.0) > 1e-9:
            if h.datos.get("df01"):
                self.avisos.append(f"DF01 se midio con la camara de omision (zoom 1), con zoom {self.zoom(cam):g} el desplazamiento del Offset en {h.ruta} no esta medido")
            elif h.datos.get("df02") is not None or h.datos.get("dc01"):
                self.avisos.append(f"DF02/DC01 se midieron con la camara de omision (zoom 1), con zoom {self.zoom(cam):g} la deformacion de {h.ruta} no esta medida")
        s = self.escala_dibujo(ref)
        px = cam.a_pixeles(afin.mul(h.datos["mundo"], afin.escala(s, s)), h.z_mu)
        aplanado = aplanar and bool(h.datos.get("sin_elegir"))
        colores = h.datos.get("colores")                                      # CO01: el filtro por id de color se aplica ANTES de apilar (quita lo que tapaba)
        formas = [] if aplanado else self.formas_de(ref, h.datos["artes"], colores)
        if px is None or (not formas and not aplanado):
            return None
        deformada = h.datos.get("df02")
        opacidad = _num(A.atributo(self.escena, h.ruta, "opacity"), 100.0)       # TX02: alfa final = alfa de la textura x opacity del READ (en el vectorial solo la textura lo mide)

        def procesar(lista: list[dict]) -> list[dict]:
            if deformada is not None:                                        # DF02: los puntos de control salen ya deformados; la matriz no cambia (R16)
                lista = DF.deformar_formas(lista, afin.mul(h.datos["local"], afin.escala(s, s)), deformada, self.avisos, h.ruta)
            out = []
            for f in lista:
                if TX.es_textura(f):                                         # TX02: la deformacion no mueve la imagen y la opacidad del READ multiplica el alfa (TX04: la reduccion ya no se avisa)
                    aviso = f"TX02: la deformacion DF02 de {h.ruta} no mueve la imagen del relleno de textura: no esta medido"
                    if deformada is not None and aviso not in self.avisos:
                        self.avisos.append(aviso)
                    if opacidad < 100.0:
                        f = {**f, "opacity": max(0.0, min(1.0, opacidad / 100.0))}
                out.append(D.con_media_celda(f, px, self.avisos, h.ruta))    # GR03: la media celda depende de la matriz al lienzo
            return out
        if aplanado:                                                         # LS01b: FLATTEN = Y
            formas = self.formas_aplanadas(ref, h.datos["artes"], h.datos["sin_elegir"], procesar, h.ruta, colores)
            if not formas:
                return None
        else:
            formas = procesar(formas)
        for a in h.datos["avisos"]:
            self.avisos_read[a.split(": ")[0]] += 1
        self.dibujados["READ"] += 1
        return {"type": "group", "id": h.ruta, "transform": afin.a_scene_ir(px), "children": formas}

    def emitir(self, entradas: list[Entrada], cam: Camara) -> list[dict]:
        out = []
        for e in entradas:
            if e.fx is not None:                                             # 3c: desenfoque, luz, BurnIn
                n = getattr(self, "fx_" + e.fx["tipo"])(e, cam)
            elif e.hijos is not None:
                hijos = self.emitir(e.hijos, cam)
                n = {"type": "group", "id": e.ruta, "children": hijos} if hijos else None
            else:
                n = self.nodo_ir(e.hoja, cam, e.aplanar)
                if n is not None and self.procedencia:
                    n["piece"] = self.piece_de(e)
            if n is None:
                continue
            if e.mattes:
                n["mattes"] = self.mattes_ir(e, cam)
            if e.blend != "normal":                                          # BM01-BM03: se mezcla con todo lo de debajo en este mismo nivel
                n["blend"] = e.blend
            out.append(n)
        return out

    def piece_de(self, e: Entrada) -> dict:
        """scene_ir 1.3 (`piece`): lo que el documento ya resuelto no conserva de la pieza. La `key` y el `order` los pone `procedencia.numerar` al final.
        `matrix` es la matriz MUNDO de la pieza en `mu` (campos x K, antes de la camara): la que se multiplica por la escala del dibujo y pasa por la camara
        para dar el `transform` en px. `extra`: tipo de pieza, artes que se dibujan y avisos propios de la hoja."""
        h = e.hoja
        d = h.datos
        mundo = d.get("mundo") or d.get("cadena_mu") or afin.IDENTIDAD
        tipo = "COLOR_CARD" if h.tipo == K.CC01_MODULO else ("BITMAP" if d.get("mapa") is not None else "READ")
        extra = {"tipo": tipo, "artes": sorted(d.get("artes", ())), "avisos": list(d.get("avisos", []))}
        if d.get("ref") is not None:
            extra["dibujo"] = d["ref"].ruta_relativa                 # el .tvg de origen (ruta relativa a la escena): el plano guarda su sha256
        return {"source": h.ruta, "ports": [int(x) for x in e.camino], "matrix": afin.a_scene_ir(mundo), "depth": float(h.z_mu), "extra": extra}

    # ------------------------------------------------------------------ efectos del paso 3c
    @staticmethod
    def zoom(cam: Camara) -> float:
        """BL02: zoom de camara `nZ / z_camara` (en campos): 1 con la camara de omision, 1,5 a z = 8."""
        m = cam.metricas
        return m.nZ * m.kz / cam.z_camara if cam.z_camara > 0 else 1.0

    def escalas_de(self, entradas: list[Entrada], cam: Camara) -> list[float]:
        """BL02: `S` de cada dibujo que alimenta un efecto: escala propia x PEG x zoom de camara (un READ) o 1 (una tarjeta). Atraviesa composites y efectos."""
        out: list[float] = []
        for e in entradas:
            if e.hoja is not None:
                out.append(e.hoja.datos.get("S", 1.0) * (self.zoom(cam) if e.hoja.tipo == "READ" else 1.0))
            out += self.escalas_de(e.hijos or [], cam)
            if e.fx is not None:
                out += self.escalas_de(e.fx.get("fuente", []), cam)
        return out

    def escala_de(self, e: Entrada, cam: Camara, truck: bool) -> float:
        """`S` del efecto de `e`. `Truck_Factor = N`: 1. Con dibujos de escalas distintas (no medido, BL02) se toma la del que queda delante, con aviso."""
        if not truck:
            return 1.0
        ss = self.escalas_de(e.fx.get("fuente", []), cam)
        if not ss:
            return 1.0
        if max(ss) - min(ss) > 1e-6 * max(1.0, max(ss)):
            self.avisos.append(f"BL02: {e.ruta} recibe dibujos de escalas distintas ({min(ss):.3g} a {max(ss):.3g}): no medido, se usa la del que queda delante")
        return ss[-1]

    def fx_blur(self, e: Entrada, cam: Camara) -> dict | None:
        """BL01-BL03: grupo con el sigma del `GAUSSIANBLUR-PLUGIN` (la entrada ya lleva su matte y su transformacion)."""
        p = e.fx
        hijos = self.emitir(p["fuente"], cam)
        if not hijos:
            return None
        W = cam.res.ancho
        S = self.escala_de(e, cam, p["truck"])
        sv, ang, uni = None, 0.0, False
        if p["dir"]:                                                       # BL01/BL07: `Directional = Y`, Blurriness se ignora; un sigma por eje
            sigma, sv = F.sigma_gauss(p["h"], S, W, p["iter"]), F.sigma_gauss(p["v"], S, W, p["iter"])
            B = max(p["h"], p["v"])
            ang, uni = math.radians(p["ang"]), bool(p["uni"])
        else:
            sigma, B = F.sigma_gauss(p["B"], S, W, p["iter"]), p["B"]
        self._avisos_bl07(e.ruta, p, B, S, W)
        if p["m"] is not None:                                             # BL03: un matte uniforme escala el sigma, sin cuantizar
            sigma *= max(0.0, min(1.0, p["m"]))
            sv = None if sv is None else sv * max(0.0, min(1.0, p["m"]))
        n = {"type": "group", "id": e.ruta, "children": hijos}
        if sv is None:
            if sigma >= 0.05:
                n["blur"] = min(512.0, sigma)
            return n
        sv = sv if sv >= 0.05 else 0.0
        sigma = sigma if sigma >= 0.05 else 0.0
        if sigma == 0.0 and sv == 0.0:
            return n
        n["blur"] = min(512.0, sigma)
        if abs(sigma - sv) > 1e-9 or uni:                                  # BL07: campos aditivos de scene_ir (docs/formato/scene-ir.md §7.1)
            n["blur_v"] = min(512.0, sv)
            if abs(ang) > 1e-12:
                n["blur_angle"] = ang
            if uni:
                n["blur_one_sided"] = True
        return n

    def _avisos_bl07(self, ruta: str, p: dict, B: float, S: float, W: float) -> None:
        """BL07: lo que la entrega declara sin medir va con aviso (no se inventa): k fuera de 100/162, Iterations > 1 o 960x540 con k > 21."""
        ks = [F.k_gauss(p["h"], S, W), F.k_gauss(p["v"], S, W)] if p["dir"] else [F.k_gauss(B, S, W)]
        k = max(ks)
        if F.fuera_de_lo_medido_gauss(max(p["h"], p["v"]) if p["dir"] else B, S, W, p["dir"]):
            tope = F.BL07_K_DIRECCIONAL if p["dir"] else F.BL07_K_ISOTROPICO
            self.avisos.append(f"BL07: k = {k} en {ruta} (> {tope}): fuera de lo medido, se extrapola la ley de sigma(k)")
        if k > F.BL01_K_VALIDO and p["iter"] > 1:
            self.avisos.append(f"BL07: Iterations = {p['iter']} con k = {k} en {ruta}: no medido con k > {F.BL01_K_VALIDO}, se suman varianzas como con k pequeno")
        if k > F.BL01_K_VALIDO and abs(W - 1920.0) > 1e-6:
            self.avisos.append(f"BL07: k = {k} a {W:g} px de ancho en {ruta}: sigma(k) solo se midio a 1920x1080 con k > {F.BL01_K_VALIDO}")
        if p["dir"] and p["uni"] and p["iter"] > 1:
            self.avisos.append(f"BL07: Iterations = {p['iter']} con Bidirectional = N en {ruta}: no medido (el corrimiento se multiplicaria), se usa sqrt(n) * sigma")

    def fx_luz(self, e: Entrada, cam: Camara) -> dict | None:
        """GL01-GL04 y BL05: capa de color uniforme recortada por la entrada desenfocada (`sigma = f(RADIUS * S * W/1920)`, GL02)."""
        p = e.fx
        fuente = self.emitir(p["fuente"], cam)
        if not fuente:
            return None
        W, H = cam.res.ancho, cam.res.alto
        S = self.escala_de(e, cam, p["truck"])
        if F.fuera_de_lo_medido_radio(p["radio"], S, W):
            self.avisos.append(f"GL02: RADIUS * S * W/1920 = {p['radio'] * S * W / 1920:.1f} en {e.ruta} (> {F.GL02_X_MAXIMO:g}): fuera de lo medido, se extrapola")
        sigma = F.sigma_radio(p["radio"], S, W)
        src = {"type": "group", "id": f"fuente({e.ruta})", "children": fuente}
        if sigma >= 0.05:
            src["blur"] = min(512.0, sigma)
        n = {"type": "shape", "id": e.ruta, "geometry": {"rect": {"x": 0, "y": 0, "width": W, "height": H}},
             "fill": {"paint": {"type": "solid", "color": F.hex_rgb(p["rgb"])}}, "mattes": [{"source": src, "mode": "inside"}]}
        if p["opacidad"] < 1.0:
            n["opacity"] = max(0.0, p["opacidad"])
        return n

    def fx_burnin(self, e: Entrada, cam: Camara) -> dict | None:
        """BI01-BI03: texto del `BurnIn` como rutas, con la matriz de la cadena (escala por eje respecto del centro y posicion despues de escalar)."""
        p: T.ParametrosBurnIn = e.fx["params"]
        W, H = cam.res.ancho, cam.res.alto
        textos = T.lineas_de(p, self.f, self.escena.fps, self.escena.ruta.parent.name)
        ruta_fuente = T.buscar_fuente(e.fx["fuente_tipografica"])
        if ruta_fuente is None:
            self.avisos.append(f"BI01: no hay fuente '{e.fx['fuente_tipografica']}' en el sistema (ni PEGCRAFT_FUENTE): el BurnIn {e.ruta} se queda sin texto")
            return None
        try:
            fuente = T.Fuente.abrir(ruta_fuente)
        except Exception as ex:                                            # noqa: BLE001  (fontTools ausente o archivo ilegible)
            self.avisos.append(f"BI01: no se pudo abrir la fuente ({ex.__class__.__name__}: {ex}): el BurnIn {e.ruta} se queda sin texto (extra `burnin`: fontTools)")
            return None
        formas = T.nodos_burnin(fuente, p, textos, W, H, e.ruta)
        if not formas:
            return None
        # BI03/BI04: cadena aguas arriba. Con una TARJETA en la cadena el bloque va x1; con un READ, un PEG, un PEG de PEG o nada (BI04) va x2 respecto del
        # centro del lienzo y el desplazamiento del PEG tambien se duplica (matriz total = 2 x cadena). Con un READ cuenta ademas su escala propia (BI03).
        hojas = [h for h in self.hojas_de(e.fx["fuente"])]
        if hojas:
            h = hojas[-1]
            campos, mu = h.datos["campos"], h.datos["cadena_mu"]
            f = T.BI04_FACTOR_SIN_TARJETA if h.tipo == "READ" else 1.0
            ex, ey = h.datos["escala_propia"] if h.tipo == "READ" else (1.0, 1.0)
            if h.tipo == "READ" and (abs(self.ev.canales(h.ruta, self.f)["offset.x"]) > 1e-9 or abs(self.ev.canales(h.ruta, self.f)["offset.y"]) > 1e-9):
                self.avisos.append(f"BI03: el offset del READ {h.ruta} que alimenta al BurnIn {e.ruta} no esta medido (solo escala y PEG): se ignora")
        else:
            campos, mu, ex, ey = self.cadena_campos(e.ruta)[0], self.cadena(e.ruta)[0], 1.0, 1.0
            f = T.BI04_FACTOR_SIN_TARJETA
        z = self.cadena_campos(e.ruta)[1] if not hojas else 0.0
        if abs(z) > T.BI04_Z_DESPRECIABLE:
            self.avisos.append(f"BI03: el PEG de {e.ruta} tiene Z = {z:g}: solo se midio Z = +3 (agranda x1,139) y Z = 0,004 no cuenta; se ignora")
        sx = math.hypot(mu[0][0], mu[1][0]) * ex * f                       # BI03: escala por eje (norma de las columnas de `R S`, en `mu`) ...
        sy = math.hypot(mu[0][1], mu[1][1]) * ey * f
        giro = math.degrees(math.atan2(mu[1][0], mu[0][0]))                 # ... y giro: angulo de la primera columna
        giro = 0.0 if abs(giro) < 1e-9 else giro
        if giro:
            self.avisar_giro_burnin(e.ruta, h.ruta if hojas else e.ruta)
        m = self.m
        px_y = H / (2.0 * m.nY)                                            # BI03: 1 unidad de position/y = H/48 px (con nY = 24)
        px_x = px_y * m.aX / m.aY                                          # y de position/x = W/64 px
        transform = T.matriz_cadena(sx, sy, f * campos[0][2] * px_x, -f * campos[1][2] * px_y, W, H, giro)       # BI04: el desplazamiento tambien x f
        n = {"type": "group", "id": e.ruta, "children": formas}
        if any(abs(a - b) > 1e-12 for a, b in zip(transform, (1, 0, 0, 1, 0, 0))):
            n["transform"] = transform
        return n

    def avisar_giro_burnin(self, ruta_burnin: str, ruta_cadena: str) -> None:
        """BI03 (correccion): lo que sigue sin medirse del giro del PEG: pivote distinto del centro y rotacion 3D (`rotation/separate`)."""
        arriba = self.ev.cadena(ruta_cadena, propio="nunca")
        if not arriba:
            return
        peg = arriba[0]
        c = self.ev.canales(peg, self.f)
        if abs(c.get("pivote.x", 0.0)) > 1e-9 or abs(c.get("pivote.y", 0.0)) > 1e-9:
            self.avisos.append(f"BI03: el PEG {peg} que gira el BurnIn {ruta_burnin} tiene pivote distinto de cero: el giro con pivote propio no esta medido (se gira respecto del centro del lienzo)")
        if str(self.escena.atributo(peg, "rotation", "separate") or "").strip().lower() in ("y", "yes", "true", "1"):
            self.avisos.append(f"BI03: el PEG {peg} tiene rotation/separate = true: la rotacion 3D no esta medida, solo el giro 2D `angle`")

    def hojas_de(self, entradas: list[Entrada]):
        """Hojas (READ / COLOR_CARD) que alimentan a `entradas`, atravesando composites y efectos, de atras hacia adelante."""
        out = []
        for e in entradas:
            if e.hoja is not None:
                out.append(e.hoja)
            out += self.hojas_de(e.hijos or [])
            if e.fx is not None:
                out += self.hojas_de(e.fx.get("fuente", []))
        return out

    def mattes_ir(self, e: Entrada, cam: Camara) -> list[dict]:
        """M01-M03: cada fuente es un grupo en el espacio del padre de `e` (todas las capas llevan ya su transformacion a px del lienzo, y los
        grupos de composite no transforman, asi que imagen y matte comparten padre). Una fuente sin nada que dibujar es un grupo sin hijos (VACIO)."""
        return [{"source": {"type": "group", "id": f"matte({e.ruta})", "children": self.emitir(fuente, cam)}, "mode": modo}
                for modo, fuente in e.mattes]


def hornear(xstage, fotograma: int, salida: str | None = None, fondo: str = "gris", procedencia: bool = False, cache=None) -> Horneado:
    """Hornea un fotograma. `salida`: ruta del nodo WRITE/DISPLAY (por omision el primer WRITE encendido). `fondo`: `gris` o `transparente`.
    `procedencia=True`: documento `scene_ir` 1.3 con `piece` en cada pieza (identidad estable entre fotogramas, matriz mundo, orden, profundidad); la imagen es
    la misma que sin ella. Por omision `False`: el documento es el de siempre (1.1 o 1.2) y lo lee cualquier lector.
    `cache`: una `cache.CacheEscena` de esta escena para no releer paletas, texturas y dibujos entre fotogramas; el documento es el mismo que sin ella, pero
    comparte objetos con la cache (no modificarlo)."""
    if fondo not in FONDOS:
        raise ValueError("fondo debe ser 'gris' o 'transparente'")
    avisos: list[str] = []
    cx = _Contexto(xstage, fotograma, fondo, avisos, procedencia, cache)
    esc = cx.escena
    nodo_salida = elegir_salida(esc, salida, avisos)
    nodo_cam = elegir_camara(esc, avisos)
    cadena_cam, z_cam = cx.cadena(nodo_cam) if nodo_cam else (afin.IDENTIDAD, 0.0)
    cam = Camara.construir(cx.m, cx.res, esc, nodo_cam, cadena_cam, z_cam, avisos)
    canvas: dict = {"width": cx.res.ancho, "height": cx.res.alto}
    if FONDOS[fondo]:
        canvas["background"] = FONDOS[fondo]
    capas: list[dict] = []
    if cam is not None:
        ap = Apilador(esc, cx.hoja_de, avisos, valor=lambda r, k: cx.ev.valor(r, k, cx.f), aplicar_peg=cx.hoja_con_peg)
        capas = cx.emitir(ap.desde_salida(nodo_salida), cam)
        if any("blend" in n for n in capas):
            # BM03: Harmony mezcla sobre la imagen que renderiza (transparente), no sobre el gris de vista: la salida va en un grupo aislado
            capas = [{"type": "group", "id": "imagen", "children": capas}]
        for a in ap.avisos_de_cruce():
            avisos.append(a)
    if procedencia:
        PR.numerar(capas)
    for a, n in sorted(cx.avisos_read.items()):
        avisos.append(f"{a} ({n} READ dibujado(s))")
    if cx.aviso_tx01():
        avisos.append(cx.aviso_tx01())
    avisos.extend("lector: " + a for a in esc.avisos if ("lector: " + a) not in avisos)
    unicos = list(dict.fromkeys(avisos))
    resumen = {"fotograma": cx.f, "salida": nodo_salida, "camara": cam.origen if cam else None, "lienzo": [cx.res.ancho, cx.res.alto],
               "dibujados": dict(cx.dibujados), "recortados_por_profundidad": cx.recortados}
    version = 1.3 if procedencia else (1.2 if cx.hay_imagen or TX.hay_imagen(capas) else 1.1)
    return Horneado({"scene_ir": version, "canvas": canvas, "layers": capas}, unicos, resumen)
