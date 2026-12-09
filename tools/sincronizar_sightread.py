"""sincronizar_sightread: deja `<pegcraft>/sightread/` igual al arbol COMMITEADO de sightread en una referencia de git.

La copia va en una sola direccion (sightread -> pegcraft): nada vuelve a sightread desde aqui.

Uso:
    python -I tools/sincronizar_sightread.py <repo_sightread_o_worktree> <ref> [--destino RAIZ_PEGCRAFT] [--en-seco]

    repo_sightread_o_worktree  un repositorio (o worktree) de sightread; la ruta se pasa siempre por argumento, no esta escrita en el codigo
    ref                        rama, etiqueta o commit de ese repositorio (el arbol de esa referencia es lo que se copia)
    --destino                  raiz de pegcraft (por omision, la raiz de este repositorio); se escribe en <destino>/sightread/
    --en-seco                  cuenta lo que cambiaria sin escribir ni borrar nada

Usa `git archive` (los blobs de la referencia, no el arbol de trabajo): no arrastra CRLF, archivos sin versionar ni cambios sin commitear.
Escribe lo que cambio, borra de la copia lo que ya no existe en el origen y quita las carpetas que quedan vacias.
Rechaza un archivo del origen cuya ruta salga de la carpeta de destino (absoluta o con `..`).
"""
from __future__ import annotations

import argparse
import io
import shutil
import subprocess
import sys
import tarfile
from pathlib import Path


def _ruta_segura(nombre: str) -> None:
    """Falla si una ruta del origen es absoluta o sube con `..` (saldria de la carpeta de destino)."""
    p = Path(nombre)
    if p.is_absolute() or nombre.startswith(("/", "\\")) or ".." in p.parts or ".." in nombre.replace("\\", "/").split("/"):
        raise ValueError(f"ruta fuera del destino en el origen: {nombre}")


def _blobs(origen: Path, ref: str) -> dict[str, bytes]:
    datos = subprocess.run(["git", "-C", str(origen), "-c", "core.autocrlf=false", "archive", "--format=tar", ref], check=True, capture_output=True).stdout
    nuevos: dict[str, bytes] = {}
    with tarfile.open(fileobj=io.BytesIO(datos)) as tf:
        for m in tf.getmembers():
            if not m.isfile():
                continue
            _ruta_segura(m.name)
            nuevos[m.name] = tf.extractfile(m).read()
    if not nuevos:
        raise ValueError("el archivo de git vino vacio: ¿la referencia existe y tiene archivos?")
    return nuevos


def sincronizar(origen: Path, ref: str, raiz_destino: Path, en_seco: bool = False) -> dict:
    """Deja `<raiz_destino>/sightread/` igual al arbol de `ref`. Devuelve {origen, escritos, borrados, iguales}."""
    destino = Path(raiz_destino) / "sightread"
    nuevos = _blobs(Path(origen), ref)
    existentes = {p.relative_to(destino).as_posix() for p in destino.rglob("*") if p.is_file()} if destino.exists() else set()
    borrados = sorted(existentes - set(nuevos))
    escritos = 0
    for rel, datos in nuevos.items():
        p = destino / rel
        if p.exists() and p.read_bytes() == datos:
            continue
        escritos += 1
        if not en_seco:
            p.parent.mkdir(parents=True, exist_ok=True)
            p.write_bytes(datos)
    if not en_seco:
        for rel in borrados:
            (destino / rel).unlink()
        for d in sorted((q for q in destino.rglob("*") if q.is_dir()), reverse=True):
            if not any(d.iterdir()):
                shutil.rmtree(d)
    return {"origen": len(nuevos), "escritos": escritos, "borrados": len(borrados), "iguales": len(nuevos) - escritos}


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("origen", help="repositorio o worktree de sightread")
    ap.add_argument("ref", help="rama, etiqueta o commit de sightread")
    ap.add_argument("--destino", default=str(Path(__file__).resolve().parent.parent), help="raiz de pegcraft (por omision este repositorio)")
    ap.add_argument("--en-seco", action="store_true", help="solo cuenta; no escribe ni borra")
    a = ap.parse_args(argv)
    r = sincronizar(Path(a.origen), a.ref, Path(a.destino), a.en_seco)
    print(("en seco: " if a.en_seco else "") + f"sincronizados: {r['origen']} archivos en el origen, {r['escritos']} escritos, {r['borrados']} borrados")
    return 0


if __name__ == "__main__":
    sys.exit(main())
