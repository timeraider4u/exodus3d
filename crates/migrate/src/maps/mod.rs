//! `migrate maps`: editable levels (`.3dt`) to Valve 220 `.map` files,
//! which TrenchBroom and other map editors open, plus a side file
//! (`.extras.json`) with what a `.map` cannot hold.
//!
//! What goes where:
//!
//! - Brushes become convex `.map` brushes. Subtract and hollow brushes are
//!   carried out first (spec 6.6), because a `.map` has neither; the faces
//!   a cut creates show the cutting brush's textures.
//! - Coordinates are turned from the old Y-up axes to the map's Z-up
//!   axes by the rotation (x, y, z) → (x, −z, y), so nothing is mirrored.
//!   Units stay the same: one unit is one texture pixel at scale 1.
//! - Each face keeps its texture alignment exactly: the old projection
//!   (spec 6.6a) is written as explicit Valve 220 texture axes.
//! - Texture names become `<library>/<name>`, the PNG files that
//!   `migrate textures` writes from the level's texture library.
//! - The world's ordinary solid brushes go into `worldspawn`; brushes with
//!   other flags (detail, window, empty, clip, hint, area, user bits) into
//!   one `func_group` per flag value; each model's brushes into a
//!   `func_model` entity.
//! - The texture library and the sky are worldspawn keys, named as in the
//!   compiled level (spec 6.15). Positions and directions are in map axes.
//! - The side file holds face and brush properties in the order the
//!   brushes are written, model motions in map axes, groups, compiler
//!   settings and the editor's default scales.

mod csg;
mod entities;
mod extras;
mod geometry;
mod mapfile;
#[cfg(test)]
mod tests;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use legacy_formats::DecodeNotes;
use legacy_formats::editable::EditableLevel;
use legacy_formats::txl::TextureLibrary;

use crate::animation::translation_at;
use crate::input::{
    Converted, Inputs, RunError, Target, convert_each_with_companions, read_limited,
};
use crate::report::{Format, Report};

/// Settings for one run.
#[derive(Debug, Clone)]
pub(crate) struct Options {
    /// A file, or a folder searched recursively.
    pub(crate) input: PathBuf,
    /// Where `.map` files are written.
    pub(crate) output: PathBuf,
    /// Replace files that already exist.
    pub(crate) overwrite: bool,
}

/// Converts everything under `options.input`.
pub(crate) fn run(options: &Options) -> Result<Report, RunError> {
    let (inputs, mut output) = Inputs::open(&options.input, &options.output, options.overwrite)?;
    let target = Target {
        extension: "3dt",
        output_extension: "map",
        format: Format::EditableLevel,
        what: "an editable level",
    };
    Ok(convert_each_with_companions(
        &inputs,
        &mut output,
        &target,
        convert,
    ))
}

fn convert(file: &Path) -> Result<Converted, String> {
    let data = read_limited(file)?;
    let level = EditableLevel::parse(&data).map_err(|e| e.to_string())?;
    let mut notes = level.notes.clone();
    let library = texture_names(file, &level.texture_lib, &mut notes);
    let (map, extras) = write_map(&level, library.as_deref(), &mut notes);
    Ok(Converted {
        bytes: map.into_bytes(),
        companions: vec![("extras.json", extras.into_bytes())],
        notes,
    })
}

/// The texture names of the level's library, if it can be read: they give
/// names their stored case, as the PNG files have it. Spec 6.3: the path
/// is relative to the level's folder.
fn texture_names(file: &Path, library: &str, notes: &mut DecodeNotes) -> Option<Vec<String>> {
    let relative = library.replace('\\', "/");
    let path = file
        .parent()
        .unwrap_or(Path::new("."))
        .join(relative.trim_start_matches("./"));
    let read = read_limited(&path)
        .and_then(|data| TextureLibrary::parse(&data).map_err(|e| e.to_string()));
    match read {
        Ok(library) => Some(library.textures.into_iter().map(|t| t.name).collect()),
        Err(reason) => {
            notes.warnings.push(format!(
                "texture library {library}: {reason}; texture names are kept as the faces write them"
            ));
            None
        }
    }
}

/// The library's name without folder and extension: the folder
/// `migrate textures` puts its PNG files in.
pub(crate) fn library_stem(library: &str) -> String {
    let name = library.rsplit(['\\', '/']).next().unwrap_or(library);
    let stem = name.rsplit_once('.').map_or(name, |(stem, _)| stem);
    crate::output::safe_name(stem)
}

/// How far to move each model's brushes to put them where the model is at
/// time 0. FN-006: the editor stores a model's brushes where its motion
/// has them at `CurrentKeyTime`; the model's transform and the compiled
/// level use time 0. Rotating motions are not undone; the report says so.
fn model_shifts(level: &EditableLevel, notes: &mut DecodeNotes) -> BTreeMap<u32, [f64; 3]> {
    let mut shifts = BTreeMap::new();
    for model in &level.models {
        let path = model.motion.as_ref().and_then(|m| m.paths.first());
        let Some(path) = path.filter(|_| model.current_key_time != 0.0) else {
            continue;
        };
        let rotates = path
            .rotation
            .as_ref()
            .is_some_and(|r| r.values.iter().any(|q| q[0].abs() < 1.0 - 1e-6));
        if rotates {
            notes.warnings.push(format!(
                "model {:?} turns in its motion; its brushes are kept as the editor shows them at {} s",
                model.name, model.current_key_time
            ));
            continue;
        }
        if let Some(keys) = &path.translation {
            let now = translation_at(keys, model.current_key_time);
            let start = translation_at(keys, f32::NEG_INFINITY);
            let shift = std::array::from_fn(|i| f64::from(start[i]) - f64::from(now[i]));
            shifts.insert(model.id, shift);
        }
    }
    shifts
}

/// The `.map` text and the side file of a level.
pub(crate) fn write_map(
    level: &EditableLevel,
    library: Option<&[String]>,
    notes: &mut DecodeNotes,
) -> (String, String) {
    let simple = level.simple_brushes();
    let shifts = model_shifts(level, notes);
    let shift = |id: u32| shifts.get(&id).copied().unwrap_or_default();
    let pieces = csg::combine(&simple, shift, notes);
    let layout = entities::Layout::new(level, &simple, pieces, notes);
    let mut names = entities::TextureNames::new(&library_stem(&level.texture_lib), library);
    let written = layout.write(&simple, &mut names, notes);
    names.report(notes);
    let extras = extras::side_file(level, &simple, &written);
    (written.text, extras)
}
