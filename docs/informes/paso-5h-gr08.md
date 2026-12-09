# Paso 5h: GR08, de un id de relleno sin color sólido al degradado de la paleta (Sala B)

Entrada: la entrega de Sala A de GR08 (1-12-2026): `regla_GR08.md` y `casos_GR08.json` (21 casos medidos en Harmony Premium 24.0.2 `-batch`). Rama `lector-gr08`, desde `lector` en `fd88aad`.

## Qué

Un id de relleno que no resuelve a un color sólido es el de un degradado. La regla dice de dónde salen su tipo y sus paradas. En orden:

1. la fila de la paleta del **elemento**;
2. la fila de las paletas de la **escena**, en el orden de `PALETTE_LIST` (la primera gana);
3. un archivo de `palette-library` de la escena que se llame como la paleta que el `.tvg` registra para ese id, **aunque nadie lo declare**;
4. el registro `TCGC` de la paleta embebida del `.tvg` (`TPAL`): tipo (`u32` 1 lineal, 2 radial) y paradas.

La fila gana entera (tipo, paradas, alfa). Una fila `Solid` con ese id da un color sólido. Con tipo y paradas resueltos, el color es el de GR01 a GR05b, sin cambios.

## Cómo

| Dónde | Cambio |
|---|---|
| `sightread/tvg/modelo.py` | El lector decodifica `TCGC` (`_leer_tcgc`): `paleta[id]["degradado"] = {"tipo", "paradas"}` si el cuerpo mide `4 + 12 n`. Un cuerpo de otro largo (los de los dibujos de prueba) no se interpreta. |
| `pegcraft/bake2/degradados.py` | `paletas_declaradas` devuelve una `Declaradas` (un `dict` con las paletas de la escena sin declarar, para la búsqueda por nombre). Para un id con una fila `Gradient` en la escena o en el elemento, gana el elemento (GR08); para el resto sigue ganando la escena (PL01). `modelo_con_paleta_declarada` busca por nombre del `.tvg` lo que ninguna declarada define y deja la fila resuelta en la paleta del modelo. |
| `pegcraft/bake2/degradados.py` | `paradas_de_fila` conserva las posiciones fuera de 0..100 % (GR08, caso GRP09). `scene_ir` pide offsets de 0 a 1, así que el eje del degradado se estira (`Paradas.eje`, que `forma_degradada` pone en `x1`/`x2` o en `r`). El radial no tiene `t` negativo: se recorta en el centro con el color interpolado. |
| `pegcraft/bake2/formas.py` | `_relleno_especial`: la fila sale del horneador, luego de la paleta del modelo, luego del `TCGC`. |
| `tests/test_bake2_gr08.py` | 16 pruebas, datos en `tests/datos/gr08_casos.json` (copia de la entrega). |

La conversión a píxel (marco, media celda, matriz `TGCO`, PEG) es la de GR01 a GR05b: no se tocó.

## Lo que se contradice o queda con aviso

- **PL01 contra GR08.** PL01 (fuente «Obs (sightread)», PLT-v0 §7) dice que la paleta de la escena gana a la del elemento. GR08 midió, con degradados, que gana la del elemento (GRP16 y GRP17, con los dos colores intercambiados). Se aplica GR08 solo a los ids que traen una fila `Gradient` en alguna de las dos paletas; los sólidos siguen con PL01 (`test_pl01_la_de_la_escena_gana_sobre_la_del_elemento` sin cambios). Que Harmony use un orden distinto para sólidos y degradados es una hipótesis que nadie midió: queda **pendiente de que Sala A mida una fila `Solid` repetida en escena y elemento**.
- **`TCGC` distinto de la fila.** Aviso `GR08: ... difiere del TCGC del .tvg: manda la paleta`. Es el caso de GRP03 y GRP05 (la paleta manda, medido), pero la entrega declara que no midió un `.tvg` cuyo `TCGC` sea otro que el de una fila presente en las dos.
- **Degradado sin matriz `TGCO`.** Aviso `GR08: ... no trae matriz TGCO: se usa el marco por omision de GR01`. Antes se usaba el marco sin avisar. La identidad que escribe `tvg_minimo` sigue contando como «sin matriz» y sin aviso (no cambia).
- **Más de 8 paradas.** Sigue el aviso de GR02: se conservan 8 y se descartan las últimas. Harmony se cae o pinta una sola parada con 9 o más; no se emite más de 8.
- **Archivo sin declarar.** Solo se busca en la `palette-library` de la **escena** y con el nombre exacto de la paleta registrada (sin distinguir mayúsculas). La entrega no probó el del elemento, ni dos candidatos a la vez, ni la prioridad contra las declaradas (aquí: las declaradas mandan, como en el pseudocódigo).
- **Fuente de la regla en el cuadro de procedencia.** La medición usó un `.tvg` de un dibujo existente (la firma impide fabricar uno) con paletas y escena escritas a mano. Se anotó «Harmony (escena sintética)» en `paso-7-auditoria.md` con esa salvedad, porque `test_procedencia_bake2.py` solo admite «render» para GR05b (abierta, decisión D9). Si se prefiere declararla «Harmony (render) sobre dibujos existentes», hay que ampliar ese candado: es una decisión del orquestador.

## Números (salidas crudas de esta sesión)

Casos de la entrega, con el color de cada muestra calculado aparte del horneador (marco inverso, `t`, interpolación por canal sin premultiplicar, *pad*):

```text
python -m unittest discover -s tests -p "test_bake2_gr08.py"
GR08: error maximo 0.582 niveles en 21 casos
Ran 16 tests in 0.2s  OK
```

Tolerancia de la entrega: 1 nivel. La entrega mide 0,71 niveles de la regla contra Harmony; aquí, 0,582 contra los mismos valores.

Gate:

```text
python -m unittest discover -s tests                                       Ran 590 tests in 54.405s  OK
python -I -m unittest discover -s sightread/tests -t .                    Ran 297 tests in 4.465s   OK
python -I -m unittest discover -s tools/publicar                          Ran 14 tests in 3.580s    OK
```

No se tocó ningún crate: no se corrió `cargo test`.

## Mutaciones (todas en rojo; archivo restaurado y verificado por sha256, `tools/mutar.py`)

| Mutación | Resultado |
|---|---|
| MB1 `PALETTE_LIST` leída en orden alfabético (los archivos se nombran al revés del orden de la lista) | FAILED (failures=1): GRP14 y GRP15 |
| MB2 entre paletas gana la última | FAILED (failures=1): GRP14 y GRP15 |
| MB3 la escena antes que el elemento | FAILED (failures=2) |
| MB4 se ignora el `TCGC` del `.tvg` | FAILED (errors=6) |
| MB5 las posiciones se recortan a [0, 1] | FAILED (failures=2): GRP09 |
| MB6 una fila `Solid` se trata como degradado | FAILED (failures=2): GRP13 |
| MB7 las paradas no se ordenan | FAILED (failures=1): GRP08 |
| MB8 el archivo sin declarar no se busca por el nombre del `.tvg` | FAILED (failures=3) |
| MB9 el `TCGC` siempre es lineal | FAILED (failures=1) |
| MB10 no sale el aviso de `TCGC` distinto | FAILED (failures=1) |
| MB11 no sale el aviso de falta de `TGCO` | FAILED (failures=1) |
| MB12 el radial no se recorta en el centro | FAILED (failures=1) |

## Qué llevar al sightread original

Solo `sightread/tvg/modelo.py` (la función `_leer_tcgc`, la línea que la llama y la inicialización `grad = None` en `leer_paleta`). Es aditivo: la entrada de la paleta gana la clave `"degradado"` solo cuando el `TCGC` se puede leer. Sin prueba propia en sightread (se prueba aquí, con los casos de Harmony); si se quiere, una prueba de `leer_paleta` con un `TCGC` de `4 + 12 n` bytes iría en `sightread/tests/test_tvg.py`. `PROCEDENCIA.md` de sightread no se cambió: CENSO-13 ya describe el subtipo (0, 1 y ahora 2 = radial, visto en el corpus de la entrega).
