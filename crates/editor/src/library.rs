//! The textures the Textures tab offers (`EDITOR_WORKFLOWS.md` 1.8): the
//! PNGs of the level's textures folder, the one the Texture View reads
//! (see [`crate::preview`]), named as faces name them, such as
//! `set/rock` for `set/rock.png`. Previews are read once and scaled
//! down.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use egui::{ColorImage, Context, TextureHandle, TextureOptions};
use scene::Image;

use crate::preview::{TEXTURE_EXTENSION, read_texture};

/// The largest side of a preview, in pixels.
pub(crate) const PREVIEW_PIXELS: u32 = 64;
/// How deep the listing goes into folders inside the textures folder.
const MAX_DEPTH: usize = 8;

/// The textures of one folder, and the previews drawn so far.
#[derive(Default)]
pub(crate) struct Library {
    /// The folder listed, if any.
    folder: Option<PathBuf>,
    /// Whether [`Self::folder`] has been listed.
    listed: bool,
    names: Vec<String>,
    /// What the filter field holds.
    pub(crate) filter: String,
    /// Each preview read so far, by name; `None` when it cannot be read.
    previews: HashMap<String, Option<TextureHandle>>,
}

impl std::fmt::Debug for Library {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Library")
            .field("folder", &self.folder)
            .field("names", &self.names)
            .finish_non_exhaustive()
    }
}

impl Library {
    /// Lists `folder` unless it is the one listed already.
    pub(crate) fn follow(&mut self, folder: Option<&Path>) {
        if !self.listed || self.folder.as_deref() != folder {
            self.folder = folder.map(Path::to_owned);
            self.refresh();
        }
    }

    /// Lists the folder again, and drops the previews read.
    pub(crate) fn refresh(&mut self) {
        self.names = self.folder.as_deref().map(list).unwrap_or_default();
        self.previews.clear();
        self.listed = true;
    }

    /// The folder listed, if any.
    pub(crate) fn folder(&self) -> Option<&Path> {
        self.folder.as_deref()
    }

    /// The names that hold the filter's text, in any case.
    pub(crate) fn shown(&self) -> Vec<&str> {
        let filter = self.filter.to_lowercase();
        self.names
            .iter()
            .filter(|n| n.to_lowercase().contains(&filter))
            .map(String::as_str)
            .collect()
    }

    /// The preview of `name`, read the first time it is asked for.
    pub(crate) fn preview(&mut self, ctx: &Context, name: &str) -> Option<TextureHandle> {
        let folder = self.folder.as_deref();
        self.previews
            .entry(name.to_owned())
            .or_insert_with(|| {
                let image = read_texture(folder?, name)?;
                let small = scaled(&image, PREVIEW_PIXELS);
                Some(ctx.load_texture(name, small, TextureOptions::LINEAR))
            })
            .clone()
    }
}

/// The texture names in `folder` and the folders inside it, sorted.
fn list(folder: &Path) -> Vec<String> {
    let mut names = Vec::new();
    add(folder, "", MAX_DEPTH, &mut names);
    names.sort();
    names
}

fn add(folder: &Path, prefix: &str, depth: usize, names: &mut Vec<String>) {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let file = entry.file_name().to_string_lossy().into_owned();
        if file.starts_with('.') {
            continue;
        }
        if path.is_dir() {
            if depth > 0 {
                add(&path, &format!("{prefix}{file}/"), depth - 1, names);
            }
        } else if path.extension().is_some_and(|e| e == TEXTURE_EXTENSION)
            && let Some(stem) = path.file_stem()
        {
            names.push(format!("{prefix}{}", stem.to_string_lossy()));
        }
    }
}

/// `image` shrunk so that its larger side is at most `largest` pixels,
/// each pixel taken from the nearest one.
pub(crate) fn scaled(image: &Image, largest: u32) -> ColorImage {
    let (w, h) = (image.width.max(1), image.height.max(1));
    let shrink = (w.max(h)).div_ceil(largest).max(1);
    let (sw, sh) = (w.div_ceil(shrink), h.div_ceil(shrink));
    let mut rgba = Vec::with_capacity((sw * sh * 4) as usize);
    for y in 0..sh {
        for x in 0..sw {
            let (px, py) = ((x * shrink).min(w - 1), (y * shrink).min(h - 1));
            let at = ((py * w + px) * 4) as usize;
            rgba.extend_from_slice(image.rgba.get(at..at + 4).unwrap_or(&[0; 4]));
        }
    }
    ColorImage::from_rgba_unmultiplied([sw as usize, sh as usize], &rgba)
}

#[cfg(test)]
#[path = "library_tests.rs"]
mod tests;
