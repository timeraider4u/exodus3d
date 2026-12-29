use super::*;
use crate::geometry::{ON_PLANE, Plane};

/// An axis-aligned box from `lo` to `hi`.
fn cube(lo: V3, hi: V3) -> Solid<()> {
    let faces = (0..3)
        .flat_map(|i| {
            let mut n = [0.0; 3];
            n[i] = 1.0;
            let up = Plane {
                normal: n,
                distance: hi[i],
            };
            let down = Plane {
                normal: n.map(|v| -v),
                distance: -lo[i],
            };
            [(up, ()), (down, ())]
        })
        .collect();
    Solid { faces }
}

/// A room 256 units wide inside, walls 16 thick; `skip` leaves one out.
fn room(skip: Option<usize>) -> Vec<Solid<()>> {
    let (a, b) = (-16.0, 272.0);
    let walls = [
        cube([a, a, a], [b, b, 0.0]),
        cube([a, a, 256.0], [b, b, b]),
        cube([a, a, 0.0], [0.0, b, 256.0]),
        cube([256.0, a, 0.0], [b, b, 256.0]),
        cube([a, a, 0.0], [b, 0.0, 256.0]),
        cube([a, 256.0, 0.0], [b, b, 256.0]),
    ];
    walls
        .into_iter()
        .enumerate()
        .filter(|(i, _)| Some(*i) != skip)
        .map(|(_, w)| w)
        .collect()
}

#[test]
fn a_closed_room_sorts_its_entities() {
    let entities = [
        (1, [128.0, 128.0, 128.0]),
        (2, [128.0, 128.0, -8.0]),
        (3, [128.0, 128.0, 2.0]),
        (4, [900.0, 0.0, 0.0]),
    ];
    // Cubes of 10 units, so that the walls do not lie on cube edges.
    let check = check(&room(None), &entities, 10.0);
    assert_eq!(check.leak, None);
    assert_eq!(check.enclosed, 1);
    assert_eq!(check.in_walls, vec![2]);
    assert_eq!(check.near_walls, 1);
    assert_eq!(check.outside, vec![4]);
    assert_eq!(check.cell, 10.0);
}

#[test]
fn a_hole_gives_a_straight_way_out() {
    let check = check(&room(Some(3)), &[(7, [64.0, 128.0, 128.0])], DEFAULT_CELL);
    let leak = check.leak.expect("a leak");
    assert_eq!(leak.entity, 7);
    assert_eq!(leak.path.first(), Some(&[64.0, 128.0, 128.0]));
    let end = leak.path.last().expect("an end");
    assert!(
        end.iter().any(|&v| !(-16.0..=272.0).contains(&v)),
        "{end:?}"
    );
    // After the start, each stretch runs along one axis.
    for pair in leak.path[1..].windows(2) {
        let moved = (0..3)
            .filter(|&i| (pair[0][i] - pair[1][i]).abs() > ON_PLANE)
            .count();
        assert_eq!(moved, 1, "{pair:?}");
    }
}

#[test]
fn large_levels_get_larger_cubes() {
    let cap = 1000;
    let huge = [cube([0.0; 3], [1e6, 1e6, 1e6])];
    let flood = Flood::capped(&huge, 1.0, cap).expect("a flood");
    assert!(flood.cell() > 1.0);
    assert!(flood.grid.cells.len() <= cap);
    let none: [Solid<()>; 0] = [];
    assert!(Flood::new(&none, 1.0).is_none());
    assert_eq!(check(&none, &[(5, [0.0; 3])], 16.0).outside, vec![5]);
}

#[test]
fn faces_tell_reached_space_from_pockets() {
    let mut solids = room(None);
    // A sealed box inside the room, with a pocket in it.
    solids.extend([
        cube([128.0, 128.0, 128.0], [224.0, 224.0, 144.0]),
        cube([128.0, 128.0, 208.0], [224.0, 224.0, 224.0]),
        cube([128.0, 128.0, 144.0], [144.0, 224.0, 208.0]),
        cube([208.0, 128.0, 144.0], [224.0, 224.0, 208.0]),
        cube([128.0, 128.0, 144.0], [224.0, 144.0, 208.0]),
        cube([128.0, 208.0, 144.0], [224.0, 224.0, 208.0]),
    ]);
    let mut flood = Flood::new(&solids, DEFAULT_CELL).expect("a flood");
    assert_eq!(flood.place([64.0, 64.0, 64.0]), Place::Enclosed);
    assert_eq!(flood.place([-30.0, 64.0, 64.0]), Place::Outside);
    assert_eq!(flood.place([-1e5, 0.0, 0.0]), Place::Beyond);
    assert_eq!(flood.place([136.0, 176.0, 176.0]), Place::Filled);
    flood.inhabit(&[[64.0, 64.0, 64.0]]);
    let up = [0.0, 0.0, 1.0];
    // The floor's top looks into the room, its bottom out of the level.
    assert_eq!(flood.faces_unreached([64.0, 64.0, 0.0], up), Some(false));
    assert_eq!(
        flood.faces_unreached([64.0, 64.0, -16.0], up.map(|v| -v)),
        Some(true)
    );
    // The inner box's floor looks into the sealed pocket.
    assert_eq!(flood.faces_unreached([176.0, 176.0, 144.0], up), Some(true));
    // A face deep in brushes cannot be judged.
    let deep = [cube([-200.0; 3], [200.0; 3])];
    let solid = Flood::new(&deep, DEFAULT_CELL).expect("a flood");
    assert_eq!(solid.faces_unreached([0.0; 3], up), None);
}
