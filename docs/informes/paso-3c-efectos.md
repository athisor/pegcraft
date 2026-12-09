# Informe del Paso 3c: efectos de composición en `bake2` y `scene_ir` 1.1

Fecha: 30-11-2026. Rama: `lector-bake2-3c` (base `lector`, commit `18d95fa`). Sala B: solo se leyeron el plan, la entrega de Sala A del paso 3c (`LEEME.md`, `regla_*.md`, `medicion_*.json`, `xml_atributos.md`, `png/`, specs) y este repositorio
(`pegcraft/bake2/`, `sightread/`, `crates/pegcraft-scene-ir`). No se abrió ni importó `pegcraft/bake/` (ni su `apilado.py` ni su `burnin.py`), `pegcraft/deformador/` ni `pegcraft/planofmt/`.

## 1. Cambios al contrato (`docs/formato/scene-ir.md`, ahora v1.1)

Solo cambios aditivos, salvo el punto b. Un documento `scene_ir: 1` sigue siendo válido y rinde igual (salvo b).

| # | Cambio | Por qué | Dónde |
|---|---|---|---|
| a | Modo de mezcla nuevo **`light`**: `Co = min(Cs + Cd, 1)`, `Ao = max(Ad, max_c Co)`. `add` **no** cambia. | GL03: la suma de luz del resplandor no se acota por el alfa resultante ni usa la unión de alfas; con destino translúcido `add` difiere hasta 54/255 en color y 38/255 en alfa. La opción B de Sala A (modo nuevo) evita tocar las doradas de `add` y a quien ya lo use. | `layer.rs` `Blend::Light`; §6 |
| b | **Desenfoque**: el nodo se rasteriza en un lienzo ampliado `ceil(3σ)` por lado, se desenfoca y solo después se recorta (antes de mattes y opacidad). | BL01/BL04: el contenido fuera del lienzo cuenta (error 7,1 → 0,85 medido por Sala A). **Es un cambio de semántica** y alcanza también a documentos `1`. | `raster.rs` `render_node`, `Layer::crop`; §7 |
| c | Modo **`divide`**: `Co = min(1, Cd·((1 − a) + a/c))` con `a = As`, `c = Cs/As`; `Ao = max(Ad, max_c Co)`. | GL04 (`MULTIPLICATIVE = Y`) y BM01 (Dividir). Con `a = 1` es `Cd/c`. Solo aclara (`c ≤ 1`); donde el glow necesita `C > 1` (oscurecer) `bake2` usa `multiply` con color `1/C`, que es la misma fórmula con destino opaco. | `layer.rs` `Blend::Divide`; §6 |
| d | Sin nodo de texto: el traductor convierte el texto del `BurnIn` a `shape` (§11). | BI01 | `bake2/texto.py` |
| — | Versión: el campo `scene_ir` acepta `1` y `1.1` (número); `light` y `divide` en un documento `1` son error de validación; `1.2`, `2` y `0` también. `bake2` emite `1.1`. | contrato estricto | `model.rs` `VERSIONES`, `valida_comun`; §1, §9, §13 |

Doradas nuevas: `crates/pegcraft-scene-ir/tests/doradas_v1_1.rs` (13 pruebas analíticas: versión, `light` sobre vacío / opaco / translúcido con tres destinos y con otra ganancia, `divide` opaco / parcial / translúcido / `c = 0`, borde del desenfoque en nodo y en grupo con matte, y que un caso que no toca el borde rinde igual con `1` y `1.1`). Las 37 doradas v1 no cambiaron
(ninguna ponía contenido fuera del lienzo bajo un desenfoque; el valor de la dorada del borde recto es el de antes). Tolerancias nuevas en §10: `light` / `divide` sobre destino translúcido y desenfoque junto al borde, 2.

## 2. Tabla id → función

| Id | Qué dice | Dónde |
|---|---|---|
| BM01 | `blendMode` del XML → `blend` (`eMULTIPLY_OVER` → `multiply`, `eSCREEN_OVER` → `screen`, `eDIVIDE_OVER` → `divide`, `eNORMAL_BLEND` → `normal`); el resto (aclarar, oscurecer, diferencia, restar, luces, exclusión, color, saturación, luminosidad) sin equivalente: aviso y se dibuja normal | `constantes.BM01_MODOS`, `Efectos._fx_blend` |
| BM02 | alfa parcial = fórmulas del contrato (sin cambios); apagado = normal (pasa); en cadena manda el último; sin destino sale normal | `Efectos._fx_blend` (`_pasa`, sobrescribe `blend`), contrato §6 |
| BM03 | mezcla con todo lo de debajo del mismo composite; un composite anidado aísla; un grupo sin composite no; orden por Z y puerto | el apilado 3a/3b ya produce la estructura (composite bitmap → `group` aislado, passthrough/grupo → aplanado); varias capas sueltas en la entrada del nodo se agrupan y el grupo mezcla; la salida va en un grupo aislado si hay `blend` a nivel superior | `Efectos._fx_blend`, `hornear.hornear` |
| BM04 | `flashBlendMode` no afecta | no se lee; `eMULTIPLY` sin `_OVER` en `blendMode` se avisa como valor desconocido |
| GL01 | el glow emite solo luz `P = min(1, C·A·G·a)`, alfa = max canal | `efectos.producto_luz`, `capas_de_luz`, `Efectos._fx_glow`, `hornear.fx_luz`: rectángulo del lienzo de color `C·A·G` recortado (`inside`) por la entrada desenfocada |
| GL02 | `σ = f(RADIUS·S·W/1920)` con la tabla medida, `S` = escala del dibujo | `efectos.sigma_radio`, `hornear.escala_de`, `escalas_de` |
| GL03 | composición aditiva con destino cualquiera | capas con `blend: light` (cambio a) |
| GL04 | `MULTIPLICATIVE = Y` divide; direccional no modelado | `efectos.capas_divide`; direccional → aviso, se dibuja radial |
| BL01 | `k = floor(2,7·B·S·W/1920)`, `σ = 0,985·k`, iteraciones, direccional | `efectos.k_gauss`, `sigma_gauss`, `hornear.fx_blur` |
| BL02 | `S` = escala del READ × media cuadrática del PEG × zoom de cámara; tarjetas 1; `Truck_Factor = N` 1; la propaga composite / grupo / blend / cutter | `hornear.hoja_read` (`S`), `escala_rms`, `zoom`, `escalas_de` |
| BL03 | puerto 1 = mapa de radio; matte uniforme escala σ continuo; con forma: no expresable | `Efectos._matte_de_desenfoque`, `fx_blur` |
| BL04 | el desenfoque ve lo de fuera del lienzo | cambio b |
| BL05 | `MATTE_BLUR` = la ley del glow con color uniforme, usable como matte | `Efectos._fx_matte_blur`, `hornear.fx_luz` (una capa `normal`) |
| BL06 | `MATTE_RESIZE` parcial | `Efectos._fx_matte_resize`: aviso y el matte pasa sin cambiar (no hay aproximación) |
| BI01 | solo emite texto; 3 líneas; ancla `0,3/0,5/0,7·W` y `0,7·H`; paso `0,79·Size'`; em `0,855·Size'` | `texto.nodos_burnin`, `lineas_de`, `Efectos._fx_burnin`, `hornear.fx_burnin` |
| BI02 | caja de fondo | `texto.nodos_burnin` (`BI02_*`) |
| BI03 | proporcional a `W`; cámara sin efecto; posición después de escalar (`W/64`, `H/48` por unidad con métricas estándar); escala por eje respecto del centro; rotación ignorada; READ ×2 | `texto.matriz_cadena`, `hornear.fx_burnin` |

## 3. Arquitectura

`Apilador` hereda de `Efectos` (`apilado_fx.py`): cada nodo de efecto se vuelve una `Entrada` con `blend` o con `fx` (los parámetros crudos y la lista de capas `fuente` que lo alimentan). Quien convierte esas capas en nodos es el emisor (`hornear._Contexto.emitir` → `fx_blur`,
`fx_luz`, `fx_burnin`), porque σ depende de `S` (que incluye el zoom de cámara) y de `W`, que solo se conocen al emitir. Un efecto ocupa en el apilado la Z y el camino de puertos de su entrada (como el CUTTER, CU02); un glow con ganancia mayor que 1 o `MULTIPLICATIVE`
produce varias capas hermanas con la misma Z para que cada una mezcle con lo de debajo del padre (un grupo aislado no sirve: `light` sobre transparente no ve el destino).

| Módulo | Contenido |
|---|---|
| `bake2/efectos.py` (nuevo) | leyes numéricas: BL01 (`k`, `σ`), GL02 (tabla `f`), capas de luz y de división; solo biblioteca estándar |
| `bake2/texto.py` (nuevo) | BurnIn: búsqueda de la tipografía en el sistema, glifos → rutas con `fontTools` (extra `burnin`), geometría BI01-BI03 |
| `bake2/apilado_fx.py` (nuevo) | `Efectos`: BM01-BM03, GL01-GL04, BL01-BL06 y BurnIn dentro del apilador |
| `bake2/apilado.py` | `Entrada.blend` y `Entrada.fx`; `Apilador(..., valor=)`; despacho por `K.TIPOS_EFECTO` |
| `bake2/hornear.py` | `S` y cadena en las hojas; emisión de `fx_*`; grupo aislado de salida si hay `blend` arriba; emite `scene_ir: 1.1` |
| `bake2/constantes.py` | `TIPOS_EFECTO`, `BM01_MODOS`; `FUERA_DE_ALCANCE` ahora lista los deformadores del paso 4 |

## 4. Aproximaciones y supuestos declarados

Cada uno deja un aviso (`Horneado.avisos`) cuando se activa, salvo los marcados «sin aviso».

1. **Tabla `f` del glow** por interpolación lineal (como pide GL02). Frente a las mediciones con `S = 0,3` el error es de 1 a 4 % en σ (R = 8, `S = 0,3`: 3,53 frente a 3,59 medido; R = 4: 2,07 frente a 2,16). Para `x` fuera de `[0,3; 16]` se extrapola (aviso por encima de 16).
2. **Desenfoque con `k > 21`**: el σ real medido queda 2 a 6 % por debajo de la fórmula (BL01); se avisa, no se corrige.
3. **`Iterations = n`**: `σ = √n · σ₁`; la entrega mide −1,4 a −2,4 % respecto de ese modelo (sin aviso).
4. **Desenfoque direccional** con `Horizontal = Vertical` se emite isotrópico; con valores distintos no es expresable y se omite el desenfoque (aviso). `Angle`, `Repeat_Edge_Pixels = Y`, `Precision` y `Bidirectional`: ignorados (aviso solo el segundo).
5. **Matte de un desenfoque**: solo la tarjeta uniforme (alfa `m`, `INVERT_MATTE_PORT` → `1 − m`). Un matte con forma no es expresable: aviso y desenfoque sin matte.
6. **`S` con varios dibujos de escala distinta** bajo un mismo efecto (no medido): se usa la del que queda delante. **Zoom de cámara** `nZ·kz/z_cámara` (como `12/z`), aplicado a los READ; con elementos a `Z ≠ 0` no está medido (sin aviso).
7. **Glow**: ganancia con `C·A·G > 1` se parte en `n = ceil(max k)` capas `light` iguales (suma por canal idéntica a `min(1, k·a)`, también con destino translúcido); por encima de 8 capas se recorta (aviso). `MULTIPLICATIVE` usa `divide` donde `C ≤ 1` y `multiply` con `1/C` donde `C > 1`
   (exacto con destino opaco; con destino translúcido el alfa de `multiply` difiere de la medida y no se midió). Glow direccional: se dibuja radial. Un efecto apagado deja pasar su entrada (supuesto, como los demás nodos de transformación; sin aviso).
8. **`MATTE_BLUR`**: `COLOR.ALPHA` distinto de 255 y `COLOUR_GAIN > 1` no están medidos: se ignora el alfa y la ganancia se recorta a 1 (aviso). **`MATTE_RESIZE`**: sin aproximación, el matte pasa igual (aviso).
9. **Dividir (BM01)** → `divide`: coincide con alfa 1; con alfa parcial no está medido (aviso). Los otros 12 modos de BM01 quedan sin equivalente.
10. **Valores por omisión cuando el XML no trae el atributo** (no medidos): `radius` y `blurriness` 0, `color` del glow (100, 100, 100, 255) y del `MATTE_BLUR` blanco (los de la entrega), `PrintInfo` `%e|%j|%s`; con aviso en `radius`, `blurriness`, `printinfo` y `blendMode`. Los demás defectos son los documentados por la entrega.
11. **BurnIn**: tipografía = la del sistema compatible con `Arial` (`arial.ttf`, `LiberationSans-Regular.ttf`, `Arimo`) o `PEGCRAFT_FUENTE`; sin ella, aviso y el nodo no dibuja nada (tampoco la caja). Sin kerning. **Timecode** `HH:MM:SS:FF` con cuadro base 0 (`cuadro + FrameOffset − 1`) y los fps de la
    escena (24 si faltan): el formato exacto no está medido. Con Arial real, un timecode a `Size 36` mide ~160 px de tinta frente a los 154 medidos, así que el formato o los separadores no coinciden del todo. `%s` → nombre de la escena, `%e` y `%j` → vacío (aviso). **Z de la salida** del BurnIn =
    la de su entrada (o 0); el PEG con `Z ≠ 0` y el `offset` de un READ fuente no están medidos (aviso). `BI02`: la caja usa las fórmulas de la entrega con la línea más ancha por tinta.
12. **Salida de nivel superior**: si una capa de nivel superior lleva `blend` (un nodo de mezcla conectado directo al WRITE), todo va en un grupo aislado `imagen`, porque Harmony mezcla sobre su imagen transparente y no sobre el gris de vista (sin aviso).

## 5. Verificación

Salidas crudas en la respuesta de la sesión (comandos del encargo). Resumen:

| Comando | Resultado |
|---|---|
| `cargo test --manifest-path crates/Cargo.toml --workspace` | `doradas`: 37 passed; `doradas_v1_1`: 13 passed; el resto 0 pruebas, sin fallos |
| `cargo build --release -p pegcraft-render` | compila |
| sightread (`python -I -m unittest discover -s sightread -t . -p "test_*.py"`) | 316 OK |
| pegcraft (`python -m unittest discover -s tests`, con numpy, Pillow, scipy y fontTools) | 330 OK, 5 saltadas (incluye las 49 de `tests/test_bake2_3c.py`) |
| publicar (`python -B -m unittest discover -s tools/publicar -p "test_publicar.py"`) | 14 OK |
| `pegcraft ver ejemplos/escena_minima/escena.xstage 1` | v1: idéntico a `esperado_f1.png`; v2 (`--motor v2`): `px_ok` T0 0,99833, T1 y T8 1,00000 (error máx. 2/255; igual que en 3a) |

### Mutaciones en rojo

Rust (cada una sobre el código, restaurado después; solo cae lo que debe):

| Mutación | Pruebas que caen |
|---|---|
| sin lienzo ampliado en el desenfoque (`m = 0`) | `el_desenfoque_ve_lo_que_cae_fuera_del_lienzo`, `el_desenfoque_de_un_grupo_ve_lo_de_fuera_y_respeta_su_matte_en_el_espacio_del_padre` |
| `light` con la fórmula de `add` | `light_sobre_destino_translucido_sube_el_alfa_a_max_canal` |
| `divide` sin ponderar por la cobertura | `divide_con_cobertura_parcial_pondera_con_a` |
| la v1 acepta `light` / `divide` | `los_modos_light_y_divide_exigen_la_version_1_1` |

Python (`tests/test_bake2_3c.py`, 49 pruebas):

| Mutación | Fallos |
|---|---|
| el nodo de mezcla no marca el modo | 7 (BM01, BM02, BM03) |
| el glow suma con `add` en vez de `light` | 3 (GL01, GL03) |
| el glow devuelve la imagen de entrada | 9 (GL01-GL03) |
| σ sin la escala `S` | 9 (BL01, BL02, BL03) |
| `k` redondeado en vez de piso | 6 (BL01-BL03) |
| σ del glow sin el factor `W/1920` | 1 (GL02) |
| ancla del BurnIn en `0,5·H` | 3 (BI01, BI02) |
| posición antes de escalar (BI03) | 1 |
| paso de línea 1,0 en vez de 0,79 | 1 |
| la mezcla ve el fondo de vista (sin grupo aislado) | 1 (BM03) |

## 6. Lo que queda

- Los 12 modos de BM01 sin equivalente en `scene_ir`; `MATTE_RESIZE` (BL06) sin fórmula; matte con forma en el desenfoque; `k > 21`; `S` de dibujos con escalas distintas; glow direccional.
- BurnIn: formato exacto del timecode (y de `%e`, `%j`, `%s`), kerning, Z del PEG y de la salida, offset del READ fuente.
- Valores por omisión de los atributos ausentes en el XML (la entrega pide contrastarlos si aparece un caso).
- Repetir con el juez remoto cuando vuelva (Sala A) y con el banco real: lo hace el oráculo, no esta sala.
