"""px_ok / px_ok_personajes, IoU de alfa y metrica por grupo."""
import json
import numpy as np
from PIL import Image, ImageFilter


def componer(p, gris=128):
    """RGBA -> (RGB float sobre gris 50 %, alfa 0..255)."""
    im = np.asarray(Image.open(p).convert("RGBA")).astype(np.float32)
    a = im[..., 3:4] / 255.0
    return (im[..., :3] * a + gris * (1 - a)), im[..., 3]


def parsear_mascaras(spec):
    """Rectangulos (x0,y0,x1,y1; x1,y1 excluidos) a excluir de la metrica. Acepta lista de listas, o texto `x0,y0,x1,y1;x0,...` / JSON."""
    if not spec:
        return []
    if isinstance(spec, str):
        spec = spec.strip()
        if spec.startswith("["):
            spec = json.loads(spec)
        else:
            spec = [[int(float(v)) for v in r.split(",")] for r in spec.split(";") if r.strip()]
    out = []
    for r in spec:
        if len(r) != 4:
            raise ValueError(f"mascara invalida {r!r}: se esperan x0,y0,x1,y1")
        out.append(tuple(int(v) for v in r))
    return out


def mapa_mascara(shape, mascaras):
    """bool [H,W]: True = pixel que SI cuenta. Sin mascaras devuelve None (ruta rapida, mismos numeros que antes)."""
    if not mascaras:
        return None
    k = np.ones(shape[:2], bool)
    for x0, y0, x1, y1 in mascaras:
        k[max(y0, 0):max(y1, 0), max(x0, 0):max(x1, 0)] = False
    return k


def metricas(ref, mio, sil=None, T=(24, 8, 0), mascaras=None):
    """px_ok: max|dc| <= T en toda la imagen. Personajes: alfa>8 de `sil` (render solo de los personajes), dilatada ~4 px.
    `mascaras` (opcional): rectangulos x0,y0,x1,y1 excluidos de TODAS las cifras (timecode quemado del video); sin ellas, identico a antes.
    Tamanos distintos: si la proporcion es la misma, la referencia se reduce al tamano de `mio` con filtro de caja (promedio por area) y el
    resultado lo dice en `ref_reescalada`; si la proporcion difiere, ValueError con los dos tamanos."""
    A, _ = componer(ref); B, _ = componer(mio)
    reesc = None
    if A.shape[:2] != B.shape[:2]:
        (ha, wa), (hb, wb) = A.shape[:2], B.shape[:2]
        if abs(wa / ha - wb / hb) > 1e-3:
            raise ValueError(f"tamanos con distinta proporcion: referencia {wa}x{ha}, render {wb}x{hb}")
        im = Image.open(ref).convert("RGBA").resize((wb, hb), Image.BOX)
        a = np.asarray(im).astype(np.float32)
        A = a[..., :3] * (a[..., 3:4] / 255.0) + 128 * (1 - a[..., 3:4] / 255.0)
        reesc = [wa, ha]
    d = np.abs(A - B).max(axis=2)
    keep = mapa_mascara(d.shape, parsear_mascaras(mascaras))
    if keep is not None and not keep.any():
        raise ValueError("la mascara cubre toda la imagen")
    dk = d if keep is None else d[keep]
    r = {f"px_ok_T{t}": float((dk <= t).mean()) for t in T}
    if keep is not None:
        r["px_excluidos"] = int((~keep).sum())
    r["px_ok"] = r["px_ok_T24"]
    if reesc:
        r["ref_reescalada"] = reesc
    if sil is not None:
        s = (np.asarray(Image.open(sil).convert("RGBA"))[..., 3] > 8).astype(np.uint8) * 255
        s = np.asarray(Image.fromarray(s).filter(ImageFilter.MaxFilter(9))) > 0
        if keep is not None:
            s = s & keep
        r["n_px_personaje"] = int(s.sum())
        for t in T:
            r[f"px_ok_personajes_T{t}"] = float((d[s] <= t).mean()) if s.any() else None
        r["px_ok_personajes"] = r.get("px_ok_personajes_T24")
    return r


def caja_alfa(p, umbral=8, margen=10):
    al = np.asarray(Image.open(p).convert("RGBA"))[..., 3] > umbral
    ys, xs = np.nonzero(al)
    return (max(xs.min() - margen, 0), max(ys.min() - margen, 0), xs.max() + margen, ys.max() + margen)


def metrica_grupo(ref_solo, mio_solo, caja=None, T=24):
    """Un grupo/personaje renderizado SOLO (fondo transparente) en ambos: px_ok dentro de la union de siluetas y IoU de alfa,
    en la caja del alfa de la referencia (+-10 px) o `caja`=(x0,y0,x1,y1). Es la cifra 'Personaje'."""
    x0, y0, x1, y1 = caja or caja_alfa(ref_solo)
    A, aA = componer(ref_solo); B, aB = componer(mio_solo)
    d = np.abs(A - B).max(2)[y0:y1, x0:x1]
    a = aA[y0:y1, x0:x1] > 127; b = aB[y0:y1, x0:x1] > 127
    u = max(int((a | b).sum()), 1)
    return {"caja": [int(x0), int(y0), int(x1), int(y1)], "px_ok": float(((d <= T) & (a | b)).sum() / u), "iou_alfa": float((a & b).sum() / u)}


def main(ref, mio, sil=None, salida_json=None, mascaras=None):
    r = metricas(ref, mio, sil, mascaras=mascaras)
    print(json.dumps(r))
    if salida_json:
        json.dump(r, open(salida_json, "w"), indent=1)
    return r
