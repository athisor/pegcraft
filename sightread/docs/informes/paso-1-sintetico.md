# Paso 1: respaldo sintético de las reglas que dependían de renders reales

Fecha: 2026-11-30. Rama `paso1-sintetico`. Entrada: las mediciones de Sala A en Harmony 24.0.2 (`-batch`) sobre escenas sintéticas editadas desde una copia de la escena
vacía del usuario. Salida: las reglas de `docs/PROCEDENCIA.md` con fuente «Harmony (render)» quedan respaldadas por fixtures sintéticos, salvo R14.

## 1. Qué regla cambió de fuente

| Regla | Antes | Ahora | Fixture | Prueba (`tests/lector/test_medido_sintetico.py`) |
|---|---|---|---|---|
| P02 | Obs + Harmony (render) | Harmony | `casos/c21_sin_metrics` (+ variantes de métricas armadas en la prueba) | `P02MetricasPorOmision` |
| A8-01 | Harmony (render) | Harmony | `mediciones/A8-01.medicion.json` (778 y 2105 READ armados con el generador en la prueba) | `A801SinTopeDeRead` |
| A8-02 | Harmony (render) + Harmony | Harmony | `casos/c22` a `c27` | `A802PegApagadoEsIdentidad` |
| A8-03 | Harmony (render) | Harmony | `casos/c28_bezier_manijas` | `A803_A805ManijasBezier` |
| A8-04 | Harmony (render) | Harmony | `casos/c28_bezier_manijas` (z0, z12) | `A803_A805ManijasBezier::test_a804_sin_manijas_es_una_recta` |
| A8-05 | Harmony (render); columna tipo 3 sin medir aislada | Harmony (cierra el límite declarado) | `casos/c28_bezier_manijas` (13 columnas + 4 velocity) | `A803_A805ManijasBezier::test_el_lector_coincide_con_harmony_en_los_17_casos` |
| A8-07 | Harmony (render) | Harmony | `casos/c29_columna_vacia_con_val` | `A807ColumnaVaciaManda_El_val` |
| R15 | Harmony (render) | Harmony, con el texto corregido | `harmony/r15_kinematic_output` | `R15KinematicOutput` |
| R16 | Harmony (render) | Harmony | `harmony/r16_curva_offset` | `R16CurveOffset` |
| R14 | Harmony (render) | **sin cambio** (sin respaldo sintético) | ninguno | ninguna |
| R19 | Obs | **sin cambio** (Obs, con hallazgos anotados) | `harmony/r19_transformation_switch` | `R19TransformationSwitch` |

Las cifras `px_ok` de planos reales de A8-01 a A8-07 ya no son fuente: el texto original de esas filas quedó en `docs/PROCEDENCIA.md` bajo la tabla, rotulado como nota
histórica. El gate «0 entradas `Harmony (render)` sin respaldo sintético» **no se cumple por una sola fila: R14**.

Errores del lector (modo `harmony`) contra lo medido, calculados por la prueba: columnas de función de c28 (casos z*) 5e-07 campos; velocity de trayectoria 3D (casos v*)
3,3e-05 (la Z se cuantiza a 1/65536); c29 (A8-07), 0; matrices de c22 a c27, dentro de 5e-05 (`TOL_M`).

## 2. Qué se corrigió: R15

El texto decía que la matriz de un READ bajo un `KinematicOutputModule` «sigue siendo la de R5». Medido en `harmony/r15_kinematic_output` (PEG en (2; 1) → Offset
`offset.X` 4, reposo 1 → Curve `offset.X` 9, reposo 6 → DeformationComposite → KinematicOutput → PEG → READ de la cabeza):

| Cadena | `tx` de la matriz de Harmony (campos) | `tx` del lector (R5) | Diferencia |
|---|---|---|---|
| control (PEG → READ) y cuerpo | 2 | 2 | 0 |
| cabeza con el nodo encendido | 8 | 2 | 6 (= 3 del Offset + 3 de la Curve respecto de su reposo) |
| cabeza con el Offset en reposo | 5 | 2 | 3 (= 0 + 3) |
| cabeza con el nodo apagado, o sin el nodo | 2 | 2 | 0 |

**Decisión: solo cambia el texto.** El lector ya cruza el nodo y lo avisa («KinematicOutputModule no aplicado: la matriz no sigue la deformación…»), mensaje que es
correcto con la medición. Calcular el efecto exigiría una fórmula general (orientación, estiramiento, otros deformadores) que no está medida: solo hay una red, con
traslación en x. Además, el cálculo de deformaciones es de quien dibuja (decisión del 14-11-2026, R16). No se tocó el modo `paridad` ni el modo `harmony`. La prueba
`test_la_diferencia_con_R5_es_la_suma_de_desplazamientos_respecto_del_reposo` deja la relación medida por escrito sin implementarla.

## 3. Qué queda sin respaldo

- **R14.** Sala A probó 9 redes con un `PointConstraint2` (entradas distintas, iguales, `active` = 0, solo la entrada 0, `TRANSLATE` y `TRANSFORM`, giro distinto en una
  entrada): en todas, la matriz del READ y el render fueron idénticos a los del control sin el nodo. En esa red mínima el nodo no actúa; no se pudo medir ni su condición
  (`pc2_activo`) ni su magnitud. Falta una escena con un Two-Points Constraint que sí mueva el dibujo, hecha en la interfaz de Harmony por el usuario. La fila conserva su
  fuente y se agregó la línea en «Lo que no está respaldado». No se incluyó el fixture de la prueba fallida (95 KB sin nada que afirmar).
- **R19.** Queda `Obs`. Confirmado: con los dibujos 2 y 3 (en las listas) el READ sale por otra entrada que con el 1 (x = 0 contra x = 2). Hallazgos (en `PROCEDENCIA.md`):
  1. Harmony escribió las listas «2;» y «3;» en `transformation3` y `transformation4` (`size` = 4, nombres de pantalla «Transformation 1» y «2»), no en 1 y 2. Los puertos
     3 y 4 no tienen cable. En los cuadros 2 y 3 la matriz medida es la identidad (x = 0), no la del puerto 0. El lector, ante un puerto K sin cable, cae al puerto 0
     (`sin_cable`) y da x = 2. Si el índice del XML es el del puerto, esa caída no coincide con Harmony. Es una hipótesis: hace falta repetir la medición con cables
     en los puertos 3 y 4, o con las listas en `transformation1`/`transformation2`. La prueba `test_brecha_conocida_el_puerto_sin_cable_da_identidad_en_harmony_y_el_lector_vuelve_al_0` la deja registrada.
  2. «Apagado = 0» **no se pudo refutar**: la entrega dice que no volvió al 0, pero el registro de esa corrida dice `setEnable fallo`, así que el switch pudo no apagarse.
     No contradice el texto actual; solo no lo respalda.
  No se cambió `ts_puerto` (solo su docstring).
- **R15**, fórmula general: una sola red medida. **R16:** el lector avisa también cuando el Offset o la Curve cruzados están apagados (no mira su marca de apagado);
  Harmony, con ese nodo apagado, no deforma. No se cambió.

## 4. Extensiones del generador (`sintetico/generador.py`, `sintetico/esperado.py`)

- `sin_metrics: true`: no escribe `options/metrics` (P02). `metrics: {...}`: sobrescribe claves sueltas (error si la clave no existe).
- `camara: "<nodo>"`: escribe `scene/options/camera@val` (A8-02) y falla si el nodo no está en la raíz. El nodo `CAMERA` ya salía como módulo genérico con sus `attrs`:
  no hizo falta plantilla.
- `esperado.py`: una columna de función sin puntos asignada a un atributo con `val` ya no falla (índice fuera de rango) y cae al `val` (A8-07).
- **No se agregó** `shapedROI` ni `inputPorts`: R15, R16 y R19 usan las escenas que escribió Harmony (`tests/fixtures/lector/harmony/`, sin el bloque `metas`, que solo traía
  guías vacías; sin firma, sin rutas). Esos fixtures no los regenera el generador; la prueba `test_fixtures_limpios` los cubre (sin `<metas`, sin `checksumValidation`, sin
  rutas absolutas, menos de 200 KB).
- Pruebas nuevas del generador: `test_metrics_por_omision_parciales_y_sin_metrics` y `test_camara_escribe_la_camara_activa_y_valida_el_nodo`.

## 5. Verificación (salida cruda)

Todos desde la raíz del repositorio, que debe llamarse `sightread` (el worktree del paso 1 es una carpeta `sightread` dentro de otra llamada `paso1`).

| Qué | Comando | Salida |
|---|---|---|
| Suite completa (antes: 273) | `python -I -m unittest discover -s . -t .. -p "test_*.py"` | `Ran 304 tests in 5.842s` / `OK` |
| Pruebas nuevas | `python -I -m unittest discover -s tests/lector -t .. -p "test_medido_sintetico.py"` | `Ran 29 tests in 1.4s` / `OK` |
| Generador byte a byte | `python -I sintetico/generador.py --dir tests/fixtures/lector/casos --verificar` | 29 casos, todos `OK` (0 líneas distintas de `OK`) |
| Esperados byte a byte | `python -I sintetico/esperado.py --dir tests/fixtures/lector/casos --verificar` | todos `OK` (0 líneas distintas de `OK`) |
| Escáner anti-fugas (de `pegcraft_lector/tools/publicar`, `escanear()` con `prohibidos.local.txt` y `fixtures.permitidos`, sobre `git archive HEAD` como `sightread/`) | `escanear()` de `publicar.py` sobre el HEAD de la rama (script de sesión, no versionado) | `archivos escaneados: 177  hallazgos: 0` |

Mutaciones (se edita, se corre `test_medido_sintetico.py`, se restaura; `git status` limpio después):

| Mutación | Regla | Resultado |
|---|---|---|
| `lector/evaluar.py`: quitar `and not getattr(col, "vacia", False)` en las dos lecturas de columna | A8-07 | `FAILED (failures=17)` (casos de `A807ColumnaVaciaManda_El_val`) |
| `lector/evaluar.py`: `_apagado_transforma` devuelve `False` | A8-02 | `FAILED (failures=4)` (`A802PegApagadoEsIdentidad`) |
| `lector/tipos.py`: `numberOfUnitsX` por omisión 30 en vez de 24 | P02 | `FAILED (failures=3)` (`P02MetricasPorOmision`) |

## 6. Escáner y cierre

El escáner anti-fugas del taller de publicación lee el HEAD (`git archive`), así que se corrió después de commitear. Una primera pasada dio 1 hallazgo (`ruta_disco`: una ruta
absoluta escrita en este informe); se quitó y la segunda dio 0 sobre 177 archivos. `tools/` de sightread no trae escáner propio: es el de `pegcraft_lector/tools/publicar`.

## 7. Lo que Sala A debería revisar

1. R19: repetir con cables en los puertos que Harmony numeró (3 y 4) o fijando el nombre de las listas; y apagar el switch de otro modo (el `setEnable` falló).
2. R14: la escena armada en la interfaz.
3. R15: una segunda red con orientación o estiramiento en el Offset/Curve, para saber si la relación «suma de desplazamientos» es general.
4. Opcional: si se quiere que el aviso de R16 ignore los deformadores apagados, medir un Offset apagado dentro de una cadena con Curve encendida.
