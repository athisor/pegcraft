# `render-escenas`: de `.xstage` a PNG y MP4

## Antes de la primera vez

Hace falta el rasterizador compilado (una vez, y de nuevo si cambia `crates\`), y `ffmpeg` y `ffprobe` en el PATH (o `PEGCRAFT_FFMPEG` / `PEGCRAFT_FFPROBE`).

```powershell
cargo build --release --manifest-path crates\pegcraft-render\Cargo.toml
```

## Uso (PowerShell, desde la raíz del repositorio)

```powershell
python -m pegcraft render-escenas ejemplos\escena_minima\escena.xstage --salida renders
python -m pegcraft render-escenas "<carpeta>\a\a.xstage" "<carpeta>\b\b.xstage" --salida <salida>
python -m pegcraft render-escenas --lista <lista.txt> --salida <salida>
```

La lista es un texto con una `.xstage` por línea (`#` = comentario; una ruta relativa se toma desde la carpeta de la lista).
La primera línea dibuja la escena sintética del repositorio y deja `renders\escena\escena.mp4` y `renders\escena\png\`.

## Qué deja

```
<salida>\<escena>\<escena>.mp4     H.264 a los fps de la escena
<salida>\<escena>\png\f0001.png    un PNG por fotograma
<salida>\<escena>\resumen.json     fotogramas, fps, tiempos y número de avisos
<salida>\resumen-<fecha>.json      la cola entera: cuáles salieron y cuáles fallaron
```

Código de salida: `0` todo bien; `1` alguna escena falló (las demás se hacen igual); `2` no se pudo empezar (no se escribe nada); `130` interrumpido.

- No escribe en la carpeta de la escena, y la salida no puede estar dentro de ella.
- No pisa nada: si `<salida>\<escena>` ya existe, esa escena se informa como fallo. Dos escenas con el mismo nombre van a salidas distintas.
- Mientras trabaja, la carpeta se llama `<escena>.parcial`; solo toma su nombre si los PNG están completos y el MP4 tiene los fotogramas y la duración que corresponden.
  La que falla queda en `<escena>.fallo` con `error.txt`, y se puede volver a pedir sin borrar nada.

## Opciones

| opción | para qué |
|---|---|
| `--conservar-ir` | deja el `scene_ir` intermedio en `<salida>\<escena>\ir` (por omisión se borra) |
| `--procesos N` | procesos de horneado (por omisión, según la máquina) |
| `--trabajadores N` | fotogramas dibujados a la vez; bajarlo si falta memoria |
| `--imagenes incrustadas` | IR con las imágenes dentro (mucho más disco; los PNG son los mismos) |

## Límites

- **Sin audio.** El MP4 es mudo.
- Siempre la escena entera (del fotograma 1 al último), al tamaño de la escena, con el fondo gris de omisión.
- Los avisos del horneador (cosas de la escena que pueden no verse como en Harmony) se cuentan, pero no se listan aquí:
  `python -m pegcraft ver <escena.xstage> <fotograma> -o prueba.png` imprime los primeros, y `python -m pegcraft analizar` los clasifica.
