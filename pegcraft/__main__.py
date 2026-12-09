"""CLI unica: python -m pegcraft <subcomando> ...   (ver (doc interna omitida)

El horneador es `bake2`, que escribe `scene_ir` (docs/formato/scene-ir.md). El horneador anterior (`escena.json` + SVG, `--motor v1`) se retiro:
`--motor v1` da un error que lo dice, y `--motor v2` se acepta (es el unico) para no romper los scripts que ya lo pasan.

  hornear         un fotograma -> scene_ir.json
  hornear-rango   un rango de fotogramas, en uno o varios procesos -> <salida>\\fNNNN\\scene_ir.json
  render-escenas  una o varias .xstage -> PNG + MP4 por escena, en cola (docs/render-escenas.md)
  ver             escena.xstage + fotograma -> PNG (hornea y dibuja de una vez)
  render          scene_ir.json -> PNG con el crate pegcraft-render
  medir           px_ok / px_ok_personajes / (con --solo-ref --solo-mio) metrica de un grupo solo
  keyframes       fotogramas donde cambian los dibujos expuestos
  diag-solos      pieza por pieza contra los `solo` de Harmony (caja, IoU, ECC, contorno); `escena_json` es un scene_ir 1.3 con `piece`
  lamina          completa | tira | zonas
  analizar        carpeta de planos -> log de lo que pegcraft no conoce o no soporta (jsonl + md + resumen.json)
  dibujo          dibujo .tvg <-> modelo de dibujo editable (SVG con datos del trazo / JSON); --verificar = ida y vuelta
"""
import sys, json, argparse

sys.dont_write_bytecode = True


def _zonas(lst):
    z = {}
    for s in lst or []:
        n, v = s.split("=", 1); a = v.split(",")
        z[n] = (*(int(x) for x in a[:4]), float(a[4]) if len(a) > 4 else 2.0)
    return z


def _motor(valor):
    """`--motor`: solo `v2` (el horneador anterior se retiro); `v1` da un error que lo dice."""
    if valor == "v1":
        raise argparse.ArgumentTypeError("el horneador anterior (--motor v1) se retiro (etiqueta git `antes-del-retiro-v1`); `bake2` es el unico motor")
    if valor != "v2":
        raise argparse.ArgumentTypeError(f"motor desconocido {valor!r}: el unico es v2")
    return valor


def _opcion_motor(p):
    p.add_argument("--motor", type=_motor, default="v2", help="solo v2 (bake2, el unico motor; se acepta por compatibilidad con los scripts que lo pasan)")


def main(argv=None):
    ap = argparse.ArgumentParser(prog="python -m pegcraft", description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    sp = ap.add_subparsers(dest="cmd", required=True)

    h = sp.add_parser("hornear", help="hornear un fotograma")
    h.add_argument("xstage"); h.add_argument("fotograma", type=int); h.add_argument("salida")
    h.add_argument("--nombre", default=None, help="archivo de salida (def.: scene_ir.json)")
    _opcion_motor(h)
    h.add_argument("--procedencia", action="store_true", help="escribe `scene_ir` 1.3 con `piece` en cada pieza (identidad estable entre fotogramas, matriz, orden, profundidad)")

    hr = sp.add_parser("hornear-rango", help="hornear un rango de fotogramas en uno o varios procesos (<salida>\\fNNNN\\scene_ir.json)")
    hr.add_argument("xstage"); hr.add_argument("salida")
    hr.add_argument("--desde", type=int, default=1)
    hr.add_argument("--hasta", default="todos", help="N o 'todos' (def.: hasta el ultimo fotograma de la escena)")
    hr.add_argument("--paso", type=int, default=1)
    _opcion_motor(hr)
    hr.add_argument("--procedencia", action="store_true", help="escribe `scene_ir` 1.3 con `piece` en cada pieza")
    hr.add_argument("--procesos", default="auto", help="procesos en paralelo: N o 'auto' (def.: segun los nucleos de la maquina). La salida es la misma con cualquier N")
    hr.add_argument("--imagenes", choices=["incrustadas", "referencia"], default="incrustadas",
                    help="'referencia': las imagenes opacas van como PNG junto al scene_ir (`source.path`, scene_ir 1.2) en vez de base64; rinde lo mismo y pesa mucho menos")

    re_ = sp.add_parser("render-escenas", help="una o varias .xstage (o --lista) -> PNG + MP4 por escena (docs/render-escenas.md)")
    re_.add_argument("escenas", nargs="*", help="archivos .xstage; solo se leen")
    re_.add_argument("--lista", default=None, help="archivo de texto con una .xstage por linea")
    re_.add_argument("--salida", required=True, help="carpeta de salida (una subcarpeta nueva por escena; nunca pisa una existente)")
    re_.add_argument("--conservar-ir", action="store_true", help="no borrar el scene_ir intermedio")
    re_.add_argument("--procesos", default="auto", help="procesos de horneado: N o 'auto'")
    re_.add_argument("--trabajadores", type=int, default=None, help="fotogramas que se dibujan a la vez (def.: segun nucleos y memoria libre)")
    re_.add_argument("--imagenes", choices=["referencia", "incrustadas"], default="referencia", help="como van las imagenes en el IR intermedio (los PNG finales son los mismos)")

    v = sp.add_parser("ver", help="escena.xstage + fotograma -> PNG (hornea con bake2 y dibuja con `pegcraft-render scene-ir`)")
    v.add_argument("xstage"); v.add_argument("fotograma", type=int); v.add_argument("-o", "--out", required=True, help="PNG de salida")
    v.add_argument("--bg", choices=["gris", "transparente"], default="gris")
    _opcion_motor(v)
    v.add_argument("--nodo-salida", default=None, help="ruta del WRITE/DISPLAY cuya entrada se dibuja (por omision el primer WRITE encendido)")
    v.add_argument("--ir", default=None, help="guarda ademas el scene_ir JSON en esta ruta")

    r = sp.add_parser("render", help="scene_ir.json -> PNG")
    r.add_argument("escena", help="un `scene_ir` (`pegcraft-render scene-ir`)"); r.add_argument("--out", required=True)
    r.add_argument("--bg", choices=["gris", "transparente"], default="gris")
    _opcion_motor(r)

    m = sp.add_parser("medir", help="px_ok contra una referencia de Harmony")
    m.add_argument("ref"); m.add_argument("mio")
    m.add_argument("--sil", default=None, help="render de Harmony solo de los personajes (define px_ok_personajes)")
    m.add_argument("--solo-ref", default=None, help="con --solo-mio: metrica de un grupo renderizado solo (px_ok en la union e IoU)")
    m.add_argument("--solo-mio", default=None); m.add_argument("--json", default=None)

    k = sp.add_parser("keyframes", help="fotogramas donde cambian los dibujos")
    k.add_argument("xstage"); k.add_argument("--desde", type=int, default=1); k.add_argument("--hasta", type=int, default=None)
    k.add_argument("--patron", default=None, help="regex sobre la ruta del READ")
    _opcion_motor(k)

    d = sp.add_parser("diag-solos", help="pieza por pieza contra los solo de Harmony")
    d.add_argument("escena_json"); d.add_argument("carpeta_solo"); d.add_argument("salida")
    d.add_argument("pares", nargs="+", help="estado=Top/Grupo/READ[+otro]")
    d.add_argument("--fotograma", type=int, default=22)
    _opcion_motor(d)

    l = sp.add_parser("lamina", help="laminas de comparacion")
    l.add_argument("tipo", choices=["completa", "tira", "zonas"])
    l.add_argument("salida"); l.add_argument("imagenes", nargs="+", help="completa: ref mio | tira: etq=ruta... | zonas: ref etq=mio...")
    l.add_argument("--caja", default="auto"); l.add_argument("--escala", type=float, default=1.0)
    l.add_argument("--diff", default=None, help="i,j (tira)"); l.add_argument("--zona", action="append", help="nombre=x0,y0,x1,y1[,escala] (zonas)")

    co = sp.add_parser("compilar", help="escena -> plano nativo (tensores + sidecar x-harmony + activos por contenido; (doc interna omitida)")
    co.add_argument("xstage"); co.add_argument("--frames", required=True, help="A:B | n,m,k | todos"); co.add_argument("--salida", required=True)
    co.add_argument("--conservar-horneado", action="store_true")
    _opcion_motor(co)
    co.add_argument("--sin-residual", action="store_true", help="no escribir plano/harmony/ (arbol de origen exacto)")
    co.add_argument("--depurar-personal", action="store_true", help="SOLO si el autor lo pide: reemplaza username/realUsername y rutas absolutas en el arbol (rompe la identidad byte a byte)")
    an = sp.add_parser("analizar", help="detecta lo que pegcraft no conoce o no soporta en una carpeta de planos (log jsonl + resumen md/json)")
    an.add_argument("entradas", nargs="*", help="carpetas (recursivo) o .xstage; solo se leen")
    an.add_argument("--verificar", default=None, metavar="ARCHIVO", help="NO analiza: revisa un *_compartible.json y sale con 1 si trae rutas, nombres, URLs, correos o texto libre")
    an.add_argument("--escenas", default=None, help="con --verificar: carpeta con las escenas originales; ningun nombre de archivo, carpeta, nodo o columna puede aparecer")
    an.add_argument("--planos", default=None, help="subconjunto: archivo con un .xstage por linea, o trozos de ruta separados por comas")
    an.add_argument("--log", default=None, help="ruta base del log: escribe <base>.jsonl, <base>.md y <base>.resumen.json")
    an.add_argument("--fotogramas", default="muestra", help="muestra (primero, medio, ultimo) | todos | A:B | n,m,k")
    an.add_argument("--compartible", action="store_true", help="escribe ademas <base>_compartible.json: solo categoria, clave, conteos y versiones (sin rutas ni nombres)")
    _opcion_motor(an)
    vp = sp.add_parser("vuelta-plano", help="plano -> .xstage/.aux originales desde harmony/arbol.json.gz (byte a byte) [--editar REF=VALOR]")
    vp.add_argument("plano"); vp.add_argument("--salida", required=True)
    vp.add_argument("--editar", action="append", default=None, metavar="REF=VALOR", help="REF = id de harmony/mapa_ids.json (+/subruta y @atributo) o ruta del arbol; exige que cambie solo esa linea")
    vp.add_argument("--origen", default=None, help="carpeta del proyecto original: verifica el sha256 de las referencias (.tvg...)")
    rp = sp.add_parser("render-plano", help="plano -> PNG de un fotograma (sin .xstage ni .tvg)")
    rp.add_argument("plano"); rp.add_argument("--frame", type=int, required=True); rp.add_argument("--out", required=True)
    rp.add_argument("--salida-json", default=None); rp.add_argument("--f32", action="store_true", help="usar solo el tensor baked F32 (spec D-Tab)")

    dj = sp.add_parser("dibujo", help="dibujo .tvg <-> modelo de dibujo editable (SVG con los datos del trazo, o JSON); --verificar comprueba la ida y vuelta (docs/formato/modelo-de-dibujo.md)")
    dj.add_argument("entrada", help=".tvg, .svg o .json del modelo; con --verificar, un .tvg o una carpeta (solo lee)")
    dj.add_argument("-o", "--svg", default=None, help="escribe la forma SVG"); dj.add_argument("--json", default=None, help="escribe la forma JSON")
    dj.add_argument("--verificar", action="store_true"); dj.add_argument("--tope", type=int, default=0, help="con --verificar sobre una carpeta: muestra al azar de N dibujos (semilla fija)")

    a = ap.parse_args(argv)
    if a.cmd == "render-escenas":
        from . import escenas
        return escenas.main(a)
    if a.cmd == "dibujo":
        from .dibujo import cli as DC
        return DC.main(a)
    if a.cmd in ("compilar", "render-plano", "vuelta-plano"):
        from .compilar import cli as KC
        return KC.main(a)
    if a.cmd == "analizar":
        from .analisis import lote, verificar as V
        if a.verificar:
            return V.informar(V.verificar(a.verificar, a.escenas))
        if not a.entradas or not a.log:
            print("error: analizar necesita carpetas o .xstage y --log (o solo --verificar ARCHIVO)", file=sys.stderr)
            return 2
        try:
            lote.analizar(a.entradas, a.log, a.planos, a.fotogramas, compartible=a.compartible)
        except KeyboardInterrupt:
            return 130
        except lote.CompartibleContaminado as ex:
            print("error: el log compartible no paso la verificacion y no se dejo el archivo", file=sys.stderr)
            V.informar(ex.args[0], salida=lambda s: print(s, file=sys.stderr))
            return 1
        except FileNotFoundError as ex:
            print(f"error: {ex}", file=sys.stderr)
            return 2
        return 0
    if a.cmd in ("hornear", "hornear-rango"):
        from .bake2 import rango as R2
        if a.cmd == "hornear":
            ruta, res = R2.hornear_a_archivo(a.xstage, a.fotograma, a.salida, nombre=a.nombre or R2.NOMBRE_IR, procedencia=a.procedencia)
            res.pop("lista_avisos", None)
            print(json.dumps({"motor": "v2", "scene_ir": ruta, **res}, ensure_ascii=False))
        else:
            try:
                res = R2.hornear_rango(a.xstage, a.salida, a.desde, a.hasta, a.paso, avance=lambda i, n, f: print(f"fotograma {i}/{n} f={f}", flush=True),
                                       procedencia=a.procedencia, procesos=None if a.procesos == "auto" else int(a.procesos), imagenes=a.imagenes)
            except KeyboardInterrupt:
                return 130
            print(json.dumps(res, ensure_ascii=False), flush=True)
    elif a.cmd == "ver":
        from .bake2.ver import ver
        print(ver(a.xstage, a.fotograma, a.out, a.bg, nodo_salida=a.nodo_salida, ir=a.ir))
    elif a.cmd == "render":
        from .medir import render as MR
        print(MR.renderizar_ir(a.escena, a.out, a.bg))
    elif a.cmd == "medir":
        from .medir import metricas as M
        if a.solo_ref:
            print(json.dumps(M.metrica_grupo(a.solo_ref, a.solo_mio)))
        else:
            M.main(a.ref, a.mio, a.sil, a.json)
    elif a.cmd == "keyframes":
        from .keyframes import keyframes
        print(keyframes(a.xstage, a.desde, a.hasta, a.patron))
    elif a.cmd == "diag-solos":
        from .diag.solos import solos
        solos(a.escena_json, a.carpeta_solo, a.salida, a.pares, a.fotograma)
    elif a.cmd == "lamina":
        from .diag import laminas as L
        if a.tipo == "completa":
            L.completa(a.imagenes[0], a.imagenes[1], a.salida)
        elif a.tipo == "tira":
            print(L.tira(a.salida, a.caja, a.escala, a.imagenes, [int(x) for x in a.diff.split(",")] if a.diff else None))
        else:
            print(json.dumps(L.zonas(a.imagenes[0], a.salida, a.imagenes[1:], _zonas(a.zona)), indent=1))


if __name__ == "__main__":
    sys.exit(main())
