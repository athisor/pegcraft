# Sesion de edicion del estudio

Al abrir un `.xstage` con `SceneIrBackend::abrir_xstage_en_sesion` (lo que hace `pegcraft-estudio --abrir escena.xstage`) el estudio crea una **sesion**: la version nueva de la escena, con nuestra estructura, al lado de la carpeta de la escena. El `.xstage` original no se abre nunca para escribir.

## Donde

En la carpeta que contiene la carpeta de la escena: `<contenedor>/<escena>.sesion-NNNN/` (`NNNN` = el siguiente libre; la carpeta se crea sin reutilizar una que ya exista). `--sesiones <carpeta>` o `PEGCRAFT_SESIONES` la ponen en otra parte.

**Salvaguarda.** Si el contenedor esta bajo una ruta protegida no se crea nada y se devuelve `ErrorSesion::Protegida` con el motivo y pidiendo otra ubicacion. Las rutas protegidas se declaran fuera del codigo y del repositorio; manda la **union** de tres fuentes:

1. `OpcionesSesion::protegidas`;
2. la variable `PEGCRAFT_RUTAS_PROTEGIDAS` (separadas por `;`);
3. el archivo `rutas_protegidas.txt` de la carpeta de configuracion del usuario, que no depende de ninguna variable: `%APPDATA%\pegcraft\` en Windows y `$XDG_CONFIG_HOME/pegcraft/` (o `$HOME/.config/pegcraft/`) en los demas sistemas. Una ruta por linea; se ignoran las lineas en blanco y las que empiezan con `#`. Si el archivo no existe no protege nada. `OpcionesSesion::config` apunta a otra carpeta de configuracion.

`SceneIrBackend::abrir_estudio` (lo que usa `pegcraft-estudio`) no falla con una escena protegida: la abre solo para verla, sin sesion y sin escribir nada (ni en la ubicacion protegida ni en ningun otro lado), y deja el motivo en `SessionState::rejected` para que la interfaz lo muestre en la barra de estado. `Guardar` queda deshabilitado. Con `--sesiones <carpeta>` fuera de la zona protegida si se crea la sesion.

## Estructura (modelo de plano como carpeta)

```text
<escena>.sesion-0001/
  sesion.json            esquema, nombre del .xstage, bytes y huella FNV-1a64 al abrir, estado
  bloqueo.json           pid del programa que la tiene abierta
  scene.json             lo global: nodos creados, pivote, indice de instancias
  anim/<slug>.anim.json  UNA instancia (pieza) con sus ediciones
  .journal/actual.jsonl  el diario: una linea por paso confirmado
  versiones/v0001/       cada «Guardar»: copia de scene.json y anim/
```

Cada instancia se identifica con su **identidad estable**: la `piece.key` del horneado (`scene_ir` 1.3; el estudio hornea con `--procedencia`), o el `id` del nodo si no trae pieza. Una forma suelta (sin identidad propia) se identifica con la de su pieza, el dibujo expuesto (`piece.extra.dibujo`) y su indice: `Pieza@0|elements/X/X-2.tvg/1`. La ruta posicional del arbol horneado (`"0.2"`) NO es estable entre fotogramas y no se guarda.

Un `anim/*.anim.json` es `{ "ident": ..., "registro": { desactivado, opacidad, desenfoque, posicion, desconectado, borrado, recorte_quitado, capa, llaves } }` (solo los campos con valor).

## Alcance de cada edicion

| Edicion | Alcance |
|---|---|
| Mover, girar o escalar una pieza con `Animar` activo (`animate_current` / `animate_range`) | Una **llave** en el fotograma actual. Entre dos llaves se interpola linealmente (componente a componente de la matriz); antes de la primera y despues de la ultima vale la mas cercana |
| Lo mismo sin `Animar` | Cambia el valor de **toda la capa** (todos los fotogramas) |
| Visibilidad, opacidad, desenfoque, cables, borrar, posicion en el grafo, nodos creados | Toda la capa |
| Cualquier edicion de una **forma suelta** | Todos los fotogramas donde se expone **el mismo dibujo** de su pieza |

Lo que `scene_ir` no puede expresar (animar opacidad con llaves, cambiar el dibujo de una celda, sustituciones) sigue rechazado con motivo, como antes.

## Deshacer

Solo en memoria, mientras el programa esta abierto: no se vacia al cambiar de fotograma y no sobrevive al cierre. El diario no sirve para deshacer: sirve para recuperar tras una caida.

La pila es **diferencial** (`pegcraft_ui_ir::deshacer`): cada paso es un `Cambio` con su inverso, es decir, solo lo que ese paso toco (por instancia, los campos que cambiaron y, de las llaves, solo las llaves que cambiaron). Un paso de una propiedad pesa unos cientos de bytes y no depende de cuantas piezas tiene la escena.

- **Tope por memoria, no por cantidad de pasos:** cada paso declara cuanto ocupa (`Cambio::bytes`); al registrar uno nuevo se descartan los mas viejos hasta que la pila vuelva a caber. Por omision 64 MB; `PEGCRAFT_DESHACER_MB` o `SceneIrBackend::con_tope_de_deshacer` lo cambian. El contrato informa `UndoState::{undo_depth, redo_depth, memory_bytes, memory_limit}`.
- **Un gesto es un paso:** los borradores (`commit:false`) de un arrastre no entran a la pila; la confirmacion (`commit:true`) registra UN paso del estado de antes del primer borrador al de ahora. Deshacer con un gesto a medias lo cancela.
- Rehacer se trunca al editar. No hay ventana de fusion por tiempo (la de 800 ms de otras herramientas): la fusion es solo por gesto.

## Diario, cierre y caida

- Un paso confirmado (`commit`) anexa **una linea** con el estado nuevo de las instancias que toco (los borradores de un arrastre no se escriben). Un hilo propio la escribe con `fsync`: `dispatch` nunca espera al disco.
- **Cerrar sin guardar** (soltar el backend): se borra la carpeta de la sesion. Con alguna version guardada se conservan `scene.json`, `anim/` y `versiones/` y se borra el diario.
- **Una caida** deja la carpeta con su diario. `sesion::huerfanas(xstage, ..)` lista las sesiones cuyo `bloqueo.json` es de un proceso que ya no corre y que traen pasos; `OpcionesSesion::recuperar` retoma una (lo ultimo guardado mas el diario; una linea final cortada se descarta con aviso).
- **El estudio no la recupera sola.** `SceneIrBackend::abrir_estudio` abre una sesion nueva y OFRECE la huerfana en `SessionState::recovery` (nombre de su carpeta y pasos); la interfaz pregunta y responde con `UiCommand::RecoverSession` (la nueva, que debe estar sin cambios, se borra y se retoma la huerfana) o `UiCommand::DiscardRecovery` (se borra la huerfana: las descartadas no se conservan). Una sesion que otro programa vivo tiene abierta no se ofrece ni se borra.
- **Cerrar con cambios** (la X o Archivo > Salir): la interfaz pregunta Guardar / Descartar / Cancelar. Descartar cierra y la sesion se borra (con las reglas de arriba); si Guardar falla no se cierra.

## `SessionState` en el contrato

`StudioSnapshot::session` (aditivo, con `#[serde(default)]`: un snapshot anterior abre sin el): `active` (hay sesion), `location` (el NOMBRE de la carpeta, nunca una ruta absoluta), `dirty` (cambios que ninguna version guardada tiene), `version` (ultima version guardada, 0 = ninguna), `recovery` (la sesion de una caida que se ofrece) y `rejected` (por que no hay sesion).

## Guardar

`CustomAction("file.save")` (Ctrl+S; el menu se habilita con `supports_custom_action`) deja una **version completa o ninguna**:

1. escribe la version entera (`scene.json` y un `anim/<instancia>.anim.json` por instancia, cada archivo con `fsync`) en `versiones/.nueva-vNNNN/`, una carpeta que todavia no es de nadie;
2. la publica de golpe con un `rename` a `versiones/vNNNN/` (el punto de no retorno: antes no existe la version, despues existe completa);
3. actualiza `scene.json` y los `anim/` de la sesion (lo ultimo guardado; cada archivo a un temporal y `rename`) y reinicia el diario.

Un corte o un `panic` en cualquier punto no toca las versiones anteriores ni deja una `vNNNN` a medias; lo que quede en `.nueva-*` no cuenta como version y se limpia en el siguiente intento. Si el corte cae despues del `rename`, el diario sigue entero (no se reinicio) y un nuevo Guardar crea la version siguiente. `NNNN` se calcula mirando el disco. Sin cambios por guardar responde `Unchanged`. **Nunca escribe el `.xstage`.**

Las pruebas inyectan un `panic` en cada una de las escrituras de un Guardar (`Sesion::inyectar_panico_en`) y comparan la huella de la version anterior antes y despues.
