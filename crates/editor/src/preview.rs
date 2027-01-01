//! The Texture View's level: a quick build of the document, without the
//! leak check (`EDITOR_WORKFLOWS.md` 1.12). With Auto Rebuild BSP on, the
//! level is built again after a change, once no mouse button is held;
//! Build Quick BSP builds it on request.
//!
//! A face's texture `name` is read from `name.png` in the level's
//! textures folder: the first folder named `textures` beside the `.map`
//! or beside a folder above it, as `migrate textures` writes them. A
//! texture that is not there is drawn with the build's placeholder.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use brush::build::{BuildOptions, build};
use edit::Document;
use scene::{Image, Scene};

/// The name of the folder a level's textures are read from.
pub(crate) const TEXTURES_FOLDER: &str = "textures";
/// The extension of texture files.
pub(crate) const TEXTURE_EXTENSION: &str = "png";

/// A build of the level, as the Texture View draws it.
pub(crate) struct Build {
    /// Tells builds apart: each one gets a new number.
    pub(crate) number: u64,
    pub(crate) scene: Scene,
}

/// The quick build and what it needs.
pub(crate) struct Preview {
    /// Where textures are read from, if the level has such a folder.
    folder: Option<PathBuf>,
    /// Each texture read so far, by name; `None` when it is missing.
    images: HashMap<String, Option<Image>>,
    build: Option<Build>,
    /// The document revision the build was made from.
    revision: Option<u64>,
    /// Builds made since the editor started.
    builds: u64,
    /// Auto Rebuild BSP.
    pub(crate) auto: bool,
}

impl Preview {
    /// No build yet, with Auto Rebuild on.
    pub(crate) fn new() -> Self {
        Self {
            folder: None,
            images: HashMap::new(),
            build: None,
            revision: None,
            builds: 0,
            auto: true,
        }
    }

    /// Starts again for the level at `map`, or for a level not saved yet:
    /// the build and the textures read are dropped. The count of builds
    /// and Auto Rebuild stay.
    pub(crate) fn restart(&mut self, map: Option<&Path>) {
        self.folder = map.and_then(textures_folder);
        self.images.clear();
        self.build = None;
        self.revision = None;
    }

    /// The level's textures folder, if it has one.
    pub(crate) fn folder(&self) -> Option<&Path> {
        self.folder.as_deref()
    }

    /// The last build, if there is one.
    pub(crate) fn build(&self) -> Option<&Build> {
        self.build.as_ref()
    }

    /// How many builds were made.
    pub(crate) fn builds(&self) -> u64 {
        self.builds
    }

    /// Whether the document changed since the last build.
    pub(crate) fn is_stale(&self, document: &Document) -> bool {
        self.revision != Some(document.revision())
    }

    /// With Auto Rebuild on, builds `document` when it changed, a Texture
    /// View is `shown`, and no mouse button is held (`busy`), so that a
    /// drag is not held up by builds.
    pub(crate) fn update(&mut self, document: &Document, shown: bool, busy: bool) {
        if self.auto && shown && !busy && self.is_stale(document) {
            self.rebuild(document);
        }
    }

    /// Builds `document` now: Build Quick BSP.
    pub(crate) fn rebuild(&mut self, document: &Document) {
        let level = document.level();
        let folder = self.folder.as_deref();
        let images = &mut self.images;
        let mut load = |name: &str| {
            images
                .entry(name.to_owned())
                .or_insert_with(|| read_texture(folder?, name))
                .clone()
        };
        let options = BuildOptions {
            leak_cell: None,
            ..BuildOptions::default()
        };
        let built = build(&level, &mut load, &options);
        self.builds += 1;
        self.build = Some(Build {
            number: self.builds,
            scene: built.scene,
        });
        self.revision = Some(document.revision());
    }
}

/// The folder named [`TEXTURES_FOLDER`] beside `map` or beside the
/// nearest folder above it that has one.
pub(crate) fn textures_folder(map: &Path) -> Option<PathBuf> {
    map.parent()?
        .ancestors()
        .map(|folder| folder.join(TEXTURES_FOLDER))
        .find(|folder| folder.is_dir())
}

/// The texture `name` from `folder`, if it is there and reads as a PNG.
pub(crate) fn read_texture(folder: &Path, name: &str) -> Option<Image> {
    let path = folder.join(format!("{name}.{TEXTURE_EXTENSION}"));
    let bytes = std::fs::read(path).ok()?;
    Image::from_png(Some(name.to_owned()), &bytes).ok()
}

#[cfg(test)]
mod tests {
    use super::{Preview, TEXTURES_FOLDER, textures_folder};
    use edit::{Command, Document};
    use scene::Image;

    /// A folder of its own under the system's temporary folder.
    fn scratch(name: &str) -> std::path::PathBuf {
        let dir =
            std::env::temp_dir().join(format!("editor-preview-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("made");
        dir
    }

    fn with_box() -> Document {
        let mut document = Document::new();
        let (min, max) = ([0.0; 3], [64.0; 3]);
        document.apply(Command::AddBox { min, max }).expect("added");
        document
    }

    #[test]
    fn the_textures_folder_is_found_beside_the_level_or_above_it() {
        let dir = scratch("folder");
        let deep = dir.join("levels").join("arena");
        std::fs::create_dir_all(&deep).expect("made");
        let map = deep.join("a.map");
        assert_eq!(textures_folder(&map), None);
        std::fs::create_dir_all(dir.join(TEXTURES_FOLDER)).expect("made");
        assert_eq!(textures_folder(&map), Some(dir.join(TEXTURES_FOLDER)));
        std::fs::create_dir_all(deep.join(TEXTURES_FOLDER)).expect("made");
        assert_eq!(textures_folder(&map), Some(deep.join(TEXTURES_FOLDER)));
        std::fs::remove_dir_all(dir).expect("removed");
    }

    #[test]
    fn auto_rebuild_builds_after_a_change_but_not_while_a_button_is_held() {
        let mut document = with_box();
        let mut preview = Preview::new();
        preview.update(&document, false, false);
        assert!(preview.build().is_none(), "no Texture View is shown");
        preview.update(&document, true, true);
        assert!(preview.build().is_none(), "a button is held");
        preview.update(&document, true, false);
        assert_eq!(preview.build().map(|b| b.number), Some(1));
        assert_eq!(preview.build().map(|b| b.scene.meshes.len()), Some(1));
        preview.update(&document, true, false);
        assert_eq!(preview.builds(), 1, "nothing changed");
        document.apply(Command::Undo).expect("undone");
        assert!(preview.is_stale(&document));
        preview.update(&document, true, false);
        assert_eq!(preview.build().map(|b| b.number), Some(2));
        assert!(preview.build().is_some_and(|b| b.scene.meshes.is_empty()));
    }

    #[test]
    fn without_auto_rebuild_only_a_request_builds() {
        let document = with_box();
        let mut preview = Preview::new();
        preview.auto = false;
        preview.update(&document, true, false);
        assert!(preview.build().is_none());
        preview.rebuild(&document);
        assert!(!preview.is_stale(&document));
        preview.restart(None);
        assert!(preview.build().is_none() && preview.is_stale(&document));
        assert_eq!(preview.builds(), 1, "the count stays");
    }

    #[test]
    fn textures_are_read_once_from_the_folder_and_missing_ones_get_the_placeholder() {
        let dir = scratch("textures");
        let folder = dir.join(TEXTURES_FOLDER).join("set");
        std::fs::create_dir_all(&folder).expect("made");
        let image = Image {
            name: None,
            width: 2,
            height: 2,
            rgba: [10, 20, 30, 255].repeat(4),
        };
        let png = image.to_png().expect("encoded");
        std::fs::write(folder.join("rock.png"), png).expect("written");
        let mut document = Document::new();
        let name = "set/rock".to_owned();
        document
            .apply(Command::SetTexture { name })
            .expect("chosen");
        let (min, max) = ([0.0; 3], [64.0; 3]);
        document.apply(Command::AddBox { min, max }).expect("added");
        let mut preview = Preview::new();
        preview.restart(Some(&dir.join("level.map")));
        assert_eq!(preview.folder(), Some(dir.join(TEXTURES_FOLDER).as_path()));
        preview.rebuild(&document);
        let scene = &preview.build().expect("built").scene;
        assert!(scene.images.iter().any(|i| i.rgba == image.rgba), "read");
        std::fs::remove_dir_all(&dir).expect("removed");
        preview.rebuild(&document);
        let scene = &preview.build().expect("built").scene;
        assert!(scene.images.iter().any(|i| i.rgba == image.rgba), "kept");
        preview.restart(Some(&dir.join("level.map")));
        preview.rebuild(&document);
        let scene = &preview.build().expect("built").scene;
        assert!(!scene.images.iter().any(|i| i.rgba == image.rgba), "gone");
    }
}
