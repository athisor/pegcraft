# Informe del Paso 5d: residuos PA02, BI06 y DC02

Fecha: 30-11-2026. Rama: `lector-residuos` (base `lector`, commit `7811152`). Sala B. Solo se leyeron el plan, la entrega de Sala A (`LEEME`, `regla_PA02`, `regla_BI06`, `regla_DC02`, `medicion_*.json`, `med_crudo/`, `specs/`, `png/`; no se abrió `herramientas/`) y este repositorio (`pegcraft/bake2/`, `sightread/`, `tests/`, `docs/`). No se abrió ni importó `pegcraft/bake/` ni `pegcraft/deformador/`. Fuente de las tres reglas: **Harmony 24.0.2 `-batch`, escenas sintéticas**. Ningún nombre de producción entra al repositorio: las pruebas usan escenas y textos inventados.

## Qué cambia

| Pieza | Cambio |
|---|---|
| `pegcraft/bake2/texto.py` | BI06: `numero_escrito` (sin cero), `timecode(escrito, fps)` (del número escrito, con signo), `sustituir_info` (`%s` = carpeta de la escena, `%e`/`%j` = `Digital`, otro `%x` literal), `lineas_de` |
| `pegcraft/bake2/hornear.py` | `%s` recibe `escena.ruta.parent.name` (la carpeta, no el `.xstage`); `pegs_arriba` (DC02: el PEG de la entrada elegida del `TransformationSwitch`); `analizar(..., px_por_mu)` |
| `pegcraft/bake2/apilado_fx.py` | aviso `BI06` (`%e`/`%j` dependen de la instalación) en vez del aviso `BI01` de «texto vacío (no medido)» |
| `pegcraft/bake2/curvas.py` | `Deformador.con_distancia`, `DeformadorVarios` (DC02) |
| `pegcraft/bake2/deformadores.py` | `_cadenas_del_dc`, `_varias_cadenas`; se quitan los avisos `DC01` de «varias cadenas» y de «TransformationSwitch»; entra el aviso del switch **apagado** |
| `pegcraft/bake2/constantes.py` | `TransformationSwitch`: «5d (DC02 vale en la cadena del READ)» |
| `tests/test_bake2_5d.py`, `tests/datos/pa02_medido.json` | 23 pruebas nuevas |
| `tests/test_bake2_3c.py`, `tests/test_bake2_4b.py` | dos pruebas que contradecían las reglas medidas (ver abajo) |

## PA02 (corrige BMP03 del paso 5c): no hizo falta tocar el código

Al escribir primero las pruebas con los 19 casos de la entrega (`tests/datos/pa02_medido.json`: control sin Apply más 18 con Apply; centro medido y ancho; giros, Z de A y de B, escala, posición, B con padre), **pasaron todas contra el código de 5c sin cambios**. La ley `M = Persp(zA + zB) · (T_B R_B S_B) · (T_A R_A S_A)` es lo que `hornear.hoja_con_peg` ya hacía: la matriz del PEG del puerto 2 se antepone a la de la cadena de la imagen y su Z se suma a la de la cadena, de modo que la perspectiva de C01 (`12 / (12 − z)`, derivada de la cámara) usa `zA + zB` y amplifica la traslación de B sin escalarla por A. La entrega describe el horneador «de antes» (solo el peg B), no el de 5c. **Ninguna prueba BMP03 del paso 5c contradice PA02** (las 42 siguen en verde): lo que 5c midió (cuadrantes de una imagen de prueba) y lo que mide PA02 (centro y ancho de un rectángulo) son la misma ley.

Lo nuevo es el candado independiente de la regla: `TestPa02` hornea cada caso (READ vectorial bajo la cadena A, Apply con B en el puerto 2), mapea el centro y el ancho del rectángulo con `T_caso · T_ref⁻¹` y los compara con lo medido en Harmony (centro ≤ 1 px, ancho ≤ 1,5 px); además un modelo aparte de la ley comprueba que la traslación de B no se escala por A (`Persp(3) · (T_B + 0,5 · 0,5 c0)`), que un B con padre se acumula con su Z y que un peg en el puerto 1 no hace nada.

Procedencia de PA02: **Harmony 24.0.2 `-batch`, escenas sintéticas** (19 mediciones, `tests/datos/pa02_medido.json`). De dónde sale la cadena A cuando la imagen no cuelga de un PEG es PA02b, con la misma fuente: [`paso-5e-pa02b.md`](paso-5e-pa02b.md).

## BI06

- Número: `n = cuadro + FrameOffset`; se escribe `n` si `n ≥ 1` y `n − 1` si `n ≤ 0` (tablas de FrameOffset 0, −1, −3 de la entrega).
- Timecode: el del número **escrito** (`−` delante si es negativo; `HH:MM:SS:FF` de `|d|`; base `round(fps)`: 24, 25, 30; 29,97 → 30). Los valores medidos (24, 25, 30 y 29,97 fps, FrameOffset 0 y −3, más el ejemplo `3320 → 00:02:18:08` de la regla) están en la prueba.
- `PrintInfo`: `%s` = nombre de la carpeta de la escena; `%e`, `%j` = `Digital` (medido en una instalación; se avisa con `BI06` porque depende de la máquina); `100%`, `%d %t`, `%%`, `%S` quedan literales; una sola pasada (lo sustituido no se reinterpreta).
- La prueba `test_bi01_timecode_y_marcadores_de_printinfo` (3c) fijaba lo asumido antes (`||mi_escena`, base 0); se actualizó a lo medido.

## DC02

- **Varias cadenas** (`curvas.DeformadorVarios`): una cadena por puerto del DC, desde su Offset hasta el nodo que llega al puerto (los tramos compartidos entran en cada camino que los cruza). Cada punto sigue **solo** la cadena cuya curva de **reposo** le queda más cerca (la distancia de DF02 entre tramos, sin los rayos de los extremos: cada cadena se evalúa con `rayos=False`); el desplazamiento es el que le da esa cadena sola; en un empate (distancias dentro de 0,5 px de lienzo) es el promedio de las empatadas. Con un solo puerto con curvas se sigue usando la cadena única de DF02 con sus rayos. Con todas las curvas locales y en reposo y el mismo Offset la cadena entera se mueve como un cuerpo (DF01, igual que en DF02 5).
- **TransformationSwitch**: la entrada la elige `Evaluador.ts_puerto` (el dibujo del cuadro en la lista N → entrada N; si no, la 0), que `cadena_deformacion` ya seguía; lo que faltaba en el horneador es que la entrada elegida **entregue su transformación**: `pegs_arriba` toma, cuando el switch elige una entrada distinta de la 0, el PEG más cercano aguas arriba **por esa entrada** (la matriz de la 0 no se suma), y `analizar` deforma con la cadena de Curves de esa entrada (la misma deformación que esa cadena conectada directo al READ). Lo medido: PEG en x = 2, 5 y 8 campos en los puertos 0, 1 y 2 → x0 = 789, 969, 1149 (3 campos = 180 px por salto).
- **Avisos**: se quitan «DC01 … recibe varias cadenas» y «DC01 TransformationSwitch …». Nuevos, solo por lo no medido: switch **apagado** (se toma la entrada 0), un puerto del DC sin `CurveModule`, un `KinematicOutputModule` en el camino de un puerto o varias cadenas aguas arriba de un KinematicOutput (se usa la cadena del puerto 0).
- **No toqué `sightread/`**: la selección por lista que ya implementa `ts_puerto` (y su apagado → 0) se usa tal cual; la mutación DC02-M6 la altera solo de forma temporal para comprobar que las pruebas dependen de ella.
- La prueba `test_dc01_lo_abierto_se_avisa` (4b) esperaba el aviso del switch; ahora comprueba que un switch encendido no avisa y uno apagado sí.

Límites declarados: la entrega mide agregados (1598/1656 y 1305/1319 puntos con la cadena correcta, cajas del switch), no coordenadas por punto; las pruebas comprueban las **relaciones** de la regla (más cercana, sin suma, promedio en empates, sin rayos, entrada N = cadena directa) con un oráculo que construye cada cadena aparte con `df02_util`, no cifras de Harmony por punto. El dibujo de prueba de las escenas de DC02 tiene 5 puntos (un rectángulo), así que el caso integrado ejerce los tres tipos (cerca de A, cerca de B, empate) con pocos puntos; la malla densa está en la prueba unitaria de `DeformadorVarios`.

## Mutaciones en rojo (reemplazo de texto, prueba `test_bake2_5d.py`, archivo restaurado y verificado por sha256)

| Mutación | Resultado |
|---|---|
| PA02-M1 traslación de B escalada por A (B dentro de A) | `FAILED (failures=8)` |
| PA02-M2 sin la perspectiva de zA + zB (la Z de B no se suma) | `FAILED (failures=5)` |
| PA02-M3 el Apply sustituye la cadena de la imagen por B | `FAILED (failures=11)` |
| BI06-M1 el número tiene cero | `FAILED (failures=10)` |
| BI06-M2 timecode de `d − 1` | `FAILED (failures=30)` |
| BI06-M3 `%e`/`%j` vacíos | `FAILED (failures=2)` |
| BI06-M4 `%s` con el nombre del `.xstage` | `FAILED (failures=1)` |
| DC02-M1 se suman las cadenas | `FAILED (failures=6)` |
| DC02-M2 rayos tangentes con varios puertos | `FAILED (failures=1)` |
| DC02-M3 el empate no se promedia | `FAILED (failures=2)` |
| DC02-M4 el horneador ignora el DC con varias cadenas | `FAILED (failures=1)` |
| DC02-M5 el PEG de la entrada elegida no cuenta | `FAILED (failures=3)` |
| DC02-M6 el switch sale siempre por la entrada 0 (mutación temporal de `ts_puerto`, restaurada) | `FAILED (failures=3)` |

## Números

Salidas de los comandos (worktree `lector-residuos`, sobre el commit del DC02; el informe se añade después):

| Comando | Resultado |
|---|---|
| `cargo build --release --manifest-path crates/Cargo.toml` | `Finished 'release' profile [optimized] target(s) in 1m 16s` |
| `cargo test --workspace --manifest-path crates/Cargo.toml` | todos `test result: ok` (11 `paridad`, 4 `scene_ir`, 20 `degradados_harmony`, 37 `doradas`, 13 `doradas_v1_1`, 20 `doradas_v1_2`, 12 `equivalencia_rapido`, 5 `roundtrip`, 41 `comandos`), `rc=0` |
| `python -I -m unittest discover -s sightread -t . -p "test_*.py"` | `Ran 316 tests … OK` |
| `python -m unittest discover -s tests` (Python con numpy, Pillow, scipy y fontTools) | `Ran 595 tests … OK (skipped=5)` (572 de antes más las 23 de `test_bake2_5d.py`) |
| `python -B -m unittest discover -s tools/publicar -p "test_publicar.py"` | `Ran 14 tests … OK` |
| `python -m unittest discover -s tests -p "test_bake2_5c.py"` | las 42 pruebas de 5c siguen en verde (están dentro de las 595) |
| `pegcraft ver ejemplos/escena_minima/escena.xstage 1 --bg gris` | `--motor v1`: diferencia máxima 0 contra `esperado_f1.png`; `--motor v2`: diferencia máxima 2 niveles, 0 px con diferencia > 8 |
