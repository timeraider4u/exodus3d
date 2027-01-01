use std::path::PathBuf;

use scene::Image;

use super::{Library, PREVIEW_PIXELS, scaled};

/// A folder of its own under the system's temporary folder, holding
/// `names` as small PNGs.
fn folder(test: &str, names: &[&str]) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("editor-library-{}-{test}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let image = Image {
        name: None,
        width: 2,
        height: 2,
        rgba: [200, 100, 50, 255].repeat(4),
    };
    let png = image.to_png().expect("encoded");
    for name in names {
        let path = dir.join(format!("{name}.png"));
        std::fs::create_dir_all(path.parent().expect("a folder")).expect("made");
        std::fs::write(path, &png).expect("written");
    }
    std::fs::create_dir_all(dir.join(".hidden")).expect("made");
    std::fs::write(dir.join(".hidden").join("x.png"), &png).expect("written");
    std::fs::write(dir.join("notes.txt"), "").expect("written");
    dir
}

#[test]
fn it_lists_the_pngs_by_the_names_faces_give_them() {
    let dir = folder("list", &["stone", "set/Rock", "set/deep/moss"]);
    let mut library = Library::default();
    library.follow(Some(&dir));
    assert_eq!(library.folder(), Some(dir.as_path()));
    assert_eq!(library.shown(), ["set/Rock", "set/deep/moss", "stone"]);
    library.filter = "ROCK".to_owned();
    assert_eq!(library.shown(), ["set/Rock"], "the filter ignores case");
    std::fs::write(dir.join("wood.png"), "").expect("written");
    library.follow(Some(&dir));
    library.filter.clear();
    assert_eq!(
        library.shown().len(),
        3,
        "the same folder is not listed again"
    );
    library.refresh();
    assert_eq!(library.shown().len(), 4, "Refresh lists it again");
    library.follow(None);
    assert!(library.shown().is_empty() && library.folder().is_none());
    std::fs::remove_dir_all(dir).expect("removed");
}

#[test]
fn previews_are_read_once_and_missing_ones_are_none() {
    let dir = folder("previews", &["stone"]);
    let ctx = egui::Context::default();
    let mut library = Library::default();
    assert!(library.preview(&ctx, "stone").is_none(), "nothing listed");
    library.follow(Some(&dir));
    let first = library.preview(&ctx, "stone").expect("read");
    assert_eq!(first.resolution(), [2, 2]);
    std::fs::remove_dir_all(&dir).expect("removed");
    let again = library.preview(&ctx, "stone").expect("kept");
    assert_eq!(again.id(), first.id());
    assert!(library.preview(&ctx, "gone").is_none());
}

#[test]
fn a_large_image_is_shrunk_to_the_preview_size() {
    let side = PREVIEW_PIXELS * 4;
    let mut rgba = Vec::new();
    for y in 0..side {
        for _ in 0..side {
            rgba.extend_from_slice(&[u8::from(y >= side / 2) * 255, 0, 0, 255]);
        }
    }
    let image = Image {
        name: None,
        width: side,
        height: side / 2,
        rgba: rgba[..(side * side * 2) as usize].to_vec(),
    };
    let small = scaled(&image, PREVIEW_PIXELS);
    let expected = PREVIEW_PIXELS as usize;
    assert_eq!(small.resolution(), [expected, expected / 2]);
    let empty = Image {
        name: None,
        width: 0,
        height: 0,
        rgba: Vec::new(),
    };
    assert_eq!(scaled(&empty, PREVIEW_PIXELS).resolution(), [1, 1]);
}

#[test]
fn a_missing_folder_lists_nothing_and_deep_folders_stop() {
    let mut library = Library::default();
    let missing = std::env::temp_dir().join("editor-library-missing-folder");
    library.follow(Some(&missing));
    assert!(library.shown().is_empty());
    let deep = (0..=super::MAX_DEPTH)
        .map(|i| format!("d{i}"))
        .collect::<Vec<_>>()
        .join("/");
    let dir = folder("deep", &["top", &format!("{deep}/bottom")]);
    library.follow(Some(&dir));
    assert_eq!(library.shown(), ["top"], "too deep to list");
    std::fs::remove_dir_all(dir).expect("removed");
}
