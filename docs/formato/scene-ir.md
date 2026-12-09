# `scene_ir` v1.3: contrato del lienzo 2D ya resuelto

Estado: **v1.3** (cambios sobre la v1 en §13), implementado por el crate [`pegcraft-scene-ir`](../../crates/pegcraft-scene-ir/). Es una especificación propia y autocontenida de composición 2D genérica: no describe ningún programa de animación, ningún formato de escena de terceros ni sus nodos. Quien produce un `scene_ir` (un traductor desde otro formato, una herramienta, un test) es responsable de dejar **todo resuelto**; quien lo consume (el rasterizador) no adivina nada.

Principios:

1. **Sin constantes implícitas.** Las coordenadas están ya en píxeles del lienzo. No hay cámara, ni «campos», ni divisores, ni unidades de escena: lo que no está en el archivo no existe.
2. **Orden explícito.** El orden de pintado es el orden de las listas; no se infiere de ninguna profundidad.
3. **Cada operación tiene una fórmula** en este documento. Las pruebas del crate (`tests/doradas.rs`) comprueban esas fórmulas con valores calculados a mano sobre escenas sintéticas.
4. **Estricto.** Los campos desconocidos, los valores fuera de rango y las versiones que el contrato no define (hoy `1`, `1.1`, `1.2` y `1.3`) son error de validación, nunca se ignoran en silencio.

## 1. Documento

JSON UTF-8. Raíz:

```json
{
  "scene_ir": 1,
  "canvas": { "width": 64, "height": 64, "background": "#808080" },
  "layers": [ ...nodos, de atrás hacia adelante... ]
}
```

| Campo | Tipo | Obligatorio | Significado |
|---|---|---|---|
| `scene_ir` | número | sí | Versión del contrato: `1` o `1.1`. Un documento `1` sigue siendo válido y rinde igual (salvo el desenfoque junto al borde, §7); los modos `light` y `divide` solo existen desde `1.1`; el nodo `image` (§3.3), desde `1.2`; la procedencia `piece` (§3.4), desde `1.3`. |
| `canvas.width`, `canvas.height` | entero | sí | Tamaño de la imagen de salida en píxeles. `1..=16384` por lado y `<= 2^28` píxeles en total. La salida mide **exactamente** eso. |
| `canvas.background` | color | no | Color inicial del lienzo. Ausente = transparente `#00000000`. |
| `layers` | lista de nodo | sí | Nodos del nivel superior, **de atrás hacia adelante** (el primero se pinta primero). |

Ejemplo mínimo completo: [`tests/fixtures/minimo.json`](../../crates/pegcraft-scene-ir/tests/fixtures/minimo.json). Ejemplo con todas las características: [`tests/fixtures/completo.json`](../../crates/pegcraft-scene-ir/tests/fixtures/completo.json) (ambos se validan y renderizan en las pruebas).

## 2. Espacio de coordenadas y píxeles

- Unidad: **píxel del lienzo**. Origen en la esquina superior izquierda; `x` crece a la derecha y `y` **hacia abajo**.
- El píxel `(i, j)` cubre el cuadrado `[i, i+1) × [j, j+1)`; su **centro** es `(i + 0,5; j + 0,5)`. Todo muestreo puntual (degradados) se evalúa en el centro del píxel. Un borde de forma que cae en un entero coincide con el borde de píxeles (cobertura exacta, sin gris).
- Los píxeles fuera del lienzo no existen en la imagen de salida: el contenido se recorta a ella. Desde v1.1 el desenfoque de un nodo sí ve lo que cae fuera del lienzo (§7).

### Colores

Cadena `#rrggbb` o `#rrggbbaa` (hexadecimal, 8 bits por canal, **sin premultiplicar**, sRGB codificado). **Toda la composición se hace directamente sobre los valores codificados**: no hay linealización ni gestión de color.

### Transformaciones

`"transform": [a, b, c, d, e, f]` (todos finitos; ausente = identidad). Un punto local `(x, y)` pasa al espacio del padre así:

```
x' = a·x + c·y + e
y' = b·x + d·y + f
```

(la misma convención que `matrix(a b c d e f)` de SVG y de un canvas 2D). La transformación acumulada de un nodo es `T_padre ∘ T_nodo` (el nodo se transforma primero). Una matriz singular produce un nodo sin área visible; no es error.

## 3. Nodos

Todo nodo lleva `"type"`. Comparten estos campos opcionales:

| Campo | Tipo | Defecto | Significado |
|---|---|---|---|
| `id` | cadena | – | Etiqueta libre, para humanos y mensajes de error. No influye en el dibujo. |
| `transform` | 6 números | identidad | Ver §2. |
| `opacity` | número `0..=1` | `1` | Multiplica los cuatro canales del resultado del nodo (§5, paso 4). |
| `blend` | `normal` `multiply` `screen` `add` `light` `divide` (los dos últimos, desde 1.1) | `normal` | Cómo se compone el resultado del nodo sobre lo ya pintado en su padre (§6). |
| `blur` | número `0..=512` | `0` | Sigma del desenfoque gaussiano, en píxeles del lienzo (§7). Con `blur_v` es el sigma del eje `u` (§7.1). |
| `blur_v`, `blur_angle`, `blur_one_sided` | número `0..=512`, número (rad), booleano | `blur`, `0`, `false` | Desenfoque con un sigma por eje, girado y/o unilateral (§7.1). Aditivos: ausentes no cambian nada. |
| `mattes` | lista de matte | `[]` | Recortes explícitos (§8). |
| `piece` | procedencia (§3.4) | – | Desde 1.3. Identifica el nodo entre fotogramas; **no influye en el dibujo**. |

### 3.1 `group`

Contiene `children` (lista de nodos, de atrás hacia adelante). **Un grupo es siempre aislado**: sus hijos se componen entre sí sobre una capa transparente propia, y solo el resultado final del grupo (con su desenfoque, mattes, opacidad y mezcla) se compone con el padre. Anidamiento máximo: 64 niveles.

### 3.2 `shape`

Una forma con relleno y/o trazo. Campos propios:

- `geometry` (obligatorio), uno de:
  - `{ "path": "M 0 0 L 10 0 ..." }`: datos de ruta SVG (`M L H V C S Q T A Z`, absolutos y relativos), en coordenadas locales.
  - `{ "rect": { "x", "y", "width", "height", "radius": 0 } }`: rectángulo, con esquinas redondeadas opcionales.
  - `{ "ellipse": { "cx", "cy", "rx", "ry" } }`: elipse.
- `fill` (opcional): `{ "paint": <paint>, "rule": "nonzero" | "evenodd" }` (`nonzero` por defecto).
- `stroke` (opcional): `{ "paint": <paint>, "width": > 0, "cap": "butt" | "round" | "square", "join": "miter" | "round" | "bevel", "miter_limit": >= 1 (def. 4) }`. El ancho está en **unidades locales**: la transformación del nodo lo escala (y lo deforma) igual que a la geometría. Sin guiones en v1. `profile` (opcional, aditivo, no sube la versión): `"area"` (defecto) o `"line"`, el perfil del borde del trazo (**LN01**, abajo).

**Perfil de línea (LN01).** Con `profile: "line"` la región del trazo (su contorno con remates y uniones, ya transformado por el nodo) se convoluciona con un gaussiano de `σ = 0,36 px` y el alfa de cada píxel es la integral de ese resultado sobre el cuadrado del píxel: para una línea recta de ancho `w` px centrada en `c` (eje perpendicular), `alfa(i) = σ·[G((i+1−a)/σ) − G((i+1−b)/σ) − G((i−a)/σ) + G((i−b)/σ)]` con `a = c − w/2`, `b = c + w/2` y `G(z) = z·Φ(z) + e^(−z²/2)/√(2π)`. `σ` es **fijo en píxeles de salida** (no escala con el nodo); el ancho `w` sí escala, porque el trazo se calcula en el espacio local y se transforma. Es un cálculo directo (la cobertura de área del contorno a 16 × 16 celdas por píxel, ponderada con la integral exacta del núcleo `caja de píxel ⊛ gaussiano` en cada celda, separable), no un desenfoque posterior de la imagen. Procedencia: regla LN01, Sala A, medida en Harmony sobre escenas sintéticas, con trazos rectos a 0 y 90 grados (tolerancia de la regla: `max |alfa − medido| <= 0,06` por caso y mediana `<= 0,02`; pruebas: `crates/pegcraft-scene-ir/tests/linea_ln01.rs`). Límites: el `+0,047 px` de ancho que Harmony da a las líneas verticales **no** está (quien arma el ancho lo suma); solo el trazo lo lleva, el borde de un relleno no (no está medido por separado); `pegcraft-gpu` rasteriza en CPU un nodo con este perfil.

Una forma se rasteriza completa (relleno y luego trazo por encima, ambos con `source-over`) en una capa propia, y esa capa es lo que reciben el desenfoque, los mattes, la opacidad y la mezcla. Por tanto `opacity` sobre una forma afecta a la unión de relleno y trazo, no a cada uno por separado. Los bordes se suavizan con cobertura de 8 bits por píxel (antialias del rasterizador de formas); lo que cae en la rejilla entera sale exacto.

### 3.3 `image` (1.2)

Un mapa de bits **opaco** colocado en el lienzo. Reglas de origen: BMP01 (colocación y opacidad) y BMP02 (filtrado y alfa), medidas en Harmony con imágenes sintéticas; el contrato las enuncia sin referirse a ningún programa.

```json
{ "type": "image",
  "source": { "rgb": "<base64>", "width": 192, "height": 108 },
  "width": 192, "height": 108,
  "transform": [10, 0, 0, 10, 0, 0], "opacity": 0.4 }
```

- `source` (obligatorio): **exactamente uno** de
  - `{ "rgb": <base64 estándar con relleno>, "width": w, "height": h }`: `w·h·3` bytes RGB de 8 bits, filas **de arriba hacia abajo** (la esquina `(0, 0)` del archivo es la de arriba a la izquierda; no hay volteo), `1..=16384` por lado y `<= 2^26` texeles;
  - `{ "path": "carpeta/imagen.png" }`: un PNG **relativo a la carpeta del documento** (sin `..`, sin raíz, sin letra de unidad, `/` como separador). Quien lee el documento desde texto (`parse`) sin carpeta base rechaza una fuente `path`; `parse_en` y el binario (`pegcraft-render scene-ir`) usan la carpeta del archivo. De un PNG solo se leen los canales de color (ver abajo).
- `width`, `height` (opcionales, finitos, `> 0`): tamaño de la imagen en **unidades locales** (px antes de `transform`); ausentes valen el tamaño de la fuente. El rectángulo local de la imagen es `[0, width] × [0, height]` y cada texel `i, j` ocupa `[i·width/w, (i+1)·width/w] × [j·height/h, (j+1)·height/h]`.
- Los campos comunes (`id`, `transform`, `opacity`, `blend`, `blur`, `mattes`) valen como en §3 y se aplican en el orden de §5.

**Filtrado (BMP02).** La imagen es una función constante por texel (su color, alfa 1) sobre su rectángulo y transparente fuera. El valor de un píxel del lienzo es el **promedio de área exacto** de esa función bajo la transformación acumulada `T` del nodo, sobre el cuadrado del píxel `[i, i+1) × [j, j+1)` (filtro de caja exacto; no es vecino más cercano ni bilineal):

```
cobertura(i, j) = Σ_texel  área(cuadrado(i, j) ∩ T(texel))                (alfa del resultado, premultiplicado)
color(i, j)     = Σ_texel  área(cuadrado(i, j) ∩ T(texel)) · rgb(texel)   (premultiplicado)
```

Consecuencias: en una ampliación el interior de cada texel es plano y **solo el píxel de borde** mezcla, con la fracción de área exacta (un borde en `x = 350,769` da al píxel 350 el `0,769` del color de la izquierda); en una reducción el píxel promedia por área, sin aliasing (un tablero de 1 px a escala 0,5 da gris uniforme 128); con `T` una traslación entera y escala 1 el resultado es la copia píxel a píxel; un borde de la imagen que cae en un entero no mezcla. `T` puede girar, sesgar y voltear (determinante negativo); una matriz singular produce un nodo sin área. No hay corrección de gamma ni linealización: se promedian los valores codificados (§4).

**Alfa (BMP02).** La imagen no tiene alfa: el canal alfa de un PNG o de cualquier archivo **no se lee** y la imagen se dibuja opaca, con el color que traiga. La transparencia de la imagen en el lienzo sale solo de `opacity`, `mattes` y de lo que cae fuera de su rectángulo.

**Opacidad (BMP01).** `opacity` multiplica los cuatro canales del resultado (§5, paso 4) y el color recto queda igual: `opacity` 0,4 sobre una imagen blanca da `(255, 255, 255, 102)` exacto. La cobertura de un borde parcial se multiplica igual.

**Fuente `rgba` y filtro `sharp_bilinear` (TX02, aditivos).** Dos campos opcionales del nodo `image` que no suben la versión (un documento que no los usa rinde igual que antes; un lector anterior que los recibe los rechaza por campo desconocido, regla 4):

- `source.rgba`: en lugar de `rgb`, `w·h·4` bytes RGBA de 8 bits con **alfa recto** (sin premultiplicar), mismas reglas de tamaño y de base64 que `rgb` (con `width` y `height`). El alfa **sí se lee** (la regla «alfa» de BMP02 vale para `rgb` y `path`, que son opacos). Con el filtro `area`, cada texel aporta `área · alfa` a la cobertura y `área · alfa · color` al color (premultiplicado), y `opacity` multiplica el resultado como siempre.
- `filter`: `"area"` (defecto, el promedio de área exacto de arriba) o `"sharp_bilinear"` (bilineal afilado, regla `TX02`). Para cada píxel del lienzo se toma su **centro** `(i + 0,5; j + 0,5)`, se lleva con la inversa de la transformación acumulada al espacio de texeles `(u, v)` (el texel `(p, q)` ocupa `[p, p+1] × [q, q+1]`, su centro es `(p + 0,5; q + 0,5)`) y, con `tx = u − 0,5`, `p = floor(tx)`, `t = tx − p`, se pesa por eje
  `t' = clamp((t − 0,5)·s + 0,5, 0, 1)`
  con `s` = los píxeles del lienzo que mide un texel en ese eje (`|M·(width/w, 0)|` en `u` y `|M·(0, height/h)|` en `v`; con una matriz sin giro ni sesgo es la escala del eje). El píxel es la mezcla bilineal con esos pesos de los cuatro texeles `p, p+1` × `q, q+1` **premultiplicados** (cada color por su alfa), con los índices fuera de la imagen repetidos hacia el borde. Con `s = 1` es el bilineal normal; con `s` grande, la transición entre dos texeles dura exactamente un píxel. Un píxel cuyo centro cae fuera del rectángulo `[0, width] × [0, height]` del nodo queda transparente (borde duro, sin cobertura parcial: no está medido). Para `s < 1` se usa la misma fórmula (sin mipmaps; sin medir por debajo de 0,5). Con giro o sesgo se evalúa igual con las dos longitudes de arriba (no medido). `pegcraft-gpu` lo rasteriza en CPU, como todo nodo `image`. Pruebas: `tests/doradas_tx02.rs`.

**Filtro `sharp_box` y repetición `tile` (TX04, aditivos).** El filtro del párrafo anterior queda para quien ya lo usa; TX04 añade un valor de `filter` y un campo, tampoco suben la versión (un lector anterior que los recibe los rechaza por valor o campo desconocido):

- `filter: "sharp_box"`: el filtro **por eje** de la imagen. Con `s_u` y `s_v` los píxeles del lienzo que mide un texel a lo largo de `u` y de `v` (los de arriba), cada eje pesa `t' = clamp((t − 0,5)·s + 0,5, 0, 1)` si `s > 1` y `t' = t` (bilineal normal) si no. Si **algún** eje mide menos de 1 px por texel, el píxel es el promedio de caja de `8 × 8` muestras repartidas en su cuadrado (la muestra `(i, j)` en `((i + 0,5)/8, (j + 0,5)/8)` del píxel; cada una con los pesos de arriba y premultiplicada); si no, una sola muestra en el centro. No hay mipmaps. Sin `repeat`, una muestra fuera de `[0, width] × [0, height]` es transparente: con una sola muestra el borde es duro y con 64 hay cobertura parcial. Con giro, sesgo o espejo se evalúa igual (`transform` cualquiera con determinante distinto de cero).
- `repeat`: `"none"` (defecto) o `"tile"`. Con `tile` la imagen se repite en todo el plano con **la misma transformación** (sin espejo alterno ni estirado): el punto local `(x, y)` toma el texel `(x/sx mod w, y/sy mod h)` y los vecinos de la última fila o columna son los de la primera (la mezcla bilineal da la vuelta). No hay borde ni caja: el resultado cubre toda la ventana, y quien produce el documento lo acota con un `matte` o con el lienzo. `tile` exige `filter: "sharp_box"` (con `area` o `sharp_bilinear` el documento se rechaza). Una matriz singular no pinta nada. Pruebas: `tests/doradas_tx04.rs`.

**Colocación.** El contrato no sabe de páginas, campos ni reglas de alineación: quien produce el documento deja en `transform` la matriz archivo-px → lienzo ya resuelta (escala, centrado y cadena de transformaciones) y `source` describe solo los texeles.

### 3.4 `piece`: procedencia de un nodo (1.3)

Un nodo cualquiera (grupo, forma, imagen, o la fuente de un matte) puede llevar `"piece"`. **No cambia ni un píxel de la salida**: ni el rasterizador ni este contrato la interpretan. Existe para quien produce una *secuencia* de documentos (uno por fotograma) y necesita saber qué nodo de un fotograma es el mismo de otro, y recuperar por pieza lo que el documento ya resuelto no conserva (la matriz de origen, el orden, la profundidad).

```json
"piece": { "key": "A@0.2", "source": "origen/A", "ports": [0, 2], "matrix": [1, 0, 0, 1, 3.5, -2], "order": 1, "depth": 0.25, "extra": { "cualquier": "cosa" } }
```

| Campo | Tipo | Obligatorio | Significado |
|---|---|---|---|
| `key` | cadena no vacía | sí | Identidad estable de la pieza **entre fotogramas**: el mismo `key` en dos documentos es la misma pieza. El productor lo hace único dentro de un documento. |
| `source` | cadena | no | Etiqueta de origen, libre. |
| `ports` | lista de enteros `>= 0` | no (`[]`) | Camino de puertos por el que la pieza entra a cada composición del origen. Libre para el contrato. |
| `matrix` | 6 números finitos | no | Matriz de origen `[a, b, c, d, e, f]` con la convención de §2, **en las unidades que use el productor** (no son píxeles del lienzo; el productor las declara aparte). |
| `order` | entero `>= 0` | no | Posición de la pieza en el orden de pintado del documento (0 = la primera que se pinta). |
| `depth` | número finito | no | Profundidad de origen, libre. |
| `extra` | objeto JSON | no | Metadatos libres del productor (recorte, efecto, avisos...). El contrato solo exige que sea un objeto. |

Reglas: `piece` en un documento anterior a 1.3 es error de validación; un campo desconocido dentro de `piece` es error; `key` vacía, `matrix`/`depth` no finitos o `extra` que no sea un objeto son error. **Compatibilidad:** un documento sin `piece` puede seguir declarando `1`, `1.1` o `1.2` y lo lee cualquier lector; uno con `piece` declara `1.3`, y quitando todos sus `piece` y declarando `1.2` (o `1.1` si no usa `image`) se obtiene un documento que cualquier lector 1.2 lee y que rinde **exactamente** lo mismo (lo comprueba `tests/doradas_v1_3.rs`). Un lector 1.2 que recibe el 1.3 sin quitar nada lo rechaza, como pide §9 para toda versión que no conoce.

### Paints

| `type` | Campos | Significado |
|---|---|---|
| `solid` | `color` | Color uniforme. |
| `linear` | `x1 y1 x2 y2 stops` | Degradado lineal del punto 1 al 2. |
| `radial` | `cx cy r stops` | Degradado radial centrado en `(cx, cy)`, de radio `r > 0`. |

Las coordenadas del degradado están en el **espacio local de la forma** (se transforman con ella). `stops` es una lista no vacía de `{ "offset": 0..=1, "color" }` con offsets no decrecientes. Para un punto con parámetro `t` (proyección sobre el segmento en `linear`; distancia al centro dividida por `r` en `radial`; ambos medidos en el centro del píxel), el color es la **interpolación lineal por canal, sobre colores sin premultiplicar (RGBA codificado)**, entre las dos paradas que lo rodean; `t` fuera de `[0, 1]` toma la parada extrema (relleno por extensión, *pad*). Después se premultiplica. Una sola parada equivale a un color uniforme.

## 4. Representación interna

Cada nodo se rasteriza a una capa RGBA **premultiplicada** (el color de cada canal ya multiplicado por el alfa), con canales en coma flotante de 32 bits entre operaciones. **Solo se cuantiza a 8 bits al emitir la imagen final**, redondeando al entero más cercano (`floor(v·255 + 0,5)`); la excepción es el rasterizador de formas, que entrega cobertura y color en 8 bits (de ahí las tolerancias de §10). Los PNG se escriben sin premultiplicar.

Se elige premultiplicado porque las fórmulas de mezcla (§6), el desenfoque (§7) y los mattes (§8) son lineales o cerradas en esa representación y evitan halos oscuros en los bordes translúcidos.

## 5. Orden de operaciones de un nodo

Para cada nodo, con `T` su transformación acumulada y `P` la de su padre:

1. **Contenido.** Grupo: componer sus hijos (cada uno ya terminado por estos mismos pasos) con la mezcla de cada hijo sobre una capa transparente. Forma: rasterizar relleno y trazo con `T`.
2. **Desenfoque** (§7), si `blur > 0`, sobre la capa completa.
3. **Mattes** (§8), en el orden de la lista, cada uno multiplicando la capa. Los mattes se evalúan **en el espacio del padre (`P`), no en el del nodo**: su posición no depende de la transformación del nodo recortado.
4. **Opacidad.** Los cuatro canales se multiplican por `opacity`.
5. **Mezcla** (§6) del resultado sobre el contenido ya pintado del padre.

Decisiones que se desprenden de este orden:

- El desenfoque va **antes** del matte: un nodo desenfocado y luego recortado conserva el borde duro del matte. Quien quiera un borde recortado y suavizado anida: un grupo con `blur` que contiene un nodo con matte, o desenfoca el propio matte (su `blur` se aplica en su paso 2).
- La opacidad va **después** de los mattes y se aplica una sola vez al resultado: la opacidad de un grupo no deja ver a sus hijos entre sí.
- El nivel superior no es un grupo aislado: sus nodos se componen sobre el lienzo, inicializado con `canvas.background`. Así `multiply`, `screen` y `add` a nivel superior ven el fondo.

## 6. Modos de mezcla

Con `S = (Cs, As)` la capa fuente (premultiplicada) y `D = (Cd, Ad)` el destino, por canal de color; el alfa resultante es `Ao`.

| Modo | Color resultante `Co` | Alfa resultante `Ao` |
|---|---|---|
| `normal` | `Cs + Cd·(1 − As)` | `As + Ad·(1 − As)` |
| `multiply` | `Cs·(1 − Ad) + Cd·(1 − As) + Cs·Cd` | `As + Ad − As·Ad` |
| `screen` | `Cs + Cd − Cs·Cd` | `As + Ad − As·Ad` |
| `add` | `min(Cs + Cd, Ao)` | `As + Ad − As·Ad` |
| `light` (1.1) | `min(Cs + Cd, 1)` | `max(Ad, max_c Co)` |
| `divide` (1.1) | `min(1, Cd·((1 − a) + a / c))`, `a = As`, `c = Cs / As` | `max(Ad, max_c Co)` |

`add` es el brillo aditivo (*glow*): suma los colores premultiplicados y se acota por el alfa resultante para que el premultiplicado siga siendo válido (`Co ≤ Ao`). Con destino opaco equivale a la suma saturada a 1. Si `As = 0` el nodo no cambia nada. Sobre un destino vacío (`Ad = 0`) `normal`, `multiply`, `screen` y `add` devuelven la fuente.

**`light` (1.1)** es la suma de luz de un resplandor: suma los colores premultiplicados y los acota a 1, **no** al alfa resultante; el alfa del destino nunca baja y sube lo justo para que `Co ≤ Ao` (`Ao = max(Ad, max_c Co)`). No usa la unión `As + Ad − As·Ad`. Con destino opaco coincide con `add`; con destino translúcido difiere de `add` (hasta 54/255 en color y 38/255 en alfa). Sobre un destino vacío devuelve `Co = Cs` y `Ao = max_c Cs`. Es un modo propio: `add` no cambia.

**`divide` (1.1)** divide el destino por el color recto de la fuente, ponderado por la cobertura de la fuente `a = As` (con `a = 1` es `Cd / c`; con `a → 0` no cambia nada). `c = Cs / As` es el color sin premultiplicar de la fuente, por canal, en `[0, 1]`: el color de una fuente nunca supera 1, así que con este modo solo se puede **aclarar** (`Cd / c ≥ Cd`). Si hiciera falta un divisor mayor que 1 (oscurecer), la misma fórmula se obtiene con `multiply` y color `1/c`, exacta con destino opaco. `Cd = 0` da 0; `c = 0` con `Cd > 0` da 1 (sin NaN). Con `a = 1` sobre un destino opaco, `Co = min(1, Cd / c)`.

## 7. Desenfoque gaussiano

`blur` es el sigma `σ` en píxeles del lienzo (no se escala con la transformación del nodo). Se aplica a los cuatro canales premultiplicados, separable (primero horizontal, luego vertical), con un núcleo discreto

```
w[i] = exp(−i² / (2σ²)) / Z,   i ∈ [−r, r],   r = ceil(3σ),   Z = Σ exp(−i² / (2σ²))
```

sobre píxeles enteros (el píxel muestrea los píxeles a `i` posiciones de distancia). **Desde v1.1 el contenido que cae fuera del lienzo cuenta**: el nodo desenfocado se rasteriza en un lienzo de trabajo ampliado `m = ceil(3σ)` píxeles por cada lado, se desenfoca ahí y **solo después** se recorta al tamaño del lienzo (antes de los mattes, §5). El núcleo no se renormaliza en el borde del lienzo ampliado (fuera de él es cero), pero ese borde queda a `≥ 3σ` del lienzo, de modo que lo que falta pesa menos de un 0,14 %. Un hijo con su propio `blur` dentro de un grupo se amplía respecto del lienzo (ya ampliado) de su padre: lo que cae fuera de ese lienzo ampliado no cuenta. En v1 lo de fuera del lienzo era transparente y el borde se aclaraba hacia el interior (error de 7/255 junto al borde frente al motor de referencia); ese comportamiento ya no existe. `σ < 0,05` equivale a no desenfocar. Consecuencia útil: un borde recto desenfocado vale `Φ(d/σ)` a distancia `d` del borde (por ejemplo `Φ(0,125) = 0,5497` para `σ = 4` en el píxel contiguo al borde), y un semiplano que sale del lienzo vale lo mismo en la columna 0.

### 7.1 Desenfoque con un sigma por eje, `blur_angle` y `blur_one_sided` (BL07)

Tres campos **opcionales** de todo nodo, con un defecto que reproduce el comportamiento de §7 (sin ellos, o con un desenfoque isotrópico, la imagen es byte a byte la de siempre):

| Campo | Tipo | Defecto | Significado |
|---|---|---|---|
| `blur_v` | número `0..=512` | el valor de `blur` | Sigma del eje `v`, perpendicular al eje `u`. `blur` pasa a ser el sigma del eje `u`. |
| `blur_angle` | número finito (radianes) | `0` | Dirección del eje `u`: `(cos a, sin a)` con **x a la derecha e y hacia abajo** (sentido horario en pantalla). `v` es la perpendicular. Sin efecto si `blur_v` es igual a `blur` y no es unilateral. |
| `blur_one_sided` | booleano | `false` | El núcleo del eje `u` es la **mitad** `u >= 0` del gaussiano (con el mismo sigma, normalizada a suma 1) y el contenido se corre hacia `+u`. El eje `v` sigue siendo simétrico. |

Cada eje usa la ley de §7 con su propio sigma (`r = ceil(3σ)` por eje); un eje con sigma `< 0,05` no desenfoca. El núcleo es `exp(−u²/2σu² − v²/2σv²)`, truncado a `3σ` por eje, normalizado a suma 1 y sin renormalizar en el borde del lienzo de trabajo (que se amplía `ceil(3 max σ)` por lado, como en §7). El orden de operaciones (§5) no cambia.

- **Ángulos múltiplos de 90°** (`u` sobre un eje de la imagen): separable y exacto. Se hace siempre primero el paso en x y después el de y, de modo que `blur_angle = π/2` con `(blur, blur_v) = (a, b)` es **idéntico bit a bit** a `blur_angle = 0` con `(b, a)`, y `π` equivale a `0` si no es unilateral.
- **Cualquier otro ángulo:** dos pasos de línea (primero a lo largo de `u`, después de `v`), muestreando la capa de forma bilineal. Aproxima el núcleo girado con el suavizado de la interpolación (varianza `<= 0,25 px²` por paso); medido contra el núcleo 2D directo, el error máximo del alfa es 1,3 a 1,7 / 255 sobre un disco (`layer.rs`, prueba `el_nucleo_girado_se_parece_al_exacto`). El corte `u >= 0` del unilateral cae en la rejilla de otro modo que en el núcleo 2D directo: para el unilateral inclinado se comprueban el corrimiento del centroide (0,79σ) y la varianza, no el píxel.
- Una capa de más de 1920 × 1080 con ángulo oblicuo y sigmas del orden de 100 cuesta del orden de segundos (el núcleo no es separable sobre la rejilla); los ejes alineados, décimas de segundo.
- `pegcraft-gpu` no lo implementa: un nodo con desenfoque activo (en cualquiera de los dos ejes) se rasteriza en CPU, como el isotrópico.

**Compatibilidad.** Los campos no suben la versión (`scene_ir` sigue siendo `1`…`1.3`): un documento que no los usa se lee igual en un lector anterior; uno que los usa lo rechaza un lector anterior (campo desconocido, regla 4 de la introducción), porque ese lector no sabría dibujarlo. Los productores los escriben solo cuando el desenfoque no es isotrópico.

**Origen de los números.** Las leyes de sigma por eje, el sentido del ángulo y la mitad del núcleo salen de la regla `BL07` (Harmony 24.0.2, 1920 × 1080): `σ = 0,9872 k` hasta `k = 40` y `σ = 0,9873 k − 1,166` desde `k = 41` (medido hasta `k = 100` isotrópico y `k = 162` por eje; el productor la aplica, el contrato no la fija). Sin medir: 960 × 540 con `k > 21`, `Iterations > 1` con `k > 21` y el borde del lienzo con `k` grande.

## 8. Mattes

```json
"mattes": [ { "source": <nodo>, "mode": "inside" | "outside" } ]
```

`source` es un nodo cualquiera (forma o grupo) que se renderiza completo con sus propios pasos de §5 en el espacio del **padre** del nodo recortado. Su **alfa** (nunca su color) es el matte `m`. El factor que multiplica a los cuatro canales de la capa recortada es:

- `inside`: `m` (queda lo que está bajo el matte).
- `outside`: `1 − m` (queda lo que no está bajo el matte).

Como `source` es un nodo, un matte puede tener su propio desenfoque (borde suave), su propia opacidad y **sus propios mattes** (recortes anidados). Varios elementos en la lista se aplican en orden y sus factores se multiplican (intersección; `outside` con un matte pequeño perfora un agujero).

## 9. Validación

`parse`/`render` rechazan, con un mensaje que incluye la ruta del campo (`layers[1].children[0].opacity: …`): versión distinta de 1; lienzo fuera de rango; colores mal formados; `opacity` fuera de `0..=1`; `blur` o `blur_v` negativo, no finito o `> 512`; `blur_angle` no finito; matrices con valores no finitos; rutas SVG no analizables; `scene_ir` distinto de `1`, `1.1`, `1.2` y `1.3`; `piece` en un documento anterior a 1.3, con `key` vacía, con `matrix` o `depth` no finitos, con `extra` que no sea un objeto o con campos desconocidos; `light` o `divide` en un documento `1`; un nodo `image` en un documento anterior a `1.2`; una fuente `image` con `path` y `rgb` a la vez (o ninguno), con `rgb` sin `width`/`height` o de otro largo que `w·h·3` bytes, con base64 mal formado o con una `path` absoluta o con `..`; `image.width`/`height` no finitos o `<= 0`; paradas vacías, fuera de `0..=1` o decrecientes; `stroke.width <= 0`; radios negativos; `type`, `blend`, `mode`, `cap` o `join` desconocidos; campos desconocidos; anidamiento mayor que 64.

## 10. Tolerancias declaradas de las imágenes doradas

Las doradas son analíticas (valores esperados de píxel calculados, no PNG guardados). Tolerancia por canal sobre 8 bits:

| Tolerancia | Casos |
|---|---|
| 0 | geometría alineada a la rejilla; colores sin mezcla; trazos con bordes en enteros; rellenos con regla `evenodd`/`nonzero`; imágenes (§3.3) con bordes en la rejilla entera o copia píxel a píxel; la ruta rápida y la lenta, también con imágenes |
| 1 | una composición con redondeo (opacidad, `multiply`, `add`, `light`, `screen`, mattes sobre fondo); cuantización de salida; imágenes con borde fraccionario o reducidas (promedio de área en `f32`) |
| 2 | degradados (paradas cuantizadas a 8 bits por el rasterizador de formas), desenfoques (integral gaussiana frente al núcleo discreto, también junto al borde del lienzo) y `light` / `divide` sobre destino translúcido (fondo premultiplicado cuantizado a 8 bits) |

El área de una elipse se comprueba con un margen de ±4 px² sobre `π r²` (antialias del contorno).

## 11. Fuera de v1 (reservado)

Trazos con guiones; mattes de luminancia; `blur` de caja (el direccional con ejes, ángulo y mitad del núcleo es §7.1); modos de mezcla adicionales (`overlay`, `difference`, `color`…); texto como nodo (quien produce el documento convierte el texto a `shape`); imágenes con otros filtros que `area`, `sharp_bilinear` y `sharp_box` (bicúbico, bilineal puro) o con otra repetición que `tile` (espejo alterno, estirado); degradados cónicos o con foco; extensión de degradado distinta de *pad*; grupos no aislados (paso de mezcla a través); animación (un `scene_ir` es **un** fotograma). Añadir cualquiera exige subir la versión o un campo nuevo con defecto que reproduzca el comportamiento actual.

## 12. Cómo se usa

```powershell
# biblioteca: pegcraft_scene_ir::{parse, render, render_json}; binario del workspace:
cargo build --release --manifest-path crates/Cargo.toml -p pegcraft-render
crates\target\release\pegcraft-render.exe scene-ir ruta\a\escena_ir.json --out salida.png
# pruebas doradas
cargo test --manifest-path crates/Cargo.toml -p pegcraft-scene-ir   # doradas.rs (v1), doradas_v1_1.rs, doradas_v1_2.rs (imágenes), doradas_v1_3.rs (procedencia) y la equivalencia rápido/lento
# el mismo contrato por GPU (vello); sin --fallback-cpu, lo que vello no dibuja es un error (codigo 3), nunca una imagen distinta
crates\target\release\pegcraft-gpu.exe scene-ir ruta\a\escena_ir.json --out salida.png [--fallback-cpu]
# paridad GPU <-> CPU (se salta con aviso si no hay adaptador wgpu; PEGCRAFT_GPU_REQUIERE=1 la vuelve obligatoria)
cargo test --release --manifest-path crates/Cargo.toml -p pegcraft-gpu
```

La GPU no cambia el contrato: la semántica normativa es la de este documento y la del rasterizador CPU de referencia. Qué parte de §3 a §8 dibuja
vello, cuál pasa a CPU por nodo y con qué tolerancias coinciden los dos rasterizadores está en [`../informes/paso-5-gpu.md`](../informes/paso-5-gpu.md).

`scene_ir` es el único modo de `pegcraft-render` y de `pegcraft-gpu`: el modo anterior (`escena.json` + SVG por dibujo del horneador retirado) se quitó el 30-11-2026 y sus binarios ya no aceptan ese formato (código de salida 2).

## 13. Historial de versiones

Extensión aditiva sin subir la versión (BL07, paso 5j): los campos opcionales `blur_v`, `blur_angle` y `blur_one_sided` (§7.1). Un documento que no los usa rinde igual que antes.

Extensión aditiva sin subir la versión (TX02, paso 5m): `source.rgba` y `filter` del nodo `image` (§3.3). Un documento que no los usa rinde igual que antes.

| Versión | Cambios |
|---|---|
| 1 | Contrato inicial (formas, grupos aislados, mattes, `normal` `multiply` `screen` `add`, desenfoque, degradados). |
| 1.1 | **Aditivos:** modos `light` y `divide` (§6), que exigen `scene_ir: 1.1`. **Cambio de semántica del desenfoque (§7):** lo que cae fuera del lienzo cuenta (lienzo de trabajo ampliado `ceil(3σ)`); un documento `1` se rasteriza también con esta semántica. `add` no cambia. |
| 1.2 | **Aditivo:** el nodo `image` (§3.3): mapa de bits RGB opaco (embebido en base64 o PNG relativo), tamaño local, `transform`, `opacity`, filtrado por promedio de área exacto; `image` en un documento anterior a 1.2 es error de validación. Las dos rutas del rasterizador lo implementan y la prueba de equivalencia lo cubre. Un documento 1 o 1.1 rinde igual que antes. |
| 1.3 | **Aditivo:** el campo opcional `piece` (§3.4): identidad estable del nodo entre fotogramas y su procedencia (matriz de origen, orden, profundidad, metadatos libres). No cambia la imagen; exige `scene_ir: 1.3`. Un documento 1, 1.1 o 1.2 rinde igual que antes; `pegcraft-render` y `pegcraft-gpu` aceptan 1.3 e ignoran `piece`. |
