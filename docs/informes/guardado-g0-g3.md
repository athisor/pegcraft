# Guardado del estudio: G0 a G3

Sesion en disco con diario, ediciones que sobreviven al cambio de fotograma y «Guardar» como version de la sesion. Las decisiones del dueño (02-12-2026) mandan sobre la propuesta del estudio de diseño; el formato esta en [`docs/formato/sesion.md`](../formato/sesion.md). Todo lo medido es sobre la escena sintetica de `ejemplos/escena_minima/` (24 fotogramas) y su variante (`generar.py --variante`).

## G0: identidad de pieza entre fotogramas

Medicion (`pegcraft hornear-rango ... --procedencia` sobre los 24 fotogramas; se compara la secuencia `(ruta posicional, id, piece.key)` de cada fotograma):

Escena de ejemplo (estructura fija):

```text
cuadros: 24 nodos en f1: 14
pos: secuencias distintas entre cuadros = 1; ...
key: secuencias distintas entre cuadros = 1; nulos en f1 = 10; valores unicos en f1 = 4/14
```

Variante (el Circulo sin dibujo en los cuadros 9-16; el Cuadrado cambia de dibujo en el 13):

```text
cuadros: 24 nodos en f1: 14
pos: secuencias distintas entre cuadros = 2; nulos en f1 = 0; valores unicos en f1 = 14/14
id: secuencias distintas entre cuadros = 2; nulos en f1 = 9; valores unicos en f1 = 5/14
key: secuencias distintas entre cuadros = 2; nulos en f1 = 10; valores unicos en f1 = 4/14
Top/Circulo@0: cuadros=16 rutas_posicionales_distintas=1 (['0.1'])
Top/Cuadrado@0: cuadros=24 rutas_posicionales_distintas=2 (['0.1', '0.2'])
Top/Fondo@0: cuadros=24 rutas_posicionales_distintas=1 (['0.0'])
Top/Triangulo@0: cuadros=24 rutas_posicionales_distintas=2 (['0.2', '0.3'])
formas sin clave propia en f1 (se identifican por pieza + indice): 9
```

Conclusiones:

- La `piece.key` (scene_ir 1.3) **es estable**: la misma pieza lleva la misma clave en todos los fotogramas donde esta.
- La **ruta posicional no lo es**: 2 de las 4 piezas (el Cuadrado y el Triangulo) cambian de ruta cuando otra pieza deja una celda vacia. Era la causa de que el horneado «descartara las ediciones sin guardar» al cambiar de fotograma.
- Solo las piezas (4 de 14 nodos de f1) traen clave; las 9 formas de dentro no. Se identifican con la clave de su pieza, el dibujo expuesto (`piece.extra.dibujo`) y su indice: `Top/Cuadrado@0|elements/Cuadrado/Cuadrado-2.tvg/1`.
- No hizo falta tocar el horneador de Python: bastaba pedir `--procedencia` (el backend lo hace ahora siempre).
- Candado: `g0_la_clave_de_pieza_es_estable_entre_fotogramas_y_la_ruta_posicional_no` (hornea los fotogramas 1, 9, 12, 13, 17 y 24 y lo comprueba).

## G1: sesion en disco

- `SceneIrBackend::abrir_xstage_en_sesion` crea `<escena>.sesion-NNNN/` en la carpeta que contiene la carpeta de la escena (nombre unico: `create_dir` sin `_all`, dos aperturas = `-0001` y `-0002`). El `.xstage` no se abre para escribir (la prueba compara sus bytes antes y despues).
- **Salvaguarda**: una ruta bajo `PEGCRAFT_RUTAS_PROTEGIDAS` (o `OpcionesSesion::protegidas`) devuelve `ErrorSesion::Protegida` sin crear nada y pide otra ubicacion (`--sesiones <carpeta>` / `PEGCRAFT_SESIONES`). **Las rutas de produccion no estan en el codigo**: quien lance el estudio debe declararlas en esa variable de entorno.
- **Diario** `.journal/actual.jsonl`: una linea por paso confirmado, escrita por un hilo con `fsync`; los borradores no se escriben. **Caida**: `simular_caida` deja la sesion en disco; con una linea final cortada, `huerfanas` la encuentra, `recuperar` reproduce el diario y avisa de la linea descartada.
- **Cerrar sin guardar** borra la sesion; con una version guardada se conserva lo guardado y se borra el diario.
- Deshacer: solo en memoria (la pila guarda el estado anterior de la edicion de la sesion).

## G2: las ediciones viven en la sesion

`Edicion` (por ruta posicional, la que ve el fotograma) se **deriva** de `Estable` (por identidad, la de la sesion) en cada `reconstruir`, y lo que se hace con ella vuelve a `Estable` (`absorber`). Cambiar de fotograma ya no descarta nada ni vacia la pila; la seleccion y el grupo abierto tambien siguen a su pieza por identidad.

| Edicion | Alcance (medido en las pruebas) |
|---|---|
| Transformar con `Animar` (`animate_current`/`animate_range`) | llave en el fotograma actual; llaves en f1 (+40) y f5 (+140): f3 = +90 (interpolado), f10 = +140 (la ultima) |
| Transformar sin `Animar` | toda la capa: +40 px en el fotograma 20 tras moverla en el 1 |
| Opacidad, visibilidad, desenfoque, cables, borrar, nodos creados | toda la capa (la opacidad editada en f1 sigue a la pieza aunque en f9 cambie de ruta) |
| Cualquier edicion de una forma suelta | todos los fotogramas donde se expone el mismo dibujo: borrada en f1, sigue borrada en f2 y f12 y no se toca en f13 (otro dibujo) |

**Rechazado o no expresable hoy** (sin cambios, siguen con su motivo): animar opacidad/desenfoque/visibilidad con llaves (con `Animar` activo valen para toda la capa), cambiar el dibujo de una celda (`SetDrawingSubstitution`), llaves de curva (`InsertKeyframe`, `UpdateCurveHandle`). La interpolacion entre llaves de transformacion es lineal componente a componente de la matriz (exacta para desplazamientos; aproximada para giros grandes).

## G3: Guardar

`CustomAction("file.save")` escribe a `scene.json` y a los `anim/` que cambiaron (temporal + `rename`), deja una copia en `versiones/vNNNN/` y reinicia el diario; sin cambios responde `Unchanged`. `supports_custom_action("file.save")` es verdadero solo con sesion, asi que el menu y Ctrl+S del shell se habilitan solos (y quedan atenuados en `abrir_xstage` sin sesion). Se comprueba que solo se reescribe el archivo de la instancia editada y que el `.xstage` no cambia.

## Pruebas y mutaciones

Pruebas nuevas: `crates/pegcraft-ui-ir/tests/guardado.rs` (15). Nota de metodo: se escribio el codigo y las pruebas juntos y despues se midio cada criterio con una mutacion en rojo (no hubo una corrida roja previa a escribir el codigo).

| Criterio | Mutacion | Resultado |
|---|---|---|
| Identidad por `piece.key` | identidad = ruta posicional | `g2_una_edicion_de_pieza...`: «la edicion siguio a la pieza» (FAILED) |
| Forma por dibujo | la forma suelta sin el dibujo en su identidad | `g2_un_cambio_de_forma...`: huella del fotograma 13 distinta (FAILED) |
| Cerrar sin guardar borra | `descartar` no borra | `g1_cerrar_sin_guardar_borra_la_sesion` (FAILED) |
| Salvaguarda | la proteccion nunca coincide | `g1_una_escena_en_ubicacion_protegida...`: «abrio una sesion en una ubicacion protegida» (FAILED) |
| Diario | `registrar` no escribe | `g1_el_diario_se_escribe...`: 0 lineas en vez de 1 (FAILED) |
| Edicion sobrevive al fotograma | el fotograma nuevo arranca con la edicion vacia | `g2_una_edicion_de_pieza...` (FAILED) |
| Llaves con `Animar` | `Animar` nunca activo | `g2_con_animar...`: la llave no se aplica (FAILED) |
| Guardar escribe lo sucio | no se escribe ningun `anim/` | `g3_guardar_escribe...`: «Cuadrado y Triangulo: []» (FAILED) |

Las mutaciones se revirtieron (se comprobo que no queda ningun `&& false` ni `|| true` en `src/`).

## Gate

```text
crates> cargo test --workspace --offline --no-fail-fast      50 resultados "ok", 0 FAILED, 0 panicked
        (pegcraft-ui-ir: guardado 15 passed; abrir/tiempo/xstage/rendimiento sin cambios)
crates> cargo build --release --offline                      Finished `release` profile [optimized]
python -m unittest discover -s tests                         Ran 755 tests in 345.461s  OK
python -I -m unittest discover -s sightread/tests -t .       Ran 409 tests in 12.070s  OK (skipped=1)
python -m unittest discover -s tools/publicar                (ok; "escaner limpio")
```

La primera corrida del gate fallo en `pegcraft-ui-app/tests/abrir_xstage.rs` (`abrir_un_xstage_que_no_existe_falla_con_el_motivo`): la sesion se intentaba abrir antes de comprobar que el `.xstage` existe y el mensaje cambiaba. Se comprueba la existencia primero (mismo mensaje de antes) y la segunda corrida quedo en verde.

## Limitaciones y pendientes

- La pila de deshacer guarda el estado anterior COMPLETO de la edicion de la sesion en cada paso (como antes guardaba la `Edicion` entera): crece con el numero de ediciones. El deshacer diferencial con tope por memoria del diseno (G1 original) no se hizo.
- El contrato (`pegcraft-ui-contract`) no cambio: no hay `SessionState` ni marca de «sin guardar» en el snapshot, ni dialogo de cierre o de recuperacion en el shell (G4-G7 del diseno). `sin_guardar()` y `huerfanas()` son API del backend para que el shell las use; hoy el estudio recupera solo la ultima sesion huerfana sin preguntar.
- `proceso_vivo` en Windows usa `tasklist`; un pid reutilizado por otro programa haria creer viva una sesion caida (queda sin ofrecer).
- La huella del `.xstage` es FNV-1a64 (el taller no tiene otra dependencia de hash); sirve para saber si cambio, no es criptografica. Al recuperar no se compara aun con el `.xstage` actual.
- Exportar a `.xstage` sigue fuera de alcance (decision 3).
