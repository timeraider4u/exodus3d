//! Writing files below the output folder, without touching the input.

use std::collections::HashSet;
use std::fs;
use std::path::{Component, Path, PathBuf};

use legacy_formats::RgbaImage;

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
        let bytes =
            encode_png(image).map_err(|e| OutputError(format!("cannot encode {name}.png: {e}")))?;
        self.write_file(dir, name, "png", &bytes)
    }

    /// Writes `bytes` as `<dir>/<name>.<extension>`, atomically. A name
    /// already used in this run, ignoring case, gets a number added.
    pub(crate) fn write_file(
        &mut self,
        dir: &Path,
        name: &str,
        extension: &str,
        bytes: &[u8],
    ) -> Result<Written, OutputError> {
        let base = safe_name(name);
        let mut renamed_from = None;
        let mut path = dir.join(format!("{base}.{extension}"));
        let mut n = 2u32;
        while self.used.contains(&key(&path)) {
            renamed_from.get_or_insert_with(|| format!("{base}.{extension}"));
            path = dir.join(format!("{base}-{n}.{extension}"));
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
        write_atomically(&path, bytes)?;
        self.used.insert(key(&path));
        Ok(Written { path, renamed_from })
    }
}

fn key(path: &Path) -> String {
    path.to_string_lossy().to_lowercase()
}

/// Writes to a temporary file next to `path` and renames it, so that a
/// failed run leaves no half-written file.
fn write_atomically(path: &Path, bytes: &[u8]) -> Result<(), OutputError> {
    let mut temporary = path.as_os_str().to_owned();
    temporary.push(".partial");
    let temporary = PathBuf::from(temporary);
    let result = fs::write(&temporary, bytes)
        .and_then(|()| fs::rename(&temporary, path))
        .map_err(|e| OutputError(format!("cannot write {}: {e}", path.display())));
    if result.is_err() {
        let _ = fs::remove_file(&temporary);
    }
    result
}

/// A PNG file in memory: RGB when every pixel is opaque, RGBA otherwise.
pub(crate) fn encode_png(image: &RgbaImage) -> Result<Vec<u8>, png::EncodingError> {
    let mut out = Vec::new();
    let mut encoder = png::Encoder::new(&mut out, image.width(), image.height());
    encoder.set_depth(png::BitDepth::Eight);
    let opaque = image.is_opaque();
    encoder.set_color(if opaque {
        png::ColorType::Rgb
    } else {
        png::ColorType::Rgba
    });
    let mut writer = encoder.write_header()?;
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
    writer.write_image_data(&data)?;
    writer.finish()?;
    Ok(out)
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

/// A file name made from untrusted text: ASCII letters, digits, `.`, `_` and
/// `-` are kept, anything else becomes `_`. Folder separators in library
/// names (`/`) are kept as separate, cleaned path parts.
pub(crate) fn safe_name(name: &str) -> String {
    name.split('/')
        .map(|part| {
            let cleaned: String = part
                .chars()
                .map(|c| {
                    if c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-') {
                        c
                    } else {
                        '_'
                    }
                })
                .collect();
            match cleaned.trim_matches('.') {
                "" => "_".to_owned(),
                _ => cleaned,
            }
        })
        .collect::<Vec<_>>()
        .join("/")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_cannot_escape_the_output_folder() {
        assert_eq!(safe_name("Wall1"), "Wall1");
        assert_eq!(safe_name("../../etc/passwd"), "_/_/etc/passwd");
        assert_eq!(safe_name(".."), "_");
        assert_eq!(safe_name("a b:c*?"), "a_b_c__");
        assert_eq!(safe_name(""), "_");
        assert_eq!(safe_name("ümlaut"), "_mlaut");
    }

    #[test]
    fn names_differing_only_in_case_get_a_number() {
        let base = std::env::temp_dir().join(format!("migrate-output-{}", std::process::id()));
        let input = base.join("in");
        fs::create_dir_all(input.join("Sub Dir")).unwrap();
        let mut output = Output::new(&base.join("out"), &input, Some(&input), false).unwrap();
        let dir = output.target_dir(&input.join("Sub Dir/file.bsp"));
        assert!(dir.ends_with("out/Sub_Dir"), "{}", dir.display());
        let first = output.write_file(&dir, "Wall", "png", b"1").unwrap();
        assert_eq!(first.renamed_from, None);
        let second = output.write_file(&dir, "WALL", "png", b"2").unwrap();
        assert_eq!(second.renamed_from.as_deref(), Some("WALL.png"));
        assert_eq!(second.file_name(), "WALL-2.png");
        assert_eq!(fs::read(&second.path).unwrap(), b"2");
        // A later run without --overwrite keeps what is there.
        let mut again = Output::new(&base.join("out"), &input, None, false).unwrap();
        let err = again.write_file(&dir, "Wall", "png", b"3").unwrap_err();
        assert!(err.0.contains("use --overwrite"), "{}", err.0);
        assert!(!dir.join("Wall.png.partial").exists());
        fs::remove_dir_all(&base).unwrap();
    }

    #[test]
    fn png_files_keep_alpha_only_when_needed() {
        let decode = |bytes: Vec<u8>| {
            let reader = png::Decoder::new(std::io::Cursor::new(bytes))
                .read_info()
                .unwrap();
            reader.info().color_type
        };
        let opaque = RgbaImage::from_pixels(1, 1, vec![1, 2, 3, 255]).unwrap();
        let clear = RgbaImage::from_pixels(1, 1, vec![1, 2, 3, 0]).unwrap();
        assert_eq!(decode(encode_png(&opaque).unwrap()), png::ColorType::Rgb);
        assert_eq!(decode(encode_png(&clear).unwrap()), png::ColorType::Rgba);
    }
}
