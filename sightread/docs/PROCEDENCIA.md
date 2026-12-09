# Procedencia del lector `.xstage`

Este documento dice de dónde sale cada hecho del formato que asume el lector (`lector/`). En el código, cada regla cita un identificador
(`P41`, `A4-05`, `A7b-02`, `R4`...); aquí se resuelve ese identificador.

## Alcance de la sala limpia

La sala limpia cubre **solo** este repositorio (paquete `sightread`):

- `lector/**` (lector `.xstage`, columnas, evaluación),
- `tvg/**` y `plt/**` (lectores de dibujos `.tvg` y de paletas `.plt`; sus reglas citan `TVG-v1`, `TVG-v0` y `CENSO-n`, el mismo método de arriba aplicado
  a esos formatos: observación de archivos propios, medición y convención declarada; el registro de los `CENSO-n` vive fuera de este repositorio),
- `sintetico/**` (generador de escenas sintéticas y cálculo de valores esperados),
- `tools/coherencia_path3d.py` y `tools/censo.py` (este solo llama a la API pública y anota lo que pasa),
- `tools/diag.py` (diagnóstico de lectura: solo consume la API pública del lector y no añade reglas del formato),
- `tools/variante.py` (variantes de una variable sobre copias de escenas para el juez: edición textual de la copia con todo lo demás byte a byte, sin crear,
  recalcular ni copiar firmas, y lectura de valores solo con la API pública del lector; no añade reglas del formato),
- sus pruebas (`tests/**`) y los fixtures sintéticos de `tests/fixtures/lector/`.

El proyecto que consume este paquete (pegcraft: horneado, compilador, visores) **no se presenta como sala limpia por este documento**; su procedencia no se
declara aquí. Ver también `NOTICE`.

## Método

1. **Fuentes permitidas.** Solo tres: (a) observación de archivos propios del estudio (la estructura XML, contada y medida con scripts propios);
   (b) medición en Harmony como caja negra, sobre escenas sintéticas; (c) convenciones de compatibilidad, declaradas como tales y no como verdad del
   formato. No se consulta código ni documentación de terceros, ni material del fabricante del programa, ni se ejecuta ni lee otro lector del formato.
2. **Jerarquía de verdad.** Medición en Harmony > observación de archivos propios > convención de compatibilidad. Cuando una convención de compatibilidad
   contradice una medición, la medición manda en el modo `harmony` y la convención se conserva, rotulada, en el modo por omisión.
3. **Cada hecho con su fuente.** Todo hecho del formato que el código asume lleva su identificador. En el código solo se citan identificadores,
   nunca nombres de escenas ni de personajes.
4. **Los atributos.** Los atributos se guardan como texto y se convierten según su uso (número, booleano, lista, enlace a columna). La lista de atributos
   y sus formas de valor sale de un censo propio de atributos sobre escenas del estudio (clases de atributo, valores y tipos de nodo en que aparecen);
   lo dudoso se mide en Harmony con escenas sintéticas.
5. **Pruebas sintéticas.** Ninguna escena de producción entra al repositorio. Los fixtures los genera `sintetico/generador.py` desde una
   especificación JSON, con nombres inventados, sin rutas absolutas, sin `metas`/firmas y de menos de 200 KB. Excepción declarada: `tests/fixtures/lector/harmony/` guarda tres escenas que **escribió Harmony** (R15, R16, R19: la red de nodos con deformadores no la sabe emitir el generador), sin el bloque `metas` y sin firma, con su `.medicion.json`. El generador es determinista
   (`--verificar` regenera byte a byte). Los valores esperados (`*.esperado.json`) declaran su origen: `regla` o
   `harmony` (sección `medicion`). La etiqueta histórica `paridad` (convención de compatibilidad) se retiró con el modo (ver «Modos del evaluador»).
6. **Tolerancias por clase.** Exacto: textos, grafo, cables, orden, dibujo, apagado, padre, cadena. Canales y Z: <= 1e-6 en cuadros de llave y <= 1e-4
   entre llaves. Matriz: <= 2e-5 en estático y <= 1e-3 entre llaves. Las mediciones en Harmony tienen un error de lectura de ~5e-6 (matriz) y 3,4e-5
   campos (Z, que Harmony cuantiza).
7. **Mediciones: se edita una escena vacía del usuario.** Toda escena que se abre en Harmony se obtiene **editando una copia de una escena vacía creada
   y guardada por el usuario**: se insertan o cambian nodos, enlaces, columnas y elementos dentro de su XML, y todo lo demás se conserva byte a byte
   (también cualquier firma o metadato, como dato opaco). La herramienta nunca crea, recalcula, interpreta ni copia una firma de un archivo a otro.
   Para los `.tvg`, que llevan una firma sobre el contenido, cualquier dibujo nuevo o cambiado lo produce el Harmony del usuario.
8. **Dependencia en un solo sentido.** Este código no incorpora ni importa código de otros proyectos; otros proyectos pueden usarlo como dependencia.
   Un fallo hallado al usarlo se reporta como comportamiento (escena, valor esperado, valor obtenido), nunca como código ajeno.

### Modos del evaluador

- **`harmony` (el único, por omisión):** medido en Harmony sobre escenas sintéticas. PEG apagado = identidad (no transforma ni suma su Z, tampoco en
  `volcar_peg`; A8-02); sesgo `K(θ)`; composición en espacio de matriz y devolución en campos con `F = D⁻¹·M·D`. Se prueba contra los fixtures medidos
  (sección `medicion`). Desde el paso 3a suma dos reglas medidas: el pivote implícito del READ en métricas no estándar (C02) y las columnas que Harmony no
  evalúa (C01).
- **Retirado: el modo `paridad`** (30-11-2026, etiqueta git `antes-del-retiro-paridad`). Era el de compatibilidad con el horneador anterior de pegcraft, ya
  retirado: la matriz en campos sin compensar el aspecto (A7b-02), el sesgo sin aplicar a la matriz (R4), el PEG apagado contado en la cadena y en la Z
  (R7, P45; la opción `peg_apagado="cuenta"` y la variable de entorno `PEGCRAFT_PEG_APAGADO`), el adaptador `lector/compat.py` y la regla A2-03 de
  `resumen`. `Evaluador(escena, modo="paridad")` da un error que lo dice. Los valores de los fixtures `c*.esperado.json` que solo existían en ese modo
  (etiqueta `paridad`) no se pasaron a `harmony` por no estar medidos en Harmony: ver «Lo que no está respaldado».

### Tipos de fuente (columna «Fuente» de las tablas)

| Clave | Tipo |
|---|---|
| **Obs** | observación de archivos propios (estructura XML y recuentos sobre escenas del estudio) |
| **Harmony** | medición en Harmony como caja negra sobre escenas sintéticas editadas desde una escena vacía del usuario |
| **Harmony (render)** | medición contra renders de Harmony ya existentes de planos reales (mp4 de layout), comparando la imagen horneada con la de Harmony (`px_ok`); lo midió pegcraft (13-11-2026) y se registra aquí con el plano testigo y la cifra de su mensaje de commit. No son escenas sintéticas. Desde el paso 5f (30-11-2026) ninguna regla la conserva: R14, la última, se midió con escenas sintéticas (la fila queda solo para leer las notas históricas) |
| **Compat** | convención de compatibilidad (no medida, o contradicha por una medición; el modo `paridad`, que las agrupaba, se retiró) |

## Hechos citados en el código

### Estructura del archivo

| ID | Hecho | Fuente |
|---|---|---|
| P01 | Raíz `<project source version build creator>` con hijos `elements, options, timelineMarkers, scenes, symbols, timeline, metas` | Obs |
| P02 | `options/metrics`: `unitAspectRatioX/Y`, `numberOfUnitsX/Y/Z` (por omisión 4, 3, 24, 24, 12). **Medido el 30-11-2026** (Harmony 24.0.2 `-batch`, fixture `c21_sin_metrics`: escena sintética sobre una copia de la escena vacía del usuario, `resolution 1920,1080`): con la etiqueta `<metrics>` quitada, `scene.unitsAspectRatioX/Y` y `numberOfUnitsX/Y/Z` devuelven 4, 3, 24, 24, 12, y el render del cuadro 1 es idéntico byte a byte (mismo SHA-256) al de la escena con `<metrics 4:3 24 24 12>` explícito. Cada campo importa: 16:9, `numberOfUnitsX`=30, `numberOfUnitsY`=30 y `numberOfUnitsZ`=6 cambian la matriz (K) y el render. Una escena 16:9 (resolución) sin `metrics` usa 4:3. Pruebas: `test_medido_sintetico.py::P02MetricasPorOmision` | Harmony |
| P03 | `options/framerate`, `pixelPerModelUnitForVectorLayers` y `resolution` | Obs |
| P04 | `scenes/scene@{name,id,nbframes,startFrame,stopFrame}`; el número de fotogramas es `nbframes` | Obs |
| P05 | Hijos de `scene`: `columns, options, rootgroup, unconnectedComposite, timelineOrderer` | Obs |
| P06 | `rootgroup` y `group` contienen `options, nodeslist, linkedlist`; `group` añade `attrs` y a veces `backdrops` | Obs |
| P07 | `module@{type,name,pos,publishUnderTab}`; `pos="x,y,n"` | Obs |
| P08 | Un grupo es `<group name pos>` sin atributo `type`; el lector lo tipifica `GROUP` | Obs |
| P09 | `link@{in,out}` con `inport`/`outport` opcionales (0 si faltan) | Obs |
| P10 | Los enlaces nombran nodos por nombre dentro del grupo que los contiene | Obs |
| P11 | La salida k de un grupo es la fuente de la entrada k de su `MULTIPORT_OUT`; la entrada del grupo alimenta al nodo conectado a su `MULTIPORT_IN`; vale anidado | Obs |
| P12 | La salida de un grupo se identifica por **tipo** `MULTIPORT_OUT`, no por nombre (hay nodos con el mismo nombre en grupos distintos) | Obs |
| P14 | Apagado = `options/disabled@val="true"` (módulo o grupo) | Obs |
| P15 | Herencia del apagado de un grupo a sus hijos: no se sabía por observación; se midió en Harmony (A4-04, A7b-04) | Obs + Harmony |
| P16 | Tipos de columna presentes en escenas del estudio: 0 (exposición), 1 (sonido), 2 (trayectoria 3D), 3 (función), 10 (script/controlador) | Obs |
| P17 | Columna tipo 3: `<step>`, `<points version="2"><pt constSeg x yLocal y ...>`; `x` puede ser lista o rangos (`"1-2,82,91-97"`); los `pt` no vienen ordenados | Obs |
| P18 | Columna tipo 0: `<elementSeq exposures val id>`; `id` es el id del **elemento**, no de la columna | Obs |
| P19 | Columna tipo 2: `infoX/Y/Z/Velocity`, `path3D@{useVeloX,Y,Z,constantZ}` con `pt@{val="x,y,z",lockedInTime}` y `<velocity type="3">` anidada | Obs |
| P20 | `elements/element@{id,elementName,elementFolder,...}` con `drawings/dwg@name`; un READ obtiene su dibujo de la columna del atributo `drawing/element@col` | Obs |
| P21 | Un atributo animado lleva `col="..."` en su propio elemento; el `val` es el valor de reposo | Obs |
| P22 | La posición animada de un PEG va en `position/attr3dpath@col` (columna tipo 2) si `position/separate="false"` | Obs |
| P23 | `angle` y `rotation/anglez` apuntan a la misma columna | Obs |
| P24 | Existen `scale/separate`, `rotation/separate`, `position/separate`; `scale/inFields` es siempre `false` | Obs |
| P25 | Los valores de atributo pueden contener saltos de línea, crudos o como `&#10;` | Obs |
| P26 | La firma `checksumValidation` es opaca y no hace falta para leer | Obs |
| EL01 | **Ruta del `.tvg` de un dibujo.** El archivo es `elements/<elementFolder>/<elementName>-<dibujo>.tvg` (la carpeta y el nombre del elemento, de `elements/element@{elementFolder,elementName}`); no `<carpeta>/<carpeta>-<dibujo>.tvg`. Las dos coinciden casi siempre; no coinciden en elementos como `elementName="Drawing"` con `elementFolder="Drawing.2"`, y el lector antiguo daba su dibujo por ausente (en una escena real, arreglar el nombre hizo aparecer un grupo de 20 formas). `DibujoRef.ruta_relativa` usa ahora carpeta + nombre; si ese archivo no existe junto a la escena y sí existe la ruta antigua, usa la antigua y lo dice en `DibujoRef.aviso`. **Observado** en la tabla de elementos de escenas propias (entrega de la sala de medición, `residuos/entrega`, tabla `scene.elementTable`); **falta confirmarlo en Harmony** con una escena sintética (un elemento con carpeta distinta del nombre, un dibujo creado por Harmony y mirar dónde lo escribe). Pruebas: `test_el01.py`, fixture `c33_elemento_carpeta_distinta` | Obs |

### Columnas

| ID | Hecho | Fuente |
|---|---|---|
| P30 | Exposición: cada cuadro nombrado muestra su dibujo y los demás nada (sin sostenido); reglas de solape en orden de archivo; un `elementSeq` con id de elemento inexistente se ignora | Harmony |
| DX01 | Columnas de dibujo (tipo 0) con el mismo `name`: Harmony usa solo la PRIMERA del archivo para todos los READ que citan ese nombre; las demás se ignoran por completo (no se mezclan exposiciones: un cuadro que la primera no cubre queda vacío aunque otra homónima lo cubra) y el id del elemento no importa. Dos nombres distintos sobre el mismo elemento son independientes. No se midió si mayúsculas o espacios igualan nombres. Antes ganaba la última. Se aplica en `columnas.Columnas` y en el índice de `Escena` (`elemento_de_columna`, `n_columnas_de_dibujo`); las columnas repetidas de otro tipo conservan «gana la última». Medición en Harmony sobre escena sintética, Sala A. Pruebas: `test_dx01.py`, fixture `dx01/dx01_columna_repetida` | Harmony |
| P31 | Bézier `corner`: cúbica en (cuadro, valor) con manijas guardadas relativas (ausentes = 0); `constSeg` = escalón; fuera de rango vale el extremo | Harmony |
| P32 | `straight` y `smooth` evalúan igual: alinear manijas en puntos interiores y recortar por tramo | Harmony |
| P33 | `yLocal` manda sobre `y` | Obs + Harmony |
| P34 | Trayectoria 3D: spline Hermite (tensión/continuidad/sesgo) muestreada en 50 pasos por tramo; avance por longitud de arco en espacio de matriz con `K = (2aX/(aY·nY), 2/nY, KX·nX/nZ)`; `velocity` = fracción de la longitud total | Harmony |
| P35 | Los `<pt>` no vienen ordenados; se ordenan por `x` | Obs |
| P36 | Las columnas de sonido (1) y de script/controlador (10) se leen como opacas, sin evaluarlas | Obs |
| A3-01 | Guardas de robustez de la trayectoria 3D: 0 puntos = (0,0,0); 1 punto = constante; dos cuerdas nulas = pesos 0,5; longitud nula = primer punto. No lanzar nunca | Compat |
| A3-02 | Existen columnas tipo 2 sin `path3D` y `path3D` sin puntos; se tratan como opacas | Obs |
| A4-08 | Una trayectoria con puntos repetidos no debe lanzar `ZeroDivisionError` (regresión cubierta por prueba) | Obs |
| A7b-05 | Velocity con `y` fuera de [0,1] en llaves fijas: Harmony no extrapola ni retrocede | Harmony |
| A7b-06 | Velocity con llave en el cuadro de un punto fijo: normalización por tramo; con llaves solo en los extremos, `y` es fracción de la longitud total | Harmony (parcial) |
| A7b-07 | Puntos coincidentes de una trayectoria: entre llaves avanza con la velocity por omisión; solo en la llave vale el punto | Harmony |
| A7b-08 | Harmony cambia `&` por `_` en el nombre de un nodo al abrir la escena; el texto de los atributos se conserva (LF, CRLF, entidades) | Harmony |
| A7b-09 | Harmony abre sin rechazo las 20 escenas sintéticas de medición (BOM, trayectorias de un punto o de puntos coincidentes) y conserva nodos, cables y marcas de apagado | Harmony |
| A7b-10 | Sesgo animado y cadenas de dos PEG con traslación, pivote, rotación, escala no uniforme, sesgo y offset de READ: el modelo del modo `harmony` coincide con error 0 | Harmony |

### Evaluación de escena

| ID | Hecho | Fuente |
|---|---|---|
| P40 | Convención de matriz `[[a,b,tx],[c,d,ty]]`, `x' = a·x + b·y + tx`; rotación `anglez` antihoraria en grados; traslación en campos | Compat |
| P41 | Matriz local de un PEG con sesgo 0: `T(pos)·T(pivote)·R(anglez)·S(sx,sy)·T(−pivote)` | Compat |
| P42 | Matriz mundo = producto de las matrices locales de los PEG aguas arriba por el puerto 0; `CurveModule`, `OffsetModule`, `AutoPatchModule`, grupos y `MULTIPORT_*` no la cambian | Compat |
| P43 | La cadena a través de constraints, conmutadores y controladores no está medida; se aplica la convención de R5 | Compat |
| P44 | Z de un READ = suma de `posicion.z` de los PEG de su cadena | Compat |
| P45 | (Retirada) Un PEG apagado contaba en la suma de Z en el modo `paridad`; Harmony lo trata como identidad (A4-01, A8-02) y es la única regla del lector | Harmony |
| P46 | `offset.z` del propio READ y `translate.z` de un `StaticConstraint` suman a la Z (A4-03 para el READ) | Compat + Harmony |
| P48 | `padre` es el grupo contenedor sin `Top` (`"G/H"`), `None` en la raíz | Obs |
| P49 | El orden de `nodos(f)` es el preorden de documento | Obs |
| P52 | `atributo` devuelve el texto crudo de `val` sin evaluar la columna | Obs |
| P53 | `MULTIPORT_IN`/`MULTIPORT_OUT` llevan `<ports><port idx type="IMAGE|PEG"/>` con un `port` por puerto declarado, haya cable o no | Obs |
| A2-01 | `backdrop@topLeft` y `@bottomRight` son `"x,y"`; un nodo está «en» el backdrop si su `pos` cae dentro del rectángulo, bordes incluidos | Obs |
| A2-03 | (Retirada) `resumen.composites` contaba todo tipo que contiene «COMPOSITE» (incluía los de deformación); ahora cuenta solo los nodos de tipo `COMPOSITE` | Obs |
| A2-06 | Un `group` puede traer `options/disabled@val="true"`, igual que un módulo | Obs |
| A4-01 | Un PEG con marca propia de apagado es identidad: no transforma ni suma Z | Harmony |
| A4-02 | `getMatrix` está en espacio de matriz: posición, offset y pivote se escalan por `K=(KX,KY,KZ)` antes de componer; en campos, `F = D⁻¹·M·D`, `D=diag(KX,KY,KZ,1)` | Harmony |
| A4-03 | El READ aplica `T(offset)·T(piv)·R·S·T(−piv)` a la derecha de la cadena; `offset.z` suma a la Z | Harmony |
| A4-04 | Un grupo apagado impide dibujar los READ de dentro, pero no cambia ninguna matriz; `apagado_efectivo` (propio o de un grupo ascendente) solo decide el dibujo | Harmony |
| A4-05 | Sesgo: `K(θ)=[[1, sin θ],[0, cos θ]]`, orden `R·K·S`; el READ sesga igual que un PEG | Harmony |
| A6-01 | Apilado: dos Z que difieren en menos de `TOL_Z = 6e-6` son la misma Z (el horneado compara contra Z redondeadas) | Compat |
| A6-02 | El volcado de un PEG de cámara se redondea a 5 decimales para que un ruido de 3e-7 siga contando como identidad | Compat |
| A7-01 | Un enlace se escribe `link out=<origen> in=<destino> [inport] [outport]`; se omiten los puertos 0 | Obs |
| A7b-01 | La traslación `tx, ty, z` de un PEG sin padre ni pivote es su posición en campos tal cual, con `F = D⁻¹·M·D` | Harmony |
| A7b-02 | La matriz del modo `paridad` (sin compensar el aspecto), retirado, difería de la de Harmony cuando hay rotación; coincidían sin rotación | Harmony |
| A7b-03 | PEG apagado = identidad también en otra escena (confirma A4-01); el READ se dibuja | Harmony |
| A7b-04 | Grupos apagados anidados: un READ no se dibuja si cualquier grupo ascendente está apagado | Harmony |

#### Reglas medidas por pegcraft (13-11-2026), respaldadas el 30-11-2026 con escenas sintéticas

Cada regla de esta tabla nació de una comparación contra renders de planos reales (`px_ok`, 13-11-2026). Esas cifras ya **no son la fuente**: el 30-11-2026 se midieron en Harmony con escenas sintéticas (fixtures `c21` a `c29` y `harmony/`), y la fuente de cada fila es esa medición. El texto original de cada fila (con sus cifras) se conserva debajo de la tabla como nota histórica.

Evidencia histórica (nota, ya no es la fuente): cifras de los mensajes de commit de pegcraft (`e400ae5`, `9a27012`, `b5ea0af`, `e054c04`, `176f83e`, `dd1e1e6`, `7847f67`) y de su `docs/semantica-nodos-harmony.md` (§ PEG apagado, §19). Cifras = fracción de píxeles que coinciden con Harmony (`px_ok`), antes -> después.

| ID | Hecho | Fuente |
|---|---|---|
| A8-01 | **Sin tope de READ.** Pedir como mucho 500 READ (`dibujos_de_reads`) o 2000 nodos (`nodos`) recortaba en silencio las escenas con más READ. El adaptador `compat` (retirado después) ya no los ponía (`MAX_NODOS = MAX_READS = None`; `max=` sigue disponible en `Evaluador.nodos` y `dibujos_de_reads`). **Medido el 30-11-2026** (Harmony 24.0.2): una escena sintética con 778 READ y otra con 2105 (cuadrícula, un dibujo y una columna por READ, todos a un mismo Composite) se abren y se guardan con todos sus READ, y los 778 / 2105 se dibujan en el render del cuadro 1 (una mancha por celda, sin celdas de más: 778/778 y 2105/2105). Harmony no tiene tope de READ en estas cifras; la prueba del lector es que devuelva los 778 y los 2105. La escena se arma en la prueba con el generador (la de 2105 pesa ~6 MB: no se versiona; su medición está en `tests/fixtures/lector/mediciones/A8-01.medicion.json`). Pruebas: `test_medido_sintetico.py::A801SinTopeDeRead` | Harmony |
| A8-02 | **PEG apagado = identidad**, también el PEG de cámara: no aplica posición, escala, rotación ni Z, y `volcar_peg` devuelve la identidad. **Medido el 30-11-2026** (Harmony 24.0.2, fixtures `c22` a `c27`): (a) un READ colgado de un PEG apagado (posición 2; 1,5; 2, giro 10, escala 1,5 × 0,75) tiene la matriz de un READ sin PEG y el render es idéntico byte a byte; encendido, la matriz y el render cambian; (b) con un nodo CAMERA (`offset.z`=12) alimentado por un PEG apagado (posición 2; 1,5, giro 10, escala 1,25) el render es idéntico byte a byte al de la cámara sin PEG; encendido, cambia. Confirma A4-01/A7b-03. Disponible como `peg_apagado="identidad"` sin activar el modo `harmony`. Pruebas: `test_medido_sintetico.py::A802PegApagadoEsIdentidad` | Harmony |
| A8-03 | **Manija ausente = largo cero**: el punto de control coincide con la llave (P31). **Medido el 30-11-2026** (Harmony 24.0.2, fixture `c28_bezier_manijas`, columnas escritas en el archivo y evaluadas por Harmony, 2 llaves en los cuadros 1 y 21, y 0 a 10): con una manija dada (`rhx=7, rhy=10`) y la otra ausente, el valor de cada cuadro coincide con la cúbica de largo cero (error máximo 0,0) y se aleja 0,90 (tercio horizontal) y 0,94 (tercio sobre la recta) de las otras dos hipótesis; en el espejo (manija izquierda dada) igual. Escribir la manija con valor 0 es idéntico a no escribirla (diferencia máxima 0,0). Una manija con `rhx` y sin `rhy` es horizontal (`rhy` ausente = 0): error 0 frente a 3,1 si fuera `rhy`=`rhx`. Las absolutas (`rx, ry, lx, ly`) se ignoran al cargar: solo absolutas = recta; relativas coherentes e incoherentes con las absolutas dan los mismos valores. Pruebas: `test_medido_sintetico.py::A803_A805ManijasBezier` | Harmony |
| A8-04 | **Tramo sin manijas en ninguna de sus dos llaves = recta** (lo da P31 con ambas manijas de largo 0). **Medido el 30-11-2026** (Harmony 24.0.2, `c28_bezier_manijas`, caso z0): dos llaves sin atributos de manija dan y = 0, 0,5, 1, ... 10 en los cuadros 1..21 (lineal, error máximo contra la recta 0; el valor del cuadro 5 es 2,0); el lector da el mismo valor en todos los cuadros. Una hipótesis de tercio horizontal se aleja 0,96. Con tres llaves y una sin manijas (z12) el tramo se comporta igual. Pruebas: `test_medido_sintetico.py::A803_A805ManijasBezier::test_a804_sin_manijas_es_una_recta` | Harmony |
| A8-05 | **Bézier con manijas de llave** (`lhx/lhy/rhx/rhy` relativas, P31) en columnas de función y en la `velocity` del 3D path (P34). **Medido el 30-11-2026** (Harmony 24.0.2, `c28_bezier_manijas`): 13 columnas tipo 3 escritas con manijas propias (dos llaves con manijas en ambas, tres llaves con la del medio en ambos lados, una sola manija, etc.) coinciden con el lector (modo harmony) con error máximo 5e-07 en campos (el redondeo de lo guardado); la `velocity` de una trayectoria 3D de tres llaves con manijas de llave (4 casos) coincide con error máximo 3,3e-05 (la Z de la matriz se cuantiza a 1/65536). Cierra el límite que declaraba esta fila (columna tipo 3 con manijas propias sin caso aislado); sigue vigente el límite de P34 sobre `velocity` fuera de [0,1]. Pruebas: `test_medido_sintetico.py::A803_A805ManijasBezier::test_el_lector_coincide_con_harmony_en_los_17_casos` | Harmony |
| A8-06 | **Orden de empates de Z (no medido)**: la Z del lector es la suma exacta; la comparación con `TOL_Z = 6e-6` (A6-01) la hace quien apila, no el lector, y ningún orden está medido contra Harmony (2 cuadros del banco difieren: caso-Z1 f40 y caso-Z2 f20, según el informe A6) | Compat |
| A8-07 | **Columna de función SIN puntos (`<noFrames/>`) en un atributo con `val`: manda el `val` del atributo**, no el 0 de la columna (`ColFuncion.valor` sigue dando 0 como guarda de la API; `ColFuncion.vacia` lo avisa y el evaluador cae al `val`/`defaultValue`). Era una regresión: el 0 pisaba escala 1 (matriz cero) y giros estáticos. **Medido el 30-11-2026** (Harmony 24.0.2, fixture `c29_columna_vacia_con_val`, PEG con la columna vacía asignada): giro `anglez` val=5,034 con columna vacía (con `<noFrames/>` o solo `<points/>` vacío) = 5,034 grados desde la matriz y 5,0340 en el texto del atributo, igual que sin columna; escala `x` val=2 con columna vacía = 2; posición `x` val=3 (separate) con columna vacía = 3. Control: una columna con UN punto en el cuadro 1 con y=0 SÍ manda (giro 0). El lector (modo harmony) coincide en los ocho casos. Pruebas: `test_evaluar.py::test_columna_sin_puntos_cae_al_val_del_atributo`, `test_medido_sintetico.py::A807ColumnaVaciaManda_El_val` | Harmony |
| C02 | **Pivote implícito del READ en métricas no estándar.** `getMatrix` de un READ incluye un pivote horizontal implícito de `c_x` campos además del `pivot` del atributo: `c_x = 16·aY/aX − 12·nX/nY` (campos, eje x; 0 con 4:3, 24, 24, 12; no depende de `nZ`). Matriz del READ = `T(off·K)·T((piv + (c_x, 0))·K)·R·Ksk·S·T(−(piv + (c_x, 0))·K)`; el PEG no lo tiene. Efecto en la matriz: `tx = c_x·(1 − s)` campos (con giro, también `ty`); con escala 1 y sin giro la matriz no cambia. **Medido el 30-11-2026** (Harmony 24.0.2 `-batch`, `node.getMatrix`): el pivote que devuelve Harmony coincide con la fórmula a 1e-5 en 19 combinaciones de `<metrics>` (aspecto 4:3, 16:9, 1:1, 2:1, 3:2; `nX` 12..48; `nY` 12..36; `nZ` 6..24); las matrices de READ y PEG con escala, giro, pivote y offset (fixtures `c30_read_metricas_16_9` y `c31_read_metricas_ny30`) coinciden con el modo `harmony` con error ≤ 1e-5 (antes: diferencia exacta de `c_x·(1 − s)` en `tx`). Solo el modo `harmony`; `paridad` no cambia. El dibujo del READ sale además desplazado `c_x` campos en x en el render, sin escala ni giro: eso no es de la matriz y lo aplica quien dibuja (ver «Reglas medidas para el horneado»). Entrega del paso 3a, `camara/regla_C02.md`. Pruebas: `test_paso3a.py::C02PivoteImplicitoDelRead` | Harmony |
| C01 | **Columnas que Harmony no evalúa** (trampa 1 de la regla C01): el **pivote de un PEG** y **todo atributo de un nodo CAMERA** con columna valen su `val` (la columna se ignora); la posición, la escala, el giro, el sesgo y la Z de un PEG sí se animan por columna. **Medido el 30-11-2026** (Harmony 24.0.2, render de las series `c01`..`c04c` y `c09`..`c15` de la entrega del paso 3a: los marcadores no siguen la columna de pivote ni la de los atributos de la cámara). En modo `harmony` el lector (`canales`, `valor`, `atributos`, matriz) usa el `val`; en `paridad` sigue R1. No medido: la columna de pivote de un READ (el lector la sigue evaluando). La medición fue por render, no por `getMatrix`: el fixture `c32_columnas_no_evaluadas` queda con `medicion` pendiente. Pruebas: `test_paso3a.py::C01ColumnasQueHarmonyNoEvalua` | Harmony |

Texto original de las filas A8 (13-11-2026; nota histórica, no es fuente; las cifras son `px_ok` contra renders de planos reales):

- **A8-01**: **Sin tope de READ.** Pedir como mucho 500 READ (`dibujos_de_reads`) o 2000 nodos (`nodos`) recortaba en silencio las escenas con más READ. El adaptador `compat` (retirado después) ya no los ponía (`MAX_NODOS = MAX_READS = None`; `max=` sigue disponible en `Evaluador.nodos` y `dibujos_de_reads`). Testigo: escena real de 778 READ, 0,257 -> 0,984. Prueba sintética con 778 y 2105 READ (fuente de entonces: comparación con render real)
- **A8-02**: **PEG apagado = identidad**, también el PEG de cámara: no aplica posición, escala, rotación ni Z, y `volcar_peg` devuelve la identidad. Testigos: escena-A (`CharA-P-P` x=-4,75 y `CharB-P-P` x=+3,67 apagados) 0,44 -> 0,984; escena-B 0,642 -> 0,978 (`CharB-P-P`); cámara apagada escena-C 0,635 -> 0,977 y escena-D 0,532 -> 0,615 (le queda otra causa); control escena-E 0,999 sin cambio. Confirma A4-01/A7b-03 (sintéticas) sobre planos reales. Disponible como `peg_apagado="identidad"` sin activar el modo `harmony` (fuente de entonces: comparación con render real + Harmony)
- **A8-03**: **Manija ausente = largo cero**: el punto de control coincide con la llave (P31). Cifras con largo cero / a un tercio horizontal / a un tercio sobre la recta: escena-E 0,9992 / 0,9826 / 0,9922; escena-F 0,9991 / 0,9347 / 0,9767; escena-G 0,9947 / 0,9233 / 0,9665. Manija presente sin valor: horizontal (escena-H: `rx`=3,05, `lx`=19,45) (fuente de entonces: comparación con render real)
- **A8-04**: **Tramo sin manijas en ninguna de sus dos llaves = recta** (lo da P31 con ambas manijas de largo 0; el PCHIP del motor anterior metía una entrada suave que Harmony no hace). Testigo: cámara de escena-I (escrita sin manijas, 0 de 44.704 `<pt>`), cuadros 41-82: 0,51-0,53 -> 0,956-0,960. Prueba en `test_reglas.py` (fuente de entonces: comparación con render real)
- **A8-05**: **Bézier con manijas de llave** (`lx/ly/rx/ry` absolutas en pegcraft = `lhx/lhy/rhx/rhy` relativas aquí, P31) en columnas de función y en la `velocity` del 3D path (P34). Testigo: cámara de escena-H, cuadro 21: 0,738 -> 0,9885. Cifras agregadas: 12 planos de control (96 cuadros) 0,9332 -> 0,9802, 31 mejoran y 0 empeoran; banco (36 cuadros) 0,9934 sin cambio. Límite declarado: todos los casos medidos son la `velocity` de una cámara; las columnas tipo 3 con manijas propias usan la misma fórmula sin caso aislado medido (fuente de entonces: comparación con render real; columna tipo 3 sin medir aislada)
- **A8-07**: **Columna de función SIN puntos (`<noFrames/>`) en un atributo con `val`: manda el `val` del atributo**, no el 0 de la columna (`ColFuncion.valor` sigue dando 0 como guarda de la API; `ColFuncion.vacia` lo avisa y el evaluador cae al `val`/`defaultValue`). Era una regresión: el 0 pisaba escala 1 (matriz cero) y giros estáticos. La guarda «sin puntos: 0» (A3-01/P31) nunca se midió contra Harmony; la medida es esta. Testigos (PNG sin pérdida de Harmony, 40 cuadros de validación): escena-H f9 0,808 -> 0,992 (giro `anglez` val=5,034 con columna vacía); escena-J f18 0,814 -> 0,866 y f30 0,816 -> 0,869; escena-D f1/f13/f26 0,626/0,612/0,611 -> 0,645/0,632/0,631 (escala val=1 con columna vacía); escena-K f103 +0,007. Efecto colateral medido: escena-L f1 0,973 -> 0,963 (-0,010) sin causa investigada. Banco 36 cuadros 0,9934 sin cambio, ningún cuadro baja. Pruebas: `test_evaluar.py::test_columna_sin_puntos_cae_al_val_del_atributo` (fuente de entonces: comparación con render real)

### Reglas de evaluación R1-R12

| ID | Regla | Fuente |
|---|---|---|
| R1 | Valor de un atributo: columna (`col`) si existe; si no `val`; si no `defaultValue`. En columnas tipo 3, `yLocal` primero | Obs (P21, P33) |
| R2 | Columnas: exposición sin sostenido; Bézier corner/straight/smooth; trayectoria 3D de 50 pasos con guardas | Harmony + Compat (A3-01) |
| R3 | Canales del PEG: posición de `attr3dpath` si `position/separate="false"`, si no `position/x|y|z`; escala `scale/x|y`; rotación `rotation/anglez`; sesgo `skew`; pivote `pivot/x|y` | Obs (P21-P24) |
| R4 | Matriz local del PEG = `T(pos)·T(piv)·R·K·S·T(−piv)` (A4-05; con sesgo 0, `R·S`). (Retirada la convención que ignoraba el sesgo, con aviso) | Harmony |
| R5 | Matriz mundo = producto aguas arriba por el puerto 0; transparentes: `CurveModule`, `OffsetModule`, `AutoPatchModule`, `GROUP`, `MULTIPORT_*`, `PointConstraint2` (salvo cuando actúa: R14), `TransformationSwitch`; `StaticConstraint` = matriz estática; la cadena se corta si llega por otro `READ` o por un `COMPOSITE` | Compat |
| R6 | El READ aplica su transformación propia a la derecha de la cadena | Compat; medido en A4-03 |
| R7 | Z = suma de `posicion.z` de los PEG de la cadena (los apagados no suman, A8-02) + `translate.z` de `StaticConstraint` + `offset.z` del READ; 0 si la cadena se corta | Compat + Harmony |
| R8 | `apagado` = bandera propia; `apagado_efectivo` aparte | Obs (P14) |
| R9 | `padre` = grupo contenedor sin `Top` | Obs (P48) |
| R10 | Orden de `nodos(f)` = preorden de documento | Obs (P49) |
| R11 | Dibujo: `drawing/element@col` → exposición → elemento por `id`; sin dibujo se omite con `solo_con_dibujo`; el archivo es `<carpeta>/<nombre>-<dibujo>.tvg` (EL01) | Obs (P18, P20, P30, EL01) |
| R12 | `invertido` no se calcula; `avisos` no forman parte de las comparaciones | Compat |
| R13 | `Evaluador.cruzados(ruta)`: los nodos que la cadena de R5 atraviesa sin aplicar (todo salvo `PEG`, `StaticConstraint`, `GROUP` y `MULTIPORT_*`), hasta el final, el corte o un ciclo. Solo expone R5; no interpreta qué hace cada nodo. Sirve para saber qué matrices pueden estar incompletas (deformadores, constraints): en el censo del 14-11-2026, `DeformationCompositeModule` aparece 4 185 veces en cadenas de READ. Pruebas: `test_evaluar.py::test_transparentes_se_cruzan`, `test_cruzados_desconocido_si_estructura_no_y_corte` | Compat |
| R14 | **`PointConstraint2` (Two-Points Constraint): medido y modelado el 30-11-2026** (Harmony 24.0.2 `-batch`, escena sintética hecha por la API; `tests/fixtures/lector/mediciones/R14.medicion.json`, 85 filas en 15 series). El nodo toma como puntos los **pivotes** (`pivot/x|y`) de sus dos PEG de entrada, estira y gira el dibujo entre ellos, y **`getMatrix` del READ ya incluye su efecto**: la matriz de R5 NO es la de Harmony cuando el nodo actúa. Ley (`lector/restriccion.py::ley_dos_puntos`), en el espacio del padre de la entrada primaria (`primaryport` = RIGHT: la entrada 0; LEFT: la 1; sin el atributo, RIGHT): `P` = matriz de todo lo que hay por encima de la primaria, `E` = matriz propia de una entrada = `T(pos)·T(piv)·R·S·T(−piv)`, `q` = pivotes de las entradas sin mover; `p_prim = E_prim·q_prim`, `p_otra = P⁻¹·(cadena COMPLETA de la otra)·q_otra`; `u = q_otra − q_prim`, `v = p_otra − p_prim`, `s = |v|/|u|`, `ang = ∠v − ∠u`; `k = clamp(1 + volumemod/100·(1/s − 1), volumemin/100, volumemax/100)` (escala del eje perpendicular); `A = R(ang)·(s·uh·uhᵀ + k·up·upᵀ)`; `T(x) = p_prim + A·(x − q_prim)`; salida (matriz del PEG hijo y del READ) = `P·T`. `Evaluador._mundo` la aplica (`_pc2_calc`): un READ cuya cadena cruza un `PointConstraint2` que actúa lleva esa matriz en lugar de la de R5 (los giros y escalas de una entrada sobre su propio pivote no mueven el punto, S2; un padre que se mueve multiplica por fuera, S3; con dos padres, la otra entrada se expresa en el espacio del padre de la primaria, S5/S7). `pc2_activo(ruta, f)`: la ley es aplicable y su matriz difiere de la de R5; con `active` = 0, apagado, o con los dos pivotes de entrada en el mismo lugar (segmento de reposo de largo cero: el nodo no hace nada, y es la causa de que las 9 redes de la primera medición «no actuaran») es falso. Error en las 85 filas: A ≤ 5e-5 y t ≤ 0,005 px (la entrega pide 4 decimales y 0,01 px); render, 8 casos, ≤ 1,85 px de caja (borde antialias, medido por Sala A). `volumemod`, `volumemin`, `volumemax`, `primaryport` y `transformtype` (TRANSFORM = TRANSLATE en 2D) están medidos: por eso no hay un aviso aparte por «volumemin/volumemax fuera del valor por omisión». **Sin cerrar, con aviso `(R14)` en cada READ afectado:** `active` entre 0 y 100 (no se aplica: la entrega solo da una aproximación, error de matriz ≤ 0,034; queda la matriz de R5), `smooth`, `balance`, `skewcontrol`, `stretchmax` y `stretchmin` distintos de 0 (la ley se aplica y puede no valer), Z distinta de 0 en las entradas (3D y `flattentype`), una entrada sin cable, sin matriz o con matriz singular. Atributos ausentes: `volumemod` 75, `volumemin` 25, `volumemax` 200 (los de un rig; no es el valor por omisión de Harmony), `active` 100. Los nombres de las etiquetas son los de la API en minúscula; no se cotejaron con un `.xstage` escrito por Harmony. **Corrige** el texto anterior de R14: «la matriz sigue siendo la de R5» (falso cuando actúa), la condición «la matriz mundo de la entrada 1 difiere de la de la 0» (lo que decide es el segmento entre los pivotes) y «CUÁNTO mueve no está medido» (medido). R13 sigue listando al nodo en `cruzados` (lo cruza por el puerto 0), pero su efecto ya está en la matriz. Pruebas: `test_medido_sintetico.py::R14PointConstraint2` (las 85 filas), `test_evaluar.py::test_pc2_activo_segun_sus_dos_entradas` | Harmony |
| R15 | **`KinematicOutputModule` no es transparente.** Cada READ cuya cadena lo cruza lleva el aviso «KinematicOutputModule no aplicado» en todos los cuadros. **Medido el 30-11-2026** (Harmony 24.0.2, fixture `r15_kinematic_output`: PEG en (2; 1) → OffsetModule (`offset.X` 4, reposo 1) → CurveModule (`offset.X` 9, reposo 6) → DeformationCompositeModule → KinematicOutputModule → PEG → READ de la «cabeza»): con el nodo encendido, la matriz del READ de la cabeza tiene `tx` = 8 campos (la del PEG de origen, 2, más 3 del Offset y 3 de la Curve respecto de su reposo) y el dibujo se traslada 360 px, rígido, sin deformarse; con el Offset en su reposo (`offset.X`=1) la traslación es 5 (2 + 3 de la Curve). Con el nodo apagado, o sin el nodo, la matriz vuelve a la del PEG de origen (2) y el dibujo de la cabeza se deforma con la cadena igual que el del cuerpo. **Corrección (30-11-2026):** el texto anterior decía que «la matriz sigue siendo la de R5»; con el nodo encendido es falso para la matriz de Harmony: incluye la transformación del extremo de la cadena de deformación (aquí, la suma de los desplazamientos de Offset y Curve respecto de su reposo, 6 campos). El lector NO la calcula (R5 da 2): cruza el nodo, lo avisa y deja el cálculo a quien dibuja (decisión del 14-11-2026, R16); lo que cambia es el texto, no el código ni el modo `paridad`. Una lectura que cruce el nodo sin aplicarlo deja la cabeza 6 campos (360 px) fuera de lugar en esta red. Límite: una sola red (Offset + Curve, solo traslación en x); la fórmula general (orientación, estiramiento) no está medida. Pruebas: `test_evaluar.py::test_kinematic_output_avisa`, `test_medido_sintetico.py::R15KinematicOutput` | Harmony |
| R16 | **`CurveModule` y `OffsetModule` deforman la forma del dibujo y no se aplican** (sightread es un lector: entrega la matriz de R5 y avisa; el cálculo de deformaciones lo hace quien dibuja, decisión del 14-11-2026). Cada READ cuya cadena cruza alguno lleva UN aviso «deformación de la forma no aplicada» con cuántos cruza y el más cercano. **Medido el 30-11-2026** (Harmony 24.0.2, fixture `r16_curva_offset`: PEG → OffsetModule → CurveModule → DeformationCompositeModule → READ): el render cambia (con `offset.X` del Offset 4 contra su reposo 1, el dibujo se corre 180 px = 3 campos; con `orientation`=30 se gira; con `offset.X` de la Curve 9 contra su reposo 6 la forma se estira 42 px a la derecha) pero la matriz del READ (`getMatrix`) es idéntica a la del control sin los nodos en todos los casos. Con los nodos en su valor de reposo no hay cambio; con el nodo apagado (en las cadenas con Curve: `oc_ap`, `cb_ap`) el render es idéntico al control. Un OffsetModule conectado directo al DeformationCompositeModule (sin Curve) hace desaparecer el dibujo en esta red. Nota: el lector avisa también cuando el Offset/Curve cruzado está apagado (no mira su marca de apagado). Los nodos y sus atributos se leen con `Evaluador.cruzados` y `Escena.atributo_elem`. Pruebas: `test_evaluar.py::test_deformadores_de_forma_y_sin_regla_avisan`, `test_medido_sintetico.py::R16CurveOffset` | Harmony |
| R17 | **Tipo sin regla en la cadena = aviso por nodo** («`<tipo>` sin regla, cruzado por el puerto 0»): todo lo que `cruzados` devuelve que no sea `PointConstraint2` (R14), `KinematicOutputModule` (R15), curvas/offsets (R16), `TransformationSwitch` (medido: sin cambio en escena-M) ni `AutoPatchModule`. Hoy: `DeformationCompositeModule`, `BendyBoneModule`, `FreeFormDeformation`, `DeformTransformOut`, `SubNodeAnimationFilter`, `BezierMesh` (4 300 READ). Pruebas: `test_evaluar.py::test_deformadores_de_forma_y_sin_regla_avisan` | Obs (sin medir) |
| R18 | **Datos crudos de cualquier nodo: `Evaluador.atributos(ruta, f)`** = cada hoja de `attrs` con `val`, `defaultValue` o `col`, evaluada con R1 (columna con puntos, si no `val`, si no `defaultValue`); los textos quedan como texto. Sin valores por omisión que el archivo no traiga. `entradas_mundo(ruta, f)` da la matriz mundo y la Z de la fuente de cada entrada (PointConstraint2 y otros de varias entradas). Pedido por pegcraft el 14-11-2026: sightread lee y pegcraft calcula las deformaciones. Pruebas: `test_deformadores.py` | Obs |
| R19 | **Entrada activa de un `TransformationSwitch`** (`ts_puerto`): el dibujo de su columna `drawing/element` en f se busca en las listas `transformationnames/transformationK` (`"1;2;3;"`); si está en la K, el puerto activo es K y si no, el 0; si está apagado, el 0. Observado en los archivos (escena-I, escena-N): el puerto 0 trae el PEG y el K el grupo de deformación «K», que sube hasta el mismo PEG, así que la matriz de R5 no cambia. No está medido con el juez; respaldo indirecto, medido contra el juez por pegcraft: seguir el puerto activo subió su banco de 0,9796 a 0,9843, con 36 cuadros mejores y 0 peores. Pruebas: `test_deformadores.py::test_ts_puerto_segun_el_dibujo_de_su_columna` **Medición sintética parcial del 30-11-2026** (Harmony 24.0.2, fixture `r19_transformation_switch`: `TransformationSwitch` con las listas «2;» y «3;», enlazado a la columna de dibujos 1, 2, 3, 1 en los cuadros 1-4, y tres cadenas de deformación en los puertos 0, 1 y 2): (1) CONFIRMADO: con el dibujo 1 (en ninguna lista) el READ sale por el puerto 0 (matriz con x=2); con los dibujos 2 y 3 (en listas) sale por otra entrada: la selección por pertenencia del dibujo existe. (2) NO CONCLUYENTE entre los puertos 1 y 2: los cuadros 2 y 3 dan lo mismo (matriz con x=0, el dibujo sin transformación). Hallazgo: Harmony escribió las listas en `transformation3` y `transformation4` (`size`=4, nombres de pantalla «Transformation 1» y «2»), cuyos puertos no tienen cable, y devolvió la identidad, no el puerto 0; el lector, ante un puerto K sin cable, cae al 0 (`sin_cable`). Si el índice del XML es el del puerto, esa caída al 0 no coincide con Harmony (hipótesis sin cerrar: hace falta repetir con cables en esos puertos). (3) NO CONFIRMADO «si está apagado, el 0»: con el switch «apagado» los cuadros 2 y 3 dieron lo mismo que encendido, pero `setEnable` falló en esa corrida (consta en el registro), así que no prueba nada sobre la regla. Queda `Obs`; no se cambió `ts_puerto`. Pruebas: `test_medido_sintetico.py::R19TransformationSwitch` | Obs |
| R20 | **Cadena de deformación** (`cadena_deformacion(ruta, f)`): todo lo que hay aguas arriba, de la raíz a la punta, siguiendo la entrada activa de cada `TransformationSwitch` (R19) y el puerto 0 en los demás nodos y en los apagados; cada fila trae el puerto por el que entra al nodo siguiente. Corta en un READ o COMPOSITE (R5), salvo un COMPOSITE apagado, que se cruza por su puerto 0 (convención pedida por pegcraft, sin medir aquí). `kinematic(ruta, f)` da esa cadena para un `KinematicOutputModule` y su punta, el deformador más cercano. No aplica nada. Pruebas: `test_deformadores.py` | Obs (los COMPOSITE apagados: Compat) |

### Censo de robustez (CENSO-R*)

Reglas deducidas al pasar `tools/censo.py` (la API pública sobre todos los `.xstage`, `.tvg` y `.plt` del estudio en disco, solo lectura). Cada una
viene de un archivo que el lector no podía leer; se deduce de sus bytes y se cubre con una prueba sintética. El registro de cifras y ejemplos vive
fuera del repositorio (`CENSO.md` del censo de robustez).

| ID | Hecho | Fuente |
|---|---|---|
| CENSO-R1 | `.tvg`: el byte 0 de un `TGCO` indica si siguen 6 doubles de matriz (`1`, 66 o 114 B, id en `[49:57]`) o no (`0`, 18 B: id en `[1:9]`, luego `00` y 8 × `ff`). Visto en 1 de 433 614 dibujos: un relleno de textura cuyo id es el de la entrada de textura de la paleta del propio dibujo. Otro valor del byte 0 sigue siendo `TvgIlegible`. Pruebas: `test_tvg.py::test_tgco_sin_matriz_de_18_bytes`, `test_tgco_con_byte_0_desconocido_es_ilegible` | Obs |
| CENSO-R2 | **El aviso de manijas de velocity fuera de [0,1] solo cuenta las manijas que entran en un tramo evaluado** (no `constSeg` y de largo > 0, la misma condición con que se arman los tramos). Una manija de un tramo sostenido no cambia ningún valor, así que no marca la columna como inexacta. Ningún valor cambia. Censo del 14-11-2026: de 160 309 manijas fuera de rango en 87 escenas, 159 026 estaban en tramos sostenidos (p. ej. escena testigo A, `rhy=-1,78` en un tramo `constSeg`); quedan 1 283 en 15 escenas (escena testigo B: 50 columnas; escena-C: 1). Las que quedan son chicas o actúan sobre `y` del orden de 1e-9 (escena testigo C), así que no se pidió un render al juez. Pruebas: `test_reglas.py::test_velocity_fuera_de_rango_en_tramo_sostenido_no_avisa` | Obs (censo) |

## Reglas de los lectores de dibujos y paletas (`TVG-v*`, `CENSO-n`)

El código de `tvg/` y `plt/` cita, además de los hechos de arriba, `TVG-v1`/`TVG-v0` (la especificación propia del contenedor `.tvg`) y `CENSO-n` (reglas deducidas de los bytes de dibujos propios del estudio, ver «Censo de robustez»). Su registro de cifras y ejemplos vive fuera de este repositorio
(Alcance de la sala limpia); aquí se deja, por cada identificador que el código cita, qué hecho es y de qué tipo de fuente sale, para que ninguno quede sin fila. La fuente de todas es **Obs** (observación de archivos propios, con prueba sintética en `tests/`); ninguna se midió en Harmony.
Pendiente de verificar contra el registro externo: el código de `CENSO-8`, `CENSO-21` y `CENSO-20` llama «oráculo» a la salida con la que se contrastó el contorno; este repositorio no define el término y hay que confirmar que es una exportación de Harmony (caja negra) y no otro lector.

| ID | Hecho | Fuente |
|---|---|---|
| TVG-v1 | Especificación propia del contenedor `.tvg` (§2-§4 estructura y paleta, §3.1 registros, §3.2 etiquetas, §3.5 `TGCO`, §3.7 lápiz de grosor variable, §6 interpolación del grosor por longitud de arco); el id por omisión sin entrada de paleta se pinta negro opaco | Obs |
| TVG-v0 | Variante anterior del contenedor: registro = etiqueta + `u32` largo + cuerpo (§7.2) | Obs |
| CENSO-2 | `TGCO` de 114 B: el id también está en `[49:57]` (el de 66 B lo trae 17 B antes del final) | Obs |
| CENSO-3 | Las etiquetas de arte en mayúsculas (`TUAA`...) siguen la misma gramática que las minúsculas | Obs |
| CENSO-8 | Lápiz de grosor variable (`tGTB`): polígono cerrado con el borde izquierdo, un semicírculo de 8 segmentos en el extremo final, el borde derecho de vuelta y otro semicírculo en el inicial | Obs (ver nota del «oráculo») |
| CENSO-12 | Forma `F` de un registro = máscara de bytes del largo `u32` (el bit `i` indica que el byte `i` está presente; los ausentes valen 0); vistos F = 1, 2, 3, 7, 13 y 15; F = 4, 5 y 6 salen de la misma regla sin ejemplo propio | Obs |
| CENSO-13 | Paleta del dibujo (`TPAL`): `79 00` + `u32` subtipo (0 = sólido `TCSC`, 1 = degradado `TCGC`); `7C` = textura (`TCTC`, imagen que no se decodifica) + `TCID` | Obs |
| GR08 | Degradado en la paleta embebida (`TPAL`): `u32` tipo justo antes del tag (1 = lineal, 2 = radial) + registro `TCGC` con `u32` n y n paradas de `f64` posición (0 a 1) y RGBA de 4 bytes; el cuerpo mide 4 + 12 n o no se interpreta. Fuente: entrega de Sala A GR08 (medido en Harmony 24 `-batch`; 10 de 10 degradados del corpus coinciden con su paleta) | Harmony |
| PL02 | El id de color `0x…03` no es un negro fijo: se resuelve por paleta como cualquier otro id (la primera paleta de `PALETTE_LIST` que lo trae; si ninguna, la copia del `.tvg`). Fuente: entrega de Sala A PL02 (4 casos medidos en Harmony 24 `-batch`, tolerancia 0) | Harmony |
| TX02 | Textura en la paleta embebida (`TPAL`, entrada `7C`): el registro es `TCTC` + `u32` L + cuerpo, con L = n + 19 y cuerpo = `u8` cero + `u32` n + `u32` ancho + `u32` alto + `u32` bpp (= 32) + `u16` cero + n bytes de píxeles RGBA de 8 bit, alfa recto, fila 0 arriba, hasta el `TCID` siguiente (n = ancho × alto × 4; 3 de 3 registros: L = n + 19; el «byte de bandera variable» de la primera lectura era el byte bajo de L). Solo se expone la imagen si n, ancho, alto, bpp y el largo del cuerpo cuadran; si no, la entrada queda como textura sin imagen. Fuente: entregas de Sala A TX02 (medido en Harmony 24 `-batch`) y TX03 (precisión del formato) | Harmony |
| TX03 | Un relleno de textura se asocia a su `TCTC` por el id de 8 bytes que sigue a los 6 `f64` (+1 byte) del `TGCO`, igual al de 8 bytes del `TCID` de la entrada (3 de 3); un dibujo puede llevar varios `TGCO` y solo es de textura el que coincide con un `TCID` de textura. Es la asociación que ya hace `modelo["tgco"]` (clave = id). Fuente: entrega de Sala A TX03 | Harmony |
| TX04 | En `-batch`, Harmony lee la imagen de una textura de `<paleta>_textures/<id>.tga` (junto a la `.plt`, con la fila `Texture <nombre> <id> Tile`), no de la copia `TCTC` del `.tvg`; sin esa carpeta pinta un marcador rojo y transparente con el mismo mosaico. `plt.textura` lo busca por el VALOR del id (la entrega no dice cómo escribe el nombre) y lo decodifica con `plt.tga`. Fuente: entrega de Sala A TX04 (medido en Harmony 24 `-batch`) | Harmony |
| TGA-v0 | Formato de imagen Targa de los `.tga` de texturas: cabecera de 18 B, tipos 2/3 y 10/11 (RLE), 8/24/32 bit, píxeles BGR(A), descriptor con el origen arriba (bit 5) y a la derecha (bit 4). Es la convención pública del formato, no una medición: la entrega solo dice el tamaño del archivo medido (23 714 B para 96 × 64) y no se pudo abrir aquí. Con 32 bit el cuarto byte es el alfa recto, tengan o no bits de atributo declarados | Conv |
| CENSO-14 | `TGND` = `u32` n + n elementos (prefijo 2 + `TGLY`, o 1 + `TGND` anidado): capas de dibujo agrupadas, o una capa de texto (se omite) | Obs |
| CENSO-15 | Con varias salidas en un vértice se toma la de giro más a la izquierda; solo se rellenan bucles cerrados | Obs |
| CENSO-20 | Con `y` hacia arriba, el color de `der` (`shaderRight`) queda geométricamente a la izquierda del trazo; el relleno de una región lo da el color `der` de los trazos antihorarios | Obs (ver nota del «oráculo») |
| CENSO-21 | Un perfil de grosor con 3 o más llaves es polígono aunque el grosor sea constante; con 2 llaves iguales, un trazo | Obs (ver nota del «oráculo») |

## Lo que no está respaldado

Cadena a través de constraints y conmutadores (P43), manijas de velocity fuera de [0,1] entre llaves interiores no monótonas, `splineOffset`,
`faceCamera`, `cameraAlignment`, `enable3d`, `useDrawingPivot`, `flipHor/flipVert` y `position/separate="true"` con columna en `x/y/z`
(la matriz de Harmony no se mueve cuando `separate="false"` y hay columna en `position/x`). El código no debe asumirlos.

### Mediciones sintéticas del 30-11-2026 (paso 1)

Escenas sintéticas editadas desde una copia de la escena vacía del usuario y medidas en Harmony 24.0.2 como caja negra (`-batch`: `getMatrix`, atributos y render del cuadro 1). El bloque `medicion` de cada fixture (o su `.medicion.json`) guarda lo medido; las pruebas están en `tests/lector/test_medido_sintetico.py`.

| Regla | Fixture | Resultado |
|---|---|---|
| P02 | `casos/c21_sin_metrics` | confirma |
| A8-01 | `mediciones/A8-01.medicion.json` (escenas de 778 y 2105 READ armadas en la prueba) | confirma |
| A8-02 | `casos/c22` a `c27` (PEG y cámara, encendidos, apagados y ausentes) | confirma |
| A8-03, A8-04, A8-05 | `casos/c28_bezier_manijas` (17 casos) | confirman; cierra el límite de A8-05 |
| A8-07 | `casos/c29_columna_vacia_con_val` | confirma |
| R15 | `harmony/r15_kinematic_output` | confirma «no es transparente» y CORRIGE el texto: la matriz de Harmony sí incluye el nodo |
| R16 | `harmony/r16_curva_offset` | confirma |
| R19 | `harmony/r19_transformation_switch` | parcial: la selección por dibujo, confirmada; el resto sigue `Obs` |
| R14 | `mediciones/R14.medicion.json` (segunda entrega de Sala A, paso 5f) | confirma y CORRIGE: el nodo usa los pivotes de sus entradas y la matriz de Harmony lo incluye; la ley queda modelada |
| C02 | `casos/c30_read_metricas_16_9`, `casos/c31_read_metricas_ny30` (paso 3a) | CORRIGE el modo `harmony` (pivote implícito del READ) |
| C01 (columnas) | `casos/c32_columnas_no_evaluadas` (paso 3a) | CORRIGE el modo `harmony` (el pivote del PEG y la CAMERA ignoran su columna) |

### Reglas medidas para el horneado (las aplica quien dibuja)

Medidas en Harmony 24.0.2 `-batch` el 30-11-2026 (paso 3a) con escenas sintéticas mínimas (una variable por caso) y entregadas por la sala de medición (`camara/`, `apilado/`, `colorcard/`).
El lector **no las implementa**: no devuelven datos de la escena sino cómo Harmony convierte campos en píxeles, apila o pinta. Quien dibuja (el horneador) las aplica y debe citar el identificador.
Cada una trae su `regla_*.md` y su `medicion_*.json` en la entrega; las specs de generador están en la misma entrega.

| ID | Hecho (resumen) | Fuente |
|---|---|---|
| C01 | Fórmula cerrada campos → píxeles: `K` en espacio de matriz, cadena de PEG, cámara de omisión, nodo CAMERA y PEG de cámara (el pivote del PEG de cámara cuenta), `fovFit` y resolución; `VerticalFitFov` da `H/nY` px por campo en y, centrada en `(W/2, H/2)`; la cámara de omisión está a `nZ` campos. Error ≤ 2,57 px sobre 31 series | Harmony |
| C02 (render) | El dibujo de un READ sale desplazado `c_x` campos en x (sin escala ni giro), además de lo que dice su matriz; el tamaño en px de un dibujo depende solo de `nY` y de la cámara: una unidad del `.tvg` vale `fieldChart/1875` campos en y (isótropo en mu). No cambian el tamaño `pixelPerModelUnit…` ni `canvasForBitmapLayers` | Harmony |
| C03 | Recorte de profundidad con `prof = zcam − z_total` (campos): `COLOR_CARD` visible con `0 ≤ prof ≤ 1000`; `READ` con `0 < prof < 1000`; no hay recorte por `nearPlane`; el 1000 no se separó de `farPlane` | Harmony |
| C04 | El sesgo `K(θ)` del PEG en píxeles confirma A4-05 (orden `R·K·S`; error ≤ 2,57 px; el pivote cuenta con sesgo) | Harmony |
| Z01 | Apilado: gana la mayor Z (más cerca); a igual Z manda el puerto de entrada del COMPOSITE (mayor índice delante); umbral de empate ≈ 7,5e-6 en mu; la Z de una cadena de PEG es la suma | Harmony |
| Z02 | COMPOSITE anidado: `compositeBitmap` entra al exterior como una capa con la Z que dice `outputZ` (`LEFTMOST` = puerto mayor, `RIGHTMOST` = menor; `outputZInputPort` sin efecto); `compositePassthrough` se disuelve y ordena por su propia Z; un COMPOSITE apagado deja salida vacía | Harmony |
| CC01 | `COLOR_CARD`: plano infinito de un solo color, que no cambia con posición, escala ni giro de su PEG; alfa sin premultiplicar; mezcla `over` en 8 bits sin linealizar; elemento con `z_total = z_cadena + offsetZ` (omisión −12); recorte según C03 | Harmony |

### Mediciones parciales del 14-11-2026 (juez de Harmony, una variable por pedido; no cierran la regla, la acotan)

| Qué | Pedido | Resultado |
|---|---|---|
| `splineOffset` con `position/separate="true"` | `caso_e0220620_A` / `_B_spl`: escena-O, `CharB-P_1` con `splineOffset.x = -21,23` contra 0; f1, f40, f80 y f119, con el personaje en cuadro | PNG idénticos byte a byte: no cambia el render, como lo ignora el lector |
| `splineOffset` con trayectoria 3D (`separate="false"`, 40 puntos) | `caso_e0220270_A` / `_B_spl`: escena-P, `CharB-P` con (0,30; -0,57) contra 0; f1, f62 y f124 (personaje visible en f62) | PNG idénticos: tampoco cambia el render |
| `TransformationSwitch` apagado | `caso_0620_A` / `_C_tsw`: escena-M, los 23 apagados; f1 y f49 | PNG idénticos: coincide con cruzarlo por el puerto 0 (R5) en esta escena |
| `PointConstraint2` | ver R14 | medido y modelado el 30-11-2026 (actúa cuando el segmento entre los pivotes de sus entradas cambia) |
| `CurveModule` + `OffsetModule` apagados | `caso_0620_F_curva`: escena-M, 872 + 193 apagados; f1 y f49 | cambia el 9,2 % y el 8,9 % del cuadro (accesorios y pelo de los personajes): deforman la FORMA del dibujo en los dos cuadros. La matriz de R5 no puede representarlo |
| `KinematicOutputModule` | ver R15 | no es transparente |

R14 con respaldo sintético (30-11-2026, paso 5f): la primera medición (9 redes) no hizo actuar al nodo porque los pivotes de las dos entradas coincidían; la segunda (85 filas) lo midió con pivotes distintos y cerró la ley (R14).

R15 (fórmula general): solo se midió una red (Offset + Curve, traslación en x); la matriz de Harmony con el nodo encendido para orientación o estiramiento no está medida. R19: el puerto K sin cable (el lector cae al 0; Harmony devolvió la identidad en la única red probada) y la regla «apagado = 0» (la medición falló al apagar el nodo).

Censo de valores (2 571 escenas): `splineOffset` ≠ 0 en PEG con 237 valores distintos (el más común, en 257 escenas); `useDrawingPivot` = `N` en 1 606 escenas y `Y` solo en otro subconjunto; `flipHor/flipVert`,
`faceCamera` y `enable3d` no aparecen con valores distintos del habitual (registro externo del censo, `no_respaldado.json`).
