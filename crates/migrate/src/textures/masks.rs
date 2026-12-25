//! Windows bitmaps with optional alpha masks (spec 3.4,
//! ENGINE_REQUIREMENTS 7.13).

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};

use legacy_formats::bmp::Bmp;
use legacy_formats::{DecodeNotes, RgbaImage};

use super::Converter;
use crate::input::{has_extension, read_limited};
use crate::report::{Format, Item};

impl Converter<'_> {
    pub(super) fn bmp(
        &mut self,
        source: String,
        data: &[u8],
        mask: Option<&PathBuf>,
        dir: &Path,
        stem: &str,
    ) {
        let colour = Bmp::parse(data).map_err(|e| e.to_string());
        let Some(mask_path) = mask else {
            let result =
                colour.map(|(bmp, notes)| (bmp.image, with_trailing(notes, bmp.trailing_bytes)));
            self.write_one(source, Format::Bmp, result, dir, stem);
            return;
        };
        // ENGINE_REQUIREMENTS 7.13: A_<name>.bmp is the alpha of <name>.bmp.
        let mask_source = self.inputs.relative(mask_path);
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
            notes.warnings.push(format!(
                "alpha mask {mask_source} is not grey in {not_grey} pixels; \
                 their brightness is used"
            ));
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
}

fn with_trailing(mut notes: DecodeNotes, trailing: usize) -> DecodeNotes {
    if trailing > 0 {
        notes.dropped.push(format!(
            "{trailing} bytes after the pixel data, which carry no image"
        ));
    }
    notes
}

/// ITU-R BT.601 luma weights of red, green and blue, in thousandths.
const LUMA_RED: u32 = 299;
/// See [`LUMA_RED`].
const LUMA_GREEN: u32 = 587;
/// See [`LUMA_RED`].
const LUMA_BLUE: u32 = 114;
/// The luma weights add up to this.
const LUMA_SCALE: u32 = LUMA_RED + LUMA_GREEN + LUMA_BLUE;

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
            let luma = (u32::from(r) * LUMA_RED
                + u32::from(g) * LUMA_GREEN
                + u32::from(b) * LUMA_BLUE
                + LUMA_SCALE / 2)
                / LUMA_SCALE;
            u8::try_from(luma).unwrap_or(u8::MAX)
        };
    }
    not_grey
}

/// Finds `A_<name>.bmp` files that have a `<name>.bmp` in the same folder,
/// names compared without case. Returns colour file → mask file.
pub(super) fn find_mask_pairs(files: &[PathBuf]) -> HashMap<PathBuf, PathBuf> {
    let mut by_folder: BTreeMap<&Path, HashMap<String, &PathBuf>> = BTreeMap::new();
    for file in files {
        let is_bmp = has_extension(file, "bmp");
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grey_mask_sets_alpha() {
        let mut image = RgbaImage::from_pixels(2, 1, vec![9, 9, 9, 255, 9, 9, 9, 255]).unwrap();
        let mask = RgbaImage::from_pixels(2, 1, vec![0, 0, 0, 255, 255, 0, 0, 255]).unwrap();
        assert_eq!(apply_grey_mask(&mut image, &mask), 1);
        assert_eq!(image.pixels()[3], 0);
        assert_eq!(image.pixels()[7], 76);
    }
}
