//! A small level laid out as `migrate levels` writes one.

mod support;

use assets::{AssetPath, MemorySource};
use glam::Vec3;
use scene::{AlphaMode, EntityId, LightKind, ModelId, Pose, SceneError, Value, load_level};
use serde_json::json;
use support::{Glb, tiny_png};

fn level_glb() -> Vec<u8> {
    let mut glb = Glb::default();
    let image = glb.raw(&tiny_png());
    let positions = glb.floats("VEC3", &[0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, -1.0]);
    let normals = glb.floats("VEC3", &[0.0, 1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 0.0]);
    let uvs = glb.floats("VEC2", &[0.0, 0.0, 1.0, 0.0, 0.0, 1.0]);
    let indices = glb.shorts("SCALAR", &[0, 1, 2]);
    let times = glb.floats("SCALAR", &[0.0, 2.0]);
    let moves = glb.floats("VEC3", &[1.0, 0.0, 0.0, 1.0, 3.0, 0.0]);
    let primitive = json!({
        "attributes": { "POSITION": positions, "NORMAL": normals, "TEXCOORD_0": uvs },
        "indices": indices, "material": 0,
    });
    glb.finish(json!({
        "extensionsUsed": ["KHR_lights_punctual"],
        "extensions": { "KHR_lights_punctual": { "lights": [
            { "type": "point", "color": [1.0, 0.5, 0.25], "intensity": 100.0, "range": 4.0,
              "extras": { "light": 400.0, "style": "0" } }
        ] } },
        "images": [{ "bufferView": image, "mimeType": "image/png", "name": "rock" }],
        "samplers": [{ "magFilter": 9728, "minFilter": 9729, "wrapS": 33071, "wrapT": 10497 }],
        "textures": [{ "sampler": 0, "source": 0 }],
        "materials": [
            { "name": "rock", "pbrMetallicRoughness": { "baseColorTexture": { "index": 0 } },
              "alphaMode": "MASK", "extras": { "sky": false, "texture": "rock" } },
            { "name": "sky", "extras": { "sky": true } }
        ],
        "meshes": [{ "name": "world", "primitives": [primitive] },
                   { "name": "lift1", "primitives": [primitive] }],
        "animations": [{
            "name": "lift1", "extras": { "looped": false, "model": 1, "motion": "" },
            "channels": [{ "sampler": 0, "target": { "node": 1, "path": "translation" } }],
            "samplers": [{ "input": times, "output": moves, "interpolation": "LINEAR" }],
        }],
        "nodes": [
            { "name": "world", "mesh": 0, "extras": { "entity": null, "model": 0 } },
            { "name": "lift1", "mesh": 1, "translation": [1.0, 0.0, 0.0], "extras": {
                "model": 1,
                "entity": [["Model", "1"], ["classname", "%Model%"], ["%name%", "lift1"]] } },
            { "name": "Door1", "translation": [7.68, -1.92, 0.0], "extras": {
                "classname": "Door",
                "pairs": [["classname", "Door"], ["Model", "lift1"], ["Origin", "768 -192 0"],
                          ["%name%", "Door1"], ["Next", "Door2"], ["Speed", "2.5"]] } },
            { "name": "Door2", "extras": { "classname": "Door",
                "pairs": [["classname", "Door"], ["model", ""], ["%name%", "Door2"],
                          ["Tint", "255 0 51"], ["Loud", "1"]] } },
            { "name": "Odd1", "extras": { "classname": "Odd",
                "pairs": [["classname", "Odd"], ["Note", "hello"], ["Count", "4"], ["Size", "1.5"], ["Hue", "255 255 0"], ["Spot", "100 0 0"], ["Link", "Door1"], ["Mod", "lift1"]] } },
            { "name": "light1", "translation": [0.0, 2.0, 0.0],
              "extensions": { "KHR_lights_punctual": { "light": 0 } } },
            { "name": "root", "children": [0, 1, 2, 3, 4, 5] }
        ],
        "scene": 0,
        "scenes": [{ "nodes": [6], "extras": {
            "metres_per_unit": 0.01,
            "source": "compiled level",
            "world": [["TextureLib", "x.txl"], ["SkyTop", "up"]],
            "sky": { "axis": [0.0, 0.0, 1.0], "degrees_per_minute": 5.0, "scale": 1.0,
                     "textures": { "top": "up", "back": "bk" } },
            "classes": { "Door": [
                { "name": "Model", "type": "model", "default": "" },
                { "name": "Origin", "type": "point", "default": "" },
                { "name": "Next", "type": "Door", "default": "" },
                { "name": "Speed", "type": "float", "default": "1" },
                { "name": "Wait", "type": "int", "default": "3" },
                { "name": "Tint", "type": "color", "default": "" },
                { "name": "Loud", "type": "int", "default": "" },
                { "name": "Data", "type": "ptr", "default": "" }
            ] }
        } }]
    }))
}

fn load(bytes: Vec<u8>) -> Result<scene::Level, SceneError> {
    let path = AssetPath::new("levels/test.glb").unwrap();
    let source = MemorySource::new().with(path.clone(), bytes);
    pollster::block_on(load_level(&source, &path))
}

#[test]
fn scene_parts() {
    let level = load(level_glb()).unwrap();
    let scene = &level.scene;
    assert_eq!(scene.nodes.len(), 7);
    assert_eq!(scene.roots, [6]);
    assert_eq!(scene.nodes[1].parent, Some(6));

    let image = &scene.images[0];
    assert_eq!(
        (image.width, image.height, image.name.as_deref()),
        (2, 1, Some("rock"))
    );
    assert_eq!(image.rgba, [255, 0, 0, 255, 0, 255, 0, 255]);

    let rock = &scene.materials[0];
    assert_eq!(rock.alpha, AlphaMode::Mask { cutoff: 0.5 });
    let texture = rock.texture.unwrap();
    assert_eq!(texture.image, 0);
    assert_eq!(texture.sampler.wrap_u, scene::Wrap::ClampToEdge);
    assert_eq!(texture.sampler.mag, scene::Filter::Nearest);
    assert!(!texture.sampler.mipmaps);
    assert!(!rock.sky && scene.materials[1].sky);

    let primitive = &scene.meshes[0].primitives[0];
    assert_eq!(primitive.triangle_count(), 1);
    assert_eq!(primitive.max, Vec3::new(1.0, 0.0, 0.0));
    assert!(!primitive.is_skinned());

    let lights = scene.placed_lights();
    assert_eq!(lights.len(), 1);
    assert_eq!(lights[0].position, Vec3::new(0.0, 2.0, 0.0));
    assert_eq!(scene.lights[0].kind, LightKind::Point);
    assert_eq!(scene.lights[0].range, Some(4.0));

    let (lo, hi) = scene.bounds().unwrap();
    assert_eq!(
        (lo, hi),
        (Vec3::new(0.0, 0.0, -1.0), Vec3::new(2.0, 0.0, 0.0))
    );
}

#[test]
fn models_and_motions() {
    let level = load(level_glb()).unwrap();
    assert_eq!(level.models.len(), 2);
    assert_eq!(level.moving_models().count(), 1);
    let lift = level.model_by_name("lift1").unwrap();
    assert_eq!(lift.id, ModelId(1));
    assert_eq!(level.model(ModelId(1)).unwrap().node, 1);
    let animation = &level.scene.animations[lift.animation.unwrap()];
    assert!(!animation.looped());
    assert_eq!((animation.start, animation.end), (0.0, 2.0));

    let mut pose = Pose::rest(&level.scene);
    pose.apply(animation, 1.0, 1.0);
    assert_eq!(pose.local(1).unwrap().translation, Vec3::new(1.0, 1.5, 0.0));

    let sky = level.sky.as_ref().unwrap();
    assert_eq!(sky.textures[0].as_deref(), Some("up"));
    assert_eq!(sky.textures[5].as_deref(), Some("bk"));
    assert_eq!(sky.textures[1], None);
    assert_eq!(sky.degrees_per_minute, 5.0);
}

#[test]
fn typed_entity_fields() {
    let level = load(level_glb()).unwrap();
    let e = &level.entities;
    assert_eq!(e.len(), 5); // world, the lift's owner, two doors, one odd
    assert_eq!(
        e.class_names().collect::<Vec<_>>(),
        ["", "%Model%", "Door", "Odd"]
    );
    let doors: Vec<EntityId> = e.of_class("Door").collect();
    let (d1, d2) = (doors[0], doors[1]);
    assert_eq!(e.by_name("Door1"), Some(d1));
    assert_eq!(e.get(d1).unwrap().node, Some(2));

    assert_eq!(e.model(d1, "model"), Some(ModelId(1))); // keys ignore case
    assert_eq!(e.field(d2, "Model"), Some(Value::Model(None)));
    assert_eq!(e.point(d1, "Origin"), Some(Vec3::new(768.0, -192.0, 0.0)));
    let position = e.position(d1, "Origin").unwrap();
    assert!(position.abs_diff_eq(Vec3::new(7.68, -1.92, 0.0), 1e-6));
    assert_eq!(e.entity(d1, "Next"), Some(d2));
    assert_eq!(e.field(d2, "Next"), Some(Value::Entity(None)));
    assert_eq!(e.float(d1, "Speed"), Some(2.5));
    assert_eq!(e.float(d2, "Speed"), Some(1.0)); // the class default
    assert_eq!(e.int(d1, "Wait"), Some(3));
    assert_eq!(e.int(d2, "Loud"), Some(1));
    assert_eq!(e.int(d1, "Loud"), None); // no text and no default
    assert_eq!(e.color(d2, "Tint"), Some(Vec3::new(1.0, 0.0, 0.2)));
    assert_eq!(e.field(d1, "Data"), Some(Value::Pointer));
    assert_eq!(e.string(d1, "classname"), Some("Door"));

    let odd = e.of_class("Odd").next().unwrap();
    assert_eq!(e.field(odd, "note"), Some(Value::String("hello")));
    assert_eq!(e.class_fields("Odd"), None);
    // Without a class definition, fields are read from their text.
    assert_eq!(e.int(odd, "Count"), Some(4));
    assert_eq!(e.float(odd, "Size"), Some(1.5));
    assert_eq!(e.color(odd, "Hue"), Some(Vec3::new(1.0, 1.0, 0.0)));
    assert_eq!(e.position(odd, "Spot"), Some(Vec3::new(1.0, 0.0, 0.0)));
    assert_eq!(e.entity(odd, "Link"), Some(d1));
    assert_eq!(e.model(odd, "Mod"), Some(ModelId(1)));
    assert_eq!(e.model(odd, "Link"), None); // a door owns no model
    assert_eq!(e.int(odd, "Note"), None);
    assert_eq!(e.field(odd, "Missing"), None);
    // Typed fields asked for as another type.
    assert_eq!(e.float(d2, "Loud"), Some(1.0));
    assert_eq!(e.string(d1, "Speed"), Some("2.5"));
    assert_eq!(e.int(d1, "Speed"), None);
    assert_eq!(e.color(d1, "Origin"), None);
    assert_eq!(e.point(d2, "Tint"), None);
    assert_eq!(e.model(d1, "Next"), None);
    assert_eq!(e.entity(d1, "Model"), None);
    assert_eq!(e.iter().count(), e.len());
    assert!(!e.is_empty());
    assert_eq!(e.class_fields("Door").unwrap().len(), 8);

    let world = e.world().unwrap();
    assert_eq!(e.raw(world, "skytop"), Some("up"));
    assert_eq!(e.metres_per_unit(), 0.01);
}

#[test]
fn refuses_bad_files() {
    assert!(matches!(
        load(b"glTF junk".to_vec()),
        Err(SceneError::Gltf(_))
    ));
    let path = AssetPath::new("missing.glb").unwrap();
    let source = MemorySource::new();
    let missing = pollster::block_on(load_level(&source, &path));
    assert!(matches!(missing, Err(SceneError::Asset(_))));

    let mut glb = Glb::default();
    let view = glb.raw(b"not a png");
    let bad_image = glb.finish(json!({
        "images": [{ "bufferView": view, "mimeType": "image/png" }],
    }));
    assert!(matches!(
        load(bad_image),
        Err(SceneError::Image { index: 0, .. })
    ));
}
