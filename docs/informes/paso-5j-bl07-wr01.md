# Paso 5j: BL07 (desenfoque fuera de lo medido, direccional con `Angle` y `Bidirectional`) y WR01 (varios WRITE encendidos)

Sala B. Entrega de Sala A: reglas `BL07` y `WR01` y sus casos (`tests/datos/bl07_casos.json`, `tests/datos/wr01_casos.json`; escenas sintéticas abstractas, Harmony 24.0.2 `-batch`). Rama `lector-bl07`, desde `lector` en `7447ad8`.

## Qué cambia

| Regla | Antes | Ahora |
|---|---|---|
| BL07, `σ(k)` | `σ = 0,985 k`; aviso «no extrapolar» con `k > 21` | `σ = 0,9872 k` (`k <= 40`) y `σ = 0,9873 k − 1,166` (`k >= 41`); sin aviso hasta `k = 100` (isotrópico) y `k = 162` por eje (direccional) |
| BL07, `Angle` | ignorado | gira el eje H a `(cos a, sin a)`, x a la derecha, y hacia abajo |
| BL07, `Horizontal != Vertical` | se omitía el desenfoque, con aviso | un sigma por eje, cada uno con la misma ley |
| BL07, `Bidirectional = N` con `Directional = Y` | ignorado | media gaussiana (`u >= 0`) sobre el eje H; el contenido se corre hacia `+u` |
| WR01 | el primer WRITE encendido en el orden del *documento* (profundidad primero) | el primero en el orden de Harmony (`getNodes`): los de la raíz antes que los de los grupos; avisos nuevos |

## Cómo

**Contrato `scene_ir` (aditivo).** Tres campos opcionales en todo nodo: `blur_v` (sigma del eje perpendicular; defecto `blur`), `blur_angle` (radianes; defecto 0) y `blur_one_sided` (defecto `false`). Con los defectos la imagen es byte a byte la de siempre (prueba `sin_los_campos_nuevos_o_isotropico_es_la_imagen_de_siempre`). **No suben la versión**: un documento que no los usa se lee igual en un lector anterior; uno que los usa lo rechaza un lector anterior (campo desconocido, regla 4 del contrato). Documentado en `docs/formato/scene-ir.md` §7.1; el productor solo los escribe si el desenfoque no es isotrópico.

**Rasterizador** (`crates/pegcraft-scene-ir`). `Layer::blur_dir` (`layer.rs`) y `Tile::desenfoca_dir` (`fast.rs`, que vuelca el tile en una capa y llama a la misma función: el rápido y el lento coinciden por construcción, prueba `rapido_y_lento_coinciden_con_los_campos_nuevos`).
- Ángulos múltiplos de 90°: pasos 1D exactos, siempre x antes que y. `blur_angle = π/2` con `(a, b)` es idéntico bit a bit a `0` con `(b, a)`.
- Otros ángulos: dos pasos de línea (a lo largo de `u`, luego de `v`) con muestreo bilineal. Es una aproximación (el núcleo 2D directo costaría ~10¹¹ operaciones con `k` grande). Error máximo del alfa contra el núcleo 2D directo, sobre un disco, con `σ = (8, 3)`: ver «Números».
- `pegcraft-gpu`: un nodo con desenfoque activo en cualquier eje cae a CPU, como el isotrópico (`ir.rs`). No se tocó el binario GPU más allá de ese plan y de un campo nuevo en un literal.

**Horneador** (`bake2`). `efectos.sigma_de_k` (ley por tramos), `fx_blur` emite `blur`/`blur_v`/`blur_angle`/`blur_one_sided`, `_avisos_bl07` avisa lo no medido. Un matte uniforme (BL03) escala los dos sigmas.

**WR01** (`hornear.elegir_salida`). Cada WRITE se renderiza solo desde su cadena (ya era así). La referencia es el primer WRITE encendido ordenado por (profundidad, orden del documento). `_avisos_varios_write`: informativo «`WR01: N nodos WRITE encendidos: la referencia es la del primero...`» (clasificado como `apilado_aviso`, como antes), más tres avisos de lo no resuelto (ver abajo). Sin WRITE encendido se mantiene el primer DISPLAY.

## Avisos (lo que la entrega declara sin medir va con aviso, no inventado)

| Caso | Aviso |
|---|---|
| `k` > 100 (isotrópico) o > 162 (por eje) | `BL07: k = N ... fuera de lo medido, se extrapola la ley de sigma(k)` |
| `Iterations > 1` con `k > 21` | `BL07: Iterations = n con k = N ...` (se suman varianzas como con `k` pequeño) |
| `Iterations > 1` con `Bidirectional = N` | `BL07: ... no medido (el corrimiento se multiplicaría)` |
| ancho distinto de 1920 con `k > 21` | `BL07: k = N a W px de ancho ...: sigma(k) solo se midió a 1920x1080` |
| el primer WRITE no se llama `Write` (varios encendidos) | `WR01: ... 'primero en el archivo' y 'WRITE llamado Write' no se distinguieron al medir` |
| dos WRITE encendidos con el mismo `drawingName`/`leadingZeros`/`drawingType` | `WR01: ... escriben en la misma ruta de salida ...: la referencia no es reproducible` |
| WRITE en un grupo dentro de otro grupo | `WR01: ... solo se midió el orden raíz antes que un nivel de grupos` |

**Sin aviso (lo digo aquí): el borde del lienzo con `k` grande.** Sigue valiendo la semántica de BL04 (el contenido de fuera cuenta); no hay forma barata de saber si el contenido toca el borde en el horneador. **GLOW y MATTE_BLUR con `k > 21`** siguen con la ley de GL02 (que ya avisa pasado `x = 16`); la meseta `k = 40 → 41` no se midió en ellos (pendiente declarado por Sala A: serie GL con `k = 38..44`).

## Desacuerdo con el encargo

El encargo decía «un WRITE dentro de un grupo cuenta en su posición del archivo». La regla `WR01` y su caso `write_en_grupo_a` dicen lo contrario: `getNodes` devuelve los de la raíz primero (`[wb, wc, GA/wa]`) y «un WRITE en un grupo no es el primero aunque lo sea en el archivo». Se siguió la entrega. Antes, el motor ya elegía el primero, pero en orden de documento con los grupos en su sitio: con un grupo antes de la raíz elegía otro WRITE que Harmony (prueba `test_los_write_de_la_raiz_van_antes_que_los_de_los_grupos`).

## Números (salidas crudas de las pruebas)

- Respuesta del desenfoque contra los casos de `casos_BL07.json` (test `TestBL07Imagen`, placa de 100 px, alfa 0,7, 1920x1080):

| caso | corrimiento (x, y) obtenido | esperado |
|---|---|---|
| `bi_a0_h20v0` | (40,95; 0,00) | (40,9; 0,0) |
| `bi_a90_h20v0` | (0,00; 40,95) | (−0,0; 40,91) |
| `bi_a180_h20v0` | (−40,95; 0,00) | (−40,9; 0,0) |
| `bi_a270_h20v0` | (−0,00; −40,95) | (0,0; −40,9) |
| `bi_a45_h20v0` | (28,93; 28,93) | (28,88; 28,88) |
| `bi_a135_h20v0` | (−28,93; 28,93) | (−28,89; 28,88) |
| `bi_a30_h20v0` | (35,46; 20,47) | (35,35; 20,41) |
| `bi_a0_h20v8` | (40,91; −0,00) | (40,89; 0,0) |
| `bi_a45_h20v20` | (28,89; 28,89) | (28,87; 28,87) |

| caso | varianza añadida xx, yy, xy obtenida | esperada |
|---|---|---|
| `a30_h20v8` | 2071,9; 964,8; 958,7 | 2045,2; 952,4; 946,1 |
| `am45_h20v8` | 1517,7; 1517,7; −1106,8 | 1497,6; 1499,9; −1097,5 |
| `a180_h20v8` | 2625,8; 413,3; 0,0 | 2595,5; 406,7; −2,2 |
| `a45_h14v14` | 1284,1; 1284,1; −0,0 | 1256,4; 1257,8; −2,1 |
| `bi_a0_h20v0` | 952,0; −0,0; −0,0 | 911,6; 0,7; −2,1 |
| `bi_a30_h20v0` | 712,9; 237,7; 411,6 | 684,8; 229,4; 393,8 |
| `bi_a0_h20v8` | 945,8; 415,9; 0,0 | 909,4; 408,1; −2,2 |

  La varianza sale 1 a 4,4 % **por encima** de la medida de Harmony en todos los casos (la mayor diferencia, `bi_a0_h20v0`, +4,4 %): Harmony queda algo más estrecho. El corrimiento coincide a 0,15 px. La prueba admite 6 % en varianza y 2,5 px en corrimiento.
- No se pudo reproducir el «error de imagen contra Harmony» de los casos (no hay imágenes de Harmony en la entrega); lo sustituyen los momentos de arriba y, para la forma del núcleo girado, el núcleo 2D directo: error máximo del alfa 1,27 / 255 (giro 30°), 1,67 / 255 (45° y −45°) con `σ = (8, 3)` (`layer.rs`, `el_nucleo_girado_se_parece_al_exacto`). El unilateral inclinado contra ese mismo núcleo 2D dio 12,1 / 255 en un ensayo, porque el corte `u >= 0` cae en la rejilla de otro modo en el núcleo 2D directo y en el muestreo por línea; no se compara píxel a píxel y se prueba por corrimiento y varianza (arriba). Sala A midió 3,4 a 3,5 / 255 contra Harmony para 30°, 45° y 135° con su modelo: no sé cuál de los dos tratamientos del corte es el de Harmony.
- Tiempos (1920x1080, una placa): `d_h60v20` (σ 158 × 52, eje alineado) 0,1 s; `h60v20` con ángulo 30° (dos pasos bilineales) 1,9 s.
- `σ(k)`: los 11 casos isotrópicos de `casos_BL07.json` dan `sigma_ley_px` a 0,01 px y están a menos de `tolerancia_sigma_px` (0,25) del medido; los casos direccionales, a menos de 1,5 % en sigma por eje.
- WR01: los 13 casos con dato de `casos_WR01.json` tienen prueba (`test_los_casos_del_banco_estan_todos_cubiertos`); `render_script_de_apagado` es de un script de Harmony y no aplica a este motor (omite el WRITE apagado, como la CLI).

## Mutaciones (una por criterio, salida en rojo; `tools/mutar.py`, todas restauradas por sha256)

| Mutación | Resultado |
|---|---|
| `σ` vieja `0,985 k` para `k >= 41` | ROJO (`40.385 != 39.3133`, 4 fallos) |
| `Angle` ignorado (emisión) | ROJO (`2625.8 != 2045.2`, 3 fallos y 1 error) |
| `Angle` ignorado (rasterizador) | ROJO (4 fallos de 10) |
| `Angle` con y hacia arriba (emisión) | ROJO (`-958.7 != 946.1`) |
| `Angle` con y hacia arriba (rasterizador) | ROJO (3 fallos de 10) |
| `Bidirectional = N` simétrico (emisión) | ROJO (`dx -0.00 != 40.9`) |
| `Bidirectional = N` simétrico (rasterizador) | ROJO (1 fallo de 10) |
| último WRITE en vez del primero | ROJO (`'azul' != 'verde'`, 6 fallos) |
| grupos antes que la raíz | ROJO (`'rojo' != 'verde'`) |

## Gate

| Comando | Resultado |
|---|---|
| `cargo test --workspace --offline --release` (`crates`) | 32 suites, 253 pasan, 0 fallan |
| `unittest discover -s tests` (Python de ComfyUI) | `Ran 612 tests` `OK` |
| `unittest discover -s sightread/tests -t .` (`-I`) | `Ran 307 tests` `OK` |
| `unittest discover -s tools/publicar` (`-I`) | `Ran 14 tests` `OK` |

Pruebas viejas corregidas citando BL07: `tests/test_bake2_3c.py` esperaba `σ = 0,985 k` (ahora `0,9872 k`; igual hasta `k = 40`), «`Horizontal != Vertical` se omite con aviso» (ahora se emite) y «`k = 54 > 21` avisa» (ahora avisa pasado 100).

## Binarios

Se tocaron los crates: hay que recompilar `pegcraft-render` y `pegcraft-gpu` (`cargo build --release --offline -p pegcraft-render -p pegcraft-gpu`, con `CARGO_TARGET_DIR` fuera del árbol si el disco del repositorio va justo) y apuntar `PEGCRAFT_EXE` y `PEGCRAFT_GPU_EXE` a los binarios nuevos: los anteriores ignoran `blur_v`, `blur_angle` y `blur_one_sided` o rechazan el documento.
