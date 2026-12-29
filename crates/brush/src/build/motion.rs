//! The side file's model motions as scene animations (spec 5.10 key
//! curves, in the engine's axes).

use std::collections::BTreeMap;

use glam::{Quat, Vec3};
use scene::{Animation, Channel, Interpolation, Keys, Scene, Track};
use serde_json::json;

use crate::extras::{self, Model};
use crate::geometry::V3;
use crate::motion::hermite_tangents;

use super::to_gltf;

/// Translation key-list code for Hermite curves (spec 5.10); 0 is linear.
const HERMITE: u32 = 1;
/// Translation key-list code for Hermite curves with zero tangents.
const HERMITE_ZERO_TANGENTS: u32 = 2;
/// Rotation key-list code for squad curves (spec 5.10), played here as
/// slerp.
const SQUAD: u32 = 2;
/// Values after the time in a translation key: x, y, z.
const TRANSLATION_VALUES: usize = 3;
/// Values after the time in a rotation key: w, x, y, z.
const ROTATION_VALUES: usize = 4;
/// Values per key of a glTF cubic spline: in-tangent, value, out-tangent.
const SPLINE_VALUES: usize = 3;

/// Keys with rising times, each `[time, values…]` with `n` values. Keys
/// that do not rise or are short are left out and counted.
fn rising(keys: &extras::Keys, n: usize, dropped: &mut usize) -> (Vec<f32>, Vec<Vec<f64>>) {
    let mut times: Vec<f32> = Vec::new();
    let mut values = Vec::new();
    for key in &keys.keys {
        let (Some(&t), Some(rest)) = (key.first(), key.get(1..=n)) else {
            *dropped = dropped.saturating_add(1);
            continue;
        };
        let t = t as f32;
        if times.last().is_some_and(|&last| t <= last) || !t.is_finite() {
            *dropped = dropped.saturating_add(1);
            continue;
        }
        times.push(t);
        values.push(rest.to_vec());
    }
    (times, values)
}

fn translation(keys: &extras::Keys, origin: V3, mpu: f32, dropped: &mut usize) -> Track<Vec3> {
    let (times, values) = rising(keys, TRANSLATION_VALUES, dropped);
    let offsets: Vec<[f32; 3]> = values
        .iter()
        .map(|v| [v[0] as f32, v[1] as f32, v[2] as f32])
        .collect();
    let place = |o: [f32; 3]| {
        to_gltf(
            [
                origin[0] + f64::from(o[0]),
                origin[1] + f64::from(o[1]),
                origin[2] + f64::from(o[2]),
            ],
            mpu,
        )
    };
    let points: Vec<Vec3> = offsets.iter().map(|&o| place(o)).collect();
    let tangents = match keys.interpolation {
        HERMITE => Some(hermite_tangents(&times, &offsets, keys.looped)),
        HERMITE_ZERO_TANGENTS => Some(vec![[0.0; 3]; offsets.len()]),
        _ => None,
    };
    match tangents {
        // Tangents are directions: turned and scaled, not moved.
        Some(tangents) => {
            let mut values = Vec::with_capacity(points.len() * SPLINE_VALUES);
            for (p, t) in points.iter().zip(&tangents) {
                let t = to_gltf(t.map(f64::from), mpu);
                values.extend([t, *p, t]);
            }
            Track {
                times,
                values,
                interpolation: Interpolation::CubicSpline,
            }
        }
        None => Track {
            times,
            values: points,
            interpolation: Interpolation::Linear,
        },
    }
}

fn rotation(keys: &extras::Keys, dropped: &mut usize) -> Track<Quat> {
    let (times, values) = rising(keys, ROTATION_VALUES, dropped);
    let mut quats: Vec<Quat> = Vec::with_capacity(values.len());
    for v in &values {
        // Stored W, X, Y, Z in map axes; the axis part turns like a
        // direction.
        let axis = super::to_gltf_direction([v[1], v[2], v[3]]);
        let mut q = Quat::from_xyzw(axis.x, axis.y, axis.z, v[0] as f32).normalize();
        if quats.last().is_some_and(|prev| prev.dot(q) < 0.0) {
            q = -q;
        }
        quats.push(q);
    }
    Track {
        times,
        values: quats,
        interpolation: Interpolation::Linear,
    }
}

/// One animation per model with a motion. `model_nodes` gives the node
/// and model number of each `func_model` by its `%name%`.
pub(crate) fn animations(
    scene: &mut Scene,
    models: &[Model],
    model_nodes: &BTreeMap<String, (usize, usize, V3)>,
    mpu: f32,
    warnings: &mut Vec<String>,
) {
    let mut dropped = 0usize;
    let mut squad = 0usize;
    for model in models {
        let (Some(motion), Some(&(node, number, origin))) =
            (&model.motion, model_nodes.get(&model.name))
        else {
            continue;
        };
        let mut channels = Vec::new();
        let (mut start, mut end) = (f32::MAX, f32::MIN);
        let mut looped = false;
        for path in &motion.paths {
            if let Some(keys) = &path.translation {
                let track = translation(keys, origin, mpu, &mut dropped);
                looped |= keys.looped;
                if let (Some(&a), Some(&b)) = (track.times.first(), track.times.last()) {
                    (start, end) = (start.min(a), end.max(b));
                    channels.push(Channel {
                        node,
                        keys: Keys::Translation(track),
                    });
                }
            }
            if let Some(keys) = &path.rotation {
                if keys.interpolation == SQUAD {
                    squad = squad.saturating_add(1);
                }
                let track = rotation(keys, &mut dropped);
                looped |= keys.looped;
                if let (Some(&a), Some(&b)) = (track.times.first(), track.times.last()) {
                    (start, end) = (start.min(a), end.max(b));
                    channels.push(Channel {
                        node,
                        keys: Keys::Rotation(track),
                    });
                }
            }
        }
        if channels.is_empty() {
            continue;
        }
        scene.animations.push(Animation {
            name: Some(model.name.clone()),
            channels,
            start,
            end,
            extras: Some(json!({ "model": number, "looped": looped, "motion": motion.name })),
        });
    }
    if dropped > 0 {
        warnings.push(format!(
            "{dropped} motion keys repeat the time of the key before, or are short, and were left out"
        ));
    }
    if squad > 0 {
        warnings.push(format!(
            "{squad} rotation curves use squad, which is played as spherical interpolation"
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::extras::{Motion, Path, Transform};

    fn model(translation: Option<extras::Keys>, rotation: Option<extras::Keys>) -> Model {
        Model {
            name: "lift".to_owned(),
            id: 2,
            current_key_time: 0.0,
            transform: Transform {
                rotation: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
                translation: [0.0; 3],
            },
            motion: Some(Motion {
                name: "up".to_owned(),
                bone_names: None,
                events: Vec::new(),
                paths: vec![Path {
                    rotation,
                    translation,
                }],
            }),
        }
    }

    fn keys(interpolation: u32, keys: Vec<Vec<f64>>) -> extras::Keys {
        extras::Keys {
            interpolation,
            looped: false,
            keys,
        }
    }

    fn animate(model: Model) -> (Scene, Vec<String>) {
        let mut scene = Scene::default();
        let mut warnings = Vec::new();
        let nodes = BTreeMap::from([("lift".to_owned(), (0, 2, [100.0, 0.0, 0.0]))]);
        animations(&mut scene, &[model], &nodes, 0.01, &mut warnings);
        (scene, warnings)
    }

    #[test]
    fn hermite_keys_become_a_cubic_spline() {
        let lift = model(
            Some(keys(
                HERMITE,
                vec![
                    vec![0.0, 0.0, 0.0, 0.0],
                    vec![1.0, 0.0, 0.0, 100.0],
                    vec![2.0, 0.0, 0.0, 400.0],
                    // Same time as the key before: left out.
                    vec![2.0, 0.0, 0.0, 0.0],
                ],
            )),
            None,
        );
        let (scene, warnings) = animate(lift);
        let animation = &scene.animations[0];
        assert_eq!((animation.start, animation.end), (0.0, 2.0));
        let Keys::Translation(track) = &animation.channels[0].keys else {
            panic!("a translation track");
        };
        assert_eq!(track.interpolation, Interpolation::CubicSpline);
        assert_eq!(track.times, vec![0.0, 1.0, 2.0]);
        // In-tangent, value, out-tangent per key; map z is the engine's y.
        assert_eq!(track.values.len(), 3 * SPLINE_VALUES);
        assert!((track.values[4] - Vec3::new(1.0, 1.0, 0.0)).length() < 1e-6);
        assert!((track.values[3] - Vec3::new(0.0, 2.0, 0.0)).length() < 1e-6);
        assert!(warnings.iter().any(|w| w.starts_with("1 motion keys")));
    }

    #[test]
    fn rotations_turn_about_the_engine_axes() {
        let half = std::f64::consts::FRAC_1_SQRT_2;
        let lift = model(
            Some(keys(HERMITE_ZERO_TANGENTS, vec![vec![0.0, 0.0, 0.0, 0.0]])),
            Some(keys(
                SQUAD,
                vec![
                    vec![0.0, 1.0, 0.0, 0.0, 0.0],
                    vec![1.0, half, 0.0, 0.0, half],
                    vec![2.0, -1.0, 0.0, 0.0, 0.0],
                ],
            )),
        );
        let (scene, warnings) = animate(lift);
        let channels = &scene.animations[0].channels;
        let Keys::Translation(track) = &channels[0].keys else {
            panic!("a translation track");
        };
        assert_eq!(track.values[0], Vec3::ZERO);
        let Keys::Rotation(track) = &channels[1].keys else {
            panic!("a rotation track");
        };
        // A quarter turn about map z is one about the engine's y.
        let q = track.values[1];
        assert!((q.y - half as f32).abs() < 1e-6 && (q.w - half as f32).abs() < 1e-6);
        // The last key is the same turn as the first, kept on its side.
        assert!(track.values[2].dot(track.values[1]) > 0.0);
        assert!(warnings.iter().any(|w| w.contains("squad")));
    }

    #[test]
    fn short_keys_and_unknown_models_make_no_animation() {
        // Every key is short, so neither track has keys; the rotation is
        // linear, so nothing is said about squad.
        let lift = model(
            Some(keys(HERMITE, vec![vec![0.0, 1.0]])),
            Some(keys(0, vec![vec![0.0, 1.0, 0.0]])),
        );
        // A path with neither track adds nothing either.
        let mut lift = lift;
        let motion = lift.motion.as_mut().expect("a motion");
        motion.paths.push(Path {
            rotation: None,
            translation: None,
        });
        let mut stranger = lift.clone();
        stranger.name = "nobody".to_owned();
        let mut scene = Scene::default();
        let mut warnings = Vec::new();
        let nodes = BTreeMap::from([("lift".to_owned(), (0, 2, [0.0; 3]))]);
        animations(&mut scene, &[lift, stranger], &nodes, 0.01, &mut warnings);
        assert!(scene.animations.is_empty());
        assert_eq!(warnings.len(), 1, "{warnings:?}");
        assert!(warnings[0].starts_with("2 motion keys"));
    }
}
