# Informe del Paso 3b: mattes, CUTTER, AutoPatch, LAYER_SELECTOR y VISIBILITY en `bake2`

Fecha: 30-11-2026. Rama: `lector-bake2-3b` (base `lector`, commit `5a62707`). Sala B: solo se leyeron el plan, la entrega de Sala A del paso 3b (`regla_*.md`, `medicion_*.json`, specs, `png/`) y este repositorio (`pegcraft/bake2/`,
`sightread/`, `crates/pegcraft-scene-ir`). No se abrió ni importó `pegcraft/bake/`, `pegcraft/deformador/` ni `pegcraft/planofmt/`.

## Arquitectura

El apilador del 3a (`Apilador`, un recorrido desde la salida hacia los READ) pasa a resolver también los recortes. Cada capa (`Entrada`) lleva ahora una lista `mattes = [(modo, fuente)]` y el emisor la convierte en `mattes` de `scene_ir`
(`docs/formato/scene-ir.md` §8). No hizo falta cambiar el contrato: todo lo medido se expresa con `mattes`, `group` y `shape`.

| Módulo | Cambio |
|---|---|
| `bake2/apilado.py` | `Entrada.mattes` y `Entrada.artes`; `Ctx` (filtros de arte que bajan por el grafo); métodos `_imagen`, `_mattes`, `_cutter`, `_layer_selector`, `_visibility`, `_autopatch`; `_pasa` y `_apagado` (nodos apagados) |
| `bake2/artes.py` (nuevo) | lectura de atributos por nombre de scripting, banderas de arte del READ y del LS, intersección de filtros |
| `bake2/formas.py` | `cargar_por_arte`: las formas del `.tvg` agrupadas por arte (`underlay`, `colour`, `line`, `overlay`) |
| `bake2/hornear.py` | `hoja_read(ruta, artes)` calcula las artes que se dibujan; `emitir` escribe `mattes`; `mattes_ir` |
| `bake2/constantes.py` | `TIPOS_RECORTE` (CUTTER, LAYER_SELECTOR, VISIBILITY, AutoPatchModule) y fuera de `FUERA_DE_ALCANCE` lo que ya se aplica |

## Reglas → código

| Id | Qué dice | Dónde |
|---|---|---|
| M01 | puerto 1 de READ / COLOR_CARD: `inside` (`m`); `INVERT_MATTE_PORT` → `outside` (`1-m`); el puerto 0 (padre) no recorta; solo cuenta el alfa de la fuente | `Apilador._imagen` (lee `INVERT_MATTE_PORT`), `Apilador._mattes`; `hornear._Contexto.mattes_ir` |
| M02 | la fuente es un nodo completo con su cadena, su Z y sus propios mattes; INVERT recursivo | `Apilador._mattes` evalúa la fuente con `_desde` (misma ruta que una imagen) y deja una lista de `Entrada` con sus propios `mattes`; `_Contexto.emitir` es recursivo |
| M02 (padre) | imagen y matte comparten padre: el matte se evalúa en el espacio del padre de la imagen | todas las capas ya llevan su transformación a px del lienzo y los grupos de composite no transforman, así que la fuente (con su matriz mundial) y la imagen comparten el mismo espacio; ver «Decisiones» 2 |
| M03 | ausente (apagada, VISIBILITY soft-off en su ruta, sin conectar) = no se emite la entrada; vacío (arte filtrado, fuera de profundidad, AutoPatch sin color) = grupo sin hijos | `Apilador._mattes` (`apagado_efectivo`, `_Ausente`); `_Contexto.mattes_ir` (grupo sin hijos) |
| M04 | `APPLY_MATTE_TO_COLOR` no cambia el render | no se lee (ignorado a propósito); prueba `TestM04` |
| CU01 | CUTTER: puerto 0 imagen, 1 matte; por omisión `outside`, `INVERTED = Y` `inside`; apagado pasa; sin matte: intacta; solo matte: vacía | `Apilador._cutter` |
| CU02 | la Z (y el camino de puertos) de la salida son los de la imagen | `_cutter` agrega los mattes a la `Entrada` de la imagen sin tocar `z` ni `camino` |
| AP01 | AutoPatchModule: sin arte de color emite vacío; apagado pasa | `Apilador._autopatch` (usa `Entrada.artes`) |
| LS01 | LAYER_SELECTOR y banderas del READ solo restan artes; la tarjeta pasa intacta; apagado pasa | `Apilador._layer_selector`, `hornear.hoja_read` (`artes`), `artes.artes_habilitadas` |
| LS02 | `APPLY_TO_MATTE_PORTS = Y` propaga el filtro a las fuentes de matte aguas arriba; un LS en la ruta del matte siempre filtra | `Ctx.artes_m` (solo lo alimentan los LS con la bandera); `_mattes` evalúa la fuente con `artes_m` |
| V01 | `SOFTRENDER = N` no se dibuja; `OGLRENDER` no cuenta; en la ruta directa de un matte = ausente; apagado pasa | `Apilador._visibility`, `Ctx.directa`, `_Ausente` |
| V02 | apagado: READ, grupo y COMPOSITE vacíos; CUTTER, LS, VISIBILITY y AutoPatch pasan; fuente de matte apagada = ausente | `Apilador._pasa`, `_apagado` (distingue «propio» de «grupo ancestro»), `_composite`, `_mattes` |
| P01 | el alfa final es el producto de factores; el orden no importa | lista `mattes`; `TestP01` (70 escenas aleatorias contra un modelo escrito aparte) |

## Decisiones y por qué

1. **Un `Ctx` baja por el grafo.** El recorrido va de la salida hacia los READ, pero los filtros de arte (LS) están aguas abajo del READ: el `Ctx` lleva el filtro acumulado hasta el READ, que lo cruza con sus propias banderas. Dos filtros:
   `artes` (para la imagen) y `artes_m` (para las fuentes de matte; solo lo alimentan los LS con `APPLY_TO_MATTE_PORTS = Y`, LS02). `None` significa «todas las artes».
2. **Mismo padre sin cambiar el contrato.** El hallazgo de Sala A (`gr_pg`: un PEG o grupo común por encima mueve imagen y matte) se cumple porque cada capa ya lleva su matriz mundial completa (cadena de PEG + READ + cámara) y los grupos de COMPOSITE emitidos no
   llevan transformación. La fuente de un matte es un `group` dentro de `mattes` del nodo de imagen, en el espacio de su padre (el lienzo). Si en el futuro un grupo del `.xstage` emitiera transformación propia, la fuente tendría que emitirse
   bajo ese mismo grupo; hoy no existe ese caso y `test_peg_comun_mueve_imagen_y_matte` lo vigila.
3. **La fuente de matte se evalúa como cualquier imagen** (`_desde`), no con código aparte: así entran sin trabajo extra composites, CUTTER, LS, grupos y mattes anidados (M02). Su Z solo cambia su tamaño en pantalla (la proyección ya está en su matriz) y nunca reordena.
4. **Ausente vs. vacío se decide al construir la capa**, no al dibujar. Ausente: la fuente conectada está apagada (ella o un grupo que la contiene, `apagado_efectivo`) o hay un VISIBILITY con `SOFTRENDER = N` en la cadena *directa*
   (LS, AutoPatch y VISIBILITY encadenados, sin composite ni recorte de por medio). Vacío: cualquier otra fuente que no dibuje nada, que se emite como grupo sin hijos (`inside` borra, `outside` deja pasar). Con eso el caso
   «fuente fuera del rango de profundidad» (C03) cae solo en vacío.
5. **Un CUTTER cuyo grupo contenedor está apagado emite vacío, no «pasa».** V02 mide «CUTTER apagado pasa» para el propio nodo apagado; un grupo apagado emite vacío (`gr_off`), y eso manda sobre lo que haya dentro (`_apagado` devuelve `propio` o `ancestro`).
6. **`artes_habilitadas` usa las banderas del READ y del LS por nombre de scripting** (`READ_LINE_ART`, `READ_LINEART`…) comparadas sin guiones bajos ni mayúsculas con la etiqueta del XML (`readLineArt`). El generador de sightread y los
   `.xstage` de Sala A usan esa etiqueta para el READ; para `INVERT_MATTE_PORT`, `INVERTED`, `SOFTRENDER` y los atributos del LS la etiqueta XML es **la misma regla, supuesta, no verificada contra un archivo guardado por Harmony** (Sala A fijó esos atributos por scripting,
   no quedaron en el XML entregado). Verdadero = `Y`, `yes`, `true` o `1`. Si Harmony escribe otra etiqueta, el cambio es una línea en `artes.atributo`.
7. **AutoPatch con arte de color pasa la entrada con aviso.** AP01 solo midió «sin arte de color = vacío». Con arte de color la forma del parche no está medida; dejar pasar es la lectura conservadora del 3a (antes se cruzaba) y avisa.
8. **Los mattes múltiples en un mismo puerto** (no medidos) se componen juntos como una sola fuente, con aviso. Una imagen con varias capas sueltas en el puerto 0 de un CUTTER (composite passthrough) se envuelve en un grupo y se corta junta, con aviso.

## Lo que queda con aviso (no medido)

- Dibujos con las cuatro artes: el contenido de COLOR_ART, OVERLAY y UNDERLAY y su apilado (LS01 parcial). El filtro por arte funciona; con más de la arte de trazo dibujada sale `LS01: … no estan medidos`.
- AutoPatch con relleno (AP01): `AP01: AutoPatchModule … con arte de color`.
- `FLATTEN = Y` del LS; `READ_COLOR = N` y `READ_TRANSPARENCY = N` del READ; `ANTIALIASING_*` (sin aviso: no cambia nada medido).
- `MATTE_BLUR` y `MATTE_RESIZE` (3c): `MATTE_BLUR = … sin medir`; el matte se usa sin desenfocar ni cambiar de tamaño.
- Matte por luminancia (no medido: los mattes medidos usan solo el alfa; el color de la fuente nunca cuenta, M01).
- Varias fuentes en un mismo puerto de matte; una imagen de CUTTER con varias capas sueltas; un nodo apagado *dentro* de la ruta de una fuente de matte (solo la fuente conectada directamente cuenta como ausente cuando está apagada).
- Rotación 3D y cutters dentro de deformadores (Paso 4).

## Pruebas (`tests/test_bake2_3b.py`, 60)

Fixtures sintéticos (tarjetas de color, un dibujo rectangular de contorno y uno con relleno + contorno para AutoPatch y filtros de arte), valores esperados de la entrega de Harmony:

- M01: `(255,0,0,128)` inside, `(255,0,0,127)` outside, color intacto, alfa 64 con imagen de alfa 128, matte de contorno = producto de renders (pixel a pixel, 1/255), `INVERT` = `255 - m`.
- M02: imagen movida con matte fijo (producto de renders), PEG común (centroide movido `0,4` campos = 12 px), mattes anidados (64), INVERT recursivo (128), Z del matte y de la imagen en 6 combinaciones.
- M03: apagada, VISIBILITY soft-off y sin conectar = ausente; arte filtrado, LS sin arte, tarjeta a -1500 y AutoPatch sin color = vacío; todo en inside, outside, CUTTER normal e INVERTED, más el `scene_ir` (grupo sin hijos vs. sin entrada).
- M04: `APPLY_MATTE_TO_COLOR` con tres valores da el mismo punto.
- CU01/CU02: por omisión 127, `INVERTED` 128, puertos invertidos = vacío, apagado pasa, sin matte, solo matte, cadena de dos CUTTER (63), matte propio + CUTTER (64), matte = CUTTER, imagen = composite, 9 combinaciones de Z.
- AP01, LS01, LS02, V01, V02: una prueba por fila de las reglas (apagados de los cuatro tipos, grupo apagado, CUTTER dentro de un grupo apagado, fuente de matte apagada de tres tipos).
- P01: 70 escenas aleatorias (semilla 7) contra un modelo de producto de factores escrito aparte, tolerancia 1,5/255; y el orden de las etapas no importa.

Mutaciones (en rojo antes de restaurar con `git checkout`, salida cruda de `unittest`):

| Mutación | Resultado |
|---|---|
| polaridad por omisión del CUTTER invertida (`INVERTED` ↔ omisión en `Apilador._cutter`) | `Ran 60 tests` · `FAILED (failures=32)` (`test_por_omision_quita`, `test_inverted_conserva`, `test_polaridad_opuesta…`, las 6 de CU02, P01, M03…) |
| «vacío» tratado como «ausente» en la construcción de la capa (`if not hubo or not ents: return []` en `Apilador._mattes`) | `Ran 60 tests` · `FAILED (failures=1)` (`test_autopatch_sin_arte_de_color_es_vacio`: solo AutoPatch entrega una fuente sin entradas) |
| «vacío» tratado como «ausente» al emitir (`mattes_ir` descarta las fuentes que no dibujan nada) | `Ran 60 tests` · `FAILED (failures=12, errors=1)` (`test_arte_filtrada_es_vacio`, `test_layer_selector_sin_arte_es_vacio`, `test_tarjeta_fuera_de_profundidad_es_vacio`, `test_ir_distingue_vacio_de_ausente`, `test_apply_to_matte_ports`, `test_ls_en_la_ruta_del_matte_siempre_filtra`, P01 ×6) |

## Riesgos y pendientes

- **Nombre XML de los atributos** (decisión 6): es la suposición más débil. Conviene que Sala A confirme con una escena guardada por Harmony cómo quedan `INVERT_MATTE_PORT`, `INVERTED`, `SOFTRENDER` y los del LS.
- El apilado con tres o más capas dentro de la tolerancia (Z01 3) y un composite passthrough como imagen de un CUTTER siguen sin medir.
- Un dibujo de varias artes con COLOR_ART, OVERLAY y UNDERLAY: faltan los dibujos que debe hacer el dueño de la escena en Harmony (ver la entrega de Sala A, «Pendientes») para medir contenido, apilado, `FLATTEN`, `READ_COLOR`, `READ_TRANSPARENCY` y el parche de AutoPatch.
