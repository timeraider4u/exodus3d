use glam::{Mat4, Quat, Vec3, Vec4};
use serde_json::json;

use crate::scene::{Light, LightKind, Node, Skin};
use crate::{
    AlphaMode, Animation, Channel, Filter, Image, Interpolation, Keys, Material, Mesh, Primitive,
    Sampler, Scene, SceneError, TextureRef, Track, Transform, Wrap,
};

fn node(name: &str, transform: Transform) -> Node {
    Node {
        name: Some(name.into()),
        transform,
        parent: None,
        children: Vec::new(),
        mesh: None,
        skin: None,
        light: None,
        extras: None,
    }
}

fn triangle(material: Option<usize>, skinned: bool) -> Primitive {
    let positions = vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 2.0, -1.0]];
    Primitive {
        normals: vec![[0.0, 0.0, 1.0]; 3],
        uvs: vec![[0.0, 0.0], [1.0, 0.0], [0.5, 1.0]],
        joints: if skinned {
            vec![[0, 1, 0, 0]; 3]
        } else {
            Vec::new()
        },
        weights: if skinned {
            vec![[0.75, 0.25, 0.0, 0.0]; 3]
        } else {
            Vec::new()
        },
        indices: vec![0, 1, 2],
        material,
        min: Vec3::new(0.0, 0.0, -1.0),
        max: Vec3::new(1.0, 2.0, 0.0),
        positions,
    }
}

/// Materials with and without a texture, sharing one image.
fn materials() -> Vec<Material> {
    let sharp = Sampler {
        wrap_u: Wrap::ClampToEdge,
        wrap_v: Wrap::MirroredRepeat,
        mag: Filter::Nearest,
        min: Filter::Nearest,
        mipmaps: false,
    };
    let textured = |sampler| {
        Some(TextureRef {
            image: 0,
            sampler,
            tex_coord: 0,
        })
    };
    vec![
        Material {
            name: Some("stone".into()),
            texture: textured(Sampler::default()),
            ..Material::default()
        },
        Material {
            name: Some("glass".into()),
            base_color: Vec4::new(0.5, 0.6, 0.7, 0.4),
            texture: textured(sharp),
            alpha: AlphaMode::Blend,
            double_sided: true,
            emissive: Vec3::new(0.1, 0.2, 0.3),
            ..Material::default()
        },
        Material {
            alpha: AlphaMode::Mask { cutoff: 0.25 },
            sky: true,
            extras: Some(json!({ "sky": true, "texture": "clouds" })),
            ..Material::default()
        },
    ]
}

/// An animation of all three properties.
fn animation() -> Animation {
    let track = |interpolation| Track {
        times: vec![0.0, 1.5],
        values: vec![Vec3::ZERO, Vec3::X],
        interpolation,
    };
    Animation {
        name: Some("open".into()),
        channels: vec![
            Channel {
                node: 0,
                keys: Keys::Translation(track(Interpolation::Linear)),
            },
            Channel {
                node: 1,
                keys: Keys::Rotation(Track {
                    times: vec![0.0, 1.5],
                    values: vec![Quat::IDENTITY, Quat::from_rotation_x(1.0)],
                    interpolation: Interpolation::Step,
                }),
            },
            Channel {
                node: 1,
                keys: Keys::Scale(track(Interpolation::Linear)),
            },
        ],
        start: 0.0,
        end: 1.5,
        extras: Some(json!({ "model": 1, "looped": false })),
    }
}

/// A scene with one of everything the writer handles.
fn everything() -> Scene {
    let mut root = node(
        "root",
        Transform::from_translation(Vec3::new(1.0, 2.0, 3.0)),
    );
    root.children = vec![1, 2];
    root.mesh = Some(0);
    root.extras = Some(json!({ "model": 0 }));
    let mut child = node(
        "child",
        Transform {
            translation: Vec3::Y,
            rotation: Quat::from_rotation_y(0.5),
            scale: Vec3::splat(2.0),
        },
    );
    child.parent = Some(0);
    child.mesh = Some(1);
    child.skin = Some(0);
    let mut lamp = node("lamp", Transform::IDENTITY);
    lamp.parent = Some(0);
    lamp.light = Some(1);
    let image = Image {
        name: Some("checks".into()),
        width: 2,
        height: 2,
        rgba: vec![255, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 255, 9, 9, 9, 128],
    };
    let light = |kind| Light {
        name: Some("light".into()),
        color: Vec3::new(1.0, 0.5, 0.25),
        intensity: 40.0,
        range: Some(6.0),
        kind,
        extras: None,
    };
    Scene {
        nodes: vec![root, child, lamp],
        roots: vec![0],
        meshes: vec![
            Mesh {
                name: Some("walls".into()),
                primitives: vec![triangle(Some(0), false), triangle(Some(1), false)],
            },
            Mesh {
                name: None,
                primitives: vec![triangle(Some(2), true), triangle(None, true)],
            },
        ],
        materials: materials(),
        images: vec![image],
        skins: vec![Skin {
            name: Some("bones".into()),
            joints: vec![0, 1],
            inverse_bind: vec![Mat4::IDENTITY, Mat4::from_translation(Vec3::NEG_Y)],
        }],
        animations: vec![animation()],
        lights: vec![
            light(LightKind::Point),
            light(LightKind::Spot {
                inner_cone: 0.25,
                outer_cone: 0.5,
            }),
            light(LightKind::Directional),
        ],
        extras: Some(json!({ "sky": { "axis": [0, 1, 0] } })),
    }
}

#[test]
fn a_written_scene_reads_back_the_same() {
    let scene = everything();
    let bytes = scene.to_glb("test").unwrap();
    let back = Scene::from_glb(&bytes).unwrap();
    assert_eq!(back.nodes.len(), scene.nodes.len());
    for (a, b) in back.nodes.iter().zip(&scene.nodes) {
        assert!(a.transform.rotation.abs_diff_eq(b.transform.rotation, 1e-6));
        let same = Node {
            transform: b.transform,
            ..a.clone()
        };
        assert_eq!(&same, b);
    }
    assert_eq!(back.meshes, scene.meshes);
    assert_eq!(back.materials, scene.materials);
    assert_eq!(back.images, scene.images);
    assert_eq!(back.skins, scene.skins);
    assert_eq!(back.animations, scene.animations);
    assert_eq!(back.lights, scene.lights);
    assert_eq!((back.roots, back.extras), (scene.roots, scene.extras));
}

#[test]
fn writing_is_repeatable() {
    let scene = everything();
    assert_eq!(scene.to_glb("a").unwrap(), scene.to_glb("a").unwrap());
}

#[test]
fn the_sky_mark_is_added_to_extras() {
    let mut scene = everything();
    scene.materials[2].extras = None;
    let back = Scene::from_glb(&scene.to_glb("test").unwrap()).unwrap();
    assert!(back.materials[2].sky);
    assert_eq!(back.materials[2].extras, Some(json!({ "sky": true })));
}

#[test]
fn bad_scenes_are_refused() {
    let mut no_vertices = everything();
    no_vertices.meshes[0].primitives[0] = Primitive::default();
    let mut no_image = everything();
    no_image.images.clear();
    let mut odd_sky = everything();
    odd_sky.materials[2].extras = Some(json!([1, 2]));
    for scene in [no_vertices, no_image, odd_sky] {
        assert!(matches!(scene.to_glb("test"), Err(SceneError::Write(_))));
    }
}
