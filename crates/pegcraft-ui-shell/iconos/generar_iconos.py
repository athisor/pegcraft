"""Genera los iconos propios de pegcraft-ui-shell (SVG 24x24, trazo currentColor), el manifiesto y `src/iconos_datos.rs`.

Uso (desde la carpeta del crate): python iconos/generar_iconos.py
Los iconos son dibujos originales (licencia MIT OR Apache-2.0); no se copia ningun icono de terceros.
Solo se usan las primitivas que entiende `src/iconos.rs`: path (M L H V C Q Z), circle, ellipse, rect, line, polyline, polygon.
"""
import json, pathlib

AQUI = pathlib.Path(__file__).resolve().parent
CRATE = AQUI.parent
ICONOS = {}  # nombre -> (categoria, cuerpo)


def _a(fill, op):
    a = ' fill="currentColor"' if fill else ''
    if op is not None:
        a += f' fill-opacity="{op}"'
    return a


def P(d, fill=False, op=None):
    return f'<path d="{d}"{_a(fill, op)}/>'


def C(cx, cy, r, fill=False, op=None):
    return f'<circle cx="{cx}" cy="{cy}" r="{r}"{_a(fill, op)}/>'


def E(cx, cy, rx, ry, fill=False, op=None):
    return f'<ellipse cx="{cx}" cy="{cy}" rx="{rx}" ry="{ry}"{_a(fill, op)}/>'


def R(x, y, w, h, rx=0, fill=False, op=None):
    return f'<rect x="{x}" y="{y}" width="{w}" height="{h}" rx="{rx}"{_a(fill, op)}/>'


def L(x1, y1, x2, y2):
    return f'<line x1="{x1}" y1="{y1}" x2="{x2}" y2="{y2}"/>'


def PL(pts):
    return f'<polyline points="{pts}"/>'


def PG(pts, fill=False, op=None):
    return f'<polygon points="{pts}"{_a(fill, op)}/>'


def add(cat, nombre, *partes):
    ICONOS[nombre] = (cat, ''.join(partes))


# ---- transporte
add('transporte', 'first', L(6, 5, 6, 19), PL('18,5 9,12 18,19'))
add('transporte', 'prev', PL('16,5 8,12 16,19'))
add('transporte', 'play', PG('7,4 19,12 7,20', True))
add('transporte', 'pause', R(6, 5, 4, 14, 1, True), R(14, 5, 4, 14, 1, True))
add('transporte', 'next', PL('8,5 16,12 8,19'))
add('transporte', 'last', L(18, 5, 18, 19), PL('6,5 15,12 6,19'))
add('transporte', 'loop', R(3, 6, 18, 12, 6), PL('16,3 19,6 16,9'))
# ---- archivo y edicion
add('archivo', 'new', P('M6 3 H14 L18 7 V21 H6 Z'), PL('14,3 14,7 18,7'))
add('archivo', 'open', P('M3 7 H10 L12 9 H21 V19 H3 Z'))
add('archivo', 'save', R(4, 4, 16, 16, 2), R(8, 4, 8, 5), R(7, 13, 10, 7))
add('edicion', 'undo', PL('9,5 4,10 9,15'), P('M4 10 H15 C18 10 20 12 20 15 C20 18 18 19 15 19 H10'))
add('edicion', 'redo', PL('15,5 20,10 15,15'), P('M20 10 H9 C6 10 4 12 4 15 C4 18 6 19 9 19 H14'))
add('edicion', 'cut', C(7, 17, 2.5), C(17, 17, 2.5), L(8.5, 15, 18, 4), L(15.5, 15, 6, 4))
add('edicion', 'copy', R(8, 8, 12, 12, 2), P('M16 8 V5 H5 V16 H8'))
add('edicion', 'paste', R(5, 5, 14, 16, 2), R(9, 3, 6, 4, 1))
# ---- vista
add('vista', 'onion', C(9, 12, 5), C(15, 12, 5))
add('vista', 'grid', R(4, 4, 16, 16, 1), L(4, 12, 20, 12), L(12, 4, 12, 20))
add('vista', 'lighttable', C(12, 10, 5), L(10, 18, 14, 18), L(10, 21, 14, 21))
add('vista', 'lock', R(5, 11, 14, 9, 2), P('M8 11 V8 C8 4 16 4 16 8 V11'))
add('vista', 'unlock', R(5, 11, 14, 9, 2), P('M8 11 V8 C8 4 15 3 16 7'))
add('vista', 'mirror', L(12, 3, 12, 21), PG('8,7 3,12 8,17'), PG('16,7 21,12 16,17', True, 0.4))
add('vista', 'reset_view', C(12, 12, 7), L(12, 2, 12, 6), L(12, 18, 12, 22), L(2, 12, 6, 12), L(18, 12, 22, 12))
add('vista', 'eye', P('M2 12 C5 6 19 6 22 12 C19 18 5 18 2 12 Z'), C(12, 12, 3))
add('vista', 'eye_off', P('M2 12 C5 6 19 6 22 12 C19 18 5 18 2 12 Z'), C(12, 12, 3), L(4, 4, 20, 20))
add('vista', 'fit_all', PL('4,9 4,4 9,4'), PL('15,4 20,4 20,9'), PL('20,15 20,20 15,20'), PL('9,20 4,20 4,15'))
add('vista', 'center', C(12, 12, 3), L(12, 3, 12, 7), L(12, 17, 12, 21), L(3, 12, 7, 12), L(17, 12, 21, 12))
add('vista', 'angled', PL('4,18 4,12 12,12 12,6 20,6'))
add('vista', 'root', P('M4 11 L12 4 L20 11 V20 H4 Z'))
# ---- interfaz
add('interfaz', 'plus', L(12, 5, 12, 19), L(5, 12, 19, 12))
add('interfaz', 'close', L(6, 6, 18, 18), L(18, 6, 6, 18))
add('interfaz', 'menu', L(4, 7, 20, 7), L(4, 12, 20, 12), L(4, 17, 20, 17))
add('interfaz', 'search', C(10, 10, 6), L(15, 15, 20, 20))
add('interfaz', 'chevron_down', PL('6,9 12,15 18,9'))
add('interfaz', 'chevron_right', PL('9,6 15,12 9,18'))
add('interfaz', 'check', PL('5,12 10,17 19,7'))
add('interfaz', 'trash', L(4, 7, 20, 7), P('M6 7 V20 H18 V7'), P('M9 7 V4 H15 V7'))
add('interfaz', 'keyframe', PG('12,4 20,12 12,20 4,12', True, 0.4), PG('12,4 20,12 12,20 4,12'))
add('interfaz', 'reset', P('M5 12 C5 8 8 5 12 5 C16 5 19 8 19 12 C19 16 16 19 12 19'), PL('2,9 5,12 8,9'))
add('interfaz', 'terminal', R(3, 5, 18, 14, 2), PL('7,10 10,13 7,16'), L(12, 16, 17, 16))
# ---- herramientas
add('herramienta', 'select', PG('6,3 6,19 10,15 13,21 15,20 12,14 18,14'))
add('herramienta', 'lasso', E(12, 10, 8, 5), P('M9 14 C9 17 11 19 13 19 C15 19 14 16 12 16'))
add('herramienta', 'knife', P('M4 20 L16 8 L19 4 L20 5 L16 15 Z'), L(4, 20, 9, 15))
add('herramienta', 'reposition_all', L(12, 3, 12, 21), L(3, 12, 21, 12), PL('9,6 12,3 15,6'), PL('9,18 12,21 15,18'), PL('6,9 3,12 6,15'), PL('18,9 21,12 18,15'))
add('herramienta', 'contour_editor', P('M4 17 C6 6 14 6 20 15'), R(2, 15, 4, 4, 1, True), R(18, 13, 4, 4, 1, True), C(11, 8, 1.5, True))
add('herramienta', 'centerline_editor', P('M4 18 C8 4 14 20 20 6'), C(4, 18, 1.5, True), C(20, 6, 1.5, True))
add('herramienta', 'pencil_editor', P('M5 19 L6 15 L16 5 L19 8 L9 18 Z'), L(14, 7, 17, 10), C(18, 18, 2))
add('herramienta', 'smooth', P('M3 10 L6 5 L9 12 L12 4 L15 11 L18 6 L21 10'), PL('9,16 12,19 15,16'), P('M3 21 C8 17 16 17 21 21'))
add('herramienta', 'perspective', PG('5,20 19,20 15,6 9,6'), L(12, 6, 12, 20))
add('herramienta', 'envelope', R(4, 4, 16, 16, 1), C(4, 4, 1.8, True), C(20, 4, 1.8, True), C(4, 20, 1.8, True), C(20, 20, 1.8, True), P('M7 12 C10 8 14 16 17 12'))
add('herramienta', 'gradient', R(3, 5, 18, 14, 2), R(7, 5, 4, 14, 0, True, 0.2), R(11, 5, 4, 14, 0, True, 0.45), R(15, 5, 6, 14, 0, True, 0.75))
add('herramienta', 'brush', P('M18 3 L21 6 L11 16 L8 13 Z'), P('M8 13 C5 13 4 16 4 17 C4 20 7 21 10 19 C11 18 11 16 11 16'))
add('herramienta', 'pattern_brush', P('M18 3 L21 6 L11 16 L8 13 Z'), C(6, 18, 1.5, True), C(10, 20, 1.2, True), C(5, 21, 1, True))
add('herramienta', 'pencil', P('M4 20 L5 15 L16 4 L20 8 L9 19 Z'), L(13, 7, 17, 11))
add('herramienta', 'stamp', R(5, 15, 14, 4, 1), P('M9 15 V11 C9 8 11 8 11 6 C11 3 14 3 14 6 C14 8 15 8 15 11 V15'))
add('herramienta', 'eraser', P('M4 15 L13 6 L20 13 L14 19 H8 Z'), L(9, 10, 16, 17), L(14, 19, 20, 19))
add('herramienta', 'text', L(5, 6, 19, 6), L(12, 6, 12, 19), L(9, 19, 15, 19))
add('herramienta', 'rectangle', R(4, 6, 16, 12, 1))
add('herramienta', 'ellipse', E(12, 12, 8, 6))
add('herramienta', 'line', L(5, 19, 19, 5))
add('herramienta', 'polyline', PL('4,18 9,8 14,15 20,6'), C(4, 18, 1.5, True), C(9, 8, 1.5, True), C(14, 15, 1.5, True), C(20, 6, 1.5, True))
add('herramienta', 'paint', P('M5 12 L12 4 L19 11 L12 18 Z'), P('M19 14 C19 14 21 17 21 18 C21 19 20 20 19 20 C18 20 17 19 17 18 C17 17 19 14 19 14 Z', True))
add('herramienta', 'ink', P('M12 3 C12 3 5 11 5 15 C5 19 8 21 12 21 C16 21 19 19 19 15 C19 11 12 3 12 3 Z'), L(12, 9, 12, 15))
add('herramienta', 'paint_unpainted', P('M5 11 L12 3 L19 10 L12 17 Z'), P('M19 13 C19 13 21 16 21 17 C21 18 20 19 19 19 C18 19 17 18 17 17 C17 16 19 13 19 13 Z', True), R(3, 17, 6, 5, 1), L(5, 19.5, 7, 19.5))
add('herramienta', 'repaint', P('M5 12 L12 4 L19 11 L12 18 Z'), PL('4,20 9,20'), PL('7,17 4,20 7,23'))
add('herramienta', 'unpaint', P('M5 12 L12 4 L19 11 L12 18 Z'), L(4, 4, 20, 20))
add('herramienta', 'invisible_line', P('M3 18 C4 14 5 12 6 10'), P('M9 7 C10 6 11 5.5 12 5.5'), P('M15 6.5 C17 8 19 12 21 18'), L(3, 21, 21, 21))
add('herramienta', 'close_gap', P('M4 12 H9'), P('M15 12 H20'), PL('9,9 12,12 9,15'), PL('15,9 12,12 15,15'))
add('herramienta', 'dropper', P('M15 4 L20 9'), P('M17 6 L8 15 L6 19 L10 18 L19 9 Z'))
add('herramienta', 'drawing_pivot', C(12, 12, 3), C(12, 12, 8), L(12, 2, 12, 4), L(12, 20, 12, 22), L(2, 12, 4, 12), L(20, 12, 22, 12))
add('herramienta', 'morphing', C(7, 12, 4), PG('14,8 21,12 14,16'), L(11, 12, 14, 12))
add('herramienta', 'hand', P('M7 12 V6 C7 4 10 4 10 6 V11 V4 C10 2 13 2 13 4 V11 V5 C13 3 16 3 16 5 V12 V8 C16 6 19 6 19 8 V14 C19 18 16 21 12 21 C9 21 7 19 5 16 L4 14'))
add('herramienta', 'zoom', C(10, 10, 6), L(15, 15, 20, 20), L(7, 10, 13, 10), L(10, 7, 10, 13))
add('herramienta', 'rotate_view', P('M19 12 C19 16 16 19 12 19 C8 19 5 16 5 12 C5 8 8 5 12 5 C14 5 16 6 17 8'), PL('17,3 17,8 12,8'))
add('herramienta', 'animate_current', C(12, 12, 8), C(12, 12, 3, True))
add('herramienta', 'animate_range', C(12, 12, 8), C(12, 12, 3), L(12, 4, 12, 8))
add('herramienta', 'animate_off', C(12, 12, 8), L(6, 6, 18, 18))
add('herramienta', 'transform', R(6, 6, 12, 12), R(3, 3, 4, 4, 0, True), R(17, 3, 4, 4, 0, True), R(3, 17, 4, 4, 0, True), R(17, 17, 4, 4, 0, True))
add('herramienta', 'inverse_kinematics', C(5, 19, 2), C(12, 11, 2), C(19, 5, 2), L(6.5, 17.5, 10.5, 12.5), L(13.5, 9.5, 17.5, 6.5))
# ---- nodos
add('nodo', 'node_peg', R(3, 8, 18, 8, 4))
add('nodo', 'node_group', R(3, 6, 18, 12, 6), C(12, 12, 2, True))
add('nodo', 'node_port_in', PG('4,5 20,5 12,19'), C(12, 3, 1.4, True))
add('nodo', 'node_port_out', PG('4,19 20,19 12,5'), C(12, 21, 1.4, True))
add('nodo', 'node_read', R(4, 5, 16, 14, 1), PL('4,15 9,10 13,14 16,12 20,16'))
add('nodo', 'node_lineart', R(4, 5, 16, 14, 1), P('M7 16 C9 8 14 8 17 14'))
add('nodo', 'node_colorart', R(4, 5, 16, 14, 1), C(9, 12, 3, True, 0.4), C(15, 12, 3))
add('nodo', 'node_composite', PG('3,18 21,18 17,6 7,6'))
add('nodo', 'node_cutter', R(8, 5, 13, 14, 1), PL('3,8 6,12 3,16'))
add('nodo', 'node_autopatch', R(4, 6, 16, 12, 2), L(4, 12, 20, 12), C(12, 12, 2, True))
add('nodo', 'node_curve_deformer', P('M3 17 C8 5 14 19 21 7'), C(3, 17, 1.5, True), C(21, 7, 1.5, True))
add('nodo', 'node_offset_deformer', R(4, 6, 12, 12, 1), R(8, 10, 12, 12, 1))
add('nodo', 'node_point_constraint', C(12, 12, 3, True), L(12, 2, 12, 7), L(12, 17, 12, 22), L(2, 12, 7, 12), L(17, 12, 22, 12))
add('nodo', 'node_static_constraint', R(5, 5, 14, 14, 1), L(9, 9, 15, 15), L(15, 9, 9, 15))
add('nodo', 'node_transformation_switch', C(6, 12, 2), L(8, 12, 13, 6), L(8, 12, 13, 18), L(13, 6, 20, 6), L(13, 18, 20, 18))
add('nodo', 'node_blur', C(12, 12, 3, True), C(12, 12, 6), C(12, 12, 9))
add('nodo', 'node_glow', C(12, 12, 4, True), L(12, 2, 12, 5), L(12, 19, 12, 22), L(2, 12, 5, 12), L(19, 12, 22, 12), L(5, 5, 7, 7), L(17, 17, 19, 19), L(5, 19, 7, 17), L(17, 7, 19, 5))
add('nodo', 'node_master_controller', R(4, 4, 16, 16, 2), L(8, 8, 8, 16), L(12, 8, 12, 16), L(16, 8, 16, 16), C(8, 12, 1.5, True), C(12, 10, 1.5, True), C(16, 14, 1.5, True))
add('nodo', 'node_display', R(3, 5, 18, 12, 2), L(9, 20, 15, 20), L(12, 17, 12, 20))
add('nodo', 'node_write', R(4, 4, 16, 16, 2), PL('8,12 12,16 16,12'), L(12, 7, 12, 16))
# ---- paneles
add('panel', 'panel_camera', R(3, 6, 18, 13, 2), C(12, 12.5, 3.5))
add('panel', 'panel_toolbar', R(4, 3, 6, 18, 1), R(14, 3, 6, 18, 1))
add('panel', 'panel_tool_properties', L(4, 7, 20, 7), L(4, 12, 20, 12), L(4, 17, 20, 17), C(8, 7, 1.8, True), C(15, 12, 1.8, True), C(10, 17, 1.8, True))
add('panel', 'panel_node_view', R(3, 4, 7, 5, 1), R(14, 4, 7, 5, 1), R(8, 15, 8, 5, 1), P('M6 9 V12 H12 V15'), P('M18 9 V12 H12'))
add('panel', 'panel_node_library', R(4, 4, 7, 7, 1), R(13, 4, 7, 7, 1), R(4, 13, 7, 7, 1), R(13, 13, 7, 7, 1))
add('panel', 'panel_timeline', L(3, 6, 21, 6), R(5, 10, 6, 3, 1), R(9, 15, 10, 3, 1), L(14, 3, 14, 21))
add('panel', 'panel_xsheet', R(4, 3, 16, 18, 1), L(10, 3, 10, 21), L(15, 3, 15, 21), L(4, 9, 20, 9), L(4, 15, 20, 15))
add('panel', 'panel_substitutions', R(3, 4, 8, 8, 1), R(13, 4, 8, 8, 1), R(3, 14, 8, 6, 1), R(13, 14, 8, 6, 1, True, 0.4))
add('panel', 'panel_colour', C(12, 12, 8), C(9, 10, 1.5, True), C(14, 9, 1.5, True), C(15, 14, 1.5, True))
add('panel', 'panel_node_properties', R(4, 3, 16, 18, 2), L(8, 8, 16, 8), L(8, 12, 16, 12), L(8, 16, 13, 16))
add('panel', 'panel_curves', L(4, 4, 4, 20), L(4, 20, 20, 20), P('M6 17 C10 17 10 7 14 7 C17 7 18 10 19 10'))
add('panel', 'panel_controllers', C(8, 8, 3), C(16, 16, 3), L(4, 16, 12, 16), L(12, 8, 20, 8))
add('panel', 'panel_drawing_view', R(4, 4, 16, 16, 1), P('M7 16 C9 9 13 9 17 15'))
add('panel', 'panel_top_view', PG('12,4 20,20 4,20'), L(12, 9, 12, 16), L(8, 20, 16, 20))
add('panel', 'panel_message_log', R(4, 4, 16, 16, 2), L(8, 9, 16, 9), L(8, 13, 16, 13), L(8, 17, 12, 17))
add('panel', 'panel_console', R(3, 5, 18, 14, 2), PL('7,10 10,13 7,16'), L(12, 16, 17, 16))


def svg(cuerpo):
    return ('<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" '
            'stroke-linecap="round" stroke-linejoin="round">' + cuerpo + '</svg>\n')


def main():
    carpeta = AQUI / 'svg'
    carpeta.mkdir(exist_ok=True)
    manifiesto = []
    rs = ['// GENERADO por iconos/generar_iconos.py: no editar a mano.\n', 'pub const ICONOS: &[(&str, &str)] = &[\n']
    for nombre in sorted(ICONOS):
        cat, cuerpo = ICONOS[nombre]
        (carpeta / f'{nombre}.svg').write_text(svg(cuerpo), encoding='utf-8', newline='\n')
        manifiesto.append({'nombre': nombre, 'categoria': cat, 'origen': 'propio', 'autor': 'equipo pegcraft', 'licencia': 'MIT OR Apache-2.0'})
        rs.append(f'    ("{nombre}", include_str!("../iconos/svg/{nombre}.svg")),\n')
    rs.append('];\n')
    (AQUI / 'manifiesto.json').write_text(json.dumps(manifiesto, indent=2, ensure_ascii=False) + '\n', encoding='utf-8', newline='\n')
    (CRATE / 'src' / 'iconos_datos.rs').write_text(''.join(rs), encoding='utf-8', newline='\n')
    print(len(ICONOS), 'iconos')


main()
