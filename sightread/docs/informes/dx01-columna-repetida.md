# DX01: columnas de dibujo con el mismo nombre

## Qué se implementó

Cuando varias columnas de dibujo (`<column type="0">`) comparten el mismo `name`, el lector usa **la primera del archivo** y descarta las demás; antes ganaba la última.
La regla vale para todos los READ que citan el nombre, no se mezclan exposiciones y el id del elemento no importa.

Sitios cambiados (los dos únicos que indexan columnas por nombre):

| Sitio | Archivo | Cambio |
|---|---|---|
| Mapping de columnas (`escena.columnas`, evaluación de dibujo, `dibujo_de`, el evaluador) | `lector/columnas/__init__.py`, `Columnas.__init__` | una columna de dibujo cuyo nombre ya tenía otra de dibujo se descarta y deja el aviso «gana la primera, DX01» |
| Índice sin construir (`elemento_de_columna`, `n_columnas_de_dibujo`) | `lector/escena.py`, `_indice_columnas` | misma regla, para que el elemento y el conteo coincidan con la columna evaluada |

No se tocó nada más. Los nombres repetidos de otros tipos (Bézier, trayectoria) o mezclados con un tipo 0 siguen con «gana la última» (la regla medida solo habla de columnas de dibujo).
El sustituto `_ColumnasLocal` usa el mismo `_indice_columnas`, así que queda cubierto.

## Procedencia

Fila `DX01` en `docs/PROCEDENCIA.md` (sección «Columnas»). Fuente: medición en Harmony sobre escena sintética, Sala A (entrega `regla_DX01.md` y `casos_DX01.json`, casos T5, T5r, T6, T7).
Fixture propio: `tests/fixtures/lector/dx01/dx01_columna_repetida.{json,xstage}` (generado por `sintetico/generador.py`, regenera byte a byte; 22,6 KB, sin `metas`, sin firma, nombres inventados).
La escena de la entrega no se copió.

## Números

| Número | Comando | Salida cruda |
|---|---|---|
| pruebas nuevas en rojo antes de implementar | `python -I -m unittest discover -s tests/lector -t .. -p "test_dx01.py"` | `Ran 10 tests in 0.016s` / `FAILED (failures=37)` (32 en `test_dibujo_por_read_y_cuadro`, 5 más) |
| pruebas nuevas en verde | mismo comando | `Ran 10 tests in 0.004s` / `OK` |
| suite completa | `python -I -m unittest discover -s . -t .. -p "test_*.py"` (carpeta llamada `sightread`) | `Ran 358 tests in 7.455s` / `OK` (348 previas + 10 nuevas) |
| auditoría de procedencia | `python -I -m unittest discover -s . -t .. -p "test_procedencia_cubre_citas.py"` | `Ran 3 tests in 0.018s` / `OK` |

## Mutaciones

| Mutación | Resultado |
|---|---|
| `Columnas.__init__` vuelve a «gana la última» (`if False and previa...`) | `FAILED`: 3 fallos de columnas (`test_gana_la_primera_columna_de_dibujo`, `test_las_demas_se_ignoran_sin_mezclar_exposiciones`, `test_aviso_de_nombre_repetido`) y 32 de `test_dibujo_por_read_y_cuadro` |
| `_indice_columnas` vuelve a «gana la última» (`if False and previa...`) | `FAILED`: `test_elemento_de_columna_es_el_de_la_primera` y `test_indice_y_mapping_coinciden` |

Las mutaciones se aplicaron a una copia fuera del repositorio, y el repositorio quedó sin ellas.

## Límites

- Solo se midió la selección del dibujo, no su forma (el render no se compara).
- No se midió si mayúsculas o espacios iguala nombres: se comparan los nombres idénticos.
- El identificador `DX01` no entra en la expresión de `tests/test_procedencia_cubre_citas.py` (como `TX01`-`TX04`): su fila existe, pero esa prueba no audita su cita. No se cambió esa prueba.
- Las pruebas de subproceso (`test_diag`, `test_referencia`) solo pasan si la carpeta del repositorio se llama `sightread` (README); en un worktree con otro nombre fallan por eso, con o sin este cambio.
- La validación en una escena real de la entrega (quitar repetidas y comparar render) no se repitió aquí.
