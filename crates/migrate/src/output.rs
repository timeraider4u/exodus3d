//! Writing PNG files below the output folder, without touching the input.

use std::collections::HashSet;
use std::fs;
use std::io::BufWriter;
use std::path::{Component, Path, PathBuf};

use legacy_formats::RgbaImage;

use crate::textures::safe_name;

/// Why a file could not be written.
#[derive(Debug)]
pub(crate) struct OutputError(pub(crate) String);

/// A file that was written.
#[derive(Debug)]
pub(crate) struct Written {
    /// Where it was written.
    pub(crate) path: PathBuf,
    /// The name it would have had, if that was already taken in this run.
    pub(crate) renamed_from: Option<String>,
}

impl Written {
    /// The file name of the written file.
    pub(crate) fn file_name(&self) -> String {
        self.path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default()
    }
}

/// The output folder of one run.
#[derive(Debug)]
pub(crate) struct Output {
    root: PathBuf,
    input_root: PathBuf,
    overwrite: bool,
    /// Lower-case paths written in this run, so that names differing only in
    /// case do not overwrite each other.
    used: HashSet<String>,
}

impl Output {
    /// Prepares `root`. Output folders mirror the folders below
    /// `input_root`. `root` must not lie inside `guarded`, the input folder
    /// being converted, so that the input is never written to.
    pub(crate) fn new(
        root: &Path,
        input_root: &Path,
        guarded: Option<&Path>,
        overwrite: bool,
    ) -> Result<Self, OutputError> {
        let absolute = absolute_path(root).map_err(OutputError)?;
        if let Some(input_root) = guarded.filter(|g| absolute.starts_with(g)) {
            return Err(OutputError(format!(
                "the output folder {} lies inside the input folder {}; choose a folder outside it, \
                 so that the original files stay untouched",
                absolute.display(),
                input_root.display()
            )));
        }
        fs::create_dir_all(&absolute)
            .map_err(|e| OutputError(format!("cannot create {}: {e}", absolute.display())))?;
        Ok(Self {
            root: absolute,
            input_root: input_root.to_path_buf(),
            overwrite,
            used: HashSet::new(),
        })
    }

    /// The output folder that mirrors the folder of an input file.
    pub(crate) fn target_dir(&self, input_file: &Path) -> PathBuf {
        let relative = input_file
            .parent()
            .and_then(|p| p.strip_prefix(&self.input_root).ok());
        let mut dir = self.root.clone();
        for part in relative.into_iter().flat_map(Path::components) {
            if let Component::Normal(name) = part {
                dir.push(safe_name(&name.to_string_lossy()));
            }
        }
        dir
    }

    /// Writes `image` as `<dir>/<name>.png`. `name` may contain `/` for
    /// folders; it is cleaned with [`safe_name`].
    pub(crate) fn write_png(
        &mut self,
        dir: &Path,
        name: &str,
        image: &RgbaImage,
    ) -> Result<Written, OutputError> {
        let base = safe_name(name);
        let mut renamed_from = None;
        let mut path = dir.join(format!("{base}.png"));
        let mut n = 2u32;
        while self.used.contains(&key(&path)) {
            renamed_from.get_or_insert_with(|| format!("{base}.png"));
            path = dir.join(format!("{base}-{n}.png"));
            n = n.saturating_add(1);
        }
        if !self.overwrite && path.exists() {
            return Err(OutputError(format!(
                "{} already exists; use --overwrite to replace it",
                path.display()
            )));
        }
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)
                .map_err(|e| OutputError(format!("cannot create {}: {e}", parent.display())))?;
        }
        write_atomically(&path, image)?;
        self.used.insert(key(&path));
        Ok(Written { path, renamed_from })
    }
}

fn key(path: &Path) -> String {
    path.to_string_lossy().to_lowercase()
}

/// Writes to a temporary file next to `path` and renames it, so that a
/// failed run leaves no half-written PNG.
fn write_atomically(path: &Path, image: &RgbaImage) -> Result<(), OutputError> {
    let temporary = path.with_extension("png.partial");
    let result = encode_png(&temporary, image).and_then(|()| {
        fs::rename(&temporary, path)
            .map_err(|e| OutputError(format!("cannot write {}: {e}", path.display())))
    });
    if result.is_err() {
        let _ = fs::remove_file(&temporary);
    }
    result
}

/// Writes RGB when every pixel is opaque, RGBA otherwise.
fn encode_png(path: &Path, image: &RgbaImage) -> Result<(), OutputError> {
    let fail =
        |e: &dyn std::fmt::Display| OutputError(format!("cannot write {}: {e}", path.display()));
    let file = fs::File::create(path).map_err(|e| fail(&e))?;
    let mut encoder = png::Encoder::new(BufWriter::new(file), image.width(), image.height());
    encoder.set_depth(png::BitDepth::Eight);
    let opaque = image.is_opaque();
    encoder.set_color(if opaque {
        png::ColorType::Rgb
    } else {
        png::ColorType::Rgba
    });
    let mut writer = encoder.write_header().map_err(|e| fail(&e))?;
    let data: Vec<u8> = if opaque {
        image
            .pixels()
            .as_chunks::<4>()
            .0
            .iter()
            .flat_map(|&[r, g, b, _]| [r, g, b])
            .collect()
    } else {
        image.pixels().to_vec()
    };
    writer.write_image_data(&data).map_err(|e| fail(&e))?;
    writer.finish().map_err(|e| fail(&e))
}

/// `path` made absolute, with symbolic links in its existing part resolved,
/// so that it can be compared with the canonical input folder.
fn absolute_path(path: &Path) -> Result<PathBuf, String> {
    let cwd =
        std::env::current_dir().map_err(|e| format!("cannot find the current folder: {e}"))?;
    let joined = cwd.join(path);
    let mut existing = joined.as_path();
    let mut rest = Vec::new();
    loop {
        if let Ok(canonical) = fs::canonicalize(existing) {
            let mut out = canonical;
            for part in rest.iter().rev() {
                out.push(part);
            }
            return Ok(out);
        }
        match (existing.parent(), existing.file_name()) {
            (Some(parent), Some(name)) => {
                rest.push(name.to_os_string());
                existing = parent;
            }
            _ => return Err(format!("cannot resolve {}", path.display())),
        }
    }
}
