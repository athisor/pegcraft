"""Cache entre fotogramas de UNA escena: lo que se lee del disco y no depende del fotograma.

    cache = CacheEscena("escena.xstage")
    for f in fotogramas:
        h = hornear("escena.xstage", f, cache=cache)

Guarda las paletas declaradas (y sus texturas `.tga` resueltas), las formas de cada dibujo `.tvg` y los mapas de bits leidos. El resultado es el mismo que sin
cache; lo unico que cambia es que no se relee.

Validez:
  - al empezar cada fotograma se toma la huella de todo lo que define un color: los `PALETTE_LIST` y las carpetas `palette-library` (con sus `_textures`) de la
    escena, de cada elemento y las de fuera que nombre un `PALETTE_LIST` (`../palette-library/...`), mas las variables de entorno `PEGC*`. Si algo cambia (un
    archivo aparece, desaparece, cambia de fecha o de tamano) se tira todo lo guardado;
  - cada dibujo y cada mapa de bits se guarda con la fecha y el tamano de su archivo, y se comprueban una vez por fotograma;
  - una cache es de una sola escena: con otro `.xstage` lanza `ValueError`.

El `scene_ir` que devuelve `hornear(..., cache=...)` comparte objetos con la cache (las formas de un dibujo): quien lo reciba no debe modificarlo.
La cache vive en un proceso; en un rango repartido en varios procesos cada uno tiene la suya.
"""
from __future__ import annotations

import os
from collections import OrderedDict
from pathlib import Path

from sightread.lector import xstage_de

DIBUJOS_MAX = 4000                       # entradas de formas por dibujo (con su filtro de color)
BITS_MAX_BYTES = 256 * 1024 * 1024       # mapas de bits decodificados


def firma(ruta) -> tuple | None:
    """`(mtime_ns, tamano)` de un archivo, o `None` si no se puede leer."""
    try:
        st = os.stat(ruta)
    except OSError:
        return None
    return st.st_mtime_ns, st.st_size


def _entradas(carpeta: str) -> list:
    try:
        with os.scandir(carpeta) as it:
            return sorted(it, key=lambda e: e.name)
    except OSError:
        return []


def _arbol(carpeta: str, out: list) -> None:
    """Todos los archivos y carpetas bajo `carpeta`, con fecha y tamano. En Windows `scandir` ya trae esos datos: no hay un `stat` por archivo."""
    for e in _entradas(carpeta):
        try:
            if e.is_dir():
                out.append((e.path, None))
                _arbol(e.path, out)
            else:
                st = e.stat()
                out.append((e.path, (st.st_mtime_ns, st.st_size)))
        except OSError:
            out.append((e.path, False))


class _PorBytes:
    """LRU acotado por el tamano declarado de cada valor."""

    def __init__(self, maximo: int):
        self.maximo, self.total, self._d = maximo, 0, OrderedDict()

    def get(self, clave):
        v = self._d.get(clave)
        if v is None:
            return None
        self._d.move_to_end(clave)
        return v

    def put(self, clave, valor, tamano: int) -> None:
        viejo = self._d.pop(clave, None)
        if viejo is not None:
            self.total -= viejo[2]
        self._d[clave] = (*valor, tamano)
        self.total += tamano
        while self.total > self.maximo and len(self._d) > 1:
            self.total -= self._d.popitem(last=False)[1][2]

    def clear(self) -> None:
        self._d.clear()
        self.total = 0


class CacheEscena:
    """Lo guardado entre fotogramas de la escena `xstage` (ver el texto del modulo)."""

    def __init__(self, xstage):
        self.xstage = Path(xstage_de(xstage)).resolve()
        self.invalidaciones = 0                      # veces que se tiro lo guardado porque cambio una paleta o el entorno
        self._huella: tuple | None = None
        self._listas: dict[str, tuple] = {}          # PALETTE_LIST -> (firma, carpetas palette-library de fuera que nombra)
        self.formas: OrderedDict = OrderedDict()     # (dibujo, colores, carpeta) -> (firma, por_arte, avisos)
        self.bits = _PorBytes(BITS_MAX_BYTES)        # (clase, archivo) -> (firma, valor, bytes)
        self.paradas: dict = {}                      # carpeta del elemento -> {id: fila Gradient}
        self.declaradas: dict = {}                   # carpeta del elemento -> Declaradas
        self.texturas: dict = {}                     # (paleta, id) -> (imagen, error): un .tga se resuelve una vez
        self.paletas: list | None = None             # `sightread.plt.paletas` de la escena

    # ------------------------------------------------------------------ validez
    def comenzar_fotograma(self, escena_ruta) -> None:
        """Comprueba que la escena es la de la cache y que las paletas y el entorno siguen igual; si no, tira lo guardado."""
        ruta = Path(escena_ruta).resolve()
        if ruta != self.xstage:
            raise ValueError(f"la cache es de {self.xstage.name} en {self.xstage.parent} y se pidio otra escena: {ruta}")
        h = self.huella()
        if self._huella is not None and h != self._huella:
            self.invalidaciones += 1
            self.formas.clear()
            self.bits.clear()
            self.paradas.clear()
            self.declaradas.clear()
            self.texturas.clear()
            self.paletas = None
        self._huella = h

    def huella(self) -> tuple:
        """Estado en disco de lo que define los colores de la escena, y las variables de entorno del motor."""
        out: list = [tuple(sorted((k, v) for k, v in os.environ.items() if k.upper().startswith("PEGC")))]
        fuera: set[str] = set()
        base = str(self.xstage.parent)
        carpetas = [base]
        for e in _entradas(base):
            if e.name.lower() == "elements" and e.is_dir():
                for d in _entradas(e.path):
                    if d.is_dir():
                        carpetas.append(d.path)
        for c in carpetas:
            out.append((c, None))
            for e in _entradas(c):
                nombre = e.name.lower()
                if nombre == "palette_list" and e.is_file():
                    st = e.stat()
                    f = (st.st_mtime_ns, st.st_size)
                    out.append((e.path, f))
                    fuera.update(self._fuera_de(e.path, c, f))
                elif nombre == "palette-library" and e.is_dir():
                    _arbol(e.path, out)
        for d in sorted(fuera):
            out.append((d, firma(d) is not None))
            _arbol(d, out)
        return tuple(out)

    def _fuera_de(self, lista: str, carpeta: str, f: tuple) -> tuple:
        """Carpetas `palette-library` que un `PALETTE_LIST` nombra fuera de su carpeta (`../`); se relee solo si el archivo cambia."""
        previo = self._listas.get(lista)
        if previo is None or previo[0] != f:
            dirs = set()
            try:
                with open(lista, encoding="utf-8", errors="replace") as fh:
                    for linea in fh:
                        clave = linea.partition(" LINK ")[0].strip()
                        if clave.startswith("../"):
                            dirs.add(os.path.normpath(os.path.join(carpeta, clave.rsplit("/", 1)[0])))
            except OSError:
                pass
            self._listas[lista] = previo = (f, tuple(sorted(dirs)))
        return previo[1]

    # ------------------------------------------------------------------ dibujos y mapas de bits
    def formas_de(self, clave, f: tuple):
        v = self.formas.get(clave)
        if v is None or v[0] != f:
            return None
        self.formas.move_to_end(clave)
        return v[1], v[2]

    def guardar_formas(self, clave, f: tuple, por_arte: dict, avisos: list) -> None:
        self.formas[clave] = (f, por_arte, avisos)
        self.formas.move_to_end(clave)
        while len(self.formas) > DIBUJOS_MAX:
            self.formas.popitem(last=False)

    def leer_bits(self, clase: str, archivo, leer):
        """`leer()` guardado por `(clase, archivo)` mientras el archivo no cambie. Una excepcion de `leer` no se guarda."""
        f = firma(archivo)
        v = self.bits.get((clase, str(archivo)))
        if v is not None and v[0] == f:
            return v[1]
        valor = leer()
        crudo = getattr(valor, "rgba", None) or getattr(valor, "rgb", None)
        self.bits.put((clase, str(archivo)), (f, valor), len(crudo) if crudo else 64)
        return valor
