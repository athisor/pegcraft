"""Variantes de una variable para el «juez» (un PC que renderiza escenas y devuelve PNG), solo con la biblioteca estándar.

Cinco subcomandos, todos con `--json`. Los cuatro que escriben producen una COPIA del `.xstage`: todo lo demás queda byte a byte (se verifica
y se informa cuántas líneas cambiaron) y se conservan los finales de línea. Nunca se crea, recalcula ni copia una firma: lo que el archivo
traiga se trata como dato opaco (ver `sintetico/LEEME.md`).

    apagar-tipo  todos los módulos de un TIPO con `<disabled val="true"/>` en sus `<options>` (o un `<options>` nuevo tras la apertura)
    spline-cero  `splineOffset` x/y/z = 0 en los módulos de NOMBRE (todos los que se llamen así) o en todos con `--todos`
    peg-valor    un canal (`x|y|z`) de `position` de UN PEG (nombre + `pos` del XML) fijo a un valor, sin columna
    metricas     inserta `<metrics .../>` antes de `<resolution>` (escenas sin `metrics`)
    png-comparar compara dos PNG: píxeles distintos (umbral por canal), caja que los contiene y desplazamiento entero estimado (solo lee)

Uso (PowerShell 5.1), desde la raíz del repositorio:
    python -I tools\\variante.py apagar-tipo ORIGINAL SALIDA TIPO [--json]
    python -I tools\\variante.py spline-cero ORIGINAL SALIDA (--nombre N [--nombre M ...] | --todos) [--json]
    python -I tools\\variante.py peg-valor ORIGINAL SALIDA --nombre N --pos X,Y,N --canal x --valor 0.5 [--cuadros 1-24,30] [--json]
    python -I tools\\variante.py metricas ORIGINAL SALIDA [--aspecto 4:3] [--unidades 24,24,12] [--reemplazar] [--json]
    python -I tools\\variante.py png-comparar A.png B.png [--umbral 8] [--alfa] [--max-desp 8] [--mascara MASCARA.png] [--json]

Reglas de salida: nunca el propio original, ni dentro de las carpetas declaradas en `SIGHTREAD_RUTAS_PROTEGIDAS` (o `PROTEGIDAS`).

`peg-valor` y la trayectoria 3D: si el PEG tiene `attr3dpath` y `separate=false`, la posición sale de la trayectoria y los campos x/y/z no se leen.
Para que un campo estático mande hay que pasar `separate` a true. Eso solo equivale a «cambiar solo ese canal» si los OTROS dos canales de la
trayectoria coinciden con sus campos (con campos en 0: trayectoria 0,0,0 en los otros dos canales) en los cuadros medidos. Se verifica con
`sightread.lector.Evaluador.canales` sobre los cuadros de `--cuadros` (por omisión, todos) y, si no se cumple, se avisa (la copia se escribe igual).

Procedencia: edición textual de copias (regla de sala limpia de `sintetico/LEEME.md`); la lectura de valores usa solo la API pública del lector.
"""
from __future__ import annotations

import argparse
import json
import ntpath
import os
import re
import struct
import sys
import zlib
from collections import Counter
from itertools import accumulate
from pathlib import Path
from xml.etree import ElementTree as ET

# El paquete se llama `sightread`: su carpeta padre (la del repo) va al path, sin rutas fijas.
sys.path.insert(0, str(Path(__file__).resolve().parents[2]))

# Carpetas donde nunca se escribe (comparación por componentes, sin distinguir mayúsculas). Se configuran por entorno (`SIGHTREAD_RUTAS_PROTEGIDAS`).
PROTEGIDAS: tuple[str, ...] = ()


class ErrorVariante(Exception):
    """Error de uso o de datos con mensaje claro para quien llama."""


# ------------------------------------------------------------------ rutas y escritura

def _rutas_protegidas() -> tuple[str, ...]:
    extra = [p.strip() for p in os.environ.get("SIGHTREAD_RUTAS_PROTEGIDAS", "").split(os.pathsep) if p.strip()]
    return (*PROTEGIDAS, *extra)


def _partes(ruta) -> tuple[str, ...]:
    p = ntpath.normcase(ntpath.normpath(ntpath.abspath(os.path.realpath(str(ruta)))))
    d, resto = ntpath.splitdrive(p)
    return (d,) + tuple(x for x in resto.replace("/", "\\").split("\\") if x)


def salida_protegida(ruta) -> str | None:
    """La carpeta protegida que contiene ``ruta``, o ``None``."""
    pr = _partes(ruta)
    for prot in _rutas_protegidas():
        pp = _partes(prot)
        if pr[:len(pp)] == pp:
            return prot
    return None


def _comprobar_salida(origen, salida) -> Path:
    o, s = Path(origen), Path(salida)
    if _partes(o) == _partes(s) or (s.exists() and o.exists() and os.path.samefile(o, s)):
        raise ErrorVariante(f"la salida no puede ser el original: {s}")
    prot = salida_protegida(s)
    if prot:
        raise ErrorVariante(f"la salida {s} está dentro de {prot}, donde no se escribe")
    return s


def _leer(origen) -> str:
    try:
        datos = Path(origen).read_bytes()
    except OSError as e:
        raise ErrorVariante(f"no se puede leer {origen}: {e}") from None
    try:
        return datos.decode("utf-8")
    except UnicodeDecodeError as e:
        raise ErrorVariante(f"{origen} no es UTF-8: {e}") from None


def _nl(t: str) -> str:
    return "\r\n" if "\r\n" in t[:2000] else "\n"


def _aplicar(t: str, ediciones: list[tuple[int, int, str]]) -> str:
    partes, ult = [], 0
    for a, b, nuevo in sorted(ediciones):
        if a < ult:
            raise ErrorVariante("ediciones superpuestas (error interno)")
        partes.append(t[ult:a])
        partes.append(nuevo)
        ult = b
    partes.append(t[ult:])
    return "".join(partes)


def _lineas(t: str) -> list[str]:
    return t.split("\n")


def diferencia_lineas(a: str, b: str) -> tuple[int, int]:
    """(líneas que están en ``a`` y no en ``b``, líneas que están en ``b`` y no en ``a``), como multiconjuntos (lineal, sin orden)."""
    ca, cb = Counter(_lineas(a)), Counter(_lineas(b))
    return sum((ca - cb).values()), sum((cb - ca).values())


def _escribir(origen, salida, t: str, ediciones: list[tuple[int, int, str]], extra: dict, avisos: list[str]) -> dict:
    """Aplica las ediciones, escribe la copia y verifica: lo escrito es lo calculado, es XML bien formado y fuera de las ediciones es idéntico."""
    if not ediciones:
        raise ErrorVariante("no hay nada que cambiar (la copia sería idéntica al original); no se escribe")
    s = _comprobar_salida(origen, salida)
    nuevo = _aplicar(t, ediciones)
    s.parent.mkdir(parents=True, exist_ok=True)
    s.write_bytes(nuevo.encode("utf-8"))
    escrito = s.read_bytes().decode("utf-8")
    if escrito != nuevo:
        raise ErrorVariante("lo escrito no coincide con lo calculado (error interno)")
    # Fuera de las ediciones, byte a byte: se reconstruye el original quitando los textos nuevos de la salida.
    pos, rec, off = 0, [], 0
    for a, b, n in sorted(ediciones):
        rec.append(escrito[pos:a + off])
        rec.append(t[a:b])
        pos = a + off + len(n)
        off += len(n) - (b - a)
    rec.append(escrito[pos:])
    if "".join(rec) != t:
        raise ErrorVariante("la copia difiere del original fuera de lo pedido (error interno)")
    try:
        ET.fromstring(escrito.encode("utf-8"))
        bien = True
    except ET.ParseError as e:
        bien = False
        avisos.append(f"la copia no es XML bien formado: {e}")
    q, ag = diferencia_lineas(t, escrito)
    return {"original": str(origen), "salida": str(s), "ediciones": len(ediciones), "lineas_quitadas": q, "lineas_agregadas": ag,
            "bytes_antes": len(t.encode("utf-8")), "bytes_despues": len(escrito.encode("utf-8")), "xml_ok": bien, **extra, "avisos": avisos}


# ------------------------------------------------------------------ módulos del XML

_CAB = re.compile(r"<module\b[^>]*>")
_ATTR = re.compile(r'([\w:.\-]+)\s*=\s*"([^"]*)"')
_ENT = {"&amp;": "&", "&lt;": "<", "&gt;": ">", "&quot;": '"', "&apos;": "'"}


def _desescapar(s: str) -> str:
    return re.sub(r"&(?:amp|lt|gt|quot|apos);", lambda m: _ENT[m.group(0)], s)


def _modulos(t: str):
    """(inicio_cabecera, fin_cabecera, fin_bloque, atributos) de cada ``<module>`` con cuerpo; ``fin_bloque`` es el índice de ``</module>``."""
    for m in _CAB.finditer(t):
        if m.group(0).endswith("/>"):
            continue
        fin = t.find("</module>", m.end())
        if fin < 0:
            raise ErrorVariante(f"módulo sin cierre cerca de la posición {m.start()}")
        yield m.start(), m.end(), fin, {k: _desescapar(v) for k, v in _ATTR.findall(m.group(0))}


def _pos_tupla(s: str) -> tuple[float, ...] | None:
    try:
        return tuple(float(x) for x in s.replace(" ", "").split(","))
    except ValueError:
        return None


# ------------------------------------------------------------------ apagar-tipo

_OPC = re.compile(r"<options>(\s*)")
_DIS = re.compile(r'<disabled\s+val="([^"]*)"\s*/>')


def apagar_tipo(origen, salida, tipo: str) -> dict:
    """Copia con todos los módulos de ``tipo`` apagados. Si traen ``<options>`` se agrega ``<disabled val="true"/>`` tras su apertura (con
    la misma sangría); si traen ``<disabled val="false"/>`` se cambia a true; si no traen ``<options>``, se agrega uno nuevo tras la apertura."""
    t = _leer(origen)
    ed, total, ya = [], 0, 0
    for ini, fa, fin, at in _modulos(t):
        if at.get("type") != tipo:
            continue
        total += 1
        bloque = t[fa:fin]
        tope = bloque.find("<attrs")
        propio = bloque if tope < 0 else bloque[:tope]            # las options del módulo, no las de dentro de sus atributos
        d = _DIS.search(propio)
        if d and d.group(1) == "true":
            ya += 1
            continue
        if d:                                                       # disabled=false -> true
            ed.append((fa + d.start(), fa + d.end(), '<disabled val="true"/>'))
            continue
        if propio.lstrip().startswith("<options/>"):
            k = fa + propio.index("<options/>")
            ed.append((k, k + len("<options/>"), '<options><disabled val="true"/></options>'))
            continue
        o = _OPC.search(propio)
        if o:
            k = fa + o.end()
            ed.append((k, k, '<disabled val="true"/>' + o.group(1)))
        else:
            ed.append((fa, fa, '<options><disabled val="true"/></options>'))
    avisos = []
    if total == 0:
        raise ErrorVariante(f"no hay módulos de tipo {tipo!r}")
    if ya:
        avisos.append(f"{ya} módulo(s) ya estaban apagados y no se tocaron")
    return _escribir(origen, salida, t, ed, {"tipo": tipo, "encontrados": total, "apagados": len(ed)}, avisos)


# ------------------------------------------------------------------ spline-cero

_SPL = re.compile(r"<splineOffset>.*?</splineOffset>", re.S)
_XYZ = re.compile(r'<([xyz])(?=[\s/>])([^>]*?)\bval="([^"]*)"')


def spline_cero(origen, salida, nombres: list[str] | None = None, todos: bool = False) -> dict:
    """Copia con ``splineOffset`` x/y/z = 0 en los módulos de nombre ``nombres`` (todos los que se llamen así) o en todos con ``todos``."""
    if todos == bool(nombres):
        raise ErrorVariante("indica NOMBRE(s) o --todos, no ambos ni ninguno")
    t = _leer(origen)
    ed, vistos, sin_spline, con_col = [], set(), 0, 0
    for ini, fa, fin, at in _modulos(t):
        nom = at.get("name")
        if not todos and nom not in nombres:
            continue
        vistos.add(nom)
        so = _SPL.search(t, fa, fin)
        if not so:
            sin_spline += 1
            continue
        bloque = so.group(0)
        cambios = []
        for m in _XYZ.finditer(bloque):
            if "col=" in m.group(0):
                con_col += 1
            try:
                cero = float(m.group(3)) == 0.0
            except ValueError:
                cero = False
            if not cero:
                cambios.append((so.start() + m.start(3), so.start() + m.end(3)))
        for a, b in cambios:
            ed.append((a, b, "0"))
    avisos = []
    if not todos:
        falta = [n for n in nombres if n not in vistos]
        if falta:
            avisos.append(f"sin módulo con ese nombre: {', '.join(falta)}")
    if sin_spline:
        avisos.append(f"{sin_spline} módulo(s) sin splineOffset")
    if con_col:
        avisos.append(f"{con_col} canal(es) de splineOffset con columna: el val se pone en 0 pero la columna sigue mandando")
    r = _escribir(origen, salida, t, ed, {"modulos": len(vistos), "canales_puestos_en_cero": len(ed)}, avisos)
    return r


# ------------------------------------------------------------------ peg-valor

def parse_cuadros(s: str | None, maximo: int) -> list[int]:
    """«1-24,30» -> [1..24, 30]; ``None`` -> todos (1..maximo)."""
    if not s:
        return list(range(1, maximo + 1))
    out: list[int] = []
    for trozo in s.split(","):
        trozo = trozo.strip()
        if not trozo:
            continue
        try:
            if "-" in trozo[1:]:
                a, b = trozo.split("-", 1)
                out.extend(range(int(a), int(b) + 1))
            else:
                out.append(int(trozo))
        except ValueError:
            raise ErrorVariante(f"cuadros mal formados: {trozo!r}") from None
    if not out:
        raise ErrorVariante("--cuadros vacío")
    return sorted(set(out))


def _comprobar_trayectoria(origen, nombre: str, pos: str, canal: str, cuadros: str | None) -> dict:
    from sightread.lector import Evaluador, abrir
    from sightread.lector.escena import xstage_de
    e = abrir(xstage_de(origen))
    pt = _pos_tupla(pos)
    nodos = [n for n in e.nodos.values() if n.nombre == nombre and n.pos is not None and tuple(n.pos) == pt]
    if len(nodos) != 1:
        raise ErrorVariante(f"{len(nodos)} nodos con nombre {nombre!r} y pos {pos!r} según el lector (se esperaba 1)")
    ruta = nodos[0].ruta
    try:
        nb = int(e.escena_xml.get("nbframes") or 1)
    except ValueError:
        nb = 1
    cs = parse_cuadros(cuadros, nb)
    ev = Evaluador(e)
    tiene = ev.canales(ruta, cs[0])["columnas"].get("posicion.x", "").endswith("(3D path)")
    if not tiene:
        return {"ruta": ruta, "trayectoria_3d": False, "cuadros": len(cs), "coincide": True, "fallos": []}
    otros = [k for k in "xyz" if k != canal]
    fallos = []
    for f in cs:
        c = ev.canales(ruta, f)
        for k in otros:
            campo = ev.valor(ruta, f"position/{k}", f)
            campo = 0.0 if not isinstance(campo, (int, float)) else float(campo)
            tray = c[f"posicion.{k}"]
            if abs(tray - campo) > 1e-9:
                fallos.append({"cuadro": f, "canal": k, "trayectoria": tray, "campo": campo})
    return {"ruta": ruta, "trayectoria_3d": True, "cuadros": len(cs), "coincide": not fallos, "fallos": fallos[:10], "n_fallos": len(fallos)}


def peg_valor(origen, salida, nombre: str, pos: str, canal: str, valor: str, cuadros: str | None = None) -> dict:
    """Copia con ``position/<canal>`` de UN PEG (``nombre`` + ``pos`` del XML; los nombres se repiten entre grupos) fijo a ``valor``, sin columna.
    Con ``separate=false`` pasa ``separate`` a true (ver la condición sobre la trayectoria 3D en la cabecera del módulo)."""
    if canal not in ("x", "y", "z"):
        raise ErrorVariante("--canal debe ser x, y o z")
    try:
        float(valor)
    except ValueError:
        raise ErrorVariante(f"--valor no es un número: {valor!r}") from None
    pt = _pos_tupla(pos)
    if pt is None:
        raise ErrorVariante(f"--pos mal formado: {pos!r} (se espera «x,y,n» como en el XML)")
    t = _leer(origen)
    hits = [(i, fa, fin, at) for i, fa, fin, at in _modulos(t) if at.get("name") == nombre and _pos_tupla(at.get("pos", "")) == pt]
    if len(hits) != 1:
        cand = [at.get("pos") for _, _, _, at in _modulos(t) if at.get("name") == nombre]
        raise ErrorVariante(f"{len(hits)} módulos con nombre {nombre!r} y pos {pos!r}; posiciones con ese nombre: {cand[:8]}")
    _, fa, fin, at = hits[0]
    p0 = t.find("<position>", fa, fin)
    p1 = t.find("</position>", p0, fin) if p0 >= 0 else -1
    if p0 < 0 or p1 < 0:
        raise ErrorVariante(f"el módulo {nombre!r} (tipo {at.get('type')}) no tiene <position>")
    bloque = t[p0:p1]
    pat = re.compile(r"<%s(?=[\s/>])([^>]*?)/>" % canal)
    m = pat.search(bloque)
    if not m:
        raise ErrorVariante(f"<position> no tiene <{canal} .../>")
    dflt = re.search(r'\bdefaultValue="([^"]*)"', m.group(1))
    nuevo_canal = f'<{canal} val="{valor}" defaultValue="{dflt.group(1) if dflt else "0"}"/>'
    ed = [(p0 + m.start(), p0 + m.end(), nuevo_canal)]
    avisos = []
    sep = re.search(r'<separate\s+val="false"\s*/>', bloque)
    separado = False
    if sep:
        ed.append((p0 + sep.start(), p0 + sep.end(), '<separate val="true"/>'))
        separado = True
    tiene_3d = "<attr3dpath" in bloque
    comp = _comprobar_trayectoria(origen, nombre, pos, canal, cuadros) if tiene_3d else {"trayectoria_3d": False, "coincide": True, "fallos": []}
    if tiene_3d and not comp["coincide"]:
        avisos.append("LA TRAYECTORIA 3D NO DA el valor de los otros canales en %d cuadro(s) medidos: con separate=true esos canales cambian "
                      "(la copia se escribe igual; ver `trayectoria.fallos`)" % comp.get("n_fallos", 0))
    if tiene_3d and not separado:
        avisos.append("el PEG tiene attr3dpath pero separate ya era true: la trayectoria no se leía")
    return _escribir(origen, salida, t, ed, {"nombre": nombre, "pos": pos, "tipo": at.get("type"), "canal": canal, "valor": valor,
                                             "separate_a_true": separado, "trayectoria": comp}, avisos)


# ------------------------------------------------------------------ metricas

_RES = re.compile(r"<resolution\b")
_MET = re.compile(r"<metrics\b[^>]*/>")


def metricas(origen, salida, aspecto: str = "4:3", unidades: str = "24,24,12", reemplazar: bool = False) -> dict:
    """Copia con ``<metrics .../>`` antes de ``<resolution>`` (con su sangría). Si ya hay ``<metrics>``: error, o se reemplaza con ``reemplazar``."""
    try:
        ax, ay = (x.strip() for x in aspecto.split(":"))
        ux, uy, uz = (x.strip() for x in unidades.split(","))
        for v in (ax, ay, ux, uy, uz):
            float(v)
    except ValueError:
        raise ErrorVariante("--aspecto es «X:Y» y --unidades «X,Y,Z» (números)") from None
    tag = (f'<metrics numberOfUnitsX="{ux}" numberOfUnitsY="{uy}" numberOfUnitsZ="{uz}" '
           f'unitAspectRatioX="{ax}" unitAspectRatioY="{ay}"/>')
    t = _leer(origen)
    nl = _nl(t)
    previo = list(_MET.finditer(t))
    if previo:
        if not reemplazar:
            raise ErrorVariante("la escena ya tiene <metrics>; usa --reemplazar para cambiarlo")
        if len(previo) != 1:
            raise ErrorVariante(f"la escena tiene {len(previo)} <metrics>; se esperaba 1")
        ed = [(previo[0].start(), previo[0].end(), tag)]
        accion = "reemplazado"
    else:
        res = list(_RES.finditer(t))
        if len(res) != 1:
            raise ErrorVariante(f"se esperaba 1 <resolution> y hay {len(res)}")
        ini = t.rfind("\n", 0, res[0].start()) + 1
        sangria = t[ini:res[0].start()]
        if sangria.strip():
            raise ErrorVariante("<resolution> no está al principio de su línea; no se sabe dónde insertar")
        ed = [(ini, ini, sangria + tag + nl)]
        accion = "insertado"
    return _escribir(origen, salida, t, ed, {"metrics": tag, "accion": accion}, [])


# ------------------------------------------------------------------ PNG (solo 8 bits, RGB/RGBA, sin entrelazado)

_FIRMA = b"\x89PNG\r\n\x1a\n"
_MASCARAS: dict[int, tuple[int, int]] = {}


def _sumar_bytes(x: bytes, y: bytes) -> bytes:
    """Suma byte a byte módulo 256 con enteros grandes (sin bucle de Python)."""
    n = len(x)
    if n not in _MASCARAS:
        _MASCARAS[n] = (int.from_bytes(b"\x7f" * n, "big"), int.from_bytes(b"\x80" * n, "big"))
    m7, m8 = _MASCARAS[n]
    xi, yi = int.from_bytes(x, "big"), int.from_bytes(y, "big")
    return (((xi & m7) + (yi & m7)) ^ ((xi ^ yi) & m8)).to_bytes(n, "big")


def leer_png(ruta) -> tuple[int, int, int, list[bytes]]:
    """(ancho, alto, canales, filas) de un PNG de 8 bits RGB (2) o RGBA (6) sin entrelazado. Cada fila son ``ancho*canales`` bytes ya sin filtrar."""
    try:
        d = Path(ruta).read_bytes()
    except OSError as e:
        raise ErrorVariante(f"no se puede leer {ruta}: {e}") from None
    if d[:8] != _FIRMA:
        raise ErrorVariante(f"{ruta} no es un PNG (firma incorrecta)")
    i, ihdr, idat = 8, None, []
    while i + 8 <= len(d):
        n, tipo = struct.unpack(">I4s", d[i:i + 8])
        cuerpo = d[i + 8:i + 8 + n]
        crc = d[i + 8 + n:i + 12 + n]
        if len(cuerpo) != n or len(crc) != 4:
            raise ErrorVariante(f"{ruta}: PNG truncado")
        if struct.unpack(">I", crc)[0] != zlib.crc32(tipo + cuerpo):
            raise ErrorVariante(f"{ruta}: CRC incorrecto en el fragmento {tipo!r}")
        if tipo == b"IHDR":
            ihdr = struct.unpack(">IIBBBBB", cuerpo)
        elif tipo == b"IDAT":
            idat.append(cuerpo)
        elif tipo == b"IEND":
            break
        i += 12 + n
    if ihdr is None or not idat:
        raise ErrorVariante(f"{ruta}: falta IHDR o IDAT")
    w, h, prof, ct, comp, filt, entr = ihdr
    if prof != 8:
        raise ErrorVariante(f"{ruta}: profundidad de {prof} bits no soportada (solo 8)")
    if ct not in (2, 6):
        nombres = {0: "gris", 3: "paleta", 4: "gris con alfa"}
        raise ErrorVariante(f"{ruta}: tipo de color {ct} ({nombres.get(ct, '?')}) no soportado (solo RGB=2 y RGBA=6)")
    if entr != 0:
        raise ErrorVariante(f"{ruta}: PNG entrelazado no soportado")
    if comp != 0 or filt != 0:
        raise ErrorVariante(f"{ruta}: método de compresión o de filtro desconocido")
    bpp = 3 if ct == 2 else 4
    stride = w * bpp
    try:
        raw = zlib.decompress(b"".join(idat))
    except zlib.error as e:
        raise ErrorVariante(f"{ruta}: datos de imagen dañados: {e}") from None
    if len(raw) != h * (stride + 1):
        raise ErrorVariante(f"{ruta}: tamaño de datos inesperado ({len(raw)} en vez de {h * (stride + 1)})")
    filas: list[bytes] = []
    prev = bytes(stride)
    o = 0
    for _ in range(h):
        ft = raw[o]
        linea = raw[o + 1:o + 1 + stride]
        o += stride + 1
        if ft == 0:
            cur = linea
        elif ft == 1:
            c = bytearray(linea)
            for k in range(bpp):
                c[k::bpp] = bytes(accumulate(linea[k::bpp], lambda a, b: (a + b) & 255))
            cur = bytes(c)
        elif ft == 2:
            cur = _sumar_bytes(linea, prev)
        elif ft == 3:
            c = bytearray(linea)
            for j in range(min(bpp, stride)):
                c[j] = (linea[j] + (prev[j] >> 1)) & 255
            for j in range(bpp, stride):
                c[j] = (linea[j] + ((c[j - bpp] + prev[j]) >> 1)) & 255
            cur = bytes(c)
        elif ft == 4:
            c = bytearray(linea)
            for j in range(min(bpp, stride)):
                c[j] = (linea[j] + prev[j]) & 255
            for j in range(bpp, stride):
                a, b, cc = c[j - bpp], prev[j], prev[j - bpp]
                p = a + b - cc
                pa, pb, pc = abs(p - a), abs(p - b), abs(p - cc)
                pr = a if (pa <= pb and pa <= pc) else (b if pb <= pc else cc)
                c[j] = (linea[j] + pr) & 255
            cur = bytes(c)
        else:
            raise ErrorVariante(f"{ruta}: filtro {ft} desconocido")
        filas.append(cur)
        prev = cur
    return w, h, bpp, filas


def escribir_png_gris(ruta, w: int, h: int, filas: list[bytes]) -> None:
    """PNG de 8 bits en gris (para la máscara de diferencias)."""
    def frag(tipo: bytes, cuerpo: bytes) -> bytes:
        return struct.pack(">I", len(cuerpo)) + tipo + cuerpo + struct.pack(">I", zlib.crc32(tipo + cuerpo))
    raw = b"".join(b"\x00" + f for f in filas)
    Path(ruta).write_bytes(_FIRMA + frag(b"IHDR", struct.pack(">IIBBBBB", w, h, 8, 0, 0, 0, 0))
                           + frag(b"IDAT", zlib.compress(raw, 6)) + frag(b"IEND", b""))


def comparar_png(a, b, umbral: int = 8, alfa: bool = False, max_desp: int = 8, muestras: int = 4000, mascara=None) -> dict:
    """Compara dos PNG del mismo tamaño. Un píxel es distinto si algún canal (RGB, o RGBA con ``alfa``) difiere en MÁS de ``umbral``.
    Devuelve el recuento, la caja inclusiva que los contiene y el desplazamiento entero (dx, dy) en ±``max_desp`` px que, aplicado a B,
    minimiza la diferencia media (en gris) con A dentro de esa caja: ``B[y+dy][x+dx] ~ A[y][x]``, es decir, B es A desplazada (dx, dy); empate: el de menor módulo."""
    wa, ha, ba, fa = leer_png(a)
    wb, hb, bb, fb = leer_png(b)
    if (wa, ha) != (wb, hb):
        raise ErrorVariante(f"tamaños distintos: {wa}x{ha} contra {wb}x{hb}")
    canales = range(ba if (alfa and ba == bb == 4) else 3)
    if alfa and not (ba == bb == 4):
        raise ErrorVariante("--alfa pide que los dos PNG sean RGBA")
    n = 0
    x0 = y0 = None
    x1 = y1 = -1
    mrows: list[bytes] = []
    for y in range(ha):
        ra, rb = fa[y], fb[y]
        if ra == rb:
            if mascara:
                mrows.append(bytes(wa))
            continue
        fila = None
        for c in canales:
            m = [abs(p - q) > umbral for p, q in zip(ra[c::ba], rb[c::bb])]
            fila = m if fila is None else [u or v for u, v in zip(fila, m)]
        cnt = sum(fila)
        if mascara:
            mrows.append(bytes(255 if v else 0 for v in fila))
        if cnt:
            n += cnt
            xs = fila.index(True)
            xe = wa - 1 - fila[::-1].index(True)
            x0 = xs if x0 is None else min(x0, xs)
            x1 = max(x1, xe)
            y0 = y if y0 is None else y0
            y1 = y
    if mascara:
        _comprobar_salida(a, mascara)
        escribir_png_gris(mascara, wa, ha, mrows)
    res = {"a": str(a), "b": str(b), "ancho": wa, "alto": ha, "canales_comparados": len(canales), "umbral": umbral,
           "distintos": n, "fraccion": round(n / (wa * ha), 6), "caja": None, "desplazamiento": None}
    if n:
        res["caja"] = {"x0": x0, "x1": x1, "y0": y0, "y1": y1}
        res["desplazamiento"] = _desplazamiento(fa, fb, ba, bb, wa, ha, (x0, y0, x1, y1), max_desp, muestras)
    if mascara:
        res["mascara"] = str(mascara)
    return res


def _desplazamiento(fa, fb, ba, bb, w, h, caja, N, muestras) -> dict:
    x0, y0, x1, y1 = caja
    # Muestra regular de puntos de la caja de A (gris = suma de R,G,B).
    anch, alt = x1 - x0 + 1, y1 - y0 + 1
    paso = max(1, int(((anch * alt) / max(1, muestras)) ** 0.5))
    pts = [(x, y) for y in range(y0, y1 + 1, paso) for x in range(x0, x1 + 1, paso)]
    ga = [fa[y][x * ba] + fa[y][x * ba + 1] + fa[y][x * ba + 2] for x, y in pts]
    # Gris de B en la caja ampliada N px (solo lo que hará falta).
    bx0, bx1 = max(0, x0 - N), min(w - 1, x1 + N)
    by0, by1 = max(0, y0 - N), min(h - 1, y1 + N)
    gb = {}
    for y in range(by0, by1 + 1):
        r = fb[y]
        seg = r[bx0 * bb:(bx1 + 1) * bb]
        gb[y] = [p + q + s for p, q, s in zip(seg[0::bb], seg[1::bb], seg[2::bb])]

    def costo(dx: int, dy: int) -> float | None:
        tot, k = 0, 0
        for (x, y), g in zip(pts, ga):
            xx, yy = x + dx, y + dy
            if bx0 <= xx <= bx1 and by0 <= yy <= by1:
                tot += abs(g - gb[yy][xx - bx0])
                k += 1
        return tot / k / 3 if k >= max(1, len(pts) // 2) else None

    mejor = None
    for dy in range(-N, N + 1):
        for dx in range(-N, N + 1):
            c = costo(dx, dy)
            if c is None:
                continue
            clave = (round(c, 9), abs(dx) + abs(dy), dy, dx)
            if mejor is None or clave < mejor[0]:
                mejor = (clave, dx, dy, c)
    c0 = costo(0, 0)
    if mejor is None:
        return {"dx": None, "dy": None, "motivo": "caja demasiado cerca del borde para buscar"}
    return {"dx": mejor[1], "dy": mejor[2], "costo": round(mejor[3], 3), "costo_sin_desplazar": None if c0 is None else round(c0, 3),
            "rango": N, "muestras": len(pts)}


# ------------------------------------------------------------------ CLI

def _texto(r: dict) -> str:
    if "distintos" in r:
        d = r["desplazamiento"]
        s = f"{r['distintos']} px distintos de {r['ancho']}x{r['alto']} (umbral {r['umbral']})"
        if r["caja"]:
            c = r["caja"]
            s += f"; caja x {c['x0']}-{c['x1']}, y {c['y0']}-{c['y1']}"
        if d and d.get("dx") is not None:
            s += f"; B = A desplazada (dx,dy)=({d['dx']},{d['dy']}) costo {d['costo']} (sin desplazar {d['costo_sin_desplazar']})"
        return s
    s = (f"{r['salida']}: {r['ediciones']} edicion(es), líneas -{r['lineas_quitadas']} +{r['lineas_agregadas']}, "
         f"{r['bytes_antes']} -> {r['bytes_despues']} bytes, xml {'ok' if r['xml_ok'] else 'ROTO'}")
    for a in r["avisos"]:
        s += "\naviso: " + a
    return s


def _parser() -> argparse.ArgumentParser:
    ap = argparse.ArgumentParser(prog="variante", description=__doc__.split("\n")[0])
    sub = ap.add_subparsers(dest="cmd", required=True)

    def comun(p, escribe=True):
        if escribe:
            p.add_argument("original")
            p.add_argument("salida")
        p.add_argument("--json", action="store_true", help="salida en JSON")

    p = sub.add_parser("apagar-tipo", help="apaga todos los módulos de un tipo")
    comun(p)
    p.add_argument("tipo")
    p = sub.add_parser("spline-cero", help="splineOffset x/y/z = 0")
    comun(p)
    p.add_argument("--nombre", action="append", default=[], help="nombre del módulo (repetible)")
    p.add_argument("--todos", action="store_true")
    p = sub.add_parser("peg-valor", help="fija un canal de position de un PEG")
    comun(p)
    p.add_argument("--nombre", required=True)
    p.add_argument("--pos", required=True, help="atributo pos del módulo en el XML, p. ej. -661,-5034,138")
    p.add_argument("--canal", required=True, choices=["x", "y", "z"])
    p.add_argument("--valor", required=True)
    p.add_argument("--cuadros", help="cuadros donde comprobar la trayectoria 3D, p. ej. 1-24,30 (por omisión todos)")
    p = sub.add_parser("metricas", help="inserta <metrics> antes de <resolution>")
    comun(p)
    p.add_argument("--aspecto", default="4:3")
    p.add_argument("--unidades", default="24,24,12")
    p.add_argument("--reemplazar", action="store_true")
    p = sub.add_parser("png-comparar", help="compara dos PNG")
    p.add_argument("a")
    p.add_argument("b")
    p.add_argument("--umbral", type=int, default=8)
    p.add_argument("--alfa", action="store_true", help="incluir el canal alfa (RGBA)")
    p.add_argument("--max-desp", type=int, default=8)
    p.add_argument("--muestras", type=int, default=4000)
    p.add_argument("--mascara", help="PNG de salida con los píxeles distintos en blanco")
    p.add_argument("--json", action="store_true")
    return ap


def main(argv=None) -> int:
    for f in (sys.stdout, sys.stderr):                      # tildes bien en consolas de Windows y en tuberías
        try:
            f.reconfigure(encoding="utf-8")
        except (AttributeError, ValueError):
            pass
    a = _parser().parse_args(argv)
    try:
        if a.cmd == "apagar-tipo":
            r = apagar_tipo(a.original, a.salida, a.tipo)
        elif a.cmd == "spline-cero":
            r = spline_cero(a.original, a.salida, a.nombre, a.todos)
        elif a.cmd == "peg-valor":
            r = peg_valor(a.original, a.salida, a.nombre, a.pos, a.canal, a.valor, a.cuadros)
        elif a.cmd == "metricas":
            r = metricas(a.original, a.salida, a.aspecto, a.unidades, a.reemplazar)
        else:
            r = comparar_png(a.a, a.b, a.umbral, a.alfa, a.max_desp, a.muestras, a.mascara)
    except ErrorVariante as e:
        if a.json:
            print(json.dumps({"error": str(e)}, ensure_ascii=False))
        else:
            print(f"error: {e}", file=sys.stderr)
        return 2
    print(json.dumps(r, ensure_ascii=False, indent=1) if a.json else _texto(r))
    return 0


if __name__ == "__main__":
    sys.exit(main())
