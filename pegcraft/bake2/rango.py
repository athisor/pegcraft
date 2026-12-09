"""Horneado v2 a disco: un fotograma o un rango -> `scene_ir` en archivos (`python -m pegcraft hornear|hornear-rango ... --motor v2`).

Solo escribe bajo la carpeta de salida que se pide (nunca junto a la escena). El `scene_ir` es el contrato de `docs/formato/scene-ir.md`;
no es el `escena.json` del horneado anterior (ver docs/informes/paso-5-3-consumidores.md).

Un rango reutiliza entre fotogramas lo leido del disco (`cache.CacheEscena`) y puede repartirse en varios procesos (`procesos=`): cada uno toma bloques de
fotogramas seguidos y tiene su propia cache. Los archivos son los mismos, byte a byte, que horneando fotograma a fotograma.
"""
from __future__ import annotations

import base64
import hashlib
import io
import json
import os
import shutil
from concurrent.futures import ProcessPoolExecutor, as_completed
from pathlib import Path

from sightread.lector import abrir

from .cache import CacheEscena
from .hornear import hornear

NOMBRE_IR = "scene_ir.json"
CARPETA_IMAGENES = "_imagenes"          # imagenes="referencia": un PNG por contenido, enlazado en cada fNNNN/img/
IMAGENES = ("incrustadas", "referencia")
PROCESOS_MAX = 16                       # cada proceso paga su arranque y su cache (paletas y texturas): mas no compensa


def fotogramas(xstage, desde: int = 1, hasta=None, paso: int = 1) -> list[int]:
    """Fotogramas `desde..hasta` cada `paso`. `hasta` = `None` o `"todos"`: hasta el ultimo de la escena (`scene@nbframes`)."""
    if paso < 1:
        raise ValueError("paso debe ser >= 1")
    if hasta in (None, "todos"):
        hasta = abrir(str(xstage)).n_fotogramas or desde
    return list(range(int(desde), int(hasta) + 1, int(paso)))


def procesos_automaticos(n_fotogramas: int) -> int:
    """Procesos para `n_fotogramas`: la mitad de los hilos de la maquina, sin pasar de `PROCESOS_MAX` ni de un proceso por cada 4 fotogramas."""
    return max(1, min(PROCESOS_MAX, (os.cpu_count() or 2) // 2, n_fotogramas // 4))


def hornear_a_archivo(xstage, fotograma: int, carpeta, nombre: str = NOMBRE_IR, salida: str | None = None, fondo: str = "gris", procedencia: bool = False,
                      cache: CacheEscena | None = None, imagenes: str = "incrustadas", almacen=None) -> tuple[str, dict]:
    """Hornea un fotograma y escribe el `scene_ir` en `carpeta/nombre`. Devuelve `(ruta, resumen)`; el resumen lleva `avisos` (cantidad) y `lista_avisos`.
    `imagenes="referencia"`: las imagenes opacas salen como PNG en `carpeta/img/` (guardadas una vez en `almacen`, por omision `carpeta/_imagenes`)."""
    _revisar_imagenes(imagenes)
    h = hornear(xstage, int(fotograma), salida=salida, fondo=fondo, procedencia=procedencia, cache=cache)
    carpeta = Path(carpeta)
    carpeta.mkdir(parents=True, exist_ok=True)
    ruta = carpeta / nombre
    doc = h.scene_ir
    if imagenes == "referencia":
        doc = {**doc, "layers": _por_referencia(doc["layers"], carpeta, Path(almacen) if almacen else carpeta / CARPETA_IMAGENES)}
    ruta.write_text(json.dumps(doc, ensure_ascii=False), encoding="utf-8")
    return str(ruta), {**h.resumen, "avisos": len(h.avisos), "lista_avisos": h.avisos}


def hornear_rango(xstage, carpeta, desde: int = 1, hasta=None, paso: int = 1, avance=None, salida: str | None = None, fondo: str = "gris", procedencia: bool = False,
                  procesos: int | None = 1, bloque: int | None = None, imagenes: str = "incrustadas") -> dict:
    """Hornea un rango: `carpeta/fNNNN/scene_ir.json` por fotograma. `avance(i, n, f)` se llama tras cada fotograma (`i` cuenta los terminados). Devuelve el
    resumen del lote (no lanza por un aviso: los avisos de cada fotograma van en `avisos`).

    `procesos`: 1 (este proceso), N o `None` (`procesos_automaticos`). Con mas de uno, quien llama desde un script necesita la guarda
    `if __name__ == "__main__":` (Windows crea los procesos importando de nuevo el script). `bloque`: fotogramas seguidos por tarea.
    El primer error de cualquier proceso se relanza aqui y se cancela lo pendiente; lo ya escrito queda en disco."""
    _revisar_imagenes(imagenes)
    frames = fotogramas(xstage, desde, hasta, paso)
    if not frames:
        raise ValueError("el rango no tiene fotogramas")
    carpeta = Path(carpeta)
    n = len(frames)
    procesos = procesos_automaticos(n) if procesos is None else int(procesos)
    if procesos < 1:
        raise ValueError("procesos debe ser >= 1")
    procesos = min(procesos, n)
    opciones = {"salida": salida, "fondo": fondo, "procedencia": procedencia, "imagenes": imagenes, "almacen": str(carpeta / CARPETA_IMAGENES)}
    filas: list[dict] = []
    pids: set[int] = set()

    def listo(fila: dict) -> None:
        filas.append(fila)
        if avance:
            avance(len(filas), n, fila["fotograma"])

    if procesos == 1:
        cache = CacheEscena(xstage)
        for f in frames:
            listo(_uno(str(xstage), f, str(carpeta), opciones, cache))
        pids.add(os.getpid())
    else:
        # Bloques cortos de fotogramas seguidos: los vecinos comparten dibujos y ningun proceso se queda con toda la parte cara del plano.
        bloque = max(1, int(bloque) if bloque else min(8, n // (procesos * 4)))
        trozos = [frames[i:i + bloque] for i in range(0, n, bloque)]
        ex = ProcessPoolExecutor(max_workers=procesos)
        try:
            tareas = [ex.submit(_bloque, str(xstage), t, str(carpeta), opciones) for t in trozos]
            for t in as_completed(tareas):
                pid, hechas = t.result()
                pids.add(pid)
                for fila in hechas:
                    listo(fila)
        finally:
            ex.shutdown(wait=True, cancel_futures=True)
    filas.sort(key=lambda r: r["fotograma"])
    return {"motor": "v2", "fotogramas": n, "carpeta": str(carpeta), "procesos": procesos, "pids": sorted(pids), "avisos": sum(r["avisos"] for r in filas), "filas": filas}


def _uno(xstage: str, f: int, carpeta: str, opciones: dict, cache: CacheEscena) -> dict:
    ruta, res = hornear_a_archivo(xstage, f, Path(carpeta) / f"f{f:04d}", cache=cache, **opciones)
    return {"fotograma": f, "scene_ir": ruta, "avisos": res["avisos"]}


_CACHE_DEL_PROCESO: dict = {}            # solo en los procesos hijos: la cache sobrevive entre bloques de la misma escena


def _bloque(xstage: str, frames: list[int], carpeta: str, opciones: dict) -> tuple[int, list[dict]]:
    cache = _CACHE_DEL_PROCESO.get(xstage)
    if cache is None:
        _CACHE_DEL_PROCESO.clear()
        cache = _CACHE_DEL_PROCESO[xstage] = CacheEscena(xstage)
    return os.getpid(), [_uno(xstage, f, carpeta, opciones, cache) for f in frames]


# ---------------------------------------------------------------- imagenes por referencia (scene_ir 1.2, `source.path`)

def _revisar_imagenes(imagenes: str) -> None:
    if imagenes not in IMAGENES:
        raise ValueError(f"imagenes debe ser una de {IMAGENES}")


def _por_referencia(nodo, carpeta: Path, almacen: Path):
    """Copia de `nodo` (lista o nodo del documento) con cada imagen opaca (`source.rgb`) cambiada por un PNG. El original no se toca (puede ser de la cache).
    Las `rgba` quedan incrustadas: el contrato dice que de un PNG solo se leen los canales de color."""
    if isinstance(nodo, list):
        return [_por_referencia(x, carpeta, almacen) for x in nodo]
    if not isinstance(nodo, dict):
        return nodo
    if nodo.get("type") == "image" and "rgb" in nodo.get("source", {}):
        return {**nodo, "source": {"path": _png(nodo["source"], carpeta, almacen)}}
    return {k: (_por_referencia(v, carpeta, almacen) if k in ("children", "mattes", "source") else v) for k, v in nodo.items()}


def _png(fuente: dict, carpeta: Path, almacen: Path) -> str:
    """Escribe (una vez por contenido) el PNG de `fuente` en `almacen` y lo deja en `carpeta/img/`. Devuelve la ruta relativa a `carpeta`."""
    from PIL import Image
    crudo = base64.b64decode(fuente["rgb"])
    an, al = fuente["width"], fuente["height"]
    nombre = hashlib.sha256(b"%d,%d," % (an, al) + crudo).hexdigest()[:32] + ".png"
    guardado, destino = almacen / nombre, carpeta / "img" / nombre
    if not destino.exists():
        if not guardado.exists():
            almacen.mkdir(parents=True, exist_ok=True)
            b = io.BytesIO()
            Image.frombytes("RGB", (an, al), crudo).save(b, "PNG", compress_level=1)
            tmp = almacen / f"{nombre}.{os.getpid()}.tmp"
            tmp.write_bytes(b.getvalue())
            try:
                os.replace(tmp, guardado)                 # otro proceso puede escribir el mismo a la vez
            except OSError:                               # Windows: no deja reemplazar un archivo que otro tiene abierto; el que esta ya sirve
                if not guardado.exists():
                    raise
                tmp.unlink(missing_ok=True)
        destino.parent.mkdir(parents=True, exist_ok=True)
        try:
            os.link(guardado, destino)                    # enlace duro de archivo: no gasta disco; el documento no admite rutas con `..`
        except FileExistsError:
            pass
        except OSError:
            shutil.copyfile(guardado, destino)
    return "img/" + nombre
