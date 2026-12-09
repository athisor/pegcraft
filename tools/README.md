# Herramientas del repositorio (`tools/`)

Cada una tiene su prueba junto a ella y se corre con `python -I` (sin cargar nada del directorio actual).

| Herramienta | Para qué | Prueba |
|---|---|---|
| [`mutar.py`](mutar.py) | Aplica mutaciones por reemplazo de texto, corre una prueba por cada una y restaura el archivo verificando su sha256 | `test_mutar.py` |
| [`sincronizar_sightread.py`](sincronizar_sightread.py) | Deja `sightread/` igual al árbol commiteado de sightread en una referencia (copia de una sola dirección) | `test_sincronizar_sightread.py` |
| [`publicar/`](publicar/) | Lleva a un repositorio limpio solo lo commiteado y permitido, tras un escáner anti-fuga | `publicar/test_publicar.py` |
| [`empaquetar/`](empaquetar/) | Empaqueta la interfaz de estudio (`pegcraft-estudio`) con su Python | (ver `tests/test_retiro_crates.py`) |

Pruebas de las dos primeras: `python -I -m unittest discover -s tools -p "test_*.py"`. `sincronizar_sightread.py` solo tiene sentido en el repositorio de desarrollo (el público trae `sightread/` ya copiado).

## `mutar.py`: una prueba que no cae al romper el código no protege nada

```powershell
python -I tools/mutar.py spec.json --salida resultado.json --raiz <carpeta_base>
```

`spec.json` es una lista; cada elemento:

```json
{
  "id": "M1 signo del giro",
  "archivo": "pegcraft/bake2/afin.py",
  "viejo": "-angulo",
  "nuevo": "angulo",
  "cmd": ["python", "-I", "-m", "unittest", "discover", "-s", "tests", "-p", "test_bake2.py"],
  "cwd": "."
}
```

- `archivo`: ruta absoluta, o relativa a `--raiz` (por omisión, la carpeta actual). `cwd` es opcional (por omisión, `--raiz`).
- `viejo` / `nuevo`: se reemplaza la **primera** aparición. Si el archivo usa CRLF, los saltos de línea del patrón se adaptan solos. Si `viejo` aparece varias veces, la fila trae `veces`.
- `cmd`: la prueba, como lista. La mutación **tiene que** dar un código distinto de cero.

Estados: `ROJO` (la prueba cayó: el candado funciona), `SOBREVIVIO` (la prueba pasó: no protege esa línea), `NO APLICA` (`viejo` no está en el archivo) y `ERROR` (el comando no pudo correr o pasó de `--tiempo`, 900 s por omisión).
El archivo se restaura siempre, aunque la prueba reviente, y cada fila trae `restaurado` (el sha256 coincide con el de antes). Código de salida: `0` solo si todas dieron `ROJO` y todas quedaron restauradas.

## `sincronizar_sightread.py`

```powershell
python -I tools/sincronizar_sightread.py <repo_o_worktree_de_sightread> <ref> [--destino <raiz_de_pegcraft>] [--en-seco]
```

La ruta del repositorio de sightread es siempre un argumento. Usa `git archive` (los blobs de `<ref>`, con `core.autocrlf=false`): no copia cambios sin commitear ni archivos sin versionar. Escribe lo que cambió, borra lo que ya no existe en el origen y quita las carpetas que quedan vacías;
rechaza una ruta del origen que salga de `sightread/`. `--en-seco` solo cuenta. Nada vuelve a sightread desde pegcraft.
