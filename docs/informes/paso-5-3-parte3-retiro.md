# Informe del Paso 5.3 (parte 3): retiro del horneador anterior y del modo `paridad`

Fecha: 30-11-2026. Ramas: `lector-retiro` (pegcraft, base `lector` en `9a4a54d`) y `retiro-paridad` (sightread, base `main` en `0430896`). Sala B. Decisión D2 del 30-11-2026 (noche). Vuelta atrás: etiquetas `antes-del-retiro-v1` (pegcraft) y `antes-del-retiro-paridad` (sightread). No se fusionó nada en `lector` ni en `main` de sightread, no se empujó nada y no se tocó `crates/`.

De `bake/` y `deformador/` solo se miraron los nombres de archivo y los `import`; no se leyó su código, solo se borró.

Commits finales:

| Rama | Commit | Qué |
|---|---|---|
| `retiro-paridad` (sightread) | `17e55a1` | retira el modo `paridad`, `peg_apagado="cuenta"`, `lector/compat.py` y la regla A2-03 |
| `lector-retiro` (pegcraft) | `1f2cbb3` | retira `bake/`, `deformador/`, `ver.py`, `compilar/almacen.py` y el camino `--motor v1` |
| `lector-retiro` (pegcraft) | `8a95026` | sincroniza la copia `sightread/` con `17e55a1` (misma forma que `433ea22`, `c2a1ca7` y `fddd465`) |

Cada commit por separado no es un estado verde completo: `1f2cbb3` incluye la prueba que exige que `sightread.lector.compat` ya no exista, y eso solo se cumple con `8a95026`. El estado verde es el de la punta de la rama.

## 1. Qué se retiró en pegcraft

| Qué | Cómo quedó |
|---|---|
| `pegcraft/bake/` (9 archivos, 2163 líneas) y `pegcraft/deformador/` (6 archivos, 511 líneas) | borrados |
| `pegcraft/ver.py` | borrado (`bake2/ver.py` es el único `ver`) |
| `pegcraft/compilar/almacen.py` | borrado: solo lo usaban `bake` y la escritura del plano v1; la ruta de `bake/gradientes.py` que hasheaba `version_conversor` desaparece con él. `plano_v2` toma `sha_archivo` de `compilar/residual.py` |
| `__main__.py` | sin las opciones del horneador anterior (`--excluir`, `--z`, `--gradientes`...), sin el subcomando `censo` y sin las ramas v1 de `hornear`, `hornear-rango`, `ver`, `render`, `keyframes`, `diag-solos`, `compilar` y `analizar` |
| `compilar/cli.py` | `compilar(xs, frames, salida, ...)` solo escribe planos v2 (sin parámetro `motor`) |
| `compilar/plano.py` | sin `escribir`, `cuadro`, `BK/EX/STD`, `cabecera_formato` ni el diccionario `ESQUEMA_X_HARMONY`; queda el lector (`Plano`, `cargar_sidecar`, `render_plano`). Un plano del horneador anterior da `PlanoNoSoportado` en `cuadro_ir` |
| `compilar/avisos.py` | solo los códigos de `bake2` (id de la regla); sin la tabla de regex del horneador anterior |
| `planofmt/exportar.py` | `exportar(xs, f0, f1, salida, rid=None)` solo v2. `_nombres` pasa a `planofmt/comun.py` como `nombres_piezas` (lo usan `exportar` y `tensores`) |
| `analisis/escena.py` | sin el analizador v1 ni `_dibujos_y_paletas`; `analizar_escena(xstage, fotogramas, max_tvg)` delega en `escena_v2.py`. Se conservan los ayudantes que usa `escena_v2` |
| `diag/solos.py` | solo `scene_ir` (sin `capas` ni `sin_recorte`) |
| `keyframes.py` | solo `Evaluador(modo="harmony")`; sin parámetro `motor` |
| `gpu/render_lote.py` | el documento de cada cuadro es siempre `cuadro_ir` (una línea) |

### Decisión sobre `--motor`

`--motor` **se queda aceptando solo `v2`** (valor por omisión) en `hornear`, `hornear-rango`, `ver`, `render`, `keyframes`, `diag-solos`, `compilar` y `analizar`. Razones: los scripts y los visores que ya pasan `--motor v2` no se rompen, y quien pase `--motor v1` recibe un error con código 2 que dice que se retiró y nombra la etiqueta de vuelta atrás, en vez del error genérico de `argparse` por opción desconocida. Las opciones que solo existían en el horneador anterior (`--z`, `--excluir`, `--gradientes`...) sí desaparecen del todo (error de `argparse`). Si se prefiere quitar `--motor` por completo, es un cambio de una función (`_opcion_motor`) y de su prueba (`TestMotorUnico`).

## 2. Pruebas que se fueron, y por qué

Se borraron 16 archivos de prueba (117 pruebas) que solo ejercitaban el horneador anterior. Cobertura equivalente en `bake2` (no se inventó cobertura: se nombra la clase de prueba que ya existe):

| Borrada | Pruebas | Qué cubría | Cobertura que queda |
|---|---|---|---|
| `test_apagado_grupo` | 4 | `apilado.apagado` | `test_bake2_3b` (`TestV`: nodos y grupos apagados) |
| `test_blend_multiplicar`, `test_blur_imagen`, `test_burnin_capa`, `test_color_card`, `test_glow_color`, `test_read_matte` | 9, 3, 8, 2, 1, 6 | reglas de capas del apilado v1 | `test_bake2_3b` (`TestM01`..`TestM04`), `test_bake2` (`TestColorCard`) y `test_bake2_3c` (`TestBM`, `TestGL`, `TestBL`, `TestBI`) |
| `test_camara_peg` | 20 | `matriz_causal.camara_peg` | `test_bake2` (`TestCamaraC01`) |
| `test_camaras_fijas` | 1 | tabla `CAMARAS` de v1 | ninguna (la tabla fija no existe en v2: la cámara sale del `.xstage`, C01) |
| `test_censo_switch` | 4 | `bake.censo` | `test_bake2_5d` y `test_bake2_4b` (`TransformationSwitch`, DC01/DC02) |
| `test_gradientes` | 3 | integración `bake/gradientes` + `plt`; `version_conversor` | `test_bake2_3d` (`TestMarco`, `TestParadas`, `TestMediaCelda`, `TestRender`); `version_conversor` se fue con el almacén |
| `test_compilar` | 4 | `plano.escribir`/`cuadro`, clave del almacén, mezcla en el plano v1 | `test_plano_v2` (series, activos, `cuadro_ir == hornear`) |
| `test_deformador` | 19 | evaluador/refinado de `deformador/` frente a `bake/deformadores` | `test_bake2_4a` (`TestDF01`) y `test_bake2_4b` (`TestDF02Casos`, `TestDC01Casos`) |
| `test_malla_bezier` | 17 | `BezierMesh` (deformación de malla) | **ninguna que aplique**: `bake2` no modela `BezierMesh` y emite el aviso `MZ01` (`test_bake2_4b`); el horneador anterior sí la dibujaba. Es una pérdida de capacidad conocida, no de cobertura (ver «Pendientes») |
| `test_avisos_efectos` | 11 | avisos de BLEND_MODE, GLOW y PointConstraint2 del horneador anterior | BLEND/GLOW: `TestBM`/`TestGL`. **PointConstraint2 con `volumemin/volumemax` fuera del defecto: sin equivalente** (el aviso era del horneador anterior; el lector solo avisa «PointConstraint2 activo, no aplicado», R14) |
| `test_tvg_ilegible` | 5 | conversor falso de `bake.hornear.convertir_tvg` | reescrita sobre `bake2` en `test_horneado_lector.DibujoIlegible` |

Reescritas o recortadas (no borradas):

| Archivo | Antes → ahora | Qué se hizo |
|---|---|---|
| `test_horneado_lector` | 17 → 10 | reescrita sobre `bake2`: Z (signo y orden), parte lineal de la matriz, orden por puerto (c06), grupo con MULTIPORT (c04), PEG apagado (c10), `hornear_rango` igual que fotograma a fotograma, `.tvg` ilegible, `keyframes`. Las 7 que se fueron eran del apilado, la matriz causal y el censo v1 |
| `test_pegcraft` | 6 → 2 | quedan las de `medir`; se quitaron las de `matriz_causal`, `deformadores` y una de integración que importaba un módulo inexistente |
| `test_ver` | 5 → 4 | pasa a `bake2.ver`; se quita la que simulaba el horneador anterior |
| `test_analisis` | 24 → 24 | sin `motor="v1"`; las expectativas del v1 que ya no valen (BLEND_MODE como efecto no soportado) se quitan; `TIPOS_MODELADOS` sale de `bake2.constantes` |
| `test_motor_v2_consumidores` | 16 → 17 | `TestMotorUnico` (v1 da error claro en los 8 subcomandos, `censo` ya no existe), `TestHorneadorAnteriorRetirado` (los módulos no existen) |
| `test_plano_v2` | 21 → 22 | `compilar`/`exportar`/`solos` ya no aceptan `motor` ni las opciones del anterior (`TypeError`); un plano del horneador anterior no se lee; prueba nueva de `nombres_piezas` (la primera mutación sobrevivió y la motivó) |
| `test_bake2`, `test_ejemplo_minimo` | 28 → 28, 6 → 6 | ajustes de una línea (`--motor`, `bake2.ver`) |

## 3. sightread

| Qué | Cómo quedó |
|---|---|
| `Evaluador` | el valor por omisión y único es `modo="harmony"`. `modo="paridad"` da un `ValueError` que dice que se retiró. Sin el parámetro `peg_apagado`, sin la variable `PEGCRAFT_PEG_APAGADO`, sin las ramas de `paridad` en `_local`, `_a_campos`, `_sin_columna` y `_fila` (el aviso «sesgo no se considera (R4)» desaparece) |
| `lector/compat.py` y `tests/lector/test_compat.py` | borrados |
| `lector/resumen.py` | `composites` cuenta solo los nodos de tipo `COMPOSITE` (antes todo tipo que contuviera la palabra, incluido el de deformación); la regla A2-03 se marca retirada en `PROCEDENCIA.md` |
| `sintetico/esperado.py` | la etiqueta `paridad` pasa a `convencion` (lo que sigue sin medir y no depende del modo: R5, R6, herencia del apagado, guardas de la trayectoria 3D). Los valores que **solo** existían en `paridad` no se pasaron a `harmony` por no estar medidos: la matriz con rotación o sesgo sale `null`, y la Z deja de sumar los PEG apagados (regla medida A8-02); el pivote de un PEG es su `val` (C01) |
| fixtures `c01`..`c33` | los 33 `*.esperado.json` se regeneran con el generador; la sección `medicion` (valores medidos en Harmony) no cambia (comprobado campo a campo). Las claves `discrepancias_con_regla_paridad` dentro de `medicion` se dejan: son datos medidos históricos |
| `tools/censo.py`, `referencia.py`, `diag.py`, `README.md`, `docs/PROCEDENCIA.md` | un solo modo; `--modo` de `diag` solo acepta `harmony`. En `PROCEDENCIA.md`: modos, P45, A2-03, A7b-02, R4, R7 y A8-01 |

Qué cambió en los esperados (conteo sobre los 226 nodos evaluados de los 33 casos):

| Campo | Cambio | Nodos |
|---|---|---|
| `matriz` | pasa a `null` (rotación o sesgo en la cadena, o pivote implícito del READ) | 30 |
| `matriz` | cambia de valor (el PEG apagado ya no transforma) | 8 |
| `z` | cambia de valor (el PEG apagado ya no suma) | 8 |
| `origen` | `paridad` → `convencion` (apagado efectivo, cadena) o `regla` (matriz, Z) | todos |

Pruebas de sightread que se reescribieron: `test_evaluar` (matriz y Z con traslación y escala; rotación y sesgo ya los cubre `test_evaluar_harmony` con la fórmula medida), `test_evaluar_harmony` (el modo por omisión, el error de `paridad`, la composición directa con métrica isótropa en vez de comparar con `paridad`), `test_medido_sintetico` (A8-01 y A8-02 con la API pública en vez de `compat`), `test_paso3a` (se quitan las dos de `paridad`), `test_nucleo`, `test_diag` y `sintetico/test_generador`. Se borraron las 10 pruebas de `test_compat` y 2 de `test_paso3a` (las que fijaban `paridad`); las demás que usaban `paridad` se reescribieron una por una (mismo número de pruebas en `test_evaluar`, `test_evaluar_harmony`, `test_medido_sintetico` y `test_nucleo`): 320 → 308.

## 4. Números

Salidas de los comandos sobre `8a95026` (pegcraft) y `17e55a1` (sightread):

| Comando | Resultado |
|---|---|
| `cargo test --workspace --offline` (en `crates`, sin tocarlos) | `rc=0`; suma de las líneas `test result`: `passed=170 failed=0` (igual que antes: 170) |
| `python -m unittest discover -s tests` (pegcraft) | `Ran 522 tests in 37.400s` · `OK (skipped=1)` (antes: 649; -117 borradas, -12 recortadas, +2 nuevas) |
| `python -I -m unittest discover -s sightread -t . -p "test_*.py"` (en pegcraft) | `Ran 308 tests in 4.377s` · `OK` (antes: 320) |
| lo mismo, en una copia de la rama de sightread con su propia raíz | `Ran 308 tests in 4.677s` · `OK` |
| `generador.py --dir ... --verificar` y `esperado.py --dir ... --verificar` | 0 líneas distintas de `OK` en las dos |
| `python -B -m unittest discover -s tools/publicar -p "test_publicar.py"` | `Ran 14 tests in 3.485s` · `OK` |
| `pegcraft ver ejemplos/escena_minima/escena.xstage 1 --bg gris` contra `esperado_f1.png` (v2) | diferencia máxima `2` · `px>8: 0` (igual que antes de retirar) |
| `pegcraft ver ... --motor v1` | `error: argument --motor: el horneador anterior (--motor v1) se retiro (etiqueta git antes-del-retiro-v1); bake2 es el unico motor` |
| `git diff --shortstat 9a4a54d 1f2cbb3` (pegcraft sin sightread) | `59 files changed, 363 insertions(+), 5481 deletions(-)`: `pegcraft/` +121 −3536, `tests/` +234 −1935, docs +8 −10 |
| `git diff --shortstat 1f2cbb3 8a95026` (copia de sightread) | `50 files changed, 1236 insertions(+), 1770 deletions(-)` (la mayor parte son los fixtures regenerados) |
| `git diff --shortstat 0430896 HEAD` en sightread (sin los fixtures regenerados) | `+191 −417` |

Líneas netas del retiro en pegcraft: **−5118** (+363 −5481), de ellas −3415 en `pegcraft/` y −1701 en `tests/`.

## 5. Mutaciones (rojo antes del PR)

Con la herramienta `mutar.py` (aplica un reemplazo, corre la prueba, restaura y compara sha256). Todas dieron rojo y restauraron el archivo.

| Criterio | Mutación | Salida |
|---|---|---|
| `--motor v1` da error claro | `_motor` deja pasar `v1` | `FAILED (failures=1)` (`test_motor_v2_consumidores`, 17 pruebas) |
| un plano del horneador anterior no se lee | `Plano.es_v2` siempre `True` | `FAILED (failures=1, skipped=1)` (`test_plano_v2`) |
| `analizar_escena` sin `motor` | vuelve el parámetro | `FAILED (failures=1)` (`test_analisis_v2`) |
| `exportar` sin `motor` | vuelve el parámetro | `FAILED (failures=1, skipped=1)` |
| `compilar` sin `motor` | vuelve el parámetro | `FAILED (failures=1, skipped=1)` |
| `keyframes` sin `motor` | vuelve el parámetro | `FAILED (failures=1)` (`test_motor_v2_consumidores`) |
| el PEG apagado no transforma en el horneado | `_apagado_transforma` devuelve `False` (reintroduce la regla `cuenta`) | `FAILED (failures=1)` (`test_horneado_lector`, 10 pruebas) |
| nombres de pieza repetida | `nombres_piezas` pierde el sufijo `#n` | **sobrevivió** la primera vez (`OK`); con la prueba nueva: `FAILED (failures=1, skipped=1)` |
| recuento de avisos por regla | `codigo` devuelve siempre `OTRO` | `FAILED (failures=1, skipped=1)` |
| `Evaluador` rechaza `paridad` | el `if modo == "paridad"` deja de saltar | `FAILED (failures=1)` (308 pruebas de sightread) |
| sin parámetro `peg_apagado` | vuelve el parámetro | `FAILED (failures=1)` |
| el sesgo se aplica (A4-05) | se ignora otra vez (R4) | `FAILED (failures=4)` |
| `composites` cuenta solo `COMPOSITE` | vuelve A2-03 | `FAILED (failures=1)` |
| la referencia no suma la Z de un PEG apagado | suma la Z del apagado | `FAILED (failures=3)` |
| la referencia no da matriz con rotación | se da el valor sin medir | `FAILED (failures=7)` |
| la etiqueta `paridad` no vuelve al generador | una guarda vuelve a etiquetar `paridad` | `FAILED (failures=1)` |

Un candado que no se puede probar: que el árbol no tiene `pegcraft/bake/` ni `pegcraft/deformador/` lo cubre `test_los_modulos_del_horneador_anterior_no_existen` con `importlib.util.find_spec`; la mutación equivalente (crear una carpeta `bake/` vacía) no se hizo con `mutar.py` porque solo reemplaza texto.

## 6. Referencias que quedan (comprobación)

`git grep` sobre el árbol de pegcraft (sin `docs/informes/` ni `docs/hoja-de-ruta-cleanroom.md`, que son historia y plan) buscando `pegcraft.bake` (sin `2`), `pegcraft.deformador`, `from ..bake import`, `modo="paridad"`, `compat`, `PEGCRAFT_PEG_APAGADO`, `compilar.almacen` y `--motor v1`: solo coinciden las **pruebas que comprueban que ya no existen**, el mensaje de error de `--motor v1` y los textos de `PROCEDENCIA.md` que explican el retiro. `docs/hoja-de-ruta-cleanroom.md` sigue describiendo `bake/` y `deformador/` como piezas a reemplazar: es un plan, no se reescribió.

## 7. Pendientes (no son de esta parte)

- **Modo heredado de los crates** (`escena.json` + SVG en `pegcraft-render`, `pegcraft-gpu/src/legacy.rs`, `pegcraft-viewer-craft`): no se tocó, lo trabaja otro agente. Quedan en Python, ahora sin quien los alimente: `medir/render.py::renderizar` y `renderizar_pieza_sola`, `gpu/render_lote.py::render_gpu` (rama inalcanzable: un plano v1 ya da `PlanoNoSoportado` antes) y `compilar/cli.py::plano_flags`/`render-plano --flags`. Se retiran junto con el modo del crate.
- **`BezierMesh`:** el horneador anterior la dibujaba (`deformador/malla_bezier.py`); `bake2` solo avisa `MZ01` y no la aplica. Si alguna escena la necesita, hay que medir la ley de la superficie y escribir la regla en `bake2` (el código viejo se puede ver en la etiqueta `antes-del-retiro-v1`, pero no se debe copiar: es el origen del problema de procedencia).
- **PointConstraint2 con `volumemin/volumemax` fuera del defecto:** sin aviso propio (solo el R14 del lector).
- **Fixtures `*.esperado.json`:** los valores de `harmony` para matriz con rotación o sesgo, y para la cadena con PEG apagado, no están medidos en la sección `medicion` de c01..c20: salen `null`. Hay que medirlos en Harmony para recuperar esa comprobación en los casos sintéticos (hoy la cubren las fórmulas medidas A4-02 y A4-05 en `test_evaluar_harmony`).
- **`docs/informes/` anteriores y `docs/hoja-de-ruta-cleanroom.md`:** describen el horneador anterior y `paridad` como existentes; son historia, no se editaron.
- **`discrepancias_con_regla_paridad`** en la sección `medicion` de los fixtures: el nombre de la clave aún dice `paridad`; son datos medidos y renombrarla toca el esquema de la sección `medicion`.

## 8. Herramienta del scratchpad que se repitió

`mutar.py` se usó otra vez (16 mutaciones) sin cambios: sigue siendo candidata a CLI del repo (`tools/`), como ya decía el informe de la parte 2. Se escribieron además un `sync.py` (copiar los archivos versionados de la rama de sightread a `sightread/` de pegcraft y quitar los que sobran) y un `sin_usar.py` (imports sin usar); el primero se repetirá en cada sincronización y vale la pena convertirlo en una herramienta del repo.
