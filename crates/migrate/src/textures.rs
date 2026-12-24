//! `migrate textures`: old texture files to PNG.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

use legacy_formats::bmp::Bmp;
use legacy_formats::editor::{EegcLibrary, Gfx, Wad2, palette_swatch, parse_palette};
use legacy_formats::gebm::{Bitmap, Format18};
use legacy_formats::txl::TextureLibrary;
use legacy_formats::{DecodeNotes, FileKind, RgbaImage};

use crate::output::{Output, OutputError};
use crate::report::{Format, Item, Report};

/// Files larger than this are not read: no texture sample comes near it.
const MAX_INPUT_BYTES: u64 = 256 * 1024 * 1024;

/// Settings for one run.
#[derive(Debug, Clone)]
pub(crate) struct Options {
    /// A file, or a folder searched recursively.
    pub(crate) input: PathBuf,
    /// Where PNG files are written.
    pub(crate) output: PathBuf,
    /// Replace PNG files that already exist.
    pub(crate) overwrite: bool,
    /// Use `A_<name>.bmp` as the alpha of `<name>.bmp` in the same folder.
    pub(crate) alpha_masks: bool,
    /// How to read pixel format 18 in texture libraries.
    pub(crate) format18: Format18,
}

/// A problem that stops the whole run before anything is converted.
#[derive(Debug)]
pub(crate) struct RunError(pub(crate) String);

/// Converts everything under `options.input`.
pub(crate) fn run(options: &Options) -> Result<Report, RunError> {
    let input = fs::canonicalize(&options.input)
        .map_err(|e| RunError(format!("cannot open {}: {e}", options.input.display())))?;
    let single_file = input.is_file();
    let root = if single_file {
        input.parent().map(Path::to_path_buf).unwrap_or_default()
    } else {
        input.clone()
    };
    // Only a converted folder is guarded: a single input file is never
    // written to, since only new `.png` files are created.
    let guarded = if single_file {
        None
    } else {
        Some(input.as_path())
    };
    let output = Output::new(&options.output, &root, guarded, options.overwrite)
        .map_err(|e| RunError(e.0))?;

    let files = if single_file {
        vec![input.clone()]
    } else {
        walk(&input)?
    };
    let mut converter = Converter {
        options,
        output,
        root,
        report: Report::default(),
    };
    let pairs = if options.alpha_masks {
        find_mask_pairs(&files)
    } else {
        HashMap::new()
    };
    let masks: HashSet<&PathBuf> = pairs.values().collect();

    for file in &files {
        if masks.contains(file) {
            continue; // converted together with its colour image
        }
        converter.convert_file(file, pairs.get(file), single_file);
    }
    Ok(converter.report)
}

struct Converter<'a> {
    options: &'a Options,
    output: Output,
    root: PathBuf,
    report: Report,
}

impl Converter<'_> {
    fn convert_file(&mut self, file: &Path, mask: Option<&PathBuf>, explicit: bool) {
        let source = self.relative(file);
        let data = match read_limited(file) {
            Ok(data) => data,
            Err(reason) => {
                self.report
                    .push(Item::failed(source, Format::Unknown, reason));
                return;
            }
        };
        let extension = file
            .extension()
            .map(|e| e.to_string_lossy().to_lowercase())
            .unwrap_or_default();
        let target_dir = self.output.target_dir(file);
        let stem = file
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default();
        match (FileKind::detect(&data), extension.as_str()) {
            (Some(FileKind::Container), "txl") => self.library(&source, &data, &target_dir.join(safe_name(&stem))),
            (Some(FileKind::Container), _) => self.not_texture(
                &source,
                explicit,
                "a container that is not a texture library (.txl); actors are converted in milestone 4",
            ),
            (Some(FileKind::NativeBitmap), _) => {
                let result = Bitmap::parse(&data)
                    .map_err(|e| e.to_string())
                    .and_then(|b| b.to_rgba(Format18::AsSpecified).map_err(|e| e.to_string()));
                self.write_one(source, Format::NativeBitmap, result, &target_dir, &stem);
            }
            (Some(FileKind::Bmp), _) => self.bmp(source, &data, mask, &target_dir, &stem),
            (Some(FileKind::EegcLibrary), _) => self.eegc(&source, &data, &target_dir.join(safe_name(&stem))),
            (Some(FileKind::Wad2), _) => self.wad2(&source, &data, &target_dir.join(safe_name(&stem))),
            (None, "gfx") => {
                let result = Gfx::parse(&data)
                    .and_then(|g| {
                        let mut notes = DecodeNotes::default();
                        if g.trailing_bytes > 0 {
                            notes.warnings.push(format!("{} bytes after the image are ignored", g.trailing_bytes));
                        }
                        g.to_rgba().map(|img| (img, notes))
                    })
                    .map_err(|e| e.to_string());
                self.write_one(source, Format::Gfx, result, &target_dir, &stem);
            }
            (None, "pal") => {
                let result = parse_palette(&data).and_then(|p| palette_swatch(&p)).map_err(|e| e.to_string()).map(|img| {
                    let notes = DecodeNotes {
                        warnings: Vec::new(),
                        dropped: vec!["written as a 16 × 16 grid of swatches; entry 0 at the top left".to_owned()],
                    };
                    (img, notes)
                });
                self.write_one(source, Format::Palette, result, &target_dir, &stem);
            }
            _ => self.not_texture(&source, explicit, "not a texture file"),
        }
    }

    fn not_texture(&mut self, source: &str, explicit: bool, reason: &str) {
        if explicit {
            self.report.push(Item::failed(
                source.to_owned(),
                Format::Unknown,
                reason.to_owned(),
            ));
        } else {
            self.report.skip(source);
        }
    }

    fn library(&mut self, source: &str, data: &[u8], dir: &Path) {
        let library = match TextureLibrary::parse(data) {
            Ok(library) => library,
            Err(e) => {
                self.report.push(Item::failed(
                    source.to_owned(),
                    Format::LibraryEntry,
                    e.to_string(),
                ));
                return;
            }
        };
        let file_notes = library.notes;
        for texture in library.textures {
            let item_source = format!("{source}:{}", texture.name);
            let result = texture
                .bitmap
                .map_err(|e| e.to_string())
                .and_then(|b| b.to_rgba(self.options.format18).map_err(|e| e.to_string()))
                .map(|(img, mut notes)| {
                    notes.warnings.extend(file_notes.warnings.iter().cloned());
                    (img, notes)
                });
            let name = texture.name.replace('\\', "/");
            self.write_one(item_source, Format::LibraryEntry, result, dir, &name);
        }
    }

    fn eegc(&mut self, source: &str, data: &[u8], dir: &Path) {
        match EegcLibrary::parse(data) {
            Ok(library) => {
                let trailing = library.trailing_bytes;
                for texture in &library.textures {
                    let result =
                        texture
                            .to_rgba()
                            .map_err(|e| e.to_string())
                            .map(|(img, mut notes)| {
                                if trailing > 0 {
                                    notes.warnings.push(format!(
                                        "{trailing} bytes after the library are ignored"
                                    ));
                                }
                                (img, notes)
                            });
                    self.write_one(
                        format!("{source}:{}", texture.name),
                        Format::EegcEntry,
                        result,
                        dir,
                        &texture.name,
                    );
                }
            }
            Err(e) => self.report.push(Item::failed(
                source.to_owned(),
                Format::EegcEntry,
                e.to_string(),
            )),
        }
    }

    fn wad2(&mut self, source: &str, data: &[u8], dir: &Path) {
        match Wad2::parse(data) {
            Ok(wad) => {
                for (name, kind) in &wad.skipped {
                    self.report.push(Item::failed(
                        format!("{source}:{name}"),
                        Format::Wad2Texture,
                        format!("entry type 0x{kind:02X} is neither a texture nor a palette"),
                    ));
                }
                for texture in &wad.textures {
                    let result = texture.to_rgba().map_err(|e| e.to_string());
                    self.write_one(
                        format!("{source}:{}", texture.name),
                        Format::Wad2Texture,
                        result,
                        dir,
                        &texture.name,
                    );
                }
            }
            Err(e) => self.report.push(Item::failed(
                source.to_owned(),
                Format::Wad2Texture,
                e.to_string(),
            )),
        }
    }

    fn bmp(&mut self, source: String, data: &[u8], mask: Option<&PathBuf>, dir: &Path, stem: &str) {
        let colour = Bmp::parse(data).map_err(|e| e.to_string());
        let Some(mask_path) = mask else {
            let result =
                colour.map(|(bmp, notes)| (bmp.image, with_trailing(notes, bmp.trailing_bytes)));
            self.write_one(source, Format::Bmp, result, dir, stem);
            return;
        };
        // ENGINE_REQUIREMENTS 7.13: A_<name>.bmp is the alpha of <name>.bmp.
        let mask_source = self.relative(mask_path);
        let mask_result =
            read_limited(mask_path).and_then(|d| Bmp::parse(&d).map_err(|e| e.to_string()));
        let (mut image, mut notes) = match colour {
            Ok((bmp, notes)) => (bmp.image, with_trailing(notes, bmp.trailing_bytes)),
            Err(e) => {
                self.report.push(Item::failed(source, Format::Bmp, e));
                // The mask still converts as an image of its own.
                self.convert_file(mask_path, None, false);
                return;
            }
        };
        let (mask_bmp, mask_notes) = match mask_result {
            Ok(m) => m,
            Err(e) => {
                notes.warnings.push(format!(
                    "alpha mask {mask_source} could not be read, image left opaque: {e}"
                ));
                self.report.push(Item::failed(mask_source, Format::Bmp, e));
                self.write_one(source, Format::Bmp, Ok((image, notes)), dir, stem);
                return;
            }
        };
        if (mask_bmp.image.width(), mask_bmp.image.height()) != (image.width(), image.height()) {
            notes.warnings.push(format!(
                "alpha mask {mask_source} has a different size and was not applied"
            ));
            self.write_one(source, Format::Bmp, Ok((image, notes)), dir, stem);
            self.convert_file(mask_path, None, false);
            return;
        }
        let not_grey = apply_grey_mask(&mut image, &mask_bmp.image);
        if not_grey > 0 {
            notes.warnings.push(format!("alpha mask {mask_source} is not grey in {not_grey} pixels; their brightness is used"));
        }
        notes.extend(with_trailing(mask_notes, mask_bmp.trailing_bytes));
        notes
            .dropped
            .push(format!("alpha taken from {mask_source}"));
        let written = self.write_one(source, Format::Bmp, Ok((image, notes)), dir, stem);
        let item = match written {
            Some(path) => Item::converted(
                mask_source,
                Format::Bmp,
                path,
                DecodeNotes {
                    warnings: Vec::new(),
                    dropped: vec!["used as the alpha of its colour image".to_owned()],
                },
            ),
            None => Item::failed(
                mask_source,
                Format::Bmp,
                "its colour image could not be written".to_owned(),
            ),
        };
        self.report.push(item);
    }

    /// Writes one image and records the result. Returns the written path.
    fn write_one(
        &mut self,
        source: String,
        format: Format,
        result: Result<(RgbaImage, DecodeNotes), String>,
        dir: &Path,
        name: &str,
    ) -> Option<PathBuf> {
        let (image, notes) = match result {
            Ok(ok) => ok,
            Err(reason) => {
                self.report.push(Item::failed(source, format, reason));
                return None;
            }
        };
        let mut notes = notes;
        match self.output.write_png(dir, name, &image) {
            Ok(written) => {
                if let Some(renamed) = &written.renamed_from {
                    notes.warnings.push(format!(
                        "name {renamed:?} was already used; written as {:?}",
                        written.file_name()
                    ));
                }
                self.report
                    .push(Item::converted(source, format, written.path.clone(), notes));
                Some(written.path)
            }
            Err(OutputError(reason)) => {
                self.report.push(Item::failed(source, format, reason));
                None
            }
        }
    }

    fn relative(&self, file: &Path) -> String {
        file.strip_prefix(&self.root)
            .unwrap_or(file)
            .to_string_lossy()
            .into_owned()
    }
}

fn with_trailing(mut notes: DecodeNotes, trailing: usize) -> DecodeNotes {
    if trailing > 0 {
        notes.dropped.push(format!(
            "{trailing} bytes after the pixel data, which carry no image"
        ));
    }
    notes
}

/// Sets the alpha of `image` from the grey level of `mask`. Returns how many
/// mask pixels are not grey, whose brightness is used instead.
fn apply_grey_mask(image: &mut RgbaImage, mask: &RgbaImage) -> usize {
    let mut not_grey = 0usize;
    for (dst, src) in image
        .pixels_mut()
        .as_chunks_mut::<4>()
        .0
        .iter_mut()
        .zip(mask.pixels().as_chunks::<4>().0)
    {
        let [r, g, b, _] = *src;
        dst[3] = if r == g && g == b {
            r
        } else {
            not_grey = not_grey.saturating_add(1);
            let luma = (u32::from(r) * 299 + u32::from(g) * 587 + u32::from(b) * 114 + 500) / 1000;
            u8::try_from(luma).unwrap_or(u8::MAX)
        };
    }
    not_grey
}

/// Finds `A_<name>.bmp` files that have a `<name>.bmp` in the same folder,
/// names compared without case. Returns colour file → mask file.
fn find_mask_pairs(files: &[PathBuf]) -> HashMap<PathBuf, PathBuf> {
    let mut by_folder: BTreeMap<&Path, HashMap<String, &PathBuf>> = BTreeMap::new();
    for file in files {
        let is_bmp = file
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("bmp"));
        if let (true, Some(folder), Some(stem)) = (is_bmp, file.parent(), file.file_stem()) {
            by_folder
                .entry(folder)
                .or_default()
                .insert(stem.to_string_lossy().to_lowercase(), file);
        }
    }
    let mut pairs = HashMap::new();
    for stems in by_folder.values() {
        for (stem, mask) in stems {
            if let Some(name) = stem.strip_prefix("a_")
                && let Some(colour) = stems.get(name)
            {
                pairs.insert((*colour).clone(), (*mask).clone());
            }
        }
    }
    pairs
}

/// All files below `root`, sorted; symbolic links are not followed.
pub(crate) fn walk(root: &Path) -> Result<Vec<PathBuf>, RunError> {
    let mut files = Vec::new();
    let mut folders = vec![root.to_path_buf()];
    while let Some(folder) = folders.pop() {
        let entries = fs::read_dir(&folder)
            .map_err(|e| RunError(format!("cannot list {}: {e}", folder.display())))?;
        for entry in entries {
            let entry =
                entry.map_err(|e| RunError(format!("cannot list {}: {e}", folder.display())))?;
            let kind = entry
                .file_type()
                .map_err(|e| RunError(format!("cannot inspect {}: {e}", entry.path().display())))?;
            if kind.is_dir() {
                folders.push(entry.path());
            } else if kind.is_file() {
                files.push(entry.path());
            }
        }
    }
    files.sort();
    Ok(files)
}

pub(crate) fn read_limited(file: &Path) -> Result<Vec<u8>, String> {
    let size = fs::metadata(file)
        .map_err(|e| format!("cannot read: {e}"))?
        .len();
    if size > MAX_INPUT_BYTES {
        return Err(format!(
            "file has {size} bytes, more than the {MAX_INPUT_BYTES} this tool reads"
        ));
    }
    fs::read(file).map_err(|e| format!("cannot read: {e}"))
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
    fn grey_mask_sets_alpha() {
        let mut image = RgbaImage::from_pixels(2, 1, vec![9, 9, 9, 255, 9, 9, 9, 255]).unwrap();
        let mask = RgbaImage::from_pixels(2, 1, vec![0, 0, 0, 255, 255, 0, 0, 255]).unwrap();
        assert_eq!(apply_grey_mask(&mut image, &mask), 1);
        assert_eq!(image.pixels()[3], 0);
        assert_eq!(image.pixels()[7], 76);
    }
}
