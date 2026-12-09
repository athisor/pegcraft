# Informe del Paso 5a: artes, AutoPatch con arte de color, CUTTER con capas sueltas y `eMULTIPLY` v1 en `bake2`

Fecha: 30-11-2026. Rama: `lector-bake2-artes` (base `lector`, commit `fc96764`). Sala B: solo se leyeron el plan, la entrega de Sala A del paso 5a (`LEEME`, `regla_LS01b.md`, `regla_AP01b.md`, `regla_CU03.md`, `regla_BM05.md`,
`medicion_*.json`, `specs/`, `png/`) y este repositorio (`pegcraft/bake2/`, `sightread/`, `crates/`, `tests/`). No se abrió ni importó `pegcraft/bake/`, `pegcraft/deformador/` ni `pegcraft/planofmt/` (la única vez que corren, indirectamente, es al ejecutar
`pegcraft ver` con el motor v1 para la comprobación de la escena mínima).

## Arquitectura

El apilador del 3b ya baja un `Ctx` por el grafo con el filtro de arte; el paso 5a solo le añade lo que faltaba. No hizo falta cambiar el contrato `scene_ir`: todo se expresa con `mattes`, `group` y `shape`.

| Módulo | Cambio |
|---|---|
| `bake2/apilado.py` | `_selector_arte` (COLOR_ART / LINE_ART / OVERLAY / UNDERLAY); `_filtrar` (lo comparte con `_layer_selector`; lleva `FLATTEN`); `_autopatch` reescrito; `_cutter` corta cada capa suelta; `Ctx.aplanar` y `Entrada.aplanar`; `_reevaluar` |
| `bake2/apilado_fx.py` | `_fx_blend` lee el atributo `version` del elemento `blendMode` (BM05) |
| `bake2/hornear.py` | `hoja_read` calcula `sin_elegir`; `formas_aplanadas` (FLATTEN); `nodo_ir` recibe `aplanar`; se quitan los avisos `LS01` de artes sin medir |
| `bake2/constantes.py`, `bake2/artes.py` | `TIPOS_ARTE`, `BM05_V1_MODOS`; `atributo_xml` |

El dibujo ya llegaba separado por arte (`formas.cargar_por_arte`), así que emitir «solo una arte» es filtrar qué listas de formas entran al READ; no hizo falta tocar `sightread.tvg`.

## Reglas → código

| Id | Qué dice | Dónde |
|---|---|---|
| LS01b apilado | el READ apila underlay < colour < line < overlay | `hornear.formas_de` (orden de `artes.ARTES`, ya estaba) |
| LS01b selectores | COLOR_ART / LINE_ART / OVERLAY / UNDERLAY emiten SOLO su arte, tras composite bitmap, passthrough y CUTTER; cadena de dos distintos = vacío; el mismo dos veces pasa; bandera N del READ + su selector = vacío | `Apilador._selector_arte` → `_filtrar` (intersección con el filtro de aguas abajo y con las banderas del READ) |
| LS01b LAYER_SELECTOR | por omisión colour + line; las 16 combinaciones emiten exactamente las artes en Y; las banderas solo restan | `Apilador._layer_selector`, `artes.BANDERAS_LS` (los valores por omisión ya eran estos) |
| LS01b FLATTEN | N sin efecto; Y multiplica el alfa de lo elegido por `1 - alfa` de las artes superiores NO elegidas | `Ctx.aplanar` → `Entrada.aplanar` → `hornear.nodo_ir` / `formas_aplanadas` (un grupo con un matte `outside` por cada arte no elegida) |
| AP01b | AutoPatch emite el arte de color de su entrada con `alfa_color · (1 − alfa_línea)`; sin línea encima = COLOR_ART; overlay y underlay no cuentan; su salida ya no es un dibujo | `Apilador._autopatch`: capa de color con un matte `outside` de la capa de línea; `Entrada.artes = ∅` en la salida |
| CU03 bitmap | el grupo se compone y el CUTTER corta la capa aplanada, con la Z de `outputZ` | `Apilador._cutter` (rama de una sola entrada: el composite bitmap ya llega como una capa) |
| CU03 passthrough | el CUTTER corta cada capa por separado y conserva su Z | `Apilador._cutter` (rama `len(ents) > 1`: cada `Entrada` suma el matte y conserva `z` y `camino`) |
| CU03 matte de varias capas | unión de sus alfas | ya lo daba `_mattes` (el grupo fuente compone sus hijos); `TestCU03.test_matte_de_dos_capas_es_la_union_de_sus_alfas` |
| BM05 | `eMULTIPLY` sin `version` o v1 → multiply; v2 con `eMULTIPLY` → normal (allí vale `eMULTIPLY_OVER`); sin atributo → normal | `Efectos._fx_blend`, `constantes.BM05_V1_MODOS`, `artes.atributo_xml` |

## Decisiones y por qué

1. **El selector de arte es un filtro de aguas abajo, igual que el LAYER_SELECTOR.** Es lo que ya hacía el 3b para el LS (`Ctx.artes`); los cuatro selectores solo lo restringen a una arte. Por eso también vale tras un composite o un CUTTER sin código aparte (SEL02).
2. **AutoPatch = capa de color + matte `outside` de la capa de línea.** Se evalúa el puerto 0 tres veces (para saber qué artes hay, para el color y para la línea) con el mismo filtro que baja del resto del grafo; `_reevaluar` evita que `cruzados` cuente dos veces los nodos que se cruzan sin aplicar. Un selector de aguas abajo llega
   hasta la entrada del AutoPatch: `AutoPatch → COLOR_ART` ve solo color (no descuenta la línea; coincide con la entrega: 30 276 px de `AP→COLOR_ART` contra 30 273 de `AutoPatch` solo), `AutoPatch → LINE_ART` no ve arte de color y da vacío.
3. **La salida de un AutoPatch no declara artes** (`Entrada.artes = ∅`): así `AutoPatch → AutoPatch` da vacío sin regla propia.
4. **CUTTER con un composite passthrough**: antes se envolvía en un grupo con la Z de la capa de adelante (decía «no medido, se cortan juntas»); ahora cada capa suelta suma el matte y vuelve al composite exterior con su propia Z, que ordena `ordenar`. Con un composite bitmap el grupo ya llega como una sola capa.
5. **FLATTEN por hoja y por arte**: se recorren las artes de abajo hacia arriba; una no elegida que queda por encima de lo ya apilado le suma un matte `outside`, y las no elegidas consecutivas se acumulan en el mismo grupo (el producto de factores, P01). Las no elegidas por debajo no cuentan.
   El caso medido (todas las artes superpuestas) coincide: `128 → 32`, `128 → 64`, `255 → 32`, `192 → 95`.
6. **`blendMode`: la versión es el atributo XML `version` del elemento `blendMode`**, no la de las `options` del nodo. Es lo que dice la regla («`<blendMode val="eMULTIPLY" version="2"/>`», «sin atributo `version`, como en las escenas reales»); las escenas del generador traen siempre `options/version = 1`.

## Lo que queda con aviso (no medido)

- `AutoPatch` con varias capas sueltas en la entrada (huecos abiertos de la entrega): `AP01b: AutoPatchModule … recibe N capas sueltas: no medido, la línea de todas descuenta el color de todas`.
- `READ_COLOR = N` y `READ_TRANSPARENCY = N` con colores y alfas intermedios (`LS01: …`; la entrega no los midió).
- Los avisos que ya no aplican se quitaron: `LS01: … dibuja artes …`, `LS01: FLATTEN = Y …`, `AP01: AutoPatchModule … con arte de color` y `CU01: el CUTTER … recibe N capas sueltas`.

## Pruebas (`tests/test_bake2_5a.py`, 40; más 3 retocadas en `test_bake2_3b.py` y 1 en `test_bake2_3c.py`)

Fixtures sintéticos: un dibujo de `tvg_minimo` con las cuatro artes (underlay amarillo, colour rojo, line azul, overlay verde; separadas para contar qué artes llegan, y superpuestas para el apilado y FLATTEN), uno con color y una banda de línea para AutoPatch, una guía de máscara (relleno verde + marco azul) y tarjetas.

- **LS01b** (14): READ por omisión y cada bandera en N; los cuatro selectores; el arte de color no pasa por LINE_ART; cadenas `LC`, `CL`, `OU`, `LL`, bandera N + su selector, `C→LS` y `LS→C`; `ls_def`; las **16 combinaciones** del LAYER_SELECTOR, las 15 del apilado `st_*` y los selectores tras composite bitmap/passthrough y CUTTER (`SEL02`); selector apagado. De las 63 ramas de `medicion_LS01b.json` quedan fuera las 5 `fl_op50*` (opacidad del READ, ver pendientes) y las 3 `d3_*`
  (dibujo con una zona de color abierta, que `tvg_minimo` no reproduce); **FLATTEN**: `128 → 32` (COLOR_ART), `128 → 64` (LINE_ART), `128 → 128` (OVERLAY), `255 → 32` (UNDERLAY), LS por omisión `192 → 95` con color `(85, 0, 170)`, cuatro seleccionadas y artes en posiciones distintas sin cambio, y la forma en `scene_ir` (un grupo con dos mattes `outside`).
- **AP01b** (8): `alfa = alfa_color · (1 − alfa_línea)` píxel a píxel contra los renders de COLOR_ART y LINE_ART con línea opaca y de alfa .5; valores `0` (línea opaca), `127` (alfa .5), `128` (color alfa .5 sin línea); sin línea = COLOR_ART (diferencia 0); overlay no cuenta; sin color = vacío; `AP→AP`, `C→AP`, `AP→C`, `L→AP`, `AP→L`; apagado pasa; el `scene_ir` lleva un matte `outside`.
- **Guías de máscara** (3): `READ` (color + línea) `→ LINE_ART →` composite no muestra el verde de la guía (sí el marco azul); `READ → COLOR_ART →` matte de un CUTTER: el verde no se dibuja y el CUTTER recorta; control: el READ entero o COLOR_ART a un composite sí lo muestran.
- **CU03** (8): bitmap alfa `95` color `(85, 170, 0)`; passthrough `112` color `(109, 146, 0)`; capas opacas y matte binario iguales en ambos modos; el IR (2 mattes con passthrough, 1 con bitmap); Z de passthrough (`z1`, `z2`: B sobre C, C sobre A, con exterior bitmap y passthrough) y de bitmap (`z3`); una capa sola conserva su Z (`z5`, `z6`); matte de dos capas `255 · (1 − .502)² ≈ 63` en ambos modos.
- **BM05** (7): `eMULTIPLY` sin versión `(78, 78, 29)`, con alfa .5 `(139, 89, 40)`, fuente oscura `(31, 16, 8)`; con `version = 1` igual; con `version = 2` normal y `eMULTIPLY_OVER` v2 multiplica; sin atributo normal; v1 reconoce `eNORMAL_BLEND`, `eSCREEN` `(222, 222, 171)` y `eMULTIPLY_OVER`; `flashBlendMode` no cuenta; el IR marca `multiply` y no avisa.

Tolerancias: ±1 en alfa; ±3 en color recto cuando el alfa es bajo (el color sale de un premultiplicado de 8 bits: `(85, 170, 0)` a alfa 95 sale `(86, 172, 0)`).

### Mutaciones en rojo (salida cruda de `unittest`, restauradas con `git checkout --`)

| Mutación | Resultado |
|---|---|
| selector de arte como pase directo (`_selector_arte` → `_puerto` sin filtrar) | `Ran 40 tests` · `FAILED (failures=28)` (`test_cada_selector_emite_solo_su_arte`, `test_read_con_color_y_linea_a_line_art_a_un_composite_no_muestra_el_color`, las de `AP→/→AP`, …) |
| AutoPatch sin restar la línea (`e.mattes = … + [(A.MODO_FUERA, fuente)]` → `pass`) | `Ran 40 tests` · `FAILED (failures=4)` (`test_alfa_es_el_del_color_por_uno_menos_el_de_la_linea_pixel_a_pixel` ×2, `test_valores_de_la_entrega`, `test_el_ir_lleva_el_matte_outside_de_la_linea_y_no_avisa`) |
| passthrough cortado como bitmap (varias capas sueltas envueltas en un grupo con la Z de la de adelante, el comportamiento anterior) | `Ran 40 tests` · `FAILED (failures=4)` (`test_composite_passthrough_corta_cada_capa_por_separado`, `test_el_ir_corta_cada_capa_de_un_passthrough_y_el_grupo_de_un_bitmap`, `test_z_con_passthrough_cada_capa_conserva_su_z` ×2) |
| `eMULTIPLY` de la versión 1 como normal (`BM05_V1_MODOS`) | `Ran 40 tests` · `FAILED (failures=3)` (`test_emultiply_sin_version_multiplica_incluso_con_alfa_parcial`, `test_emultiply_con_version_1_multiplica`, `test_el_ir_marca_multiply_y_no_avisa_con_eMULTIPLY_v1`) |
| FLATTEN ignorado (`aplanado = False` en `nodo_ir`), extra | `Ran 40 tests` · `FAILED (failures=5)` (las de `128 → 32/64`, `192 → 95` y el IR) |

## Verificación (salidas crudas, en el worktree propio, con su binario `cargo build --release`)

| Comando | Resultado |
|---|---|
| `cargo test --workspace --offline --manifest-path crates/Cargo.toml` | `degradados_harmony`: 20 passed; `doradas`: 37 passed; `doradas_v1_1`: 13 passed; `equivalencia_rapido`: 9 passed; el resto 0 pruebas; sin fallos |
| `python -I -m unittest discover -s sightread -t . -p "test_*.py"` | `Ran 316 tests … OK` |
| `python -m unittest discover -s tests` (Python con numpy, Pillow, scipy y fontTools) | `Ran 450 tests … OK (skipped=5)` |
| `python -B -m unittest discover -s tools/publicar -p "test_publicar.py"` | `Ran 14 tests … OK` |
| `pegcraft ver ejemplos/escena_minima/escena.xstage 1 -o … --bg gris` | v1: idéntico a `esperado_f1.png` (diferencia máxima 0); v2 (`--motor v2`): `px_ok` 1,00000 (error máx. 2/255; igual que en 3a, 3b, 3c, 3d, 4a, 4b) |
| `publicar.py --origen <worktree> --destino <limpio> --prohibidos <lista local> --en-seco` (tras el commit) | 0 hallazgos |

## Riesgos y pendientes

- **Nombre XML del atributo de versión** (decisión 6): se asume `<blendMode val="…" version="2"/>` (atributo del elemento). Conviene que Sala A confirme con una escena guardada por Harmony cómo queda una v2 real y qué trae una v1 (si Harmony guardara la versión en otro sitio, el cambio es una línea en `_fx_blend`).
- **Selectores apagados**: se supone que un COLOR_ART / LINE_ART / OVERLAY / UNDERLAY apagado pasa la imagen (como el LAYER_SELECTOR, V02). La entrega no lo midió.
- **FLATTEN fuera de lo medido**: con una arte no elegida *entre* dos elegidas solo se extrapola (la elegida de arriba no se multiplica por ella); tras un composite con varias hojas se aplica a cada hoja por separado; no baja a las fuentes de matte; no se probó con `APPLY_TO_MATTE_PORTS = Y`.
- **`opacity` del READ** (rama `fl_op50_*` de LS01b): no está implementada en `bake2` y la entrega no la dio por regla; no se tocó.
- **AutoPatch con varias capas sueltas** y la línea de un READ con matte propio: la línea del matte se evalúa con los mattes de su READ (no medido).
- El apilado con tres o más capas dentro de la tolerancia (Z01 3), `READ_COLOR = N` y `READ_TRANSPARENCY = N` siguen sin medir.
