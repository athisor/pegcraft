# Limitaciones conocidas

Este documento resume lo que sigue abierto después del Paso 7 (30-11-2026). Se separa en tres: lo que **todavía no respalda la sala limpia** (el reparo de procedencia), el **trabajo de producto** que no afecta la procedencia
y la **portabilidad**. La auditoría con sus comandos y salidas está en [`docs/informes/paso-7-auditoria.md`](docs/informes/paso-7-auditoria.md).

## Procedencia: lo que la auditoría deja declarado (no es trabajo de producto)

1. **GR05b, cerrada con GR05c** (01-12-2026; era la decisión D9). La matriz propia de un degradado (`TGCO`, `p = (u, v) M + o`) se ajustó sobre dibujos existentes y la confirmó, sin enmiendas, un dibujo sintético hecho en la interfaz de Harmony 24.0.2 (marco girado y estirado a mano; fuente «Harmony (escena sintética, interfaz)»; prueba `tests/test_bake2_gr05c.py`).
   Sigue sin medir: sesgo (filas oblicuas), espejo (`det < 0`), el criterio de asociación matriz-relleno, más de dos paradas y el trazo con degradado.
2. **Convenciones declaradas, no medidas** (fuente `Compat` de `sightread/docs/PROCEDENCIA.md`): `A3-01`, `P40` a `P44`, `P46`, `A6-01`, `A6-02`, `A8-06`, `R5`, `R6`, `R7`, `R12`, `R13`. El método las admite (fuente «convención de compatibilidad», rotulada), pero no son verdad medida; varias están cubiertas indirectamente por mediciones (`A4-0x`, `Z01`).
3. **Registro externo de los lectores de dibujos.** Nueve reglas de `sightread/tvg/` (`CENSO-2`, `-3`, `-8`, `-12`, `-13`, `-14`, `-15`, `-20`, `-21`) tienen su registro de cifras fuera del repositorio; las filas de `PROCEDENCIA.md` las describen con su fuente (observación de archivos propios).
   Falta confirmar con ese registro que el «oráculo» que citan `CENSO-8`, `-20` y `-21` es una exportación de Harmony (caja negra) y no otro lector.
4. **Reglas parciales o sin implementar** (avisan, no dibujan): `R19` (selección de la entrada de un `TransformationSwitch`: solo la selección por dibujo está confirmada), `R15` (solo se midió una red), `CO01` sobre arte de línea (los trazos no se pueden crear en `-batch`),
   `DF02` con influencia elíptica, de forma o `symmetric` (ningún rig los usa), texto `TGND` (`TX01`), `tGTB` de 29 B y texturas cuyo `TCTC` no se lee (`GR07`; las legibles se dibujan, `TX02` a `TX04`), `BezierMesh` (ver abajo) y el matte por luminancia.

5. **Código vivo del commit inicial, sin fila de procedencia.** `pegcraft/formato/xmlfiel.py`, `pegcraft/compilar/residual.py`, `pegcraft/planofmt/censo_crudo.py` y `pegcraft/planofmt/exportar.py` son anteriores al método: llevan conocimiento de la forma de los archivos (XML canónico, conjunto de archivos de un proyecto, censo de atributos, nomenclatura de exportación) y no están en `PROCEDENCIA.md`. Se declaran `Obs` por autoría; falta auditarlos con el método. El resto del código del commit inicial no tiene reglas del formato (inventario en `docs/informes/paso-7-auditoria.md` §2.7).
6. **Historial del repositorio público: decisión del dueño del proyecto.** El `origin/main` ya publicado contiene `pegcraft/bake/` y `pegcraft/deformador/` (13 archivos) en sus dos commits; la regeneración local los quita del árbol, pero siguen en el historial. Opciones: dejarlo, reescribirlo con `push --force`, o publicar en un repositorio nuevo. No se hizo nada.

## Trabajo de producto (no de sala limpia)

7. **`BezierMesh` (`MZ01`).** `bake2` solo lo avisa: la ley de la superficie no está cerrada (la identidad de los 105 puntos sí; el ajuste bicúbico queda a 4-12 px).
8. **Huecos del contrato de la interfaz (D11).** No hay comando para mover ni redimensionar backdrops; ni «elegir canal» en curvas ni mover una clave; ni editar el pivote; ni un valor por omisión por propiedad (`default` en `PropertyControl`); ni selección desde el lienzo (falta información de impacto por pieza);
   la vista cenital no recibe Z (usa el orden de capas); tampoco cambio de paleta activa ni edición de paradas de degradado. Detalle en [`docs/informes/paso-6-ui-fases1-5.md`](docs/informes/paso-6-ui-fases1-5.md).
9. **El estudio abre `scene_ir`, no `.xstage`** (D10). El horneado `.xstage` -> `scene_ir` desde la interfaz (`abrir.rs` del visor heredado) no se portó: se hornea con `pegcraft hornear` y se abre el resultado. `pegcraft analizar` tampoco está en la interfaz.
10. **Empaquetado real sin correr.** `tools/empaquetar/empaquetar.py` (empaqueta `pegcraft-estudio`) y `prueba_limpia.ps1` descargan Python y wheels (red) y compilan en release; solo se probaron con `--sin-compilar` y simulados (`tests/test_retiro_crates.py`).
11. **`piece.matrix` está en `mu`, no en campos.** El plano v2 no guarda K (`kx`/`ky`), así que un consumidor externo que lea las series en campos no puede convertirlas; hay que guardar `kx`/`ky` en `extra` o en el modelo (ver `docs/informes/paso-5-3-parte2.md`).

## Portabilidad y dependencias

12. **Workspace Rust: resuelto el 30-11-2026.** `crates/Cargo.toml` agrupa los crates (`pegcraft-render`, `pegcraft-scene-ir`, `pegcraft-gpu` y los de la interfaz `pegcraft-ui-*`) con un único `Cargo.lock` generado desde cero, sin `[patch]` ni fuentes git; el visor heredado y el modo `escena.json` se retiraron.
    Lo vigila `crates/pegcraft-ui-shell/tests/estructura.rs`. Detalle en [`docs/plan-workspace-rust.md`](docs/plan-workspace-rust.md) (histórico). El binario queda en `crates/target/release/`. Falta `cargo vendor` si se quiere compilar sin red (hoy `cargo ... --offline` funciona solo con la caché de cargo de la máquina).
13. **Lectores `.tvg` y `.plt`: resueltos.** Son del repositorio (`sightread/tvg/`, `sightread/plt/`, solo biblioteca estándar). Quedan sin cubrir (ver README, «Límites conocidos»): texto, texturas, `tGTI`/`TGRV` y las formas F=4/5/6.
14. **No hay escenas de producción de ejemplo.** Las pruebas usan los casos sintéticos de `sightread/tests/fixtures/lector/casos/` y `ejemplos/escena_minima/`; las pocas que necesitan una escena propia (`PEGCRAFT_XSTAGE_PRUEBA`) o dibujos `.tvg` reales se omiten solas. El número de pruebas lo da el comando, no este documento:
    `python -I -m unittest discover -s tests`, `python -I -m unittest discover -s sightread/tests -t .`, `python -I -m unittest discover -s tools/publicar` y `cargo test --workspace --offline` (desde `crates/`).
15. **Configuración que antes iba fija en el código** (ahora por entorno, vacía por omisión): `PEGCRAFT_EXCLUIR` (regex de rutas de nodo que no se dibujan) y `PEGCRAFT_Z_EXCEPCIONES` (nombres de piezas con Z conocida, solo informativo).
16. **Rótulos `BurnIn` (`pegcraft/bake2/texto.py`):** usa `fontTools` (extra opcional `burnin`: `pip install -e .[burnin]`) y busca tipografías TTF del sistema en `WINDIR`/`SystemRoot` o `/usr/share/fonts`. Los scripts de `pegcraft/diag/` usan además `cv2` (extra `diag`).
17. **Fuentes de la interfaz.** `egui` trae sus fuentes con `default_fonts` (OFL-1.1 y Ubuntu Font Licence 1.0, aceptadas por D8 y anotadas en `ATTRIBUTION.md`); `self_cell` se toma bajo `Apache-2.0`.

## Resuelto en el Paso 7 (antes figuraba aquí)

- **Z con tolerancia en el apilado:** el horneador usa la frontera medida de `Z01` (empate bajo 7,5e-6 mu, ver `pegcraft/bake2/constantes.py`); la constante ajustada a un banco de 36 horneados se retiró con el horneador anterior.
- **Sesgo (skew):** el horneador anterior y el modo `paridad` se retiraron; queda solo `harmony`, que lo aplica como `K(θ)=[[1, sin θ],[0, cos θ]]` medido (ver `C04`, `A4-05`).
- **`pegcraft/analisis/__init__.py` (`matriz_aviso`):** ya no dice «PointConstraint2 no medido»; `R14` lo midió y lo modeló.

## Estado del proyecto

- Nombre de trabajo; puede cambiar.
- Licencia: `MIT OR Apache-2.0` (ver `LICENSE-MIT`, `LICENSE-APACHE`, `NOTICE`). Procedencia de lo consultado: `ATTRIBUTION.md`.
- Sala limpia: declarada en el Paso 7 con las reservas de arriba (puntos 1 a 4); la hoja de ruta histórica que dio origen al trabajo está en [`docs/hoja-de-ruta-cleanroom.md`](docs/hoja-de-ruta-cleanroom.md).
- Cualquier mención histórica a renders de referencia cita mediciones contra imágenes no publicadas.
