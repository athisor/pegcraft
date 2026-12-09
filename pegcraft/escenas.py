"""`python -m pegcraft render-escenas`: de una o varias `.xstage` a PNG + MP4. Ficha de uso: docs/render-escenas.md.

Por escena: hornea el `scene_ir` (`bake2.rango`), dibuja todos los fotogramas en un solo proceso (`pegcraft-render lote`), codifica el MP4 con ffmpeg a los fps de la
escena y comprueba con ffprobe que tenga los fotogramas y la duracion que corresponden. Sin audio.

Reglas: no escribe en la carpeta de ninguna escena; no pisa una carpeta de salida existente (se trabaja en `<nombre>.parcial` y solo una escena completa y
comprobada toma el nombre `<nombre>`; la que falla queda en `<nombre>.fallo`); una escena que falla no detiene las demas.
"""
from __future__ import annotations

import json
import os
import shutil
import subprocess
import sys
import time
import traceback
from pathlib import Path

from sightread.lector import abrir

from . import config
from .bake2 import rango as R2
from .medir.render import AVISO_SIN_BINARIO


class FalloEscena(Exception):
    """Una escena no salio: el mensaje va al resumen y la cola sigue."""


class FalloDeUso(Exception):
    """No se puede empezar (entradas o programas que faltan): no se escribe nada."""


# ---------------------------------------------------------------- entradas y programas

def leer_lista(archivo) -> list[Path]:
    """Una `.xstage` por linea; lineas vacias o con `#` no cuentan; comillas opcionales. Las rutas relativas lo son a la carpeta de la lista.
    Acepta UTF-8 (con o sin BOM), UTF-16 (lo que escribe `>` en PowerShell 5.1) y la pagina de codigos del sistema (`Set-Content`)."""
    archivo = Path(archivo).resolve()
    crudo = archivo.read_bytes()
    if crudo[:2] in (b"\xff\xfe", b"\xfe\xff"):
        texto = crudo.decode("utf-16")
    else:
        try:
            texto = crudo.decode("utf-8-sig")
        except UnicodeDecodeError:
            texto = crudo.decode("mbcs" if sys.platform == "win32" else "latin-1")
    rutas = []
    for linea in texto.splitlines():
        linea = linea.strip().strip('"').strip()
        if not linea or linea.startswith("#"):
            continue
        rutas.append(Path(os.path.normpath(archivo.parent / linea)))
    return rutas


def _programa(nombre: str) -> str:
    variable = "PEGCRAFT_" + nombre.upper()
    ruta = shutil.which(os.environ.get(variable) or nombre)
    if not ruta:
        raise FalloDeUso(f"falta {nombre}: instalalo, ponlo en el PATH o apunta {variable} a su ruta")
    return ruta


def _comprobar_programas() -> None:
    if not Path(config.EXE).is_file():
        raise FalloDeUso(AVISO_SIN_BINARIO.format(exe=config.EXE))
    if subprocess.run([str(config.EXE), "lote", "--help"], capture_output=True).returncode:
        raise FalloDeUso(f"{config.EXE} es un rasterizador anterior (sin `lote`): recompilalo con cargo build --release --manifest-path crates/pegcraft-render/Cargo.toml")
    _programa("ffmpeg")
    _programa("ffprobe")


def _comprobar_salida(salida: Path, escenas: list[Path]) -> None:
    destino = salida.resolve()
    for xs in escenas:
        if xs.is_file() and destino.is_relative_to(xs.resolve().parent):
            raise FalloDeUso(f"la salida {salida} esta dentro de la carpeta de la escena {xs.parent}: elige otra")
    if salida.exists() and not salida.is_dir():
        raise FalloDeUso(f"la salida {salida} existe y no es una carpeta")


# ---------------------------------------------------------------- etapas

def _rasterizar(ir: Path, png: Path, log: Path, trabajadores) -> None:
    cmd = [str(config.EXE), "lote", str(ir), "--out", str(png), "--resumen", str(log.with_name("render.json"))]
    if trabajadores:
        cmd += ["--trabajadores", str(trabajadores)]
    with open(log, "wb") as f:
        rc = subprocess.run(cmd, stdout=f, stderr=subprocess.STDOUT).returncode
    if rc:
        lineas = log.read_text(encoding="utf-8", errors="replace").splitlines()
        fallos = [x for x in lineas if x.startswith(("fallo:", "error:"))] or lineas
        raise FalloEscena(f"el render fallo (codigo {rc}): " + " | ".join(fallos[:3])[:600])


def _codificar(png: Path, mp4: Path, fps: float, n: int, log: Path) -> None:
    """`png/fNNNN.png` (1..n) -> H.264. Se corre dentro de `png` para que un `%` en la ruta no se lea como patron."""
    cmd = [_programa("ffmpeg"), "-hide_banner", "-nostdin", "-v", "error", "-n", "-framerate", f"{fps:g}", "-start_number", "1", "-i", "f%04d.png", "-frames:v", str(n),
           # lados pares (los exige yuv420p) y matriz BT.709 declarada: sin ella el color de HD se corre al reproducir
           "-vf", "pad=ceil(iw/2)*2:ceil(ih/2)*2,scale=out_color_matrix=bt709:out_range=tv,format=yuv420p",
           "-c:v", "libx264", "-preset", "medium", "-crf", "16", "-colorspace", "bt709", "-color_primaries", "bt709", "-color_trc", "bt709",
           "-movflags", "+faststart", str(mp4.resolve())]
    with open(log, "wb") as f:
        rc = subprocess.run(cmd, cwd=png, stdout=f, stderr=subprocess.STDOUT).returncode
    if rc:
        raise FalloEscena(f"ffmpeg fallo (codigo {rc}): {log.read_text(encoding='utf-8', errors='replace')[-400:]}")


def medir_mp4(mp4) -> dict:
    """Fotogramas (contados, no declarados), fps y duracion del video, segun ffprobe."""
    r = subprocess.run([_programa("ffprobe"), "-v", "error", "-count_frames", "-select_streams", "v:0", "-show_entries",
                        "stream=nb_read_frames,r_frame_rate,duration", "-of", "json", str(mp4)], capture_output=True, text=True)
    try:
        s = json.loads(r.stdout)["streams"][0]
        num, den = s["r_frame_rate"].split("/")
        return {"fotogramas": int(s["nb_read_frames"]), "fps": int(num) / int(den), "duracion_s": float(s["duration"])}
    except (KeyError, IndexError, ValueError, ZeroDivisionError):
        raise FalloEscena(f"ffprobe no pudo leer el MP4 {mp4}: {r.stderr[-300:]}") from None


def comprobar_mp4(medido: dict, n: int, fps: float) -> None:
    """Un ffmpeg que se queda corto no siempre falla: el MP4 tiene que tener `n` fotogramas y durar `n / fps` (margen: medio fotograma)."""
    if medido["fotogramas"] != n or abs(medido["fps"] - fps) > 0.01 or abs(medido["duracion_s"] - n / fps) > 0.5 / fps:
        raise FalloEscena(f"MP4 distinto de lo esperado: {medido['fotogramas']} fotogramas, {medido['fps']:g} fps, {medido['duracion_s']:.3f} s; "
                          f"se esperaban {n}, {fps:g} fps, {n / fps:.3f} s")


# ---------------------------------------------------------------- una escena y la cola

def _carpeta_nueva(salida: Path, nombre: str) -> Path:
    """Crea `salida/nombre`, o `nombre-2`, `-3`... sin reutilizar ninguna que exista."""
    k = 1
    while True:
        d = salida / (nombre if k == 1 else f"{nombre}-{k}")
        try:
            d.mkdir(parents=True)
            return d
        except FileExistsError:
            k += 1


def _renombrar_sin_pisar(origen: Path, salida: Path, nombre: str) -> Path:
    k = 1
    while True:
        d = salida / (nombre if k == 1 else f"{nombre}-{k}")
        if not d.exists():
            os.rename(origen, d)
            return d
        k += 1


def _hacer(xstage: Path, trabajo: Path, opciones: dict, decir) -> dict:
    escena = abrir(str(xstage))
    n, fps = escena.n_fotogramas, escena.fps
    if n < 1:
        raise FalloEscena("la escena no declara cuantos fotogramas tiene (scene@nbframes)")
    if not fps or fps <= 0:
        raise FalloEscena("la escena no declara los fotogramas por segundo (options/framerate)")
    tiempos = {}
    ir, png = trabajo / "ir", trabajo / "png"
    ir.mkdir()
    try:
        t = time.perf_counter()
        cada = max(1, n // 10)
        decir(f"  horneando {n} fotogramas ({fps:g} fps)")
        horneado = R2.hornear_rango(xstage, ir, 1, n, procesos=opciones["procesos"], imagenes=opciones["imagenes"],
                                    avance=lambda i, total, _f: decir(f"  horneado {i}/{total}") if i % cada == 0 or i == total else None)
        tiempos["horneado_s"] = round(time.perf_counter() - t, 2)
        t = time.perf_counter()
        decir("  dibujando")
        _rasterizar(ir, png, trabajo / "render.log", opciones["trabajadores"])
        tiempos["render_s"] = round(time.perf_counter() - t, 2)
    finally:
        if not opciones["conservar_ir"]:
            shutil.rmtree(ir, ignore_errors=True)      # solo la carpeta que se acaba de crear aqui
    esperados = {f"f{i:04d}.png" for i in range(1, n + 1)}
    hay = {p.name for p in png.iterdir()} if png.is_dir() else set()
    if hay != esperados:
        raise FalloEscena(f"PNG incompletos: se esperaban {n}, faltan {len(esperados - hay)} y sobran {len(hay - esperados)}")
    t = time.perf_counter()
    decir("  codificando el MP4")
    mp4 = trabajo / f"{xstage.stem}.mp4"
    _codificar(png, mp4, fps, n, trabajo / "ffmpeg.log")
    medido = medir_mp4(mp4)
    comprobar_mp4(medido, n, fps)
    tiempos["mp4_s"] = round(time.perf_counter() - t, 2)
    return {"fotogramas": n, "fps": fps, "duracion_s": medido["duracion_s"], "avisos_del_horneado": horneado["avisos"], **tiempos}


def renderizar_una(xstage: Path, salida: Path, opciones: dict, decir) -> dict:
    """Devuelve la fila del resumen; nunca lanza por un fallo de la escena."""
    inicio = time.perf_counter()
    fila = {"escena": str(xstage), "ok": False}
    trabajo = None
    try:
        if not xstage.is_file() or xstage.suffix.lower() != ".xstage":
            raise FalloEscena("no existe o no es un archivo .xstage")
        final = salida / xstage.stem
        if final.exists():
            raise FalloEscena(f"la carpeta de salida {final} ya existe y no se pisa: usa otra --salida o renombrala")
        trabajo = _carpeta_nueva(salida, xstage.stem + ".parcial")
        datos = _hacer(xstage, trabajo, opciones, decir)
        datos["pared_s"] = round(time.perf_counter() - inicio, 2)
        (trabajo / "resumen.json").write_text(json.dumps({"escena": str(xstage), **datos}, ensure_ascii=False, indent=1), encoding="utf-8")
        os.rename(trabajo, final)                      # en Windows falla si `final` aparecio mientras tanto: no se pisa
        return {**fila, "ok": True, "carpeta": str(final), **datos}
    except (Exception, SystemExit) as ex:
        fila["error"] = str(ex) if isinstance(ex, FalloEscena) else f"{type(ex).__name__}: {ex}"
        if trabajo is not None and trabajo.is_dir():
            try:
                (trabajo / "error.txt").write_text(f"{xstage}\n{fila['error']}\n\n{traceback.format_exc()}", encoding="utf-8")
                trabajo = _renombrar_sin_pisar(trabajo, salida, xstage.stem + ".fallo")
            except OSError:
                pass
            fila["carpeta"] = str(trabajo)
        fila["pared_s"] = round(time.perf_counter() - inicio, 2)
        return fila


def _archivo_resumen(salida: Path) -> Path:
    marca, k = time.strftime("%Y%m%d-%H%M%S"), 1
    while True:
        ruta = salida / (f"resumen-{marca}.json" if k == 1 else f"resumen-{marca}-{k}.json")
        try:
            ruta.open("x").close()
            return ruta
        except FileExistsError:
            k += 1


def renderizar_escenas(escenas: list[Path], salida: Path, conservar_ir: bool = False, procesos: int | None = None, imagenes: str = "referencia",
                       trabajadores: int | None = None, decir=print) -> dict:
    """La cola completa. `FalloDeUso` (sin escribir nada) si no se puede empezar. El resumen queda en `salida/resumen-<fecha>.json`, escena a escena."""
    if not escenas:
        raise FalloDeUso("no hay escenas: pasa archivos .xstage o --lista <archivo>")
    escenas = [Path(x).absolute() for x in escenas]
    salida = Path(salida).absolute()
    _comprobar_programas()
    _comprobar_salida(salida, escenas)
    salida.mkdir(parents=True, exist_ok=True)
    opciones = {"conservar_ir": conservar_ir, "procesos": procesos, "imagenes": imagenes, "trabajadores": trabajadores}
    informe = _archivo_resumen(salida)
    filas: list[dict] = []
    inicio = time.perf_counter()
    for i, xs in enumerate(escenas, 1):
        decir(f"escena {i}/{len(escenas)}: {xs}")
        filas.append(renderizar_una(xs, salida, opciones, decir))
        resumen = {"salida": str(salida), "informe": str(informe), "pedidas": len(escenas), "hechas": len(filas), "fallos": sum(not f["ok"] for f in filas),
                   "pared_s": round(time.perf_counter() - inicio, 2), "escenas": filas}
        informe.write_text(json.dumps(resumen, ensure_ascii=False, indent=1), encoding="utf-8")
    return resumen


def main(a) -> int:
    for flujo in (sys.stdout, sys.stderr):
        if hasattr(flujo, "reconfigure"):
            flujo.reconfigure(errors="replace")      # una consola sin tildes no debe tumbar la cola
    try:
        escenas = [Path(x) for x in a.escenas]
        if a.lista:
            try:
                escenas += leer_lista(a.lista)
            except OSError as ex:
                raise FalloDeUso(f"no se puede leer la lista {a.lista}: {ex}") from None
        res = renderizar_escenas(escenas, a.salida, conservar_ir=a.conservar_ir, procesos=None if a.procesos == "auto" else int(a.procesos),
                                 imagenes=a.imagenes, trabajadores=a.trabajadores, decir=lambda s: print(s, flush=True))
    except (FalloDeUso, ValueError) as ex:
        print(f"error: {ex}", file=sys.stderr)
        return 2
    except KeyboardInterrupt:
        print("interrumpido: la escena a medias queda en su carpeta .parcial", file=sys.stderr)
        return 130
    print(f"\nresumen: {res['hechas'] - res['fallos']} bien, {res['fallos']} con fallo, {res['pared_s']} s")
    for f in res["escenas"]:
        if f["ok"]:
            print(f"  OK     {f['carpeta']}  ({f['fotogramas']} fotogramas, {f['duracion_s']:.2f} s de video, {f['pared_s']} s; {f['avisos_del_horneado']} avisos)")
        else:
            print(f"  FALLO  {f['escena']}: {f['error']}")
    print(f"  detalle: {res['informe']}")
    return 1 if res["fallos"] else 0
