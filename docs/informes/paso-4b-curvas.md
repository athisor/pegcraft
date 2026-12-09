# Informe del Paso 4b: `CurveModule` (DF02), `KinematicOutputModule` (DC01), corrección de DF01 y avisos de MZ01 en `bake2`

Fecha: 30-11-2026. Rama: `lector-bake2-4b` (base `lector`, commit `b1cdcc8`). Sala B: solo se leyeron el plan, la entrega de Sala A del paso 4 (`LEEME.md`, `regla_DF01.md`, `regla_DF02.md` con la «Tercera pasada (Opus)», `regla_DC01.md`, `regla_MZ01.md`, `medicion_DC01_opus.json`, `casos_DF02_sala_b.json`, `atributos_tipos_harmony.json`) y este repositorio (`pegcraft/bake2/`, `sightread/`, `docs/informes/paso-4a-offset.md`). No se abrió ni importó `pegcraft/bake/`, `pegcraft/deformador/` ni `pegcraft/planofmt/` (el `test_deformador.py` existente no se tocó).

## 1. Cambios al contrato

Ninguno. Como dice la entrega: DF02 es una deformación por punto, y el traductor emite la `shape` ya deformada con la matriz del READ sin cambios (R16); DC01 solo cambia matrices. `scene_ir` 1.1 alcanza.

## 2. Tabla id → función

| Id | Qué dice | Dónde |
|---|---|---|
| DF02 §2 (construcción) | Cada Curve es un tramo de Bézier cúbica que parte donde termina el nodo anterior; `offset` = punto FINAL; `Length0/orientation0` manija de salida, `Length1/orientation1` de llegada. `localReferential` Y: isotrópico, relativo, gira con la tangente del tramo previo; N: absoluto, 60/45 como el Offset, ángulos en campos (`phi`). `closePath` en el último: su final es el inicio y su `offset` se ignora | `curvas.construir`, `curvas.fase` |
| DF02 §3 (mapeo) | N = 256 pasos de t por tramo; tramo = el más cercano en reposo (empate: el primero); segmento más cercano, `f` recortada, `(a, d)` en el marco del segmento de reposo, reconstrucción sobre el actual; rayos tangentes de entrada (primer tramo) y de salida (último) por distancia perpendicular; reposo = actual es la identidad | `curvas.Deformador` (`__call__`, `_trozo`), `curvas.bezier`, `curvas.N_PASOS` |
| DF02 §1, §6 (espacio) | Todo en el espacio local del PEG padre, antes de su matriz; se deforman los puntos de control (anclas y manijas) de cada contorno, sin subdividir; el `scene_ir` no cambia | `deformadores.deformar_formas` (deforma `q = a⁻¹ D(a p)` con `a` = matriz propia del READ por la escala del dibujo, así la matriz del READ no cambia), `hornear._Contexto.nodo_ir` |
| DF02 §6 (lo no medido) | `influenceType` distinto de Infinito, `symmetric` falso, `closePath` en un Curve que no es el último, varios Offset, Offset tras un Curve: avisos | `deformadores._cadena_de` |
| DF01 (corrección) | Con Curves locales en reposo, la cadena entera es un cuerpo rígido: matriz de DF01. Con Curves absolutos (`localReferential` N, lo que usan los rigs) la `orientation` del Offset no gira nada y su `offset` solo mueve el inicio del primer tramo: ya no es una matriz sino DF02 | `deformadores.analizar` (rama rígida frente a rama por punto), `deformadores.matriz_offset` |
| DC01 | `M_K = T(P3c) R(Ac − Ar) T(−P3r)`, sin escala, del final y la tangente final del ÚLTIMO tramo de la cadena que entra al KinematicOutput; sin Curves, el Offset solo (= DF01). Se inserta en el espacio del PEG padre de la cadena: `W(P) M_K W(P)⁻¹ W(H)` (`W(H)` = la matriz que el lector da a la cabeza, R15) | `curvas.matriz_kinematic`, `deformadores.analizar` (`Deformacion.k`), `hornear._Contexto.con_kinematic` |
| DC01 (abierto) | `outputKinematicChain` 2..n, varias cadenas en un DC, `TransformationSwitch`, más de un KinematicOutput en la cadena: aviso, no se aplica lo no medido | `deformadores._avisos_de_cadena`, `deformadores.analizar` |
| MZ01 (parcial) | `BezierMesh`: aviso, no se aplica (ley de superficie sin cerrar; en el camino de la imagen, `constantes.FUERA_DE_ALCANCE`) | `deformadores._avisos_de_cadena`, `constantes.FUERA_DE_ALCANCE` |

Lo que tocó en lo que ya estaba: `hornear._Contexto.hoja_read` (llama a `analizar`, aplica `M_K` a la cadena y guarda `df02` y `local` para `nodo_ir`), `cubierto` (quita los avisos del lector R15-R17 que `bake2` ya traduce), `constantes.FUERA_DE_ALCANCE` (textos nuevos), dos pruebas de `test_bake2*.py` que afirmaban «DF02 abierta».

## 3. Decisiones y por qué

| # | Decisión | Por qué |
|---|---|---|
| 1 | Las unidades salen de las métricas: `kx` y `ky` del horneador (`2 aX / (aY nY)`, `2 / nY`, en `mu`), no se escribe 60 ni 45. La ley corre en `mu` y las pruebas la corren en px con `kx = 60`, `ky = 45` | Igual que DF01 en 4a: sigue a las métricas y a la cámara; con 1920x1080 y métricas por omisión es idéntica a la regla |
| 2 | La deformación se hace en unidades del dibujo conjugando por `a = local · escala(s, s)`: `q = a⁻¹ D(a p)`. La matriz del READ no cambia | Es lo que dice R16 y mantiene el trazo, el degradado y los avisos de cámara tal cual; probado: la matriz con y sin deformación es idéntica |
| 3 | Un punto de control es cualquier punto del `d` (anclas y manijas de `C`, extremos de `M`/`L`): no se subdivide | La regla lo propone como lo coherente con la primera pasada y lo deja «por confirmar con un contorno curvo largo»: **sigue sin confirmar**. Una línea `L` entre dos puntos deformados sigue recta |
| 4 | Rama rígida (matriz) si todos los Curves son locales y están en reposo; si no, rama por punto. Las dos coinciden con la ley (la rígida es un caso de la general: se probó una traslación de 120 px por la rama general) | Evita deformar y reserializar miles de puntos cuando basta una matriz exacta, y conserva el comportamiento y las pruebas de 4a |
| 5 | Atributos leídos con `Evaluador.atributos` y nombres en minúscula (`restingoffset/x`, `localreferential`, `closepath`, `influencetype`): así los escribe el XML real (visto en `sightread/tests/lector/test_deformadores.py`). Lo que falta vale el valor por omisión de Harmony de `atributos_tipos_harmony.json` | Antes (4a) un atributo ausente valía 0; ahora vale el de Harmony (por ejemplo `restingOffset.X` del Offset = 1). Si Offset y Offset de reposo faltan juntos da identidad igual; si falta solo uno cambia. El XML real trae los dos con `defaultValue` |
| 6 | Una cadena se parte en sus `KinematicOutputModule`: lo que queda aguas arriba del K es la cadena de `M_K`; lo que queda aguas abajo del último K deforma el READ. Un DC → K → PEG → READ no deforma el dibujo (R15) | Es lo medido en DC01 (la matriz de la cabeza incluye la cadena); el lector no la sigue (aviso R15), por eso se inserta aquí |
| 7 | `M_K` va en el espacio del PEG padre de la cadena, no en el del mundo ni en el de la cabeza: `W(P) M_K W(P)⁻¹ W(H)` | `regla_DC01.md`: «la matriz de la cabeza es `M_peg_padre · M_K · (lo que cuelga después de K)`»; el `LEEME` añade que todo ocurre en el espacio local del PEG padre (medido con giro y escala no uniforme). Con `M_K` en el mundo o en la cabeza el resultado se aparta; la prueba con PEG padre girado/escalado y cabeza distinta fija la composición y su mutación cae |
| 8 | Más de un KinematicOutput en la cadena: ninguno se aplica, con aviso | No está medido cómo se componen |
| 9 | Varios Offset: se usa el último anterior al primer Curve; un Offset después de un Curve se ignora; todo con aviso | La entrega solo midió Offset + Curves |
| 10 | Los avisos locales (`Deformacion.locales`) no llevan `": "` dentro | `hornear` agrupa por lo que va antes del primer `": "` y lo contaría como un solo aviso con un contador |
| 11 | `Deformador(..., rayos=False)` existe solo para pruebas | Los 65 casos de Harmony **no** ejercitan los rayos (con o sin ellos dan lo mismo, porque en una curva sin dobleces el punto más cercano ya es el extremo y el marco `(a, d)` de ese segmento coincide con el del rayo). Se escribió un caso sintético con la curva doblada hacia atrás donde sí difieren (30 px) y se verifica contra la fórmula, en la entrada y en la salida |

## 4. Lo abierto (con aviso explícito en `Horneado.avisos`)

- DF02: `influenceType` Elíptico o Forma, `symmetric` = N, `closePath` fuera del último tramo, el ancho del trazo y el degradado de una forma deformada (el degradado queda en el marco sin deformar), rutas con comandos fuera de `M/L/C/Z`.
- DC01: `outputKinematicChain` 2..n, varias cadenas en un DC, `TransformationSwitch` con cadenas distintas por puerto, dos KinematicOutput en la misma cadena.
- MZ01: `BezierMesh` (no se aplica; la «malla sin inicializar = invisible» tampoco: no hay mallas en los rigs del banco).
- Sin medir y sin aviso propio: PEG con sesgo o con 3D (la entrega lo dice), la interacción de `M_K` con un BurnIn alimentado por la cabeza (usa la matriz del PEG de campos sin `M_K`), y el cambio de `px` por campo en x con otras métricas (el aviso de métricas de 4a se reutiliza con el texto `DF02/DC01`).
- Cámara con zoom distinto de 1: aviso, igual que DF01.

## 5. Pruebas

### Python: `tests/test_bake2_4b.py` (21 pruebas) y `tests/df02_util.py`

Datos 100 % sintéticos copiados de la entrega (solo números e identificadores de caso; sin rutas ni nombres): `tests/datos/df02_casos.json` (65 casos, 12 puntos cada uno; atributos con los nombres de scripting de Harmony) y `tests/datos/dc01_casos.json` (24 matrices medidas con `node.getMatrix`).

| Grupo | Qué prueba |
|---|---|
| `TestDF02Casos` | los 65 casos de Harmony: puntos de control de reposo y actual contra `controles_*_px` (error máximo 0,0005 px) y los 12 puntos de cada caso contra `harmony_px` con la tolerancia de la regla: mediana ≤ 0,5 (peor 0,484), máximo ≤ 1,5 y ≤ 2,7 en las tres costuras (peor 1,662 en `DF02-o6b-rodilla`); reposo = actual es la identidad exacta en los 65; dos casos a mano (traslación rígida de 120 px con Curve local; recta elevada con `t` y `d` conservados y los dos rayos); rayos tangentes con la curva doblada hacia atrás (entrada y salida); cuenta de tramos y `closePath`; rendimiento |
| `TestDC01Casos` | los 24 casos de `medicion_DC01_opus.json`: traslación y ángulo de `M_K` (error ≤ 0,01 px y 0,01°, la matriz es analítica), norma 1 (sin escala), identidad sin cambios |
| `TestIntegracionDF02` | de punta a punta con el generador sintético: con un PEG girado 20° y escalado 1,3, la forma sale deformada y su resultado coincide (≤ 0,02 px) con una fórmula escrita aparte (px → mu → espacio del PEG → DF02 → PEG → px) y la matriz del READ es idéntica a la del control (R16); con Curves absolutos la `orientation` del Offset no cambia nada y su `offset` solo cambia las formas; con Curves locales la orientación sí gira (matriz de DF01); avisos de lo no medido; el degradado no se deforma y se avisa; la lista cacheada no se toca; los avisos R15-R17 del lector ya cubiertos se quitan |
| `TestIntegracionDC01` | PEG padre girado/escalado, PEG de la cabeza con otra escala, giro y posición: la matriz de la cabeza coincide (≤ 1e-6 px) con `W(P) M_K W(P)⁻¹` aplicado al control; solo cuenta `orientation1`; la cabeza no deforma el dibujo; avisos de `TransformationSwitch` y `outputKinematicChain` 2; `BezierMesh` avisa |
| `test_bake2_4a.py` (cambia una) | «el Curve avisa DF02 y no se aplica» pasó a «el Curve en reposo no avisa de nada»: ya tiene regla |

### Mutaciones en rojo (cada una sobre el código, restaurado con comparación de bytes; salida cruda de la corrida)

| Mutación | Pruebas que caen |
|---|---|
| `offset` como inicio en vez de final | `test_df02_65_casos_de_harmony` (66 fallos con sus subcasos), `test_df02_cuenta_de_tramos_y_lazo_cerrado` |
| manijas intercambiadas | `test_df02_65_casos_de_harmony` (41 fallos) |
| `localReferential` ignorado en la ley | `test_df02_65_casos_de_harmony`, `test_dc01_24_casos_de_la_matriz`, dos de `test_df01_corregido_...` (45 fallos) |
| `localReferential` ignorado al leer el XML | los dos `test_df01_corregido_...` y `test_df02_deforma_las_formas_en_el_espacio_del_peg_padre_...` (3 fallos) |
| deformar en el mundo en vez del espacio del PEG | `test_df02_deforma_las_formas_en_el_espacio_del_peg_padre_y_la_matriz_no_cambia` (1 fallo) |
| sin rayo de entrada / sin rayo de salida / sin ninguno | `test_df02_los_rayos_tangentes_de_los_extremos_hacen_falta_en_una_curva_que_se_dobla` (1 fallo cada una) |
| `M_K` aplicada en el mundo y no en el espacio del PEG padre | `test_dc01_la_matriz_de_la_cabeza_sigue_a_la_cadena_en_el_espacio_del_peg_padre` |
| `M_K` sin el `T(−P3r)` | `test_dc01_24_casos_de_la_matriz`, `test_dc01_sin_cambios_es_la_identidad`, la de la cabeza (27 fallos) |
| DF01 sin corregir (giro rígido también con Curves absolutos) | los dos `test_df01_corregido_...` (2 y 3 fallos) |

La primera corrida de la mutación «sin rayos» **pasó en verde** (los 65 casos de Harmony no ejercitan los rayos, decisión 11): se añadió el caso de la curva doblada y entonces cae. Sin esa prueba el chequeo habría dado un falso verde.

### Rendimiento (máquina de desarrollo, un solo hilo, numpy)

| Caso | Tiempo de `Deformador(...)(P)` |
|---|---|
| 4 tramos con `closePath`, 5 000 / 20 000 / 100 000 puntos | 0,16 s / 0,63 s / 3,2 s (construir la cadena: ~1 ms) |
| 1 tramo, 100 000 puntos | 0,8 s |
| 12 tramos sintéticos (absolutos, quiebres), 20 000 / 100 000 puntos | 1,9 s / 9,8 s |

Son unos 30 µs por punto con 4 tramos y 100 µs con 12. Un READ con 10 000 puntos de control y la cadena media de los rigs (4,5 tramos) cuesta ~0,3 s por fotograma. El coste crece con (puntos × tramos × 256): si hiciera falta bajarlo, el siguiente paso sería descartar tramos lejanos por caja envolvente antes de medir segmentos (no se hizo: la regla fija 256 pasos y no hay medida de qué tan grande es un READ real).

### Verificación (salidas crudas, en un worktree propio de la rama `lector-bake2-4b`, con su propio binario `cargo build --release`)

| Comando | Resultado |
|---|---|
| `cargo test --workspace --manifest-path crates/Cargo.toml` | `degradados_harmony`: 20 passed; `doradas`: 37 passed; `doradas_v1_1`: 13 passed; el resto 0 pruebas; sin fallos |
| `python -I -m unittest discover -s sightread -t . -p "test_*.py"` | `Ran 316 tests … OK` |
| `python -m unittest discover -s tests` (Python con numpy, Pillow, scipy y fontTools) | `Ran 410 tests … OK (skipped=5)` |
| `python -B -m unittest discover -s tools/publicar -p "test_publicar.py"` | sin fallos |
| `pegcraft ver ejemplos/escena_minima/escena.xstage 1` | v1: idéntico a `esperado_f1.png`; v2 (`--motor v2`): `px_ok` 1,00000 (error máx. 2/255; igual que en 3a, 3c, 3d) |
| `publicar.py --origen <worktree> --destino <limpio> --prohibidos <lista local> --en-seco` (tras el commit) | 0 hallazgos |

## 6. Pendientes

- Sala A: un contorno curvo largo (con manijas) deformado, para confirmar que Harmony deforma solo los puntos de control y no subdivide (decisión 3), y un caso donde los rayos tangentes se noten (la regla los midió con rectángulos; ninguno de los 65 los distingue).
- Sala A: PEG con sesgo o con 3D, `TransformationSwitch`, `outputKinematicChain` 2..n, varias cadenas por DC y un BurnIn alimentado por una cabeza con `M_K`.
- Medir el ancho del trazo y el degradado de una forma deformada (hoy no se deforman).
- Herramienta: las mutaciones de este informe se corrieron con un script de sesión (aplica un reemplazo de texto, corre una prueba y restaura por bytes); si se repite en otros pasos conviene convertirlo en una herramienta del repo con una lista de mutaciones por archivo.
