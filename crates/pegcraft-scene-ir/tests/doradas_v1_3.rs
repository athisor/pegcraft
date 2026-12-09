//! Pruebas de `scene_ir` v1.3: la procedencia (`piece`) es aditiva. Docs: `docs/formato/scene-ir.md` §3.4 y §13.
//!
//! Lo que garantizan:
//!  * un documento 1, 1.1 o 1.2 se lee y rinde igual que con la version anterior (las doradas de las otras versiones siguen en su archivo);
//!  * `piece` no cambia ni un byte de la imagen: un 1.3 con `piece` rinde igual que su equivalente sin `piece`;
//!  * `piece` exige 1.3 y la validacion de sus campos es estricta (§9).

use pegcraft_scene_ir::{parse, render_json, Node};
use serde_json::{json, Value};

fn escena(version: Value, layers: Vec<Value>) -> Value {
    json!({ "scene_ir": version, "canvas": { "width": 48, "height": 32, "background": "#808080" }, "layers": layers })
}

fn rect(id: &str, x: f64, color: &str) -> Value {
    json!({ "type": "shape", "id": id, "geometry": { "rect": { "x": x, "y": 4, "width": 20, "height": 20 } }, "fill": { "paint": { "type": "solid", "color": color } } })
}

fn con(mut nodo: Value, campo: &str, valor: Value) -> Value {
    nodo[campo] = valor;
    nodo
}

fn pieza(key: &str) -> Value {
    json!({ "key": key, "source": "origen/A", "ports": [0, 2], "matrix": [1.0, 0.0, 0.0, 1.0, 3.5, -2.0], "order": 1, "depth": 0.25, "extra": { "cualquier": ["cosa", 1] } })
}

/// Un documento 1.3 con procedencia en un grupo, una forma y la fuente de un matte, y su equivalente 1.2 sin ella.
fn par() -> (Value, Value) {
    let g = |piece: bool| {
        let mut grupo = json!({ "type": "group", "id": "g", "transform": [1, 0, 0, 1, 4, 0], "children": [rect("r", 0.0, "#ff0000")] });
        let mut forma = con(rect("s", 22.0, "#0000ffcc"), "blend", json!("multiply"));
        let mut matte_fuente = json!({ "type": "group", "id": "m", "children": [rect("mr", 10.0, "#ffffff")] });
        if piece {
            grupo["piece"] = pieza("a@0");
            forma["piece"] = json!({ "key": "b@1" });
            matte_fuente["piece"] = pieza("m@0#1");
        }
        forma["mattes"] = json!([{ "source": matte_fuente, "mode": "inside" }]);
        vec![grupo, forma]
    };
    (escena(json!(1.3), g(true)), escena(json!(1.2), g(false)))
}

#[test]
fn piece_no_cambia_la_imagen() {
    let (con_piece, sin_piece) = par();
    let a = render_json(&con_piece.to_string()).expect("1.3 con piece");
    let b = render_json(&sin_piece.to_string()).expect("1.2 equivalente");
    assert_eq!((a.width, a.height), (b.width, b.height));
    assert_eq!(a.data, b.data, "la procedencia no puede cambiar ningun pixel");
    // y no es una imagen vacia: el grupo rojo y la forma azul recortada dejan pixeles distintos del fondo
    assert!(a.data.chunks(4).any(|p| p[0] > 200 && p[1] < 60), "falta el rojo del grupo");
}

#[test]
fn piece_se_conserva_en_el_modelo_para_quien_la_lea() {
    let (con_piece, _) = par();
    let s = parse(&con_piece.to_string()).unwrap();
    let Node::Group(g) = &s.layers[0] else { panic!("se esperaba un grupo") };
    let p = g.piece.as_ref().expect("el grupo conserva su piece");
    assert_eq!((p.key.as_str(), p.source.as_deref(), p.ports.clone(), p.order), ("a@0", Some("origen/A"), vec![0, 2], Some(1)));
    assert_eq!(p.matrix, Some([1.0, 0.0, 0.0, 1.0, 3.5, -2.0]));
    assert_eq!(p.extra.as_ref().unwrap()["cualquier"][0], "cosa");
    assert_eq!(s.layers[1].pieza().map(|p| p.key.as_str()), Some("b@1"));
}

#[test]
fn lo_anterior_sigue_valiendo_en_todas_las_versiones() {
    for v in [json!(1), json!(1.1), json!(1.2), json!(1.3)] {
        let e = escena(v.clone(), vec![rect("r", 2.0, "#00ff00")]);
        render_json(&e.to_string()).unwrap_or_else(|er| panic!("version {v}: {er}"));
    }
    // un 1.1 con `light` y un 1.2 con la forma de siempre rinden igual bajo la version 1.3 que bajo la suya
    let a = render_json(&escena(json!(1.1), vec![con(rect("r", 2.0, "#336699"), "blend", json!("light"))]).to_string()).unwrap();
    let b = render_json(&escena(json!(1.3), vec![con(rect("r", 2.0, "#336699"), "blend", json!("light"))]).to_string()).unwrap();
    assert_eq!(a.data, b.data);
}

fn error_de(v: Value) -> String {
    match parse(&v.to_string()) {
        Ok(_) => panic!("debia rechazarse: {v}"),
        Err(e) => e,
    }
}

#[test]
fn piece_exige_la_version_1_3() {
    for v in [json!(1), json!(1.1), json!(1.2)] {
        let e = error_de(escena(v, vec![con(rect("r", 0.0, "#ff0000"), "piece", json!({ "key": "k" }))]));
        assert!(e.contains("layers[0].piece") && e.contains("1.3"), "{e}");
    }
}

#[test]
fn version_futura_y_campos_desconocidos_siguen_siendo_error() {
    assert!(error_de(escena(json!(1.4), vec![rect("r", 0.0, "#ff0000")])).contains("version"));
    let e = error_de(escena(json!(1.3), vec![con(rect("r", 0.0, "#ff0000"), "piece", json!({ "key": "k", "desconocido": 1 }))]));
    assert!(e.contains("desconocido"), "{e}");
    let e = error_de(escena(json!(1.3), vec![con(rect("r", 0.0, "#ff0000"), "provenance", json!({ "key": "k" }))]));
    assert!(e.contains("provenance"), "{e}");
}

#[test]
fn piece_se_valida_con_la_ruta_del_campo() {
    let casos = [
        (json!({ "key": "" }), "layers[0].piece.key"),
        (json!({ "key": "k", "matrix": [1, 0, 0, 1, 0, null] }), "JSON invalido"),
        (json!({ "key": "k", "extra": [1, 2] }), "layers[0].piece.extra"),
        (json!({ "key": "k", "ports": [-1] }), "JSON invalido"),
        (json!({}), "key"),
    ];
    for (p, esperado) in casos {
        let e = error_de(escena(json!(1.3), vec![con(rect("r", 0.0, "#ff0000"), "piece", p.clone())]));
        assert!(e.contains(esperado), "{p}: {e}");
    }
    // la ruta llega a los hijos y a las fuentes de matte
    let mut grupo = json!({ "type": "group", "children": [con(rect("r", 0.0, "#ff0000"), "piece", json!({ "key": "" }))] });
    let e = error_de(escena(json!(1.3), vec![grupo.clone()]));
    assert!(e.contains("layers[0].children[0].piece.key"), "{e}");
    grupo = json!({ "type": "group", "children": [], "mattes": [{ "source": con(rect("m", 0.0, "#fff"), "piece", json!({ "key": "" })), "mode": "outside" }] });
    let e = error_de(escena(json!(1.3), vec![grupo]));
    assert!(e.contains("mattes[0].source.piece.key"), "{e}");
}

#[test]
fn piece_vale_en_imagen_y_en_forma() {
    let img = json!({ "type": "image", "source": { "rgb": "/wAA", "width": 1, "height": 1 }, "transform": [8, 0, 0, 8, 0, 0], "piece": { "key": "i" } });
    let s = parse(&escena(json!(1.3), vec![img, con(rect("r", 0.0, "#ff0000"), "piece", json!({ "key": "f" }))]).to_string()).unwrap();
    assert_eq!(s.layers.iter().filter_map(|n| n.pieza()).map(|p| p.key.clone()).collect::<Vec<_>>(), ["i", "f"]);
}
