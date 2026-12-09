"""Efectos de composicion del Paso 3c dentro del apilador: BM01-BM03, GL01-GL04, BL01-BL06, BI01-BI03.

`Efectos` es la parte de `Apilador` que resuelve los nodos `BLEND_MODE_MODULE`, `GLOW`, `GAUSSIANBLUR-PLUGIN`, `MATTE_BLUR`, `MATTE_RESIZE` y
`BurnIn`. No dibuja nada: cada nodo se vuelve una `Entrada` (con `blend` o con `fx`) y el emisor (`hornear._Contexto`) la convierte en nodos
de `scene_ir`, porque el sigma de un desenfoque depende de la escala del dibujo (BL02) y de la resolucion, que solo se saben al emitir.

  BM01  `blendMode` del nodo -> `blend` de la capa (multiply / screen / divide; el resto sin equivalente: aviso y normal);
  BM02  nodo apagado = normal (pasa); varios en cadena: manda el ultimo; sin destino debajo sale normal (lo da el contrato, §6);
  BM03  el modo mezcla con TODO lo de debajo del mismo COMPOSITE (la lista de capas del padre) y un COMPOSITE anidado aisla: no hace falta
        nada mas, el apilado ya produce esa estructura. Varias capas sueltas en la entrada del nodo: se agrupan (se componen entre si y el grupo mezcla);
  BM04  `flashBlendMode` no se lee;
  BM05  `blendMode eMULTIPLY` (y `eSCREEN`) sin atributo `version` o con `version = 1` mezclan; con `version = 2` el nombre valido es `eMULTIPLY_OVER` y
        `eMULTIPLY` da normal; sin `blendMode` es normal;
  GL01  el GLOW emite solo luz: `P = min(1, C*A*G*a)` con `a` = alfa de la entrada desenfocada (capas de luz recortadas por la entrada);
  GL02  sigma = f(RADIUS * S * W/1920) (al emitir); GL03 modo `light`; GL04 `MULTIPLICATIVE` con `divide` (y `multiply` donde C > 1);
  BL01-BL03  desenfoque gaussiano: `k = floor(2,7*B*S*W/1920)`, `sigma = sigma(k)` (BL07: 0,9872 k hasta 40, 0,9873 k - 1,166 desde 41; `Angle` y `Bidirectional`); un matte uniforme (tarjeta) escala el sigma; matte con forma: aviso;
  BL05  MATTE_BLUR = la misma ley que el GLOW, con color uniforme; BL06 MATTE_RESIZE: sin formula, aviso y pasa;
  BI01-BI03  BurnIn: capa con el texto (y la caja), la fuente solo aporta la cadena de transformacion.

Apagado (V02, supuesto): como los demas nodos de transformacion de contenido, un efecto apagado deja pasar su puerto 0.
"""
from __future__ import annotations

import re

from . import artes as A, constantes as K, efectos as F, texto as T

_VERDADERO = ("y", "yes", "true", "1")


def _modo_ausente(valor) -> bool:
    return valor is None or (isinstance(valor, str) and not valor.strip())


class Efectos:
    """Mixin de `Apilador`: usa `self.e`, `self.avisos`, `self.valor`, `self._pasa`, `self._puerto`, `self._mattes` y `self._aviso`."""

    # ------------------------------------------------------------------ lectura de atributos
    def _leer(self, ruta: str, clave: str, defecto, avisar: bool = False):
        """Atributo del nodo en el fotograma; si falta, `defecto` (con un aviso si `avisar`: el valor cuando el XML no lo trae no esta medido,
        salvo los defectos que la entrega documenta: `avisar=False`)."""
        v = self.valor(ruta, clave)
        if v is None or (avisar and _modo_ausente(v)):
            if avisar:
                self._aviso(f"{self.e.nodos[ruta].tipo} {ruta}: falta el atributo {clave} en el XML (valor por omision no medido): se asume {defecto!r}")
            return defecto
        return v

    def _num(self, ruta: str, clave: str, defecto: float, avisar: bool = False) -> float:
        v = self._leer(ruta, clave, defecto, avisar)
        try:
            return float(v)
        except (TypeError, ValueError):
            self._aviso(f"{self.e.nodos[ruta].tipo} {ruta}: {clave} = {v!r} no es un numero: se asume {defecto}")
            return float(defecto)

    def _bool(self, ruta: str, clave: str, defecto: bool) -> bool:
        v = self._leer(ruta, clave, defecto)
        if isinstance(v, bool):
            return v
        if isinstance(v, (int, float)):
            return v != 0
        return str(v).strip().lower() in _VERDADERO

    def _rgba(self, ruta: str, base: str, defecto: tuple) -> tuple:
        return tuple(self._num(ruta, f"{base}/{c}", d) for c, d in zip(("red", "green", "blue", "alpha"), defecto))

    # ------------------------------------------------------------------ utilidades comunes
    def _capa_de(self, ruta: str, camino: tuple, fuente: list, fx: dict, blend: str = "normal"):
        """Una capa de efecto que ocupa el lugar de `fuente` en el apilado (su Z y su camino de puertos)."""
        from .apilado import Entrada, _artes_de
        e = fuente[-1] if fuente else None
        return Entrada(e.z if e is not None else 0.0, e.camino if (e is not None and len(fuente) == 1) else camino, ruta,
                       fx=dict(fx, fuente=fuente), blend=blend, artes=_artes_de(fuente))

    def _fuente(self, ruta: str, camino: tuple, ctx) -> list:
        from .apilado import ordenar
        return ordenar(self._puerto(ruta, 0, camino, ctx))

    # ------------------------------------------------------------------ BM01-BM03
    def _fx_blend(self, ruta: str, camino: tuple, ctx):
        from .apilado import Entrada, _artes_de
        pasa = self._pasa(ruta, camino, ctx)
        if pasa is not None:
            return pasa                                    # BM02 / V02: apagado = normal, la fuente no desaparece
        ents = self._fuente(ruta, camino, ctx)
        if not ents:
            return []
        crudo = self.valor(ruta, "blendMode")
        if _modo_ausente(crudo):
            self._aviso(f"BM01: falta blendMode en {ruta}: se dibuja normal")
            return ents
        crudo = str(crudo).strip()
        version = (A.atributo_xml(self.e, ruta, "blendMode", "version") or "").strip()
        if crudo in K.BM01_MODOS:
            modo = K.BM01_MODOS[crudo]                    # nombres de la version 2 (`_OVER`); la version 1 tambien acepta `eMULTIPLY_OVER` (BM05)
        elif crudo in K.BM05_V1_MODOS and version in ("", "1"):
            modo = K.BM05_V1_MODOS[crudo]                 # BM05: `eMULTIPLY` (y `eSCREEN`) sin atributo `version` o de version 1 SI mezclan
        elif crudo == "eMULTIPLY":
            modo = "normal"                               # BM05: `eMULTIPLY` con `version = 2` da normal (alli el valido es `eMULTIPLY_OVER`)
        else:
            self._aviso(f"BM01: blendMode {crudo!r} en {ruta} no es un valor medido: se dibuja normal (version {version or 'sin atributo'})")
            return ents
        if modo is None:
            self._aviso(f"BM01: {crudo} en {ruta} no tiene equivalente en scene_ir (solo normal, multiply, screen y divide): se dibuja normal")
            return ents
        if modo == "divide":
            self._aviso(f"BM01: Dividir en {ruta}: igual con alfa 1; con alfa parcial no esta medido (BM02 solo midio normal, multiplicar y pantalla)")
        if modo == "normal":
            for e in ents:                                 # BM02: manda el ultimo de la cadena
                e.blend = "normal"
            return ents
        if len(ents) == 1:
            ents[0].blend = modo                           # BM02: en cadena manda el ultimo
            return ents
        # varias capas sueltas (composite passthrough): la imagen del nodo es su composicion, y esa composicion mezcla (BM03 2)
        return [Entrada(ents[-1].z, camino, ruta, hijos=ents, blend=modo, artes=_artes_de(ents))]

    # ------------------------------------------------------------------ BL01-BL03
    def _matte_de_desenfoque(self, ruta: str, ctx):
        """BL03: factor uniforme `m` del puerto 1 (tarjeta de alfa `m`; `INVERT_MATTE_PORT` -> `1 - m`); `None` si no hay matte o no es uniforme."""
        if not self.e.fuentes(ruta, 1):
            return None
        ms = self._mattes(ruta, 1, A.MODO_DENTRO, ctx)
        if not ms:
            return None                                    # fuente ausente (apagada...): sin matte
        ents = ms[0][1]
        if not ents:
            m = 0.0                                        # fuente vacia: alfa 0
        elif len(ents) == 1 and ents[0].hoja is not None and ents[0].hoja.tipo == K.CC01_MODULO and not ents[0].mattes:
            m = ents[0].hoja.datos["rgba"][3] / 255.0
        else:
            self._aviso(f"BL03: el matte del puerto 1 de {ruta} tiene forma (radio variable por pixel): no es expresable en scene_ir, se desenfoca sin matte")
            return None
        return 1.0 - m if A.bandera(self.e, ruta, "INVERT_MATTE_PORT", False) else m

    def _fx_gauss(self, ruta: str, camino: tuple, ctx):
        pasa = self._pasa(ruta, camino, ctx)
        if pasa is not None:
            return pasa
        ents = self._fuente(ruta, camino, ctx)
        if not ents:
            return []
        direccional = self._bool(ruta, "directional", False)
        fx = {"tipo": "blur", "ley": "gauss", "dir": direccional, "B": self._num(ruta, "blurriness", 0.0, avisar=True),
              "h": self._num(ruta, "horizontal", 0.0) if direccional else 0.0, "v": self._num(ruta, "vertical", 0.0) if direccional else 0.0,
              "ang": self._num(ruta, "angle", 0.0) if direccional else 0.0,                 # BL07: grados; gira el eje H
              "uni": direccional and not self._bool(ruta, "bidirectional", True),             # BL07: Bidirectional = N -> media gaussiana sobre H
              "iter": max(1, int(self._num(ruta, "iterations", 1))), "truck": self._bool(ruta, "truckFactor", True),
              "m": self._matte_de_desenfoque(ruta, ctx)}
        if self._bool(ruta, "repeatEdgePixels", False):
            self._aviso(f"BL04: Repeat_Edge_Pixels = Y en {ruta}: sin modelar (multiplica la masa por 2,38); se ignora")
        capa = self._capa_de(ruta, camino, ents, fx)
        if len(ents) == 1 and ents[0].blend != "normal":
            capa.blend, ents[0].blend = ents[0].blend, "normal"
            self._aviso(f"BL01: blend antes de un desenfoque en {ruta}: orden no medido, el modo se aplica al resultado desenfocado")
        return [capa]

    # ------------------------------------------------------------------ GL01-GL04
    def _fx_glow(self, ruta: str, camino: tuple, ctx):
        pasa = self._pasa(ruta, camino, ctx)
        if pasa is not None:
            return pasa
        ents = self._fuente(ruta, camino, ctx)
        if not ents:
            return []
        radio = self._num(ruta, "radius", 0.0, avisar=True)
        color = self._rgba(ruta, "color", (100.0, 100.0, 100.0, 255.0))          # GL01: valor del nodo recien creado (100, 100, 100, 255)
        ganancia = self._num(ruta, "colourGain", 1.0)
        if str(self.valor(ruta, "blurType") or "").strip().upper() == "DIRECTIONAL":
            self._aviso(f"GL04: glow direccional en {ruta}: nucleo no medido, se dibuja como radial")
        k = F.producto_luz(color, ganancia)
        base = {"tipo": "luz", "radio": radio, "truck": self._bool(ruta, "truckFactor", True)}
        capas = []
        if self._bool(ruta, "multiplicative", False):                              # GL04
            for c in F.capas_divide(k):
                capas.append(self._capa_de(ruta, camino, ents, dict(base, rgb=c["rgb"], opacidad=1.0), blend=c["modo"]))
        else:                                                                      # GL01 + GL03
            luces, recortado = F.capas_de_luz(k)
            if recortado:
                self._aviso(f"GL01: ganancia de {ruta} mayor que {F.MAX_CAPAS_LUZ} (C*A*G = {max(k):.2f}): la luz se recorta a {F.MAX_CAPAS_LUZ} capas")
            for c in luces:
                capas.append(self._capa_de(ruta, camino, ents, dict(base, rgb=c["rgb"], opacidad=c["opacidad"]), blend="light"))
        return capas

    def _fx_matte_blur(self, ruta: str, camino: tuple, ctx):
        pasa = self._pasa(ruta, camino, ctx)
        if pasa is not None:
            return pasa
        ents = self._fuente(ruta, camino, ctx)
        if not ents:
            return []
        color = self._rgba(ruta, "color", (255.0, 255.0, 255.0, 255.0))             # BL05: color por omision blanco
        ganancia = self._num(ruta, "colourGain", 1.0)
        if color[3] != 255.0:
            self._aviso(f"BL05: COLOR.ALPHA = {color[3]:g} en {ruta}: el alfa del color del MATTE_BLUR no esta medido, se ignora")
        if ganancia > 1.0:
            self._aviso(f"BL05: COLOUR_GAIN = {ganancia:g} en {ruta}: el alfa se recorta a 1 despues de multiplicar y no se expresa con un relleno fijo; se usa 1")
        fx = {"tipo": "luz", "radio": self._num(ruta, "radius", 0.0, avisar=True), "truck": self._bool(ruta, "truckFactor", True),
              "rgb": color[:3], "opacidad": max(0.0, min(1.0, ganancia))}
        return [self._capa_de(ruta, camino, ents, fx)]

    def _fx_matte_resize(self, ruta: str, camino: tuple, ctx):
        pasa = self._pasa(ruta, camino, ctx)
        if pasa is not None:
            return pasa
        ents = self._puerto(ruta, 0, camino, ctx)
        r = self.valor(ruta, "radius")
        if r not in (None, "", 0, 0.0, "0", "0.0"):
            self._aviso(f"BL06: MATTE_RESIZE radius = {r} en {ruta}: sin formula cerrada (BL06 parcial), no hay aproximacion: el matte pasa sin agrandar ni achicar")
        return ents

    # ------------------------------------------------------------------ BI01-BI03
    def _fx_burnin(self, ruta: str, camino: tuple, ctx):
        pasa = self._pasa(ruta, camino, ctx)
        if pasa is not None:
            return pasa
        ents = self._fuente(ruta, camino, ctx)
        info = self.valor(ruta, "printinfo")
        if info is None:
            self._aviso(f"BI01: falta printinfo en {ruta}: se asume el texto por omision {T.PRINTINFO_POR_OMISION!r} (no medido)")
            info = T.PRINTINFO_POR_OMISION
        p = T.ParametrosBurnIn(
            size=self._num(ruta, "size", 36.0), frame_offset=int(self._num(ruta, "frameoffset", 0)),
            dibujar_numero=self._bool(ruta, "drawframenumber", True), dibujar_timecode=self._bool(ruta, "drawtimecode", True),
            info=str(info), alineacion=str(self._leer(ruta, "alignment", "Left")), caja=self._bool(ruta, "drawbackgroundbox", False),
            color_texto=self._rgba(ruta, "textcolor", (255.0, 255.0, 255.0, 255.0)),
            color_caja=self._rgba(ruta, "backgroundcolor", (255.0, 255.0, 255.0, 255.0)))
        if re.search(r"%[ej]", p.info):
            self._aviso(f"BI06: PrintInfo de {ruta} lleva %e o %j: se sustituyen por '{T.PRINTINFO_ENTORNO}' (valor medido en una instalacion; depende de la maquina)")
        fuente = str(self.valor(ruta, "font") or "arial")
        capa = self._capa_de(ruta, camino, ents, {"tipo": "burnin", "params": p, "fuente_tipografica": fuente})
        return [capa]
