//! `migrate levels` run as a program on a level the writers make.

use std::fs;
use std::path::Path;
use std::process::Command;

use gltf_json as json;
use legacy_formats::writers;

mod common;

use common::scratch;

/// The JSON chunk of a `.glb` file, and the length of its binary chunk.
fn read_glb(path: &Path) -> (json::Root, usize) {
    let data = fs::read(path).unwrap();
    assert_eq!(&data[..4], b"glTF");
    assert_eq!(u32::from_le_bytes(data[4..8].try_into().unwrap()), 2);
    assert_eq!(
        u32::from_le_bytes(data[8..12].try_into().unwrap()) as usize,
        data.len()
    );
    let json_len = u32::from_le_bytes(data[12..16].try_into().unwrap()) as usize;
    assert_eq!(&data[16..20], b"JSON");
    let root: json::Root = serde_json::from_slice(&data[20..20 + json_len]).unwrap();
    let bin = &data[20 + json_len..];
    assert_eq!(&bin[4..8], b"BIN\0");
    (
        root,
        u32::from_le_bytes(bin[..4].try_into().unwrap()) as usize,
    )
}

#[test]
fn converts_a_level_to_glb() {
    let root = scratch("level");
    let input = root.join("arena.bsp");
    fs::write(&input, writers::level(None)).unwrap();
    let out = root.join("out");
    let result = Command::new(env!("CARGO_BIN_EXE_migrate"))
        .args(["levels"])
        .arg(&input)
        .arg("-o")
        .arg(&out)
        .output()
        .unwrap();
    let report = String::from_utf8_lossy(&result.stdout);
    assert!(result.status.success(), "{report}");
    assert!(
        report.contains("| compiled levels (.bsp) | 1 | 0 | 0 |"),
        "{report}"
    );

    let (gltf, bin_len) = read_glb(&out.join("arena.glb"));
    assert_eq!(gltf.buffers[0].byte_length.0 as usize, bin_len);
    assert_eq!(gltf.extensions_used, vec!["KHR_lights_punctual".to_owned()]);
    let names: Vec<&str> = gltf
        .nodes
        .iter()
        .filter_map(|n| n.name.as_deref())
        .collect();
    for wanted in ["world", "door", "light", "start", "level"] {
        assert!(names.contains(&wanted), "{names:?}");
    }
    // The door sits at its origin, scaled to metres.
    let door = gltf
        .nodes
        .iter()
        .find(|n| n.name.as_deref() == Some("door"))
        .unwrap();
    assert_eq!(door.translation, Some([0.0, 0.0, 0.32]));
    // An opaque floor and a see-through door (spec 4.7).
    assert_eq!(gltf.materials.len(), 2);
    let modes: Vec<String> = gltf
        .materials
        .iter()
        .map(|m| format!("{:?}", m.alpha_mode))
        .collect();
    assert!(modes.iter().any(|m| m.contains("Blend")), "{modes:?}");
    let lights = gltf
        .extensions
        .as_ref()
        .unwrap()
        .khr_lights_punctual
        .as_ref()
        .unwrap();
    assert_eq!(lights.lights.len(), 1);
    assert!((lights.lights[0].range.unwrap() - 2.0).abs() < 1e-6);
    assert_eq!(gltf.animations.len(), 1);
    assert_eq!(gltf.animations[0].channels.len(), 2);
    let extras = gltf.scenes[0].extras.as_ref().unwrap().get();
    assert!(extras.contains("\"PlayerStart\""), "{extras}");
    let _ = fs::remove_dir_all(root);
}

#[test]
fn other_files_are_refused_or_left_alone() {
    let root = scratch("other");
    let input = root.join("in");
    fs::create_dir_all(&input).unwrap();
    fs::write(input.join("notes.txt"), b"hello").unwrap();
    fs::write(input.join("broken.bsp"), b"GBSP").unwrap();
    let result = Command::new(env!("CARGO_BIN_EXE_migrate"))
        .args(["levels"])
        .arg(&input)
        .arg("-o")
        .arg(root.join("out"))
        .output()
        .unwrap();
    let report = String::from_utf8_lossy(&result.stdout);
    assert!(!result.status.success());
    assert!(report.contains("FAIL broken.bsp:"), "{report}");
    assert!(
        report.contains("Other files, left alone: 1 (1 .txt)"),
        "{report}"
    );
    let bad_scale = Command::new(env!("CARGO_BIN_EXE_migrate"))
        .args(["levels", "x.bsp", "-o"])
        .arg(root.join("out2"))
        .args(["--scale", "0"])
        .output()
        .unwrap();
    assert!(!bad_scale.status.success());

    // A single file that is not a level is a failure, not left alone.
    let single = Command::new(env!("CARGO_BIN_EXE_migrate"))
        .arg("levels")
        .arg(input.join("notes.txt"))
        .arg("-o")
        .arg(root.join("out3"))
        .output()
        .unwrap();
    let report = String::from_utf8_lossy(&single.stdout);
    assert!(!single.status.success());
    assert!(
        report.contains("FAIL notes.txt: not a compiled level (.bsp)"),
        "{report}"
    );
    let _ = fs::remove_dir_all(root);
}

#[test]
fn existing_files_are_kept() {
    let root = scratch("existing");
    let input = root.join("in");
    fs::create_dir_all(&input).unwrap();
    fs::write(input.join("small.bsp"), writers::level(None)).unwrap();
    let run = || {
        Command::new(env!("CARGO_BIN_EXE_migrate"))
            .arg("levels")
            .arg(&input)
            .arg("-o")
            .arg(root.join("out"))
            .output()
            .unwrap()
    };
    assert!(run().status.success());
    let again = run();
    let report = String::from_utf8_lossy(&again.stdout);
    assert!(!again.status.success());
    assert!(
        report.contains("already exists; use --overwrite"),
        "{report}"
    );
    let _ = fs::remove_dir_all(root);
}
