> **Nota (30-11-2026):** documento de plan, historico. El visor heredado `pegcraft-viewer-craft` y el modo `escena.json` que cita se retiraron (decision D10); ver [`informes/paso-6-retiro-visor-y-modo-heredado.md`](informes/paso-6-retiro-visor-y-modo-heredado.md).

# Plan: workspace Rust único en `crates/`

Estado: **ejecutado el 30-11-2026** (ver «Resultado de la ejecución» al final). Lo anterior a ese apartado es el plan y el estado medido ANTES de ejecutarlo. Complementa la Fase 0 de [`hoja-de-ruta-cleanroom.md`](hoja-de-ruta-cleanroom.md).

## Estado actual medido

| Crate | `Cargo.lock` propio | Dependencias externas | Origen (ver `ATTRIBUTION.md`) |
|---|---|---|---|
| `pegcraft-render` | sí | `kurbo`, `tiny-skia`, `serde_json`, `roxmltree` (crates.io) | propio |
| `pegcraft-gpu` | sí, **copiado de otro proyecto** | `vello` 0.10, `pollster`, `png`, `serde_json`, `roxmltree`; declara su propio `[workspace]` vacío | propio; lock heredado |
| `pegcraft-viewer` | sí, **sembrado de otro proyecto** | `egui` 0.35, `egui-winit`, `egui-wgpu`, `winit` 0.30 y las de render | spike duplicado; lock heredado |
| `pegcraft-viewer-craft` | sí, **sembrado del de FilmCraft** | `eframe`/`egui` 0.37 con `[patch.crates-io]` a forks git de `storytold` con `rev` fijo, `craft-ui` por git, `vello`, `rfd` | `[patch]` copiado de FilmCraft |

Los cuatro crates son independientes: ninguno es miembro de un workspace común, así que hay cuatro `Cargo.lock` y cuatro directorios `target/` posibles.

### Duplicación medida (SHA-256 de los archivos)

| Archivo | Hash (primeros 12) | Resultado |
|---|---|---|
| `pegcraft-viewer/src/nodos.rs` | `cea819615399` | idéntico a `pegcraft-viewer-craft/src/nodos.rs` |
| `pegcraft-viewer/src/render.rs` | `696933c6f0f2` | difiere de `pegcraft-viewer-craft/src/render.rs` (`111e4ee66196`): 28 líneas de `diff` |
| `pegcraft-render/src/main.rs` | `745e7c080067` | no es copia byte a byte de ningún `render.rs`: 741 y 758 líneas de `diff` contra cada visor |

Conclusión: `nodos.rs` está duplicado literalmente; los dos `render.rs` de los visores son adaptaciones parecidas entre sí (no idénticas) de la lógica de `pegcraft-render`. `ATTRIBUTION.md` dice «copias idénticas byte a byte en los dos visores» para `render.rs`; la medición de arriba lo contradice, y esa frase debe corregirse cuando se ejecute este plan.

### Constancia de `cargo check --offline`

- `pegcraft-render`: `Finished dev profile` (2,4 s), sin errores.
- `pegcraft-gpu`: `Finished dev profile` (21 s), sin errores.
- Los dos pasan porque la caché local de cargo ya tiene las dependencias; en un equipo limpio hace falta red.

## Propuesta

1. **Retirar `crates/pegcraft-viewer/`** (spike duplicado de `pegcraft-viewer-craft`, ya señalado en la hoja de ruta, sección C). Antes: confirmar que nada lo invoca (`grep -rn "pegcraft-viewer/" .` solo debe dar comentarios y documentación) y actualizar la cabecera de `pegcraft-viewer-craft/src/main.rs` y la frase de `ATTRIBUTION.md` que lo cita.
2. **Crear `crates/Cargo.toml`** de workspace:

   ```toml
   [workspace]
   resolver = "3"
   members = ["pegcraft-render", "pegcraft-gpu", "pegcraft-viewer-craft"]

   # El [patch] solo se admite en la raíz del workspace: se mueve aquí desde
   # pegcraft-viewer-craft/Cargo.toml, con su aviso de procedencia (ATTRIBUTION.md).
   [patch.crates-io]
   # ... entradas actuales de storytold/egui y storytold/winit ...
   ```

   Y quitar el `[workspace]` vacío de `pegcraft-gpu/Cargo.toml` y el `[patch.crates-io]` de `pegcraft-viewer-craft/Cargo.toml`. Riesgo: `pegcraft-viewer-craft` usa `edition = "2024"` y `rust-version = "1.95"`; cada crate conserva su edición, pero hay que verificar el resolver. Con el `[patch]` en la raíz, el parche afecta a todo el workspace: hoy `pegcraft-render` y `pegcraft-gpu` no usan egui ni winit, así que no cambia nada, pero se comprueba con `cargo tree`.
3. **Un único `Cargo.lock`** en `crates/`: borrar los cuatro locks heredados y generar uno nuevo. Desaparecen el lock de `pegcraft-gpu` copiado de otro proyecto, el de `pegcraft-viewer` y el sembrado de FilmCraft. Las versiones resueltas cambiarán y hay que recompilar y probar los tres crates.
4. **Reutilizar en vez de copiar:** extraer el rasterizado de `pegcraft-render` a un crate de biblioteca (miembro del workspace) que `pegcraft-viewer-craft` consuma, y eliminar su `render.rs` adaptado. Es un paso posterior y aparte (Fase 4 de la hoja de ruta); este plan solo deja el workspace listo.
5. **Decisión pendiente sobre los forks git:** `cargo vendor` (sobrevive si desaparecen los repositorios, pero ocupa mucho) o retirar el `[patch]` y usar `egui`/`eframe` de crates.io. La hoja de ruta prefiere lo segundo.

## Pasos de ejecución (cuando se autorice)

Comandos relativos a la raíz del repositorio, en PowerShell 5.1:

```powershell
# 1. retirar el spike duplicado
git rm -r crates/pegcraft-viewer

# 2. escribir crates/Cargo.toml (ver arriba) y editar los tres manifiestos

# 3. descartar los locks heredados
git rm crates/pegcraft-render/Cargo.lock crates/pegcraft-gpu/Cargo.lock crates/pegcraft-viewer-craft/Cargo.lock

# 4. PASO PENDIENTE QUE NECESITA RED Y PERMISO: regenerar el lock del workspace
cargo generate-lockfile --manifest-path crates/Cargo.toml

# 5. verificar
cargo check --offline --manifest-path crates/Cargo.toml --workspace
cargo test --manifest-path crates/Cargo.toml --workspace
```

El paso 4 consulta crates.io y GitHub (forks de `storytold`): **no se corre sin permiso explícito**. Hasta entonces el estado es el actual.

## Riesgos

- Un lock regenerado resuelve versiones nuevas: puede romper `pegcraft-viewer-craft` (API inestable de `craft-ui`, forks fijos) o `vello`/`wgpu`. Mitigación: no borrar nada hasta que los tres crates compilen y `pegcraft ver` sobre `ejemplos/escena_minima` dé la misma imagen que `esperado_f1.png`.
- Al pasar a workspace, el directorio `target/` sube a `crates/target/`. Hay que revisar la ruta del binario que busca el código Python (`grep -rn "target" pegcraft/`) y ajustarla en el mismo cambio.
- Quitar el `[patch]` de FilmCraft cambia la procedencia declarada: actualizar `ATTRIBUTION.md` en el mismo cambio.

## Resultado de la ejecución

Hecho: `git rm -r crates/pegcraft-viewer`; `crates/Cargo.toml` con miembros `pegcraft-render`, `pegcraft-gpu`, `pegcraft-viewer-craft` (`resolver = "3"`, `[profile.release]` movido a la raíz); quitado el `[workspace]` vacío de `pegcraft-gpu`; borrados los tres `Cargo.lock` heredados y generado uno nuevo con `cargo generate-lockfile --manifest-path crates/Cargo.toml` (con red). Los ejecutables van ahora a `crates/target/release/`; `pegcraft/config.py` y `pegcraft/gpu/render_lote.py` apuntan ahí (`target/` ya estaba en `.gitignore`).

Decisión sobre los forks (reversible): se probó primero quitar el `[patch.crates-io]` y usar egui/eframe/winit de crates.io. `cargo check --workspace` falló en `craft-ui` (revisión fijada) con:

```
error[E0432]: unresolved import `egui::ime_context`
error[E0599]: no associated function or constant named `new` found for struct `IMEOutput`
error[E0609]: no field `owner` on type `&IMEOutput`
error[E0609]: no field `right_to_left` on type `&Arc<egui::Style>`
error[E0609]: no field `right_to_left` on type `Arc<egui::Style>`
error: could not compile `craft-ui` (lib) due to 5 previous errors
```

`craft-ui` usa APIs que solo tienen los forks de egui. Por eso el `[patch]` quedó en `crates/Cargo.toml` con su aviso de procedencia, sin `cargo vendor`. Con el `[patch]` restituido, `cargo check --workspace`, `cargo test --workspace` y `cargo build --release -p pegcraft-render` pasan, y `pegcraft ver ejemplos/escena_minima/escena.xstage 1` da una imagen idéntica a `esperado_f1.png` (`ImageChops.difference(...).getbbox()` = `None`). Salir de los forks exige sustituir `craft-ui` (Fase 4 de la hoja de ruta) o vendorizarlos.
