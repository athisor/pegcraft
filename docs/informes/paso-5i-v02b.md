# Informe del Paso 5i: V02b, un grupo apagado que es una cadena pura es transparente

Fecha: 01-12-2026. Rama: `lector-v02b` (base `lector`, commit `fd88aad`). Sala B. Solo se leyeron la entrega de Sala A (`LEEME`, `regla_V02b`, `casos_V02b.json`), la entrega anterior de PA02c, los informes 5e y 5g y este repositorio. Fuente de la regla: **Harmony 24.0.2 `-batch`, escenas sintéticas** (un rectángulo de 463 x 347 px; PEG y nodos creados por scripting). Las pruebas usan topologías abstractas.

## Qué cambia

| Pieza | Cambio |
|---|---|
| `pegcraft/bake2/grupos.py` (nuevo) | `grupo_apagado_de` (el grupo apagado más externo de un nodo) y `analizar` (¿el interior del grupo es una cadena pura?) |
| `pegcraft/bake2/apilado.py` | `_grupo_transparente` y `_transparente`: un nodo dentro de un grupo apagado que es cadena pura se sustituye por lo que llega a la entrada del grupo; las fuentes de matte en uno de esos grupos siguen ausentes, con aviso |
| `pegcraft/bake2/hornear.py` | `_entrada_elegida`: con el composite dentro de un grupo apagado, `RIGHTMOST` se lee como `LEFTMOST` (con aviso); docstring de `_viva` |
| `tests/test_bake2_5i.py`, `tests/datos/v02b/casos_V02b.json` | 13 pruebas nuevas: los 59 casos y las 24 filas con Apply-Peg de la entrega |
| `tests/test_bake2_5g.py`, `tests/datos/pa02c/casos_PA02c.json` | enmienda de PA02c (ver abajo) |
| `tests/test_bake2_5e.py` | `spec_de_topologia` admite un READ sin nada en su puerto 0 (`padre_puerto0` ausente) |
| `docs/informes/paso-5g-pa02c.md`, `paso-7-auditoria.md` | la contradicción de `g_g2off` queda resuelta; fila de V02b |

## La regla, como quedó

```
emite_grupo(G, entradas):
    G encendido           -> sus nodos, como siempre
    G apagado y es_cadena_pura(G)  -> entradas[0]         # transparente; los apagados de dentro no cuentan
    G apagado y no lo es           -> vacio               # V02
es_cadena_pura(G): un cable de entrada y uno de salida; dentro un MULTIPORT_IN, un MULTIPORT_OUT y UN camino entrada -> n1 -> ... -> nk -> salida,
    cada nodo con un cable de entrada y uno de salida; nada mas dentro; los nodos son COMPOSITE, READ o PEG y se enlazan por el puerto 0
PEG dentro de un grupo apagado: siguen transformando (el evaluador solo mira la bandera propia del PEG)
```

En el apilador, el grupo no es un nodo: sus cables se resuelven a través de `MULTIPORT_IN/OUT`. Por eso el cambio vive en `_desde`: al llegar a un nodo de dentro de un grupo apagado con cadena pura, se sigue por las fuentes de la entrada del grupo (un cable de transformación, un PEG, no lleva imagen y se salta). El `camino` y el contexto pasan sin cambio, de modo que el Apply-Peg, los composites de fuera y los recortes ven la imagen de la entrada como si el grupo no existiera. `cadena_efectiva` y la fórmula PA02 no se tocan.

## Enmienda a PA02c

Las cajas de `g_g1off` y `g_g2off` no cambian; cambia lo que significan. Los dos grupos de esa red son cadenas puras:

- `g_g1off` (grupo de `PEG_A -> READ_1 -> COMPOSITE`): apagado, deja pasar la cadena de `PEG_A`; el READ_2 la hereda. Ya lo daba PA02c.
- `g_g2off` (grupo de `READ_2 con entrada -> COMPOSITE`): apagado, lo que sale es la imagen de READ_1 con la cadena A; el Apply la transforma. La caja es la del READ_1, igual a la de la red encendida porque el dibujo es el mismo. El READ_2 no se dibuja.

El enunciado «el apagado de un grupo no se propaga a los nodos de dentro» (entrega PA02c) es falso en general: en un grupo que no es cadena pura el apagado vacía todo lo de dentro. Lo que sigue siendo cierto, y usa `_viva`, es que el apagado del grupo no marca como apagado al READ para la herencia de cadena. Se retiró `DIVERGENTES` de `test_bake2_5g.py` (las 126 filas se comparan ahora todas: 120 con imagen y 6 sin), se reescribieron las descripciones de `g_g1off` y `g_g2off` y se corrigieron los comentarios y el informe 5g.

## Lo declarado sin medir va con aviso `V02b`, sin inventar

| Límite de la entrega (§6) | Qué hace el código | Prueba |
|---|---|---|
| nodos de otro tipo (CUTTER, matte, efectos) en una cadena de forma pura | el grupo se queda como V02 (vacío) + aviso con los tipos | `test_una_cadena_con_un_nodo_sin_medir_avisa_y_emite_vacio` |
| grupo anidado en la cadena | no es de los tipos medidos: igual que el anterior | (cubierto por el mismo mecanismo, sin prueba propia) |
| cadena enlazada por un puerto distinto del 0 | V02 + aviso | `test_una_cadena_por_un_puerto_distinto_del_0_avisa` |
| fuente de matte dentro de un grupo apagado transparente | ausente (como V02) + aviso | (sin prueba propia) |
| `RIGHTMOST` de un composite dentro de un grupo apagado (`h_g2off`, no explicado, un solo caso) | se lee como `LEFTMOST`, que es lo medido, + aviso; `FRONTMOST`, `BACKMOST` y `PORTNUMBER` se respetan + aviso | `test_rightmost_dentro_de_un_grupo_apagado...` |
| un grupo sin nodos dentro, o con un cable de salida que llega a varios consumidores | no es la cadena medida: V02, sin aviso | `test_una_salida_del_grupo_que_llega_a_dos_consumidores...` |

## Pruebas

`tests/test_bake2_5i.py`, 13 pruebas: `TestCasosMedidos` (59 casos de grupos y nodos contra las cajas de Harmony, el control siempre presente, y las 24 filas con Apply-Peg) y `TestRegla` (el mecanismo sobre el grafo y los avisos). Salida cruda del último corrido:

```
V02b: 59 casos (29 sin contenido emitido), error maximo contra la caja de Harmony 0.500 px
V02b con Apply-Peg: 24 filas, error maximo contra la caja de Harmony 1.000 px
Ran 13 tests in 3.051s  OK
PA02c: 120 filas con imagen y 6 sin imagen; error maximo contra la prediccion 0.050 px, contra la caja de Harmony 1.000 px   (test_bake2_5g.py: Ran 14 tests, OK)
```

Un detalle de los datos: «apagado antes de crear el grupo» (`b0_pre`) no hace nada si el nodo es el grupo (todavía no existe), pero sí apaga a un READ que ya existe (`d_inner_pre`); la prueba lo respeta (`apagados_de`).

## Mutaciones en rojo (reemplazo de texto, archivo restaurado y verificado por sha256, `mutar.py`)

| Mutación | Resultado |
|---|---|
| M1 un grupo apagado es siempre transparente | `FAILED (failures=26)` |
| M2 un grupo apagado nunca es transparente | `FAILED (failures=18)` |
| M3 cadena pura sin exigir camino único (`len(sal) < 1`) | **SOBREVIVIÓ**: mutante equivalente; el control de nodos sin visitar y el de cables a la salida ya cubren cada rama que ese control atajaba |
| M4 cadena pura sin exigir que no haya nodos sueltos | `FAILED (failures=7)` |
| M5 varias entradas o salidas del grupo | `FAILED (failures=1)` (sobrevivió la primera vez: el generador numera un puerto por cable y no puede armar un puerto de salida con dos consumidores; se añadió una prueba sobre una escena de relleno) |
| M6 el PEG de dentro se ignora con el grupo apagado (`evaluar.py`) | `FAILED (failures=4)` |
| M7 los apagados de dentro cuentan | `FAILED (failures=1)` |
| M8 tipos sin medir dentro de la cadena se dan por medidos | `FAILED (failures=1)` |
| M9 la cadena se enlaza por cualquier puerto | `FAILED (failures=1)` |
| M10 el `RIGHTMOST` de dentro de un grupo apagado se respeta | `FAILED (failures=2)` |
| M11 `g_g2off` vuelve a V02 (sobre `test_bake2_5g.py`) | `FAILED (failures=7)` |

## Gate

| Comando | Resultado |
|---|---|
| `python -m unittest discover -s tests` (Python con numpy) | `Ran 587 tests in 57.550s`, `OK` |
| `python -I -m unittest discover -s sightread/tests -t .` | `Ran 297 tests in 4.254s`, `OK` |
| `python -I -m unittest discover -s tools/publicar` | `Ran 14 tests in 4.134s`, `OK` |
| `publicar.py --en-seco` (sobre HEAD) | 0 hallazgos |

## Abierto

- Un grupo con una cadena de otros tipos de nodo, un grupo anidado en la cadena y un grupo sin nodos no están medidos (V02b, §6).
- El `RIGHTMOST` de `h_g2off` sigue sin explicación: la regla de este paso lo lee como `LEFTMOST` porque es lo único medido.
