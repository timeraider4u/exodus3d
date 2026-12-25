//! Draws a lit square headless and checks the pixels: clear colour,
//! ambient and point lights, fog, the far clip and the overlay.

mod support;

use render::{Camera, DrawItem, Fog, Frame, Overlay, PointLight, WHITE};
use scene::glam::{Mat4, Vec3};
use support::{camera, pixel, square, target};

#[test]
fn clear_colour_ambient_and_lights() {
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
}

#[test]
fn fog_far_clip_overlay_and_removed_models() {
    let Some(mut t) = target() else { return };
    let model = t.renderer.upload_model(&square(false)).unwrap();
    let nodes = [Mat4::IDENTITY];
    let items = [DrawItem {
        model,
        nodes: &nodes,
        world: true,
    }];
    let dark = Frame {
        camera: camera(),
        items: &items,
        clear_color: Vec3::ZERO,
        ..Frame::default()
    };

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
