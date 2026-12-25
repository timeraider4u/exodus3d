//! A small actor body and motion shared by the actor and motion tests.

#![allow(
    dead_code,
    unreachable_pub,
    reason = "each test file uses a different part of this module"
)]

use legacy_formats::actor::{Body, Bone, Material, Normal, Transform, Triangle, Vertex};
use legacy_formats::motion::{
    Event, KeyList, Motion, Path, RotationInterpolation, TranslationInterpolation, name_checksum,
};
use legacy_formats::writers;

const IDENTITY: [[f32; 3]; 3] = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];

/// Two bones (a root and a child 10 units up), one textured triangle on
/// the root, one material with a bitmap.
pub fn body() -> Body {
    let vertex = |position, bone| Vertex {
        position,
        uv: [0.0, 1.0],
        level_mask: 1,
        bone,
    };
    Body {
        vertices: vec![
            vertex([0.0, 0.0, 0.0], 0),
            vertex([1.0, 0.0, 0.0], 0),
            vertex([0.0, 1.0, 0.0], 1),
        ],
        normals: vec![Normal {
            normal: [0.0, 0.0, 1.0],
            level_mask: 1,
            bone: 0,
        }],
        bones: vec![
            Bone {
                name: "ROOT".to_owned(),
                min: [0.0; 3],
                max: [1.0, 0.0, 0.0],
                attachment: Transform {
                    rotation: IDENTITY,
                    translation: [0.0; 3],
                },
                parent: None,
            },
            Bone {
                name: "TOP".to_owned(),
                min: [0.0, 1.0, 0.0],
                max: [0.0, 1.0, 0.0],
                attachment: Transform {
                    rotation: IDENTITY,
                    translation: [0.0, 10.0, 0.0],
                },
                parent: Some(0),
            },
        ],
        materials: vec![Material {
            name: "Skin".to_owned(),
            has_bitmap: true,
            color: [255.0, 128.0, 0.0],
        }],
        levels: vec![vec![Triangle {
            vertices: [0, 1, 2],
            normals: [0, 0, 0],
            material: 0,
        }]],
        bitmaps: vec![(0, writers::bmp(1, 1, 24, &[], &[30, 20, 10], false))],
    }
}

pub fn motion() -> Motion {
    Motion {
        name: "Wave".to_owned(),
        maintain_names: true,
        name_checksum: name_checksum(&["TOP".to_owned(), "ROOT".to_owned()]),
        bone_names: Some(vec!["TOP".to_owned(), "ROOT".to_owned()]),
        events: vec![
            Event {
                time: 0.0,
                text: "step".to_owned(),
            },
            Event {
                time: 0.5,
                text: "".to_owned(),
            },
        ],
        paths: vec![
            Path {
                rotation: Some(KeyList {
                    interpolation: RotationInterpolation::Slerp,
                    looped: false,
                    times: vec![0.0, 1.0],
                    values: vec![[1.0, 0.0, 0.0, 0.0], [0.0, 0.0, 0.0, 1.0]],
                }),
                translation: Some(KeyList {
                    interpolation: TranslationInterpolation::Hermite,
                    looped: true,
                    times: vec![0.0, 0.5, 1.0],
                    values: vec![[0.0; 3], [1.0, 2.0, 3.0], [0.0; 3]],
                }),
            },
            Path::default(),
        ],
    }
}
