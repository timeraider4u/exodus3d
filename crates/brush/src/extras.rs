//! The side file, `<name>.extras.json`: what a Valve 220 `.map` cannot
//! hold. Brushes are listed in the order the `.map` holds them; every
//! position and direction is in the map's axes (Z up).
//!
//! The file is written with its keys in alphabetical order and numbers as
//! `f64`, so that a file read and written again is unchanged byte for byte.

use std::fmt;

use serde::{Deserialize, Serialize};

/// The `format` value of every side file.
pub const FORMAT: &str = "exodus3d map extras";

/// The side-file version this crate reads and writes.
pub const VERSION: u32 = 1;

/// The largest side file read, in bytes: well above the converted sample
/// levels (about 2.3 MB each).
pub const MAX_EXTRAS_BYTES: usize = 128 << 20;

/// The largest translucency value: fully opaque (spec 6.6a, 0–255).
pub const MAX_TRANSLUCENCY: f64 = 255.0;

/// Brush flags as the side file stores them: the bits of `FORMAT_SPEC.md`
/// 6.5, kept unchanged from the old editable levels. Only those the build
/// reads are named here.
pub mod brush_flags {
    /// Solid and visible.
    pub const SOLID: u32 = 0x1;
    /// Solid, visible and see-through.
    pub const WINDOW: u32 = 0x2;
    /// Not solid but visible, such as water.
    pub const EMPTY: u32 = 0x40;
    /// A cutting brush: removes its volume from earlier brushes of the
    /// same model (spec 6.6).
    pub const SUBTRACT: u32 = 0x80;
    /// Solid but invisible.
    pub const CLIP: u32 = 0x100;
    /// A thin brush whose faces are drawn from both sides.
    pub const SHEET: u32 = 0x800;
    /// An extra split for the old visibility calculation; not drawn.
    pub const HINT: u32 = 0x4000;
}

/// Face flags as the side file stores them: the bits of `FORMAT_SPEC.md`
/// 6.6a. Only those the build reads are named here.
pub mod face_flags {
    /// The sky shows through the face.
    pub const SKY: u32 = 0x4;
    /// The face is drawn from both sides.
    pub const SHEET: u32 = 0x400;
    /// The face is see-through by its translucency value.
    pub const TRANSPARENT: u32 = 0x800;
}

/// A brush fingerprint ([`crate::map::MapBrush::fingerprint`]) as the side
/// file stores it: 16 lower-case hex digits.
pub fn fingerprint_text(fingerprint: u64) -> String {
    format!("{fingerprint:016x}")
}

/// A whole side file.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Extras {
    /// Always [`FORMAT`].
    pub format: String,
    /// Always [`VERSION`].
    pub version: u32,
    /// A note on the axes, for people reading the file.
    pub axes: String,
    /// Where the level came from.
    pub source: Source,
    /// One entry per brush of the `.map`, in file order.
    pub brushes: Vec<BrushExtras>,
    /// Entities that carry editor data, by their index in the `.map`.
    pub entities: Vec<EntityExtras>,
    /// Moving models (doors, lifts) with their motions.
    pub models: Vec<Model>,
    /// The designer's brush groups.
    pub groups: Vec<Group>,
    /// Which of the six sky sides are switched on, in the order of the
    /// worldspawn keys `SkyLeft` … `SkyBack`.
    pub sky_used: Vec<bool>,
    /// The compiler settings as key/value pairs.
    pub compile: Vec<(String, String)>,
    /// The level's default texture draw scale.
    pub draw_scale: f64,
    /// The level's default lightmap scale.
    pub lightmap_scale: f64,
}

/// Where a level came from.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Source {
    /// The version of the file it was converted from.
    pub version: String,
    /// The texture library the level named.
    pub texture_lib: String,
    /// The folders of the game's entity definitions.
    pub headers_dir: String,
    /// Two extra paths some editor variants store.
    pub variant_paths: Option<(String, String)>,
}

/// Editor data of one brush.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BrushExtras {
    /// Index of the entity in the `.map` that holds the brush.
    pub entity: usize,
    /// Index of the brush this one was made from (it differs when a cut
    /// split one brush into several).
    pub source: usize,
    /// The brush's name.
    pub name: String,
    /// Brush flags (solid, window, detail and so on).
    pub flags: u32,
    /// The flags as words, for people reading the file.
    pub flag_words: String,
    /// The id of the brush's group.
    pub group: u32,
    /// The wall thickness of a hollow brush.
    pub hull_size: f64,
    /// The brush's fingerprint when the file was written, as
    /// [`fingerprint_text`] gives it: tells whether the brush was edited
    /// elsewhere.
    pub fingerprint: String,
    /// One entry per face line of the brush; `None` when unknown.
    pub faces: Vec<Option<FaceExtras>>,
}

/// Editor data of one face.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FaceExtras {
    /// Face flags (sky, light, transparent and so on).
    pub flags: u32,
    /// Light given off by a light face.
    pub light: i32,
    /// Mip-map bias.
    pub mipmap_bias: f64,
    /// Transparency value.
    pub translucency: f64,
    /// Reflectivity scale.
    pub reflectivity: f64,
    /// Lightmap scale along U and V.
    pub light_scale: [f64; 2],
    /// The brush whose cut made this face, if a cut made it.
    pub cut_by: Option<usize>,
}

/// Editor data of one entity.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EntityExtras {
    /// Index of the entity in the `.map`.
    pub entity: usize,
    /// The entity's style value.
    pub style: u32,
    /// Editor flags.
    pub editor_flags: u32,
    /// The id of the entity's group.
    pub group: u32,
}

/// A moving model.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Model {
    /// Unique name.
    pub name: String,
    /// The `model_id` key of its `func_model` entity.
    pub id: u32,
    /// The key time the editor last showed.
    pub current_key_time: f64,
    /// Where the model is at time 0.
    pub transform: Transform,
    /// Its motion, if it has one.
    pub motion: Option<Motion>,
}

/// A rotation matrix (rows) and a translation.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Transform {
    /// Rows of the rotation matrix.
    pub rotation: [[f64; 3]; 3],
    /// Translation.
    pub translation: [f64; 3],
}

/// A model's motion.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Motion {
    /// The motion's name.
    pub name: String,
    /// Names of the paths, when stored.
    pub bone_names: Option<Vec<String>>,
    /// Events as (time in seconds, text).
    pub events: Vec<(f64, String)>,
    /// One path per moving part; models have one.
    pub paths: Vec<Path>,
}

/// Rotation and translation keys of one path.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Path {
    /// Keys as [time, w, x, y, z].
    pub rotation: Option<Keys>,
    /// Keys as [time, x, y, z].
    pub translation: Option<Keys>,
}

/// A list of keys.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Keys {
    /// Interpolation code of spec 5.10: for translations 0 linear,
    /// 1 Hermite, 2 Hermite with zero tangents; for rotations 0 linear,
    /// 1 slerp, 2 squad.
    pub interpolation: u32,
    /// Whether the keys loop.
    pub looped: bool,
    /// Each key: its time in seconds, then its values.
    pub keys: Vec<Vec<f64>>,
}

/// A brush group.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Group {
    /// The group's name.
    pub name: String,
    /// Its id, as brushes and entities refer to it.
    pub id: u32,
    /// Whether its members are drawn.
    pub visible: bool,
    /// Whether its members can be changed.
    pub locked: bool,
    /// Its colour, 0–255 per channel.
    pub color: [f64; 3],
}

/// Why a side file could not be read.
#[derive(Debug)]
pub enum ExtrasError {
    /// The file is larger than [`MAX_EXTRAS_BYTES`].
    TooLarge,
    /// The JSON does not have the side file's shape.
    Json(serde_json::Error),
    /// It is another format, or a version this crate does not know.
    Format {
        /// The file's `format` value.
        format: String,
        /// The file's `version` value.
        version: u32,
    },
}

impl fmt::Display for ExtrasError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooLarge => write!(f, "the side file is larger than {MAX_EXTRAS_BYTES} bytes"),
            Self::Json(e) => write!(f, "the side file is not valid: {e}"),
            Self::Format { format, version } => write!(
                f,
                "the side file is {format:?} version {version}; only {FORMAT:?} version {VERSION} is read"
            ),
        }
    }
}

impl std::error::Error for ExtrasError {}

impl Extras {
    /// Reads a side file.
    pub fn read(text: &str) -> Result<Self, ExtrasError> {
        if text.len() > MAX_EXTRAS_BYTES {
            return Err(ExtrasError::TooLarge);
        }
        let extras: Self = serde_json::from_str(text).map_err(ExtrasError::Json)?;
        if extras.format != FORMAT || extras.version != VERSION {
            return Err(ExtrasError::Format {
                format: extras.format,
                version: extras.version,
            });
        }
        Ok(extras)
    }

    /// The file's text: pretty JSON with sorted keys and a final line break.
    pub fn write(&self) -> String {
        // Through `Value`, whose objects keep their keys sorted.
        let mut text = serde_json::to_value(self)
            .and_then(|v| serde_json::to_string_pretty(&v))
            .unwrap_or_default();
        text.push('\n');
        text
    }
}
