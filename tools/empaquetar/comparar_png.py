"""Compara dos PNG (lo usa prueba_limpia.ps1 con el Python del paquete): bytes, pixeles distintos, IoU del alfa y fraccion de pixeles a +-1/255. Sale con 1 si el IoU es < 0,9999 o menos del 99,9 % de los pixeles cubiertos esta dentro de +-1."""
import hashlib
import sys

import numpy as np
from PIL import Image

a, b = sys.argv[1:3]
iguales_bytes = hashlib.sha256(open(a, "rb").read()).digest() == hashlib.sha256(open(b, "rb").read()).digest()
A = np.asarray(Image.open(a).convert("RGBA")).astype(int)
B = np.asarray(Image.open(b).convert("RGBA")).astype(int)
print("bytes identicos:", iguales_bytes, "| formas", A.shape, B.shape)
if A.shape != B.shape:
    sys.exit(1)
d = np.abs(A - B).max(axis=2)
ma, mb = A[..., 3] > 0, B[..., 3] > 0
iou = (ma & mb).sum() / max(1, (ma | mb).sum())
cub = ma | mb
dentro = float(((d <= 1) & cub).sum() / max(1, cub.sum()))
print("pixeles distintos:", int((d > 0).sum()), "de", d.size, "| max diff", int(d.max()), "| IoU (alfa):", round(float(iou), 6), "| dentro de +-1:", round(dentro, 5))
# Mismo criterio que tests/test_ejemplo_minimo.py::test_hornea_y_dibuja (IoU del alfa y color a +-1/255 en la gran mayoria de los pixeles cubiertos):
# el dorado viene del horneador anterior y bake2 difiere en 1 pixel por 2/255, redondeo de un borde con antialias.
sys.exit(0 if iou >= 0.9999 and dentro >= 0.999 else 1)
