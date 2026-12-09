"""Plano -> PNG por lotes con GPU (crates\\pegcraft-gpu, vello+wgpu) o CPU (pegcraft-render), y comparacion pixel a pixel.

    python -m pegcraft.gpu.render_lote DIR_plano --frames 22:46 --out carpeta [--gpu|--cpu|--ambos]

Rearma el documento `scene_ir` 1.3 de cada cuadro con Plano.cuadro_ir(N) y lo dibuja con `scene-ir` (CPU: `pegcraft-render scene-ir`, un proceso por cuadro;
GPU: `pegcraft-gpu scene-ir`, un proceso por cuadro; resumen de tiempos en <out>/gpu/resumen.json). Un plano del horneador anterior da `PlanoNoSoportado`.
--ambos compara los PNG (<out>/comparacion.json: max dif, % px distintos, % px dif>24 por cuadro).
"""
import argparse, json, os, subprocess, sys, time
from pathlib import Path

import numpy as np

RAIZ = Path(__file__).resolve().parents[2]
GPU_EXE = Path(os.environ["PEGCRAFT_GPU_EXE"]) if os.environ.get("PEGCRAFT_GPU_EXE") else RAIZ / "crates" / "target" / "release" / ("pegcraft-gpu" + (".exe" if sys.platform == "win32" else ""))


def rango(spec, frames):
    if spec in (None, "todos"):
        return list(frames)
    if ":" in spec:
        a, b = spec.split(":")
        return [f for f in frames if int(a) <= f <= int(b)]
    return [int(x) for x in spec.split(",")]


def escribir_escenas(plano_dir, frames, destino):
    """Escribe el `scene_ir` 1.3 de cada cuadro (un plano del horneador anterior da `PlanoNoSoportado`). `plano_dir`: la carpeta o un `Plano` ya abierto."""
    from ..compilar.plano import Plano
    t0 = time.perf_counter()
    P = plano_dir if isinstance(plano_dir, Plano) else Plano(plano_dir)
    fr = rango(frames, P.frames)
    destino = Path(destino); destino.mkdir(parents=True, exist_ok=True)
    rutas = []
    for n in fr:
        r = destino / f"f{n:04d}.json"
        json.dump(P.cuadro_ir(n), open(r, "w", encoding="utf-8"), ensure_ascii=False)
        rutas.append(r)
    return rutas, time.perf_counter() - t0


def render_gpu_ir(rutas, out, fallback_cpu=False):
    """Planos v2: un `pegcraft-gpu scene-ir` por cuadro. Devuelve (resumen {pared_ms, cuadros_por_s, medio_ms, init_gpu_ms}, tiempo total)."""
    out = Path(out); out.mkdir(parents=True, exist_ok=True)
    t0 = time.perf_counter()
    ms = []
    for r in rutas:
        cmd = [str(GPU_EXE), "scene-ir", str(r), "--out", str(out / (r.stem + ".png"))] + (["--fallback-cpu"] if fallback_cpu else [])
        p = subprocess.run(cmd, capture_output=True, text=True)
        if p.returncode:
            raise RuntimeError(f"pegcraft-gpu scene-ir fallo ({r.name}): " + p.stderr[-400:])
        ms.append(float(json.loads(p.stdout)["ms"]["total"]))
    tot = time.perf_counter() - t0
    j = {"pared_ms": tot * 1000.0, "cuadros_por_s": len(rutas) / tot if tot else 0.0, "medio_ms": round(sum(ms) / len(ms), 3) if ms else 0.0, "init_gpu_ms": None}
    (out / "resumen.json").write_text(json.dumps({"cuadros": [{"cuadro": r.stem, "ms": m} for r, m in zip(rutas, ms)], **j}, indent=1), encoding="utf-8")
    return j, tot


def render_cpu(rutas, out):
    """Un `pegcraft-render scene-ir` por cuadro. Devuelve (tiempos por cuadro, tiempo total)."""
    from ..medir.render import EXE
    out = Path(out); out.mkdir(parents=True, exist_ok=True)
    t = []
    t0 = time.perf_counter()
    for r in rutas:
        t1 = time.perf_counter()
        subprocess.run([str(EXE), "scene-ir", str(r), "--out", str(out / (r.stem + ".png"))], check=True, capture_output=True)
        t.append(time.perf_counter() - t1)
    return t, time.perf_counter() - t0


def comparar(dir_a, dir_b, nombres):
    from PIL import Image
    filas = []
    for n in nombres:
        a = np.asarray(Image.open(Path(dir_a) / f"{n}.png").convert("RGBA")).astype(np.int16)
        b = np.asarray(Image.open(Path(dir_b) / f"{n}.png").convert("RGBA")).astype(np.int16)
        d = np.abs(a - b).max(axis=2)
        filas.append({"cuadro": n, "max": int(d.max()), "pct_distintos": round(float((d > 0).mean() * 100), 4), "pct_mayor_24": round(float((d > 24).mean() * 100), 4),
                      "media_dif_en_distintos": round(float(d[d > 0].mean()) if (d > 0).any() else 0.0, 3)})
    return filas


def main(argv=None):
    ap = argparse.ArgumentParser(prog="python -m pegcraft.gpu.render_lote")
    ap.add_argument("plano"); ap.add_argument("--frames", default="todos"); ap.add_argument("--out", required=True)
    g = ap.add_mutually_exclusive_group()
    g.add_argument("--gpu", action="store_true"); g.add_argument("--cpu", action="store_true"); g.add_argument("--ambos", action="store_true")
    a = ap.parse_args(argv)
    out = Path(a.out)
    from ..compilar.plano import Plano
    P = Plano(a.plano)
    rutas, t_esc = escribir_escenas(P, a.frames, out / "escenas")
    res = {"cuadros": len(rutas), "escenas_s": round(t_esc, 3)}
    nombres = [r.stem for r in rutas]
    if a.cpu or a.ambos:
        t, tot = render_cpu(rutas, out / "cpu")
        res["cpu"] = {"total_s": round(tot, 2), "por_cuadro_s": round(tot / len(t), 3), "cuadros_por_s": round(len(t) / tot, 2)}
    if a.gpu or a.ambos or not a.cpu:
        j, tot = render_gpu_ir(rutas, out / "gpu")
        res["gpu"] = {"total_proceso_s": round(tot, 2), "pared_lote_s": round(j["pared_ms"] / 1000, 3), "cuadros_por_s": round(j["cuadros_por_s"], 2), "medio_ms": j["medio_ms"], "init_gpu_ms": j["init_gpu_ms"]}
    if a.ambos:
        f = comparar(out / "cpu", out / "gpu", nombres)
        res["comparacion"] = {"max": max(x["max"] for x in f), "pct_distintos_medio": round(sum(x["pct_distintos"] for x in f) / len(f), 4), "pct_mayor_24_medio": round(sum(x["pct_mayor_24"] for x in f) / len(f), 4)}
        json.dump(f, open(out / "comparacion.json", "w", encoding="utf-8"), indent=1)
    json.dump(res, open(out / "resumen_lote.json", "w", encoding="utf-8"), indent=1)
    print(json.dumps(res, indent=1))


if __name__ == "__main__":
    main()
