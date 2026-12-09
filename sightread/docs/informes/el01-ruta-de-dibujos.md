# EL01: ruta del `.tvg` de un dibujo

Fecha: 2026-11-30. Rama `el01`. Entrada: el hallazgo EL01 de la sala de medición (observado en `scene.elementTable`; no medido en Harmony).

## 1. Qué cambió

| Qué | Dónde |
|---|---|
| `ruta_relativa` = `elements/<elementFolder>/<elementName>-<dibujo>.tvg`; antes `elements/<carpeta>/<carpeta>-<dibujo>.tvg` | `lector/dibujos.py` (`_ruta_tvg`) |
| Respaldo: si el archivo nuevo no existe junto a la escena y la ruta antigua sí, se usa la antigua y `DibujoRef.aviso` lo dice (campo nuevo, vacío por omisión) | `lector/dibujos.py` |
| El esperado de los fixtures calcula la ruta con carpeta y nombre | `sintetico/esperado.py` |
| Fixture `c33_elemento_carpeta_distinta` (`Drawing` en `Drawing.2`) generado con el generador, que ya soportaba carpeta distinta del nombre | `tests/fixtures/lector/casos/` |
| Pruebas | `tests/lector/test_el01.py` (4) |
| Regla EL01 (fuente `Obs`) y nota en R11 | `docs/PROCEDENCIA.md` |

## 2. Decisiones

- **El respaldo mira el disco, el principal no.** Sin archivos (los fixtures no llevan `.tvg`) la respuesta es la ruta nueva. Solo cambia a la antigua si esa existe y la nueva no: es el único caso en que el comportamiento anterior seguía acertando.
- **Misma ruta cuando carpeta y nombre coinciden.** No hay consulta a disco ni aviso: los casos que ya funcionaban no cambian.
- **Búsqueda sin distinguir mayúsculas** con `rutas.buscar`, como `tools/diag.py` (que ya usaba carpeta + nombre).
- El aviso va en `DibujoRef`, no en los avisos de la fila del evaluador: la fila no conoce el disco.

## 3. Límite

EL01 es `Obs`: falta confirmarlo en Harmony con una escena sintética (elemento con carpeta distinta del nombre, un dibujo creado por Harmony, y ver dónde escribe el `.tvg`). Hasta entonces el respaldo conserva el comportamiento anterior cuando es el único archivo que existe.
