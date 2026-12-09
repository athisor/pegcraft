# sightread

Lectores de **sala limpia** de los formatos de escena de Harmony, solo con la biblioteca estándar de Python (3.11 o más nuevo):

| Subpaquete | Lee |
|---|---|
| `sightread.lector` | escenas `.xstage`: grafo de nodos y cables, columnas (exposición, funciones Bézier, trayectorias 3D) y evaluación de un nodo en un fotograma |
| `sightread.tvg` | dibujos vectoriales `.tvg` (decodificación y conversión a SVG) |
| `sightread.plt` | paletas `.plt` / `palette-library` (colores y degradados) |

Además: `sightread.rutas` (búsqueda de archivos tolerante a mayúsculas) y `sightread.sintetico` (generador de escenas y dibujos sintéticos, con el cálculo de sus valores esperados).

> Implementación de sala limpia: parte de observar archivos propios y de medir un programa como caja negra sobre escenas sintéticas, sin código ni
> documentación del fabricante. **No está afiliado a Toon Boom Animation Inc.**; «Harmony» es marca de su dueño y aquí solo nombra el formato.
> De dónde sale cada regla: [`docs/PROCEDENCIA.md`](docs/PROCEDENCIA.md). Licencia `MIT OR Apache-2.0`.

## Uso

```python
from sightread.lector import abrir, Evaluador
from sightread.tvg import decodificar, a_svg
from sightread import plt

escena = abrir("escena.xstage")
```

El nombre que se importa es `sightread`, así que **la carpeta del repositorio debe llamarse `sightread`** (en pegcraft es `sightread/` en la raíz). Si algún día va a PyPI,
la distribución se llama `sightreader` (el nombre `sightread` está reservado allí); el paquete sigue siendo `sightread`.

Un solo modo de evaluación, `"harmony"` (medido; `Evaluador(escena)`). El modo de compatibilidad `"paridad"` se retiró el 30-11-2026 (etiqueta git `antes-del-retiro-paridad`; ver `docs/PROCEDENCIA.md`).

## Pruebas

Desde la raíz del repositorio (PowerShell 5.1):

```powershell
python -I -m unittest discover -s . -t .. -p "test_*.py"
```

`-t ..` hace que el directorio padre sea la raíz de importación, de modo que el paquete se importa como `sightread`. Las pruebas son sintéticas: los fixtures de
`tests/fixtures/lector/casos/` los genera `sintetico/generador.py` desde una especificación JSON (ver `sintetico/LEEME.md`). No hay escenas de producción.

Si el repositorio está dentro de otro (pegcraft), desde la raíz de ese:

```powershell
python -I -m unittest discover -s sightread -t . -p "test_*.py"
```

## Censo de robustez (`tools/censo.py`)

Pasa la API pública por todos los `.xstage`, `.tvg` y `.plt` de unas carpetas, en solo lectura, y deja una línea JSON por archivo: `ok` / `error`
(tipo de excepción, mensaje corto, paso y línea donde falló) / `timeout`, los segundos, y en los `.xstage` los tipos de nodo que el evaluador no
reconoce y los atributos de PEG/READ que no lee. Se reanuda (salta lo que ya está en la salida) y salta respaldos (`*~`, `.bak`).

```powershell
$env:PYTHONIOENCODING='utf-8'
python -I tools\censo.py correr CARPETA1 CARPETA2 --salida censo.jsonl --procesos 24 --timeout 180   # --max N para probar con pocos
python -I tools\censo.py informe censo.jsonl --md tabla.md --json resumen.json --top 20
```

Prueba: `tests/test_censo.py`. Lo que el censo encuentra se arregla con una prueba sintética y su `CENSO-R*` en `docs/PROCEDENCIA.md`.

## Variantes para el juez (`tools/variante.py`)

Para experimentos de una variable con el «juez» de Harmony (un PC que renderiza una escena y devuelve PNG): cuatro subcomandos hacen una **copia** del
`.xstage` con un solo cambio y el quinto compara los PNG resultantes. Los que escriben dejan todo lo demás byte a byte (verifican e imprimen cuántas
líneas cambiaron), conservan los finales de línea, no tocan firmas y se niegan a escribir sobre el original o dentro de las carpetas declaradas en
`SIGHTREAD_RUTAS_PROTEGIDAS`. Todos aceptan `--json`; error = código 2. Solo biblioteca estándar.

```powershell
# apagar todos los módulos de un tipo (<disabled val="true"/>)
python -I tools\variante.py apagar-tipo ESC.xstage COPIAS\pc2.xstage PointConstraint2
# splineOffset x/y/z = 0 en los módulos con ese nombre (repetible) o en todos (--todos)
python -I tools\variante.py spline-cero ESC.xstage COPIAS\sp0.xstage --nombre Two-Points-Constraint --nombre Two-Points-Constraint_1
# un canal de position de UN PEG (nombre + pos del XML, porque los nombres se repiten) fijo y sin columna
python -I tools\variante.py peg-valor ESC.xstage COPIAS\x0.xstage --nombre Cuerpo --pos "-661,-5034,138" --canal x --valor 0 --cuadros 1-48
# <metrics> antes de <resolution> (escenas que no lo traen)
python -I tools\variante.py metricas ESC.xstage COPIAS\m169.xstage --aspecto 16:9 --unidades 24,24,12
# dos renders: px distintos (umbral por canal), caja que los contiene y desplazamiento entero (dx,dy) en +-N px
python -I tools\variante.py png-comparar A\f0001.png B\f0001.png --umbral 8 --max-desp 8 --mascara COPIAS\dif.png
```

`peg-valor` con trayectoria 3D: si el PEG tiene `attr3dpath` y `separate=false`, la posición sale de la trayectoria y los campos x/y/z no se leen, así
que la herramienta pasa `separate` a true. Eso equivale a «cambiar solo ese canal» únicamente si los otros dos canales de la trayectoria coinciden con
sus campos (con campos en 0: trayectoria 0,0,0) en los cuadros medidos. Lo comprueba con `Evaluador.canales` en `--cuadros` (por omisión todos) y, si
no se cumple, **avisa y escribe igual** (`trayectoria.fallos` lista los cuadros). `png-comparar` lee solo PNG de 8 bits RGB o RGBA sin entrelazado;
el desplazamiento `(dx,dy)` significa `B[y+dy][x+dx] ~ A[y][x]` (B es A movida), buscado sobre una muestra de la caja con diferencia en gris.

Con el juez (la copia se pasa como escena sustituta):

```powershell
python -I tools\variante.py apagar-tipo ESC.xstage VARIANTES\pc2.xstage PointConstraint2
python juez\pedir.py --xstage N --xstage-sustituto VARIANTES\pc2.xstage
python -I tools\variante.py png-comparar RENDER_A\f0001.png RENDER_B\f0001.png --json
```

Se pueden encadenar (la salida de uno es la entrada del siguiente), pero un experimento atribuible cambia una variable por copia. Pruebas:
`tests/test_variante.py`.

## Verificar que un cambio no cambia resultados (`tools/referencia.py`)

`huella` lee escenas y guarda, por columna, un sha1 de puntos, manijas, tramos, posiciones y velocidades en 5-14 cuadros y avisos, y del modo `harmony`
el de `Evaluador.nodos` en dos cuadros. `comparar` cuenta las diferencias entre dos huellas (código de salida 0 = ninguna, 1 = hay). `--sightread` recibe la
carpeta **padre** de la carpeta `sightread` que se quiere medir, así que se compara el código de otra rama o worktree. La lista de escenas (una ruta por línea,
`#` comenta) vive fuera del repo. `--detalle` guarda todos los valores (pesa mucho), `--procesos N` reparte las escenas.

```powershell
# 1) worktree de main (una vez; la carpeta debe llamarse sightread) y su huella
git worktree add ..\ref_main\sightread main
python -I tools\referencia.py huella --sightread ..\ref_main --escenas ..\mis_escenas.txt --salida ..\base.json
# 2) huella de la rama que se cambió (este repo)
python -I tools\referencia.py huella --escenas ..\mis_escenas.txt --salida ..\rama.json
# 3) comparar: 0 diferencias = el cambio no alteró ningún resultado
python -I tools\referencia.py comparar ..\base.json ..\rama.json
```

Al terminar, `git worktree remove ..\ref_main\sightread`. Ver `tools\referencia.py --help`.

## Uso dentro de pegcraft (git subtree)

pegcraft lleva una copia de este repositorio en su carpeta `sightread/` con `git subtree`, para seguir siendo autocontenido. `<remoto>` es la URL (o ruta) de este repositorio.

Traer a pegcraft los cambios hechos aquí (desde la raíz de pegcraft, con el árbol limpio):

```powershell
git subtree pull --prefix sightread <remoto> main
```

Devolver aquí los cambios hechos dentro de pegcraft (a una rama, nunca directo a `main`):

```powershell
git subtree push --prefix sightread <remoto> mi-rama
```

Después se fusiona `mi-rama` en `main` de este repositorio y se vuelve a hacer `pull` en pegcraft. Los cambios a `sightread/` en pegcraft van en commits
separados de los demás, para que `subtree push` los pueda aislar.

## Diagnóstico (`tools/diag.py`)

Cinco subcomandos para mirar una escena sin Harmony y sin escribir nada. `ESCENA` es un `.xstage` o su carpeta; los nodos se dan con o sin `Top/`.
Todos aceptan `--json` (salida máquina) y `--modo harmony` (el único); los que evalúan, `--cuadro N` (por omisión 1).

```powershell
# reads: estado de los READ en un cuadro (solo los raros: sin dibujo, sin matriz, apagados, .tvg que falta o no se lee, tipos no reconocidos arriba)
python -I tools\diag.py reads ESCENA --cuadro 1 [--filtro REGEX] [--todos] [--max 50]
python -I tools\diag.py reads ESCENA --cuadro 1 --por-grupo        # resumen por grupo de primer nivel, con la caja de traslaciones

# cadena: la cadena de transformación de un nodo, con canales de cada PEG y atributos no habituales
python -I tools\diag.py cadena ESCENA Top/Grupo/Nodo --cuadro 1

# arriba: todo lo que hay aguas arriba por la entrada 0 (resuelto por grupos), con tipo y otras entradas
python -I tools\diag.py arriba ESCENA Top/Grupo/Nodo

# abajo: caminos hasta WRITE/DISPLAY con puerto de entrada, nº de puertos del composite y apagado
python -I tools\diag.py abajo ESCENA Top/Grupo/Nodo --max-caminos 6

# comparar: matrices de sightread contra un JSON externo {"piezas":[{"id": ruta, "matriz_campo": [[a,b,tx],[c,d,ty]]}]};
# espera externa = sightread x (escala-x, escala-y) con error absoluto <= tol en cada elemento
python -I tools\diag.py comparar ESCENA piezas.json --cuadro 1 --escala-x 1.3333 --escala-y 1 --tol 1e-3 [--filtro REGEX]
```

Un `.tvg` que falta se informa como `NO EXISTE`; un elemento de mapa de bits (solo `.tga`, p. ej. un animatic) como `no es vectorial`, que no cuenta como anomalía.
Pruebas: `tests/test_diag.py` (escena sintética en una carpeta temporal).

## Reglas

1. Solo biblioteca estándar. 2. Ninguna escena, dibujo ni paleta de producción entra al repositorio (`.gitignore` los excluye fuera de `tests/`).
3. Cada regla del formato cita su procedencia en el código. 4. No se consulta código ni documentación de terceros.
