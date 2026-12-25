use scene::glam::{Mat4, Vec3};

use crate::{Camera, ModelHandle, Overlay, PointLight};

/// Distance fog (requirement 7.9): from `start` it blends towards `color`,
/// and beyond `end` everything is `color`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Fog {
    /// Linear RGB colour.
    pub color: Vec3,
    /// Distance from the camera where fog begins, in metres.
    pub start: f32,
    /// Distance where fog is complete, in metres.
    pub end: f32,
}

/// One model to draw this frame.
#[derive(Debug, Clone, Copy)]
pub struct DrawItem<'a> {
    /// The uploaded model.
    pub model: ModelHandle,
    /// Each node's world matrix, by node index, as
    /// [`scene::Pose::world_matrices`] or [`scene::Scene::world_matrices`]
    /// give them. Nodes past the end of the list are not drawn.
    pub nodes: &'a [Mat4],
    /// Whether this is level geometry, which lights flagged as not
    /// lighting the world skip (requirement 7.4).
    pub world: bool,
}

/// Everything that one frame shows.
#[derive(Debug, Clone, Copy)]
pub struct Frame<'a> {
    /// Where the view is drawn from.
    pub camera: Camera,
    /// Linear RGB colour where nothing is drawn.
    pub clear_color: Vec3,
    /// Linear RGB colour of sky surfaces.
    pub sky_color: Vec3,
    /// Light that reaches every surface, in the same units as a light's
    /// candela at one metre.
    pub ambient: Vec3,
    /// Scale from light to screen brightness; values are then compressed
    /// smoothly so that bright areas do not clip.
    pub exposure: f32,
    /// Display brightness correction (requirement 7.11): 1 is none, larger
    /// values brighten dark tones.
    pub gamma: f32,
    /// Distance fog, if any.
    pub fog: Option<Fog>,
    /// The lights of this frame.
    pub lights: &'a [PointLight],
    /// The models to draw.
    pub items: &'a [DrawItem<'a>],
    /// 2D images and text drawn on top.
    pub overlay: Option<&'a Overlay>,
}

impl Default for Frame<'_> {
    fn default() -> Self {
        Self {
            camera: Camera::default(),
            clear_color: Vec3::new(0.02, 0.02, 0.03),
            sky_color: Vec3::new(0.25, 0.35, 0.55),
            ambient: Vec3::splat(40.0),
            exposure: 1.0 / 800.0,
            gamma: 1.0,
            fog: None,
            lights: &[],
            items: &[],
            overlay: None,
        }
    }
}

/// What a frame cost (requirement 11.2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct FrameStats {
    /// Mesh draw calls.
    pub draws: u32,
    /// Triangles sent to the GPU.
    pub triangles: u64,
    /// Mesh pieces skipped because they were out of view.
    pub culled: u32,
    /// Overlay quads.
    pub overlay_quads: u32,
}
