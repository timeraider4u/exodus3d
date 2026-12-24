//! `migrate actors` run as a program on actors the writers make.

use std::fs;
use std::process::Command;

use legacy_formats::actor::{Actor, Body, Bone, Material, Normal, Transform, Triangle, Vertex};
use legacy_formats::motion::{KeyList, Motion, Path, RotationInterpolation};
use legacy_formats::writers;

mod common;

use common::scratch;

/// A one-bone body with a triangle and an untextured material, and one
/// motion that turns the bone.
fn actor_file() -> Vec<u8> {
    let vertex = |position| Vertex {
        position,
        uv: [0.0; 2],
        level_mask: 1,
        bone: 0,
    };
    let body = Body {
        vertices: vec![
            vertex([0.0; 3]),
            vertex([1.0, 0.0, 0.0]),
            vertex([0.0, 1.0, 0.0]),
        ],
        normals: vec![Normal {
            normal: [0.0, 0.0, 1.0],
            level_mask: 1,
            bone: 0,
        }],
        bones: vec![Bone {
            name: "ROOT".to_owned(),
            min: [0.0; 3],
            max: [1.0, 1.0, 0.0],
            attachment: Transform {
                rotation: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
                translation: [0.0; 3],
            },
            parent: None,
        }],
        materials: vec![Material {
            name: "Plain".to_owned(),
            has_bitmap: false,
            color: [200.0, 200.0, 200.0],
        }],
        levels: vec![vec![Triangle {
            vertices: [0, 1, 2],
            normals: [0, 0, 0],
            material: 0,
        }]],
        bitmaps: Vec::new(),
    };
    let motion = Motion {
        name: "Spin".to_owned(),
        maintain_names: true,
        name_checksum: 0,
        bone_names: Some(vec!["ROOT".to_owned()]),
        events: Vec::new(),
        paths: vec![Path {
            rotation: Some(KeyList {
                interpolation: RotationInterpolation::Slerp,
                looped: true,
                times: vec![0.0, 1.0],
                values: vec![[1.0, 0.0, 0.0, 0.0], [0.0, 0.0, 0.0, 1.0]],
            }),
            translation: None,
        }],
    };
    let bytes = writers::actor(Some(&body), &[motion]);
    Actor::parse(&bytes).unwrap();
    bytes
}

fn migrate(args: &[&std::ffi::OsStr]) -> (bool, String) {
    let result = Command::new(env!("CARGO_BIN_EXE_migrate"))
        .arg("actors")
        .args(args)
        .output()
        .unwrap();
    (
        result.status.success(),
        String::from_utf8_lossy(&result.stdout).into_owned(),
    )
}

#[test]
fn converts_actors_and_reports_the_rest() {
    let root = scratch("actors");
    let input = root.join("in");
    fs::create_dir_all(input.join("sub")).unwrap();
    fs::write(input.join("sub/hero.act"), actor_file()).unwrap();
    fs::write(input.join("notes.txt"), b"hello").unwrap();
    let out = root.join("out");
    let (ok, report) = migrate(&[input.as_os_str(), "-o".as_ref(), out.as_os_str()]);
    assert!(ok, "{report}");
    assert!(report.contains("ok   sub/hero.act ->"), "{report}");
    assert!(report.contains("| actors (.act) | 1 | 0 | 0 |"), "{report}");
    assert!(
        report.contains("Other files, left alone: 1 (1 .txt)"),
        "{report}"
    );
    let glb = fs::read(out.join("sub/hero.glb")).unwrap();
    assert_eq!(&glb[..4], b"glTF");
    let length = u32::from_le_bytes(glb[12..16].try_into().unwrap()) as usize;
    let json: serde_json::Value = serde_json::from_slice(&glb[20..20 + length]).unwrap();
    assert_eq!(json["animations"][0]["name"], "Spin");
    assert_eq!(json["skins"][0]["joints"], serde_json::json!([0]));

    // Run again: the existing file is kept unless --overwrite is given.
    let (ok, again) = migrate(&[input.as_os_str(), "-o".as_ref(), out.as_os_str()]);
    assert!(!ok && again.contains("already exists"), "{again}");
    let (ok, again) = migrate(&[
        input.as_os_str(),
        "-o".as_ref(),
        out.as_os_str(),
        "--overwrite".as_ref(),
    ]);
    assert!(ok, "{again}");
    let _ = fs::remove_dir_all(root);
}

#[test]
fn broken_and_other_files_fail() {
    let root = scratch("actors-bad");
    fs::create_dir_all(&root).unwrap();
    let broken = root.join("broken.act");
    fs::write(&broken, b"VF00").unwrap();
    let text = root.join("notes.txt");
    fs::write(&text, b"hello").unwrap();
    let out = root.join("out");
    let (ok, report) = migrate(&[broken.as_os_str(), "-o".as_ref(), out.as_os_str()]);
    assert!(!ok);
    assert!(report.contains("FAIL broken.act:"), "{report}");
    let (ok, report) = migrate(&[text.as_os_str(), "-o".as_ref(), out.as_os_str()]);
    assert!(!ok);
    assert!(report.contains("not an actor (.act)"), "{report}");
    let (ok, _) = migrate(&[
        broken.as_os_str(),
        "-o".as_ref(),
        out.as_os_str(),
        "--scale".as_ref(),
        "-1".as_ref(),
    ]);
    assert!(!ok);
    let _ = fs::remove_dir_all(root);
}
