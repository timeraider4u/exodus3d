//! Draws models headless and checks the pixels: skinning, blending,
//! overlay images, refused models and textures.

mod support;

use render::{DrawItem, Frame, Overlay, WHITE};
use scene::glam::{Mat4, Quat, Vec3, Vec4};
use support::{camera, pixel, square, target};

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
