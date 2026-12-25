//! `migrate maps` run as a program on editable levels the writers make.

use std::fs;
use std::process::Command;

use legacy_formats::DecodeNotes;
use legacy_formats::editable::{Brush, BrushKind, EditableLevel, Face, Sky, TexInfo, Version};
use legacy_formats::writers::{self, Member, NativeBitmap};

mod common;

use common::scratch;

const COMPILE: [&str; 23] = [
    "Filename",
    "Vis",
    "Light",
    "Bsp",
    "Preview",
    "MinLight",
    "SuppressHidden",
    "EntitiesOnly",
    "VisDetail",
    "Verbose",
    "ExtraSamples",
    "LightScale",
    "Radiosity",
    "NumBounce",
    "PatchSize",
    "FastPatch",
    "ReflectScale",
    "MinLight",
    "VisVerbose",
    "FullVis",
    "SortPortals",
    "BspVerbose",
    "EntityVerbose",
];

/// A level with one box of `size`, textured "rock", in the old axes.
fn level_file(size: f32) -> String {
    let (a, b) = (0.0, size);
    let quads = [
        [[b, b, a], [b, b, b], [a, b, b], [a, b, a]],
        [[a, a, a], [a, a, b], [b, a, b], [b, a, a]],
        [[b, a, a], [b, a, b], [b, b, b], [b, b, a]],
        [[a, b, a], [a, b, b], [a, a, b], [a, a, a]],
        [[a, a, b], [a, b, b], [b, b, b], [b, a, b]],
        [[b, a, a], [b, b, a], [a, b, a], [a, a, a]],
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
                shift: [0.0, 0.0],
                scale: [1.0, 1.0],
                name: "rock".into(),
            },
            light_scale: [1.0, 1.0],
            texture_lock: None,
        })
        .collect();
    let level = EditableLevel {
        version: Version(1, 31),
        texture_lib: ".\\gedit.txl".into(),
        headers_dir: String::new(),
        variant_paths: None,
        brushes: vec![Brush {
            name: "box".into(),
            flags: 1,
            model_id: 0,
            group_id: 0,
            hull_size: 16.0,
            kind: BrushKind::Faces(faces),
        }],
        entities: Vec::new(),
        models: Vec::new(),
        groups: Vec::new(),
        sky: Sky {
            faces: Default::default(),
            axis: [0.0, 1.0, 0.0],
            speed: 0.0,
            scale: 1.0,
        },
        // Spec 6.11: the second MinLight is a colour.
        compile: COMPILE
            .iter()
            .enumerate()
            .map(|(i, k)| {
                (
                    k.to_string(),
                    if i == 17 {
                        "40 40 40".into()
                    } else {
                        "1".into()
                    },
                )
            })
            .collect(),
        draw_scale: 1.0,
        lightmap_scale: 3.0,
        notes: DecodeNotes::default(),
    };
    writers::editable(&level, "")
}

fn library() -> Vec<u8> {
    let bitmap = writers::native_bitmap(&NativeBitmap {
        width: 4,
        height: 4,
        format: 1,
        pixels: &[0; 16],
        palette: Some(&[[10, 20, 30, 0]]),
        color_key: None,
        alpha: None,
    });
    writers::container(
        &[Member {
            name: "Rock",
            data: &bitmap,
        }],
        None,
    )
}

fn migrate(args: &[&std::ffi::OsStr]) -> (bool, String) {
    let result = Command::new(env!("CARGO_BIN_EXE_migrate"))
        .arg("maps")
        .args(args)
        .output()
        .unwrap();
    (
        result.status.success(),
        String::from_utf8_lossy(&result.stdout).into_owned(),
    )
}

#[test]
fn converts_levels_with_their_side_files() {
    let root = scratch("maps");
    let input = root.join("in");
    fs::create_dir_all(input.join("sub")).unwrap();
    fs::write(input.join("sub/arena.3dt"), level_file(64.0)).unwrap();
    fs::write(input.join("sub/gedit.txl"), library()).unwrap();
    fs::write(input.join("lonely.3dt"), level_file(32.0)).unwrap();
    let out = root.join("out");
    let (ok, report) = migrate(&[input.as_os_str(), "-o".as_ref(), out.as_os_str()]);
    assert!(ok, "{report}");
    assert!(report.contains("ok   sub/arena.3dt ->"), "{report}");
    assert!(report.contains("warn lonely.3dt ->"), "{report}");
    assert!(report.contains("texture library .\\gedit.txl:"), "{report}");
    assert!(
        report.contains("| editable levels (.3dt) | 1 | 1 | 0 |"),
        "{report}"
    );
    assert!(report.contains("1 .txl"), "{report}");
    let map = fs::read_to_string(out.join("sub/arena.map")).unwrap();
    assert!(
        map.contains(
            "( 64 -64 64 ) ( 0 -64 64 ) ( 64 0 64 ) gedit/Rock [ 1 0 0 0 ] [ 0 -1 0 0 ] 0 1 1"
        ),
        "{map}"
    );
    let lonely = fs::read_to_string(out.join("lonely.map")).unwrap();
    assert!(lonely.contains(" gedit/rock "));
    let extras: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(out.join("sub/arena.extras.json")).unwrap())
            .unwrap();
    assert_eq!(extras["brushes"][0]["name"], "box");
    // Rerunning keeps both files unless asked to replace them.
    let (ok, again) = migrate(&[input.as_os_str(), "-o".as_ref(), out.as_os_str()]);
    assert!(!ok && again.contains("already exists"), "{again}");
    fs::remove_file(out.join("lonely.map")).unwrap();
    let (ok, again) = migrate(&[
        input.join("lonely.3dt").as_os_str(),
        "-o".as_ref(),
        out.as_os_str(),
    ]);
    assert!(
        !ok && again.contains("lonely.extras.json already exists"),
        "{again}"
    );
    let (ok, again) = migrate(&[
        input.as_os_str(),
        "-o".as_ref(),
        out.as_os_str(),
        "--overwrite".as_ref(),
    ]);
    assert!(ok, "{again}");
}

#[test]
fn broken_and_other_files_fail() {
    let root = scratch("broken");
    let out = root.join("out");
    fs::write(root.join("broken.3dt"), "3dtVersion 1.31\nTextureLib").unwrap();
    let (ok, report) = migrate(&[
        root.join("broken.3dt").as_os_str(),
        "-o".as_ref(),
        out.as_os_str(),
    ]);
    assert!(!ok);
    assert!(report.contains("FAIL broken.3dt:"), "{report}");
    fs::write(root.join("level.bsp"), b"GBSP").unwrap();
    let (ok, report) = migrate(&[
        root.join("level.bsp").as_os_str(),
        "-o".as_ref(),
        out.as_os_str(),
    ]);
    assert!(!ok);
    assert!(report.contains("not an editable level (.3dt)"), "{report}");
}
