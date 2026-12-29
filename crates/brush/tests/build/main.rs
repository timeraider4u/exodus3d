//! The level build on small hand-made levels: a closed room, the same room
//! with a hole, and rooms with a pillar, a cut, a window, a door and a sky.

mod rooms;

use brush::extras::{Keys, Model, Motion, Path, Transform, brush_flags, face_flags};
use rooms::{cube, entity, level, room, run, side, triangles, world_area};
use scene::glam::Vec3;
use scene::{AlphaMode, Interpolation, Keys as SceneKeys};

#[test]
fn a_closed_room_shows_only_its_inside() {
    let built = run(&level(room(None), Vec::new()));
    let check = built.leak.as_ref().expect("the leak check ran");
    assert_eq!(check.leak, None);
    assert_eq!(check.enclosed, 2);
    // Floor and ceiling 256 × 256, four walls 256 × 128.
    let inside = 2.0 * 256.0 * 256.0 + 4.0 * 256.0 * 128.0;
    assert!(
        (world_area(&built) - inside).abs() < 1.0,
        "{}",
        world_area(&built)
    );
    // Every face looks into the room, counter-clockwise from the front.
    let centre = Vec3::new(1.28, 0.64, -1.28);
    let mesh = &built.scene.meshes[0];
    for ([a, b, c], n) in mesh.primitives.iter().flat_map(triangles) {
        assert!((b - a).cross(c - a).normalize().dot(n) > 0.99);
        assert!(((a + b + c) / 3.0 - centre).dot(n) < 0.0);
    }
    assert!(built.warnings.is_empty(), "{:?}", built.warnings);
    let level = scene::Level::new(built.scene);
    let start = level.player_start().expect("a player start");
    assert!(
        (start - Vec3::new(1.28, 0.32, -0.64)).length() < 1e-5,
        "{start}"
    );
}

#[test]
fn a_room_with_a_hole_leaks_and_keeps_its_outside() {
    let built = run(&level(room(Some(3)), Vec::new()));
    let check = built.leak.as_ref().expect("the leak check ran");
    let leak = check.leak.as_ref().expect("a leak");
    assert_eq!(leak.entity, 1);
    assert_eq!(leak.path.first(), Some(&[128.0, 64.0, 32.0]));
    let end = leak.path.last().expect("a way out");
    assert!(
        end.iter().any(|&v| !(-16.0..=272.0).contains(&v)),
        "{end:?}"
    );
    assert!(built.warnings.iter().any(|w| w.contains("leaks")));
    assert!(built.warnings.iter().any(|w| w.contains("are kept")));
    // Without enclosed space the outer faces stay.
    assert!(world_area(&built) > 3.0 * 256.0 * 256.0);
}

#[test]
fn a_pillar_hides_the_floor_and_ceiling_it_stands_on() {
    let mut world = room(None);
    world.push(cube(
        [96.0, 96.0, 0.0],
        [160.0, 160.0, 128.0],
        "base/pillar",
    ));
    let built = run(&level(world, Vec::new()));
    let inside = 2.0 * 256.0 * 256.0 + 4.0 * 256.0 * 128.0;
    let pillar = 4.0 * 64.0 * 128.0 - 2.0 * 64.0 * 64.0;
    assert!((world_area(&built) - inside - pillar).abs() < 1.0);
}

#[test]
fn subtract_window_clip_and_sky_brushes() {
    let mut world = room(None);
    // A cut through the +x wall, a glass pane in it, a clip brush.
    world.push(cube([240.0, 96.0, 32.0], [288.0, 160.0, 96.0], "base/cut"));
    world.push(cube(
        [260.0, 96.0, 32.0],
        [264.0, 160.0, 96.0],
        "base/glass",
    ));
    world.push(cube([0.0, 0.0, 0.0], [32.0, 32.0, 32.0], "base/clip"));
    let mut level = level(world, Vec::new());
    let s = brush_flags::SOLID;
    let flags = [
        s,
        s,
        s,
        s,
        s,
        s,
        brush_flags::SUBTRACT,
        brush_flags::WINDOW,
        brush_flags::CLIP,
    ];
    // The ceiling's underside is sky; one wall face is see-through.
    let faces = [(1, 4, face_flags::SKY), (2, 1, face_flags::TRANSPARENT)];
    level.extras = Some(side(&level, &flags, &faces));
    let built = run(&level);
    assert_eq!(built.counts.sky_faces, 1);
    // The pane seals the cut, so the room is still closed.
    assert_eq!(built.leak.as_ref().and_then(|l| l.leak.as_ref()), None);
    let materials = &built.scene.materials;
    let named = |n: &'static str| {
        materials
            .iter()
            .filter(move |m| m.name.as_deref() == Some(n))
    };
    // The pane's inner face shows both sides; of its outer face, only the
    // back, seen through the glass, is kept.
    assert!(named("glass").any(|m| m.double_sided));
    assert!(named("glass").any(|m| !m.double_sided));
    assert_eq!(named("clip").count(), 0);
    assert_eq!(named("cut").count(), 1, "the cut's faces line the hole");
    assert!(named("wall").any(|m| matches!(m.alpha, AlphaMode::Blend)));
}

#[test]
fn a_door_becomes_a_model_with_its_motion() {
    let door = cube([120.0, 240.0, 0.0], [136.0, 256.0, 96.0], "base/door");
    let model = entity(
        &[
            ("classname", "func_model"),
            ("%name%", "door1"),
            ("origin", "128 248 0"),
            ("model_id", "4"),
        ],
        vec![door],
    );
    let mut level = level(room(None), vec![model]);
    let mut extras = side(&level, &[], &[]);
    extras.models.push(Model {
        name: "door1".to_owned(),
        id: 4,
        current_key_time: 0.0,
        transform: Transform {
            rotation: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
            translation: [128.0, 248.0, 0.0],
        },
        motion: Some(Motion {
            name: "open".to_owned(),
            bone_names: None,
            events: Vec::new(),
            paths: vec![Path {
                rotation: None,
                translation: Some(Keys {
                    interpolation: 0,
                    looped: false,
                    keys: vec![vec![0.0, 0.0, 0.0, 0.0], vec![2.0, 0.0, 0.0, 96.0]],
                }),
            }],
        }),
    });
    level.extras = Some(extras);
    let built = run(&level);
    let level = scene::Level::new(built.scene);
    let door = level.model_by_name("door1").expect("the door model");
    assert_eq!(door.id.0, 4);
    let node = &level.scene.nodes[door.node];
    assert!((node.transform.translation - Vec3::new(1.28, 0.0, -2.48)).length() < 1e-5);
    let mesh = &level.scene.meshes[node.mesh.expect("the door has a mesh")];
    let (lo, hi) = mesh
        .primitives
        .iter()
        .fold((Vec3::MAX, Vec3::MIN), |(lo, hi), p| {
            (lo.min(p.min), hi.max(p.max))
        });
    assert!((lo - Vec3::new(-0.08, 0.0, -0.08)).length() < 1e-5, "{lo}");
    assert!((hi - Vec3::new(0.08, 0.96, 0.08)).length() < 1e-5, "{hi}");
    let animation = &level.scene.animations[door.animation.expect("a motion")];
    let SceneKeys::Translation(track) = &animation.channels[0].keys else {
        panic!("a translation track");
    };
    assert_eq!(track.interpolation, Interpolation::Linear);
    assert_eq!(track.times, vec![0.0, 2.0]);
    assert!((track.values[1] - Vec3::new(1.28, 0.96, -2.48)).length() < 1e-5);
}

#[test]
fn lights_textures_and_level_data() {
    let mut world = room(None);
    world.push(cube(
        [96.0, 96.0, 0.0],
        [160.0, 160.0, 16.0],
        "base/missing",
    ));
    let mut level = level(world, Vec::new());
    level.map.entities[0].pairs.extend([
        ("SkyTop".to_owned(), "base/sky".to_owned()),
        ("SkyAxis".to_owned(), "0 0 1".to_owned()),
        ("SkyRotation".to_owned(), " 2 ".to_owned()),
    ]);
    let built = run(&level);
    assert!(
        built
            .warnings
            .iter()
            .any(|w| w.contains("\"base/missing\" was not found"))
    );
    let light = &built.scene.lights[0];
    assert_eq!(light.range, Some(2.0));
    assert!((light.intensity - scene::LIGHT_CANDELA_PER_SQUARE_METRE * 4.0).abs() < 1e-3);
    // Texture coordinates: s = x / 64 pixels, t = −y / 32 pixels.
    let floor = built
        .scene
        .materials
        .iter()
        .position(|m| m.name.as_deref() == Some("floor"))
        .expect("a floor material");
    let p = built.scene.meshes[0]
        .primitives
        .iter()
        .find(|p| p.material == Some(floor))
        .expect("floor faces");
    for (pos, uv) in p.positions.iter().zip(&p.uvs) {
        let (x, y) = (pos[0] * 100.0, -pos[2] * 100.0);
        assert!((uv[0] - x / 64.0).abs() < 1e-4 && (uv[1] + y / 32.0).abs() < 1e-4);
    }
    let level = scene::Level::new(built.scene);
    let sky = level.sky.expect("a sky");
    assert_eq!(sky.textures[0].as_deref(), Some("base/sky"));
    assert_eq!(sky.axis, Vec3::Y);
    assert_eq!(sky.degrees_per_minute, 2.0);
    assert_eq!(sky.scale, 1.0, "the default draw scale");
}

#[test]
fn odd_levels_build_with_warnings() {
    let mut world = room(None);
    // Planes that enclose nothing: a box turned inside out.
    world.push(cube([64.0, 64.0, 64.0], [32.0, 32.0, 32.0], "base/odd"));
    // A cut far from everything.
    world.push(cube([900.0; 3], [910.0; 3], "base/cut"));
    let door = |name: &str, id: &str| {
        let mut pairs = vec![("classname", "func_model"), ("%name%", name)];
        if !id.is_empty() {
            pairs.push(("model_id", id));
        }
        entity(&pairs, vec![cube([8.0; 3], [24.0; 3], "base/door")])
    };
    let mut level = level(world, vec![door("a", "1"), door("b", "1"), door("c", "")]);
    let s = brush_flags::SOLID;
    let flags = [s, s, s, s, s, s, s, brush_flags::SUBTRACT];
    level.extras = Some(side(&level, &flags, &[]));
    let options = brush::build::BuildOptions {
        leak_cell: None,
        ..brush::build::BuildOptions::default()
    };
    let built = brush::build::build(&level, &mut rooms::texture, &options);
    assert_eq!(built.leak, None);
    assert_eq!(built.counts.empty_brushes, 1);
    assert_eq!(built.counts.unused_cutters, 1);
    assert!(
        built
            .warnings
            .iter()
            .any(|w| w.contains("enclose no volume"))
    );
    assert!(built.warnings.iter().any(|w| w.contains("cut nothing")));
    // Without the flood, the outer faces stay.
    assert!(rooms::world_area(&built) > 3.0 * 256.0 * 256.0);
    let level = scene::Level::new(built.scene);
    let ids: Vec<usize> = ["a", "b", "c"]
        .iter()
        .map(|n| level.model_by_name(n).expect("a model").id.0)
        .collect();
    assert_eq!(
        ids,
        vec![1, 2, 3],
        "a repeated or missing number is replaced"
    );
}

#[test]
fn entities_without_brushes_all_sit_outside() {
    // No world entity and no brushes: nothing to flood.
    let mut level = level(Vec::new(), Vec::new());
    level.map.entities.remove(0);
    level.map.entities[1]
        .pairs
        .push(("color".to_owned(), "255 51 0".to_owned()));
    let built = run(&level);
    let check = built.leak.as_ref().expect("the leak check ran");
    assert_eq!(check.outside, vec![0, 1]);
    assert!(
        built
            .warnings
            .iter()
            .any(|w| w == "2 entities sit outside all brushes"),
        "{:?}",
        built.warnings
    );
    let extras = built.scene.extras.as_ref().expect("scene extras");
    assert!(extras.get("world").is_none());
    let color = built.scene.lights[0].color;
    assert!(
        (color - Vec3::new(1.0, 0.2, 0.0)).length() < 1e-6,
        "{color}"
    );
}

#[test]
fn fully_translucent_faces_are_cut_out() {
    let mut level = level(room(None), Vec::new());
    let mut extras = side(&level, &[], &[(2, 1, face_flags::TRANSPARENT)]);
    let face = extras.brushes[2].faces[1].as_mut().expect("face extras");
    face.translucency = brush::extras::MAX_TRANSLUCENCY;
    level.extras = Some(extras);
    let built = run(&level);
    let wall = built
        .scene
        .materials
        .iter()
        .find(|m| m.name.as_deref() == Some("wall") && m.alpha != AlphaMode::Opaque)
        .expect("a see-through wall");
    assert_eq!(wall.alpha, AlphaMode::Mask { cutoff: 0.5 });
    assert_eq!(wall.base_color.w, 1.0);
}

#[test]
fn empty_brushes_show_both_sides_only_inside() {
    let mut world = room(None);
    world.push(cube([96.0, 96.0, 32.0], [160.0, 160.0, 96.0], "base/fog"));
    world.push(cube([400.0; 3], [464.0; 3], "base/fog"));
    let mut level = level(world, Vec::new());
    let s = brush_flags::SOLID;
    let e = brush_flags::EMPTY;
    level.extras = Some(side(&level, &[s, s, s, s, s, s, e, e], &[]));
    let built = run(&level);
    let fog: Vec<usize> = built
        .scene
        .materials
        .iter()
        .enumerate()
        .filter(|(_, m)| m.name.as_deref() == Some("fog"))
        .map(|(i, _)| i)
        .collect();
    assert_eq!(fog.len(), 1);
    assert!(built.scene.materials[fog[0]].double_sided);
    // The box in the room keeps all six faces, both sides; the box out in
    // space loses them all.
    let area: f32 = built.scene.meshes[0]
        .primitives
        .iter()
        .filter(|p| p.material == Some(fog[0]))
        .flat_map(triangles)
        .map(|([a, b, c], _)| (b - a).cross(c - a).length() * 0.5)
        .sum::<f32>()
        * rooms::UNITS2_PER_M2;
    assert!((area - 6.0 * 64.0 * 64.0).abs() < 1.0, "{area}");
}

#[test]
fn a_model_cut_leaves_the_world_alone() {
    let door = cube([120.0, 240.0, 0.0], [136.0, 256.0, 96.0], "base/door");
    // Reaches into the wall behind the door, too.
    let cut = cube([100.0, 230.0, 0.0], [156.0, 264.0, 48.0], "base/cut");
    let model = entity(
        &[("classname", "func_model"), ("%name%", "door1")],
        vec![door, cut],
    );
    let mut level = level(room(None), vec![model]);
    let s = brush_flags::SOLID;
    let flags = [s, s, s, s, s, s, s, brush_flags::SUBTRACT];
    level.extras = Some(side(&level, &flags, &[]));
    let built = run(&level);
    assert_eq!(built.counts.unused_cutters, 0);
    let inside = 2.0 * 256.0 * 256.0 + 4.0 * 256.0 * 128.0;
    assert!(
        (world_area(&built) - inside).abs() < 1.0,
        "{}",
        world_area(&built)
    );
}

#[test]
fn group_flags_stand_in_for_a_missing_side_file() {
    let clip = brush_flags::CLIP.to_string();
    let group = entity(
        &[("classname", "func_group"), ("brush_flags", &clip)],
        vec![cube([96.0; 3], [112.0; 3], "base/clip")],
    );
    let built = run(&level(room(None), vec![group]));
    assert!(
        built
            .scene
            .materials
            .iter()
            .all(|m| m.name.as_deref() != Some("clip"))
    );
}

#[test]
fn a_tiny_chipped_corner_is_not_drawn() {
    let (lo, hi) = ([96.0, 96.0, 32.0], [160.0, 160.0, 96.0]);
    let mut chipped = cube(lo, hi, "base/stone");
    // A plane through points 0.005 units from the top corner.
    let ([x, y, z], d) = (hi, 0.005);
    let mut chip = chipped.faces[0].clone();
    chip.points = [[x - d, y, z], [x, y, z - d], [x, y - d, z]];
    chipped.faces.push(chip);
    let mut world = room(None);
    world.push(chipped);
    let built = run(&level(world, Vec::new()));
    let plain = {
        let mut world = room(None);
        world.push(cube(lo, hi, "base/stone"));
        run(&level(world, Vec::new()))
    };
    assert_eq!(built.counts.drawn_parts, plain.counts.drawn_parts);
}
