# Paso 0: higiene del repositorio y línea base

Registro de lo hecho antes de empezar el trabajo de sala limpia. Cubre los commits `ea7c321` y `268580a` de la rama `lector`.

## Extras opcionales de Python

`pegcraft/bake/burnin.py` usa `fontTools` y `pegcraft/diag/` usa `cv2`, y ninguno estaba declarado. Ahora son extras de `pyproject.toml`: `burnin` (`fontTools>=4.40`) y `diag` (`opencv-python-headless`); ambos están incluidos en `todo`. Instalación: `pip install -e .[burnin]`. Diff: `git show ea7c321 -- pyproject.toml`.

## Workspace Rust único

Antes había cuatro crates independientes con cuatro `Cargo.lock` (dos heredados de otros proyectos) y un spike de visor duplicado. Ahora:

- `crates/Cargo.toml` define un workspace (`resolver = "3"`) con `pegcraft-render`, `pegcraft-gpu` y `pegcraft-viewer-craft`, y un único `Cargo.lock` generado desde cero con `cargo generate-lockfile --manifest-path crates/Cargo.toml`.
- Se retiró `crates/pegcraft-viewer`, que duplicaba a `pegcraft-viewer-craft` (`nodos.rs` idéntico por SHA-256; `render.rs` distinto en 28 líneas de `diff`).
- Los ejecutables se generan en `crates/target/release/`; `pegcraft/config.py` y `pegcraft/gpu/render_lote.py` apuntan ahí.
- `ATTRIBUTION.md`, `NOTICE`, `CONTRIBUTING.md` y la hoja de ruta se corrigieron. `ATTRIBUTION.md` afirmaba que los `render.rs` de los visores eran copias idénticas y la medición lo desmiente.

### Los forks de egui y winit se mantienen

Se probó quitar el `[patch.crates-io]` y usar egui, eframe y winit de crates.io. `cargo check --workspace` falló en `craft-ui` con 5 errores de API (texto completo en [`docs/plan-workspace-rust.md`](../plan-workspace-rust.md), «Resultado de la ejecución»): `craft-ui` usa interfaces que solo existen en los forks. El `[patch]` quedó en `crates/Cargo.toml` (cargo solo lo admite en la raíz del workspace) con su aviso de procedencia. La decisión es reversible. No se hizo `cargo vendor`: las revisiones fijadas solo viven en GitHub, riesgo anotado en `LIMPIEZA_PENDIENTE.md`.

## Verificación tras `268580a`

| Qué | Comando | Resultado |
|---|---|---|
| sightread | `python -I -m unittest discover -s sightread -t . -p "test_*.py"` | `Ran 273 tests`, OK |
| pegcraft | `python -m unittest discover -s tests` | `Ran 193 tests`, `OK (skipped=5)` |
| publicar | `python -B -m unittest discover -s tools/publicar -p "test_publicar.py"` | `Ran 14 tests`, OK |
| escáner de publicación | `python -B tools/publicar/publicar.py --en-seco ...` | `escaner limpio: 269 archivos permitidos` |
| Rust | `cargo check --offline --workspace --manifest-path crates/Cargo.toml` | `Finished` |
| imagen | `pegcraft ver ejemplos/escena_minima/escena.xstage 1` contra `esperado_f1.png` | idéntica píxel a píxel (`getbbox()` = `None`) |

`cargo check --offline` pasa con la caché local de cargo; en un equipo limpio hace falta red.

## Línea base del motor

La línea base de la versión 0.1.2 se midió con un oráculo externo privado que ejecuta `python -m pegcraft ver` como caja negra y compara contra imágenes de referencia no publicadas. Método: la salida RGBA se compone sobre negro y se cuenta la fracción de píxeles (`px_ok`) con diferencia de hasta 8/255 en los tres canales. La métrica es propia y no usa `pegcraft medir`.

| Medida | Valor |
|---|---|
| Pares medidos | 332 |
| Hornean sin error | 325 (97,89 %) |
| `px_ok` medio | 0,87163 |
| `px_ok` mediana | 0,99125 |
| Pares con `px_ok` >= 0,99 / 0,95 / 0,90 | 193 / 207 / 242 |
| Escenas con rig que hornean | 24 de 24 |

Los 7 errores son escenas sin composite raíz. La media está arrastrada por una cola de pares con acuerdo muy bajo (algunos cerca de 0,002) que se reprodujeron y no se han investigado; por eso se informa también la mediana. Las familias de cutters/AutoPatch y de deformadores coinciden porque las escenas con rig traen ambas, la malla Bézier no tiene datos y la detección de cámara animada es una heurística.

## Pendiente

- `tools/empaquetar` no se probó con la nueva ruta de binarios.
- La ruta GPU de lote (`pegcraft/gpu/render_lote.py`) no se ejecutó; ya tenía una expresión `Path + str` antes de este paso.
- El visor se compila (`cargo check`) pero no se abrió su interfaz.
- Sin `cargo vendor`: los forks dependen de GitHub.
