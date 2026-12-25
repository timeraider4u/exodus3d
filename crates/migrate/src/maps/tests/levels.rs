//! Whole levels and moving models through the map conversion.

use super::*;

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

fn entity(origin: [f32; 3], editor_flags: u32, pairs: &[(&str, &str)]) -> Entity {
    Entity {
        style: 0,
        origin,
        editor_flags,
        group_id: 0,
        pairs: pairs
            .iter()
            .map(|&(k, v)| (k.to_owned(), v.to_owned()))
            .collect(),
    }
}

/// A level with world, detail and lost-model brushes, a lift and three
/// entities, converted: the map text, the side file and the notes.
fn converted() -> (String, String, DecodeNotes) {
    let mut lvl = level(vec![
        cube("rock", 1, 0, [0.0; 3], [64.0; 3]),
        cube("detail", 9, 0, [100.0; 3], [116.0; 3]),
        cube("lift", 1, 1, [0.0, 50.0, 0.0], [16.0, 66.0, 16.0]),
        cube("lost", 1, 7, [200.0; 3], [216.0; 3]),
    ]);
    lvl.models.push(lift(1.0, false));
    lvl.entities.extend([
        entity(
            [1.0, 2.0, 3.0],
            4,
            &[("classname", "light"), ("origin", "1 2 3")],
        ),
        entity(
            [4.0, 5.0, 6.0],
            0,
            &[("classname", "thing"), ("note", "line\nbreak")],
        ),
        entity([0.0; 3], 0, &[("classname", "odd"), ("origin", "x")]),
    ]);
    if let BrushKind::Faces(faces) = &mut lvl.brushes[0].kind {
        faces[0].texture.name = "ROCK".into();
        faces[1].texture.scale = [0.0, 1.0];
        faces[2].texture.name = "two words".into();
    }
    let library = vec!["Rock".to_owned(), "detail".to_owned(), "lift".to_owned()];
    let mut notes = DecodeNotes::default();
    let (map, extras) = write_map(&lvl, Some(&library), &mut notes);
    (map, extras, notes)
}

#[test]
fn a_whole_level_becomes_map_text() {
    let (map, _, notes) = converted();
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
}

#[test]
fn a_whole_level_keeps_the_rest_in_its_side_file() {
    let (_, extras, _) = converted();
    let json: serde_json::Value = serde_json::from_str(&extras).unwrap();
    assert_eq!(json["format"], super::super::extras::FORMAT);
    assert_eq!(json["version"], super::super::extras::VERSION);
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
