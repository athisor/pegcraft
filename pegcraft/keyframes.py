"""Fotogramas clave de una escena: aquellos donde cambia el conjunto de dibujos expuestos de los READ (ex scripts/explorar.py,
que tenia el rango 1..115 y la escena PLANO fijos). Solo lectura (sightread.lector: Evaluador.nodos)."""


def keyframes(xstage, desde=1, hasta=None, patron=None):
    """-> [(fotograma, n_dibujos_expuestos)] en cada cambio. hasta=None: ultimo fotograma de la escena (scene@nbframes).
    Lee con `Evaluador(escena, modo="harmony")` y cuenta como expuesto el READ con dibujo que no esta apagado."""
    import re
    from sightread.lector import Evaluador, abrir
    esc = abrir(str(xstage))
    ev = Evaluador(esc, modo="harmony")
    n_total = esc.n_fotogramas

    def expuestos(f):
        return [n for n in ev.nodos(f, tipos=("READ",), solo_con_dibujo=True) if not n["apagado"]]
    if hasta is None:
        hasta = int(n_total or 0) or desde
    rx = re.compile(patron, re.I) if patron else None
    prev, cambios = None, []
    for f in range(desde, hasta + 1):
        d = {n["ruta"]: n["dibujo"] for n in expuestos(f) if rx is None or rx.search(n["ruta"])}
        if d != prev:
            cambios.append((f, len(d))); prev = d
    return cambios
