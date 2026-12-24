//! The level writer on variants of the writers' small level.

use legacy_formats::bsp::{Level, surface};
use legacy_formats::writers;
use serde_json::Value;

use super::*;

/// The model motions chunk with one motion for `model`, whose path is
/// `path` (spec 4.19, 5.10).
fn motions(model: u32, paths: &[&str]) -> String {
    format!(
        "Genesis_Motion_File v1.0\nNumMotions 1\nModelNum {model}\nMOTN 0.F0\nNameID lift\n\
MaintainNames 1\nPathCount {n}\nNameChecksum 0\nEvents 0\nNameArray 0\nPathArray {n}\n{body}",
        n = paths.len(),
        body = paths.concat()
    )
}

const HERMITE: &str = "PATH 0.F2\nRotation 0 0\nTranslation 1 1\nKeys 3 1 0 0\n\
0 0 0 0\n1 0 64 0\n2 0 0 0\n";

/// A path with one rotation channel of interpolation `code`.
fn rotation(code: u32, keys: &str) -> String {
    format!("PATH 0.F2\nRotation 1 {code}\nKeys 3 {code} 0 0\n{keys}Translation 0 0\n")
}

/// Writes `level` and returns the JSON document and the notes.
fn write(level: &Level) -> (Value, DecodeNotes) {
    let mut notes = DecodeNotes::default();
    let glb = write_level(level, 0.01, &mut notes).unwrap();
    let length = u32::from_le_bytes(glb[12..16].try_into().unwrap()) as usize;
    let json = serde_json::from_slice(&glb[20..20 + length]).unwrap();
    (json, notes)
}

fn level_with(motion_text: Option<&str>) -> Level {
    Level::parse(&writers::level(motion_text)).unwrap()
}

fn warnings(notes: &DecodeNotes) -> String {
    notes.warnings.join("\n")
}

/// The interpolation of each sampler of the first animation.
fn interpolations(json: &Value) -> Vec<String> {
    json["animations"][0]["samplers"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["interpolation"].as_str().unwrap_or("LINEAR").to_owned())
        .collect()
}

#[test]
fn the_small_level_has_its_parts() {
    let (json, notes) = write(&level_with(None));
    let names: Vec<&str> = json["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|n| n["name"].as_str())
        .collect();
    assert_eq!(names, ["world", "door", "light", "start", "level"]);
    // Light 200 at 0.01 m per unit: range 2 m (spec 4.17).
    let light = &json["extensions"]["KHR_lights_punctual"]["lights"][0];
    assert_eq!(light["range"], 2.0);
    assert_eq!(light["intensity"], 1200.0);
    assert!((light["color"][1].as_f64().unwrap() - 128.0 / 255.0).abs() < 1e-6);
    assert_eq!(json["materials"][1]["alphaMode"], "BLEND");
    let classes = &json["scenes"][0]["extras"]["classes"]["PlayerStart"][0];
    assert_eq!(classes["name"], "origin");
    assert_eq!(classes["type"], "point");
    assert_eq!(interpolations(&json), ["LINEAR", "LINEAR"]);
    assert!(notes.warnings.is_empty(), "{}", warnings(&notes));
    assert!(
        notes
            .dropped
            .iter()
            .any(|d| d.contains("lightmaps of 1 faces"))
    );
}

#[test]
fn sky_faces_are_left_out_and_opaque_cut_outs_are_masks() {
    let mut level = level_with(None);
    level.surfaces[0].flags |= surface::SKY;
    level.surfaces[1].opacity = 255.0;
    let (json, notes) = write(&level);
    assert!(notes.dropped.iter().any(|d| d.starts_with("1 sky faces")));
    // The world's only face is sky, so the world node has no mesh.
    assert!(json["nodes"][0].get("mesh").is_none());
    assert_eq!(json["materials"].as_array().unwrap().len(), 1);
    assert_eq!(json["materials"][0]["alphaMode"], "MASK");
    assert_eq!(json["materials"][0]["alphaCutoff"], 0.5);
}

#[test]
fn entities_without_names_origins_or_light_values() {
    let mut level = level_with(None);
    level.entities[1].pairs.retain(|(k, _)| k != "%name%");
    level.entities[2].pairs.retain(|(k, _)| k == "classname");
    for (k, v) in &mut level.entities[3].pairs {
        if k == "origin" {
            *v = "here".to_owned();
        }
    }
    level.entities[3].pairs.retain(|(k, _)| k != "%name%");
    let (json, notes) = write(&level);
    assert_eq!(json["nodes"][1]["name"], "model 1");
    // Default light 300 and white (spec 4.17 gives no default; see entities.rs).
    let light = &json["extensions"]["KHR_lights_punctual"]["lights"][0];
    assert_eq!(light["range"], 3.0);
    assert_eq!(light["color"], serde_json::json!([1.0, 1.0, 1.0]));
    assert_eq!(json["nodes"][3]["name"], "PlayerStart");
    assert!(warnings(&notes).contains("1 entities have an origin that cannot be read"));
}

#[test]
fn levels_without_lights_have_no_light_extension() {
    let mut level = level_with(None);
    level.entities.remove(2);
    let (json, _) = write(&level);
    assert!(json.get("extensions").is_none());
    assert!(json.get("extensionsUsed").is_none());
}

#[test]
fn every_interpolation_becomes_a_gltf_sampler() {
    let linear = HERMITE.replace("Keys 3 1 0 0", "Keys 3 0 0 0");
    let (json, _) = write(&level_with(Some(&motions(1, &[&linear]))));
    assert_eq!(interpolations(&json), ["LINEAR"]);

    // Hermite curves are sampled at 30 frames per second, keys included.
    let zero = HERMITE.replace("Keys 3 1 0 0", "Keys 3 2 0 0");
    let (json, _) = write(&level_with(Some(&motions(1, &[&zero]))));
    assert_eq!(interpolations(&json), ["LINEAR"]);
    let input = json["animations"][0]["samplers"][0]["input"]
        .as_u64()
        .unwrap();
    assert_eq!(json["accessors"][input as usize]["count"], 61);

    let keys = "0 1 0 0 0\n1 0 1 0 0\n2 1 0 0 0\n";
    let (json, notes) = write(&level_with(Some(&motions(1, &[&rotation(0, keys)]))));
    assert_eq!(interpolations(&json), ["LINEAR"]);
    assert!(notes.warnings.is_empty(), "{}", warnings(&notes));

    // Squad is resampled at 30 frames per second: 61 keys over 2 s.
    let (json, _) = write(&level_with(Some(&motions(1, &[&rotation(2, keys)]))));
    let input = json["animations"][0]["samplers"][0]["input"]
        .as_u64()
        .unwrap();
    assert_eq!(json["accessors"][input as usize]["count"], 61);
}

#[test]
fn motion_problems_are_warnings() {
    let repeated = HERMITE.replace("1 0 64 0\n", "0 0 64 0\n");
    let (_, notes) = write(&level_with(Some(&motions(1, &[&repeated]))));
    assert!(warnings(&notes).contains("1 motion keys repeat the time"));

    let (json, notes) = write(&level_with(Some(&motions(7, &[HERMITE]))));
    assert!(warnings(&notes).contains("model 7, which does not exist"));
    assert!(json.get("animations").is_none());

    let (json, notes) = write(&level_with(Some(&motions(1, &[HERMITE, HERMITE]))));
    assert!(warnings(&notes).contains("has 2 paths"));
    assert_eq!(json["animations"].as_array().unwrap().len(), 1);

    let still = "PATH 0.F2\nRotation 0 0\nTranslation 0 0\n";
    let (json, _) = write(&level_with(Some(&motions(1, &[still]))));
    assert!(json.get("animations").is_none());

    let (json, notes) = write(&level_with(Some("Genesis_Motion_File\nNumMotions 2\n")));
    assert!(warnings(&notes).contains("the model motions cannot be read"));
    assert!(json.get("animations").is_none());

    // An empty chunk has no motions and is no problem.
    let (_, notes) = write(&level_with(Some("\0\0")));
    assert!(notes.warnings.is_empty());
}

#[test]
fn files_that_are_not_levels_are_refused() {
    let dir = std::env::temp_dir().join(format!("migrate-levels-unit-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("lib.bsp");
    std::fs::write(&file, writers::container(&[], None)).unwrap();
    assert_eq!(
        convert(&file, 0.01).unwrap_err(),
        "this is not a compiled level"
    );
    let mut level = writers::level(None);
    level.extend([1, 2, 3]);
    std::fs::write(&file, level).unwrap();
    let (_, notes) = convert(&file, 0.01).unwrap();
    assert!(warnings(&notes).contains("3 bytes after the end chunk"));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn faces_without_area_take_their_plane_normal() {
    let mut level = level_with(None);
    // The door's four vertices on one line: no Newell normal. Its plane is
    // +Z, flipped.
    for (i, v) in level.vertices[4..8].iter_mut().enumerate() {
        *v = [i as f32, 0.0, 32.0];
    }
    level.faces[1].flipped = true;
    let (json, _) = write(&level);
    let door = json["nodes"][1]["mesh"].as_u64().unwrap() as usize;
    let normals = json["meshes"][door]["primitives"][0]["attributes"]["NORMAL"]
        .as_u64()
        .unwrap() as usize;
    assert_eq!(json["accessors"][normals]["count"], 4);
    let mut notes = DecodeNotes::default();
    let glb = write_level(&level, 0.01, &mut notes).unwrap();
    // The normal data is three floats per vertex: the plane's +Z negated.
    let minus_z: Vec<u8> = [-0.0f32, -0.0, -1.0]
        .iter()
        .flat_map(|v| v.to_le_bytes())
        .collect();
    assert!(glb.windows(12).any(|w| w == minus_z.as_slice()));
}
