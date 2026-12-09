"""PLANO nativo: lector (render-plano) del plano que escribe `compilar` (escritor: `plano_v2.py`). Esquema y limites: (doc interna omitida)

Layout (un plano es un directorio, D-Fmt):
  plano/scene.json                         Scene externa minima + bloque `x-harmony` (escena de origen)
  plano/anim/escena.tensores.safetensors   keys, key_interp, channel_offsets, exposure_runs, exposure_offsets, baked (F32 [F, P*12])
                                           + extensiones: exacto (F64 [F, P*8]), extras_idx (I32 [F, P]), cuadro_idx (I32 [F])
  plano/anim/escena.tensores.json          diccionario: canales, pistas de exposicion, piezas, columnas
  plano/anim/escena.x-harmony.json         sidecar `x-harmony/2` {modelo, origen, residual} (el lector acepta tambien `/1`; el modelo de v2 esta en plano_v2.py)
  plano/harmony/{arbol.json.gz,manifiesto.json,mapa_ids.json}   residual: proyecto Harmony como arbol exacto (compilar/residual.py)
  plano/dibujos/<clave>.json               activos (el contenido de cada pieza; la clave es por contenido)
  plano/fuentes.json                       clave -> .tvg de origen (ruta relativa a la escena + sha256)
"""
import json, time
from pathlib import Path
from safetensors.numpy import load_file
from . import avisos as avisos_mod

ESQUEMA_2 = "x-harmony/2"


def cargar_sidecar(ruta):
    """-> (raw, plano). `raw` = dict tal cual esta en disco (con TODO campo desconocido, E5); `plano` = vista plana del modelo
    que usa el lector, para `x-harmony/1` (todo en la raiz) y `x-harmony/2` (modelo/origen/residual)."""
    raw = json.load(open(ruta, encoding="utf-8"))
    if raw.get("esquema") == ESQUEMA_2:
        flat = dict(raw["modelo"])
        flat["escena"] = (raw.get("origen") or {}).get("escena")
    else:
        flat = dict(raw)
    return raw, flat


REQUIERE_SOPORTADO = ("scene_ir-1.3",)          # tokens de `formato.requiere` que este lector entiende (R3: un plano que exige otro no se lee en silencio)


class PlanoNoSoportado(RuntimeError):
    pass


def reescribir_sidecar(ruta, destino=None):
    """Carga y vuelve a escribir el sidecar sin perder campos extra (E5)."""
    raw, _ = cargar_sidecar(ruta)
    Path(destino or ruta).write_bytes(json.dumps(raw, ensure_ascii=False, separators=(",", ":")).encode("utf-8"))


class Plano:
    """Lector. Carga tensores y sidecar UNA vez; `cuadro_ir(N)` rearma el scene_ir de un fotograma (sin .xstage ni .tvg)."""

    def __init__(self, directorio, exacto=True):
        t0 = time.perf_counter()
        self.dir = Path(directorio); pl = self.dir / "plano"
        self.T = load_file(str(pl / "anim" / "escena.tensores.safetensors"))
        self.raw, self.S = cargar_sidecar(pl / "anim" / "escena.x-harmony.json")      # acepta x-harmony/1 y /2
        self.fi = {f: i for i, f in enumerate(self.S["frames"])}
        self.usar_exacto = exacto and "exacto" in self.T
        no = [r for r in self.formato.get("requiere", []) if r not in REQUIERE_SOPORTADO]
        if no:
            raise PlanoNoSoportado(f"{self.dir}: el plano exige {no} (este lector entiende {list(REQUIERE_SOPORTADO)})")
        self.t_carga = time.perf_counter() - t0

    @property
    def formato(self):
        """Cabecera `formato` del sidecar. Sin ella (planos anteriores a la FASE 1) = {version:1|2 segun el esquema, capas:[C1(+C0)], requiere:[]}."""
        f = self.raw.get("formato")
        if f is not None:
            return f
        v2 = self.raw.get("esquema") == ESQUEMA_2
        return {"version": 2 if v2 else 1, "capas": ["C1"] + (["C0"] if v2 and self.raw.get("residual") else []), "requiere": [], "avisos": None, "sin_cabecera": True}

    def avisos_formato(self):
        """Avisos DEL PLANO (no de un cuadro) por codigo: {codigo: n|texto}. Los planos sin cabecera traen PLANO_SIN_MEZCLA (no fallan)."""
        f = self.formato; out = dict(f.get("avisos") or {})
        if f.get("sin_cabecera"):
            out["PLANO_SIN_MEZCLA"] = avisos_mod.EXTRA["PLANO_SIN_MEZCLA"]
        return out

    @property
    def frames(self):
        return self.S["frames"]

    @property
    def es_v2(self):
        """`True` si el plano es de `compilar` (documentos `scene_ir` 1.3: se leen con `cuadro_ir`); si no, es de un horneador retirado."""
        return self.S.get("motor") == "v2"

    def activo(self, clave):
        """Contenido de un activo de un plano v2 (`plano/dibujos/<clave>.json`)."""
        if not hasattr(self, "_activos"):
            self._activos = {}
        if clave not in self._activos:
            self._activos[clave] = json.load(open(self.dir / "plano" / "dibujos" / f"{clave}.json", encoding="utf-8"))
        return self._activos[clave]

    def cuadro_ir(self, n):
        """Documento `scene_ir` 1.3 del fotograma `n` (solo planos v2)."""
        from . import plano_v2
        if not self.es_v2:
            raise PlanoNoSoportado(f"{self.dir}: es un plano del horneador anterior (escena.json), retirado: recompilar con `compilar`")
        return plano_v2.cuadro_ir(self, n)


def render_plano(directorio, frame, png, salida_json=None, exacto=True):
    """Lee el cuadro del plano y lo pasa al crate. Devuelve tiempos {carga, cuadro, json, render} en segundos."""
    from ..medir.render import renderizar_ir
    t = {}
    t0 = time.perf_counter(); P = Plano(directorio, exacto); t["carga"] = time.perf_counter() - t0
    t0 = time.perf_counter(); doc = P.cuadro_ir(frame); t["cuadro"] = time.perf_counter() - t0
    rj = Path(salida_json) if salida_json else Path(png).with_suffix(".json")
    rj.parent.mkdir(parents=True, exist_ok=True)
    t0 = time.perf_counter(); json.dump(doc, open(rj, "w", encoding="utf-8"), ensure_ascii=False); t["json"] = time.perf_counter() - t0
    t0 = time.perf_counter()
    renderizar_ir(rj, png)               # el muestreo lo fija el contrato `scene_ir`
    t["render"] = time.perf_counter() - t0
    return t
