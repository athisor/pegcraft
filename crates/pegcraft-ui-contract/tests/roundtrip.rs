//! Ida y vuelta `serde_json` de los tipos del contrato, sin ningun backend.

use pegcraft_ui_contract::*;
use std::collections::BTreeMap;
use std::sync::Arc;

fn tiny_image(seed: u8) -> FrameImage {
    FrameImage {
        width: 2,
        height: 2,
        pixels: Arc::from(vec![seed; 16]),
    }
}

fn sample_controls() -> Vec<PropertyControl> {
    vec![
        PropertyControl {
            key: "t".into(),
            label: "T".into(),
            kind: ControlKind::Toggle,
            value: PropertyValue::Bool(true),
        },
        PropertyControl {
            key: "p".into(),
            label: "P".into(),
            kind: ControlKind::Preset {
                options: vec!["a".into(), "b".into()],
            },
            value: PropertyValue::Text("a".into()),
        },
        PropertyControl {
            key: "s".into(),
            label: "S".into(),
            kind: ControlKind::Slider {
                min: 0.0,
                max: 1.0,
                step: 0.1,
            },
            value: PropertyValue::Float(0.5),
        },
        PropertyControl {
            key: "n".into(),
            label: "N".into(),
            kind: ControlKind::Number {
                min: -5.0,
                max: 5.0,
                step: 1.0,
            },
            value: PropertyValue::Int(3),
        },
        PropertyControl {
            key: "c".into(),
            label: "C".into(),
            kind: ControlKind::Combo {
                options: vec!["x".into()],
            },
            value: PropertyValue::Point([1.0, 2.0]),
        },
        PropertyControl {
            key: "k".into(),
            label: "K".into(),
            kind: ControlKind::Color,
            value: PropertyValue::Rgba([1, 2, 3, 4]),
        },
    ]
}

fn sample_snapshot() -> StudioSnapshot {
    let mut last = BTreeMap::new();
    last.insert("g1".to_string(), "t2".to_string());
    StudioSnapshot {
        scene_meta: SceneMeta {
            name: "demo".into(),
            resolution: (320, 180),
            fps: 24.0,
            start_frame: 1,
            stop_frame: 24,
            current_frame: 3,
            playback_state: PlaybackState::Looping,
        },
        viewport: ViewportState {
            frame_image: tiny_image(9),
            view_toggles: ViewToggles {
                onion_skin: true,
                grid: false,
                light_table: true,
                lock_guides: false,
                color_space_label: "sRGB".into(),
                zoom: 1.5,
                pan: [3.0, -4.0],
                rotation_deg: 15.0,
                mirrored: true,
            },
            gizmos: Gizmos {
                selection_box: Some(OrientedBox {
                    center: [1.0, 2.0],
                    half_size: [3.0, 4.0],
                    rotation_deg: 5.0,
                }),
                pivot: Some([6.0, 7.0]),
                ik_chain: vec![[0.0, 0.0], [1.0, 1.0]],
                pick_boxes: vec![PickBox { layer_id: "a".into(), bounds: OrientedBox { center: [2.0, 2.0], half_size: [1.0, 1.0], rotation_deg: 0.0 } }],
            },
        },
        node_graph: NodeGraphState {
            current_scope: vec!["Top".into(), "Rig".into()],
            nodes: vec![NodeCard {
                id: "n1".into(),
                name: "Nodo".into(),
                kind: NodeKind::Cutter,
                signal: SignalFamily::Matte,
                pos: [10.0, 20.0],
                enabled: true,
                thumbnail_open: false,
                inputs: vec![PortSpec {
                    name: "in".into(),
                    signal: SignalFamily::Image,
                    multi: false,
                }],
                outputs: vec![PortSpec {
                    name: "out".into(),
                    signal: SignalFamily::Mixed,
                    multi: true,
                }],
                group_child_count: Some(4),
                badge_text: Some("b".into()),
            }],
            edges: vec![EdgeLink {
                src_node: "n1".into(),
                src_port: 0,
                dst_node: "n2".into(),
                dst_port: 1,
                signal: SignalFamily::Transform,
                style: EdgeStyle::Dashed,
                active: false,
            }],
            backdrops: vec![BackdropBox {
                id: "b".into(),
                title: "T".into(),
                color_rgba: [1, 2, 3, 4],
                rect: [0.0, 1.0, 2.0, 3.0],
            }],
            node_library: NodeLibrary {
                categories: vec!["Mover".into()],
                templates: vec![NodeTemplate {
                    id: "peg".into(),
                    name: "Peg".into(),
                    category: "Mover".into(),
                    kind: NodeKind::Peg,
                }],
            },
        },
        timeline: TimelineState {
            layers: vec![LayerTrack {
                id: "l".into(),
                name: "Capa".into(),
                kind: LayerKind::Drawing,
                depth: 1,
                expanded: true,
                visible: true,
                locked: false,
                color_tag: [9, 8, 7],
                channels: vec![ChannelTrack {
                    id: "c".into(),
                    name: "Canal".into(),
                    keys: vec![
                        Keyframe {
                            frame: 1,
                            interp: KeyInterp::Hold,
                        },
                        Keyframe {
                            frame: 5,
                            interp: KeyInterp::Linear,
                        },
                        Keyframe {
                            frame: 9,
                            interp: KeyInterp::Bezier,
                        },
                    ],
                }],
                exposures: vec![ExposureSpan {
                    drawing: "A".into(),
                    start_frame: 1,
                    length: 3,
                }],
            }],
        },
        xsheet: vec![XsheetColumn {
            id: "x".into(),
            name: "X".into(),
            cells: vec![(1, "A".into()), (2, "B".into())],
            active_frame: Some(2),
        }],
        substitutions: Some(SubstitutionContext {
            element_id: "e".into(),
            element_name: "E".into(),
            active_drawing: "A".into(),
            variants: vec![DrawingThumb {
                name: "A".into(),
                image: tiny_image(1),
            }],
        }),
        palettes: PaletteState {
            palettes: vec![PaletteInfo {
                id: "p".into(),
                name: "P".into(),
            }],
            active_palette: "p".into(),
            swatches: vec![ColorSwatch {
                id: "s".into(),
                name: "S".into(),
                kind: SwatchKind::Gradient,
                rgba: [1, 2, 3, 255],
                stops: vec![
                    GradientStop {
                        position: 0.0,
                        rgba: [1, 2, 3, 255],
                    },
                    GradientStop {
                        position: 1.0,
                        rgba: [4, 5, 6, 255],
                    },
                ],
            }],
            selected_swatch: Some("s".into()),
        },
        selection: Selection {
            selected_nodes: vec!["n1".into()],
            selected_layer: Some("l".into()),
            selected_layers: vec!["k".into(), "l".into()],
            selected_cells: vec![("x".into(), 2)],
        },
        active_tool: ActiveTool {
            tool: "t1".into(),
            last_variant_per_group: last,
        },
        tool_properties: ToolPropertySchema {
            tool: "t1".into(),
            controls: sample_controls(),
        },
        node_properties: Some(NodePropertySchema {
            node_id: "n1".into(),
            title: "Nodo".into(),
            sections: vec![PropertySection {
                id: "s".into(),
                title: "Sec".into(),
                collapsed: true,
                controls: sample_controls(),
            }],
            defaults: [("k".to_string(), PropertyValue::Float(1.5))].into_iter().collect(),
        }),
        curves: CurveState {
            channels: vec![CurveChannelInfo {
                id: "c".into(),
                name: "C".into(),
            }],
            active: Some(CurveData {
                channel_id: "c".into(),
                points: vec![CurvePoint {
                    frame: 4,
                    value: 2.5,
                    interp: KeyInterp::Bezier,
                    tangent: TangentKind::Broken,
                    handles: CurveHandles {
                        lx: -1.0,
                        ly: 0.5,
                        rx: 1.0,
                        ry: -0.5,
                    },
                }],
            }),
        },
        controllers: vec![
            ControllerSpec {
                id: "c1".into(),
                path: "a/b".into(),
                label: "L".into(),
                kind: ControllerKind::Slider {
                    min: 0.0,
                    max: 10.0,
                },
                value: PropertyValue::Float(2.0),
            },
            ControllerSpec {
                id: "c2".into(),
                path: "a/b".into(),
                label: "P".into(),
                kind: ControllerKind::Point2D {
                    min: [-1.0, -1.0],
                    max: [1.0, 1.0],
                },
                value: PropertyValue::Point([0.0, 0.0]),
            },
            ControllerSpec {
                id: "c3".into(),
                path: "a".into(),
                label: "T".into(),
                kind: ControllerKind::Toggle,
                value: PropertyValue::Bool(false),
            },
            ControllerSpec {
                id: "c4".into(),
                path: "a".into(),
                label: "B".into(),
                kind: ControllerKind::ActionButton,
                value: PropertyValue::Int(0),
            },
        ],
        messages: MessageState {
            log: vec![LogEntry {
                timestamp: 1,
                level: LogLevel::Warning,
                text: "aviso".into(),
            }],
            extension_status: "Plugin bridge: idle".into(),
        },
        workspaces: WorkspaceState {
            available: panels::WORKSPACES.iter().map(|s| s.to_string()).collect(),
            active: "Default".into(),
            open_panels: vec![panels::CAMERA.into()],
        },
        undo_state: UndoState {
            can_undo: true,
            can_redo: false,
            undo_label: Some("x".into()),
            redo_label: None,
            undo_depth: 3,
            redo_depth: 0,
            memory_bytes: 4096,
            memory_limit: 67_108_864,
        },
        session: SessionState {
            active: true,
            location: "escena.sesion-0001".into(),
            dirty: true,
            version: 2,
            recovery: Some(RecoveryOffer { location: "escena.sesion-0003".into(), steps: 7 }),
            rejected: None,
        },
    }
}

#[test]
fn un_snapshot_anterior_a_la_sesion_sigue_abriendo() {
    // el JSON que escribia el contrato antes de `session` y de los campos nuevos de `undo_state`
    let mut v = serde_json::to_value(sample_snapshot()).unwrap();
    v.as_object_mut().unwrap().remove("session");
    let u = v["undo_state"].as_object_mut().unwrap();
    for k in ["undo_depth", "redo_depth", "memory_bytes", "memory_limit"] {
        assert!(u.remove(k).is_some(), "el campo {k} debe existir en el JSON nuevo");
    }
    let viejo: StudioSnapshot = serde_json::from_value(v).expect("un snapshot anterior debe abrir");
    assert_eq!(viejo.session, SessionState::default());
    assert!(!viejo.session.active && !viejo.session.dirty && viejo.session.recovery.is_none() && viejo.session.rejected.is_none());
    assert_eq!(viejo.undo_state.undo_depth, 0);
    assert_eq!(viejo.undo_state.memory_limit, 0);
    assert!(viejo.undo_state.can_undo, "lo que ya existia se conserva");
}

#[test]
fn snapshot_ida_y_vuelta_json() {
    let s = sample_snapshot();
    let json = serde_json::to_string(&s).unwrap();
    let back: StudioSnapshot = serde_json::from_str(&json).unwrap();
    assert_eq!(s, back);
    // Determinista: serializar dos veces da el mismo texto.
    assert_eq!(json, serde_json::to_string(&back).unwrap());
}

fn sample_commands() -> Vec<UiCommand> {
    let p = PropertyValue::Float(1.0);
    let h = CurveHandles {
        lx: -1.0,
        ly: 0.0,
        rx: 1.0,
        ry: 0.0,
    };
    vec![
        UiCommand::SetFrame(3),
        UiCommand::PlayToggle,
        UiCommand::StepFrame(-1),
        UiCommand::JumpStart,
        UiCommand::JumpEnd,
        UiCommand::ToggleLoop,
        UiCommand::SetFps(12.0),
        UiCommand::SetRange(2, 9),
        UiCommand::SelectTool("brush".into()),
        UiCommand::SetToolProperty {
            key: "size".into(),
            value: p.clone(),
        },
        UiCommand::SetViewportToggle {
            key: "grid".into(),
            value: true,
        },
        UiCommand::ResetViewportView,
        UiCommand::SetViewTransform {
            zoom: 2.0,
            pan: [1.0, 2.0],
            rotation_deg: 3.0,
        },
        UiCommand::TransformSelectionDraft {
            dx: 1.0,
            dy: 2.0,
            d_rot: 3.0,
            d_sx: 0.1,
            d_sy: 0.2,
            anchor: Some([4.0, 5.0]),
            commit: true,
        },
        UiCommand::MovePivot { pos: [8.0, 9.0], commit: true },
        UiCommand::SelectNodes(vec!["a".into(), "b".into()]),
        UiCommand::MoveNodes {
            moves: vec![("a".into(), [1.0, 2.0])],
            commit: false,
        },
        UiCommand::ToggleNodeEnabled(vec!["a".into()]),
        UiCommand::ToggleNodeThumbnail(vec!["a".into()]),
        UiCommand::EnterGroup("g".into()),
        UiCommand::ExitGroup,
        UiCommand::JumpToScope(0),
        UiCommand::CreateNode {
            template_id: "peg".into(),
            pos: [1.0, 1.0],
        },
        UiCommand::DeleteSelectedNodes,
        UiCommand::ConnectPorts {
            src_node: "a".into(),
            src_port: 0,
            dst_node: "b".into(),
            dst_port: 1,
        },
        UiCommand::DisconnectEdge(2),
        UiCommand::WrapSelectionInGroup,
        UiCommand::CreateBackdropForSelection,
        UiCommand::SelectLayer(Some("l".into())),
        UiCommand::SelectLayers(vec!["l".into(), "m".into()]),
        UiCommand::SelectCells(vec![("x".into(), 3)]),
        UiCommand::SetNodeProperty {
            node_id: "a".into(),
            key: "k".into(),
            value: PropertyValue::Text("v".into()),
            commit: true,
        },
        UiCommand::SetLayerVisibility {
            layer_id: "l".into(),
            visible: false,
        },
        UiCommand::SetLayerLocked {
            layer_id: "l".into(),
            locked: true,
        },
        UiCommand::SetDrawingSubstitution {
            element_id: "e".into(),
            frame: 4,
            drawing_name: "d".into(),
        },
        UiCommand::InsertKeyframe {
            channel_id: "c".into(),
            frame: 5,
        },
        UiCommand::DeleteKeyframe {
            channel_id: "c".into(),
            frame: 5,
        },
        UiCommand::UpdateCurveHandle {
            channel_id: "c".into(),
            key_index: 1,
            handle: h,
            commit: true,
        },
        UiCommand::SelectSwatch {
            palette_id: "p".into(),
            swatch_id: "s".into(),
        },
        UiCommand::UpdateSwatchRgba {
            palette_id: "p".into(),
            swatch_id: "s".into(),
            rgba: [1, 2, 3, 4],
            commit: false,
        },
        UiCommand::TriggerController {
            id: "c".into(),
            value: PropertyValue::Rgba([1, 2, 3, 4]),
        },
        UiCommand::Undo,
        UiCommand::Redo,
        UiCommand::SwitchWorkspace("Animating".into()),
        UiCommand::ResetWorkspace,
        UiCommand::SetPanelOpen {
            panel_id: panels::CURVES.into(),
            open: true,
        },
        UiCommand::RunConsoleScript("help".into()),
        UiCommand::CustomAction("ext.ping".into()),
        UiCommand::RecoverSession,
        UiCommand::DiscardRecovery,
    ]
}

#[test]
fn cada_comando_ida_y_vuelta_json() {
    for cmd in sample_commands() {
        let json = serde_json::to_string(&cmd).unwrap();
        let back: UiCommand = serde_json::from_str(&json).unwrap();
        assert_eq!(cmd, back, "round-trip de {}", cmd.variant_name());
    }
}

#[test]
fn las_muestras_cubren_todas_las_variantes() {
    let mut vistos: Vec<&str> = sample_commands().iter().map(|c| c.variant_name()).collect();
    vistos.sort_unstable();
    let mut esperados: Vec<&str> = UiCommand::VARIANT_NAMES.to_vec();
    esperados.sort_unstable();
    assert_eq!(vistos, esperados);
}

#[test]
fn resultados_y_avisos_ida_y_vuelta() {
    for r in [
        CommandResult::Applied,
        CommandResult::Unchanged,
        CommandResult::Rejected("no".into()),
    ] {
        let back: CommandResult =
            serde_json::from_str(&serde_json::to_string(&r).unwrap()).unwrap();
        assert_eq!(r, back);
    }
    let n = BackendNotice {
        level: LogLevel::Error,
        text: "x".into(),
    };
    let back: BackendNotice = serde_json::from_str(&serde_json::to_string(&n).unwrap()).unwrap();
    assert_eq!(n, back);
}

#[test]
fn catalogo_de_nodos_y_paneles() {
    assert_eq!(NodeKind::ALL.len(), 20);
    let mut v = NodeKind::ALL.to_vec();
    v.dedup();
    assert_eq!(v.len(), 20);
    assert_eq!(panels::ALL_PANELS.len(), 16);
    assert_eq!(panels::WORKSPACES.len(), 5);
}

#[test]
fn una_orden_de_transformar_escrita_antes_del_ancla_se_lee_con_el_comportamiento_anterior() {
    let c: UiCommand = serde_json::from_str(r#"{"TransformSelectionDraft":{"dx":1.0,"dy":0.0,"d_rot":0.0,"d_sx":0.5,"d_sy":0.0,"commit":true}}"#).unwrap();
    match c {
        UiCommand::TransformSelectionDraft { anchor, d_sx, .. } => {
            assert_eq!(anchor, None, "sin el campo, el ancla es el pivote de siempre");
            assert_eq!(d_sx, 0.5);
        }
        otra => panic!("{otra:?}"),
    }
}

#[test]
fn un_esquema_de_propiedades_anterior_a_defaults_se_lee_con_el_mapa_vacio() {
    let esquema = NodePropertySchema { node_id: "n".into(), title: "N".into(), sections: vec![], defaults: [("k".to_string(), PropertyValue::Float(2.0))].into_iter().collect() };
    let mut v = serde_json::to_value(&esquema).unwrap();
    assert!(v.as_object_mut().unwrap().remove("defaults").is_some());
    let leido: NodePropertySchema = serde_json::from_value(v).unwrap();
    assert!(leido.defaults.is_empty());
    let completo: NodePropertySchema = serde_json::from_str(&serde_json::to_string(&esquema).unwrap()).unwrap();
    assert_eq!(completo, esquema);
}
