//! Draws small scenes headless and checks the pixels. Skipped, with a
//! note, where no graphics adapter is available.

use render::{Camera, DrawItem, Fog, Frame, Overlay, PointLight, Renderer, WHITE, wgpu};
use scene::glam::{Mat4, Quat, Vec3, Vec4};
use scene::{Material, Mesh, Node, Primitive, Scene, Skin, Transform};

const SIZE: u32 = 64;

struct Target {
    renderer: Renderer,
    texture: wgpu::Texture,
    view: wgpu::TextureView,
}

fn target() -> Option<Target> {
    let instance =
        wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());
    let (_, device, queue) = match pollster::block_on(render::request_device(&instance, None)) {
        Ok(found) => found,
        Err(error) if std::env::var_os("RENDER_TESTS_REQUIRE_GPU").is_none() => {
            eprintln!("skipped: {error}");
            return None;
        }
        Err(error) => panic!("RENDER_TESTS_REQUIRE_GPU is set, but: {error}"),
    };
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("target"),
        size: wgpu::Extent3d {
            width: SIZE,
            height: SIZE,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8UnormSrgb,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
    let renderer = Renderer::new(device, queue, wgpu::TextureFormat::Rgba8UnormSrgb);
    Some(Target {
        renderer,
        texture,
        view,
    })
}

impl Target {
    fn draw(&mut self, frame: &Frame<'_>) -> Vec<[u8; 4]> {
        self.renderer.render(&self.view, (SIZE, SIZE), frame);
        let device = self.renderer.device();
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("read back"),
            size: u64::from(SIZE * SIZE * 4),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        encoder.copy_texture_to_buffer(
            self.texture.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(SIZE * 4),
                    rows_per_image: Some(SIZE),
                },
            },
            wgpu::Extent3d {
                width: SIZE,
                height: SIZE,
                depth_or_array_layers: 1,
            },
        );
        self.renderer.queue().submit([encoder.finish()]);
        buffer.map_async(wgpu::MapMode::Read, .., |result| result.unwrap());
        device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
        let bytes = buffer.get_mapped_range(..).unwrap().to_vec();
        bytes.as_chunks::<4>().0.to_vec()
    }
}

fn pixel(pixels: &[[u8; 4]], x: u32, y: u32) -> [u8; 4] {
    pixels[(y * SIZE + x) as usize]
}

/// A 2 m square in the XY plane facing +Z, its nodes as given.
fn square(skinned: bool) -> Scene {
    let positions = vec![
        [-1.0, -1.0, 0.0],
        [1.0, -1.0, 0.0],
        [1.0, 1.0, 0.0],
        [-1.0, 1.0, 0.0],
    ];
    let joints = if skinned {
        vec![[0, 0, 0, 0]; 4]
    } else {
        vec![]
    };
    let weights = if skinned {
        vec![[1.0, 0.0, 0.0, 0.0]; 4]
    } else {
        vec![]
    };
    let primitive = Primitive {
        positions,
        normals: vec![[0.0, 0.0, 1.0]; 4],
        uvs: vec![[0.0, 0.0]; 4],
        joints,
        weights,
        indices: vec![0, 1, 2, 0, 2, 3],
        material: Some(0),
        min: Vec3::new(-1.0, -1.0, 0.0),
        max: Vec3::new(1.0, 1.0, 0.0),
    };
    let node = |mesh, skin| Node {
        name: None,
        transform: Transform::IDENTITY,
        parent: None,
        children: vec![],
        mesh,
        skin,
        light: None,
        extras: None,
    };
    let mut scene = Scene {
        nodes: vec![node(Some(0), skinned.then_some(0))],
        roots: vec![0],
        meshes: vec![Mesh {
            name: None,
            primitives: vec![primitive],
        }],
        materials: vec![Material::default()],
        ..Scene::default()
    };
    if skinned {
        scene.nodes.push(node(None, None)); // the joint
        scene.roots.push(1);
        scene.skins.push(Skin {
            name: None,
            joints: vec![1],
            inverse_bind: vec![Mat4::IDENTITY],
        });
    }
    scene
}

fn camera() -> Camera {
    Camera::looking_at(Vec3::new(0.0, 0.0, 3.0), Vec3::ZERO)
}

#[test]
fn clear_light_fog_and_overlay() {
    let Some(mut t) = target() else { return };
    let model = t.renderer.upload_model(&square(false)).unwrap();
    let nodes = [Mat4::IDENTITY];
    let items = [DrawItem {
        model,
        nodes: &nodes,
        world: true,
    }];

    let empty = t.draw(&Frame {
        clear_color: Vec3::new(0.0, 0.0, 1.0),
        ..Frame::default()
    });
    assert_eq!(pixel(&empty, 32, 32), [0, 0, 255, 255]);

    let dark = Frame {
        camera: camera(),
        items: &items,
        clear_color: Vec3::ZERO,
        ..Frame::default()
    };
    let unlit = t.draw(&dark);
    let centre = pixel(&unlit, 32, 32);
    assert!(centre[0] > 0 && centre[0] < 128, "ambient only: {centre:?}");
    assert_eq!(pixel(&unlit, 1, 1), [0, 0, 0, 255]); // off the square

    let lights = [PointLight {
        position: Vec3::new(0.0, 0.0, 1.0),
        color: Vec3::new(1.0, 0.0, 0.0),
        intensity: 2000.0,
        range: 5.0,
        lights_world: true,
    }];
    let lit = t.draw(&Frame {
        lights: &lights,
        ..dark
    });
    let red = pixel(&lit, 32, 32);
    assert!(
        red[0] > centre[0] + 50 && red[1] == centre[1],
        "lit {red:?}, unlit {centre:?}"
    );

    let skip = [PointLight {
        lights_world: false,
        ..lights[0]
    }];
    assert_eq!(
        pixel(
            &t.draw(&Frame {
                lights: &skip,
                ..dark
            }),
            32,
            32
        ),
        centre
    );

    let fog = Fog {
        color: Vec3::new(0.0, 1.0, 0.0),
        start: 0.0,
        end: 1.0,
    };
    let fogged = t.draw(&Frame {
        fog: Some(fog),
        ..dark
    });
    assert_eq!(pixel(&fogged, 32, 32), [0, 255, 0, 255]);

    let far = Frame {
        camera: Camera {
            far: 2.0,
            ..camera()
        },
        ..dark
    };
    assert_eq!(pixel(&t.draw(&far), 32, 32), [0, 0, 0, 255]); // beyond the far clip

    let mut overlay = Overlay::new();
    overlay.rect([0.0, 0.0, 8.0, 8.0], [1.0, 0.0, 1.0, 1.0]);
    overlay.text(&render::BitmapFont::DEBUG, 8.0, 40.0, 2.0, WHITE, "###");
    let with_overlay = t.draw(&Frame {
        overlay: Some(&overlay),
        ..dark
    });
    assert_eq!(pixel(&with_overlay, 2, 2), [255, 0, 255, 255]);
    let text = (40..56).flat_map(|y| (8..56).map(move |x| (x, y)));
    assert!(
        text.into_iter()
            .any(|(x, y)| pixel(&with_overlay, x, y) == [255; 4])
    );

    t.renderer.remove_model(model);
    assert_eq!(pixel(&t.draw(&dark), 32, 32), [0, 0, 0, 255]);
}

#[test]
fn skinned_meshes_follow_their_joints_and_blending() {
    let Some(mut t) = target() else { return };
    let model = t.renderer.upload_model(&square(true)).unwrap();
    // The joint moves the square 1.5 m to the right: the centre is empty,
    // the right side covered.
    let nodes = [Mat4::IDENTITY, Mat4::from_translation(Vec3::X * 1.5)];
    let items = [DrawItem {
        model,
        nodes: &nodes,
        world: false,
    }];
    let frame = Frame {
        camera: camera(),
        items: &items,
        clear_color: Vec3::ZERO,
        ..Frame::default()
    };
    let pixels = t.draw(&frame);
    assert_eq!(pixel(&pixels, 20, 32), [0, 0, 0, 255]);
    assert_ne!(pixel(&pixels, 50, 32), [0, 0, 0, 255]);

    // A half-transparent square over a plain one.
    let mut glass = square(false);
    glass.materials[0].alpha = scene::AlphaMode::Blend;
    glass.materials[0].base_color = Vec4::new(1.0, 1.0, 1.0, 0.5);
    glass.materials[0].emissive = Vec3::ONE * 10.0;
    let glass = t.renderer.upload_model(&glass).unwrap();
    let back = t.renderer.upload_model(&square(false)).unwrap();
    let near = [Mat4::from_rotation_translation(
        Quat::IDENTITY,
        Vec3::Z * 0.5,
    )];
    let flat = [Mat4::IDENTITY];
    let items = [
        DrawItem {
            model: glass,
            nodes: &near,
            world: true,
        },
        DrawItem {
            model: back,
            nodes: &flat,
            world: true,
        },
    ];
    let frame = Frame {
        camera: camera(),
        items: &items,
        clear_color: Vec3::ZERO,
        ..Frame::default()
    };
    let behind = pixel(
        &t.draw(&Frame {
            items: &items[1..],
            ..frame
        }),
        32,
        32,
    );
    let through = pixel(&t.draw(&frame), 32, 32);
    assert!(
        through[0] > behind[0] && through[0] < 255,
        "{through:?} over {behind:?}"
    );
}

#[test]
fn overlay_images_and_refused_models() {
    let Some(mut t) = target() else { return };
    let image = scene::Image {
        name: Some("green".into()),
        width: 2,
        height: 2,
        rgba: [0, 255, 0, 255].repeat(4),
    };
    let handle = t.renderer.upload_image(&image, true);
    let mut overlay = Overlay::new();
    overlay.image(handle, [0.0, 0.0, 16.0, 16.0], WHITE);
    let frame = Frame {
        overlay: Some(&overlay),
        clear_color: Vec3::ZERO,
        ..Frame::default()
    };
    assert_eq!(pixel(&t.draw(&frame), 4, 4), [0, 255, 0, 255]);
    t.renderer.remove_image(handle);
    t.renderer.remove_image(render::ImageHandle::WHITE); // built in: stays
    assert_eq!(pixel(&t.draw(&frame), 4, 4), [0, 0, 0, 255]);

    let mut big = square(true);
    big.skins[0].joints = vec![1; 129];
    big.skins[0].inverse_bind = vec![Mat4::IDENTITY; 129];
    let error = t.renderer.upload_model(&big).unwrap_err();
    assert_eq!(
        error.to_string(),
        "a skin has 129 joints; at most 128 are drawn"
    );
}

#[test]
fn textures_are_sampled_and_masked_texels_are_cut_out() {
    let Some(mut t) = target() else { return };
    // Left texel opaque red, right texel fully transparent blue.
    let mut scene = square(false);
    scene.images.push(scene::Image {
        name: Some("half".into()),
        width: 2,
        height: 1,
        rgba: vec![255, 0, 0, 255, 0, 0, 255, 0],
    });
    scene.meshes[0].primitives[0].uvs = vec![[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]];
    let nearest = scene::Filter::Nearest;
    scene.materials[0].texture = Some(scene::TextureRef {
        image: 0,
        sampler: scene::Sampler {
            wrap_u: scene::Wrap::ClampToEdge,
            wrap_v: scene::Wrap::ClampToEdge,
            mag: nearest,
            min: nearest,
            mipmaps: false,
        },
        tex_coord: 0,
    });
    scene.materials[0].alpha = scene::AlphaMode::Mask { cutoff: 0.5 };
    let model = t.renderer.upload_model(&scene).unwrap();
    let nodes = [Mat4::IDENTITY];
    let items = [DrawItem {
        model,
        nodes: &nodes,
        world: false,
    }];
    let pixels = t.draw(&Frame {
        camera: camera(),
        items: &items,
        ambient: Vec3::ONE,
        exposure: 1.0,
        clear_color: Vec3::ZERO,
        ..Frame::default()
    });
    let left = pixel(&pixels, 24, 32);
    assert!(left[0] > 200 && left[1] < 30 && left[2] < 30, "{left:?}");
    assert_eq!(pixel(&pixels, 40, 32), [0, 0, 0, 255]);
}
