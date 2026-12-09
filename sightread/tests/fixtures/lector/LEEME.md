# Fixtures del lector `.xstage`

Escenas SINTETICAS, generadas desde una especificacion JSON por `sintetico/generador.py`. No hay escenas de produccion aqui:
nombres inventados, sin rutas absolutas, sin `checksumValidation` ni `metas`, menos de 200 KB cada una.

Cada caso en `casos/`:

| Archivo | Que es |
|---|---|
| `<caso>.json` | especificacion (nodos, grupos, enlaces, columnas, elementos) y `evaluar`: los fotogramas a calcular |
| `<caso>.xstage` | escena generada (determinista) |
| `<caso>.esperado.json` | resultado esperado, calculado por `sintetico/esperado.py` desde la especificacion |

Regenerar y comprobar (desde la raiz del repo):

    python -I sintetico/generador.py --dir tests/fixtures/lector/casos
    python -I sintetico/esperado.py --dir tests/fixtures/lector/casos
    python -I sintetico/generador.py --dir tests/fixtures/lector/casos --verificar
    python -I sintetico/esperado.py --dir tests/fixtures/lector/casos --verificar
    python -I -m unittest discover -s sintetico

## Casos medidos en Harmony el 30-11-2026 (`c21` a `c29`) y carpetas `harmony/` y `mediciones/`

| Caso | Regla | Que mide |
|---|---|---|
| `c21_sin_metrics` | P02 | escena SIN `options/metrics` (opcion `sin_metrics` del generador); sus variantes de metricas se arman en la prueba |
| `c22_peg_a_activo`, `c23_peg_a_apagado`, `c24_peg_a_ausente` | A8-02 | READ colgado de un PEG encendido, apagado y ausente |
| `c25_camara_peg_activo`, `c26_camara_peg_apagado`, `c27_camara_sin_peg` | A8-02 | nodo CAMERA (opcion `camara`) alimentado por un PEG encendido, apagado y ausente |
| `c28_bezier_manijas` | A8-03, A8-04, A8-05 | 13 columnas de funcion y 4 `velocity` de trayectoria 3D con manijas ausentes, parciales, relativas y absolutas |
| `c29_columna_vacia_con_val` | A8-07 | columnas de funcion sin puntos en atributos con `val` |

Su `medicion` no siempre lleva `nodos`: c21 trae `variantes` (metricas, matrices y render), c28 trae `fotogramas` (posicion por cuadro) y c29 trae `casos`. Las pruebas
que los usan estan en `tests/lector/test_medido_sintetico.py`.

### Casos del paso 3a (30-11-2026): `c30` a `c32`

| Caso | Regla | Que mide |
|---|---|---|
| `c30_read_metricas_16_9`, `c31_read_metricas_ny30` | C02 | READ y PEG con escala, giro, pivote y offset en metricas no estandar (16:9; 4:3 con `numberOfUnitsY` = 30): `getMatrix` de los 8 nodos (el READ lleva el pivote implicito `c_x`, el PEG no) |
| `c32_columnas_no_evaluadas` | C01 (trampa 1) | pivote de un PEG y atributo de un nodo CAMERA con columna: Harmony usa el `val`; `medicion` pendiente (se midio por render) |

`c25` a `c27` se regeneraron: el generador escribe `<camera val>` antes de `defaultDisplay`, como la escena medida. Las pruebas estan en `tests/lector/test_paso3a.py`.

### Caso `c33` (EL01)

| Caso | Regla | Que mide |
|---|---|---|
| `c33_elemento_carpeta_distinta` | EL01 (Obs) | elemento con `elementName` distinto de `elementFolder` (`Drawing` en `Drawing.2`): la ruta del `.tvg` es `elements/Drawing.2/Drawing-1.tvg`. Pruebas en `tests/lector/test_el01.py` |

- `harmony/`: tres escenas que **escribio Harmony** (`r15_kinematic_output`, `r16_curva_offset`, `r19_transformation_switch`), sin `metas` y sin firma, con su
  `<nombre>.medicion.json` (lo medido, mas la red de nodos que se agrego en `grafo`). No las genera `sintetico/generador.py`: los deformadores y el
  `TransformationSwitch` llevan hijos que el generador no emite (`shapedROI`, `inputPorts`).
- `mediciones/`: mediciones de escenas que no se versionan por tamano (A8-01: 778 y 2105 READ, que la prueba arma con el generador).

## Formato de `<caso>.esperado.json`

- `origen`: `"regla"` (calculado por reglas medidas) o `"convencion"` (convencion aun no medida en Harmony: R5, R6, herencia del apagado, guardas de la trayectoria 3D; antes `"paridad"`, nombre del modo de compatibilidad del evaluador, retirado el 30-11-2026); `origen_por_bloque` lo desglosa. `medicion`: valores medidos en Harmony (ver el final); `{"estado": "pendiente"}` si el caso aun no se midio.
- `nodos`: preorden de documento; `ruta` con `Top/`, `padre` sin `Top` (`"G/H"`, `null` en la raiz), `apagado` propio y `apagado_efectivo`.
- `cables_literales`: `[grupo, origen, puerto_origen, destino, puerto_destino]`, rutas completas, tal como estan en el archivo.
- `fuentes`: por nodo y puerto de entrada, las fuentes resueltas a traves de grupos (`[ruta, puerto_salida]`); una salida de grupo vacia resuelve a `[grupo, k]`.
- `puertos_composite`: puertos de entrada con cable, ascendentes.
- `atributos`: texto crudo (`val`) de los atributos citados en `atributos_texto` de la especificacion.
- `evaluacion[<fotograma>][<ruta>]` (READ y PEG): `canales` (escala, rotacion, sesgo, pivote, posicion u offset), `cadena` (transformadores, del mas cercano al mas lejano), `cortada`, `z`, `matriz` (`[[a,b,tx],[c,d,ty]]`, `null` = sin referencia), `dibujo` (READ), `padre`, `apagado`, `apagado_efectivo` y `origen` por campo.
- La matriz solo se da si la traslacion y el pivote son 0, ningun transformador de la cadena rota ni tiene sesgo y, en un READ, el pivote implicito c_x de las metricas es 0; si no, `null` (el valor de Harmony no esta medido en la referencia: la matriz con rotacion o sesgo era del modo `paridad`, retirado). La Z no suma los PEG apagados (A8-02). Lo que Harmony hace de verdad esta en `medicion`.

## Seccion `medicion` (origen `harmony`)

Medida con Harmony 24 `-batch` sobre una copia de una escena vacia creada por el usuario, a la que se le inserto el contenido del caso editando su XML; la firma de la escena del usuario se conserva sin tocar (ver `sintetico/LEEME.md`); el fixture publico no lleva `metas`. No sustituye a `regla`/`paridad`: convive con ellas y el modo «harmony» del lector se prueba contra ella (`docs/PROCEDENCIA.md`).

- `estado` (`"medido"`), `origen` (`"harmony"`), `version_harmony`, `fecha`, `metodo`.
- `unidades`: la matriz y la `z` van en CAMPOS: `F = D^-1 M D` con `D = diag(KX, KY, KZ, 1)` (`K`, `metricas`); `matriz = [[a,b,tx],[c,d,ty]]`. La traslacion `tx, ty, z` es la posicion en campos tal cual. Con 4:3 los terminos cruzados de una rotacion llevan los factores 0,75 y 1,333 (no es la matriz isotropa del modo de compatibilidad).
- `error_lectura`: `matriz_campos_xy` (5,1e-6) y `z_campos` (la Z se cuantiza a 1/65536 en espacio de matriz: 3,4e-5 campos).
- `nodos[<ruta>].fotogramas[<f>]`: `matriz`, `z`, `dibujo_expuesto` (READ, ruta relativa), `error_vs_modelo_harmony` (contra el modelo del modo «harmony»), `dif_vs_esperado_matriz` y `dif_vs_esperado_z` cuando `regla`/`paridad` dan referencia. Pueden aparecer fotogramas que `evaluacion` no tiene (c07, c08, c09, c19).
- `se_dibuja` (casos de apagado: c10, c11, c20): por READ, si el render del cuadro 1 lo dibuja, y el mismo render con todo encendido como control.
- `trayectoria_vs_evaluador` (c07, c08, c09, c19): posicion medida contra `sightread.lector.columnas` en cada fotograma.
- `atributos_texto_en_harmony` (c13, c14), `reinterpretacion_al_guardar` (nodos y cables antes y despues de que Harmony abra y guarde), `discrepancias_con_regla_paridad` y `notas`.
- `sintetico/esperado.py` conserva este bloque al regenerar; se incrusta con `esperado.py ESPEC.json --medicion bloque.json`.
