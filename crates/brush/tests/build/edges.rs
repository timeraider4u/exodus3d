//! The build on levels that reach its less common paths: no brushes at
//! all, cut-out and empty brushes, cuts inside models, flags without a
//! side file and faces too small to draw.

use brush::extras::{brush_flags, face_flags};
use scene::AlphaMode;
use scene::glam::Vec3;

use crate::rooms::{self, cube, entity, level, room, run, side, triangles, world_area};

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
