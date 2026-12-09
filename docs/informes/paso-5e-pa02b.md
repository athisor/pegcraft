# Informe del Paso 5e: PA02b, de dónde sale la cadena A del Apply-Peg-Transformation

Fecha: 30-11-2026. Rama: `lector-pa02b` (base `lector`, commit `e0685df`). Sala B. Solo se leyeron el plan (§3), la entrega de Sala A (`LEEME`, `regla_PA02b`, `casos_PA02b.json`, `medicion_PA02b.json`) y este repositorio (`pegcraft/bake2/`, `sightread/`, `tests/`, `docs/`). No se abrió ni importó `pegcraft/bake/` ni `pegcraft/deformador/`, y no se tocó `sightread/`. Fuente de la regla: **Harmony 24.0.2 `-batch`, escenas sintéticas** (un rectángulo de 463 x 347 px; PEG y nodos creados por scripting). Ningún nombre de producción entra al repositorio: las pruebas usan topologías y parámetros inventados.

## Qué cambia

| Pieza | Cambio |
|---|---|
| `pegcraft/bake2/hornear.py` | `_Contexto.pegs_arriba`: un READ sin PEG aguas arriba por el puerto 0 llama a `heredada`. Nuevos: `heredada`, `_cadena_de_salida`, `_entrada_elegida`, `_z_de_cadena` |
| `pegcraft/bake2/constantes.py` | `PA02B_FRONTMOST`, `PA02B_BACKMOST`, `PA02B_PORTNUMBER`, `PA02B_TOLERANCIA_EMPATE_Z` |
| `pegcraft/bake2/apilado.py` | solo el docstring (el apilador no cambia) |
| `tests/test_bake2_5e.py`, `tests/datos/pa02b/casos_PA02b.json` | 12 pruebas nuevas; los 31 casos de la entrega, sin nombres ni rutas (comprobado con grep) |
| `docs/informes/paso-5d-residuos.md` | procedencia de PA02 y puntero a este informe |

`PA02` (la ley `M = Persp(zA + zB) · (T_B R_B S_B) · (T_A R_A S_A)`) no cambió: sus 19 casos siguen en verde (`test_bake2_5d.py`: 23 pruebas, ver Números). PA02b dice **de dónde sale `A`**.

## La regla, como quedó

Un READ cuyo puerto 0 no viene de un PEG hereda la cadena de lo que lo alimenta. Solo hereda la cadena (matriz y Z): el READ dibuja su propio dibujo.

```
cadena_de_salida(n):  PEG -> su cadena | READ -> su PEG, o la de lo que lo alimenta | COMPOSITE -> cadena_de_salida(entrada_elegida)
                      cualquier otro nodo (transparente) -> cadena_de_salida(lo que lo alimenta por el puerto 0)
entrada_elegida(COMPOSITE) por `outputZ`:
   LEFTMOST (omisión) puerto conectado más alto | RIGHTMOST el más bajo
   FRONTMOST / BACKMOST la entrada con la mayor / menor Z acumulada de su cadena
   PORTNUMBER con `outputZInputPort = k`: el puerto k - 1 (k = 0 se comporta como 1)
```

Decisiones de implementación:

- **Solo READ.** `pegs_arriba` hereda únicamente para nodos READ. Otros consumidores de `pegs_arriba` (por ejemplo el BurnIn, BI03/BI04) siguen cortando la cadena en el READ o el composite: ahí la regla medida es otra y no se tocó.
- **Los grupos no cuentan.** Se usa `Escena.fuente`, que ya resuelve los cables a través de `MULTIPORT_IN/OUT`; no hay código propio de fronteras de grupo.
- **El modo del composite no cuenta** (bitmap o passthrough): la regla no lo mira.
- **La entrada elegida gana aunque su cadena sea la identidad** (caso `m5`): no se «busca la primera con PEG».
- **Varios READ directo a un composite que va al Apply** (`m3`, `m4`): sin cambio de código; `_mapear` ya aplica el Apply a cada hoja y cada READ conserva su cadena. Pasa con la caja = unión de las dos.
- **Fuera de lo medido, con aviso `PA02b` y valor por omisión:** empate de Z en `FRONTMOST`/`BACKMOST` (se toma el puerto mayor), `PORTNUMBER` fuera de rango (se toma el puerto mayor), `outputZ` desconocido (se lee como `LEFTMOST`), ciclo (se corta y devuelve identidad). Composite apagado, puertos sin conectar en medio y PEG B animado: no medidos, sin cambio.
- **Sin cambiar:** el aviso `BMP03 … varios READ por el puerto 0` (`apilado._peg_apply`, probado en `test_bake2_5c.py`) sigue saliendo en `m3`/`m4` aunque el resultado coincide con Harmony. Queda como seguimiento: ya no es «no medido» para el caso de composite directo.
- **Pendiente relacionado (no tocado):** `apilado._composite` lee `outputZ` solo como `LEFTMOST`/`RIGHTMOST` para la Z de la capa (Z02); `FRONTMOST`/`BACKMOST`/`PORTNUMBER` allí siguen avisando «sin medir». PA02b mide la cadena que hereda un READ, no la Z con la que se apila la capa.

## Pruebas

`tests/test_bake2_5e.py` genera, para cada fila de `casos_PA02b.json`, una escena sintética con el generador de `sightread/sintetico` (nodos, enlaces, y grupos con `MULTIPORT_IN/OUT` y un puerto por cada cable que los cruza), la hornea y mapea el rectángulo de referencia con `T_caso · T_ref⁻¹` (igual que `TestPa02`).

| Prueba | Qué comprueba |
|---|---|
| `test_hay_181_filas_de_31_topologias` | los datos son los de la entrega; ninguna fila con giro |
| `test_cada_fila_con_prediccion_da_el_mismo_centro_y_ancho` | 163 filas con `pred_centro` y `pred_ancho`: error de caja ≤ 1,5 px |
| `test_la_caja_medida_en_harmony_tambien_coincide` | las mismas 163 contra la caja entera que midió Harmony: cada borde ≤ 1,5 px |
| `test_composite_con_varios_read_directo_al_apply_cada_uno_conserva_su_cadena` | `m3` y `m4` (12 filas): la caja es la unión predicha |
| `test_un_read_con_columna_sin_exposicion_no_dibuja_nada` | `t6m` (6 filas): sin exposición propia no sale imagen |
| `TestCadenaHeredada` (6 pruebas) | el mecanismo: READ → READ, composites, grupos, `outputZ` (cinco valores), `PORTNUMBER` 0 a 3, identidad elegida, solo READ, ciclo |

Los 31 casos y las 181 filas de la entrega pasan: 163 + 12 + 6 = 181.

## Mutaciones en rojo (reemplazo de texto, prueba `test_bake2_5e.py`, archivo restaurado y verificado por sha256, `mutar.py`)

| Mutación | Resultado |
|---|---|
| M1 no heredar nunca (READ → READ, composite, grupos) | `FAILED (failures=224)` |
| M2 no atravesar la frontera de grupo (cables literales) | `FAILED (failures=27)` |
| M3 ignorar `OUTPUT_Z` (siempre `LEFTMOST`) | `FAILED (failures=65)` |
| M4 usar siempre el puerto 0 del composite | `FAILED (failures=59)` |
| M5 `RIGHTMOST` toma el puerto mayor | `FAILED (failures=13)` |
| M6 `FRONTMOST` toma la menor Z | `FAILED (failures=26)` |
| M7 `PORTNUMBER` cuenta desde 0 | `FAILED (failures=26)` |
| M8 el READ dibuja el dibujo de arriba | `FAILED (failures=6)` |
| M9 un composite con varios READ solo conserva la cadena del primero | `FAILED (failures=12)` |
| M10 la cadena heredada ignora su Z | `FAILED (failures=13)` |

Las diez dieron rojo y los archivos quedaron restaurados (`restaurado=True`). Antes de escribir el código, las pruebas nuevas contra el horneador de `e0685df` dan `FAILED (failures=218, errors=17)` (los errores son `heredada` inexistente).

## Números

Todos salen de las salidas crudas de abajo; el render es el `pegcraft-render` ya compilado del repositorio `lector` (`PEGCRAFT_EXE`), sin recompilar nada (no se tocó Rust).

| Número | Comando | Salida cruda |
|---|---|---|
| 12 pruebas PA02b, error máximo 0,050 px contra la predicción | `python -m unittest discover -s tests -p "test_bake2_5e.py"` | `PA02b: 163 filas con prediccion, error maximo 0.050 px` · `Ran 12 tests` · `OK` |
| diferencia máxima 1,000 px por borde contra Harmony | el mismo | `PA02b: 163 cajas contra Harmony, diferencia maxima en un borde 1.000 px` |
| las 23 pruebas de 5d (PA02, BI06, DC02) siguen verdes | `python -m unittest discover -s tests -p "test_bake2_5d.py"` | `Ran 23 tests` · `OK` |
| suite de pegcraft | `python -m unittest discover -s tests` | `Ran 661 tests` · `OK (skipped=6)` |
| `tools/publicar` | `python -m unittest discover -s tools/publicar -p "test_publicar.py"` | `Ran 14 tests` · `OK` |
