"""Codigos estables para los avisos del horneado de `bake2`.

`bake2` emite cadenas que empiezan por el id de su regla (`C01`, `BL01`, `DF02`...); el plano guarda en `formato.avisos` el recuento por codigo y quien lo
lee filtra por codigo, no por texto. Los avisos del lector empiezan por `lector: `; lo que no encaja cae en `OTRO`."""
import re
from collections import Counter

# avisos que NO salen del horneado: los pone el lector/compilador sobre el plano entero
EXTRA = {
    "PLANO_SIN_MEZCLA": "plano compilado antes del 12-11-2026 (sin cabecera `formato`): `pieza.mezcla` no se guardaba; si la escena tiene un "
                        "GLOW aditivo (p. ej. PLANO) el render pierde el brillo. Recompilar para repararlo",
}
SIGNIFICADO = dict(EXTRA)

_RX = re.compile(r"^([A-Z]{1,3}\d{2}[a-z]?)(?![A-Za-z0-9])|^(lector): ")


def codigo(texto):
    """Codigo de un aviso de `bake2`: el id de la regla con que empieza el texto (`BI01`, `DF02`, `C01`...), `lector` para los del lector, `OTRO` si no empieza por uno."""
    m = _RX.match(texto)
    return (m.group(1) or m.group(2)) if m else "OTRO"


def recuento(textos):
    """-> {codigo: n} ordenado por codigo."""
    return dict(sorted(Counter(codigo(t) for t in textos).items()))
