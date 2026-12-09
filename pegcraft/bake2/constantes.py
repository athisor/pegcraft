"""Constantes del horneador v2, cada una con la regla que la respalda.

Ids: C01-C04, Z01-Z02 y CC01 son las reglas medidas en Harmony con escenas sinteticas (entrega del Paso 3a);
A4-02, A8-02, P02 y R* son de `sightread/docs/PROCEDENCIA.md`. Nada de aqui sale de otro codigo del repositorio.
"""

# P02: valores de options/metrics cuando el archivo no los trae (los usa el lector; se repiten aqui solo para el calculo de K).
METRICAS_POR_OMISION = {"aX": 4.0, "aY": 3.0, "nX": 24.0, "nY": 24.0, "nZ": 12.0}

# C01 (resolucion): sin <resolution>, la plantilla de una escena nueva (1920x1080, ajuste vertical).
RESOLUCION_POR_OMISION = (1920, 1080)
FOVFIT_VERTICAL = "VerticalFitFov"     # C01: t = 1/(KX*nX), el fov del archivo se ignora
FOVFIT_HORIZONTAL = "HorizontalFitFov"  # C01: t = H/(2*W)

# C02 a): c_x = 16*aY/aX - 12*nX/nY (campos, eje x): desplazamiento implicito del READ en metricas no estandar.
C02_A = 16.0
C02_B = 12.0

# C02 b): un punto del dibujo (unidades del .tvg, y hacia arriba) mide `fieldChart / 1875` campos-y.
C02_UNIDADES_POR_CAMPO_Y = 1875.0
FIELDCHART_POR_OMISION = 12.0       # C02 b): el <element> de la plantilla declara fieldChart="12"

# C03: recorte de profundidad (campos, no mu). prof_campos = z_camara - z_total.
C03_LEJOS_CAMPOS = 1000.0           # medido: 999 visible, 1000 no (READ); la tarjeta llega a 1000 incluido
C03_CERCA_CAMPOS = 0.0              # medido: READ con prof 0,1 se ve, con 0,01 no queda pixel; <= 0 no se dibuja

# Z01 3: dos elementos cuya Z total (mu) difiere menos que esto estan empatados y decide el puerto (frontera medida 7,33e-6..7,56e-6).
Z01_TOLERANCIA_EMPATE_MU = 7.5e-6

# CC01 4: offsetZ de la tarjeta de color por omision (campos): al fondo.
CC01_OFFSET_Z_POR_OMISION = -12.0
CC01_MODULO = "COLOR_CARD"

# Z02: modos de composite (cadena del XML `compositeMode`) y regla de la Z de salida (`outputZ`).
Z02_PASSTHROUGH = "compositePassthrough"
Z02_BITMAP_POR_OMISION = "compositeBitmap"   # cualquier otra cadena (incluida compositeVector) se lee como bitmap
Z02_LEFTMOST = "LEFTMOST"
Z02_RIGHTMOST = "RIGHTMOST"

# PA02b: de donde sale la cadena de un READ cuyo puerto 0 no viene de un PEG; la entrada de un composite que manda la dicta `outputZ`.
PA02B_FRONTMOST = "FRONTMOST"               # la entrada cuya cadena tiene la mayor Z acumulada
PA02B_BACKMOST = "BACKMOST"                 # la de menor Z acumulada
PA02B_PORTNUMBER = "PORTNUMBER"             # el puerto `outputZInputPort - 1` (el 0 se satura al primero)
PA02B_TOLERANCIA_EMPATE_Z = 1e-6            # campos: dos entradas a menos de esto de Z acumulada empatan (no medido)

# Z02: nodos de salida de la imagen que se renderiza.
TIPOS_SALIDA = ("WRITE", "DISPLAY")

# Paso 3b: nodos de recorte que el apilador aplica (CU01, LS01, V01, AP01); el valor es el metodo de `Apilador` que los resuelve.
TIPOS_RECORTE = {"CUTTER": "cutter", "LAYER_SELECTOR": "layer_selector", "VISIBILITY": "visibility", "AutoPatchModule": "autopatch",
                 "PEG_APPLY3_V2": "peg_apply", "COLOR_OVERRIDE_TVG": "color_override"}

# Paso 5c. BMP03: el nodo Apply-Peg-Transformation (puerto 0 = imagen, puerto 2 = PEG). CO01: el nodo Colour-Override (filtro por id de color).
BMP03_MODULO = "PEG_APPLY3_V2"
BMP03_PUERTO_PEG = 2
CO01_MODULO = "COLOR_OVERRIDE_TVG"
CO01_MODO_SELECCIONADOS = "RenderSelectedColors"         # el unico modo medido con efecto; `RenderAllButSelectedColors` no cambia la imagen

# Paso 5a (LS01b): nodos que emiten SOLO una arte del dibujo (`_selector_arte`); el valor es la arte que dejan pasar.
TIPOS_ARTE = {"COLOR_ART": "colour", "LINE_ART": "line", "OVERLAY": "overlay", "UNDERLAY": "underlay"}

# Paso 3c: nodos de efecto de composicion que el apilador traduce; el valor es el metodo (`_fx_<valor>`) de `Efectos` que los resuelve.
TIPOS_EFECTO = {"BLEND_MODE_MODULE": "blend", "GLOW": "glow", "GAUSSIANBLUR-PLUGIN": "gauss", "MATTE_BLUR": "matte_blur",
                "MATTE_RESIZE": "matte_resize", "BurnIn": "burnin"}

# BM01: valor de `blendMode` en el `.xstage` -> modo de `scene_ir`. `None` = sin equivalente en el contrato (se avisa y se dibuja normal).
# `eDIVIDE_OVER` -> `divide`: igual con alfa 1 (BM01); con alfa parcial no esta medido el modo Dividir (BM02 solo midio normal, multiplicar y pantalla).
BM01_MODOS = {
    "eNORMAL_BLEND": "normal", "eMULTIPLY_OVER": "multiply", "eSCREEN_OVER": "screen", "eDIVIDE_OVER": "divide",
    "eLIGHTEN_OVER": None, "eDARKEN_OVER": None, "eDIFFERENCE_OVER": None, "eSUBTRACT_OVER": None, "eLINEARLIGHT_OVER": None,
    "eVIVIDLIGHT_OVER": None, "eHARDLIGHT_OVER": None, "eSOFTLIGHT_OVER": None, "eEXCLUSION_OVER": None, "eCOLOR_OVER": None,
    "eSATURATION_OVER": None, "eLUNINOSITY_OVER": None,
}

# BM05: nombres de `blendMode` de un BLEND_MODE_MODULE sin atributo `version` o de version 1 (los de las escenas reales). Con `version = 2` el nombre
# valido es el de `BM01_MODOS` (`eMULTIPLY_OVER`): `eMULTIPLY` con `version = 2` da normal.
BM05_V1_MODOS = {"eNORMAL_BLEND": "normal", "eMULTIPLY": "multiply", "eSCREEN": "screen"}

# Nodos que cruzan la IMAGEN (entre un READ y el composite) sin que bake2 aplique su efecto, por etapa del plan; se avisa en vez de ignorar en silencio.
# DF01, DF02 y DC01 (pasos 4a y 4b) se aplican en la cadena PEG -> deformadores -> READ (`deformadores.py`), no aqui: un deformador en el camino de la
# imagen no tiene regla. MZ01 (BezierMesh) es parcial: sin ley de superficie.
FUERA_DE_ALCANCE = {
    "CurveModule": "4b (DF02 vale en la cadena del READ, no en el camino de la imagen)", "DeformationCompositeModule": "4b (DC01 vale en la cadena del READ)",
    "KinematicOutputModule": "4b (DC01 vale en la cadena del READ)", "TransformationSwitch": "5d (DC02 vale en la cadena del READ)", "BezierMesh": "4b (MZ01 parcial)",
}

# Paso 5.3: los tipos de nodo que bake2 modela (los consume `analisis`: un tipo que no esta aqui es `nodo_tipo_no_soportado`). Se CONSTRUYE desde las tablas de arriba
# y de los modulos que cada una nombra; `tests/test_analisis_v2.py` comprueba que ningun tipo que bake2 consulte falta y que ninguno sobra.
TIPOS_DIBUJO = frozenset({"READ", CC01_MODULO})                                                   # hoja: READ (Z01-Z02, C01-C02) y tarjeta de color (CC01)
TIPOS_TRANSFORMACION = frozenset({"PEG", "StaticConstraint"})                                      # cadena de PEG de la imagen y de la camara (C01, R5)
TIPOS_ESTRUCTURA = frozenset({"COMPOSITE", "GROUP", "CAMERA", "MULTIPORT_IN", "MULTIPORT_OUT"})   # composites (Z02), grupos (el lector los atraviesa), camara (C01-C04)
TIPOS_DEFORMADOR = frozenset(FUERA_DE_ALCANCE) | {"OffsetModule"}                                  # DF01, DF02, DC01, DC02 (en la cadena del READ) y MZ01 (parcial)
TIPOS_MODELADOS = frozenset(TIPOS_DIBUJO | TIPOS_TRANSFORMACION | TIPOS_ESTRUCTURA | TIPOS_DEFORMADOR | set(TIPOS_RECORTE) | set(TIPOS_ARTE) | set(TIPOS_EFECTO) | set(TIPOS_SALIDA))
