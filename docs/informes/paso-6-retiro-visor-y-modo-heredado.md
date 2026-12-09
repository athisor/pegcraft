# Informe del Paso 6 (retiro): visor heredado y modo `escena.json` de los crates

Fecha: 30-11-2026. Rama `lector-retiro-crates` (base `lector` en `c5783a8`). Sala B. Decisión D10 del 30-11-2026 (noche). No se fusionó ni se empujó nada. Cierra el «Pendiente» de [`paso-5-3-parte3-retiro.md`](paso-5-3-parte3-retiro.md) (modo `escena.json` de los crates) y el «Retiro propuesto» de [`paso-6-ui-fases1-5.md`](paso-6-ui-fases1-5.md) (`pegcraft-viewer-craft`).

## 1. Qué se borró

| Qué | Líneas | Por qué |
|---|---|---|
| `crates/pegcraft-viewer-craft/` (9 archivos) y su entrada `exclude` de `crates/Cargo.toml` | −3154 | lo reemplaza `pegcraft-estudio` (crate `pegcraft-ui-app`); era el único usuario de `craft-ui` y de los forks `[patch]` |
| `crates/pegcraft-gpu/src/legacy.rs` (modo `escena.json` de la GPU) y `pub mod legacy`, subcomando por omisión, dependencia `roxmltree` | −673 | solo servía a `pegcraft.gpu.render_lote` heredado y al visor |
| modo `escena.json` de `crates/pegcraft-render/src/main.rs` (SVG, capas, cutters, gradientes, suma, multiplicar, desenfoques) y las dependencias `kurbo`, `tiny-skia`, `roxmltree`, `serde_json` | −528 +5 | `scene_ir` es el único modo; el rasterizador es `pegcraft-scene-ir` |
| `scripts/grafo_visor.py` | −97 | solo exportaba el grafo para la vista de nodos del visor retirado; el estudio lee el grafo del `scene_ir` |
| Python: `medir.render.renderizar`, `renderizar_pieza_sola`; `gpu.render_lote.render_gpu`, `FLAGS`, `--flags`, `--sin-cache`, parámetros `flags`/`ir` de `render_cpu`; `compilar.cli.plano_flags`, parámetro `flags` de `plano.render_plano` y `--flags` de `render-plano` | −72 +17 (con la prueba de `test_plano_v2` que se ajustó) | todos pasaban flags del crate (`--ss`, `--aa-gauss`, `--opacidad-grupo`, `--sin-recorte`) que no existen en el contrato |

Quién usaba cada cosa se comprobó con `git grep` antes de borrar: `renderizar` y `renderizar_pieza_sola` no tenían ningún llamador (solo `renderizar_ir*`); `render_gpu` lo llamaba únicamente la rama «plano v1» de `render_lote.main`, que ya era inalcanzable (`escribir_escenas` da `PlanoNoSoportado` con un plano del horneador anterior); `grafo_visor.py` solo lo nombraban `empaquetar.py` y el visor. Nada vivo se rompió: no hubo que migrar ningún llamador.

## 2. Qué se migró

| Qué | Cómo quedó |
|---|---|
| `tools/empaquetar/empaquetar.py` | empaqueta `pegcraft-estudio` (`crates/pegcraft-ui-app`) + `pegcraft-render` + el Python embebido y la CLI. Los crates van en una constante `CRATES` que usan `compilar`, `exes_existentes` y `licencias_crates`. El zip pasa de `pegcraft-visor-<versión>-win64.zip` a `pegcraft-estudio-<versión>-win64.zip`; el `LEEME` explica el flujo real (`pegcraft.cmd hornear …` y luego `pegcraft-estudio.exe --abrir salida\scene_ir.json`), porque el estudio abre `scene_ir`, no `.xstage`. Ya no copia `scripts/grafo_visor.py` |
| `tools/empaquetar/prueba_limpia.ps1` | el paso 4 hornea con la CLI del paquete y abre el resultado con `pegcraft-estudio.exe --abrir … --screenshot` |
| `pegcraft-render` y `pegcraft-gpu` | solo `scene-ir`; cualquier otra invocación (por ejemplo `pegcraft-render escena.json`, `pegcraft-gpu --lote …`) imprime el uso y sale con código 2 |
| `pegcraft.gpu.render_lote` | el GPU se puede apuntar con `PEGCRAFT_GPU_EXE` (como `PEGCRAFT_EXE` para el CPU); antes solo servía la ruta fija de `crates/target` |
| Documentación | `README.md`, `ATTRIBUTION.md` (historia de procedencia, en pasado), `LIMPIEZA_PENDIENTE.md`, `docs/formato/scene-ir.md`, `docs/hoja-de-ruta-cleanroom.md`, `docs/guia-backend-ui.md` (`--abrir ruta/scene_ir.json`) y una nota al inicio de los dos planes históricos |

No se empaquetó de verdad (`empaquetar.py` descarga Python y wheels de internet y compila en release dos crates grandes): se probó con `--sin-compilar`/mocks en `tests/test_retiro_crates.py` y por inspección; **`prueba_limpia.ps1` no se corrió** (ver «Pendiente»).

## 3. Líneas netas

Salida cruda de `git diff --cached --numstat` sumada (sin el informe ni el archivo de pruebas nuevo, que va en la fila siguiente):

```
total +249 -4593 neto -4344   (incluye tests/test_retiro_crates.py: +162)
```

| Concepto | Añadidas | Quitadas | Neto |
|---|---|---|---|
| código, pruebas y herramientas (crates, Python, scripts, tools, tests; incluye las +162 de `test_retiro_crates.py`) | 232 | 4575 | −4343 |
| documentación (`README`, `ATTRIBUTION`, `LIMPIEZA_PENDIENTE`, `docs/`, sin este informe) | 17 | 13 | +4 |
| `crates/Cargo.lock` | 0 | 5 | −5 |
| total | 249 | 4593 | −4344 |

Sin las pruebas nuevas, el código queda en −4505. Este informe no entra en la cuenta.

## 4. Pruebas nuevas y mutaciones

`tests/test_retiro_crates.py` (15 pruebas, sintéticas): el visor, `legacy.rs` y `grafo_visor.py` no existen; el workspace no excluye nada; `pegcraft-render` ya no declara `kurbo`/`tiny-skia`/`roxmltree`/`serde_json` y `pegcraft-gpu` no declara `roxmltree` ni `legacy`; los dos binarios rechazan un `escena.json` y el modo `--lote` con código 2 (si están compilados); el Python ya no tiene las entradas viejas ni sus flags; `empaquetar` usa `CRATES`, el binario de `pegcraft-ui-app` se llama como el empaquetado, `compilar` llama a `cargo` con el estudio y el render, `--sin-compilar` dice qué falta, las licencias se piden de los dos crates y la app y el `LEEME` no nombran el visor.

Mutaciones, una por criterio, con `mutar.py` (cada una debe dar rc ≠ 0; el archivo se restaura y se comprueba por SHA-256). Salida cruda (`res_mut.json` en la carpeta de trabajo del agente):

```
M1-empaquetar-vuelve-al-visor ROJO ['Ran 15 tests in 0.525s', 'FAILED (failures=3)'] restaurado=True
M2-empaquetar-lleva-grafo_visor ROJO ['Ran 15 tests in 0.525s', 'FAILED (failures=1)'] restaurado=True
M3-render-acepta-escena_json ROJO ['error: scene_ir: JSON invalido: unknown field `piezas`, expected one of `scene_ir`, `canvas`, `layers` at line 1 column 9', 'Ran 15 tests in 0.539s', 'FAILED (failures=1)'] restaurado=True
M4-gpu-sin-subcomando-sale-0 ROJO ['Ran 15 tests in 0.629s', 'FAILED (failures=1)'] restaurado=True
M5-workspace-vuelve-a-excluir-el-visor ROJO ['Ran 15 tests in 0.456s', 'FAILED (failures=2)'] restaurado=True
M6-medir-render-recupera-renderizar ROJO ['Ran 15 tests in 0.467s', 'FAILED (failures=2)'] restaurado=True
M7-render_lote-recupera-FLAGS ROJO ['Ran 15 tests in 0.308s', 'FAILED (failures=2)'] restaurado=True
M8-render_plano-recupera-flags ROJO ['Ran 15 tests in 0.406s', 'FAILED (failures=2)'] restaurado=True
M9-render-plano-CLI-recupera---flags ROJO ['Ran 15 tests in 0.487s', 'FAILED (failures=2)'] restaurado=True
```

M3 y M4 recompilan el binario con el cambio antes de correr la prueba (`mut_rust.sh`); después de las mutaciones se recompiló con el código restaurado y se repitió el gate.

## 5. Gate

| Paso | Resultado |
|---|---|
| `cargo test --workspace --offline` (en `crates\`) | rc=0; 242 pasadas, 0 fallidas, 0 ignoradas (31 bloques `test result`, suma de `passed`); sin avisos de compilación |
| `cargo build --release --offline -p pegcraft-render -p pegcraft-gpu` | `Finished release` rc=0 |
| `unittest discover -s tests` con `PEGCRAFT_EXE`/`PEGCRAFT_GPU_EXE` apuntando a los binarios de ese build | `Ran 549 tests ... OK` (sin omitidas) |
| `unittest discover -s tools/publicar` | `Ran 14 tests ... OK` |
| `publicar.py --en-seco` con `prohibidos.local.txt` | `escaner limpio: 600 archivos permitidos` (0 hallazgos) |

Sin las variables `PEGCRAFT_EXE` y `PEGCRAFT_GPU_EXE` (y sin un `crates/target/release` en el worktree), la suite da 4 errores y 308 omitidas: es lo mismo que pasaba antes del retiro, por falta del binario, no por este cambio.

## 6. Pendiente

- **`prueba_limpia.ps1` y el empaquetado real no se corrieron**: exigen red (python.org, PyPI) y compilar `pegcraft-ui-app` en release con `--remap-path-prefix`. Hay que correr `python tools/empaquetar/empaquetar.py` y luego la prueba limpia en una máquina de Windows antes de publicar un zip. `licencias_crates` sobre `pegcraft-ui-app` (egui con `default_fonts`, `self_cell`) puede sacar más excepciones de licencia que el visor (ya anotadas en `paso-6-ui-fases1-5.md`, decide el orquestador).
- El estudio abre `scene_ir`, no `.xstage`: el paquete depende de la CLI Python para hornear (dos pasos). El horneado de `.xstage` desde el propio estudio (lo que hacía `abrir.rs` del visor) sigue sin existir; el plan lo separa.
- `ATTRIBUTION.md` conserva, en pasado, la procedencia de `craft-ui` y del visor; si se prefiere quitar esa historia del repositorio, es un cambio aparte.
- Espacio: el `target` de este trabajo (fuera del repositorio) ocupa 4,4 G y no se borró; lo decide el orquestador.
- Los informes históricos de `docs/informes/` siguen nombrando el visor y `escena.json` (son historia y no se tocaron).
