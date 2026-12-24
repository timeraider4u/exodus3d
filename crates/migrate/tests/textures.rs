//! `migrate textures` run as a program on files the writers make.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use legacy_formats::writers::{self, Member, NativeBitmap};

/// A fresh folder under the system's temporary folder.
fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("migrate-test-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn migrate(args: &[&Path]) -> Output {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_migrate"));
    cmd.arg("textures");
    cmd.args(args);
    cmd.output().unwrap()
}

fn png_size(path: &Path) -> (u32, u32, png::ColorType) {
    let decoder = png::Decoder::new(std::io::BufReader::new(fs::File::open(path).unwrap()));
    let reader = decoder.read_info().unwrap();
    let info = reader.info();
    (info.width, info.height, info.color_type)
}

fn bitmap() -> Vec<u8> {
    writers::native_bitmap(&NativeBitmap {
        width: 4,
        height: 4,
        format: 1,
        pixels: &[0; 16],
        palette: Some(&[[10, 20, 30, 0]]),
        color_key: None,
        alpha: None,
    })
}

#[test]
fn converts_a_folder_and_reports_each_image() {
    let root = scratch("folder");
    let input = root.join("in");
    let out = root.join("out");
    fs::create_dir_all(input.join("sub")).unwrap();
    let b = bitmap();
    fs::write(
        input.join("lib.txl"),
        writers::container(
            &[
                Member {
                    name: "Wall1",
                    data: &b,
                },
                Member {
                    name: "../evil",
                    data: &b,
                },
            ],
            None,
        ),
    )
    .unwrap();
    fs::write(
        input.join("sub/plain.bmp"),
        writers::bmp(2, 2, 24, &[], &[0; 12], false),
    )
    .unwrap();
    fs::write(input.join("sound.wav"), b"RIFF....").unwrap();

    let result = migrate(&[&input, Path::new("-o"), &out]);
    let report = String::from_utf8_lossy(&result.stdout);
    assert!(result.status.success(), "{report}");
    assert_eq!(
        png_size(&out.join("lib/Wall1.png")),
        (4, 4, png::ColorType::Rgb)
    );
    // A member name cannot leave the output folder.
    assert!(out.join("lib/_/evil.png").exists());
    assert!(out.join("sub/plain.png").exists());
    assert!(
        report.contains("| texture library entries (.txl) | 2 | 0 | 0 |"),
        "{report}"
    );
    assert!(
        report.contains("Not texture files, left alone: 1 (1 .wav)"),
        "{report}"
    );
    let _ = fs::remove_dir_all(root);
}

#[test]
fn alpha_masks_are_paired_by_name() {
    let root = scratch("masks");
    let input = root.join("in");
    let out = root.join("out");
    fs::create_dir_all(&input).unwrap();
    let grey: Vec<[u8; 3]> = (0..=255).map(|v| [v, v, v]).collect();
    fs::write(
        input.join("Fire.BMP"),
        writers::bmp(2, 1, 24, &[], &[0, 0, 255, 0, 0, 255], false),
    )
    .unwrap();
    fs::write(
        input.join("a_fire.bmp"),
        writers::bmp(2, 1, 8, &grey, &[0, 255], false),
    )
    .unwrap();

    let result = migrate(&[&input, Path::new("-o"), &out]);
    assert!(result.status.success());
    assert_eq!(
        png_size(&out.join("Fire.png")),
        (2, 1, png::ColorType::Rgba)
    );
    assert!(!out.join("a_fire.png").exists());

    // Without pairing, both are plain images.
    let out2 = root.join("out2");
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_migrate"));
    let result = cmd
        .args(["textures", "--no-alpha-masks", "-o"])
        .arg(&out2)
        .arg(&input)
        .output()
        .unwrap();
    assert!(result.status.success());
    assert!(out2.join("a_fire.png").exists());
    let _ = fs::remove_dir_all(root);
}

#[test]
fn never_writes_into_the_input_folder() {
    let root = scratch("inside");
    fs::write(
        root.join("x.bmp"),
        writers::bmp(1, 1, 24, &[], &[0; 3], false),
    )
    .unwrap();
    let result = migrate(&[&root, Path::new("-o"), &root.join("out")]);
    assert!(!result.status.success());
    assert!(String::from_utf8_lossy(&result.stderr).contains("inside the input folder"));
    assert!(!root.join("out").exists());
    let _ = fs::remove_dir_all(root);
}

#[test]
fn existing_files_are_kept_unless_overwrite_is_given() {
    let root = scratch("overwrite");
    let input = root.join("x.bmp");
    let out = root.join("out");
    fs::write(&input, writers::bmp(1, 1, 24, &[], &[0; 3], false)).unwrap();
    assert!(migrate(&[&input, Path::new("-o"), &out]).status.success());
    let again = migrate(&[&input, Path::new("-o"), &out]);
    assert!(!again.status.success());
    assert!(String::from_utf8_lossy(&again.stdout).contains("--overwrite"));
    assert!(
        migrate(&[&input, Path::new("-o"), &out, Path::new("--overwrite")])
            .status
            .success()
    );
    let _ = fs::remove_dir_all(root);
}

#[test]
fn damaged_files_fail_with_a_reason() {
    let root = scratch("damaged");
    let input = root.join("in");
    fs::create_dir_all(&input).unwrap();
    let mut bad = writers::bmp(4, 4, 24, &[], &[0; 48], false);
    bad.truncate(60);
    fs::write(input.join("cut.bmp"), bad).unwrap();
    fs::write(
        input.join("ok.bmp"),
        writers::bmp(1, 1, 24, &[], &[0; 3], false),
    )
    .unwrap();
    let result = migrate(&[&input, Path::new("-o"), &root.join("out")]);
    let report = String::from_utf8_lossy(&result.stdout);
    assert!(!result.status.success());
    assert!(report.contains("FAIL cut.bmp:"), "{report}");
    assert!(
        report.contains("| Windows bitmaps (.bmp) | 1 | 0 | 1 |"),
        "{report}"
    );
    let _ = fs::remove_dir_all(root);
}
