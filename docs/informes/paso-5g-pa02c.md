# Informe del Paso 5g: PA02c, un READ apagado no presta su cadena

Fecha: 30-11-2026. Rama: `lector-pa02c` (base `lector`, commit `0e605ae`). Sala B. Solo se leyeron el plan (§3), la entrega de Sala A (`LEEME`, `regla_PA02c`, `casos_PA02c.json`) y este repositorio. No se abrió `pegcraft/bake/`, `pegcraft/deformador/` ni nada fuera de la entrega, y no se tocó `sightread/`. Fuente de la regla: **Harmony 24.0.2 `-batch`, escenas sintéticas** (un rectángulo de 463 x 347 px; PEG y nodos creados por scripting; los apagados con `node.setEnable`). Las pruebas usan topologías y parámetros inventados.

## Qué cambia

| Pieza | Cambio |
|---|---|
| `pegcraft/bake2/hornear.py` | `_entrada_elegida` elige entre las entradas VIVAS de un composite (nuevo `_viva`); sin ninguna viva devuelve `None` y la cadena heredada es la identidad |
| `pegcraft/bake2/apilado.py` | solo el docstring (el apilador no cambió en este paso; el paso 5i, V02b, enmienda lo que dice de los grupos apagados) |
| `tests/test_bake2_5g.py`, `tests/datos/pa02c/casos_PA02c.json` | 14 pruebas nuevas; los 21 casos y las 126 filas de la entrega |

La ley de PA02 y la regla de PA02b no cambian. PA02c solo dice **qué entradas de un composite cuentan**.

## La regla, como quedó

```
_viva(origen conectado a una entrada de un composite):
    READ        -> no esta apagado el PROPIO READ (aqui el apagado de su grupo no lo apaga; que un grupo apagado deje pasar o no su contenido lo decide V02b)
    COMPOSITE   -> tiene alguna entrada viva (recursion natural); apagado o sin vivas: aviso
    otro nodo   -> vivo; si esta apagado (un PEG, por ejemplo): aviso
_entrada_elegida(COMPOSITE c): OUTPUT_Z (LEFTMOST, RIGHTMOST, PORTNUMBER, FRONTMOST, BACKMOST) sobre las entradas vivas; ninguna viva -> identidad
```

Sin cambio de código, porque ya era así y la entrega lo confirma (cada punto tiene su prueba):

- **READ → READ directo:** el READ de arriba apagado no corta la herencia (`_cadena_de_salida` nunca mira el apagado de un READ que alimenta a otro).
- **Un PEG apagado es neutro** y no corta a sus padres (`pi_off`, `c_pa_off`): lo resuelve el evaluador de `sightread` (`Z sin los PEG apagados`, A8-02).
- **Un composite o un grupo apagado en el camino no cambia la cadena heredada** (`c_c1off`, `g_g1off`; en `g_g1off` el grupo es una cadena pura y, apagado, es transparente: V02b); el composite que va al Apply apagado deja el Apply sin imagen (`c_c2off`, ya lo hacía el apilador).

## Lo declarado sin medir va con aviso `PA02c`, con el valor natural

| Límite de la entrega (§7) | Qué hace el código | Prueba |
|---|---|---|
| composite apagado o sin entradas vivas como entrada de otro composite | recursión natural (sin vivas no ofrece nada; apagado ofrece las suyas) + aviso | `test_un_composite_apagado_o_sin_entradas_vivas...` |
| PEG (u otro nodo) apagado conectado directo a una entrada | se trata como vivo + aviso | `test_un_peg_apagado_conectado_directo...` |
| `PORTNUMBER` con más de dos puertos y el elegido apagado | se toma la viva de mayor número + aviso (con dos puertos no hay aviso: elige la otra, medido) | `test_portnumber_con_mas_de_dos_puertos...` |
| `FRONTMOST` / `BACKMOST` con un READ apagado de por medio | se elige entre las vivas + aviso | `test_frontmost_y_backmost_con_un_read_apagado_avisan` |

## Enmendado por el paso 5i (V02b): `g_g1off` y `g_g2off`

Este paso dejó `g_g2off` sin comparar: la entrega medía que con el **grupo** del READ_2 apagado la imagen se dibujaba igual, y el paso 3b (V02, `gr_off`) que un grupo apagado emite vacío. Las dos mediciones eran válidas. V02b (paso 5i, `docs/informes/paso-5i-v02b.md`) lo resuelve: un grupo apagado no emite su contenido ni deja pasar sus entradas **salvo que su interior sea una cadena pura de una entrada a una salida**, y entonces es transparente. Los grupos de `g_g1off` y `g_g2off` son cadenas puras (`PEG_A -> READ_1 -> COMPOSITE` y `READ_2 con entrada -> COMPOSITE`), así que:

- `g_g1off`: el grupo apagado deja pasar la cadena de `PEG_A` y el READ_2 la hereda (lo que ya daba este paso);
- `g_g2off`: lo que sale del grupo apagado es la imagen que le llega, la del READ_1 con la cadena A; el Apply la transforma. La caja es la misma que con el grupo encendido, porque el dibujo es el mismo. El READ_2 **no** se dibuja: lo que se veía era la imagen de READ_1.

La frase de la entrega PA02c «el apagado de un grupo no se propaga a los nodos de dentro» era falsa en general. Medido (V02b): en un grupo que no es cadena pura el apagado vacía todo lo de dentro, y en una cadena pura el grupo es transparente sin importar si los nodos de dentro están apagados. Lo que sí vale, y es lo que usa `_viva`, es que el apagado de un grupo no marca como apagado al READ para la herencia de la cadena. `cadena_efectiva` y la fórmula PA02 no cambian. Las 126 filas se comparan ahora todas (`DIVERGENTES` se retiró) y las descripciones de `g_g1off` y `g_g2off` en `casos_PA02c.json` se reescribieron (las cajas se conservan).

## Pruebas

`tests/test_bake2_5g.py`, 14 pruebas: `TestCasosMedidos` (126 filas: 120 con imagen contra la predicción y la caja de Harmony, 6 con la imagen ausente que midió Harmony; las 6 de `g_g2off` pasaron de «según V02» a comparables con el paso 5i), `TestCadenaViva` (el mecanismo: identidad sin vivas con cada `OUTPUT_Z`, READ → READ, PEG apagado, composite y grupo apagados, el apagado se salta antes de elegir, el caso de producción abstracto) y `TestLoNoMedido` (los avisos).

## Mutaciones en rojo (reemplazo de texto sobre `hornear.py`, prueba `test_bake2_5g.py`, archivo restaurado y verificado por sha256, `mutar.py`)

| Mutación | Resultado |
|---|---|
| M1 no filtrar las entradas apagadas del composite | `FAILED (failures=50)` |
| M2 filtrar también en READ → READ (un READ apagado corta la herencia) | `FAILED (failures=12)` |
| M3 un PEG apagado corta (identidad en vez de neutro) | `FAILED (failures=6)` |
| M4 sin entradas vivas se usa la primera | `FAILED (failures=27)` |
| M5 el apagado de un grupo cuenta | `FAILED (failures=7)` |
| M6 un composite apagado en el camino corta la herencia | `FAILED (failures=7)` |
| M7 `PORTNUMBER` elige entre las conectadas | `FAILED (failures=8)` |
| M8 un composite sin entradas vivas como entrada de otro se da por vivo | `FAILED (failures=2)` (sobrevivió la primera vez: faltaba afirmar el resultado, no solo el aviso; se añadió y quedó en rojo) |
| M9 `FRONTMOST`/`BACKMOST` con un READ apagado no avisa | `FAILED (failures=2)` |

Las nueve dieron rojo con `restaurado=True`. Antes de escribir el código, las pruebas contra `0e605ae` daban `Ran 14 tests` · `FAILED (failures=56)`.

## Números

| Número | Comando | Salida cruda |
|---|---|---|
| error máximo 0,050 px contra la predicción, 1,000 px por borde contra Harmony | `python -m unittest discover -s tests -p "test_bake2_5g.py"` | `PA02c: 114 filas con imagen y 6 sin imagen; error maximo contra la prediccion 0.050 px, contra la caja de Harmony 1.000 px; 6 filas de g_g2off no comparables (V02)` · `Ran 14 tests` · `OK` |
| PA02b sigue verde | `... -p "test_bake2_5e.py"` | `Ran 12 tests` · `OK` |
| PA02 sigue verde | `... -p "test_bake2_5d.py"` | `Ran 23 tests` · `OK` |
| suite de pegcraft | `python -m unittest discover -s tests` | `Ran 567 tests` · `OK (skipped=2)` |
| `tools/publicar` | `python -m unittest discover -s tools/publicar -p "test_publicar.py"` | `Ran 14 tests` · `OK` |
