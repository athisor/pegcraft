//! Escena sintetica inicial: un robot geometrico articulado, su grafo de nodos y su paleta.

use crate::model::*;
use pegcraft_ui_contract::*;
use std::collections::BTreeMap;

pub const SCENE_NAME: &str = "Geometric_Bot";
pub const PALETTE_ID: &str = "pal_main";

fn swatch(
    id: &str,
    name: &str,
    kind: SwatchKind,
    rgba: [u8; 4],
    stops: Vec<[u8; 4]>,
) -> ColorSwatch {
    let n = stops.len().max(1) as f32 - 1.0;
    ColorSwatch {
        id: id.into(),
        name: name.into(),
        kind,
        rgba,
        stops: stops
            .into_iter()
            .enumerate()
            .map(|(i, c)| GradientStop {
                position: if n > 0.0 { i as f32 / n } else { 0.0 },
                rgba: c,
            })
            .collect(),
    }
}

fn params(x: f32, y: f32) -> Params {
    Params {
        pos_x: x,
        pos_y: y,
        rotation: 0.0,
        scale_x: 1.0,
        scale_y: 1.0,
    }
}

#[allow(clippy::too_many_arguments)]
fn piece(
    id: &str,
    name: &str,
    parent: Option<&str>,
    kind: LayerKind,
    drawings: Vec<(&str, Vec<Prim>)>,
    swatch: &str,
    base: Params,
) -> Piece {
    let drawings: Vec<(String, Vec<Prim>)> = drawings
        .into_iter()
        .map(|(n, p)| (n.to_string(), p))
        .collect();
    let first = drawings[0].0.clone();
    Piece {
        id: id.into(),
        name: name.into(),
        parent: parent.map(str::to_string),
        kind,
        drawings,
        cells: vec![first; FRAMES as usize],
        swatch: swatch.into(),
        base,
        opacity: 1.0,
        visible: true,
        locked: false,
    }
}

fn key(frame: u32, value: f32, interp: KeyInterp) -> Key {
    Key {
        frame,
        value,
        interp,
        handles: default_handles(),
    }
}

fn channel(piece: &str, param: &str, keys: Vec<Key>) -> (String, Channel) {
    (
        channel_id(piece, param),
        Channel {
            piece: piece.into(),
            param: param.into(),
            keys,
        },
    )
}

impl SceneModel {
    /// Escena determinista sin ningun archivo externo.
    pub fn default_scene() -> SceneModel {
        let swatches = vec![
            swatch(
                "sw_body",
                "Body Blue",
                SwatchKind::Solid,
                [60, 110, 200, 255],
                vec![],
            ),
            swatch(
                "sw_head",
                "Head Orange",
                SwatchKind::Solid,
                [235, 150, 60, 255],
                vec![],
            ),
            swatch(
                "sw_limb",
                "Limb Teal",
                SwatchKind::Solid,
                [50, 170, 160, 255],
                vec![],
            ),
            swatch(
                "sw_eye",
                "Eye Yellow",
                SwatchKind::Solid,
                [250, 235, 90, 255],
                vec![],
            ),
            swatch(
                "sw_sky",
                "Backdrop Gradient",
                SwatchKind::Gradient,
                [120, 180, 240, 255],
                vec![[120, 180, 240, 255], [235, 225, 200, 255]],
            ),
            swatch(
                "sw_floor",
                "Floor Checker",
                SwatchKind::Texture,
                [90, 90, 100, 255],
                vec![[90, 90, 100, 255], [130, 130, 140, 255]],
            ),
        ];

        let hand_open = vec![
            ellipse(0.0, 0.0, 7.0, 7.0),
            rect(-5.0, -9.0, 1.5, 3.0),
            rect(0.0, -10.0, 1.5, 3.5),
            rect(5.0, -9.0, 1.5, 3.0),
        ];
        let hand_point = vec![ellipse(0.0, 0.0, 6.0, 6.0), rect(0.0, -12.0, 1.5, 6.0)];
        let hand_fist = vec![rect(0.0, 0.0, 6.0, 5.5)];

        let mut hand_r = piece(
            "hand_r",
            "Hand_R",
            Some("arm_r"),
            LayerKind::Drawing,
            vec![
                ("Hand_Open", hand_open),
                ("Hand_Point", hand_point),
                ("Hand_Fist", hand_fist),
            ],
            "sw_limb",
            params(0.0, 38.0),
        );
        for f in 1..=FRAMES as usize {
            hand_r.cells[f - 1] = match f {
                1..=8 => "Hand_Open",
                9..=16 => "Hand_Point",
                _ => "Hand_Fist",
            }
            .to_string();
        }

        let pieces = vec![
            piece(
                "bg",
                "Backdrop",
                None,
                LayerKind::Backdrop,
                vec![("Backdrop_1", vec![rect(160.0, 90.0, 160.0, 90.0)])],
                "sw_sky",
                params(0.0, 0.0),
            ),
            piece(
                "ground",
                "Ground",
                None,
                LayerKind::Backdrop,
                vec![("Ground_1", vec![rect(160.0, 160.0, 160.0, 20.0)])],
                "sw_floor",
                params(0.0, 0.0),
            ),
            piece(
                "arm_l",
                "Arm_L",
                Some("body"),
                LayerKind::Drawing,
                vec![("Arm_L_1", vec![rect(0.0, 18.0, 5.0, 18.0)])],
                "sw_limb",
                params(-26.0, -22.0),
            ),
            piece(
                "hand_l",
                "Hand_L",
                Some("arm_l"),
                LayerKind::Drawing,
                vec![("Hand_L_1", vec![ellipse(0.0, 0.0, 6.0, 6.0)])],
                "sw_limb",
                params(0.0, 38.0),
            ),
            piece(
                "body",
                "Body",
                None,
                LayerKind::Drawing,
                vec![("Body_1", vec![rect(0.0, 0.0, 22.0, 30.0)])],
                "sw_body",
                params(160.0, 110.0),
            ),
            piece(
                "head",
                "Head",
                Some("body"),
                LayerKind::Drawing,
                vec![("Head_1", vec![ellipse(0.0, 0.0, 20.0, 18.0)])],
                "sw_head",
                params(0.0, -48.0),
            ),
            piece(
                "eyes",
                "Eyes",
                Some("head"),
                LayerKind::Drawing,
                vec![(
                    "Eyes_1",
                    vec![ellipse(-8.0, -2.0, 4.0, 4.0), ellipse(8.0, -2.0, 4.0, 4.0)],
                )],
                "sw_eye",
                params(0.0, 0.0),
            ),
            piece(
                "arm_r",
                "Arm_R",
                Some("body"),
                LayerKind::Drawing,
                vec![("Arm_R_1", vec![rect(0.0, 18.0, 5.0, 18.0)])],
                "sw_limb",
                params(26.0, -22.0),
            ),
            hand_r,
        ];

        let channels: BTreeMap<String, Channel> = [
            channel(
                "body",
                "pos_y",
                vec![
                    key(1, 110.0, KeyInterp::Bezier),
                    key(12, 104.0, KeyInterp::Bezier),
                    key(24, 110.0, KeyInterp::Hold),
                ],
            ),
            channel(
                "head",
                "rotation",
                vec![
                    key(1, 0.0, KeyInterp::Hold),
                    key(6, 8.0, KeyInterp::Linear),
                    key(18, -8.0, KeyInterp::Bezier),
                    key(24, 0.0, KeyInterp::Hold),
                ],
            ),
            channel(
                "arm_l",
                "rotation",
                vec![
                    key(1, 10.0, KeyInterp::Linear),
                    key(12, -35.0, KeyInterp::Bezier),
                    key(24, 10.0, KeyInterp::Hold),
                ],
            ),
            channel(
                "arm_r",
                "rotation",
                vec![
                    key(1, -10.0, KeyInterp::Hold),
                    key(9, -70.0, KeyInterp::Linear),
                    key(16, -70.0, KeyInterp::Hold),
                    key(24, -10.0, KeyInterp::Hold),
                ],
            ),
        ]
        .into_iter()
        .collect();

        let mut m = SceneModel {
            pieces,
            channels,
            swatches,
            nodes: Vec::new(),
            edges: Vec::new(),
            backdrops: Vec::new(),
            next_id: 100,
        };
        m.build_graph();
        m
    }

    fn build_graph(&mut self) {
        let top: Vec<String> = vec!["Top".into()];
        let rig: Vec<String> = vec!["Top".into(), "Bot_Rig".into()];

        // Ambito raiz.
        self.add_node(
            "n_bg_peg",
            "Backdrop_Peg",
            NodeKind::Peg,
            &top,
            [0.0, 0.0],
            Some("bg"),
        );
        self.add_node(
            "n_bg_read",
            "Backdrop_Art",
            NodeKind::Read,
            &top,
            [0.0, 100.0],
            Some("bg"),
        );
        self.add_node(
            "n_gr_read",
            "Ground_Art",
            NodeKind::Read,
            &top,
            [190.0, 100.0],
            Some("ground"),
        );
        self.add_node(
            "n_blur",
            "Backdrop_Blur",
            NodeKind::Blur,
            &top,
            [0.0, 200.0],
            None,
        );
        self.add_node(
            "n_ctrl",
            "Bot_Controller",
            NodeKind::MasterController,
            &top,
            [420.0, 0.0],
            None,
        );
        self.add_node(
            "n_rig",
            "Bot_Rig",
            NodeKind::Group,
            &top,
            [420.0, 100.0],
            None,
        );
        self.add_node(
            "n_glow",
            "Eye_Glow",
            NodeKind::Glow,
            &top,
            [420.0, 200.0],
            None,
        );
        self.add_node(
            "n_comp",
            "Scene_Composite",
            NodeKind::Composite,
            &top,
            [190.0, 300.0],
            None,
        );
        self.add_node(
            "n_disp",
            "Preview",
            NodeKind::Display,
            &top,
            [100.0, 400.0],
            None,
        );
        self.add_node(
            "n_write",
            "Output_Write",
            NodeKind::Write,
            &top,
            [300.0, 400.0],
            None,
        );
        self.connect("n_bg_peg", 0, "n_bg_read", 0);
        self.connect("n_bg_read", 0, "n_blur", 0);
        self.connect("n_blur", 0, "n_comp", 0);
        self.connect("n_gr_read", 0, "n_comp", 0);
        self.connect("n_ctrl", 0, "n_rig", 0);
        self.connect("n_rig", 0, "n_glow", 0);
        self.connect("n_glow", 0, "n_comp", 0);
        self.connect("n_comp", 0, "n_disp", 0);
        self.connect("n_comp", 0, "n_write", 0);
        self.backdrops.push(Backdrop {
            scope: top.clone(),
            spec: BackdropBox {
                id: "bd_layers".into(),
                title: "Backdrop layers".into(),
                color_rgba: [90, 140, 200, 70],
                rect: [-20.0, -40.0, 380.0, 330.0],
            },
        });

        // Ambito del grupo.
        let r = &rig;
        self.add_node(
            "r_in",
            "Rig_In",
            NodeKind::MultiPortIn,
            r,
            [360.0, 0.0],
            None,
        );
        self.add_node(
            "r_out",
            "Rig_Out",
            NodeKind::MultiPortOut,
            r,
            [360.0, 760.0],
            None,
        );
        self.add_node(
            "n_body_peg",
            "Body_Peg",
            NodeKind::Peg,
            r,
            [360.0, 90.0],
            Some("body"),
        );
        self.add_node(
            "n_head_peg",
            "Head_Peg",
            NodeKind::Peg,
            r,
            [360.0, 190.0],
            Some("head"),
        );
        self.add_node(
            "n_arml_peg",
            "ArmL_Peg",
            NodeKind::Peg,
            r,
            [0.0, 190.0],
            Some("arm_l"),
        );
        self.add_node(
            "n_armr_peg",
            "ArmR_Peg",
            NodeKind::Peg,
            r,
            [700.0, 190.0],
            Some("arm_r"),
        );
        self.add_node(
            "n_handr_peg",
            "HandR_Peg",
            NodeKind::Peg,
            r,
            [700.0, 290.0],
            Some("hand_r"),
        );
        self.add_node(
            "n_body_read",
            "Body_Art",
            NodeKind::Read,
            r,
            [540.0, 190.0],
            Some("body"),
        );
        self.add_node(
            "n_head_read",
            "Head_Art",
            NodeKind::Read,
            r,
            [360.0, 290.0],
            Some("head"),
        );
        self.add_node(
            "n_eyes_read",
            "Eyes_Art",
            NodeKind::Read,
            r,
            [540.0, 290.0],
            Some("eyes"),
        );
        self.add_node(
            "n_arml_read",
            "ArmL_Art",
            NodeKind::Read,
            r,
            [0.0, 290.0],
            Some("arm_l"),
        );
        self.add_node(
            "n_handl_read",
            "HandL_Art",
            NodeKind::Read,
            r,
            [180.0, 290.0],
            Some("hand_l"),
        );
        self.add_node(
            "n_armr_read",
            "ArmR_Art",
            NodeKind::Read,
            r,
            [880.0, 290.0],
            Some("arm_r"),
        );
        self.add_node(
            "n_handr_read",
            "HandR_Art",
            NodeKind::Read,
            r,
            [880.0, 390.0],
            Some("hand_r"),
        );
        self.add_node(
            "n_body_line",
            "Body_Line",
            NodeKind::LineArt,
            r,
            [540.0, 390.0],
            None,
        );
        self.add_node(
            "n_body_color",
            "Body_Colour",
            NodeKind::ColorArt,
            r,
            [540.0, 490.0],
            None,
        );
        self.add_node(
            "n_head_cutter",
            "Head_Cutter",
            NodeKind::Cutter,
            r,
            [360.0, 390.0],
            None,
        );
        self.add_node(
            "n_head_patch",
            "Head_Patch",
            NodeKind::AutoPatch,
            r,
            [360.0, 490.0],
            None,
        );
        self.add_node(
            "n_arm_curve",
            "Arm_Curve",
            NodeKind::CurveDeformer,
            r,
            [0.0, 390.0],
            None,
        );
        self.add_node(
            "n_arm_offset",
            "Arm_Offset",
            NodeKind::OffsetDeformer,
            r,
            [0.0, 490.0],
            None,
        );
        self.add_node(
            "n_handr_point",
            "HandR_Point",
            NodeKind::PointConstraint,
            r,
            [700.0, 490.0],
            None,
        );
        self.add_node(
            "n_head_static",
            "Head_Static",
            NodeKind::StaticConstraint,
            r,
            [180.0, 190.0],
            None,
        );
        self.add_node(
            "n_handr_switch",
            "HandR_Switch",
            NodeKind::TransformationSwitch,
            r,
            [700.0, 390.0],
            None,
        );
        self.add_node(
            "n_rig_comp",
            "Rig_Composite",
            NodeKind::Composite,
            r,
            [360.0, 600.0],
            None,
        );

        for (a, ap, b, bp) in [
            ("r_in", 0, "n_body_peg", 0),
            ("n_body_peg", 0, "n_head_peg", 0),
            ("n_body_peg", 0, "n_arml_peg", 0),
            ("n_body_peg", 0, "n_armr_peg", 0),
            ("n_armr_peg", 0, "n_handr_peg", 0),
            ("n_head_peg", 0, "n_head_static", 0),
            ("n_arml_peg", 0, "n_arm_curve", 0),
            ("n_arm_curve", 0, "n_arm_offset", 0),
            ("n_armr_peg", 0, "n_handr_point", 0),
            ("n_handr_peg", 0, "n_handr_point", 1),
            ("n_handr_peg", 0, "n_handr_switch", 0),
            ("n_handr_point", 0, "n_handr_switch", 1),
            ("n_body_peg", 0, "n_body_read", 0),
            ("n_head_peg", 0, "n_head_read", 0),
            ("n_head_peg", 0, "n_eyes_read", 0),
            ("n_arml_peg", 0, "n_arml_read", 0),
            ("n_arml_peg", 0, "n_handl_read", 0),
            ("n_armr_peg", 0, "n_armr_read", 0),
            ("n_handr_peg", 0, "n_handr_read", 0),
            ("n_body_read", 0, "n_body_line", 0),
            ("n_body_line", 0, "n_body_color", 0),
            ("n_body_color", 0, "n_rig_comp", 0),
            ("n_head_read", 0, "n_head_cutter", 0),
            ("n_eyes_read", 0, "n_head_cutter", 1),
            ("n_head_cutter", 0, "n_head_patch", 0),
            ("n_head_patch", 0, "n_rig_comp", 0),
            ("n_eyes_read", 0, "n_rig_comp", 0),
            ("n_arml_read", 0, "n_rig_comp", 0),
            ("n_handl_read", 0, "n_rig_comp", 0),
            ("n_armr_read", 0, "n_rig_comp", 0),
            ("n_handr_read", 0, "n_rig_comp", 0),
            ("n_rig_comp", 0, "r_out", 0),
        ] {
            self.connect(a, ap, b, bp);
        }
        self.backdrops.push(Backdrop {
            scope: rig,
            spec: BackdropBox {
                id: "bd_arms".into(),
                title: "Arms".into(),
                color_rgba: [200, 120, 90, 70],
                rect: [-20.0, 150.0, 340.0, 420.0],
            },
        });
    }
}
