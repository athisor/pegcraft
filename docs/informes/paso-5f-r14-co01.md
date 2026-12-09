# Paso 5f: R14 (PointConstraint2), CO01 confirmada y GR05b abierta (Sala B)

Entrada: la entrega de Sala A (`escenas_api`, 30-11-2026): `regla_R14.md`, `medicion_R14.json`, `regla_CO01_sintetica.md`, `medicion_CO01_sintetica.json`, `estado_GR05b.md`.
Ramas sin fusionar: `r14-co01` en sightread (commit `8669e2a`, desde `main` en `17e55a1`) y `lector-r14` en pegcraft (desde `lector` en `c5783a8`).

## R14: `PointConstraint2`

Lo que la entrega contradice de `PROCEDENCIA.md`: la matriz del READ **no** es la de R5 cuando el nodo actúa (`getMatrix` ya lo incluye), la condición de actuación no son las
matrices de las dos entradas sino el segmento entre sus **pivotes**, y el cuánto está medido.

Qué se hizo (sightread, copiado a `sightread/` de pegcraft):

- `lector/restriccion.py`: la ley como función pura (`ley_dos_puntos`), tal cual el pseudocódigo: `s`, ángulo, `k` con `volumemod`/`volumemin`/`volumemax`, `A = R(ang)·(s·uh·uhᵀ + k·up·upᵀ)`.
- `Evaluador._mundo` la aplica: la primaria es la entrada 0 (`primaryport` = LEFT: la 1), `P` es la matriz de todo lo que hay por encima de ella (`mundo(primaria)·E_primaria⁻¹`) y el punto
  de la otra entrada se lleva al espacio de `P`. `pc2_activo` pasa a significar «la ley es aplicable y su matriz difiere de la de R5».
- Con los dos pivotes de entrada en el mismo lugar el segmento de reposo mide cero y el nodo no actúa (explica las 9 redes de la primera medición): queda la matriz de R5, sin aviso.
- `docs/PROCEDENCIA.md`: R14 reescrita (ley, error, avisos, atributos ausentes, lo que corrige), fila del paso 1 y nota de R5 actualizadas.

**Lo que quedó con aviso `(R14)` en cada READ afectado, sin inventar:**

| Caso | Qué hace el lector |
|---|---|
| `active` distinto de 0 y de 100 | no aplica la ley (la entrega solo da una aproximación, error de matriz ≤ 0,034): matriz de R5 y aviso |
| `smooth`, `balance`, `skewcontrol`, `stretchmax`, `stretchmin` distintos de 0 | aplica la ley y avisa que puede no valer |
| Z distinta de 0 en las entradas (3D, `flattentype`) | aplica la ley y avisa |
| entrada sin cable, sin matriz o singular | no aplica y avisa |

`volumemin`/`volumemax` fuera del valor por omisión: el aviso viejo no se restaura porque la regla ya los cubre (medidos en S4 y S6, y la ley los usa).
No medido: los nombres de las etiquetas del `.xstage` son los de la API en minúscula (`volumemod`, `primaryport`...), sin cotejar con un archivo escrito por Harmony; los atributos
ausentes toman los valores de rig de la entrega (75, 25, 200; `active` 100), que no son necesariamente los de Harmony.

**Casos y error** (`tests/lector/test_medido_sintetico.py::R14PointConstraint2`, fixture `mediciones/R14.medicion.json`; la prueba arma la red real
PM → PE0, PM|PMB → PE1, PE0 → PC.0, PE1 → PC.1, PC → HIJO → READ por cada fila y compara con lo medido en Harmony):

```text
python -I verif_ley.py  (la ley pura sobre las 85 filas, tolerancia de la entrega: 4 decimales en A y 0,01 px en t)
85 4.999999999999449e-05 0.004902174686796101
```

85 filas, 15 series; error máximo de A 5e-5 y de t 0,0049 px. Más ocho pruebas de `R14PointConstraint2` (reposo, S2, saturación del volumen, avisos, `active` parcial, pivotes
iguales, apagado y `active` 0) y `test_evaluar.py::test_pc2_activo_segun_sus_dos_entradas` reescrita (la anterior daba por buena la condición antigua).

## CO01: confirmada con escena sintética

Las seis reglas se reproducen con un dibujo creado por la API (14 casos y un solape en dos capas). La fuente de CO01 pasa de «Harmony (render), dibujo existente; pendiente de
confirmación sintética» a **«Harmony, escena sintética»**, anotado en `pegcraft/bake2/coloroverride.py` (que además deja de suponer la estructura del XML: la confirma la escritura de
Sala A, `<selectedOnly>`, `<renderMode>`, `<applyToMattePorts>` y `<selectedColors><color id name palette/>` dentro de `options`). Sigue sin respaldo sintético el efecto sobre arte de
línea (los trazos no se pueden crear en `-batch`).

Pruebas nuevas (`tests/test_bake2_5c.py::TestCO01Sintetica`, datos en `tests/datos/co01_sintetico.json`): los 14 casos uno por uno (qué colores sobreviven a cada configuración
del nodo y que el sobreviviente conserva su área, con tres cuadrados disjuntos del mismo tamaño), el aviso de `RenderAllButSelectedColors` y el filtro antes de apilar. Los conteos de
píxeles de Harmony son de 1920 × 1080 y no se comparan. Para reutilizar el arnés se separó `BaseColorOverride` de `TestColorOverride` (mismas pruebas, 42 → 46 en el archivo).

## GR05b: abierta

Según `estado_GR05b.md` la API de `-batch` no gira el marco del degradado (49 pruebas de claves, rectángulo girado, `Action` cae el proceso). Se anota la fuente como
**«Harmony (render) sobre dibujos existentes; sin escena sintética: la API de `-batch` no gira el marco»** en `pegcraft/bake2/degradados.py` (solo el texto del docstring; ningún cambio de código).
Quedan dos caminos de Sala A: parchear el `TGCO` de una copia o el pedido original (una escena armada a mano en la interfaz).

## Mutaciones (todas en rojo, archivo restaurado y verificado por sha256)

Sightread, contra `tests/lector/test_*.py` (187 pruebas):

| Mutación | Resultado |
|---|---|
| M1 `s = lu / lv` (ley de estiramiento) | FAILED (failures=59) |
| M2 ángulo con el signo cambiado | FAILED (failures=40) |
| M3 `volumemod / 200` | FAILED (failures=51) |
| M4 sin saturación de `k` | FAILED (failures=7) |
| M5 `primaryport` = LEFT ignorado | FAILED (failures=7) |
| M6 la otra entrada no se lleva al espacio del padre de la primaria | FAILED (failures=28) |
| M7 el nodo no se aplica en `_mundo` | FAILED (failures=70) |
| M8 el reposo nulo no se detecta | FAILED (errors=2) |
| M9 `active` parcial se aplica como 100 | FAILED (failures=2) |
| M10 un `PointConstraint2` apagado actúa | FAILED (failures=1) |
| M11 sin aviso de `smooth`/`balance`/... | FAILED (failures=1) |
| M12 `pc2_activo` siempre falso | FAILED (failures=2) |
| M13 pivotes de entrada ignorados | FAILED (failures=70) |

Pegcraft, contra `TestCO01Sintetica` (4 pruebas):

| Mutación | Resultado |
|---|---|
| C1 serie = unión en vez de intersección | FAILED (failures=1) |
| C2 el filtro no filtra | FAILED (failures=13) |
| C3 `RenderAllButSelectedColors` filtra | FAILED (failures=2) |
| C4 la lista vacía deja pasar la imagen | FAILED (failures=1) |
| C5 el atributo `palette` cuenta | FAILED (failures=1) |

## Gate (salidas crudas)

```text
sightread  python -I -m unittest discover -s . -t .. -p "test_*.py"      Ran 317 tests ... OK
pegcraft   python -m unittest discover -s tests                                Ran 538 tests in 56.462s  OK (skipped=1)
pegcraft   python -I -m unittest discover -s sightread -t . -p "test_*.py"          Ran 317 tests ... OK
pegcraft   unittest discover -s tools/publicar                                       Ran 14 tests ... OK
publicar.py --en-seco (origen = este worktree, con la lista de prohibidos local)     escaner limpio: 600 archivos permitidos
```

El gate de sightread se corrió desde una copia del worktree llamada `sightread` (el paquete se importa con ese nombre; el worktree se llama `r14`).

## Lo que no se midió ni se hizo

- **El banco de planos reales.** `bake2` toma las matrices del lector: con este cambio un plano que cruce un `PointConstraint2` activo se hornea con la matriz nueva. No se corrió el banco
  contra Harmony (`px_ok`); la medición de Sala A es sintética. Conviene correrlo antes de fusionar.
- `pegcraft/analisis/__init__.py` sigue diciendo «PointConstraint2 no medido» en `matriz_aviso`; está fuera de lo que este paso podía tocar.
- Sightread y pegcraft siguen sin fusionar ni publicar nada.

## Herramientas que salieron de esto (candidatas, no hechas)

- `sincronizar_sightread.py` (en la carpeta de agentes de esta sesión): deja `pegcraft/sightread/` igual al árbol commiteado de sightread en una referencia, con `git archive`. Es la cuarta vez que
  se hace a mano (`433ea22`, `c2a1ca7`, `fddd465`, `8a95026`): candidata a `tools/` de pegcraft.
- `correr.py` y `gate_sightread.ps1`: correr el gate de sightread desde un worktree que no se llama `sightread`.
