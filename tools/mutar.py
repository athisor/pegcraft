"""mutar: aplica mutaciones por reemplazo de texto, corre una prueba por cada una y restaura el archivo verificando su sha256.

Una prueba que no cae al romper el codigo que protege no protege nada. Esta herramienta lo comprueba: cambia un trozo de un archivo,
corre el comando de prueba, y la mutacion tiene que dar un codigo de salida distinto de cero («ROJO»). Si da cero, la prueba no
la vio y se marca «SOBREVIVIO». Al final el archivo se restaura, aunque la prueba reviente, y se compara el sha256 con el de antes.

Uso:
    python tools/mutar.py <spec.json> [--salida resultado.json] [--raiz CARPETA] [--tiempo SEGUNDOS]

`spec.json` es una lista de mutaciones; cada una es un objeto con:

    id       nombre corto (sale en el informe)
    archivo  archivo a mutar (ruta absoluta, o relativa a --raiz, por omision la carpeta actual)
    viejo    texto que se reemplaza (la primera aparicion; un texto de varias lineas se adapta solo a CRLF si el archivo lo usa)
    nuevo    texto que lo sustituye
    cmd      comando de prueba, como lista: ["python", "-m", "unittest", "tests.test_algo"]
    cwd      (opcional) carpeta donde corre el comando; por omision --raiz

Estados del informe:
    ROJO        la prueba fallo con la mutacion: el candado funciona (lo esperado)
    SOBREVIVIO  la prueba paso con la mutacion: no protege esa linea (hay que reforzarla)
    NO APLICA   `viejo` no esta en el archivo: la mutacion no se pudo aplicar
    ERROR       el comando no pudo correr o se paso del tiempo (`detalle` dice por que)

Codigo de salida: 0 si todas las mutaciones dieron ROJO y todos los archivos quedaron restaurados byte a byte; 1 en cualquier otro caso.
Cada fila trae `restaurado` (true si el sha256 coincide con el de antes de mutar) y, si el texto viejo aparece varias veces, `veces`.
"""
from __future__ import annotations

import argparse
import hashlib
import json
import subprocess
import sys
from pathlib import Path

CRLF = "\r\n"
LF = "\n"
TIEMPO_POR_OMISION = 900


def sha256(ruta: Path) -> str:
    return hashlib.sha256(Path(ruta).read_bytes()).hexdigest()


def _resumen(salida: str) -> list[str]:
    """Las ultimas lineas utiles de la salida de una prueba (unittest, cargo o pytest)."""
    claves = ("FAILED", "OK", "Ran ", "test result", "error", "AssertionError")
    return [ln for ln in salida.strip().splitlines() if ln.startswith(claves)][-3:]


def mutar_una(m: dict, raiz: Path | None = None, tiempo: int = TIEMPO_POR_OMISION) -> dict:
    """Aplica una mutacion, corre su prueba y restaura el archivo. Devuelve la fila del informe."""
    base = Path(raiz) if raiz else Path.cwd()
    ruta = Path(m["archivo"])
    if not ruta.is_absolute():
        ruta = base / ruta
    fila: dict = {"id": m["id"]}
    original = ruta.read_bytes()
    antes = hashlib.sha256(original).hexdigest()
    texto = original.decode("utf-8")
    viejo, nuevo = m["viejo"], m["nuevo"]
    if CRLF in texto:
        viejo, nuevo = viejo.replace(CRLF, LF).replace(LF, CRLF), nuevo.replace(CRLF, LF).replace(LF, CRLF)
    veces = texto.count(viejo) if viejo else 0
    if veces == 0:
        return {**fila, "estado": "NO APLICA", "detalle": "el texto viejo no esta en el archivo", "restaurado": True}
    if veces > 1:
        fila["veces"] = veces
    ruta.write_bytes(texto.replace(viejo, nuevo, 1).encode("utf-8"))
    try:
        r = subprocess.run(m["cmd"], cwd=m.get("cwd") or str(base), capture_output=True, text=True, encoding="utf-8",
                           errors="replace", timeout=tiempo)
        fila["rc"] = r.returncode
        fila["estado"] = "ROJO" if r.returncode else "SOBREVIVIO"
        fila["resumen"] = _resumen(r.stdout + "\n" + r.stderr)
    except (OSError, subprocess.TimeoutExpired) as e:
        fila["estado"] = "ERROR"
        fila["detalle"] = f"{type(e).__name__}: {e}"
    finally:
        ruta.write_bytes(original)
    fila["restaurado"] = sha256(ruta) == antes
    return fila


def mutar(spec: list[dict], raiz: Path | None = None, tiempo: int = TIEMPO_POR_OMISION) -> list[dict]:
    return [mutar_una(m, raiz, tiempo) for m in spec]


def todo_en_rojo(filas: list[dict]) -> bool:
    return bool(filas) and all(f["estado"] == "ROJO" and f["restaurado"] for f in filas)


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("spec", help="JSON con la lista de mutaciones")
    ap.add_argument("--salida", help="escribe aqui el informe JSON")
    ap.add_argument("--raiz", help="carpeta base de las rutas relativas y del cwd por omision")
    ap.add_argument("--tiempo", type=int, default=TIEMPO_POR_OMISION, help="segundos maximos por prueba (900)")
    a = ap.parse_args(argv)
    spec = json.loads(Path(a.spec).read_text(encoding="utf-8"))
    filas = mutar(spec, Path(a.raiz) if a.raiz else None, a.tiempo)
    if a.salida:
        Path(a.salida).write_text(json.dumps(filas, indent=1, ensure_ascii=False), encoding="utf-8")
    for f in filas:
        print(f["id"], f["estado"], f.get("resumen", f.get("detalle", "")), "restaurado=" + str(f["restaurado"]))
    return 0 if todo_en_rojo(filas) else 1


if __name__ == "__main__":
    sys.exit(main())
