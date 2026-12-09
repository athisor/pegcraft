# Informe del Paso 5.3 (parte 1): consumidores del horneador anterior y conexión al horneador v2

Fecha: 30-11-2026. Rama: `lector-p53` (base `lector`, commit `cfbc164`). Sala B. Solo se leyeron los consumidores (`planofmt/`, `compilar/`, `dibujo/`, `analisis/`, `ver.py`, `keyframes.py`, `__main__.py`, `gpu/`, `medir/`) y, de `bake/` y `deformador/`, únicamente las líneas `import`/`from` de los consumidores y los nombres públicos que estos importan (`grep`); no se abrió ni se copió código de esos dos paquetes.

## 1. Inventario de consumidores

Leyenda: **v2** = ya acepta `--motor v2` / usa solo `bake2`; **brecha** = necesita algo que `bake2` no expone (no se fuerza).

### 1.1 Consumidores de `pegcraft.bake` y `pegcraft.deformador` (código de la librería)

| Consumidor | Qué usa | Equivalente en `bake2` | Estado |
|---|---|---|---|
| `pegcraft/__main__.py` `ver` | `bake.hornear.hornear` vía `ver.py` | `bake2.ver.ver` | **v2** (ya existía: `--motor v2`) |
| `pegcraft/__main__.py` `hornear` | `bake.hornear.hornear` (escribe `escena.json` + `dibujos/*.svg`) | `bake2.hornear` (da `scene_ir`) | **v2 nuevo**: `--motor v2` escribe `scene_ir.json`; las opciones del horneador anterior se rechazan (código 2) |
| `pegcraft/__main__.py` `hornear-rango` | `bake.rango.hornear_rango` | `bake2.rango.hornear_rango` (nuevo) | **v2 nuevo**: `<salida>\fNNNN\scene_ir.json`; sin SVG compartidos (el `scene_ir` lleva las formas) |
| `pegcraft/__main__.py` `keyframes` | `bake.apilado.apagado` | `Evaluador(modo="harmony")` (`apagado` de la fila) | **v2 nuevo**: `--motor v2` |
| `pegcraft/__main__.py` `censo` | `bake.censo.main` (deformadores Offset/Curve activos por READ) | ninguno (`bake2.deformadores` aplica, no censa) | **brecha**: herramienta de diagnóstico del horneador anterior; se retira con él o se rehace sobre `sightread` |
| `pegcraft/__main__.py` `render`, `diag-solos`, `lamina`, `medir` | `medir.render.renderizar` / `diag.solos` / `diag.laminas` consumen `escena.json` + `dibujos/*.svg` (modo heredado del crate `pegcraft-render` y `pegcraft-gpu`) | `pegcraft-render scene-ir` (el rasterizador ya lo acepta) | **brecha parcial**: `render` y `medir` de imágenes no dependen del horneador (`medir` solo compara PNG); `render`/`diag-solos` leen el formato `escena.json`. `ver --motor v2` ya cubre el caso de uso de `render` |
| `pegcraft/ver.py` | `bake.hornear.hornear` | `bake2/ver.py` | **v2** (módulo paralelo ya existente; `ver.py` queda como camino v1) |
| `pegcraft/keyframes.py` | `bake.apilado.apagado`, `sightread.lector.compat` | `Evaluador(modo="harmony")` | **v2 nuevo** (parámetro `motor`; el camino v2 no importa `bake` ni `compat`: lo prueba `TestSinHorneadorAnterior`) |
| `pegcraft/compilar/cli.py` (`compilar`) | `bake.hornear.hornear` → lee el `escena.json` (`piezas`, `matriz_campo`, `opacidad`, `orden`, `z`, `dibujo` svg, `capas`, `recorte`, `mezcla`, `ganancia`, `color_glow`, `desenfoque`) y `compat.n_fotogramas` | `scene_ir` (capas ya resueltas, sin lista de piezas por READ) | **brecha** (§2.1) |
| `pegcraft/compilar/plano.py`, `almacen.py`, `residual.py`, `avisos.py` | formato de plano propio; `plano.escribir` espera el `escena.json` por fotograma (`J[f]["piezas"]`) | — | **brecha** (§2.1); `avisos.py` solo clasifica textos de aviso |
| `pegcraft/planofmt/exportar.py` | `bake.hornear.hornear` y el mismo `piezas` | — | **brecha** (§2.1) |
| `pegcraft/planofmt/tensores.py`, `comun.py`, `censo_crudo.py` | formato propio (tensores); `tensores.py` lee `escena.json` | — | **brecha** (§2.1) |
| `pegcraft/analisis/escena.py` | `bake.apilado`, `bake.censo`, `bake.deformadores`, `bake.matriz_causal`, `bake.gradientes`, `compat` (paridad) para registrar qué no soporta el horneador | `bake2.constantes` + avisos del horneado | **brecha** (§2.2) |
| `pegcraft/analisis/compartible.py`, `verificar.py` | `bake.apilado.TIPOS_MODELADOS` (lista de nodos modelados) | `bake2.constantes.TIPOS_RECORTE/TIPOS_ARTE/TIPOS_EFECTO` + READ/COMPOSITE/PEG... (no hay lista única) | **brecha** (§2.2) |
| `pegcraft/analisis/lote.py`, `__init__.py` | `analizar_escena`; la descripción cita `bake.apilado.TIPOS_MODELADOS` | — | depende de `escena.py` |
| `pegcraft/dibujo/*` (`cli`, `modelo`, `svg`, `verificar`) | solo `.tvg` ↔ modelo (`sightread.tvg`); no importa `bake`/`deformador` | — | **sin dependencia** (nada que migrar) |
| `pegcraft/gpu/render_lote.py` | reconstruye `escena.json` desde un plano (`Plano.cuadro`) y llama al crate en modo heredado | `pegcraft-gpu scene-ir` | **brecha** (consume el plano de `compilar`) |
| `pegcraft/medir/render.py` | `renderizar(escena_json, ...)` llama al crate en modo heredado; `renderizar_pieza_sola` lee el `escena.json` | `pegcraft-render scene-ir` | **brecha parcial** (la ruta v2 va por `bake2/ver.py`) |
| `pegcraft/bake/*` ↔ `pegcraft/deformador/*` | `bake/deformadores.py` y `bake/hornear.py` importan `deformador.malla_bezier`/`deformadores`; `deformador/{esquema,evaluador,refinado}.py` importan `bake.deformadores`, `bake.censo`, `bake.matriz_causal` | `bake2/deformadores.py`, `bake2/curvas.py` (4a/4b; `MZ01` BezierMesh parcial) | se retiran juntos |

### 1.2 Consumidores del modo `paridad` y de `peg_apagado="cuenta"` (en `sightread`)

El único uso de producción es el horneador anterior: `bake/matriz_causal.py` (`compat.evaluador(xs, peg_apagado=...)`, variable `PEGCRAFT_PEG_APAGADO=aplicar` → `"cuenta"`), `analisis/escena.py` (`compat`) y `keyframes.py` v1 (`compat.nodos_evaluados`). `bake2` usa solo `Evaluador(..., modo="harmony")` y no importa `compat`.

| Dónde | Qué usa de `paridad` |
|---|---|
| `sightread/lector/evaluar.py` | `Evaluador(escena, modo="paridad")` es el **valor por omisión**; la rama `modo == "paridad"` (R4 ignora el sesgo, R5, espacio de matriz en campos, `sk and modo == "paridad"`); `peg_apagado` por omisión `"cuenta"` con paridad |
| `sightread/lector/compat.py` | `evaluador(xs, modo="paridad", ...)`, `nodos_evaluados`, `fila_peg`, `dibujos_de_reads`, `n_fotogramas`, `norm` |
| `sightread/lector/resumen.py` | regla de «paridad» A2-03 (cuenta todo tipo que contenga `COMPOSITE`) |
| `sightread/sintetico/esperado.py` | etiqueta `"paridad"` en los valores esperados de convención aún no medida |
| `sightread/tests/lector/` | `test_compat.py`, `test_evaluar.py`, `test_evaluar_harmony.py`, `test_medido_sintetico.py`, `test_paso3a.py`; `sightread/tests/test_diag.py`; fixtures `fixtures/lector/casos/c*.esperado.json` (campo `paridad`) |
| `tests/` de pegcraft | `test_avisos_efectos.py`, `test_camara_peg.py`, `test_horneado_lector.py` |

## 2. Brechas (no se fuerzan)

### 2.1 `compilar`, `planofmt`, `gpu/render_lote`, `medir/render` (formato `escena.json`)

Estos módulos no necesitan «la escena horneada» sino la **lista de piezas por READ y por fotograma** del `escena.json`: `piezas[i]` con `id`, `puertos`, `matriz_campo` (matriz en campos de la pieza), `opacidad`, `orden`, `z`, la ruta del SVG de cada dibujo, y los metadatos de recorte/efecto por pieza (`capas`, `recorte` con `mattes`, `mezcla`, `ganancia`, `color_glow`, `desenfoque`, `razon`, `orden_lista`, `avisos`). El formato de plano (`planofmt`, `compilar.plano`) guarda esas series como canales de animación y tensores por pieza.

`bake2` emite otra cosa: un árbol de capas ya resuelto en px del lienzo (`scene_ir`: grupos con `transform`, `clip`/`matte`, `blend`, formas), sin identidad de pieza estable entre fotogramas ni matriz en campos. Para migrarlos faltaría **uno** de estos contratos nuevos (decisión de diseño, no es un cambio sin semántica nueva):

1. un `scene_ir` con identidad de READ estable entre fotogramas (`id` por READ y puertos) y una forma de recuperar la matriz de campo y el orden por pieza; o
2. que `planofmt`/`compilar` guarden `scene_ir` por fotograma como activo (en vez de series por pieza) y que el formato de plano pase a ser un contenedor de `scene_ir`.

Hasta decidir, `compilar` y `planofmt` siguen sobre el horneador anterior. Ninguna de las dos opciones tiene respaldo medido hoy; las dos requieren spec en `docs/formato/`.

### 2.2 `analisis`

`analizar_escena` registra, por escena, qué no conoce o no modela el horneador (censo de tipos, deformadores, gradientes, avisos de apilado). Usa tablas internas del horneador anterior (`TIPOS_MODELADOS`, `censo`, `matriz_causal`, `gradientes`). `bake2` no publica una lista única de tipos modelados: sus tablas están repartidas en `constantes.py` (`TIPOS_RECORTE`, `TIPOS_ARTE`, `TIPOS_EFECTO`, `TIPOS_SALIDA`, módulos de deformación en `deformadores.py`) y el resto en el código de `hornear.py`/`apilado.py`. Para migrar `analisis` hace falta:

- una constante `TIPOS_MODELADOS` (o función) en `bake2` construida **desde sus propias tablas**, con una prueba que garantice que cubre todo tipo que `bake2` no avisa como no traducido;
- reescribir `analizar_escena` para tomar los avisos de `bake2.hornear(...).avisos` (que ya nombran lo no traducido) en vez de los modelos internos.

Es lo que la hoja de ruta (§2.3) pide («sincronizar con `PROCEDENCIA.md`»); se deja para la parte 2.

## 3. Qué se conectó (sin cambiar el comportamiento por omisión)

| Cambio | Archivos |
|---|---|
| `python -m pegcraft hornear ... --motor v2`: escribe `scene_ir.json` (o `--nombre`) bajo la carpeta de salida; rechaza con código 2 y sin escribir nada toda opción del horneador anterior que se cambie (`--z`, `--excluir`, `--gradientes`...) | `pegcraft/__main__.py`, `pegcraft/bake2/rango.py` (`hornear_a_archivo`) |
| `python -m pegcraft hornear-rango ... --motor v2`: `<salida>\fNNNN\scene_ir.json`; `--hasta todos` usa `scene@nbframes` | `pegcraft/__main__.py`, `pegcraft/bake2/rango.py` (`fotogramas`, `hornear_rango`) |
| `python -m pegcraft keyframes ... --motor v2` y `keyframes(..., motor="v2")` | `pegcraft/keyframes.py` |
| Pruebas sintéticas (15) | `tests/test_motor_v2_consumidores.py` |

Por omisión `--motor` es `v1` en los tres subcomandos y `keyframes(motor="v1")`; el camino v1 importa `bake` de forma perezosa como antes. `hornear` pasó de `--nombre` con valor por omisión `"escena.json"` a `None` y se resuelve a `"escena.json"` (v1) o `"scene_ir.json"` (v2): el comportamiento visible de v1 no cambia.

Pruebas: formato del `scene_ir` idéntico al de la API; no se escribe junto a la escena; `--hasta todos`/`--paso`; READ apagado no cuenta; el proceso v2 no carga `pegcraft.bake*`, `pegcraft.deformador` ni `sightread.lector.compat`; el valor por omisión sigue siendo v1.

## 4. Lista de retiro para la parte 2 (no hecha)

Se retira solo con el sí del dueño y después de resolver las brechas de §2 (o de decidir que `compilar`/`planofmt`/`analisis`/`censo`/`diag-solos` se retiran o se rehacen). Qué rompería cada cosa:

| A retirar | Rompe / hay que migrar antes |
|---|---|
| `pegcraft/bake/` (`hornear`, `rango`, `apilado`, `burnin`, `censo`, `deformadores`, `gradientes`, `matriz_causal`) y `pegcraft/deformador/` (`esquema`, `evaluador`, `refinado`, `malla_bezier`, `escena`) | `compilar`, `planofmt`, `analisis`, `keyframes` v1, `ver.py` v1, subcomandos `hornear`, `hornear-rango`, `censo`, `diag-solos`, `render` |
| Subcomandos `hornear`/`hornear-rango` v1, `censo`, `diag-solos`, `render` (formato `escena.json`), `ver --motor v1`, `ver.py` | uso por scripts externos del formato `escena.json` |
| `pegcraft/compilar/`, `pegcraft/planofmt/`, `pegcraft/gpu/render_lote.py` | decisión del formato de plano sobre `scene_ir` (§2.1) |
| `pegcraft/analisis/` (o su reescritura con avisos de `bake2`) | `analizar`, el log compartible y su verificador (§2.2) |
| Modo `paridad` de `sightread` (`modo="paridad"`, `peg_apagado="cuenta"`, `lector/compat.py`, la variable `PEGCRAFT_PEG_APAGADO`) | cambiar el valor por omisión de `Evaluador` a `"harmony"` obliga a reescribir los tests de `sightread/tests/lector/` listados en §1.2 y los fixtures `c*.esperado.json` con valores `paridad`; `analisis/escena.py` y `keyframes` v1 usan `compat` |
| Modo heredado del crate (`escena.json` + `dibujos/*.svg`) en `pegcraft-render`, `pegcraft-gpu/src/legacy.rs` y `pegcraft-viewer-craft` (`abrir.rs`, `comparar_gpu.rs`) | `render`, `render-plano`, `diag-solos`, `gpu/render_lote`, el visor al abrir planos |
| Pruebas que importan `pegcraft.bake`/`pegcraft.deformador` | `test_analisis`, `test_apagado_grupo`, `test_avisos_efectos`, `test_blend_multiplicar`, `test_blur_imagen`, `test_burnin_capa`, `test_camara_peg`, `test_camaras_fijas`, `test_censo_switch`, `test_color_card`, `test_compilar`, `test_deformador`, `test_glow_color`, `test_gradientes`, `test_horneado_lector`, `test_malla_bezier`, `test_pegcraft`, `test_read_matte`, `test_tvg_ilegible`, `test_ver` (se retiran o se reescriben sobre `bake2`) |
