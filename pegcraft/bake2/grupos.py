"""Grupos apagados (Paso 5i, V02b y V02c: enmiendas a V02 y a PA02c).

Un grupo apagado no emite su contenido ni deja pasar sus entradas (V02), SALVO que su interior sea una cadena pura de una entrada a una salida: entonces es
transparente y la imagen que llega a su entrada sale igual que si el grupo no existiera. Los PEG de dentro siguen transformando siempre (no dependen del
apagado del grupo) y los apagados de los nodos de dentro no cuentan.

Cadena pura (medida con 7 casos positivos y 11 negativos):

  - el grupo tiene exactamente un cable de entrada y uno de salida;
  - dentro hay un MULTIPORT_IN, un MULTIPORT_OUT y un unico camino `entrada -> n1 -> ... -> nk -> salida` (cada nodo con un solo cable de entrada y uno de salida);
  - no hay nada mas: ni nodo suelto, ni fuente interna (un READ o un PEG propios), ni rama sin salida, ni segunda entrada, ni segunda cadena;
  - los nodos de la cadena son COMPOSITE, READ o PEG, y se enlazan por el puerto 0.

V02c (paso 5k) agrega la condicion de INTERFAZ: el `MULTIPORT_IN` del grupo declara EXACTAMENTE 1 puerto y el `MULTIPORT_OUT` EXACTAMENTE 1 (se cuentan los `<port>`
declarados, tengan cable o no), el tipo del puerto de entrada es el de la senal que lo alimenta (IMAGE para una imagen, PEG para un PEG) y el de salida es del mismo
tipo. Si algo de eso falla, el grupo apagado emite vacio (V02), sin aviso: es lo medido.

Lo que la entrega no midio (cutters, mattes, efectos o grupos anidados en la cadena; otros puertos; un grupo sin nodos) no se inventa: el grupo se queda como V02
(emite vacio) y `analizar` devuelve un aviso.
"""
from __future__ import annotations

from sightread.lector.tipos import TIPO_MULTIPORT_IN, TIPO_MULTIPORT_OUT

TIPOS_DE_CADENA = frozenset({"COMPOSITE", "READ", "PEG"})       # V02b: los unicos tipos medidos dentro de una cadena pura
_TIPO_DE_SENAL = {"READ": "IMAGE", "COMPOSITE": "IMAGE", "PEG": "PEG"}   # V02c: el tipo de puerto que lleva la salida de un nodo medido


def _tipo_de_puerto(escena, nodo: str, puerto: int) -> str | None:
    """Tipo declarado del puerto `puerto` de un `MULTIPORT_IN`/`MULTIPORT_OUT`, o `None` si no lo declara."""
    return dict(escena.puertos_declarados(nodo)).get(puerto)


def _tipo_de_senal(escena, cable) -> str | None:
    """V02c: `IMAGE` o `PEG` segun lo que sale por `cable.origen`/`cable.puerto_origen`; `None` si el origen no es de los medidos (un cutter, un efecto...). Un
    grupo origen dice su tipo por el puerto declarado de su `MULTIPORT_OUT`; el `MULTIPORT_IN` de un grupo que contiene al grupo, por el suyo."""
    n = escena.nodos.get(cable.origen)
    if n is None:
        return None
    if n.tipo == TIPO_MULTIPORT_IN:
        return _tipo_de_puerto(escena, n.ruta, cable.puerto_origen)
    if n.tipo == "GROUP":
        mpo = [h for h in escena.hijos(n.ruta) if escena.nodos[h].tipo == TIPO_MULTIPORT_OUT]
        return _tipo_de_puerto(escena, mpo[0], cable.puerto_origen) if len(mpo) == 1 else None
    return _TIPO_DE_SENAL.get(n.tipo)


def grupo_apagado_de(escena, ruta: str) -> str | None:
    """Ruta del grupo apagado mas externo que contiene a `ruta`, o `None`. La bandera propia del nodo no cuenta."""
    n = escena.nodos.get(escena.ruta_norm(ruta))
    a = escena.nodos.get(n.grupo) if n is not None else None
    mas_externo = None
    while a is not None:
        if a.apagado:
            mas_externo = a.ruta
        a = escena.nodos.get(a.grupo)
    return mas_externo


def analizar(escena, grupo: str) -> tuple[int | None, str | None]:
    """`(puerto de entrada, aviso)`: el puerto por el que entra la imagen si el grupo es una cadena pura medida (transparente cuando esta apagado), o
    `(None, aviso)` si no lo es. `aviso` solo se da cuando la forma es de cadena pero lo que lleva dentro no esta medido."""
    hijos = escena.hijos(grupo)
    mpi = [h for h in hijos if escena.nodos[h].tipo == TIPO_MULTIPORT_IN]
    mpo = [h for h in hijos if escena.nodos[h].tipo == TIPO_MULTIPORT_OUT]
    internos = [h for h in hijos if h not in mpi and h not in mpo]
    if len(mpi) != 1 or len(mpo) != 1 or not internos:
        return None, None
    entradas = [c for c in escena.cables if c.destino == grupo]
    salidas = [c for c in escena.cables if c.origen == grupo]
    if len(entradas) != 1 or len(salidas) != 1:
        return None, None
    dentro = [c for c in escena.cables if c.grupo == grupo]
    actual, camino, enlaces = mpi[0], [], []
    while True:
        sal = [c for c in dentro if c.origen == actual]
        if len(sal) != 1:
            return None, None
        enlaces.append(sal[0])
        d = sal[0].destino
        if d == mpo[0]:
            break
        if d not in internos or d in camino or len([c for c in dentro if c.destino == d]) != 1:
            return None, None
        camino.append(d)
        actual = d
    if len([c for c in dentro if c.destino == mpo[0]]) != 1 or set(camino) != set(internos):
        return None, None
    tipos = sorted({escena.nodos[h].tipo for h in camino} - TIPOS_DE_CADENA)
    if tipos:
        return None, (f"V02b: el grupo apagado {grupo} es una cadena de un camino con nodos {', '.join(tipos)}: no medido (solo COMPOSITE, READ y PEG), "
                      f"se deja como V02 (emite vacio)")
    if any((c.origen != mpi[0] and c.puerto_origen != 0) or (c.destino != mpo[0] and c.puerto_destino != 0) for c in enlaces):
        return None, f"V02b: el grupo apagado {grupo} es una cadena que se enlaza por un puerto distinto del 0: no medido, se deja como V02 (emite vacio)"
    # V02c: interfaz declarada del grupo
    pin, pout = escena.puertos_declarados(mpi[0]), escena.puertos_declarados(mpo[0])
    if not pin or not pout:
        return None, f"V02c: el grupo apagado {grupo} no declara puertos en su Multi-Port-In o en su Multi-Port-Out: no medido, se deja como V02 (emite vacio)"
    if len(pin) != 1 or len(pout) != 1:
        return None, None                                           # medido: un puerto de mas, con o sin cable, vacia el grupo
    senal = _tipo_de_senal(escena, entradas[0])
    if senal is None:
        return None, f"V02c: el grupo apagado {grupo} recibe una senal de un nodo no medido: no se sabe si el tipo de su puerto de entrada coincide, se deja como V02 (emite vacio)"
    if pin[0][1] != senal or pout[0][1] != senal:
        return None, None                                           # medido: un puerto PEG con una imagen (o al reves), o una salida de otro tipo, vacia el grupo
    if pin[0][0] != entradas[0].puerto_destino or pout[0][0] != salidas[0].puerto_origen:
        return None, f"V02c: el grupo apagado {grupo} tiene el cable en un puerto distinto del declarado: no medido, se deja como V02 (emite vacio)"
    return entradas[0].puerto_destino, None
