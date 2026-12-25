use glam::{Quat, Vec3};
use serde_json::Value as Json;

use crate::error::{SceneError, unsupported};

/// How values between two keys are found.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Interpolation {
    /// The earlier key's value holds until the next key.
    Step,
    /// Straight-line blend (rotations along the shorter arc).
    Linear,
    /// Cubic Hermite curve with the tangents stored beside each key.
    CubicSpline,
}

/// Keys of one property over time.
///
/// For [`Interpolation::CubicSpline`], `values` holds three entries per key:
/// in-tangent, value, out-tangent, as in glTF. Otherwise one per key.
#[derive(Debug, Clone, PartialEq)]
pub struct Track<T> {
    /// Key times in seconds, rising.
    pub times: Vec<f32>,
    /// Key values.
    pub values: Vec<T>,
    /// How to fill in between keys.
    pub interpolation: Interpolation,
}

/// The animated property of one channel, with its keys.
#[derive(Debug, Clone, PartialEq)]
pub enum Keys {
    /// Node translation.
    Translation(Track<Vec3>),
    /// Node rotation.
    Rotation(Track<Quat>),
    /// Node scale.
    Scale(Track<Vec3>),
}

/// Keys driving one property of one node.
#[derive(Debug, Clone, PartialEq)]
pub struct Channel {
    /// Index into [`Scene::nodes`](crate::Scene::nodes).
    pub node: usize,
    /// The property and its keys.
    pub keys: Keys,
}

/// A named animation: a motion of an actor or a level model.
#[derive(Debug, Clone, PartialEq)]
pub struct Animation {
    /// The animation's name, if it has one (for actors, the motion name,
    /// such as "Run").
    pub name: Option<String>,
    /// What it animates.
    pub channels: Vec<Channel>,
    /// Time of the earliest key, in seconds.
    pub start: f32,
    /// Time of the latest key, in seconds.
    pub end: f32,
    /// The animation's `extras`, if any.
    pub extras: Option<Json>,
}

impl Animation {
    /// Whether the converter marked the motion as looping (`extras.looped`).
    #[must_use]
    pub fn looped(&self) -> bool {
        self.extras
            .as_ref()
            .and_then(|e| e.get("looped"))
            .and_then(Json::as_bool)
            .unwrap_or(false)
    }

    /// Length in seconds.
    #[must_use]
    pub fn duration(&self) -> f32 {
        self.end - self.start
    }

    /// Maps any time, forwards or backwards, into `start..=end`: wrapping
    /// round when `looping`, otherwise holding the first or last key.
    #[must_use]
    pub fn wrap_time(&self, time: f32, looping: bool) -> f32 {
        let length = self.duration();
        if looping && length > 0.0 {
            self.start + (time - self.start).rem_euclid(length)
        } else {
            time.clamp(self.start, self.end)
        }
    }
}

impl<T: Copy + Lerp> Track<T> {
    /// The value at `time`. Before the first key the first value holds,
    /// after the last key the last value holds.
    #[must_use]
    pub fn sample(&self, time: f32) -> Option<T> {
        let first = *self.times.first()?;
        let last = *self.times.last()?;
        let key = |i: usize| match self.interpolation {
            Interpolation::CubicSpline => self.values.get(i * 3 + 1).copied(),
            _ => self.values.get(i).copied(),
        };
        if time <= first {
            return key(0);
        }
        if time >= last {
            return key(self.times.len() - 1);
        }
        // The first key after `time`; there is one, since time < last.
        let next = self.times.partition_point(|&t| t <= time);
        let prev = next - 1;
        let (t0, t1) = (self.times[prev], self.times[next]);
        let span = t1 - t0;
        let s = if span > 0.0 { (time - t0) / span } else { 0.0 };
        match self.interpolation {
            Interpolation::Step => key(prev),
            Interpolation::Linear => Some(key(prev)?.lerp(key(next)?, s)),
            Interpolation::CubicSpline => {
                let v0 = key(prev)?;
                let v1 = key(next)?;
                let out0 = *self.values.get(prev * 3 + 2)?;
                let in1 = *self.values.get(next * 3)?;
                Some(T::hermite(v0, out0, v1, in1, s, span))
            }
        }
    }
}

/// Values that can be blended along a track.
pub trait Lerp: Sized {
    /// Blend from `self` to `other` by `s` in 0–1.
    #[must_use]
    fn lerp(self, other: Self, s: f32) -> Self;
    /// glTF's cubic spline between two keys `span` seconds apart.
    #[must_use]
    fn hermite(v0: Self, out0: Self, v1: Self, in1: Self, s: f32, span: f32) -> Self;
}

fn hermite_weights(s: f32) -> [f32; 4] {
    let s2 = s * s;
    let s3 = s2 * s;
    [
        2.0 * s3 - 3.0 * s2 + 1.0,
        s3 - 2.0 * s2 + s,
        -2.0 * s3 + 3.0 * s2,
        s3 - s2,
    ]
}

impl Lerp for Vec3 {
    fn lerp(self, other: Self, s: f32) -> Self {
        Vec3::lerp(self, other, s)
    }
    fn hermite(v0: Self, out0: Self, v1: Self, in1: Self, s: f32, span: f32) -> Self {
        let [a, b, c, d] = hermite_weights(s);
        v0 * a + out0 * (b * span) + v1 * c + in1 * (d * span)
    }
}

impl Lerp for Quat {
    fn lerp(self, other: Self, s: f32) -> Self {
        self.slerp(other, s)
    }
    fn hermite(v0: Self, out0: Self, v1: Self, in1: Self, s: f32, span: f32) -> Self {
        let [a, b, c, d] = hermite_weights(s);
        let v = glam::Vec4::from(v0) * a
            + glam::Vec4::from(out0) * (b * span)
            + glam::Vec4::from(v1) * c
            + glam::Vec4::from(in1) * (d * span);
        Quat::from_vec4(v).normalize()
    }
}

pub(crate) fn read_animation(
    animation: &gltf::Animation<'_>,
    blob: &[u8],
) -> Result<Animation, SceneError> {
    use gltf::animation::util::ReadOutputs;
    let mut channels = Vec::new();
    let (mut start, mut end) = (f32::INFINITY, f32::NEG_INFINITY);
    for channel in animation.channels() {
        let reader = channel.reader(|buffer| match buffer.source() {
            gltf::buffer::Source::Bin => Some(blob),
            gltf::buffer::Source::Uri(_) => None,
        });
        let times: Vec<f32> = reader
            .read_inputs()
            .ok_or_else(|| unsupported("an animation channel has no key times"))?
            .collect();
        if times.windows(2).any(|w| w[1] < w[0]) || times.iter().any(|t| !t.is_finite()) {
            return Err(unsupported("animation key times must rise"));
        }
        let interpolation = match channel.sampler().interpolation() {
            gltf::animation::Interpolation::Step => Interpolation::Step,
            gltf::animation::Interpolation::Linear => Interpolation::Linear,
            gltf::animation::Interpolation::CubicSpline => Interpolation::CubicSpline,
        };
        let outputs = reader
            .read_outputs()
            .ok_or_else(|| unsupported("an animation channel has no values"))?;
        let keys = match outputs {
            ReadOutputs::Translations(v) => Keys::Translation(make_track(
                &times,
                interpolation,
                v.map(Vec3::from).collect(),
            )?),
            ReadOutputs::Rotations(v) => Keys::Rotation(make_track(
                &times,
                interpolation,
                v.into_f32().map(Quat::from_array).collect(),
            )?),
            ReadOutputs::Scales(v) => Keys::Scale(make_track(
                &times,
                interpolation,
                v.map(Vec3::from).collect(),
            )?),
            ReadOutputs::MorphTargetWeights(_) => continue, // morph targets are not read
        };
        if let (Some(&first), Some(&last)) = (times.first(), times.last()) {
            start = start.min(first);
            end = end.max(last);
        }
        channels.push(Channel {
            node: channel.target().node().index(),
            keys,
        });
    }
    if channels.is_empty() {
        (start, end) = (0.0, 0.0);
    }
    Ok(Animation {
        name: animation.name().map(str::to_owned),
        channels,
        start,
        end,
        extras: crate::load::extras(animation.extras()),
    })
}

fn make_track<T>(
    times: &[f32],
    interpolation: Interpolation,
    values: Vec<T>,
) -> Result<Track<T>, SceneError> {
    let per_key = if interpolation == Interpolation::CubicSpline {
        3
    } else {
        1
    };
    if values.len() != times.len() * per_key {
        return Err(unsupported("animation key and value counts differ"));
    }
    Ok(Track {
        times: times.to_vec(),
        values,
        interpolation,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn track(interpolation: Interpolation, values: Vec<Vec3>) -> Track<Vec3> {
        Track {
            times: vec![0.0, 1.0, 3.0],
            values,
            interpolation,
        }
    }

    #[test]
    fn linear_and_step() {
        let values = vec![Vec3::ZERO, Vec3::X, Vec3::X * 3.0];
        let lin = track(Interpolation::Linear, values.clone());
        assert_eq!(lin.sample(-1.0), Some(Vec3::ZERO));
        assert_eq!(lin.sample(0.5), Some(Vec3::X * 0.5));
        assert_eq!(lin.sample(2.0), Some(Vec3::X * 2.0));
        assert_eq!(lin.sample(9.0), Some(Vec3::X * 3.0));
        let step = track(Interpolation::Step, values);
        assert_eq!(step.sample(0.99), Some(Vec3::ZERO));
        assert_eq!(step.sample(1.0), Some(Vec3::X));
    }

    #[test]
    fn cubic_spline_hits_keys_and_follows_tangents() {
        // in, value, out per key; a straight line with slope 1 everywhere.
        let t = Vec3::X;
        let values = vec![t, Vec3::ZERO, t, t, Vec3::X, t, t, Vec3::X * 3.0, t];
        let cubic = track(Interpolation::CubicSpline, values);
        assert_eq!(cubic.sample(1.0), Some(Vec3::X));
        let mid = cubic.sample(2.0).unwrap();
        assert!(mid.abs_diff_eq(Vec3::X * 2.0, 1e-5), "{mid}");
    }

    #[test]
    fn empty_track_has_no_value() {
        let empty: Track<Vec3> = Track {
            times: vec![],
            values: vec![],
            interpolation: Interpolation::Linear,
        };
        assert_eq!(empty.sample(0.0), None);
    }

    #[test]
    fn wrap_time_loops_or_holds() {
        let anim = Animation {
            name: None,
            channels: vec![],
            start: 1.0,
            end: 3.0,
            extras: Some(serde_json::json!({ "looped": true })),
        };
        assert!(anim.looped());
        assert_eq!(anim.wrap_time(4.0, true), 2.0);
        assert_eq!(anim.wrap_time(0.5, true), 2.5); // backwards past the start
        assert_eq!(anim.wrap_time(4.0, false), 3.0);
        assert_eq!(anim.wrap_time(-4.0, false), 1.0);
    }

    #[test]
    fn cubic_rotations_follow_their_keys_and_stay_unit_length() {
        let quarter = Quat::from_rotation_y(std::f32::consts::FRAC_PI_2);
        let none = Quat::from_xyzw(0.0, 0.0, 0.0, 0.0);
        // Zero tangents: the curve eases between the two keys.
        let track = Track {
            times: vec![0.0, 2.0],
            values: vec![none, Quat::IDENTITY, none, none, quarter, none],
            interpolation: Interpolation::CubicSpline,
        };
        assert_eq!(track.sample(0.0), Some(Quat::IDENTITY));
        assert_eq!(track.sample(2.0), Some(quarter));
        let half = track.sample(1.0).unwrap();
        assert!((half.length() - 1.0).abs() < 1e-6);
        let expected = Quat::from_rotation_y(std::f32::consts::FRAC_PI_4);
        assert!(half.abs_diff_eq(expected, 1e-5), "{half}");
    }

    #[test]
    fn tracks_need_one_value_per_key_or_three_for_cubic_ones() {
        assert!(make_track(&[0.0, 1.0], Interpolation::Linear, vec![1.0f32, 2.0]).is_ok());
        assert!(make_track(&[0.0, 1.0], Interpolation::CubicSpline, vec![0.0f32; 6]).is_ok());
        let error = make_track(&[0.0, 1.0], Interpolation::CubicSpline, vec![1.0f32, 2.0])
            .unwrap_err()
            .to_string();
        assert!(error.contains("key and value counts differ"), "{error}");
    }
}
