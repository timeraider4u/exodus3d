//! The camera as the level keeps it: the Camera entity's `origin` and
//! `angles` (`EDITOR_WORKFLOWS.md` 1.3, spec 7.2).
//!
//! The spec does not say what the three angles mean, so this editor
//! defines them until it does (FN-010, Q-006): pitch, yaw and roll in
//! degrees, in the map's axes; yaw anticlockwise from X seen from above,
//! pitch positive looking up, roll always 0. The old editor's untouched
//! Camera, at the origin with the class's default angles, counts as no
//! camera.

use std::f64::consts::{PI, TAU};

use brush::map::keys::{ANGLES_KEY, CAMERA_CLASS, CLASS_KEY, NAME_KEY, ORIGIN_KEY};
use brush::map::{MapEntity, MapFile, vector};
use edit::{CAMERA_DEFAULT_ANGLES, parse_point};

use super::Camera;

/// The camera kept in `map`, if it has one that was set.
pub(crate) fn read(map: &MapFile) -> Option<Camera> {
    let entity = map
        .entities
        .iter()
        .find(|e| e.classname() == CAMERA_CLASS)?;
    let position = parse_point(entity.get(ORIGIN_KEY)?)?;
    let angles = parse_point(entity.get(ANGLES_KEY)?)?;
    // Compared as the file writes them, so that "0.0" counts as "0".
    let untouched = parse_point(CAMERA_DEFAULT_ANGLES).map(vector);
    if vector(position) == vector([0.0; 3]) && Some(vector(angles)) == untouched {
        return None;
    }
    let [pitch, yaw, _roll] = angles.map(f64::to_radians);
    Some(Camera {
        position,
        yaw: yaw.rem_euclid(TAU),
        pitch: (pitch + PI).rem_euclid(TAU) - PI,
    })
}

/// Keeps `camera` in `map`'s first Camera entity, adding one at the end
/// when there is none.
pub(crate) fn write(map: &mut MapFile, camera: &Camera) {
    let angles = [camera.pitch, camera.yaw, 0.0].map(f64::to_degrees);
    let origin = vector(camera.position);
    let angles = vector(angles);
    if let Some(entity) = map
        .entities
        .iter_mut()
        .find(|e| e.classname() == CAMERA_CLASS)
    {
        set(entity, ORIGIN_KEY, origin);
        set(entity, ANGLES_KEY, angles);
        return;
    }
    let name = (1_u64..)
        .map(|n| format!("{CAMERA_CLASS}{n}"))
        .find(|name| !map.entities.iter().any(|e| e.get(NAME_KEY) == Some(name)))
        .unwrap_or_default();
    let pairs = [
        (CLASS_KEY, CAMERA_CLASS.to_owned()),
        (NAME_KEY, name),
        (ORIGIN_KEY, origin),
        (ANGLES_KEY, angles),
    ];
    map.entities.push(MapEntity {
        pairs: pairs.map(|(k, v)| (k.to_owned(), v)).into(),
        brushes: Vec::new(),
    });
}

/// Sets the first pair with `key`, or adds one.
fn set(entity: &mut MapEntity, key: &str, value: String) {
    match entity.pairs.iter_mut().find(|(k, _)| k == key) {
        Some((_, v)) => *v = value,
        None => entity.pairs.push((key.to_owned(), value)),
    }
}

#[cfg(test)]
mod tests {
    use brush::map::keys::{CAMERA_CLASS, CLASS_KEY, NAME_KEY};
    use brush::map::{MapEntity, MapFile};

    use super::{read, write};
    use crate::view::Camera;

    fn entity(pairs: &[(&str, &str)]) -> MapEntity {
        MapEntity {
            pairs: pairs
                .iter()
                .map(|&(k, v)| (k.to_owned(), v.to_owned()))
                .collect(),
            brushes: Vec::new(),
        }
    }

    fn close(a: &Camera, b: &Camera) -> bool {
        let near = |x: f64, y: f64| (x - y).abs() < 1e-5;
        (0..3).all(|i| near(a.position[i], b.position[i]))
            && near(a.yaw, b.yaw)
            && near(a.pitch, b.pitch)
    }

    #[test]
    fn a_camera_written_is_read_back() {
        let mut map = MapFile::default();
        let camera = Camera {
            position: [10.0, -20.5, 300.0],
            yaw: 4.0,
            pitch: -2.0,
        };
        write(&mut map, &camera);
        let written = &map.entities[0];
        assert_eq!(written.classname(), CAMERA_CLASS);
        assert_eq!(written.get(NAME_KEY), Some("Camera1"));
        assert!(close(&read(&map).unwrap(), &camera));
        let moved = Camera {
            position: [1.0; 3],
            ..camera
        };
        write(&mut map, &moved);
        assert_eq!(map.entities.len(), 1, "the same entity is updated");
        assert!(close(&read(&map).unwrap(), &moved));
    }

    #[test]
    fn angles_are_pitch_then_yaw_in_degrees() {
        let map = MapFile {
            header: Vec::new(),
            entities: vec![entity(&[
                (CLASS_KEY, CAMERA_CLASS),
                ("origin", "1 2 3"),
                ("angles", "-30 450 0"),
            ])],
        };
        let camera = read(&map).unwrap();
        assert_eq!(camera.position, [1.0, 2.0, 3.0]);
        assert!((camera.pitch.to_degrees() + 30.0).abs() < 1e-9);
        assert!((camera.yaw.to_degrees() - 90.0).abs() < 1e-9);
    }

    #[test]
    fn the_old_default_camera_and_broken_ones_count_as_none() {
        let camera = |origin, angles| MapFile {
            header: Vec::new(),
            entities: vec![entity(&[
                (CLASS_KEY, CAMERA_CLASS),
                ("origin", origin),
                ("angles", angles),
            ])],
        };
        assert_eq!(read(&camera("0 0 0", "180 0 0")), None);
        assert_eq!(read(&camera("0 0 x", "1 0 0")), None);
        assert_eq!(read(&MapFile::default()), None);
        assert!(read(&camera("0 0 0", "10 0 0")).is_some());
    }

    #[test]
    fn a_new_camera_takes_a_free_name_and_fills_missing_keys() {
        let mut map = MapFile {
            header: Vec::new(),
            entities: vec![entity(&[(NAME_KEY, "Camera1")])],
        };
        write(&mut map, &Camera::default());
        assert_eq!(map.entities[1].get(NAME_KEY), Some("Camera2"));
        let mut bare = MapFile {
            header: Vec::new(),
            entities: vec![entity(&[(CLASS_KEY, CAMERA_CLASS)])],
        };
        write(&mut bare, &Camera::default());
        assert!(close(&read(&bare).unwrap(), &Camera::default()));
    }
}
