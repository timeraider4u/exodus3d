//! The entity classes and keys of our levels' `.map` files, as
//! `migrate maps` writes them, the build reads them and the editor keeps
//! them. Spec 6.7 and 6.15 give the old level's names that they carry on;
//! `classname`, `mapversion` and `func_group` are the `.map` format's own
//! (TrenchBroom manual).

/// The key of an entity's class.
pub const CLASS_KEY: &str = "classname";
/// The key of an entity's unique name (spec 6.7).
pub const NAME_KEY: &str = "%name%";
/// The key of an entity's position.
pub const ORIGIN_KEY: &str = "origin";
/// The key of an entity's direction, three angles in degrees.
pub const ANGLES_KEY: &str = "angles";
/// The worldspawn key of the map format's version, and its value for
/// Valve 220 maps.
pub const MAP_VERSION: (&str, &str) = ("mapversion", "220");
/// The worldspawn key naming the level's texture library (spec 6.15).
pub const TEXTURE_LIB_KEY: &str = "TextureLib";

/// The class of the entity that holds the world's brushes.
pub const WORLD_CLASS: &str = "worldspawn";
/// The class of the entity that keeps the editor's 3D view camera; it is
/// never built into the level (spec 7.2).
pub const CAMERA_CLASS: &str = "Camera";
/// The class of entities that group world brushes; `migrate maps` puts
/// brushes with other flags than plain solid into one per flag value.
pub const GROUP_CLASS: &str = "func_group";
/// The key of a `func_group` that gives its brushes' flags when there is
/// no side file.
pub const GROUP_FLAGS_KEY: &str = "brush_flags";
/// The class of the entities whose brushes form a moving model.
pub const MODEL_CLASS: &str = "func_model";
/// The key of a `func_model` that names its model's id (spec 6.8).
pub const MODEL_ID_KEY: &str = "model_id";

/// The worldspawn keys of the six sky sides, in spec 6.10's order: left,
/// right, top, bottom, front, back. The side file's `sky_used` follows it.
pub const SKY_SIDE_KEYS: [&str; 6] = [
    "SkyLeft",
    "SkyRight",
    "SkyTop",
    "SkyBottom",
    "SkyFront",
    "SkyBack",
];
/// The worldspawn key of the sky's rotation axis (spec 6.10).
pub const SKY_AXIS_KEY: &str = "SkyAxis";
/// The worldspawn key of the sky's rotation speed in degrees per minute
/// (spec 6.10).
pub const SKY_ROTATION_KEY: &str = "SkyRotation";
/// The worldspawn key of the sky's texture scale (spec 6.10).
pub const SKY_DRAW_SCALE_KEY: &str = "SkyDrawScale";
