//! Moving, turning, scaling and shearing, with snapping (1.5, 1.6).

use edit::{Axis, Command, Document, EditError, Grid, Selection, Side};

use crate::common::{add_box, add_entity, bounds, field, near, ok, refused, select};

fn grid(snap: bool, size: u32) -> Command {
    Command::SetGrid(Grid {
        snap,
        size,
        ..Grid::default()
    })
}

#[test]
fn a_move_snaps_the_nearer_side_of_the_box_onto_the_grid() {
    let mut doc = Document::new();
    let a = add_box(&mut doc, [0.0; 3], [20.0, 16.0, 16.0]);
    ok(&mut doc, grid(true, 16));
    // Lower side 0 + 10 = 10 is 6 from 16; upper side 30 is 2 from 32.
    ok(
        &mut doc,
        Command::Move {
            delta: [10.0, 0.0, 0.0],
        },
    );
    assert_eq!(bounds(&doc, a), ([12.0, 0.0, 0.0], [32.0, 16.0, 16.0]));
    // An axis that did not move is not snapped.
    ok(
        &mut doc,
        Command::Move {
            delta: [0.0, 3.0, 0.0],
        },
    );
    assert_eq!(bounds(&doc, a).0, [12.0, 0.0, 0.0]);
}

#[test]
fn without_snapping_positions_stay_whole() {
    let mut doc = Document::new();
    let a = add_box(&mut doc, [0.0; 3], [16.0; 3]);
    ok(&mut doc, grid(false, 8));
    ok(
        &mut doc,
        Command::Move {
            delta: [2.4, -3.6, 0.0],
        },
    );
    assert_eq!(bounds(&doc, a).0, [2.0, -4.0, 0.0]);
}

#[test]
fn a_locked_axis_does_not_move_or_scale() {
    let mut doc = Document::new();
    let a = add_box(&mut doc, [0.0; 3], [16.0; 3]);
    ok(
        &mut doc,
        Command::SetGrid(Grid {
            locked_axes: [false, false, true],
            ..Grid::default()
        }),
    );
    ok(
        &mut doc,
        Command::Move {
            delta: [8.0, 8.0, 8.0],
        },
    );
    assert_eq!(bounds(&doc, a).0, [8.0, 8.0, 0.0]);
    ok(
        &mut doc,
        Command::Scale {
            min: [8.0, 8.0, 0.0],
            max: [40.0, 24.0, 64.0],
        },
    );
    assert_eq!(bounds(&doc, a), ([8.0, 8.0, 0.0], [40.0, 24.0, 16.0]));
}

#[test]
fn a_quarter_turn_about_the_centre_keeps_whole_positions() {
    let mut doc = Document::new();
    let a = add_box(&mut doc, [0.0; 3], [64.0, 32.0, 16.0]);
    ok(
        &mut doc,
        Command::Rotate {
            axis: Axis::Z,
            degrees: 90.0,
            about: None,
        },
    );
    assert_eq!(bounds(&doc, a), ([16.0, -16.0, 0.0], [48.0, 48.0, 16.0]));
    let brush = doc.content().brush(a).unwrap();
    assert!(
        brush
            .faces
            .iter()
            .flat_map(|f| f.map.points)
            .flatten()
            .all(|x| x.fract() == 0.0)
    );
}

/// The box around the rectangle from the origin to (`w`, `h`) turned by
/// `degrees` about Z.
fn turned_box(w: f64, h: f64, degrees: f64) -> ([f64; 2], [f64; 2]) {
    let (s, c) = degrees.to_radians().sin_cos();
    let corners =
        [[0.0, 0.0], [w, 0.0], [w, h], [0.0, h]].map(|[x, y]| [x * c - y * s, x * s + y * c]);
    let lo = [0, 1].map(|i| corners.iter().map(|p| p[i]).fold(f64::INFINITY, f64::min));
    let hi = [0, 1].map(|i| {
        corners
            .iter()
            .map(|p| p[i])
            .fold(f64::NEG_INFINITY, f64::max)
    });
    (lo, hi)
}

#[test]
fn rotations_snap_to_the_rotation_step() {
    let mut doc = Document::new();
    let a = add_box(&mut doc, [0.0; 3], [64.0, 32.0, 16.0]);
    // 80 degrees snaps to 75 with the default 15-degree step.
    ok(
        &mut doc,
        Command::Rotate {
            axis: Axis::Z,
            degrees: 80.0,
            about: Some([0.0; 3]),
        },
    );
    let (lo, hi) = turned_box(64.0, 32.0, 75.0);
    assert!(near(bounds(&doc, a).0, [lo[0], lo[1], 0.0]));
    assert!(near(bounds(&doc, a).1, [hi[0], hi[1], 16.0]));
    ok(&mut doc, Command::Undo);
    ok(
        &mut doc,
        Command::SetGrid(Grid {
            snap_rotation: false,
            ..Grid::default()
        }),
    );
    ok(
        &mut doc,
        Command::Rotate {
            axis: Axis::Z,
            degrees: 80.0,
            about: Some([0.0; 3]),
        },
    );
    let (lo, _) = turned_box(64.0, 32.0, 80.0);
    assert!(near(bounds(&doc, a).0, [lo[0], lo[1], 0.0]));
}

#[test]
fn a_scale_snaps_the_sides_that_moved() {
    let mut doc = Document::new();
    let a = add_box(&mut doc, [0.0; 3], [16.0; 3]);
    ok(
        &mut doc,
        Command::Scale {
            min: [0.0; 3],
            max: [30.0, 16.0, 16.0],
        },
    );
    assert_eq!(bounds(&doc, a), ([0.0; 3], [32.0, 16.0, 16.0]));
    let e = refused(
        &mut doc,
        Command::Scale {
            min: [0.0; 3],
            max: [-8.0, 16.0, 16.0],
        },
    );
    assert!(matches!(e, EditError::Invalid(_)));
}

#[test]
fn a_shear_slants_along_one_axis() {
    let mut doc = Document::new();
    let a = add_box(&mut doc, [0.0; 3], [16.0, 16.0, 32.0]);
    ok(
        &mut doc,
        Command::Shear {
            axis: Axis::X,
            along: Axis::Z,
            amount: 16.0,
            fixed: Side::Lower,
        },
    );
    assert_eq!(bounds(&doc, a), ([0.0; 3], [32.0, 16.0, 32.0]));
    let e = refused(
        &mut doc,
        Command::Shear {
            axis: Axis::X,
            along: Axis::X,
            amount: 1.0,
            fixed: Side::Lower,
        },
    );
    assert!(matches!(e, EditError::Invalid(_)));
}

#[test]
fn a_shear_can_hold_the_upper_side_and_move_the_lower() {
    let mut doc = Document::new();
    let a = add_box(&mut doc, [0.0; 3], [16.0, 16.0, 32.0]);
    // The points of the faces at z = `z`.
    let at = |doc: &Document, z: f64| -> Vec<[f64; 3]> {
        let brush = doc.content().brush(a).expect("the box");
        let on = |p: &[f64; 3]| (p[2] - z).abs() < f64::EPSILON;
        let faces = brush.faces.iter().filter(|f| f.map.points.iter().all(on));
        faces.flat_map(|f| f.map.points).collect()
    };
    let (bottom, top) = (at(&doc, 0.0), at(&doc, 32.0));
    ok(
        &mut doc,
        Command::Shear {
            axis: Axis::X,
            along: Axis::Z,
            amount: 16.0,
            fixed: Side::Upper,
        },
    );
    assert_eq!(bounds(&doc, a), ([0.0; 3], [32.0, 16.0, 32.0]));
    let moved: Vec<[f64; 3]> = bottom.iter().map(|p| [p[0] + 16.0, p[1], p[2]]).collect();
    assert_eq!(at(&doc, 0.0), moved, "the lower side moved");
    assert_eq!(at(&doc, 32.0), top, "the upper side stayed");
}

#[test]
fn entities_move_with_the_selection_and_keep_whole_positions() {
    let mut doc = Document::new();
    let light = add_entity(&mut doc, "light", [10.0, 20.0, 30.0]);
    assert_eq!(field(&doc, light, "origin"), "10 20 30");
    ok(
        &mut doc,
        Command::Move {
            delta: [5.0, 0.0, 0.0],
        },
    );
    // The entity's point is its box: 15 snaps to 16.
    assert_eq!(field(&doc, light, "origin"), "16 20 30");
    ok(
        &mut doc,
        Command::Rotate {
            axis: Axis::Z,
            degrees: 45.0,
            about: Some([0.0; 3]),
        },
    );
    let origin = field(&doc, light, "origin");
    assert!(origin.split(' ').all(|x| !x.contains('.')), "{origin}");
}

#[test]
fn scale_world_scales_brushes_entities_and_models() {
    let mut doc = Document::new();
    let a = add_box(&mut doc, [0.0; 3], [16.0; 3]);
    ok(
        &mut doc,
        Command::AddModel {
            name: "m".to_owned(),
        },
    );
    let light = add_entity(&mut doc, "light", [8.0, 8.0, 8.0]);
    ok(&mut doc, Command::ScaleWorld { factor: 2.0 });
    assert_eq!(bounds(&doc, a), ([0.0; 3], [32.0; 3]));
    assert_eq!(field(&doc, light, "origin"), "16 16 16");
    assert_eq!(
        doc.content().model("m").unwrap().transform.translation,
        [16.0; 3]
    );
    refused(&mut doc, Command::ScaleWorld { factor: 0.0 });
}

#[test]
fn changes_need_a_selection() {
    let mut doc = Document::new();
    add_box(&mut doc, [0.0; 3], [16.0; 3]);
    ok(&mut doc, Command::DeselectAll);
    assert_eq!(*doc.selection(), Selection::default());
    let e = refused(
        &mut doc,
        Command::Move {
            delta: [8.0, 0.0, 0.0],
        },
    );
    assert_eq!(e, EditError::NothingSelected);
}

#[test]
fn a_brush_in_a_locked_group_cannot_change() {
    let mut doc = Document::new();
    let a = add_box(&mut doc, [0.0; 3], [16.0; 3]);
    let change = edit::GroupChange {
        locked: Some(true),
        ..edit::GroupChange::default()
    };
    ok(&mut doc, Command::EditGroup { id: 0, change });
    select(&mut doc, &[a]);
    let e = refused(
        &mut doc,
        Command::Move {
            delta: [8.0, 0.0, 0.0],
        },
    );
    assert!(matches!(e, EditError::Locked(_)));
}

#[test]
fn rotate_90_turns_a_quarter_turn_whatever_the_rotation_snap() {
    let mut doc = Document::new();
    let a = add_box(&mut doc, [0.0; 3], [64.0, 32.0, 16.0]);
    let mut grid = doc.settings().grid.clone();
    grid.rotation_snap = 60.0;
    ok(&mut doc, Command::SetGrid(grid));
    ok(&mut doc, Command::Rotate90 { axis: Axis::Z });
    assert_eq!(bounds(&doc, a), ([16.0, -16.0, 0.0], [48.0, 48.0, 16.0]));
    assert_eq!(doc.undo_label(), Some("rotate"));
}
