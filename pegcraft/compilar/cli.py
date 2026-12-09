"""Subcomandos `compilar` y `render-plano` (python -m pegcraft ...)."""
import json, sys, time
from pathlib import Path
from . import plano


def rango(spec, xs):
    if spec == "todos":
        from sightread.lector import abrir
        n = abrir(str(xs)).n_fotogramas
        if not n:
            raise SystemExit(f"no pude leer el numero de fotogramas (scene@nbframes) de {xs}")
        return list(range(1, int(n) + 1))
    if ":" in spec:
        a, b = spec.split(":"); return list(range(int(a), int(b) + 1))
    return [int(x) for x in spec.split(",")]


def compilar(xs, frames, salida, conservar_horneado=False, residual=True, depurar_personal=False):
    """Hornea cada fotograma con `bake2` (`scene_ir` 1.3, con `piece`) y escribe el plano v2 (`compilar/plano_v2.py`). Devuelve tiempos y conteos."""
    from ..bake2 import hornear
    from . import plano_v2
    out = Path(salida); out.mkdir(parents=True, exist_ok=True)
    docs, avs, tf = {}, {}, {}
    t_ini = time.perf_counter()
    for f in frames:
        t0 = time.perf_counter()
        h = hornear(xs, f, procedencia=True)
        tf[f] = time.perf_counter() - t0
        docs[f], avs[f] = h.scene_ir, h.avisos
        print(f"  f{f}: {tf[f]:.2f} s", file=sys.stderr)
    t_hor = time.perf_counter() - t_ini
    if conservar_horneado:
        work = out / "_horneado"; work.mkdir(parents=True, exist_ok=True)
        for f in frames:
            (work / f"scene_ir_f{f}.json").write_text(json.dumps(docs[f], ensure_ascii=False), encoding="utf-8")
    t0 = time.perf_counter()
    est = plano_v2.escribir(out, xs, frames, docs, avs, residual=residual, depurar_personal=depurar_personal)
    return {"plano": str(out / "plano"), **est, "t_hornear_total": round(t_hor, 2), "t_escribir_plano": round(time.perf_counter() - t0, 2),
            "t_por_cuadro": {str(k): round(v, 2) for k, v in tf.items()}}


def main(a):
    if a.cmd == "compilar":
        xs = str(Path(a.xstage))
        if Path(xs).is_dir():
            xs = str(next(Path(xs).glob("*.xstage")))
        res = compilar(xs, rango(a.frames, xs), a.salida, conservar_horneado=a.conservar_horneado,
                       residual=not getattr(a, "sin_residual", False), depurar_personal=getattr(a, "depurar_personal", False))
        print(json.dumps(res, ensure_ascii=False))
    elif a.cmd == "vuelta-plano":
        from . import residual
        ed = [tuple(e.split("=", 1)) for e in (a.editar or [])]
        res = residual.vuelta_plano(Path(a.plano) / "plano" if (Path(a.plano) / "plano" / "harmony").is_dir() else a.plano, a.salida,
                                    editar=ed or None, origen_dir=a.origen)
        res["contradicciones"] = residual.contradicciones(a.plano) if (Path(a.plano) / "plano" / "harmony").is_dir() else []
        print(json.dumps(res, ensure_ascii=False))
        return 0 if (res["bytes_ok"] or (ed and res["solo_las_editadas"])) and not res["contradicciones"] else 1
    else:
        t = plano.render_plano(a.plano, a.frame, a.out, a.salida_json, exacto=not a.f32)
        print(json.dumps({k: round(v, 4) for k, v in t.items()}))
    return 0
