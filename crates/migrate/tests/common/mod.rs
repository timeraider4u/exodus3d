//! Helpers shared by the integration tests.

#![allow(dead_code, reason = "each test file uses some of the helpers")]

use std::fs;
use std::path::{Path, PathBuf};

/// A fresh, empty folder under the system's temporary folder, named after
/// the test file, the process and `name`, so that test files running at
/// the same time never share one.
pub(crate) fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "migrate-{}-{}-{name}",
        env!("CARGO_CRATE_NAME"),
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

/// Width, height and colour type of a PNG file.
pub(crate) fn png_info(path: &Path) -> (u32, u32, png::ColorType) {
    let decoder = png::Decoder::new(std::io::BufReader::new(fs::File::open(path).unwrap()));
    let reader = decoder.read_info().unwrap();
    let info = reader.info();
    (info.width, info.height, info.color_type)
}

/// Width and height of a PNG file.
pub(crate) fn png_size(path: &Path) -> (u32, u32) {
    let (width, height, _) = png_info(path);
    (width, height)
}
