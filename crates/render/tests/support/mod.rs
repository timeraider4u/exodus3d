//! A headless render target and a small square scene shared by the GPU
//! tests. Where no graphics adapter is available, `target` returns `None`
//! and the tests are skipped with a note.

#![allow(
    dead_code,
    unreachable_pub,
    reason = "each test file uses a different part of this module"
)]

use render::{Camera, Frame, Renderer, wgpu};
use scene::glam::{Mat4, Vec3};
use scene::{Material, Mesh, Node, Primitive, Scene, Skin, Transform};

pub const SIZE: u32 = 64;

pub struct Target {
    pub renderer: Renderer,
    texture: wgpu::Texture,
    view: wgpu::TextureView,
}

pub fn target() -> Option<Target> {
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
    pub fn draw(&mut self, frame: &Frame<'_>) -> Vec<[u8; 4]> {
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

pub fn pixel(pixels: &[[u8; 4]], x: u32, y: u32) -> [u8; 4] {
    pixels[(y * SIZE + x) as usize]
}

/// A 2 m square in the XY plane facing +Z, its nodes as given.
pub fn square(skinned: bool) -> Scene {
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

pub fn camera() -> Camera {
    Camera::looking_at(Vec3::new(0.0, 0.0, 3.0), Vec3::ZERO)
}
