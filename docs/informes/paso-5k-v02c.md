# Informe del Paso 5k: V02c, un grupo apagado es transparente solo si su interfaz es de un puerto de imagen

Fecha: 01-12-2026. Rama: `lector-v02c` (base `lector` `7447ad8` con V02b reaplicado, `1f5c051`). Sala B. Solo se leyeron la entrega de Sala A (`LEEME`, `regla_V02c`, `casos_V02c.json`), la de V02b como contexto y este repositorio. Fuente de la regla: **Harmony 24.0.2 `-batch`, escenas sintéticas y una topología real abstracta**. Las pruebas usan topologías abstractas.

## Por qué

V02b daba por transparente un grupo apagado cuyo interior es una cadena pura. En una escena real, un grupo así emitía vacío en Harmony: su `Multi-Port-In` declaraba dos puertos. V02c agrega la condición de interfaz a `es_cadena_pura`; V02 y V02b siguen valiendo.

## Qué cambia

| Pieza | Cambio |
|---|---|
| `sightread` (commit `15bef8d` en la rama `multiport`, sin fusionar) | `Escena.puertos_declarados(ruta)`: `[(idx, tipo)]` de un `MULTIPORT_IN`/`MULTIPORT_OUT`, en orden de archivo, con o sin cable. Campo aditivo; fila `P53` en `PROCEDENCIA.md`; 4 pruebas sintéticas propias |
| `sightread/` de este repo | sincronizado con `15bef8d` (`tools/sincronizar_sightread.py`), en un commit aparte |
| `pegcraft/bake2/grupos.py` | `analizar` aplica V02c después de la cadena pura; `_tipo_de_senal` da `IMAGE` o `PEG` según el origen del cable de entrada |
| `tests/test_bake2_5e.py` | `spec_de_topologia` declara un puerto por cable que cruza el grupo, `PEG` si el nodo interior es un PEG e `IMAGE` si no (antes el generador ponía un `PEG` por omisión) |
| `tests/test_bake2_5i.py` | el grafo falso de `grupos.analizar` trae nodos de origen y puertos declarados |
| `tests/test_bake2_5k.py`, `tests/datos/v02c/casos_V02c.json` | 11 pruebas nuevas: los 15 casos de la entrega y los límites |
| `docs/informes/paso-7-auditoria.md`, `apilado.py` | fila y línea de V02c |

## La regla, como quedó

```
es_cadena_pura(G):   # V02b (interior) y además V02c (interfaz)
    entrada y salida del grupo: un cable cada una; interior = un único camino MPI -> n1 -> ... -> nk -> MPO de COMPOSITE, READ o PEG por el puerto 0
    puertos_declarados(MPI) == 1 y puertos_declarados(MPO) == 1       # se cuentan los <port>, tengan cable o no
    tipo(puerto de entrada) == tipo de la señal que lo alimenta        # IMAGE: READ, COMPOSITE, grupo de imagen; PEG: un PEG
    tipo(puerto de salida)  == tipo(puerto de entrada)
si algo falla: el grupo apagado emite vacío (V02), sin aviso (es lo medido)
```

El tipo de la señal sale del nodo que alimenta el cable: `READ` y `COMPOSITE` son imagen; `PEG` es PEG; un grupo lo dice por el puerto declarado de su `MULTIPORT_OUT`; el `MULTIPORT_IN` de un grupo que contiene al grupo, por el suyo.

## Lo declarado sin medir va con aviso `V02c`, sin inventar

| Límite de la entrega (§5) | Qué hace el código | Prueba |
|---|---|---|
| un nodo de origen que no es READ, COMPOSITE, PEG ni grupo (cutter, efecto...): no se sabe si el tipo coincide | V02 + aviso | `test_una_senal_de_un_nodo_no_medido_avisa` |
| un `Multi-Port` sin puertos declarados | V02 + aviso | `test_sin_puertos_declarados_se_deja_como_v02_y_avisa` |
| el único puerto declarado tiene un `idx` distinto del puerto al que va el cable (el orden de los puertos no se midió) | V02 + aviso | `test_un_cable_en_un_puerto_distinto_del_declarado_avisa` |
| grupos anidados y nodos de cutter, matte o efectos dentro | siguen con el aviso de V02b | (sin prueba nueva) |

La causa de «más de un puerto» y la de «tipo distinto» no se separaron en la medición (cada una sola vacía el grupo); el código las trata por separado, igual que la entrega.

## Casos y números

Los 8 casos de escala S se hornean sobre la red de `s_g2off` (V02b) con la interfaz del caso y se comparan con las cajas medidas; los 5 de escala R con B apagado se comprueban sobre el mismo grafo (transparente si y solo si B emite imagen). Los 2 de escala R con B encendido no pasan por la regla (se cubren con V02 y PA02c). Los 3 que separan (`R_e3_un_puerto_IMAGE_TRANSPARENTE`, `S_t1_puerto_de_entrada_extra_IMAGE`, `S_t2_puerto_de_entrada_PEG_con_cable_de_imagen`) son los que separan la regla: `S_t1` y `S_t2` serían transparentes con V02b (cadena pura) y con V02c emiten vacío; `R_e3` es el positivo que la distingue de `R_e1` y `R_e2` (misma red, otra interfaz).

Los casos de V02b (59 de grupos y nodos, 24 filas con Apply-Peg) y PA02, PA02b y PA02c siguen verdes sin cambiar sus cajas: lo que cambió es la escena de prueba, que ahora declara los puertos como los declara Harmony (un puerto del tipo de lo que cruza el grupo) en vez del `PEG` por omisión del generador. Con ese `PEG` por omisión, V02c habría vaciado todos los grupos de imagen de V02b.

```
V02c: 8 casos de escala S, error maximo contra la caja de Harmony 0.500 px
test_bake2_5k.py: Ran 11 tests in 0.224s  OK
V02b: 59 casos (29 sin contenido emitido), error maximo contra la caja de Harmony 0.500 px
V02b con Apply-Peg: 24 filas, error maximo contra la caja de Harmony 1.000 px
PA02b: 163 cajas contra Harmony, diferencia maxima en un borde 1.000 px
PA02c: 120 filas con imagen y 6 sin imagen; error maximo contra la prediccion 0.050 px, contra la caja de Harmony 1.000 px
```

## Mutaciones (`tools/mutar.py`, texto reemplazado en `pegcraft/bake2/grupos.py`; cada archivo se restauró con el mismo sha256)

```
M1_solo_cableados           ROJO  AssertionError: Tuples differ: (0, None) != (None, None) | Ran 11 tests | FAILED (failures=8, errors=1)  restaurado=True
M2_ignorar_tipo_de_entrada  ROJO  AssertionError: Tuples differ: (0, None) != (None, None) | Ran 11 tests | FAILED (failures=6)            restaurado=True
M3_un_puerto_solo_en_la_entrada  ROJO  AssertionError: Tuples differ: (0, None) != (None, None) | Ran 11 tests | FAILED (failures=3)       restaurado=True
```

M1 cuenta solo los puertos con cable; M2 ignora el tipo del puerto de entrada; M3 exige un puerto solo en la entrada.

## Gate

```
python -m unittest discover -s tests                      Ran 615 tests in 54.370s  OK
python -I -m unittest discover -s sightread/tests -t .    Ran 311 tests in 4.770s   OK
python -m unittest discover -s tools/publicar             Ran 14 tests in 3.415s    OK
```
