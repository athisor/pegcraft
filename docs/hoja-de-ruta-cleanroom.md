# Hoja de ruta para llevar `pegcraft` a sala limpia (*full clean room*)

Este documento inventaría **todo lo que existe hoy en el repositorio**, distingue qué ya cumple el método de sala limpia de [`sightread/`](../sightread/docs/PROCEDENCIA.md) y qué piezas habría que re-especificar, aislar o reemplazar para poder declarar todo el repositorio como *clean room*.

> **Nota (30-11-2026, Paso 7): documento histórico.** Es el inventario de partida; el plan se ejecutó (Pasos 0 a 6) y el estado final, con la auditoría de procedencia y sus reservas, está en [`informes/paso-7-auditoria.md`](informes/paso-7-auditoria.md). Las tablas de abajo describen lo que había **antes** del reemplazo (por ejemplo `pegcraft/bake/` y `pegcraft/deformador/` ya no existen).
>
> **Estado al iniciar el plan (histórico):** solo `sightread/` es núcleo de sala limpia ([`NOTICE`](../NOTICE), [`README.md`](../README.md)). El resto de `pegcraft` y `crates/` es un envoltorio de demostración cuya procedencia **no** pasó por la misma disciplina.

---

## 1. Qué exige considerarlo *full clean room*

Para que un módulo o crate entre bajo el paraguas documental de sala limpia (comparable a `sightread/docs/PROCEDENCIA.md`) debe cumplir los seis criterios siguientes:

1. **Separación de fuentes (regla del muro):** ninguna regla del formato ni algoritmo de evaluación puede originarse en código descompilado, documentación interna no publicada o repositorios sin procedencia verificada. Las únicas fuentes válidas para semántica de Harmony son:
   - observación de estructura XML/binaria en archivos propios creados o editados por el usuario;
   - medición empírica en Harmony tratado estrictamente como caja negra sobre escenas sintéticas (`sintetico/generador.py`);
   - convenciones internas propias declaradas explícitamente como tales (nunca presentadas como comportamiento medido).
2. **Trazabilidad regla por regla:** cada decisión no trivial sobre el formato (orden de apilado, modos de mezcla, ganancia de efectos, recorte por matte, resolución de transformaciones) debe enlazar a un identificador en un documento de procedencia con su evidencia verificable.
3. **Pruebas sintéticas reproducibles:** toda afirmación de comportamiento debe quedar cubierta por fixtures generados determinísticamente (sin renders de referencia privados ni números procedentes de escenas no publicables).
4. **Dependencia en un solo sentido:** el núcleo *clean room* consume solo especificación e interfaces públicas (`sightread.*`) y no depende de conocimiento implícito ni hacks heredados del laboratorio previo.
5. **Sin herencia opaca de lockfiles, parches ni fuentes de terceros sin auditar:** cada `Cargo.toml`/`Cargo.lock` y manifiesto Python debe corresponder a un workspace propio resoluble de forma limpia, sin bloques `[patch]` o `Cargo.lock` sembrados desde terceros ni dependencias sin declarar.
6. **Cero acoplamiento de entorno ni rutas implícitas:** sin supuestos de carpeta raíz, variables heredadas o recursos externos no declarados.

---

## 2. Inventario por componente y qué hacer con cada uno

### 2.1. Núcleo ya en sala limpia (`sightread/`)

| Componente | Estado actual | Qué falta para pureza total |
|---|---|---|
| `sightread/lector/`, `sightread/tvg/`, `sightread/plt/` | **Clean room** (con procedencia documentada en [`sightread/docs/PROCEDENCIA.md`](../sightread/docs/PROCEDENCIA.md)). | Reemplazar las pocas entradas etiquetadas `Harmony (render)` (p. ej. `P02` y `R19`, validadas contra renders históricos no publicados) por mediciones sobre escenas sintéticas reproducibles, y completar cobertura de `tvg`/`plt` faltante (`tGTI`/`TGRV`, texto, texturas, formas F=4/5/6). |
| `sightread/sintetico/`, `sightread/tools/`, `sightread/tests/` | **Clean room** (`273` pruebas unitarias sintéticas). | Retirar el modo legado `paridad` (R4/R7) una vez que `pegcraft/bake/` migre por completo al modo medido `harmony`. |

---

### 2.2. Piezas prioritarias a reemplazar (re-especificar y reescribir desde cero en sala limpia)

Estas piezas codifican **semántica visual y geométrica de composición, deformación y rasterizado de Harmony** que hoy mezcla observaciones históricas, ajustes empíricos sobre renders no publicados y acoplamientos con el antiguo modo `paridad`. **No basta con limpiarles comentarios: hay que re-especificarlas con escenas sintéticas y reescribirlas.**

#### A. Motor de horneado (`pegcraft/bake/`) — Prioridad 1

| Módulo | Qué hace hoy | Por qué debe reemplazarse | Qué requiere su reemplazo *clean room* |
|---|---|---|---|
| `pegcraft/bake/apilado.py` | Recorre el grafo y decide orden Z (`TOL_Z=6e-6`), `CUTTER`, `AutoPatchModule`, `GLOW`, `BLEND_MODE_MODULE` (`eMULTIPLY`, reglas `bloque`/`puerto_max`), `COLOR_CARD`, `BurnIn`, `COMPOSITE` apagado y `VISIBILITY`. | Reúne múltiples reglas empíricas ajustadas a renders no públicos y supuestos declarados (`composicion`, `bloque`, puerto raíz `> 4`, tolerancia `TOL_Z`, supuestos de `AutoPatch`). | Especificación independiente de grafo de composición de Harmony medida mediante escenas sintéticas minimalistas en caja negra (un efecto/combinación por fixture), separada del apilador puro. |
| `pegcraft/bake/matriz_causal.py` | Calcula matrices por nodo en modo `paridad`, ajusta escala causal y 4K `ppv`, maneja `PointConstraint2` y aplica sesgo `K = [[1, tan], [0, 1]]`. | Contradice la evaluación medida en `sightread` (`modo="harmony"`, ADR-0010, sesgo `K(θ)`) y arrastra convenciones anisótropas heredadas. | Reescritura mínima apoyada directamente en `Evaluador(escena, modo="harmony")` de `sightread`, eliminando la compensación histórica de `paridad`. |
| `pegcraft/bake/deformadores.py` | Modela deformadores por curva/hueso y `BezierMesh` encontrando el punto más cercano de la curva de reposo y exportando segmentos `DeformadorSeg`. | Aproximación geométrica propia sin especificación formal ni batería sistemática de mediciones sintéticas en Harmony para bordes/pesos/mallas. | Modelo matemático documentado en especificación abierta (curvas, huesos, pesos, `BezierMesh`) validado con fixtures sintéticos en Harmony. |
| `pegcraft/deformador/` (`esquema.py`, `evaluador.py`, `refinado.py`, `escena.py`, `malla_bezier.py`) | Evaluador y esquema de cadenas deformadoras + malla Bézier consumido por `bake/deformadores.py`. | Forma parte de la misma capa de inferencia no auditada bajo `PROCEDENCIA.md`. | Consolidar junto con `bake/deformadores.py` bajo especificación matemática común, pruebas sintéticas de ida y vuelta y trazabilidad de caja negra. |
| `pegcraft/bake/burnin.py` | Genera un SVG vectorial de `BurnIn` usando constantes medidas sobre renders (`FACTOR=1.58`, `MARGEN_X=181`, `BASE_Y=987`, `ESTIRA_X=1.04`) y carga TTF del sistema con `fontTools`. | Constantes derivadas de renders de referencia no publicados; supuestos sin medir cuando el `PEG` del `BurnIn` tiene transformación; dependencia `fontTools` sin declarar. | Medir `BurnIn` con escenas sintéticas dedicadas (tipografía, alineación, caja de fondo, efecto del `PEG`) y declarar la fuente/métricas en un contrato abierto. |
| `pegcraft/bake/hornear.py`, `censo.py`, `gradientes.py`, `rango.py` | Orquesta el horneado a `escena.json`, tabla fija `CAMARAS` (`div=155.125` vs `156.25`), caché SVG de dibujos, degradados radiales/lineales y rango de fotogramas. | La tabla `CAMARAS` y varias decisiones (`div`, flips, radio del degradado radial con un solo caso) provienen de calibraciones ad-hoc previas. | Contrato único y versionado de `escena.json` basado en métricas reales de la cámara de la escena (`sightread`) y especificación auditada de degradados. |

#### B. Rasterizadores (`crates/pegcraft-render/` y `crates/pegcraft-gpu/`) — Prioridad 2

| Crate | Estado actual | Qué requiere para ser *clean room* |
|---|---|---|
| `crates/pegcraft-render/` (`src/main.rs`) | Rasterizador CPU (`kurbo` + `tiny-skia` + `roxmltree`). Implementa `multiplicar`, `suma`, desenfoque gaussiano, mattes, cámara `div` y flip Y acoplados al `escena.json` actual de `bake/`. | Aunque el código Rust es propio y sobre crates MIT/Apache-2.0, **su semántica de composición responde a las heurísticas de `bake/`**. Debe re-especificarse contra el contrato limpio de `escena.json` y validarse con imágenes doradas generadas solo desde escenas sintéticas. |
| `crates/pegcraft-gpu/` (`src/ir.rs`, `src/legacy.rs`) | **Paso 5.1-5.2 hecho (30-11-2026):** el modo `scene_ir` consume `pegcraft-scene-ir` y se compara contra el rasterizador CPU ([informe](informes/paso-5-gpu.md)). El modo heredado `escena.json` (`legacy.rs`) se retiró el 30-11-2026 (D10). | Unificar el lector de `escena.json` / SVG en una biblioteca Rust compartida del workspace y validar paridad píxel contra el rasterizador CPU sobre escenas sintéticas. |

> **Paso 2 (30-11-2026):** el contrato `scene_ir` v1 ([`formato/scene-ir.md`](formato/scene-ir.md)) y su rasterizador de sala limpia viven en `crates/pegcraft-scene-ir/`, con pruebas doradas sintéticas (`cargo test -p pegcraft-scene-ir`). Es un contrato nuevo, independiente del `escena.json` de `bake/`: `pegcraft-render` añadió el subcomando `scene-ir`; el modo `escena.json` se retiró el 30-11-2026 (D10, [informe](informes/paso-6-retiro-visor-y-modo-heredado.md)) y `scene_ir` es hoy el único. Informe: [`informes/paso-2-scene-ir.md`](informes/paso-2-scene-ir.md).

#### C. Visores interactivos (`crates/pegcraft-viewer/` y `crates/pegcraft-viewer-craft/`) — Prioridad 3

| Crate | Estado actual | Qué requiere para ser *clean room* |
|---|---|---|
| `crates/pegcraft-viewer/` | **Retirado el 30-11-2026** (spike duplicado de `pegcraft-viewer-craft`). | – |
| `crates/pegcraft-viewer-craft/` | **Retirado el 30-11-2026** (D10; lo reemplaza `pegcraft-estudio`, crate `pegcraft-ui-app`). Antes de retirarse: (1) `crates/Cargo.toml` copia el bloque `[patch.crates-io]` de FilmCraft con revisiones Git fijas de `storytold/egui` y `storytold/winit`; (2) su `Cargo.lock` ya no es el de FilmCraft (workspace regenerado el 30-11-2026), pero el `[patch]` de forks sigue siendo obligatorio: sin él `craft-ui` no compila; (3) duplica `render.rs` de `pegcraft-render`; (4) `abrir.rs` asume ejecución desde la raíz del repo invocando `python` por subproceso. | Reemplazar siguiendo la arquitectura modular de [`docs/plan-interfaz-desacoplada.md`](plan-interfaz-desacoplada.md): workspace Rust único, sin `[patch]` externos (o con `eframe`/`egui` estándar de `crates.io` y `Cargo.lock` propio), reutilizando el crate de render como biblioteca en vez de copiar archivos, y leyendo la escena/horneado a través de una frontera de datos limpia y desacoplada del sistema de archivos local. |

---

### 2.3. Piezas de soporte, herramientas y formatos propios (auditoría documental y adaptación de contratos)

Estas piezas **no implementan ingeniería inversa del formato propietario**: trabajan sobre modelos propios (`dibujo` v1, `plano`, `xmlfiel`) o consumen la API pública de `sightread`/`pegcraft`. No requieren reescritura desde cero salvo donde consumen `bake/`, pero sí necesitan pasar una auditoría formal de procedencia y contratos:

| Área | Módulos / archivos | Acción requerida para *full clean room* |
|---|---|---|
| **Modelo de dibujo propio** | `pegcraft/dibujo/` (`modelo.py`, `svg.py`, `cli.py`, `verificar.py`), `docs/formato/modelo-de-dibujo.md` | Ya consume solo `sightread.tvg` y define esquema abierto v1; revisar cobertura de pruebas para trazos de perfil variable y degradados, y registrar procedencia explícita (formato propio). |
| **XML fiel (round-trip)** | `pegcraft/formato/xmlfiel.py` | Tokenizer genérico en stdlib sin semántica Harmony. Quitar referencias de historial residuales en docstrings y documentar su gramática y casos límite en una especificación corta con pruebas de propiedad. |
| **Compilador de plano** | `pegcraft/planofmt/` (`comun.py`, `exportar.py`, `tensores.py`, `censo_crudo.py`), `pegcraft/compilar/` (`plano.py`, `residual.py`, `almacen.py`, `avisos.py`, `cli.py`) | Formato intermedio propio. Reemplazar llamadas que hoy dependen del horneado heredado (`apilado`, `matriz_causal` `paridad`, `censo`) por el nuevo módulo `bake` *clean room*; revisar la nota de `EXT_CANALES` en `comun.py` para dejar la especificación autocontenida. |
| **Análisis, medición y CLI** | `pegcraft/analisis/`, `pegcraft/medir/`, `pegcraft/diag/`, `pegcraft/gpu/`, `pegcraft/ver.py`, `pegcraft/config.py`, `pegcraft/keyframes.py`, `pegcraft/__main__.py`, `scripts/` | Solo orquestan o miden imágenes (`numpy`, `Pillow`, `scipy`). Auditar que `analisis/escena.py` sincronice su lista de nodos soportados con las tablas de `PROCEDENCIA.md` en vez de listas empíricas separadas; `config.py` ya está parametrizado por entorno. |
| **Publicación, empaquetado y ejemplo** | `tools/publicar/`, `tools/empaquetar/`, `ejemplos/escena_minima/` | Infraestructura y fixture sintético propios; añadir `auditar_cleanroom` / chequeo de lockfiles propios y `pyproject.toml` reproducible. |

---

## 3. Orden recomendado de reemplazo

1. **Fase 0 — Higiene de build y dependencias (hecha el 30-11-2026, salvo los forks):** workspace `crates/Cargo.toml` con `Cargo.lock` regenerado, `crates/pegcraft-viewer/` retirado y extras `burnin`/`diag` en `pyproject.toml`. Queda decidir `cargo vendor` o sustituir `craft-ui`, que obliga a los forks de `storytold`.
2. **Fase 1 — Cierre de pureza en `sightread/`:** sustituir las pocas reglas marcadas `Harmony (render)` (`P02`, `R19`) por escenas sintéticas medidas en caja negra y consolidar un catálogo completo de atributos y nodos de composición en `sightread/docs/PROCEDENCIA.md`.
3. **Fase 2 — Reemplazo de evaluación y horneado (`pegcraft/bake/` + `pegcraft/deformador/`):** implementar un horneador limpio v2 encima de `Evaluador(escena, modo="harmony")`, re-especificando paso a paso apilado Z/bitmap, `CUTTER`, `AutoPatch`, `BLEND_MODE_MODULE`, `GLOW`, `COLOR_CARD`, `BurnIn`, cámara y deformadores con pruebas sintéticas medidas en Harmony. Retirar entonces el modo `paridad` legado.
4. **Fase 3 — Unificación de rasterizadores (`pegcraft-render` + `pegcraft-gpu`):** extraer una biblioteca compartida de escena horneada y SVG en Rust, eliminar código duplicado y certificar paridad CPU/GPU sobre fixtures sintéticos + `ejemplos/escena_minima/`.
5. **Fase 4 — Interfaz visual desacoplada:** reemplazar `pegcraft-viewer-craft` según [`docs/plan-interfaz-desacoplada.md`](plan-interfaz-desacoplada.md), sin dependencias Git no publicadas en `crates.io` ni copias de código entre crates.
6. **Fase 5 — Auditoría final y actualización de manifiestos:** solo cuando las fases 0–4 estén cerradas y verificadas con pruebas diferenciales sintéticas se actualizarán [`NOTICE`](../NOTICE), [`ATTRIBUTION.md`](../ATTRIBUTION.md), [`LIMPIEZA_PENDIENTE.md`](../LIMPIEZA_PENDIENTE.md) y [`README.md`](../README.md) para retirar la advertencia de envoltorio no auditado.

---

## 4. Criterio de salida (*Definition of Done* de *full clean room*)

- Ningún archivo fuente o de build de producción referencia semántica sin respaldo en `PROCEDENCIA.md` (o especificación matemática propia declarada).
- Cero `Cargo.lock` heredados de terceros y cero parches Git obligatorios sin fuente trazable y empaquetable.
- Cero duplicación entre `pegcraft-render`, `pegcraft-gpu` y el visor; un solo workspace Rust compilable con `cargo test --workspace`.
- Suites de `sightread`, `pegcraft` (`tests/`), `tools/publicar` y los crates Rust verdes ejecutándose únicamente sobre escenas y dibujos sintéticos reproducibles.
- `publicar.py --en-seco` verde con **0 hallazgos** en todo el árbol.
