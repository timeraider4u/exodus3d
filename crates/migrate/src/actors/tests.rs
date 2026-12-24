//! The actor writer on small actors built in memory.

use legacy_formats::actor::{Bone, Material, Normal, Transform, Triangle, Vertex};
use legacy_formats::motion::{KeyList, Path, RotationInterpolation, TranslationInterpolation};
use legacy_formats::writers;
use serde_json::Value;

use super::*;

const IDENTITY: [[f32; 3]; 3] = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
/// A quarter turn about Z: X becomes Y (spec 5.8).
const QUARTER_Z: [[f32; 3]; 3] = [[0.0, -1.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0]];

fn bone(name: &str, parent: Option<u16>, rotation: [[f32; 3]; 3], translation: [f32; 3]) -> Bone {
    Bone {
        name: name.to_owned(),
        min: [0.0; 3],
        max: [0.0; 3],
        attachment: Transform {
            rotation,
            translation,
        },
        parent,
    }
}

/// A root at the origin and an arm 100 units along X, turned a quarter
/// about Z; one triangle on each bone; two materials, the first with a
/// bitmap.
fn body() -> Body {
    let vertex = |position, bone| Vertex {
        position,
        uv: [0.25, 0.75],
        level_mask: 1,
        bone,
    };
    let normal = |bone| Normal {
        normal: [0.0, 0.0, 2.0],
        level_mask: 1,
        bone,
    };
    Body {
        vertices: vec![
            vertex([0.0, 0.0, 0.0], 0),
            vertex([10.0, 0.0, 0.0], 0),
            vertex([0.0, 10.0, 0.0], 0),
            vertex([10.0, 0.0, 0.0], 1),
            vertex([0.0, 10.0, 0.0], 1),
        ],
        normals: vec![normal(0), normal(1)],
        bones: vec![
            bone("ROOT", None, IDENTITY, [0.0; 3]),
            bone("ARM", Some(0), QUARTER_Z, [100.0, 0.0, 0.0]),
        ],
        materials: vec![
            Material {
                name: "Skin".to_owned(),
                has_bitmap: true,
                color: [255.0, 255.0, 255.0],
            },
            Material {
                name: "Dark".to_owned(),
                has_bitmap: false,
                color: [0.0, 51.0, 300.0],
            },
        ],
        levels: vec![vec![
            Triangle {
                vertices: [0, 1, 2],
                normals: [0, 0, 0],
                material: 0,
            },
            Triangle {
                vertices: [0, 3, 4],
                normals: [0, 1, 1],
                material: 1,
            },
        ]],
        bitmaps: vec![(0, writers::bmp(1, 1, 24, &[], &[30, 20, 10], false))],
    }
}

/// A motion moving the arm 10 units along its parent's Y and turning the
/// root, with bone names.
fn motion() -> Motion {
    Motion {
        name: "Swing".to_owned(),
        maintain_names: true,
        name_checksum: 0,
        bone_names: Some(vec!["ARM".to_owned(), "ROOT".to_owned()]),
        events: vec![legacy_formats::motion::Event {
            time: 0.5,
            text: "whoosh".to_owned(),
        }],
        paths: vec![
            Path {
                rotation: None,
                translation: Some(KeyList {
                    interpolation: TranslationInterpolation::Linear,
                    looped: true,
                    times: vec![0.0, 1.0],
                    values: vec![[0.0; 3], [0.0, 10.0, 0.0]],
                }),
            },
            Path {
                rotation: Some(KeyList {
                    interpolation: RotationInterpolation::Slerp,
                    looped: false,
                    times: vec![0.0],
                    values: vec![[1.0, 0.0, 0.0, 0.0]],
                }),
                translation: None,
            },
        ],
    }
}

#[derive(Debug)]
struct Written {
    json: Value,
    bin: Vec<u8>,
    notes: DecodeNotes,
}

impl Written {
    /// The floats of accessor `index`.
    fn floats(&self, index: &Value) -> Vec<f32> {
        let a = &self.json["accessors"][index.as_u64().unwrap() as usize];
        let v = &self.json["bufferViews"][a["bufferView"].as_u64().unwrap() as usize];
        let start = v["byteOffset"].as_u64().unwrap_or(0) as usize;
        let length = v["byteLength"].as_u64().unwrap() as usize;
        self.bin[start..start + length]
            .as_chunks::<4>()
            .0
            .iter()
            .map(|c| f32::from_le_bytes(*c))
            .collect()
    }

    fn warnings(&self) -> String {
        self.notes.warnings.join("\n")
    }
}

fn write(body: Option<Body>, motions: Vec<Motion>) -> Result<Written, String> {
    let actor = Actor {
        body,
        motions,
        notes: DecodeNotes::default(),
    };
    let mut notes = DecodeNotes::default();
    let glb = write_actor(&actor, 0.01, &mut notes)?;
    let length = u32::from_le_bytes(glb[12..16].try_into().unwrap()) as usize;
    let json = serde_json::from_slice(&glb[20..20 + length]).unwrap();
    let bin = glb[20 + length + 8..].to_vec();
    Ok(Written { json, bin, notes })
}

fn close(a: &[f32], b: &[f32]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(x, y)| (x - y).abs() < 1e-5)
}

#[test]
fn bones_become_a_skinned_hierarchy() {
    let w = write(Some(body()), vec![motion()]).unwrap();
    let nodes = w.json["nodes"].as_array().unwrap();
    let names: Vec<&str> = nodes.iter().map(|n| n["name"].as_str().unwrap()).collect();
    assert_eq!(names, ["ROOT", "ARM", "body"]);
    assert_eq!(nodes[0]["children"], serde_json::json!([1]));
    assert!(close(
        &serde_json::from_value::<Vec<f32>>(nodes[1]["translation"].clone()).unwrap(),
        &[1.0, 0.0, 0.0]
    ));
    let s = std::f32::consts::FRAC_1_SQRT_2;
    let rotation: Vec<f32> = serde_json::from_value(nodes[1]["rotation"].clone()).unwrap();
    assert!(close(&rotation, &[0.0, 0.0, s, s]), "{rotation:?}");
    assert_eq!(nodes[2]["skin"], 0);
    assert_eq!(w.json["scenes"][0]["nodes"], serde_json::json!([2, 0]));

    let skin = &w.json["skins"][0];
    assert_eq!(skin["joints"], serde_json::json!([0, 1]));
    assert_eq!(skin["skeleton"], 0);
    // The arm's inverse bind matrix undoes "turn a quarter, then move 1 m
    // along X": its translation column is (0, 1, 0).
    let matrices = w.floats(&skin["inverseBindMatrices"]);
    assert!(close(&matrices[16..20], &[0.0, -1.0, 0.0, 0.0]));
    assert!(
        close(&matrices[28..32], &[0.0, 1.0, 0.0, 1.0]),
        "{:?}",
        &matrices[16..]
    );
    assert!(w.notes.is_empty(), "{:?}", w.notes);
}

#[test]
fn vertices_are_placed_in_the_rest_pose() {
    let w = write(Some(body()), vec![motion()]).unwrap();
    let primitives = w.json["meshes"][0]["primitives"].as_array().unwrap();
    assert_eq!(primitives.len(), 2);
    // The second triangle: vertex 0 on the root, vertices 3 and 4 on the
    // arm, so (10, 0, 0) turns to (0, 10, 0) and moves by 100 along X.
    let positions = w.floats(&primitives[1]["attributes"]["POSITION"]);
    assert!(
        close(&positions, &[0.0, 0.0, 0.0, 1.0, 0.1, 0.0, 0.9, 0.0, 0.0]),
        "{positions:?}"
    );
    let normals = w.floats(&primitives[1]["attributes"]["NORMAL"]);
    assert!(close(&normals[..3], &[0.0, 0.0, 1.0]));
    let uvs = w.floats(&primitives[0]["attributes"]["TEXCOORD_0"]);
    assert!(close(&uvs[..2], &[0.25, 0.75]));
    // The untextured material has no texture coordinates.
    assert!(primitives[1]["attributes"].get("TEXCOORD_0").is_none());
    assert!(primitives[1]["attributes"].get("JOINTS_0").is_some());

    let materials = w.json["materials"].as_array().unwrap();
    assert_eq!(materials[0]["name"], "Skin");
    assert_eq!(
        materials[0]["pbrMetallicRoughness"]["baseColorTexture"]["index"],
        0
    );
    let dark: Vec<f32> =
        serde_json::from_value(materials[1]["pbrMetallicRoughness"]["baseColorFactor"].clone())
            .unwrap();
    assert!(close(&dark, &[0.0, 0.2, 1.0, 1.0]));
    assert_eq!(w.json["images"][0]["mimeType"], "image/png");
}

#[test]
fn motions_become_animations_of_the_bones() {
    let w = write(Some(body()), vec![motion()]).unwrap();
    let animation = &w.json["animations"][0];
    assert_eq!(animation["name"], "Swing");
    assert_eq!(animation["extras"]["looped"], true);
    assert_eq!(animation["extras"]["events"][0]["text"], "whoosh");
    let channels = animation["channels"].as_array().unwrap();
    assert_eq!(channels.len(), 2);
    assert_eq!(channels[0]["target"]["node"], 1);
    assert_eq!(channels[0]["target"]["path"], "translation");
    assert_eq!(channels[1]["target"]["node"], 0);
    // The arm's key (0, 10, 0) is turned by its attachment and moved:
    // A(key) = (−10, 0, 0) + (100, 0, 0), so 0.9 m along X at the end.
    let sampler = &animation["samplers"][0];
    let output = w.floats(&sampler["output"]);
    assert!(
        close(&output[output.len() - 3..], &[0.9, 0.0, 0.0]),
        "{output:?}"
    );
    assert!(close(&output[..3], &[1.0, 0.0, 0.0]));
    assert_eq!(sampler["interpolation"], "LINEAR");
    let times = w.floats(&sampler["input"]);
    assert_eq!(times, [0.0, 1.0]);
}

#[test]
fn motions_that_do_not_fit_the_body_are_left_out() {
    let mut nameless = motion();
    nameless.bone_names = None;
    nameless.name_checksum = 1;
    let mut stranger = motion();
    stranger.name = String::new();
    stranger.bone_names = Some(vec!["LEG".to_owned(), "ROOT".to_owned()]);
    let mut still = motion();
    still.name = "Still".to_owned();
    still.paths = vec![Path::default(), Path::default()];
    let w = write(Some(body()), vec![nameless, stranger, still]).unwrap();
    let warnings = w.warnings();
    assert!(warnings.contains("checksum does not match"), "{warnings}");
    assert!(
        warnings.contains("\"motion 1\": 1 paths name bones"),
        "{warnings}"
    );
    assert!(warnings.contains("\"Still\" moves no bone"), "{warnings}");
    let animations = w.json["animations"].as_array().unwrap();
    assert_eq!(animations.len(), 1);
    assert_eq!(animations[0]["name"], "motion 1");

    // Without names but with the body's checksum, paths go in bone order.
    let mut ordered = motion();
    ordered.bone_names = None;
    ordered.name_checksum =
        legacy_formats::motion::name_checksum(&["ROOT".to_owned(), "ARM".to_owned()]);
    let w = write(Some(body()), vec![ordered]).unwrap();
    assert_eq!(w.json["animations"][0]["channels"][0]["target"]["node"], 0);
}

#[test]
fn body_problems_are_notes_or_errors() {
    assert!(write(None, vec![motion()]).unwrap_err().contains("no body"));

    let mut b = body();
    b.levels.push(Vec::new());
    b.bones[1].attachment.rotation = [[2.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
    b.normals[1].normal = [0.0; 3];
    b.normals[0].bone = 1;
    b.bitmaps[0].1 = b"BMbroken".to_vec();
    let w = write(Some(b), Vec::new()).unwrap();
    let warnings = w.warnings();
    assert!(
        warnings.contains("1 bone attachments are not pure rotations"),
        "{warnings}"
    );
    assert!(
        warnings.contains("2 corners have a zero normal"),
        "{warnings}"
    );
    assert!(
        warnings.contains("4 corners have a normal on another bone"),
        "{warnings}"
    );
    assert!(warnings.contains("cannot be read"), "{warnings}");
    assert!(w.notes.dropped[0].contains("detail levels 1 to 1"));

    let mut b = body();
    b.bitmaps.clear();
    b.levels[0].truncate(1);
    let w = write(Some(b), Vec::new()).unwrap();
    assert!(w.warnings().contains("\"Bitmaps\" has none for it"));
    assert!(w.json.get("animations").is_none());

    // A native bitmap is read too.
    let mut b = body();
    b.bitmaps[0].1 = writers::native_bitmap(&writers::NativeBitmap {
        width: 4,
        height: 4,
        format: 1,
        pixels: &[0; 16],
        palette: Some(&[[10, 20, 30, 0]]),
        color_key: None,
        alpha: None,
    });
    let w = write(Some(b), Vec::new()).unwrap();
    assert!(w.notes.is_empty(), "{:?}", w.notes);
    assert_eq!(w.json["images"].as_array().unwrap().len(), 1);

    let mut b = body();
    b.levels = vec![Vec::new()];
    let w = write(Some(b), Vec::new()).unwrap();
    assert!(w.warnings().contains("no triangles"));
    assert!(w.json.get("meshes").is_none() && w.json.get("skins").is_none());
}
