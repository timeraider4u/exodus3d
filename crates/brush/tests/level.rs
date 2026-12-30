//! Tests of the side file and of `Level`: a `.map` with its side file.

use brush::extras::{
    BrushExtras, EntityExtras, Extras, ExtrasError, FORMAT, FaceExtras, Group, Keys, Model, Motion,
    Path, Source, Transform, VERSION,
};
use brush::map::{MapBrush, MapEntity, MapFace, MapFile};
use brush::{Level, LevelError};

fn face(z: f64) -> MapFace {
    MapFace {
        points: [[0.0, 0.0, z], [0.0, 64.0, z], [64.0, 64.0, z]],
        texture: "base/top".to_owned(),
        u: [1.0, 0.0, 0.0],
        v: [0.0, -1.0, 0.0],
        shift: [0.0, 0.0],
        rotate: 0.0,
        scale: [1.0, 1.0],
    }
}

fn map() -> MapFile {
    let brush = MapBrush {
        faces: vec![face(64.0), face(0.0), face(32.0), face(16.0)],
    };
    MapFile {
        header: vec![" Game: Exodus3D".to_owned()],
        entities: vec![
            MapEntity {
                pairs: vec![("classname".to_owned(), "worldspawn".to_owned())],
                brushes: vec![brush],
            },
            MapEntity {
                pairs: vec![("classname".to_owned(), "light".to_owned())],
                brushes: Vec::new(),
            },
        ],
    }
}

fn extras(map: &MapFile) -> Extras {
    let brush = &map.entities[0].brushes[0];
    let face = FaceExtras {
        flags: 512,
        light: 300,
        mipmap_bias: 1.0,
        translucency: 0.0,
        reflectivity: 1.0,
        light_scale: [1.0, 1.0],
        cut_by: None,
    };
    Extras {
        format: FORMAT.to_owned(),
        version: VERSION,
        axes: "map axes".to_owned(),
        source: Source {
            version: "1.31".to_owned(),
            texture_lib: ".\\gedit.txl".to_owned(),
            headers_dir: String::new(),
            variant_paths: Some(("a".to_owned(), "b".to_owned())),
        },
        brushes: vec![BrushExtras {
            entity: 0,
            source: 0,
            name: "floor".to_owned(),
            flags: 1,
            flag_words: "solid".to_owned(),
            group: 0,
            hull_size: 16.0,
            fingerprint: brush::extras::fingerprint_text(brush.fingerprint()),
            faces: vec![Some(face.clone()), Some(face.clone()), Some(face), None],
        }],
        entities: vec![EntityExtras {
            entity: 1,
            style: 0,
            editor_flags: 0,
            group: 0,
        }],
        models: vec![Model {
            name: "lift1".to_owned(),
            id: 1,
            current_key_time: 0.0,
            transform: Transform {
                rotation: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
                translation: [2360.0, -0.0, -924.0],
            },
            motion: Some(Motion {
                name: String::new(),
                bone_names: Some(vec!["PathInfo".to_owned()]),
                events: vec![(4.010_000_228_881_836, "open".to_owned())],
                paths: vec![Path {
                    rotation: None,
                    translation: Some(Keys {
                        interpolation: 1,
                        looped: false,
                        keys: vec![
                            vec![0.0, 0.0, -0.0, 0.0],
                            vec![4.0, 0.0, 0.0, 340.340_454_101_562_5],
                        ],
                    }),
                }],
            }),
            locked: false,
            origin_locked: false,
        }],
        groups: vec![Group {
            name: "Default".to_owned(),
            id: 0,
            visible: true,
            locked: false,
            color: [255.0, 255.0, 255.0],
        }],
        sky_used: vec![true; 6],
        compile: vec![("Vis".to_owned(), "1".to_owned())],
        draw_scale: 1.0,
        lightmap_scale: 3.0,
    }
}

#[test]
fn side_file_reads_back_byte_for_byte() {
    let side = extras(&map());
    let text = side.write();
    assert!(text.ends_with("}\n"));
    // Keys in alphabetical order, numbers as f64.
    let axes = text.find("\"axes\"").unwrap();
    let brushes = text.find("\"brushes\"").unwrap();
    let version = text.rfind("\"version\": 1").unwrap();
    assert!(axes < brushes && brushes < version);
    assert!(text.contains("4.010000228881836"));
    assert!(text.contains("-0.0"));
    let read = Extras::read(&text).unwrap();
    assert_eq!(read, side);
    assert_eq!(read.write(), text);
}

#[test]
fn side_file_errors() {
    let mut side = extras(&map());
    side.version = VERSION + 1;
    let e = Extras::read(&side.write()).unwrap_err();
    assert!(matches!(e, ExtrasError::Format { .. }));
    assert!(e.to_string().contains("version 2"), "{e}");
    let e = Extras::read("{}").unwrap_err();
    assert!(e.to_string().contains("not valid"), "{e}");
    let huge = " ".repeat(brush::extras::MAX_EXTRAS_BYTES + 1);
    assert!(matches!(Extras::read(&huge), Err(ExtrasError::TooLarge)));
    assert!(ExtrasError::TooLarge.to_string().contains("larger than"));
}

#[test]
fn level_round_trip() {
    let map = map();
    let side = extras(&map);
    let (map_text, side_text) = (map.write(), side.write());
    let level = Level::read(&map_text, Some(&side_text)).unwrap();
    assert_eq!(level.write(), (map_text.clone(), Some(side_text)));
    assert!(level.changed_brushes().is_empty());

    let plain = Level::read(&map_text, None).unwrap();
    assert_eq!(plain.extras, None);
    assert!(plain.changed_brushes().is_empty());
    assert_eq!(plain.write(), (map_text, None));
}

#[test]
fn level_finds_brushes_changed_elsewhere() {
    let mut map = map();
    let side = extras(&map);
    map.entities[0].brushes[0].faces[0].texture = "base/other".to_owned();
    let level = Level::read(&map.write(), Some(&side.write())).unwrap();
    assert_eq!(level.changed_brushes(), vec![0]);
}

fn mismatch(map: &MapFile, side: &Extras) -> String {
    match Level::read(&map.write(), Some(&side.write())) {
        Err(LevelError::Mismatch(why)) => why,
        other => panic!("expected a mismatch, got {other:?}"),
    }
}

#[test]
fn level_refuses_a_side_file_of_another_map() {
    let map = map();
    let side = extras(&map);

    let mut more = map.clone();
    let copy = more.entities[0].brushes[0].clone();
    more.entities[1].brushes.push(copy);
    assert!(mismatch(&more, &side).contains("2 brushes, the side file 1"));

    let mut moved = side.clone();
    moved.brushes[0].entity = 1;
    assert!(mismatch(&map, &moved).contains("in entity 0"));

    let mut fewer = map.clone();
    fewer.entities[0].brushes[0].faces.pop();
    assert!(mismatch(&fewer, &side).contains("3 faces"));

    let mut far = side;
    far.entities[0].entity = 7;
    let why = mismatch(&map, &far);
    assert!(why.contains("entity 7"), "{why}");
    let e = Level::read(&map.write(), Some(&far.write())).unwrap_err();
    assert!(e.to_string().starts_with("the side file does not fit"));
}

#[test]
fn level_errors_name_the_file() {
    let e = Level::read("}", None).unwrap_err();
    assert!(matches!(e, LevelError::Map(_)));
    assert!(e.to_string().starts_with("the .map file: line 1"), "{e}");
    let e = Level::read("", Some("[]")).unwrap_err();
    assert!(matches!(e, LevelError::Extras(_)));
    assert!(e.to_string().contains("side file"), "{e}");
}
