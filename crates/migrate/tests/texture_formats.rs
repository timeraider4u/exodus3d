//! `migrate textures` on each kind of texture file, run as a program on
//! files the writers make.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

mod common;

use common::{png_size, scratch};
use legacy_formats::writers::{self, Member, NativeBitmap};

/// Runs `migrate textures <input> -o <root>/out <extra>` and returns
/// success and the report.
fn migrate(input: &Path, root: &Path, extra: &[&str]) -> (bool, String) {
    let result = Command::new(env!("CARGO_BIN_EXE_migrate"))
        .arg("textures")
        .arg(input)
        .arg("-o")
        .arg(root.join("out"))
        .args(extra)
        .output()
        .unwrap();
    let report = String::from_utf8_lossy(&result.stdout).into_owned();
    (result.status.success(), report)
}

/// A scratch folder with an empty `in` folder.
fn scratch_with_input(name: &str) -> PathBuf {
    let root = scratch(name);
    fs::create_dir_all(root.join("in")).unwrap();
    root
}

fn grey_palette() -> [[u8; 3]; 256] {
    std::array::from_fn(|i| [i as u8; 3])
}

#[test]
fn editor_files_convert() {
    let root = scratch_with_input("editor");
    let input = root.join("in");
    let palette = grey_palette();
    let red = [[255, 0, 0]];
    fs::write(
        input.join("old.lib"),
        writers::eegc(&[("brick", 2, 2, &red, &[0; 4])]),
    )
    .unwrap();
    fs::write(
        input.join("set.wad"),
        writers::wad2(&palette, &[("stone", 8, 8, &[7; 64])]),
    )
    .unwrap();
    let mut gfx = writers::gfx(&palette, 2, 1, &[1, 2]);
    gfx.extend([0; 3]);
    fs::write(input.join("logo.gfx"), gfx).unwrap();
    fs::write(input.join("fusion.pal"), palette.as_flattened()).unwrap();

    let (ok, report) = migrate(&input, &root, &[]);
    assert!(ok, "{report}");
    let out = root.join("out");
    assert_eq!(png_size(&out.join("old/brick.png")), (2, 2));
    assert_eq!(png_size(&out.join("set/stone.png")), (8, 8));
    assert_eq!(png_size(&out.join("logo.png")), (2, 1));
    assert_eq!(png_size(&out.join("fusion.png")), (128, 128));
    for row in [
        "| old library entries (EEGC) | 1 | 0 | 0 |",
        "| WAD2 textures | 1 | 0 | 0 |",
        "| editor images (.gfx) | 0 | 1 | 0 |",
        "| palettes (.pal) | 1 | 0 | 0 |",
    ] {
        assert!(report.contains(row), "{row} missing:\n{report}");
    }
    assert!(
        report.contains("3 bytes after the image are ignored"),
        "{report}"
    );
    assert!(report.contains("16 × 16 grid of swatches"), "{report}");
    let _ = fs::remove_dir_all(root);
}

#[test]
fn damaged_editor_files_fail_one_by_one() {
    let root = scratch_with_input("damaged-editor");
    let input = root.join("in");
    let palette = grey_palette();
    let mut eegc = writers::eegc(&[("brick", 2, 2, &[[1, 2, 3]], &[0; 4])]);
    eegc.truncate(40);
    fs::write(input.join("old.lib"), eegc).unwrap();
    let mut wad = writers::wad2(&palette, &[]);
    wad.truncate(20);
    fs::write(input.join("set.wad"), wad).unwrap();
    fs::write(input.join("logo.gfx"), [1, 2, 3]).unwrap();
    fs::write(input.join("short.pal"), [0; 700]).unwrap();
    let txl = writers::container(
        &[Member {
            name: "broken",
            data: b"GeBm",
        }],
        None,
    );
    fs::write(input.join("lib.txl"), txl).unwrap();
    fs::write(input.join("cut.txl"), b"VF00").unwrap();

    let (ok, report) = migrate(&input, &root, &[]);
    assert!(!ok);
    for line in [
        "FAIL old.lib:",
        "FAIL set.wad:",
        "FAIL logo.gfx:",
        "FAIL short.pal: invalid data at byte 0: a palette file has 768 bytes",
        "FAIL lib.txl:broken:",
        "FAIL cut.txl:",
    ] {
        assert!(report.contains(line), "{line} missing:\n{report}");
    }
    let _ = fs::remove_dir_all(root);
}

#[test]
fn native_bitmaps_and_other_containers() {
    let root = scratch_with_input("native");
    let input = root.join("in");
    let bitmap = writers::native_bitmap(&NativeBitmap {
        width: 2,
        height: 2,
        format: 1,
        pixels: &[0; 4],
        palette: Some(&[[10, 20, 30, 0]]),
        color_key: None,
        alpha: None,
    });
    fs::write(input.join("plain.bm"), &bitmap).unwrap();
    let actor = writers::container(
        &[Member {
            name: "Body",
            data: b"x",
        }],
        None,
    );
    fs::write(input.join("hero.act"), &actor).unwrap();

    let (ok, report) = migrate(&input, &root, &[]);
    assert!(ok, "{report}");
    assert_eq!(png_size(&root.join("out/plain.png")), (2, 2));
    assert!(
        report.contains("| native bitmaps (GeBm) | 1 | 0 | 0 |"),
        "{report}"
    );
    assert!(report.contains("left alone: 1 (1 .act)"), "{report}");

    // Named on its own, the actor is a failure with a reason.
    let (ok, report) = migrate(&input.join("hero.act"), &root, &["--overwrite"]);
    assert!(!ok);
    assert!(
        report.contains("actors are converted by `migrate actors`"),
        "{report}"
    );
    let (ok, report) = migrate(&root.join("in/missing.bmp"), &root, &[]);
    assert!(!ok && report.is_empty());
    let _ = fs::remove_dir_all(root);
}

#[test]
fn alpha_mask_problems_are_reported() {
    let root = scratch_with_input("masks");
    let input = root.join("in");
    let colour = writers::bmp(2, 2, 24, &[], &[50; 12], false);
    // Different size: the mask is not applied and converts on its own.
    fs::write(input.join("a.bmp"), &colour).unwrap();
    fs::write(
        input.join("A_a.bmp"),
        writers::bmp(1, 1, 24, &[], &[0; 3], false),
    )
    .unwrap();
    // Unreadable mask: the colour image stays opaque.
    fs::write(input.join("b.bmp"), &colour).unwrap();
    fs::write(input.join("A_b.bmp"), b"BM").unwrap();
    // Unreadable colour image: the mask converts on its own.
    fs::write(input.join("c.bmp"), b"BM\0\0\0\0").unwrap();
    fs::write(input.join("a_c.bmp"), &colour).unwrap();
    // A "colour image" that is no bitmap at all: the mask still converts.
    fs::write(input.join("e.bmp"), b"no").unwrap();
    fs::write(input.join("A_e.bmp"), &colour).unwrap();
    // A coloured mask: its brightness is used.
    fs::write(input.join("d.bmp"), &colour).unwrap();
    fs::write(
        input.join("A_d.bmp"),
        writers::bmp(2, 2, 24, &[], &[0, 0, 255].repeat(4), false),
    )
    .unwrap();

    let (ok, report) = migrate(&input, &root, &[]);
    assert!(!ok);
    for line in [
        "alpha mask A_a.bmp has a different size and was not applied",
        "ok   A_a.bmp ->",
        "alpha mask A_b.bmp could not be read, image left opaque",
        "FAIL A_b.bmp:",
        "FAIL c.bmp:",
        "ok   a_c.bmp ->",
        "ok   A_e.bmp ->",
        "alpha mask A_d.bmp is not grey in 4 pixels",
        "dropped: used as the alpha of its colour image",
    ] {
        assert!(report.contains(line), "{line} missing:\n{report}");
    }

    // Without masks, every file is an image of its own.
    let (_, report) = migrate(&input, &root, &["--overwrite", "--no-alpha-masks"]);
    assert!(report.contains("ok   A_d.bmp ->"), "{report}");
    assert!(!report.contains("alpha mask"), "{report}");
    let _ = fs::remove_dir_all(root);
}

#[test]
fn collection_details_are_reported() {
    let root = scratch_with_input("collections");
    let input = root.join("in");
    let palette = grey_palette();
    let mut eegc = writers::eegc(&[("brick", 2, 2, &[[1, 2, 3]], &[0; 4])]);
    eegc.extend([0; 6]);
    fs::write(input.join("old.lib"), eegc).unwrap();
    // The last directory entry's type byte, 20 bytes from the end, is set
    // to 0x42, which is neither a texture nor a palette.
    let mut wad = writers::wad2(&palette, &[("odd", 8, 8, &[1; 64])]);
    let at = wad.len() - 20;
    wad[at] = 0x42;
    fs::write(input.join("set.wad"), wad).unwrap();
    // Two library entries whose names differ only in case.
    let bitmap = writers::native_bitmap(&NativeBitmap {
        width: 1,
        height: 1,
        format: 2,
        pixels: &[9],
        palette: None,
        color_key: None,
        alpha: None,
    });
    let members = [
        Member {
            name: "Wall",
            data: &bitmap,
        },
        Member {
            name: "WALL",
            data: &bitmap,
        },
    ];
    fs::write(input.join("lib.txl"), writers::container(&members, None)).unwrap();

    let (ok, report) = migrate(&input, &root, &[]);
    assert!(!ok);
    for line in [
        "6 bytes after the library are ignored",
        "FAIL set.wad:odd: entry type 0x42 is neither a texture nor a palette",
        "was already used; written as \"",
    ] {
        assert!(report.contains(line), "{line} missing:\n{report}");
    }
    let _ = fs::remove_dir_all(root);
}

#[test]
fn write_and_read_failures_are_reported() {
    let root = scratch_with_input("write-failures");
    let input = root.join("in");
    let mut colour = writers::bmp(2, 2, 24, &[], &[50; 12], false);
    colour.extend([0; 3]);
    fs::write(input.join("a.bmp"), &colour).unwrap();
    fs::write(input.join("A_a.bmp"), &colour).unwrap();
    // a.png is already there, so the colour image cannot be written.
    fs::create_dir_all(root.join("out")).unwrap();
    fs::write(root.join("out/a.png"), b"keep").unwrap();

    let (ok, report) = migrate(&input, &root, &[]);
    assert!(!ok);
    assert!(report.contains("FAIL a.bmp:"), "{report}");
    assert!(
        report.contains("FAIL A_a.bmp: its colour image could not be written"),
        "{report}"
    );
    assert_eq!(fs::read(root.join("out/a.png")).unwrap(), b"keep");

    let (ok, report) = migrate(&input, &root, &["--overwrite"]);
    assert!(ok, "{report}");
    assert!(report.contains("3 bytes after the pixel data"), "{report}");
    let _ = fs::remove_dir_all(root);
}

#[cfg(unix)]
#[test]
fn unreadable_files_fail() {
    use std::os::unix::fs::PermissionsExt;
    let root = scratch_with_input("unreadable");
    let file = root.join("in/locked.bmp");
    fs::write(&file, writers::bmp(1, 1, 24, &[], &[0; 3], false)).unwrap();
    fs::set_permissions(&file, fs::Permissions::from_mode(0o000)).unwrap();
    // Someone allowed to read every file (root) would read this one too.
    if fs::read(&file).is_err() {
        let (ok, report) = migrate(&root.join("in"), &root, &[]);
        assert!(!ok);
        assert!(report.contains("FAIL locked.bmp: cannot read"), "{report}");
    }
    fs::set_permissions(&file, fs::Permissions::from_mode(0o600)).unwrap();
    let _ = fs::remove_dir_all(root);
}
