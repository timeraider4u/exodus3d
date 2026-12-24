//! Editable levels (spec 6), written by the test writer, read back and
//! damaged on purpose.

use legacy_formats::actor::Transform;
use legacy_formats::editable::{
    Brush, BrushKind, EditableLevel, Entity, Face, Group, Model, Sky, TexInfo, Version, brush_flags,
};
use legacy_formats::motion::parse_motion;
use legacy_formats::writers;

/// A one-path text motion with the bone name "PathInfo" (spec 6.8).
const MOTION: &str = "MOTN 0.F0\nNameID \nMaintainNames 1\nPathCount 1\nNameChecksum 2379\n\
Events 0\nNameArray 1\nSBLK 0.F0\nStrings 1\nPathInfo\nPathArray 1\nPATH 0.F2\n\
Rotation 1 4\nKeys 1 1 0 0\n0.000000 1.000000 0.000000 0.000000 0.000000\n\
Translation 1 1\nKeys 2 1 0 0\n0.000000 0.000000 0.000000 0.000000\n\
4.000000 0.000000 340.000000 0.000000\n";

const COMPILE: [(&str, &str); 23] = [
    ("Filename", ".\\a.map"),
    ("Vis", "1"),
    ("Light", "1"),
    ("Bsp", "1"),
    ("Preview", "0"),
    ("MinLight", "0"),
    ("SuppressHidden", "0"),
    ("EntitiesOnly", "0"),
    ("VisDetail", "1"),
    ("Verbose", "0"),
    ("ExtraSamples", "1"),
    ("LightScale", "1.500000"),
    ("Radiosity", "1"),
    ("NumBounce", "10"),
    ("PatchSize", "128.000000"),
    ("FastPatch", "1"),
    ("ReflectScale", "0.450000"),
    ("MinLight", "40.000000 40.000000 40.000000"),
    ("VisVerbose", "1"),
    ("FullVis", "1"),
    ("SortPortals", "1"),
    ("BspVerbose", "1"),
    ("EntityVerbose", "1"),
];

/// An axis-aligned box from `lo` to `hi`, faces clockwise from outside.
fn cube(name: &str, flags: u32, model_id: u32, lo: [f32; 3], hi: [f32; 3]) -> Brush {
    let [x0, y0, z0] = lo;
    let [x1, y1, z1] = hi;
    let quads = [
        // +Y, −Y, +X, −X, +Z, −Z; each listed so that
        // (P0 − P1) × (P2 − P1) points outward (spec 6.6a).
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
                rotate: 15.0,
                shift: [4.0, -8.0],
                scale: [1.0, 2.0],
                name: "bk\"rock".into(),
            },
            light_scale: [1.0, 1.0],
            texture_lock: None,
        })
        .collect();
    Brush {
        name: name.into(),
        flags,
        model_id,
        group_id: 1,
        hull_size: 16.0,
        kind: BrushKind::Faces(faces),
    }
}

fn level() -> EditableLevel {
    let hollow = Brush {
        name: "shell".into(),
        flags: brush_flags::SOLID | brush_flags::HOLLOW,
        model_id: 0,
        group_id: 1,
        hull_size: 16.0,
        kind: BrushKind::Group(vec![
            cube("outer", 1025, 0, [0.0; 3], [256.0; 3]),
            cube("inner", 145, 0, [16.0; 3], [240.0; 3]),
        ]),
    };
    let identity = Transform {
        rotation: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
        translation: [8.0, 0.0, 8.0],
    };
    EditableLevel {
        version: Version(1, 31),
        texture_lib: ".\\gedit.txl".into(),
        headers_dir: "..\\src".into(),
        variant_paths: None,
        brushes: vec![
            hollow,
            cube("cut", brush_flags::SUBTRACT, 0, [-8.0; 3], [8.0; 3]),
            cube("lift", 1, 1, [0.0; 3], [16.0; 3]),
        ],
        entities: vec![Entity {
            style: 0,
            origin: [-64.0, 927.0, 1965.0],
            editor_flags: 0,
            group_id: 1,
            pairs: vec![
                ("classname".into(), "light".into()),
                ("%name%".into(), "light1".into()),
            ],
        }],
        models: vec![Model {
            name: "lift1".into(),
            id: 1,
            current_key_time: 0.0,
            transform: identity,
            motion: Some(parse_motion(MOTION.as_bytes()).unwrap()),
        }],
        groups: vec![Group {
            name: "power".into(),
            id: 1,
            visible: true,
            locked: false,
            color: [255.0, 128.0, 0.0],
        }],
        sky: Sky {
            faces: ["LF", "RT", "UP", "DN", "FR", "BK"].map(|s| (true, format!("cloud_{s}"))),
            axis: [0.0, 0.0, 1.0],
            speed: 5.0,
            scale: 1.0,
        },
        compile: COMPILE.map(|(k, v)| (k.to_owned(), v.to_owned())).to_vec(),
        draw_scale: 1.0,
        lightmap_scale: 3.0,
        notes: Default::default(),
    }
}

fn error(text: &str) -> String {
    match EditableLevel::parse(text.as_bytes()) {
        Ok(_) => "no error".to_owned(),
        Err(e) => e.to_string(),
    }
}

#[test]
fn round_trip() {
    let level = level();
    let text = writers::editable(&level, MOTION);
    let read = EditableLevel::parse(text.as_bytes()).unwrap();
    assert_eq!(read, level);
    let simple = read.simple_brushes();
    assert_eq!(simple.len(), 4);
    assert_eq!(simple[1].0[0].name, "shell");
    assert_eq!(simple[1].1.name, "inner");
    assert_eq!(read.entities[0].classname(), "light");
    assert_eq!(read.entities[0].get("none"), None);
}

#[test]
fn newer_versions() {
    let mut level = level();
    level.version = Version(1, 34);
    level.variant_paths = Some(("actors".into(), "pawn.ini".into()));
    if let BrushKind::Faces(faces) = &mut level.brushes[1].kind {
        faces[0].texture.rotate = 22.5;
        faces[0].texture_lock = Some((level.models[0].transform, [1.0, 2.0, 3.0]));
    }
    let text = writers::editable(&level, MOTION);
    let mut read = EditableLevel::parse(text.as_bytes()).unwrap();
    // The writer gives faces without a texture lock an identity one.
    if let BrushKind::Faces(faces) = &mut read.brushes[1].kind {
        assert!(faces[1].texture_lock.is_some());
    }
    assert_eq!(read.variant_paths, level.variant_paths);
    assert_eq!(read.version, Version(1, 34));

    level = self::level();
    level.version = Version(1, 27);
    level.headers_dir.clear();
    level.sky.scale = 1.0;
    let text = writers::editable(&level, MOTION);
    assert_eq!(EditableLevel::parse(text.as_bytes()).unwrap(), level);
}

#[test]
fn reference_problems_are_warnings() {
    let mut level = level();
    level.brushes[2].model_id = 7;
    level.brushes[2].group_id = 9;
    level.models[0].motion = None;
    let mut text = writers::editable(&level, MOTION);
    text = text.replace("NumEntities 1", "NumEntities 2");
    let read = EditableLevel::parse(text.as_bytes()).unwrap();
    let w = read.notes.warnings.join("\n");
    assert!(w.contains("model 7, which does not exist"), "{w}");
    assert!(w.contains("group 9, which does not exist"), "{w}");
    assert!(
        w.contains("header says 2 entities, the list holds 1"),
        "{w}"
    );
}

#[test]
fn damaged_files_are_errors() {
    let good = writers::editable(&level(), MOTION);
    let cases = [
        ("3dtVersion 1.31", "3dtVersion 1.26", "not supported"),
        ("3dtVersion 1.31", "3dtVersion 2.0", "not supported"),
        ("3dtVersion 1.31", "3dtVersion x", "not a version"),
        (
            "\tType 2\n\tBrushFaces 6\n",
            "\tType 3\n\tBrushFaces 6\n",
            "brush type 3",
        ),
        ("BrushFaces 6", "BrushFaces 3", "at least 4 faces"),
        ("NumPoints 4", "NumPoints 2", "at least 3 points"),
        ("Brushlist 3", "Brushlist 999999", "cannot fit"),
        (
            "ModelId 1\n\tCurrentKeyTime",
            "ModelId 0\n\tCurrentKeyTime",
            "has id 0",
        ),
        ("\tMotion 1", "\tMotion 2", "Motion 2, expected 0 or 1"),
        ("Keys 2 1 0 0", "Keys 9 1 0 0", "motion of model \"lift1\""),
        (
            "CompileInfo\nFilename",
            "CompileInfo\nFile",
            "expected Filename",
        ),
        ("Vis 1", "Vis \"1\"", "Vis: expected a number"),
        ("DrawScale", "Drawscale", "ends before DrawScale"),
        ("Reflectivity 1.000000", "Reflectivity nan", "not a finite"),
    ];
    for (from, to, expected) in cases {
        assert!(good.contains(from), "{from}");
        let e = error(&good.replacen(from, to, 1));
        assert!(e.contains(expected), "{to}: {e}");
    }
    assert!(error(&format!("{good}extra")).contains("text follows LightmapScale"));
    assert!(error(&good[..good.len() / 2]).contains("ends"));
}

#[test]
fn deep_nesting_is_refused() {
    let mut text = String::from(
        "3dtVersion 1.31\nTextureLib \"\"\nHeadersDir \"\"\nNumEntities 0\nNumModels 0\nNumGroups 0\n",
    );
    for _ in 0..40 {
        text.push_str("Brushlist 1\nBrush \"g\" Flags 0 ModelId 0 GroupId 0 HullSize 1 Type 1\n");
    }
    text.push_str(&" ".repeat(4000));
    assert!(error(&text).contains("nested deeper than 32"));
}
