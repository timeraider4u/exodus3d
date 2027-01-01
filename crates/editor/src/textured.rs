//! Draws the Texture View panes: the quick build through the 3D views'
//! camera, with the engine's renderer, into one texture per pane that the
//! egui painter then shows where the pane is.

use brush::build::DEFAULT_METRES_PER_UNIT;
use egui::Rect;
use render::{DrawItem, Frame, ModelHandle, PointLight, Renderer, wgpu};
use scene::glam::{Mat4, Vec3};

use crate::editor::Editor;
use crate::painter::{Painter, TEXTURE_FORMAT};
use crate::panes::{PANE_COUNT, Pane, texture_id};
use crate::preview::Build;

/// How bright the light that reaches every face shows a texture, as a
/// share of its own brightness: enough to see every face, also where the
/// level's lights do not reach, such as from outside. The level's lights
/// add to it.
const AMBIENT_SHARE: f32 = 0.5;

/// A build on the GPU.
struct Uploaded {
    /// The build's number.
    number: u64,
    /// `None` when the renderer refused the build.
    model: Option<ModelHandle>,
    nodes: Vec<Mat4>,
    lights: Vec<PointLight>,
}

/// A pane's texture, and its size in pixels.
struct PaneTexture {
    size: (u32, u32),
    texture: wgpu::Texture,
}

/// The renderer and what it draws the Texture View panes with.
pub(crate) struct TexturedViews {
    renderer: Renderer,
    uploaded: Option<Uploaded>,
    textures: [Option<PaneTexture>; PANE_COUNT],
}

impl TexturedViews {
    pub(crate) fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> Self {
        Self {
            renderer: Renderer::new(device.clone(), queue.clone(), TEXTURE_FORMAT),
            uploaded: None,
            textures: Default::default(),
        }
    }

    /// Draws each Texture View pane of `editor`'s last frame into its
    /// texture, and hands new textures to `painter`. Returns how many
    /// panes it drew.
    pub(crate) fn draw(
        &mut self,
        editor: &Editor,
        pixels_per_point: f32,
        painter: &mut Painter,
    ) -> usize {
        let Some(build) = editor.preview_build() else {
            return 0;
        };
        let Self {
            renderer,
            uploaded,
            textures,
        } = self;
        if uploaded.as_ref().is_some_and(|u| u.number != build.number)
            && let Some(model) = uploaded.take().and_then(|u| u.model)
        {
            renderer.remove_model(model);
        }
        let uploaded = uploaded.get_or_insert_with(|| upload(renderer, build));
        let items: Vec<DrawItem<'_>> = uploaded
            .model
            .iter()
            .map(|&model| DrawItem {
                model,
                nodes: &uploaded.nodes,
                world: true,
            })
            .collect();
        let rects = editor.pane_rects();
        let mut drawn = 0;
        for (i, pane) in editor.panes().into_iter().enumerate() {
            if pane != Pane::Textured {
                continue;
            }
            let max_side = renderer.device().limits().max_texture_dimension_2d;
            let size = pixels(rects[i], pixels_per_point, max_side);
            let texture = pane_texture(renderer.device(), &mut textures[i], size, |t| {
                painter.set_texture(renderer.device(), texture_id(i), t);
            });
            let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
            let defaults = Frame::default();
            let frame = Frame {
                camera: editor.camera().to_render(size, DEFAULT_METRES_PER_UNIT),
                ambient: Vec3::splat(AMBIENT_SHARE / defaults.exposure),
                lights: &uploaded.lights,
                items: &items,
                ..defaults
            };
            renderer.render(&view, size, &frame);
            drawn += 1;
        }
        drawn
    }
}

/// Puts `build` on the GPU.
fn upload(renderer: &mut Renderer, build: &Build) -> Uploaded {
    Uploaded {
        number: build.number,
        model: renderer.upload_model(&build.scene).ok(),
        nodes: build.scene.world_matrices(),
        lights: PointLight::all_in(&build.scene),
    }
}

/// The size of `rect` in pixels, at least one and at most `max_side`.
fn pixels(rect: Rect, pixels_per_point: f32, max_side: u32) -> (u32, u32) {
    let side = |points: f32| {
        let pixels = (points * pixels_per_point).round();
        if pixels.is_finite() && pixels >= 1.0 {
            (pixels as u32).min(max_side)
        } else {
            1
        }
    };
    (side(rect.width()), side(rect.height()))
}

/// The texture in `slot`, made anew when it is not `size` pixels large;
/// `made` is told of a new one.
fn pane_texture<'a>(
    device: &wgpu::Device,
    slot: &'a mut Option<PaneTexture>,
    size: (u32, u32),
    made: impl FnOnce(&wgpu::Texture),
) -> &'a wgpu::Texture {
    if slot.as_ref().is_some_and(|t| t.size != size) {
        *slot = None;
    }
    let pane = slot.get_or_insert_with(|| {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("texture view"),
            size: wgpu::Extent3d {
                width: size.0,
                height: size.1,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: TEXTURE_FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                | wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        made(&texture);
        PaneTexture { size, texture }
    });
    &pane.texture
}

#[cfg(test)]
mod tests {
    use super::{TexturedViews, pixels};
    use crate::painter::gpu_tests::device;
    use crate::painter::{Painter, TEXTURE_FORMAT};
    use crate::{Editor, Pane};
    use edit::{Command, Document};
    use egui::{Event, Key, Modifiers, RawInput, Rect, pos2};
    use render::wgpu;

    /// Bytes per row of a copy out of a texture: wgpu's alignment.
    const ROW: u32 = wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
    /// The pane that shows the Texture View.
    const PANE: usize = 1;

    /// The texel of `texture` at `x`, `y`.
    fn texel(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        texture: &wgpu::Texture,
        x: u32,
        y: u32,
    ) -> [u8; 4] {
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("read back"),
            size: u64::from(ROW),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture,
                mip_level: 0,
                origin: wgpu::Origin3d { x, y, z: 0 },
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(ROW),
                    rows_per_image: Some(1),
                },
            },
            wgpu::Extent3d {
                width: 1,
                height: 1,
                depth_or_array_layers: 1,
            },
        );
        queue.submit([encoder.finish()]);
        buffer.map_async(wgpu::MapMode::Read, .., |result| result.unwrap());
        device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
        let bytes = buffer.get_mapped_range(..).unwrap().to_vec();
        [bytes[0], bytes[1], bytes[2], bytes[3]]
    }

    #[test]
    fn a_texture_view_pane_shows_the_level_where_the_camera_looks() {
        let Some(gpu) = device() else { return };
        let (device, queue) = gpu;
        let mut document = Document::new();
        let (min, max) = ([0.0; 3], [256.0; 3]);
        document.apply(Command::AddBox { min, max }).expect("added");
        // Opened from its files, the level has no changes to ask about.
        let mut editor = Editor::with_document(Document::open(document.level()));
        editor.set_pane(PANE, Pane::Textured);
        let ctx = egui::Context::default();
        let frame = |editor: &mut Editor, events: Vec<Event>| {
            let input = RawInput {
                screen_rect: Some(Rect::from_min_max(pos2(0.0, 0.0), pos2(800.0, 600.0))),
                events,
                ..RawInput::default()
            };
            ctx.run_ui(input, |ui| editor.ui(ui))
                .drop_without_applying_deltas();
        };
        frame(&mut editor, Vec::new());
        assert_eq!(editor.builds(), 1, "built for the pane");
        let mut painter = Painter::new(&device, TEXTURE_FORMAT);
        let mut views = TexturedViews::new(&device, &queue);
        assert_eq!(views.draw(&editor, 1.0, &mut painter), 1);
        assert_eq!(
            views.draw(&editor, 1.0, &mut painter),
            1,
            "again, same build"
        );
        let pane = views.textures[PANE].as_ref().expect("made");
        let (w, h) = pane.size;
        let centre = texel(&device, &queue, &pane.texture, w / 2, h / 2);
        let corner = texel(&device, &queue, &pane.texture, 0, 0);
        assert_ne!(
            centre, corner,
            "the box in the middle, the background around it"
        );
        assert!(views.textures[0].is_none(), "the Top pane needs no texture");
        let new = Event::Key {
            key: Key::N,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::COMMAND,
        };
        frame(&mut editor, vec![new]);
        frame(&mut editor, Vec::new());
        assert_eq!(editor.builds(), 2, "built again for the new level");
        assert_eq!(views.draw(&editor, 1.0, &mut painter), 1);
        let pane = views.textures[PANE].as_ref().expect("kept");
        let centre = texel(&device, &queue, &pane.texture, w / 2, h / 2);
        assert_eq!(centre, corner, "the empty level shows only the background");
    }

    #[test]
    fn a_pane_is_at_least_one_pixel_and_at_most_the_largest_texture() {
        let rect = Rect::from_min_max(pos2(0.0, 0.0), pos2(100.5, 40.0));
        assert_eq!(pixels(rect, 2.0, 4096), (201, 80));
        assert_eq!(pixels(rect, 2.0, 64), (64, 64));
        assert_eq!(pixels(Rect::NOTHING, 1.0, 64), (1, 1));
    }
}
