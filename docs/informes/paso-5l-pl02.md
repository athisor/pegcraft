# Informe del Paso 5l: PL02, el id de color `0x…03` se resuelve por paleta

Fecha: 01-12-2026. Rama: `lector-pl02` (base `lector` `164f8c7`). Sala B. Solo se leyeron la entrega de Sala A (`LEEME`, `regla_PL02`, `casos_PL02.json`), la regla GR08 como contexto y este repositorio. Fuente de la regla: **Harmony 24.0.2 `-batch`, escenas sintéticas**.

## Qué era el negro fijo y por qué estaba

El negro fijo vivía en el lector (`sightread/tvg/svg.py`, `_color`): `if cid == ID_DEFECTO: return "#000000", 1.0`, antes de mirar la paleta. Lo justificaba el comentario `TVG-v1 §4`: el id `0x…03` es el «id por omisión» del formato («Vectorized Line»), el color de lápiz que se pinta negro opaco **sin estar en la paleta**. Esa observación vale para un dibujo cuya paleta no trae el id 3: es el lápiz por omisión.

El error estaba en generalizarla. La condición era «el id es 3», no «el id 3 no está en ninguna paleta». Un dibujo cuya paleta embebida trae el id 3 con otro color, o una paleta declarada de la escena que lo redefine, quedaba ignorado: el lector devolvía negro antes de consultar nada. Por eso el motor pintaba negro los cuatro casos de la entrega (donde Harmony da turquesa, rojo o azul).

Había un segundo uso, derivado: `bake2/formas.py` (`_Ctx.info`) trata un `#000000` sin centinela como «el id por omisión» cuando hay filtro de `Colour-Override` (CO01). Eso sigue siendo correcto: con el filtro, todos los colores de la paleta se cambian por centinelas (y ninguno es negro), así que un negro puro solo puede venir del id 3 sin paleta. No se tocó.

## Qué cambia

| Pieza | Cambio |
|---|---|
| `sightread` (commit `d0d978c`, rama `pl02`, sin fusionar) | `_color` busca el id en la paleta como cualquier otro; solo si ninguna paleta lo trae (ni la declarada ni la copia del `.tvg`) queda el negro opaco por omisión. Prueba propia `test_id_3_se_resuelve_por_la_paleta_si_la_trae` y fila `PL02` en `PROCEDENCIA.md` |
| `sightread/` de este repo | sincronizado con `d0d978c` (`tools/sincronizar_sightread.py`), en un commit aparte |
| `pegcraft/bake2/formas.py` | `_avisos_pl02`: avisa de lo que la entrega declara sin medir, solo si el dibujo usa el id 3 |
| `pegcraft/bake2/degradados.py` | `Declaradas.del_elemento`: los ids que define una paleta del elemento (para el aviso) |
| `tests/test_bake2_pl02.py`, `tests/datos/pl02/casos_PL02.json` | 15 pruebas: los 4 casos de la entrega con tolerancia 0, el respaldo, los avisos y los límites |
| `docs/informes/paso-7-auditoria.md` | fila de PL02 |

La prioridad es la de GR08 y PL01 y no se reescribió: `paletas_declaradas` ya daba la primera paleta de `PALETTE_LIST` y `modelo_con_paleta_declarada` ya metía en el modelo cada id que una declarada define, también si el `.tvg` no lo traía. Lo único que impedía que el id 3 las usara era el atajo de `_color`.

## La regla, como quedó

```
color(id 3) = fila del id 3 en la primera paleta declarada que lo traiga (escena sobre elemento, PL01; dentro del ámbito, la primera)
              si no, el color del id 3 en la paleta embebida del .tvg
              si no, negro opaco (el lápiz por omisión de TVG-v1 §4; sin medir, queda como estaba)
```

## Avisos (lo que la entrega declara sin medir)

| Aviso | Cuándo |
|---|---|
| `PL02: … el id 3 viene de una paleta de elemento: no esta medido` | una paleta declarada del elemento define el id 3 y el dibujo lo usa |
| `PL02: … el id 3 pinta un trazo: no esta medido` | algún lápiz visible usa el id 3 |
| `PL02: … el id 3 con alfa N no esta medido` | el color resuelto del id 3 tiene alfa distinto de 255 |

Los trazos con id 3 **no** conservan el negro fijo: se resuelven por paleta igual que un relleno y se avisa. En los dibujos que traen el id 3 como negro «Vectorized Line» en su paleta (lo habitual) el resultado es el mismo negro; solo cambia cuando una paleta lo redefine, que es lo que Harmony hace con el relleno. Para el trazo no hay medición: por eso el aviso.

## Pruebas

- Los 4 casos de `casos_PL02.json` dan exactamente `rgba_harmony` (tolerancia 0), con o sin filtro CO01 en el camino de color.
- Límites: sin paleta alguna, relleno y trazo con id 3 quedan negro opaco; la última paleta no gana; cambiar la fila del id 3 no mueve a los demás ids; un dibujo que no usa el id 3 no avisa aunque la paleta del elemento lo traiga.

## Mutaciones (salida de `tools/mutar.py`)

| Mutación | Estado | Primera línea de la falla |
|---|---|---|
| `id3-negro-fijo` (el id 3 vuelve a negro antes de mirar la paleta) | ROJO, 13 fallas | `AssertionError: '#000000' != '#00c6cb'` |
| `gana-la-ultima` (`setdefault` → asignación en `paletas_declaradas`) | ROJO, 4 fallas | `AssertionError: '#ff0000' != '#0000ff'` |
| `sin-respaldo-embebido` (el id 3 de la copia del `.tvg` se descarta antes de resolver) | ROJO, 4 fallas | `AssertionError: '#000000' != '#00c6cb'` |

Las tres restauraron el archivo byte a byte (`restaurado=True`).

## Límites que siguen abiertos

- No hay medición con una paleta de **elemento** que traiga el id 3 (se asume GR08; avisa).
- No hay medición del id 3 como **trazo** (avisa).
- No hay medición con alfa distinto de 255 (avisa).
- Si ninguna paleta lo trae, el color embebido coincidió con la fila de la paleta de la escena: no se distingue si Harmony lee el embebido o tiene otro respaldo igual. El negro final (sin paleta ni embebido) no está medido.
