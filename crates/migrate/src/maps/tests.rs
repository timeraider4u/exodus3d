//! Unit tests of the map conversion.

use legacy_formats::DecodeNotes;
use legacy_formats::actor::Transform;
use legacy_formats::editable::{
    Brush, BrushKind, EditableLevel, Entity, Face, Model, Sky, TexInfo, Version, brush_flags,
};
use legacy_formats::motion::{KeyList, Motion, Path, TranslationInterpolation};

use super::csg::{FaceRef, combine, subtract};
use super::geometry::{Plane, Solid};
use super::mapfile::{number, plane_points, quoted, texture_axes, to_map};
use super::{library_stem, write_map};

const IDENTITY: [[f32; 3]; 3] = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];

/// An axis-aligned box, faces clockwise from outside (spec 6.6a), in the
/// order +Y, −Y, +X, −X, +Z, −Z.
fn cube(name: &str, flags: u32, model_id: u32, lo: [f32; 3], hi: [f32; 3]) -> Brush {
    let [x0, y0, z0] = lo;
    let [x1, y1, z1] = hi;
    let quads = [
        [[x1, y1, z0], [x1, y1, z1], [x0, y1, z1], [x0, y1, z0]],
        [[x0, y0, z0], [x0, y0, z1], [x1, y0, z1], [x1, y0, z0]],
        [[x1, y0, z0], [x1, y0, z1], [x1, y1, z1], [x1, y1, z0]],
        [[x0, y1, z0], [x0, y1, z1], [x0, y0, z1], [x0, y0, z0]],
        [[x0, y0, z1], [x0, y1, z1], [x1, y1, z1], [x1, y0, z1]],
        [[x1, y0, z0], [x1, y1, z0], [x0, y1, z0], [x0, y0, z0]],
    ];
    let faces = quads
        .iter()
        .map(|q| Face {
            flags: 512,
            light: 300,
            mipmap_bias: 1.0,
            translucency: 255.0,
            reflectivity: 1.0,
            points: q.to_vec(),
            texture: TexInfo {
                rotate: 0.0,
                shift: [4.0, 8.0],
                scale: [1.0, 2.0],
                name: name.into(),
            },
            light_scale: [1.0, 1.0],
            texture_lock: None,
        })
        .collect();
    Brush {
        name: name.into(),
        flags,
        model_id,
        group_id: 0,
        hull_size: 16.0,
        kind: BrushKind::Faces(faces),
    }
}

fn level(brushes: Vec<Brush>) -> EditableLevel {
    EditableLevel {
        version: Version(1, 31),
        texture_lib: ".\\gedit.txl".into(),
        headers_dir: String::new(),
        variant_paths: None,
        brushes,
        entities: Vec::new(),
        models: Vec::new(),
        groups: Vec::new(),
        sky: Sky {
            faces: ["l", "r", "t", "b", "f", "k"].map(|s| (s != "b", s.to_owned())),
            axis: [0.0, 1.0, 0.0],
            speed: 5.0,
            scale: 1.0,
        },
        compile: vec![("Vis".into(), "1".into())],
        draw_scale: 1.0,
        lightmap_scale: 3.0,
        notes: DecodeNotes::default(),
    }
}

fn volume(solid: &Solid<FaceRef>) -> f64 {
    let (lo, hi) = solid.bounds().unwrap();
    (hi[0] - lo[0]) * (hi[1] - lo[1]) * (hi[2] - lo[2])
}

#[test]
fn numbers_names_and_quotes() {
    assert_eq!(number(1.0), "1");
    assert_eq!(number(-0.0000001), "0");
    assert_eq!(number(671.999878), "671.999878");
    assert_eq!(number(0.5), "0.5");
    assert_eq!(quoted("a\"b"), ("\"a\\\"b\"".to_owned(), false));
    assert_eq!(quoted("x\ny\\"), ("\"x y\"".to_owned(), true));
    assert_eq!(library_stem(".\\levels\\gedit.txl"), "gedit");
    assert_eq!(library_stem("plain"), "plain");
    assert_eq!(to_map([1.0, 2.0, 3.0]), [1.0, -3.0, 2.0]);
}

#[test]
fn texture_axes_follow_spec_6_6a() {
    // Rotation 0: the table's axes with c = 1, s = 0.
    assert_eq!(
        texture_axes([1.0, 0.0, 0.0], 0.0),
        ([0.0, -0.0, 1.0], [0.0, -1.0, -0.0])
    );
    assert_eq!(
        texture_axes([0.0, -1.0, 0.0], 0.0),
        ([1.0, 0.0, -0.0], [0.0, 0.0, 1.0])
    );
    assert_eq!(
        texture_axes([0.0, 0.0, 1.0], 0.0),
        ([1.0, -0.0, 0.0], [-0.0, -1.0, 0.0])
    );
    // Ties: |ny| = |nz| > |nx| picks Y; |nx| = |nz| picks X.
    let (u, _) = texture_axes([0.0, 0.7, 0.7], 0.0);
    assert_eq!(u, [1.0, 0.0, -0.0]);
    let (u, _) = texture_axes([0.7, 0.0, 0.7], 0.0);
    assert_eq!(u, [0.0, -0.0, 1.0]);
    // 90 degrees on the Z axis: c = 0, s = −1.
    let (u, v) = texture_axes([0.0, 0.0, -1.0], 90.0);
    assert!((u[1] + 1.0).abs() < 1e-12 && u[0].abs() < 1e-12);
    assert!((v[0] + 1.0).abs() < 1e-12);
}

#[test]
fn plane_points_face_outward_in_map_axes() {
    // A face at y = 5 facing +Y (old axes) becomes z = 5 facing +Z.
    let polygon = [
        [1.0, 5.0, 0.0],
        [1.0, 5.0, 1.0],
        [0.0, 5.0, 1.0],
        [0.0, 5.0, 0.0],
    ];
    let plane = Plane::from_points(polygon[0], polygon[1], polygon[2]).unwrap();
    for order in [polygon.to_vec(), polygon.iter().rev().copied().collect()] {
        let [p1, p2, p3] = plane_points(&order, &plane).unwrap();
        let n = super::geometry::cross(super::geometry::sub(p3, p1), super::geometry::sub(p2, p1));
        assert!(
            n[2] > 0.0 && n[0].abs() < 1e-9 && n[1].abs() < 1e-9,
            "{n:?}"
        );
        assert!((p1[2] - 5.0).abs() < 1e-9);
    }
    assert!(plane_points(&[], &plane).is_none());
    assert!(plane_points(&[[0.0; 3]; 3], &plane).is_none());
}

#[test]
fn subtract_keeps_the_outside() {
    let simple = [
        cube("a", 1, 0, [0.0; 3], [16.0; 3]),
        cube("cut", 128, 0, [8.0; 3], [24.0; 3]),
    ];
    let mut notes = DecodeNotes::default();
    let a = super::csg::solid_of(0, &simple[0], [0.0; 3], &mut notes).unwrap();
    let cut = super::csg::solid_of(1, &simple[1], [0.0; 3], &mut notes).unwrap();
    let parts = subtract(&a, &cut);
    let total: f64 = parts.iter().map(volume).sum();
    assert!((total - (4096.0 - 512.0)).abs() < 1e-6, "{total}");
    // Faces made by the cut come from the cutter.
    assert!(
        parts
            .iter()
            .any(|p| p.faces.iter().any(|(_, f)| f.brush == 1))
    );
    // A cutter that does not touch, or only touches a face, leaves it whole.
    let far = super::csg::solid_of(
        1,
        &cube("far", 128, 0, [16.0; 3], [32.0; 3]),
        [0.0; 3],
        &mut notes,
    )
    .unwrap();
    assert_eq!(subtract(&a, &far), vec![a.clone()]);
    let beside = super::csg::solid_of(
        1,
        &cube("b", 128, 0, [16.0, 0.0, 0.0], [32.0, 16.0, 16.0]),
        [0.0; 3],
        &mut notes,
    )
    .unwrap();
    assert_eq!(subtract(&a, &beside), vec![a]);
}

#[test]
fn combine_follows_spec_6_6() {
    let hollow = Brush {
        name: "shell".into(),
        flags: brush_flags::SOLID | brush_flags::HOLLOW,
        model_id: 0,
        group_id: 0,
        hull_size: 16.0,
        kind: BrushKind::Group(vec![
            cube("outer", 1025, 0, [0.0; 3], [64.0; 3]),
            cube("inner", 145, 0, [16.0; 3], [48.0; 3]),
        ]),
    };
    let lvl = level(vec![
        cube("before", 1, 0, [100.0; 3], [116.0; 3]),
        cube("model", 1, 1, [100.0; 3], [116.0; 3]),
        hollow,
        // Cuts "before" but not "after", nor the model's brush, nor the
        // inside of the shell (already empty).
        cube("cut", 128, 0, [108.0; 3], [124.0; 3]),
        cube("after", 1, 0, [100.0; 3], [116.0; 3]),
        cube("nothing", 128, 0, [500.0; 3], [501.0; 3]),
    ]);
    let simple = lvl.simple_brushes();
    let mut notes = DecodeNotes::default();
    let pieces = combine(&simple, |_| [0.0; 3], &mut notes);
    let volume_of = |source: usize| -> f64 {
        pieces
            .iter()
            .filter(|p| p.source == source)
            .map(|p| volume(&p.solid))
            .sum()
    };
    assert!((volume_of(0) - (4096.0 - 512.0)).abs() < 1e-6);
    assert!((volume_of(1) - 4096.0).abs() < 1e-6);
    assert!((volume_of(2) - (262_144.0 - 32_768.0)).abs() < 1e-3);
    assert!((volume_of(5) - 4096.0).abs() < 1e-6);
    assert_eq!(
        notes.dropped,
        vec!["1 subtract brushes that cut nothing".to_owned()]
    );
    // A shift moves the solids.
    let moved = combine(&simple[..1], |_| [0.0, 10.0, 0.0], &mut notes);
    assert_eq!(moved[0].solid.bounds().unwrap().0, [100.0, 110.0, 100.0]);
}

#[test]
fn degenerate_brushes_are_reported() {
    let mut flat = cube("flat", 1, 0, [0.0; 3], [16.0; 3]);
    if let BrushKind::Faces(faces) = &mut flat.kind {
        faces[0].points = vec![[0.0; 3], [1.0; 3], [2.0; 3]];
        faces[1].points.truncate(1);
    }
    let empty = cube("empty", 1, 0, [0.0; 3], [0.0, 16.0, 16.0]);
    let lvl = level(vec![flat, empty]);
    let mut notes = DecodeNotes::default();
    let pieces = combine(&lvl.simple_brushes(), |_| [0.0; 3], &mut notes);
    assert!(pieces.is_empty());
    let w = notes.warnings.join("\n");
    assert!(w.contains("face 0 has no plane"), "{w}");
    assert!(w.contains("face 1 has no plane"), "{w}");
    assert!(w.contains("\"empty\" encloses no volume"), "{w}");
}

fn lift(current_key_time: f32, rotate: bool) -> Model {
    let path = Path {
        translation: Some(KeyList {
            interpolation: TranslationInterpolation::Linear,
            looped: false,
            times: vec![0.0, 2.0],
            values: vec![[0.0; 3], [0.0, 100.0, 0.0]],
        }),
        rotation: rotate.then(|| KeyList {
            interpolation: legacy_formats::motion::RotationInterpolation::Slerp,
            looped: false,
            times: vec![0.0],
            values: vec![[0.0, 1.0, 0.0, 0.0]],
        }),
    };
    Model {
        name: "lift".into(),
        id: 1,
        current_key_time,
        transform: Transform {
            rotation: IDENTITY,
            translation: [8.0, 0.0, 8.0],
        },
        motion: Some(Motion {
            name: String::new(),
            maintain_names: true,
            name_checksum: 0,
            bone_names: Some(vec!["PathInfo".into()]),
            events: Vec::new(),
            paths: vec![path],
        }),
    }
}

#[test]
fn whole_level() {
    let mut lvl = level(vec![
        cube("rock", 1, 0, [0.0; 3], [64.0; 3]),
        cube("detail", 9, 0, [100.0; 3], [116.0; 3]),
        cube("lift", 1, 1, [0.0, 50.0, 0.0], [16.0, 66.0, 16.0]),
        cube("lost", 1, 7, [200.0; 3], [216.0; 3]),
    ]);
    lvl.models.push(lift(1.0, false));
    lvl.entities.push(Entity {
        style: 0,
        origin: [1.0, 2.0, 3.0],
        editor_flags: 4,
        group_id: 0,
        pairs: vec![
            ("classname".into(), "light".into()),
            ("origin".into(), "1 2 3".into()),
        ],
    });
    lvl.entities.push(Entity {
        style: 0,
        origin: [4.0, 5.0, 6.0],
        editor_flags: 0,
        group_id: 0,
        pairs: vec![
            ("classname".into(), "thing".into()),
            ("note".into(), "line\nbreak".into()),
        ],
    });
    lvl.entities.push(Entity {
        style: 0,
        origin: [0.0; 3],
        editor_flags: 0,
        group_id: 0,
        pairs: vec![
            ("classname".into(), "odd".into()),
            ("origin".into(), "x".into()),
        ],
    });
    if let BrushKind::Faces(faces) = &mut lvl.brushes[0].kind {
        faces[0].texture.name = "ROCK".into();
        faces[1].texture.scale = [0.0, 1.0];
        faces[2].texture.name = "two words".into();
    }
    let library = vec!["Rock".to_owned(), "detail".to_owned(), "lift".to_owned()];
    let mut notes = DecodeNotes::default();
    let (map, extras) = write_map(&lvl, Some(&library), &mut notes);
    assert!(map.starts_with("// Game: Exodus3D\n// Format: Valve\n"));
    assert!(map.contains("\"mapversion\" \"220\""));
    assert!(map.contains("\"SkyAxis\" \"0 0 1\""));
    assert!(map.contains("\"SkyBottom\" \"\""));
    assert!(map.contains(
        "\"classname\" \"func_group\"\n\"_tb_name\" \"solid detail\"\n\"brush_flags\" \"9\""
    ));
    assert!(
        map.contains("\"classname\" \"func_model\"\n\"%name%\" \"lift\"\n\"origin\" \"8 -8 0\"")
    );
    // Positions turn into map axes.
    assert!(map.contains("\"origin\" \"1 -3 2\""), "{map}");
    assert!(map.contains("\"origin\" \"4 -6 5\""));
    assert!(map.contains("\"origin\" \"x\""));
    // Library case, quoting of odd names, the Valve 220 texture part.
    assert!(
        map.contains(" gedit/Rock [ 1 0 0 4 ] [ 0 -1 0 8 ] 0 1 2"),
        "{map}"
    );
    assert!(map.contains(" gedit/two_words "));
    assert!(map.contains(" gedit/lift "));
    // The lift is moved back to where its motion starts: y 0..16 at time 0
    // is z 0..16 in map axes, not 50..66.
    let lift_block = map.split("\"%name%\" \"lift\"").nth(1).unwrap();
    assert!(
        lift_block.contains("( 16 -16 0 )") || lift_block.contains(" 0 ) "),
        "{lift_block}"
    );
    assert!(
        !lift_block
            .split("// entity")
            .next()
            .unwrap()
            .contains(" 66 )")
    );
    let w = notes.warnings.join("\n");
    assert!(
        w.contains("textures not in the library, kept by name: lost, two words"),
        "{w}"
    );
    assert!(w.contains("1 faces have texture scale 0"), "{w}");
    assert!(w.contains("1 keys or values had line breaks"), "{w}");
    assert!(w.contains("origin \"x\" is not three numbers"), "{w}");

    let json: serde_json::Value = serde_json::from_str(&extras).unwrap();
    assert_eq!(json["format"], super::extras::FORMAT);
    assert_eq!(json["version"], super::extras::VERSION);
    let brushes = json["brushes"].as_array().unwrap();
    assert_eq!(brushes.len(), 4);
    assert_eq!(brushes[0]["name"], "rock");
    assert_eq!(brushes[0]["faces"].as_array().unwrap().len(), 6);
    assert_eq!(brushes[0]["faces"][0]["light"], 300);
    assert_eq!(json["entities"][0]["editor_flags"], 4);
    let model = &json["models"][0];
    assert_eq!(
        model["transform"]["translation"],
        serde_json::json!([8.0, -8.0, 0.0])
    );
    // Translation keys turn too: (0, 100, 0) becomes (0, 0, 100).
    assert_eq!(
        model["motion"]["paths"][0]["translation"]["keys"][1],
        serde_json::json!([2.0, 0.0, 0.0, 100.0])
    );
    assert_eq!(json["sky_used"][3], false);
}

#[test]
fn turning_models_stay_where_they_are() {
    let mut lvl = level(vec![cube("lift", 1, 1, [0.0; 3], [16.0; 3])]);
    lvl.models.push(lift(1.0, true));
    let mut notes = DecodeNotes::default();
    let (map, extras) = write_map(&lvl, None, &mut notes);
    assert!(map.contains(" gedit/lift "));
    let w = notes.warnings.join("\n");
    assert!(w.contains("model \"lift\" turns in its motion"), "{w}");
    let json: serde_json::Value = serde_json::from_str(&extras).unwrap();
    let rot = &json["models"][0]["motion"]["paths"][0]["rotation"]["keys"][0];
    // Quaternion (0, 1, 0, 0): its axis (1, 0, 0) stays X in map axes.
    assert_eq!(rot, &serde_json::json!([0.0, 0.0, 1.0, -0.0, 0.0]));
}
