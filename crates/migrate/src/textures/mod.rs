//! `migrate textures`: old texture files to PNG.

mod libraries;
mod masks;

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use legacy_formats::editor::{Gfx, palette_swatch, parse_palette};
use legacy_formats::gebm::{Bitmap, Format18};
use legacy_formats::{DecodeNotes, FileKind, RgbaImage};

use crate::input::{Inputs, RunError, read_limited, stem};
use crate::output::{Output, OutputError, safe_name};
use crate::report::{Format, Item, Report};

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

/// Converts everything under `options.input`.
pub(crate) fn run(options: &Options) -> Result<Report, RunError> {
    let (inputs, output) = Inputs::open(&options.input, &options.output, options.overwrite)?;
    let pairs = if options.alpha_masks {
        masks::find_mask_pairs(&inputs.files)
    } else {
        HashMap::new()
    };
    let masks: HashSet<&PathBuf> = pairs.values().collect();
    let mut converter = Converter {
        options,
        output,
        inputs: &inputs,
        report: Report::default(),
    };
    for file in &inputs.files {
        if masks.contains(file) {
            continue; // converted together with its colour image
        }
        converter.convert_file(file, pairs.get(file), inputs.single_file);
    }
    Ok(converter.report)
}

/// The state of one run; the parts for each file kind are in the
/// submodules.
struct Converter<'a> {
    options: &'a Options,
    output: Output,
    inputs: &'a Inputs,
    report: Report,
}

impl Converter<'_> {
    /// Converts one file. A mask that the file cannot use, because it is
    /// not a Windows bitmap after all, converts as an image of its own.
    pub(super) fn convert_file(&mut self, file: &Path, mask: Option<&PathBuf>, explicit: bool) {
        let mask_used = self.convert_detected(file, mask, explicit);
        if !mask_used && let Some(mask) = mask {
            self.convert_file(mask, None, false);
        }
    }

    /// Converts one file by its kind. Returns whether `mask` was used.
    fn convert_detected(&mut self, file: &Path, mask: Option<&PathBuf>, explicit: bool) -> bool {
        let source = self.inputs.relative(file);
        let data = match read_limited(file) {
            Ok(data) => data,
            Err(reason) => {
                self.report
                    .push(Item::failed(source, Format::Unknown, reason));
                return false;
            }
        };
        let extension = file
            .extension()
            .map(|e| e.to_string_lossy().to_lowercase())
            .unwrap_or_default();
        let target_dir = self.output.target_dir(file);
        let stem = stem(file);
        // Each texture of a collection goes into a folder named after it.
        let collection = target_dir.join(safe_name(&stem));
        let kind = FileKind::detect(&data);
        match (kind, extension.as_str()) {
            (Some(FileKind::Container), "txl") => self.library(&source, &data, &collection),
            (Some(FileKind::Container), _) => self.not_texture(
                &source,
                explicit,
                "a container that is not a texture library (.txl); \
                 actors are converted by `migrate actors`",
            ),
            (Some(FileKind::EegcLibrary), _) => self.eegc(&source, &data, &collection),
            (Some(FileKind::Wad2), _) => self.wad2(&source, &data, &collection),
            (Some(FileKind::Bmp), _) => self.bmp(source, &data, mask, &target_dir, &stem),
            (Some(FileKind::NativeBitmap), _) => {
                let result = native_bitmap(&data);
                self.write_one(source, Format::NativeBitmap, result, &target_dir, &stem);
            }
            (None, "gfx") => {
                let result = gfx(&data);
                self.write_one(source, Format::Gfx, result, &target_dir, &stem);
            }
            (None, "pal") => {
                let result = palette(&data);
                self.write_one(source, Format::Palette, result, &target_dir, &stem);
            }
            _ => self.not_texture(&source, explicit, "not a texture file"),
        }
        kind == Some(FileKind::Bmp)
    }

    pub(super) fn not_texture(&mut self, source: &str, explicit: bool, reason: &str) {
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

    /// Writes one image and records the result. Returns the written path.
    pub(super) fn write_one(
        &mut self,
        source: String,
        format: Format,
        result: Decoded,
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
}

/// An image with what decoding it left out, or why it failed.
type Decoded = Result<(RgbaImage, DecodeNotes), String>;

/// A native bitmap file (spec 3.2).
fn native_bitmap(data: &[u8]) -> Decoded {
    Bitmap::parse(data)
        .and_then(|b| b.to_rgba(Format18::AsSpecified))
        .map_err(|e| e.to_string())
}

/// A `.gfx` editor image (spec 7.8).
fn gfx(data: &[u8]) -> Decoded {
    let g = Gfx::parse(data).map_err(|e| e.to_string())?;
    let mut notes = DecodeNotes::default();
    if g.trailing_bytes > 0 {
        notes.warnings.push(format!(
            "{} bytes after the image are ignored",
            g.trailing_bytes
        ));
    }
    let image = g.to_rgba().map_err(|e| e.to_string())?;
    Ok((image, notes))
}

/// A palette file (spec 7.8), drawn as swatches.
fn palette(data: &[u8]) -> Decoded {
    let image = parse_palette(data)
        .and_then(|p| palette_swatch(&p))
        .map_err(|e| e.to_string())?;
    let notes = DecodeNotes {
        warnings: Vec::new(),
        dropped: vec!["written as a 16 × 16 grid of swatches; entry 0 at the top left".to_owned()],
    };
    Ok((image, notes))
}
