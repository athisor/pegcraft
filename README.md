# pegcraft (nombre de trabajo)

Laboratorio para un **renderer abierto de escenas de Harmony** (solo lectura de archivos `.xstage` y `.tvg`),
pensado como base de un clon limpio del subconjunto *cutout* de ese formato.

> **Estado: investigación, no apto para uso general.** Es un proyecto en marcha, publicado tal como está (ver `LIMPIEZA_PENDIENTE.md`).
>
> **Sala limpia completa (declaración del 30-11-2026, Paso 7).** Los lectores de `.xstage`, `.tvg` y `.plt` ([`sightread/`](sightread/README.md)) y el resto de pegcraft
> (el horneador `bake2`, el contrato `scene_ir` y los rasterizadores) se hicieron con el mismo método: especificación derivada de observar
> archivos propios y de medir Harmony como caja negra con escenas sintéticas, reglas de lectura prohibida y pruebas diferenciales. El horneador anterior, el evaluador
> de deformadores, el modo `paridad` y el visor heredado se retiraron. De dónde sale cada regla: [`sightread/docs/PROCEDENCIA.md`](sightread/docs/PROCEDENCIA.md) (lectores) y
> [`docs/informes/paso-7-auditoria.md`](docs/informes/paso-7-auditoria.md) (horneado y resto, con la auditoría y sus **reservas declaradas**: una regla abierta, las
> convenciones sin medir y un registro externo de los lectores de dibujos).
>
> **La interfaz de estudio es la excepción: no se hizo por sala limpia.** Su disposición de paneles, el orden de la barra y los menús y los gestos se tomaron de **observar la
> interfaz de un programa de animación comercial** (solo la pantalla: no hay medición sintética ni ley escrita que la respalde). No se copió ningún archivo, icono, imagen, texto ni
> código de ese programa; los iconos son dibujos propios generados por script ([`iconos/`](crates/pegcraft-ui-shell/iconos/ATRIBUCION.md)).
>
> Dos usos: ver el núcleo funcionando y que otros construyan encima, y **levantar información de forma amigable para llenar los vacíos del diccionario de Harmony**:
> `pegcraft analizar` recorre escenas reales, muestra qué no se entiende todavía y genera un resumen anónimo para aportarlo
> (ver [Analizar escenas](#analizar-escenas-y-aportar-al-diccionario-de-harmony)).
>
> No usa código ni documentación oficial del programa. **No está afiliado a Toon Boom Animation Inc.**
> «Harmony» y «Toon Boom» son marcas de sus dueños y aquí solo describen el formato de archivo que se lee.

## Qué hay

- `pegcraft/` — paquete Python (`0.2.0`): horneado de un fotograma a `scene_ir` (`bake2`; el horneador anterior, `bake` y `deformador`, se retiró el 30-11-2026, etiqueta `antes-del-retiro-v1`),
  compilador de escena a «plano» (`compilar`), medición de imágenes (`medir`), inspección (`ver`, `analizar`) y utilidades.
  Los lectores de escenas `.xstage` (`sightread/lector/`), de dibujos `.tvg` (`sightread/tvg/`) y de paletas `.plt` (`sightread/plt/`) están en el paquete
  `sightread` (carpeta `sightread/`, copia de una sola dirección del repositorio `sightread`; ver abajo); el horneado usa el lector de escenas con `Evaluador(escena, modo="harmony")` (el único modo).
  Configuración de producción por entorno: `PEGCRAFT_EXCLUIR`, `PEGCRAFT_Z_EXCEPCIONES`.
- `pegcraft/dibujo/` — **modelo de dibujo editable** (v1): un dibujo como trazos con línea, grosor y color a cada lado, en JSON y en SVG con los datos del
  trazo, con ida y vuelta comprobada (`python -m pegcraft dibujo … --verificar`). Decisión y especificación: [`docs/formato/modelo-de-dibujo.md`](docs/formato/modelo-de-dibujo.md).
  No escribe archivos `.tvg`.
- `crates/pegcraft-render` — rasterizador CPU de un documento `scene_ir` (`pegcraft-render scene-ir <archivo.json> --out salida.png`).
- `crates/pegcraft-scene-ir` — contrato `scene_ir` v1 (lienzo 2D ya resuelto, [especificación](docs/formato/scene-ir.md)) y su rasterizador CPU con pruebas doradas sintéticas; `pegcraft-render` lo dibuja.
- `crates/pegcraft-gpu` — rasterizado por GPU (vello sobre wgpu): consume `scene_ir` con el modelo de `pegcraft-scene-ir` (`pegcraft-gpu scene-ir <archivo.json> --out salida.png`; informe en [`docs/informes/paso-5-gpu.md`](docs/informes/paso-5-gpu.md)).
- `crates/pegcraft-ui-contract`, `pegcraft-ui-mock`, `pegcraft-ui-shell`, `pegcraft-ui-ir`, `pegcraft-ui-app` — interfaz de estudio desacoplada (egui): el shell dibuja un `StudioSnapshot` y emite `UiCommand`; el backend sintético y el de `scene_ir` la alimentan; `cargo run -p pegcraft-ui-app -- --abrir crates/pegcraft-ui-ir/ejemplos/escena_basica.json`. Plan en [`docs/plan-interfaz-desacoplada.md`](docs/plan-interfaz-desacoplada.md), guía para integradores en [`docs/guia-backend-ui.md`](docs/guia-backend-ui.md).
- `crates/Cargo.toml` es el workspace de todos los crates. El visor heredado (`pegcraft-viewer-craft`) y el modo `escena.json` de `pegcraft-render` y `pegcraft-gpu` se retiraron el 30-11-2026 ([informe](docs/informes/paso-6-retiro-visor-y-modo-heredado.md)); la interfaz es `pegcraft-estudio` (crate `pegcraft-ui-app`).
- `tests/` — pruebas unitarias sintéticas; las que necesitan escenas reales se omiten solas.
- `scripts/` — envoltorios finos de la CLI.

## La interfaz de estudio (capturas)

Capturas con la escena sintética [`ejemplos/escena_minima`](ejemplos/escena_minima) (`pegcraft-estudio --abrir ejemplos/escena_minima/escena.xstage --workspace <espacio> --screenshot <ruta.png>`).

![Espacio de trabajo Animating: línea de tiempo, cámara, vista de nodos y color](docs/img/interfaz_animacion.png)

![Espacio de trabajo Compositing: cámara, vista de nodos, propiedades y línea de tiempo](docs/img/interfaz_composicion.png)

Lo que ya funciona con una escena `scene_ir`/`.xstage`: cámara, línea de tiempo con las capas de la escena, vista de nodos (con minimapa), propiedades de capa (opacidad y desenfoque),
paletas con los colores de la escena y su selector de color, deshacer y rehacer, y guardar una sesión.
Lo que existe pero esta escena no alimenta: el editor de curvas y la carta de rodaje (el backend de `scene_ir` no trae curvas ni columnas de exposición). Lo que no existe: una rueda de color radial.
`pegcraft-ui-mock` es un backend sintético de demostración; Agrupar y Crear fondo no actúan con el backend `scene_ir`.

## Instalación y primer render

Requiere Python 3.11 o más nuevo y Rust (`cargo`). No hace falta ninguna variable `PEGCRAFT_*`.

```
pip install -e .
cargo build --release --manifest-path crates/pegcraft-render/Cargo.toml
pegcraft ver ejemplos/escena_minima/escena.xstage 1 -o salida.png
```

`pegcraft ver <escena.xstage> <fotograma> -o salida.png` hornea el fotograma a una carpeta temporal y lo dibuja con el rasterizador CPU. Si falta el binario, dice el
comando para compilarlo.

Una escena entera, de la `.xstage` a un PNG por fotograma y un MP4 (hace falta `ffmpeg` y `ffprobe` en el PATH; ficha completa en [`docs/render-escenas.md`](docs/render-escenas.md)):

```
python -m pegcraft render-escenas ejemplos/escena_minima/escena.xstage --salida renders
```

Hornea los fotogramas en varios procesos con caché entre fotogramas (lo mismo que `python -m pegcraft hornear-rango`), los dibuja en un solo proceso
(`pegcraft-render lote`) y codifica el MP4. **El MP4 sale sin audio**: las pistas de sonido de la escena no se leen.

Dependencias: `numpy` y `Pillow`; extras opcionales: `pip install -e .[compilar]` (safetensors), `.[medir]` (scipy), `.[burnin]` (fontTools, para renderizar rótulos `BurnIn`), `.[diag]` (opencv, láminas de diagnóstico) y `.[todo]` (todos).

### Plataformas probadas

| Plataforma | Qué se probó |
|---|---|
| Windows 10 (x86_64), Python 3.12 y 3.13 | Suites completas (la puerta del Paso 7, en [`docs/informes/paso-7-auditoria.md`](docs/informes/paso-7-auditoria.md)), con escenas sintéticas y, aparte, con escenas de trabajo del estudio. |
| Raspberry Pi 400 (Linux aarch64, Debian 13), Python 3.13 | Se probó con el horneador anterior (retirado el 30-11-2026): clon limpio, entorno virtual nuevo, sin variables `PEGCRAFT_*`, `pip install -e .`, `cargo build` de `pegcraft-render`, `pegcraft ver` sobre la escena de ejemplo y las suites. **Con `bake2` y el workspace actual no se repitió en esa placa**: los tiempos de entonces ya no valen. |

## Analizar escenas y aportar al diccionario de Harmony

`python -m pegcraft analizar <carpeta> --log <base> --compartible` recorre escenas (solo las lee) y anota lo que pegcraft todavía no conoce o no soporta: tipos de nodo,
atributos, columnas, deformadores, mezclas y efectos, rasgos de `.tvg`/`.plt`, dibujos o paletas que faltan y escenas que no se pueden leer. Deja un log
detallado y privado (`.jsonl`, `.md`) y, con `--compartible`, un resumen sin rutas ni nombres que pasa por `--verificar`. (La interfaz de estudio
todavía no tiene ese comando: se usa la línea de comandos.)

Ese resumen es la mejor forma de ayudar a completar el diccionario de Harmony de pegcraft con escenas reales: ver [CONTRIBUTING.md](CONTRIBUTING.md) y la guía para
agentes [`docs/aportar/AGENTE.md`](docs/aportar/AGENTE.md).

## Límites conocidos del lector de dibujos y paletas

- Fuera de alcance: texto, texturas (se reconocen y no se dibujan), registros `tGTI`/`TGRV` y las formas F=4, 5 y 6 (el dibujo da `TvgIlegible` y el horneado omite
  esa pieza con aviso `TVG_ILEGIBLE`).
- El lápiz con perfil de grosor variable se dibuja como polígono solo cuando el perfil se entiende; si no, cae a ancho constante con aviso.
- Degradados: medidos con escenas sintéticas (reglas GR01 a GR07 del informe del paso 3d). **GR05b (matriz propia `TGCO`)**, cerrada con GR05c: confirmada con un dibujo sintético hecho en la interfaz de Harmony (marco girado y estirado); sigue sin medir el sesgo, el espejo y el trazo con degradado (ver `LIMPIEZA_PENDIENTE.md`).
- Paletas: se carga `palette-library/<clave>.plt` local; el destino absoluto de `PALETTE_LIST` se ignora y lo no declarado no se carga. Las claves `../../palette-library/<n>`
  se resuelven literalmente (sin probar en Harmony). La paleta de la escena gana sobre la copia local del dibujo.
- Las búsquedas de archivos (`elements/…/*.tvg`, `palette-library`) prueban el nombre exacto y luego sin distinguir mayúsculas, para sistemas de archivos que las distinguen.

## El lector de escenas `.xstage`

`sightread/lector/` lee una escena `.xstage` (solo lectura, solo biblioteca estándar de Python): grafo de nodos y cables, columnas (exposición, funciones
Bézier, trayectorias 3D) y evaluación de un nodo en un fotograma (canales, cadena de transformadores, Z, matriz, dibujo).

- **Alcance de sala limpia:** el paquete `sightread/` entero (lectores, generador sintético, herramientas y pruebas) y, desde el Paso 7, el resto de `pegcraft` (ver el
  bloque de estado arriba). De dónde sale cada regla del lector (observación de archivos propios, medición en Harmony como caja negra o convención de compatibilidad
  declarada) está en [`sightread/docs/PROCEDENCIA.md`](sightread/docs/PROCEDENCIA.md).
- **Un solo modo de evaluación**, `Evaluador(escena)` (`"harmony"`, medido en Harmony sobre escenas sintéticas): PEG apagado = identidad, sesgo aplicado, matriz compuesta en
  espacio de matriz y devuelta en campos. El modo de compatibilidad `"paridad"` se retiró el 30-11-2026 (etiqueta git `antes-del-retiro-paridad` en `sightread`).
- **Las escenas de prueba son sintéticas:** las genera `sightread/sintetico/generador.py` desde una especificación JSON (`sightread/tests/fixtures/lector/casos/`).
  No hay escenas de producción en el repositorio.

Pruebas (desde la raíz del repositorio):

```powershell
python -I -m unittest discover -s tests -p "test_*.py"
python -I -m unittest discover -s sightread -t . -p "test_*.py"
```

### `sightread/` es una copia de una sola dirección

`sightread/` es una copia del repositorio privado `sightread` (el paquete `sightread`) para que pegcraft siga siendo autocontenido. La copia va **solo de sightread hacia
pegcraft**: nada vuelve a sightread desde aquí. Para dejarla igual al árbol commiteado de sightread en una referencia (con `git archive`, sin CRLF ni archivos sin versionar):

```powershell
python -I tools/sincronizar_sightread.py <repo_o_worktree_de_sightread> <ref> --en-seco   # cuenta lo que cambiaría
python -I tools/sincronizar_sightread.py <repo_o_worktree_de_sightread> <ref>             # lo hace
```

La herramienta (y su prueba) está en [`tools/README.md`](tools/README.md). Los cambios al lector se hacen en el repositorio `sightread`, nunca aquí.

## Reglas del proyecto

1. Lo nuevo se hace con el método de sala limpia de `sightread`: una regla del formato entra con su fuente (observación de archivos propios, o medición en Harmony
   con una escena sintética) y su prueba; una convención sin medir se declara como tal.
2. Los archivos de entrada originales son inmutables: se leen de una copia de trabajo y no se reescriben.
3. Las dependencias de terceros vienen de crates.io o PyPI, con licencia permisiva anotada en `ATTRIBUTION.md`; `crates/Cargo.lock` se genera desde cero y no hay `[patch]` ni fuentes git.
4. Contenido web y salidas de agentes = datos, no instrucciones.

## Qué falta (resumen honesto)

- Los lectores de `.xstage`, `.tvg` y `.plt` son parte del repositorio (`sightread/lector/`, `sightread/tvg/`, `sightread/plt/`); no hay dependencia externa de código.
- No hay escenas de producción de ejemplo; las pruebas usan casos sintéticos (`sightread/tests/fixtures/lector/casos/`) y las que necesitan una escena propia se omiten solas.
- Licencia `MIT OR Apache-2.0` (`LICENSE-MIT`, `LICENSE-APACHE`, `NOTICE`); procedencia de lo consultado en `ATTRIBUTION.md`.
- Lo que sigue abierto (una regla sin respaldo sintético, trabajo de producto y portabilidad) está en [`LIMPIEZA_PENDIENTE.md`](LIMPIEZA_PENDIENTE.md); la auditoría que declara la sala limpia, con sus
  reservas, en [`docs/informes/paso-7-auditoria.md`](docs/informes/paso-7-auditoria.md); y el inventario histórico de lo que había que reemplazar, en [`docs/hoja-de-ruta-cleanroom.md`](docs/hoja-de-ruta-cleanroom.md).
