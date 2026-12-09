# Guardado del estudio, segunda tanda (G4-G7)

Rama `lector-guardado2`, desde `lector` = `5018ba4` (ya traia G0-G3 y los restos de la interfaz con multiseleccion). Las decisiones del dueño (02-12-2026) mandan y no se cambiaron: la sesion vive al lado de la carpeta de la escena; Guardar escribe una version en la sesion y nunca el `.xstage`; exportar a `.xstage` queda fuera; el deshacer vive solo en memoria (no se lee el diario hacia atras, G9 queda fuera); cerrar sin guardar descarta y borra la sesion; solo una caida deja el diario para recuperar.

## Que cambio

### 1. Contrato aditivo (`pegcraft-ui-contract`)

- `StudioSnapshot::session: SessionState` (`#[serde(default)]`): `active`, `location` (el NOMBRE de la carpeta de la sesion, nunca una ruta absoluta), `dirty`, `version`, `recovery: Option<RecoveryOffer { location, steps }>` y `rejected: Option<String>` (por que no hay sesion).
- `UndoState` gana `undo_depth`, `redo_depth`, `memory_bytes`, `memory_limit` (la estructura entera es `#[serde(default)]`). `can_undo`, `can_redo` y los rotulos ya existian.
- Dos variantes nuevas de `UiCommand`: `RecoverSession` y `DiscardRecovery`; `VARIANT_NAMES` pasa de 48 a 50.
- `cargo tree` del contrato: sin dependencias nuevas (solo `serde`). Un snapshot JSON anterior abre: la prueba le quita `session` y los cuatro campos de `undo_state` al JSON de la muestra y lo vuelve a leer. El mock informa profundidades y rechaza los dos comandos de sesion con motivo.

### 2. Shell (`pegcraft-ui-shell`)

- **Marca de sucio:** el titulo de la ventana (`escena* - pegcraft estudio`, solo se pide cuando cambia) y la barra de estado (`Sesion <carpeta> - v2 - sin guardar`; es texto fijo, no un aviso que se retira a los 6 s).
- **Cerrar con cambios** (la X del sistema o Archivo > Salir): el cierre se cancela (`ViewportCommand::CancelClose`) y un modal pregunta **Guardar / Descartar / Cancelar**. Guardar solo cierra si el motor guardo; si falla, el dialogo sigue y el motivo sale en la barra. Descartar cierra sin guardar (el backend borra la sesion al soltarse). Sin cambios, o con un motor sin sesion, no pregunta.
- **Caida:** si `session.recovery` trae una oferta, un modal **Recuperar / Descartar** (se contesta solo con sus botones; lo de abajo no responde). Ya no se recupera nada sin preguntar.
- **Escena sin sesion** (ubicacion protegida): el motivo queda en la barra de estado de forma permanente y Guardar queda deshabilitado.
- Deshacer / Rehacer del menu y de la barra ya seguian `can_undo` / `can_redo`; ahora hay pruebas que lo fijan.

### 3. Deshacer diferencial con tope por memoria (`pegcraft_ui_ir::deshacer`)

- Antes: la pila guardaba una copia completa de la edicion por paso. Ahora cada paso es un `Cambio` con su inverso: por instancia, los campos que cambiaron y, de las llaves de animacion, **solo las llaves que cambiaron**; mas lo global (nodos creados y pivote) si cambio. Un paso de una propiedad pesa lo mismo en una escena de 10 piezas que en una de 5 000.
- **Tope en bytes**, no en pasos (cada `Cambio` declara `bytes()`): al registrar se descartan los mas viejos hasta que cabe. Por omision 64 MB; `PEGCRAFT_DESHACER_MB` o `SceneIrBackend::con_tope_de_deshacer`. Un paso que solo ya no cabe tambien se descarta.
- **Fusion de gestos:** 200 borradores (`commit:false`) + 1 confirmacion (`commit:true`) = 1 paso, del estado previo al primer borrador al final. Deshacer con un gesto a medias lo cancela.
- El snapshot informa profundidad y memoria. El diario no se usa para deshacer.

### 4. Versiones atomicas

Cada Guardar escribe la version entera en `versiones/.nueva-vNNNN/` (con `fsync`) y la publica con un `rename` a `versiones/vNNNN/`; despues actualiza `scene.json` y `anim/` y reinicia el diario. Un `panic` inyectado en cualquiera de las escrituras deja la version anterior byte a byte igual y no deja una `vNNNN` a medias; lo que queda en `.nueva-*` no cuenta como version. El numero de la proxima version se calcula mirando el disco. Formato documentado en `docs/formato/sesion.md`.

### 5. Salvaguarda de produccion sin depender de una variable

La union de `OpcionesSesion::protegidas`, `PEGCRAFT_RUTAS_PROTEGIDAS` y el archivo `rutas_protegidas.txt` de la carpeta de configuracion del usuario (`%APPDATA%\pegcraft\`; en otros sistemas `$XDG_CONFIG_HOME/pegcraft/` o `$HOME/.config/pegcraft/`): una ruta por linea, `#` comenta, un archivo ausente no protege nada. `OpcionesSesion::config` apunta a otra carpeta de configuracion (pruebas e instalaciones raras). **No hay ninguna ruta de disco real en el codigo, las pruebas ni los documentos**: las pruebas usan carpetas temporales. Con la escena protegida el backend rechaza crear la sesion (`ErrorSesion::Protegida`, con la ruta que protege y la instruccion de indicar otra ubicacion) y no escribe nada; `SceneIrBackend::abrir_estudio` (lo que usa `pegcraft-estudio`) abre entonces la escena solo para verla y deja el motivo en `SessionState::rejected` para que el shell lo muestre.

## Pruebas nuevas (cada una con su mutacion en rojo)

Cada prueba se escribio antes que el codigo; la mutacion se aplico a mano sobre el codigo, se corrio la prueba en rojo y se revirtio. Salida de las mutaciones (extracto de `cargo test`):

| Punto | Prueba (archivo) | Que mide | Mutacion | Resultado en rojo |
|---|---|---|---|---|
| 1 contrato | `un_snapshot_anterior_a_la_sesion_sigue_abriendo` (`pegcraft-ui-contract/tests/roundtrip.rs`) | el JSON anterior (sin `session` ni los 4 campos de `undo_state`) abre y vale por omision | quitar `#[serde(default)]` de `StudioSnapshot::session` | `panicked ... un snapshot anterior debe abrir: Error("missing field `session`")` |
| 1 contrato | `las_muestras_cubren_todas_las_variantes` | `VARIANT_NAMES` cubre `RecoverSession` y `DiscardRecovery` | (el `match` exhaustivo de `variant_name` y de los backends obliga a cubrirlas: sin ellas no compila) | error E0004 al compilar el mock antes de manejarlas |
| 3 deshacer | `aplicar_y_deshacer_devuelve_el_mismo_estado`, `deshacer_y_rehacer_en_el_backend_vuelven_al_estado_exacto` (`pegcraft-ui-ir/tests/deshacer.rs`) | 200 pasos: cada estado intermedio vuelve exacto con `PartialEq`; en el backend, la imagen vuelve pixel a pixel | `Cambio::deshacer` aplica el «despues» | `FAILED` las tres pruebas: `assertion left == right failed: tras deshacer el paso 199` |
| 3 deshacer | `diez_mil_ediciones_con_un_tope_chico_no_lo_superan`, `el_tope_de_memoria_se_configura_y_se_informa_en_el_contrato` | 10 000 ediciones con tope de 16 KB; 300 con 2 KB por el backend: `bytes() <= tope` tras cada paso | quitar `ajustar()` en `Pila::registrar` | `paso 38: 16558 bytes superan el tope 16384` y `paso 4: 2215 > 2048` |
| 3 deshacer | `doscientos_borradores_y_una_confirmacion_son_un_solo_paso` | 200 `commit:false` + 1 `commit:true` = 1 paso y un deshacer devuelve la imagen de ANTES del gesto | la confirmacion toma como base el estado del ultimo borrador | `un solo deshacer devuelve la imagen de antes del gesto` |
| 3 deshacer | `un_paso_cuesta_lo_mismo_con_diez_piezas_que_con_cinco_mil` | el paso no depende del tamaño de la escena y pesa < 1 KB | (verde; no se muta: es una cota) | |
| 4 versiones | `un_panic_inyectado_en_cualquier_escritura_deja_la_version_anterior_intacta`, `un_temporal_que_dejo_una_caida_...` (`tests/sesion_atomica.rs`) | `panic` en cada escritura de un Guardar (se recorren todas): `v0001` con la misma huella, ninguna `vNNNN` incompleta, el reintento guarda | escribir directo en `versiones/vNNNN` y quitar el `rename` | `panic en la escritura 1: v0002 quedo a medias` y `el resto se limpio y la version es la completa left: [".nueva-v0001", "v0001"]` |
| 5 rutas | `una_ruta_del_archivo_de_configuracion_protege_sin_ninguna_variable`, `la_union_...` (`tests/rutas_protegidas.rs`) | una escena bajo una ruta del archivo no crea sesion y la zona queda intacta; union de opciones y archivo; la carpeta de configuracion por sistema | leer otro nombre de archivo en vez de `rutas_protegidas.txt` | `FAILED` ambas (las demas, sobre el parseo, siguen verdes) |
| 1-5 backend | `el_estado_de_la_sesion_sigue_...`, `una_caida_se_ofrece_para_recuperar_y_no_se_recupera_sola`, `descartar_la_caida_...`, `no_se_recupera_encima_de_cambios_sin_guardar`, `una_escena_en_ubicacion_protegida_se_abre_sin_sesion_...` (`tests/estudio.rs`) | `SessionState` (active, dirty, version, nombre sin separadores), la oferta, recuperar, descartar, y la escena protegida sin escribir nada | `abrir_estudio` no ofrece la huerfana | `FAILED` 3 pruebas: `hay una oferta de recuperacion`, `no hay ninguna sesion que recuperar` |
| 2 shell | `cerrar_con_cambios_pregunta_...`, `descartar_cierra_sin_guardar`, `guardar_y_cerrar_...`, `salir_del_menu_con_cambios_...` (`pegcraft-ui-shell/tests/guardado_shell.rs`) | la X y Salir con cambios cancelan el cierre y abren el modal; cada boton hace lo suyo | cerrar sin comprobar los cambios | `FAILED` 5 de 16 |
| 2 shell | `si_guardar_falla_no_se_cierra_y_se_dice_por_que` | Guardar rechazado no cierra y deja el motivo | cerrar aunque Guardar falle | `FAILED` 1 de 16 |
| 2 shell | `tras_una_caida_se_pregunta_antes_de_recuperar_...`, `recuperar_...`, `descartar_la_recuperacion_...`, `mientras_se_pregunta_lo_de_abajo_no_responde` | el modal de caida; ningun comando se manda solo; lo de abajo no responde | recuperar sin preguntar | `FAILED` 4 de 16 |
| 2 shell | `el_titulo_de_la_ventana_marca_lo_que_no_se_ha_guardado` | `*` en el titulo, solo se pide cuando cambia | titulo sin marca | `FAILED` 1 de 16 |
| 2 shell | `deshacer_y_rehacer_del_menu_...`, `los_botones_de_deshacer_y_rehacer_...`, `la_barra_de_estado_dice_...`, `una_escena_sin_sesion_muestra_el_motivo_...` | menu y botones segun `UndoState`; la barra dice sesion, version y sin guardar; el motivo de una escena sin sesion sigue tras 15 s simulados | (verdes; el menu y los botones ya cumplian: son candados) | |

## Supuestos y decisiones

- **`abrir_estudio` degrada, no falla**, ante una escena protegida: abre sin sesion y muestra el motivo. El pedido decia «el backend lo rechaza con motivo claro (que el shell muestre)»; para que el shell pueda mostrarlo hace falta un backend, asi que el rechazo es de la SESION, no de la escena. `abrir_xstage_en_sesion` sigue devolviendo `Err(Protegida)` como antes.
- **Recuperar reemplaza la sesion nueva vacia** y se niega (con motivo) si ya hay cambios sin guardar o pasos de deshacer: no se pisa trabajo de ahora. Descartar una caida borra su carpeta, solo si es una sesion (`sesion.json` y `.sesion-` en el nombre) y ningun proceso vivo la tiene abierta.
- **Granularidad del inverso:** por instancia para los campos escalares (decenas de bytes) y por llave para las llaves. No hay ventana de fusion por tiempo (800 ms de otras herramientas): la fusion es solo por gesto, que es lo que pidio el criterio.
- Si un Guardar cae DESPUES del `rename` (la version ya existe) y antes de reiniciar el diario, el siguiente Guardar crea la version siguiente con el mismo contenido: una version duplicada, nunca una perdida.
- `fsync` de la carpeta contenedora no se hace (no es portable); la version esta completa al publicarla pero su entrada de directorio podria no haber llegado al disco si se corta la luz justo ahi.
- El modal se prueba sin ventana (banco `Context::run_ui`); **no se capturo `--screenshot` del modal** en esta tanda.
- Las pruebas del backend que llaman a Python tardan (~40 s en `tests/estudio.rs`, ~27 s la de 10 000 ediciones en modo debug).

## Que queda

- G8 (formato `ediciones.md` y exportador a `.xstage`): fuera por decision del dueño. G9 (deshacer leyendo el diario): fuera por decision del dueño. G10 (base como plano v2): sin empezar.
- Autoguardado y panel de historial: no pedidos.
- Capturas `--screenshot` de los dos modales (hace falta ventana).
- `Ctrl+Z` / `Ctrl+Y` siguen enviando el comando aunque `can_undo` sea falso (el backend responde `Unchanged`); el menu y la barra si respetan `UndoState`.

## Salida cruda del gate

Sobre el commit de codigo `8b953ff` (los cambios posteriores son solo documentos):

```text
$ cargo test --workspace --offline          (en crates\, con una carpeta de compilacion propia del worktree, ver nota)
57 binarios de prueba: 465 passed, 0 failed, 0 ignored; rc=0 (incluye los doc-tests)
  deshacer.rs 7 passed (27 s) | estudio.rs 5 passed (40 s) | guardado.rs 15 passed (155 s) | sesion_atomica.rs 3 passed
  rutas_protegidas.rs 6 passed | guardado_shell.rs 16 passed | roundtrip.rs (contrato) 8 passed

$ cargo build --release --offline            (target compartido; recien compilado 09:57)
Finished `release` profile [optimized] target(s) in 8.60s    rc=0

$ PEGCRAFT_EXE=...\release\pegcraft-render.exe PEGCRAFT_GPU_EXE=...\release\pegcraft-gpu.exe python -m unittest discover -s tests
Ran 755 tests in 393.756s
OK                                           rc=0

$ python -I -m unittest discover -s sightread/tests -t .
Ran 409 tests in 10.764s
OK (skipped=1)

$ python -m unittest discover -s tools/publicar
Ran 14 tests in 5.053s
OK
```

**Nota sobre la carpeta de compilacion compartida.** Cuatro corridas de `cargo test --workspace` sobre la carpeta de compilacion COMPARTIDA fallaron por artefactos ajenos, no por el codigo: en dos, `pegcraft-ui-contract` aparecia sin `SessionState` (otro worktree reescribe el mismo `libpegcraft_ui_contract-<hash>.rlib`: el hash de un crate de ruta no cambia entre worktrees, asi que comparten el archivo); en una fallo el doc-test de `pegcraft-ui-ir` por lo mismo (pasa sola); y en otra `pegcraft-scene-ir::linea_tg04::el_poligono_con_perfil_de_linea_tiene_el_pico_de_harmony` (crate que esta tanda no toco; pasa sola: 8 passed). `cargo clean -p` no alcanza mientras otro proceso reconstruye. La corrida que vale es la de arriba, con una carpeta de compilacion propia de este worktree (queda en disco y se puede borrar). Los ejecutables `release` para Python salen de la carpeta compartida, como se pidio: `pegcraft-render` y `pegcraft-gpu` no dependen de los crates `ui-*`.
