# Informe del Paso 3a: horneador v2 (`pegcraft/bake2/`)

Fecha: 30-11-2026. Rama: `lector-bake2` (base `lector`, con el commit `c2a1ca7` de sightread integrado). Sala B: solo se leyeron el plan, la entrega de Sala A (`regla_*.md`, `medicion_*.json`, specs) y este repositorio **sin** `pegcraft/bake/`, `pegcraft/deformador/` ni `pegcraft/planofmt/`. Los valores de las pruebas son medidas de Harmony de la entrega; los fixtures son escenas del generador sintético.

## Arquitectura

`.xstage` + fotograma → `scene_ir` (`docs/formato/scene-ir.md`) → `pegcraft-render scene-ir` → PNG.

| Módulo | Responsabilidad |
|---|---|
| `bake2/constantes.py` | todas las constantes, cada una con su id de regla |
| `bake2/afin.py` | matrices afines 2x3 en el espacio `mu`; conversión desde la matriz en campos del lector |
| `bake2/camara.py` | `Metricas` (K, `c_x`), `Resolucion`, `Camara` (C01, C03) |
| `bake2/apilado.py` | `Apilador`: grafo de salida → orden de capas (Z01, Z02) |
| `bake2/formas.py` | `.tvg` → formas `shape` con relleno sólido / trazo (vía `sightread.tvg`) |
| `bake2/hornear.py` | une todo: matriz de cada READ, hojas, emisión del JSON |
| `bake2/ver.py` | subproceso `pegcraft-render scene-ir`; el IR va a una carpeta temporal |

Uso: `python -m pegcraft ver escena.xstage 1 -o salida.png --motor v2` (opciones solo v2: `--nodo-salida RUTA`, `--ir RUTA`). Sin `--motor`, o con `--motor v1`, el comando es el de siempre. Programático: `pegcraft.bake2.hornear(xstage, f, salida=None, fondo="gris") -> Horneado(scene_ir, avisos, resumen)`.

## Reglas → código

| Id | Qué dice | Dónde |
|---|---|---|
| A4-02 | K = (2aX/(aY nY), 2/nY, KX nX/nZ); posiciones, pivotes y offsets se escalan por K | `camara.Metricas.kx/ky/kz`; `afin.a_mu` |
| C01 | campos → px: cámara `C`, `prof = -z_v`, `px = W/2 + (H/2) x_v/(t prof)`; cámara de omisión `zoff = nZ` | `camara.Camara.construir`, `a_pixeles` |
| C01 | `t` por `fovFit` (Vertical `1/(KX nX)`, Horizontal `H/2W`, otro `tan(fov/2)`, `overrideSceneFov`) | `camara.Camara.tangente` |
| C01 t.1 | las columnas del nodo CAMERA no se evalúan: vale `val` | `Camara.construir` (lee `val`); PEG: ver riesgos |
| C01 t.2 | el nodo CAMERA solo cuenta si `options/camera` lo declara | `hornear.elegir_camara` |
| C02 a | el READ se dibuja corrido `c_x = 16 aY/aX - 12 nX/nY` campos en x, sin escala ni giro | `hornear._Contexto.hoja_read` (usa `Evaluador.pivote_implicito_x`) |
| C02 b | unidad del dibujo = `fieldChart/1875` campos-y; isótropo en mu | `hornear._Contexto.escala_dibujo` |
| C03 | READ visible si `0 < prof < 1000` campos; tarjeta si `0 <= prof <= 1000` | `Camara.visible`, `hornear.nodo_ir` |
| C04 | sesgo `K(θ)` en orden `R·K·S`, también con pivote | matrices del `Evaluador` (PEG) y `afin.sesgo` (READ) |
| Z01 1-3 | mayor Z delante; empate (`< 7,5e-6` mu) → puerto mayor delante | `apilado._comparar`, `ordenar` |
| Z01 4 | Z de la cadena = suma | `hornear.cadena` (fila del PEG más cercano) |
| Z02 | COMPOSITE bitmap: una capa con la Z de `outputZ` (LEFTMOST = puerto mayor, RIGHTMOST = menor); passthrough se disuelve con camino de puertos; apagado = vacío | `apilado.Apilador._composite` |
| CC01 | tarjeta = rectángulo del lienzo con color sin premultiplicar, `offsetZ` -12 por omisión, `z = z_cadena + offsetZ` | `hornear.hoja_tarjeta`, `nodo_ir` |

## Decisiones y por qué

1. **La matriz del READ la calculo yo a partir de `Evaluador.canales`**, no de `Evaluador.nodos`: C02 pide un desplazamiento de render que no es parte de `getMatrix`. Del evaluador solo tomo la matriz y la Z del PEG más cercano (que ya incluye toda la cadena, el sesgo y el PEG apagado = identidad).
2. **Proyección afín por elemento.** Todo el dibujo de un READ está a una profundidad, así que la perspectiva es un único factor `f = (H/2)/(t·prof)`; se compone con la inversa de la cámara y se vuelca en un solo `transform` de scene_ir (el ancho del trazo se escala solo).
3. **Salida de la imagen**: primer WRITE encendido; si no, el primer DISPLAY; `salida=` lo fuerza (las series de Sala A tienen un WRITE por rama). Sin ninguno, error claro.
4. **COMPOSITE bitmap → `group` de scene_ir** (aislado), passthrough → lista plana. Es la lectura directa de Z02.
5. **Nodos desconocidos en el camino de la imagen** se cruzan por el puerto 0 y se avisan por tipo con la etapa del plan.
6. **Fondo**: `gris` (`#808080`, como `ver`) o `transparente`.

## Lo que se ignora con aviso

- CUTTER, AutoPatchModule, LAYER_SELECTOR, VISIBILITY (3b): el nodo se cruza por el puerto 0; los mattes no se aplican.
- BLEND_MODE_MODULE, GLOW, GAUSSIANBLUR-PLUGIN, BurnIn (3c), degradados (3d): cruce con aviso; relleno degradado: la forma se omite con aviso.
- Deformadores (4): los avisos R14-R17 del evaluador se reenvían con su cuenta.
- Avisos del lector (texturas, perfiles no descifrados, capa de texto), dibujo ausente en disco, cámara declarada inexistente, ciclos, `outputZ` desconocido.
- Opacidad de READ, `INVERT_MATTE_PORT` y el recorte por `nearPlane`/`farPlane` del nodo CAMERA (C03 usa 1000 fijo) no se aplican.

## Pruebas (`tests/test_bake2.py`, 28)

C01: posición y Z de cadena (5 casos), cámara movida por su PEG, cámara declarada o no, `offset.z = nZ` ≡ omisión, métricas 16:9 (C02 a), resolución 1280x720, sesgo (C04); C03: límites de la tarjeta (12,0 / 12,001 / -988 / -989) y READ detrás de la cámara; Z01: 6+6 permutaciones, umbral (3,3e-5 empata, 3,4e-5 decide), suma de cadena; Z02: bitmap LEFTMOST/RIGHTMOST, passthrough, empates, apagado, modo desconocido; CC01: color exacto, `over` (64,0,191,255) y (170,0,85,192), tarjeta insensible a su PEG, lugar frente a un READ; CLI sin escribir junto a la escena. Valores esperados: centroides de `medicion_C01.json` (tolerancia 3 px; error declarado de Sala A 2,57 px).

Mutaciones (en rojo antes de restaurar): invertir el desempate de puertos → 14 fallos (`test_igual_z_gana_el_puerto_mayor` ×6, umbral, cadena, composites, tarjetas); multiplicar `t` de `VerticalFitFov` por 1,05 → 8 fallos (todas las de C01).

## Riesgos y pendientes

- **Pivote del PEG animado por columna**: C01 t.1 dice que Harmony no la evalúa; el `Evaluador` (sightread) ya lo trata en su commit `ed197e1`; aquí solo se prueba con pivote fijo.
- La serie `c04_m_*` de Sala A fijó el fov por scripting; para reproducirla hay que usar un `fovFit` ni vertical ni horizontal (la prueba 16:9 lo hace).
- Z02: la Z de un puerto cuyo contenido es un composite passthrough (y el empate en cadenas de 3 o más dentro de la tolerancia) no está medido; se toma la entrada más adelantada.
- Varios WRITE encendidos: se elige el primero con aviso; escenas reales pueden necesitar `--nodo-salida`.
- Perspectiva con `rotation` 3D del PEG, escala en z y `nearPlane/farPlane` del CAMERA: no medidos.
- Frente al motor viejo, la escena mínima da `px_ok` 1,0000 contra `esperado_f1.png` (T24 y T8) y 0,9983 con T0 (error máximo 2/255 por antialias).
