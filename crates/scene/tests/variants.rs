//! Less common glTF content, and files this crate refuses.

mod support;

use std::error::Error;

use glam::{Quat, Vec3};
use scene::{AlphaMode, Filter, Interpolation, Keys, LightKind, Scene, SceneError, Wrap};
use serde_json::{Value, json};
use support::Glb;

fn triangle(glb: &mut Glb) -> Value {
    let positions = glb.floats("VEC3", &[0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0]);
    json!({ "attributes": { "POSITION": positions } })
}

fn refused(root: impl FnOnce(&mut Glb) -> Value) -> String {
    let mut glb = Glb::default();
    let root = root(&mut glb);
    match Scene::from_glb(&glb.finish(root)) {
        Err(error) => error.to_string(),
        Ok(_) => panic!("the file was accepted"),
    }
}

#[test]
fn materials_samplers_and_lights() {
    let mut glb = Glb::default();
    let primitive = triangle(&mut glb);
    let png = glb.raw(&support::tiny_png());
    let file = glb.finish(json!({
        "images": [{ "bufferView": png, "mimeType": "image/png" }],
        "samplers": [
            { "wrapS": 33648, "minFilter": 9728 },
            { "minFilter": 9984 },
            {}
        ],
        "textures": [{ "sampler": 0, "source": 0 }, { "sampler": 1, "source": 0 },
                     { "sampler": 2, "source": 0 }],
        "materials": [
            { "alphaMode": "BLEND", "doubleSided": true, "emissiveFactor": [1.0, 0.0, 0.0],
              "pbrMetallicRoughness": { "baseColorFactor": [0.5, 0.5, 0.5, 0.25],
                                        "baseColorTexture": { "index": 0 } } },
            { "alphaMode": "MASK", "alphaCutoff": 0.75,
              "pbrMetallicRoughness": { "baseColorTexture": { "index": 1 } } },
            { "pbrMetallicRoughness": { "baseColorTexture": { "index": 2 } } }
        ],
        "meshes": [{ "primitives": [primitive] }],
        "extensionsUsed": ["KHR_lights_punctual"],
        "extensions": { "KHR_lights_punctual": { "lights": [
            { "type": "spot", "spot": { "innerConeAngle": 0.1, "outerConeAngle": 0.5 } },
            { "type": "directional", "intensity": 3.0 }
        ] } },
        "nodes": [
            { "mesh": 0 },
            { "extensions": { "KHR_lights_punctual": { "light": 0 } },
              "rotation": Quat::from_rotation_y(std::f32::consts::FRAC_PI_2).to_array() },
            { "extensions": { "KHR_lights_punctual": { "light": 1 } } }
        ],
        "scenes": [{ "nodes": [0, 1, 2] }]
    }));
    let scene = Scene::from_glb(&file).unwrap();
    let primitive = &scene.meshes[0].primitives[0];
    assert_eq!(primitive.normals[0], [0.0, 0.0, 1.0]); // made from the face
    assert_eq!(primitive.uvs[0], [0.0, 0.0]);
    assert_eq!(primitive.material, None);

    let [blend, mask, plain] = &scene.materials[..] else {
        panic!()
    };
    assert_eq!(blend.alpha, AlphaMode::Blend);
    assert!(blend.double_sided);
    assert_eq!(blend.emissive, Vec3::X);
    assert_eq!(blend.base_color.w, 0.25);
    let sampler = blend.texture.unwrap().sampler;
    assert_eq!(
        (sampler.wrap_u, sampler.min, sampler.mipmaps),
        (Wrap::MirroredRepeat, Filter::Nearest, false)
    );
    assert_eq!(mask.alpha, AlphaMode::Mask { cutoff: 0.75 });
    let sampler = mask.texture.unwrap().sampler;
    assert_eq!((sampler.min, sampler.mipmaps), (Filter::Nearest, true));
    assert_eq!(plain.texture.unwrap().sampler, scene::Sampler::default());
    assert_eq!(scene::Material::default().alpha, AlphaMode::Opaque);

    assert_eq!(
        scene.lights[0].kind,
        LightKind::Spot {
            inner_cone: 0.1,
            outer_cone: 0.5
        }
    );
    assert_eq!(scene.lights[1].kind, LightKind::Directional);
    let placed = scene.placed_lights();
    assert!(
        placed[0].direction.abs_diff_eq(Vec3::NEG_X, 1e-6),
        "{}",
        placed[0].direction
    );
    assert_eq!(placed[1].direction, Vec3::NEG_Z);
}

#[test]
fn step_and_cubic_animation_tracks() {
    let mut glb = Glb::default();
    let times = glb.floats("SCALAR", &[0.0, 1.0]);
    let steps = glb.floats("VEC3", &[1.0, 1.0, 1.0, 2.0, 2.0, 2.0]);
    let cubic = glb.floats("VEC3", &[0.0; 18]);
    let file = glb.finish(json!({
        "nodes": [{ "name": "a" }],
        "scenes": [{ "nodes": [0] }],
        "animations": [{
            "channels": [{ "sampler": 0, "target": { "node": 0, "path": "scale" } },
                         { "sampler": 1, "target": { "node": 0, "path": "translation" } }],
            "samplers": [{ "input": times, "output": steps, "interpolation": "STEP" },
                         { "input": times, "output": cubic, "interpolation": "CUBICSPLINE" }]
        }]
    }));
    let scene = Scene::from_glb(&file).unwrap();
    let animation = &scene.animations[0];
    assert_eq!(animation.name, None);
    let Keys::Scale(scale) = &animation.channels[0].keys else {
        panic!()
    };
    assert_eq!(scale.interpolation, Interpolation::Step);
    assert_eq!(scale.sample(0.5), Some(Vec3::ONE));
    let Keys::Translation(moves) = &animation.channels[1].keys else {
        panic!()
    };
    assert_eq!(moves.interpolation, Interpolation::CubicSpline);
    assert_eq!(moves.values.len(), 6);
    assert_eq!(scene.node_by_name("a"), Some(0));
    assert_eq!(scene.node_by_name("b"), None);
    assert_eq!(scene.bounds(), None);
}

#[test]
fn refused_content_is_explained() {
    let message = refused(|glb| {
        let positions = glb.floats("VEC3", &[0.0; 9]);
        json!({ "meshes": [{ "primitives": [{ "attributes": { "POSITION": positions }, "mode": 0 }] }] })
    });
    assert!(message.contains("only triangle lists"), "{message}");

    let message = refused(|glb| {
        let png = glb.raw(b"\xff\xd8 jpeg");
        json!({ "images": [{ "bufferView": png, "mimeType": "image/jpeg" }] })
    });
    assert!(message.contains("only PNG"), "{message}");

    let message = refused(|_| json!({ "images": [{ "uri": "rock.png" }] }));
    assert!(message.contains("external images"), "{message}");

    let message = refused(|glb| {
        let positions = glb.floats("VEC3", &[0.0; 9]);
        let indices = glb.shorts("SCALAR", &[0, 1, 7]);
        json!({ "meshes": [{ "primitives": [
            { "attributes": { "POSITION": positions }, "indices": indices }] }] })
    });
    assert!(message.contains("out of range"), "{message}");

    let message = refused(|glb| {
        let positions = glb.floats("VEC3", &[0.0; 6]);
        json!({ "meshes": [{ "primitives": [{ "attributes": { "POSITION": positions } }] }] })
    });
    assert!(message.contains("multiple of 3"), "{message}");

    let message = refused(|glb| {
        let times = glb.floats("SCALAR", &[1.0, 0.0]);
        let moves = glb.floats("VEC3", &[0.0; 6]);
        json!({
            "nodes": [{}],
            "animations": [{
                "channels": [{ "sampler": 0, "target": { "node": 0, "path": "translation" } }],
                "samplers": [{ "input": times, "output": moves }] }]
        })
    });
    assert!(message.contains("must rise"), "{message}");
}

#[test]
fn errors_read_well() {
    let error = Scene::from_glb(b"nonsense").unwrap_err();
    assert!(error.to_string().starts_with("not a valid glTF file"));
    assert!(error.source().is_none());

    let external = br#"{"asset":{"version":"2.0"},"buffers":[{"byteLength":4,"uri":"a.bin"}]}"#;
    let error = Scene::from_glb(external).unwrap_err();
    assert_eq!(
        error.to_string(),
        "unsupported glTF content: external buffers are not read"
    );

    let missing = assets::AssetError::NotFound(assets::AssetPath::new("a.glb").unwrap());
    let error = SceneError::from(missing);
    assert!(error.source().is_some());
    assert!(error.to_string().contains("a.glb"));

    let image = SceneError::Image {
        index: 3,
        reason: "broken".into(),
    };
    assert_eq!(image.to_string(), "image 3: broken");
}
