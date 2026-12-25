//! Motion channels as glTF animation samplers (spec 5.10), shared by
//! levels and actors.

use gltf_json as json;
use json::validation::Checked::Valid;
use legacy_formats::DecodeNotes;
use legacy_formats::motion::{KeyList, RotationInterpolation, TranslationInterpolation};

use crate::glb::Glb;
use crate::math::{Vec3, conjugate, dot4, exp_q, log_q, mul_q, normalize4, slerp, sub};

/// Frames per second for motions that glTF cannot express directly.
const RESAMPLE_RATE: f32 = 30.0;

/// The rotation that turns nothing, X, Y, Z, W.
pub(crate) const IDENTITY: [f32; 4] = [0.0, 0.0, 0.0, 1.0];

/// A translation channel (spec 5.10), each key mapped by `place`, an
/// affine map (Hermite tangents are taken after it, so they stay right).
pub(crate) fn translation_sampler(
    glb: &mut Glb,
    notes: &mut DecodeNotes,
    keys: &KeyList<[f32; 3], TranslationInterpolation>,
    place: impl Fn(Vec3) -> Vec3,
) -> json::animation::Sampler {
    let (times, values) = increasing(&keys.times, &keys.values, notes);
    let points: Vec<[f32; 3]> = values.iter().map(|v| place(*v)).collect();
    let (times, output) = match keys.interpolation {
        TranslationInterpolation::Linear => (times, points),
        // glTF's cubic spline would carry spec 5.10's curve exactly, but
        // common tools (Blender among them) drop its tangents and draw a
        // curve of their own. Sampled, the curve plays the same everywhere.
        TranslationInterpolation::Hermite | TranslationInterpolation::HermiteZeroTangents => {
            let zero = keys.interpolation == TranslationInterpolation::HermiteZeroTangents;
            let tangents = if zero {
                vec![[0.0; 3]; points.len()]
            } else {
                hermite_tangents(&times, &points, keys.looped)
            };
            resample_hermite(&times, &points, &tangents)
        }
    };
    let interpolation = json::animation::Interpolation::Linear;
    let input = glb.time_accessor(&times);
    let output = glb.accessor(
        output.as_flattened(),
        output.len(),
        json::accessor::Type::Vec3,
        None,
        None,
    );
    json::animation::Sampler {
        extensions: None,
        extras: None,
        input,
        interpolation: Valid(interpolation),
        output,
    }
}

/// A rotation channel (spec 5.8, 5.10), each key turned first by
/// `before` (glTF order X, Y, Z, W): the result is before · key.
/// Spherical interpolation and squad keep that order, so the turned keys
/// interpolate as the originals do.
pub(crate) fn rotation_sampler(
    glb: &mut Glb,
    notes: &mut DecodeNotes,
    keys: &KeyList<[f32; 4], RotationInterpolation>,
    before: [f32; 4],
) -> json::animation::Sampler {
    let (times, values) = increasing(&keys.times, &keys.values, notes);
    // Stored W, X, Y, Z (spec 5.8); each key turned to the side of the
    // one before it (spec 5.10).
    let mut quats: Vec<[f32; 4]> = Vec::with_capacity(values.len());
    for &[w, x, y, z] in &values {
        let mut q = normalize4(mul_q(before, normalize4([x, y, z, w])));
        if let Some(prev) = quats.last()
            && dot4(*prev, q) < 0.0
        {
            q = q.map(|c| -c);
        }
        quats.push(q);
    }
    // Sampled like translation: tools that blend the four numbers of a
    // rotation one by one (Blender among them) then play the right turn at
    // every frame.
    let (times, quats) = match keys.interpolation {
        RotationInterpolation::Slerp => resample_rotation(&times, &quats, slerp),
        RotationInterpolation::Linear => resample_rotation(&times, &quats, |a, b, s| {
            normalize4(std::array::from_fn(|c| a[c] + s * (b[c] - a[c])))
        }),
        RotationInterpolation::Squad => resample_squad(&times, &quats),
    };
    let input = glb.time_accessor(&times);
    let output = glb.accessor(
        quats.as_flattened(),
        quats.len(),
        json::accessor::Type::Vec4,
        None,
        None,
    );
    json::animation::Sampler {
        extensions: None,
        extras: None,
        input,
        interpolation: Valid(json::animation::Interpolation::Linear),
        output,
    }
}

/// Keeps only keys whose time is later than the one before, as glTF needs.
fn increasing<T: Copy>(times: &[f32], values: &[T], notes: &mut DecodeNotes) -> (Vec<f32>, Vec<T>) {
    let mut t_out: Vec<f32> = Vec::with_capacity(times.len());
    let mut v_out = Vec::with_capacity(values.len());
    let mut dropped = 0usize;
    for (&t, &v) in times.iter().zip(values) {
        if t_out.last().is_some_and(|&last| t <= last) {
            dropped = dropped.saturating_add(1);
            continue;
        }
        t_out.push(t);
        v_out.push(v);
    }
    if dropped > 0 {
        notes.warnings.push(format!(
            "{dropped} motion keys repeat the time of the key before and were left out"
        ));
    }
    (t_out, v_out)
}

/// Tangents per second for spec 5.10's Hermite rule, in the form glTF's
/// cubic spline wants. Spec 5.10 scales each tangent by the length of the
/// segment it is used in; divided by that length, the in- and out-tangent
/// of a key are the same: (Pᵢ₊₁ − Pᵢ₋₁) / (tᵢ₊₁ − tᵢ₋₁).
fn hermite_tangents(times: &[f32], points: &[[f32; 3]], looped: bool) -> Vec<[f32; 3]> {
    let n = points.len();
    let mut out = vec![[0.0; 3]; n];
    if n < 2 {
        return out;
    }
    let last = n.saturating_sub(1);
    let at = |i: usize| {
        (
            times.get(i).copied().unwrap_or_default(),
            points.get(i).copied().unwrap_or_default(),
        )
    };
    for (i, slot) in out.iter_mut().enumerate() {
        let ends = i == 0 || i == last;
        let (prev, next) = if ends && looped && n >= 3 {
            // A closed loop: key n−2 comes before key 0 and key 1 after
            // the last key (spec 5.10; see SPEC_QUESTIONS.md Q-001).
            let period = at(last).0 - at(0).0;
            let (tp, pp) = at(last.saturating_sub(1));
            let (t1, p1) = at(1);
            if i == 0 {
                ((tp - period, pp), (t1, p1))
            } else {
                ((tp, pp), (t1 + period, p1))
            }
        } else if i == 0 {
            (at(0), at(1))
        } else if i == last {
            (at(last.saturating_sub(1)), at(last))
        } else {
            (at(i.saturating_sub(1)), at(i.saturating_add(1)))
        };
        let span = next.0 - prev.0;
        if span > 0.0 {
            *slot = sub(next.1, prev.1).map(|c| c / span);
        }
    }
    out
}

/// The value of a translation channel at time `t` (spec 5.10), clamped to
/// the first and last key.
pub(crate) fn translation_at(
    keys: &KeyList<[f32; 3], TranslationInterpolation>,
    t: f32,
) -> [f32; 3] {
    let (times, points) = (&keys.times, &keys.values);
    let get = |v: &[[f32; 3]], k: usize| v.get(k).copied().unwrap_or_default();
    if points.len() < 2 {
        return get(points, 0);
    }
    let first = times.first().copied().unwrap_or_default();
    let last = times.last().copied().unwrap_or_default();
    let t = t.clamp(first, last);
    let (i, s) = segment(times, t);
    let next = i.saturating_add(1);
    let (p0, p1) = (get(points, i), get(points, next));
    let (m0, m1) = match keys.interpolation {
        TranslationInterpolation::Linear => {
            return std::array::from_fn(|c| p0[c] + (p1[c] - p0[c]) * s);
        }
        TranslationInterpolation::Hermite => {
            let tangents = hermite_tangents(times, points, keys.looped);
            (get(&tangents, i), get(&tangents, next))
        }
        TranslationInterpolation::HermiteZeroTangents => ([0.0; 3], [0.0; 3]),
    };
    let span =
        times.get(next).copied().unwrap_or_default() - times.get(i).copied().unwrap_or_default();
    let (s2, s3) = (s * s, s * s * s);
    let h00 = 2.0 * s3 - 3.0 * s2 + 1.0;
    let h01 = -2.0 * s3 + 3.0 * s2;
    let h10 = (s3 - 2.0 * s2 + s) * span;
    let h11 = (s3 - s2) * span;
    std::array::from_fn(|c| h00 * p0[c] + h01 * p1[c] + h10 * m0[c] + h11 * m1[c])
}

/// The sample times for a curve through keys at `times`: every key time,
/// and in between a fixed rate from the first key.
fn sample_times(times: &[f32]) -> Vec<f32> {
    let (Some(&start), Some(&end)) = (times.first(), times.last()) else {
        return Vec::new();
    };
    let steps = ((end - start) * RESAMPLE_RATE).ceil().clamp(0.0, 1e6) as u32;
    let mut out: Vec<f32> = (0..=steps)
        .map(|step| (start + step as f32 / RESAMPLE_RATE).min(end))
        .chain(times.iter().copied())
        .collect();
    out.sort_by(f32::total_cmp);
    // Times closer than a thousandth of a frame are one sample.
    out.dedup_by(|b, a| *b - *a < 1e-3 / RESAMPLE_RATE);
    out
}

/// The key segment that holds time `t` and how far along it `t` is.
fn segment(times: &[f32], t: f32) -> (usize, f32) {
    let i = times
        .windows(2)
        .position(|w| matches!(w, [a, b] if t >= *a && t <= *b))
        .unwrap_or(0);
    let (t0, t1) = (
        times.get(i).copied().unwrap_or(t),
        times.get(i.saturating_add(1)).copied().unwrap_or(t),
    );
    let s = if t1 > t0 { (t - t0) / (t1 - t0) } else { 0.0 };
    (i, s.clamp(0.0, 1.0))
}

/// Spec 5.10's Hermite curve sampled at a fixed rate and at every key.
/// `tangents` are per second, as [`hermite_tangents`] gives them.
fn resample_hermite(
    times: &[f32],
    points: &[[f32; 3]],
    tangents: &[[f32; 3]],
) -> (Vec<f32>, Vec<[f32; 3]>) {
    if points.len() < 2 {
        return (times.to_vec(), points.to_vec());
    }
    let out_t = sample_times(times);
    let get = |v: &[[f32; 3]], k: usize| v.get(k).copied().unwrap_or_default();
    let out_p = out_t
        .iter()
        .map(|&t| {
            let (i, s) = segment(times, t);
            let next = i.saturating_add(1);
            let span = times.get(next).copied().unwrap_or_default()
                - times.get(i).copied().unwrap_or_default();
            let (p0, p1) = (get(points, i), get(points, next));
            let (m0, m1) = (get(tangents, i), get(tangents, next));
            let (s2, s3) = (s * s, s * s * s);
            let h00 = 2.0 * s3 - 3.0 * s2 + 1.0;
            let h01 = -2.0 * s3 + 3.0 * s2;
            let h10 = (s3 - 2.0 * s2 + s) * span;
            let h11 = (s3 - s2) * span;
            std::array::from_fn(|c| h00 * p0[c] + h01 * p1[c] + h10 * m0[c] + h11 * m1[c])
        })
        .collect();
    (out_t, out_p)
}

/// Rotation keys sampled at a fixed rate and at every key, `between`
/// giving the turn a fraction of the way from one key to the next.
fn resample_rotation(
    times: &[f32],
    quats: &[[f32; 4]],
    between: impl Fn([f32; 4], [f32; 4], f32) -> [f32; 4],
) -> (Vec<f32>, Vec<[f32; 4]>) {
    if quats.len() < 2 {
        return (times.to_vec(), quats.to_vec());
    }
    let get = |k: usize| quats.get(k).copied().unwrap_or([0.0, 0.0, 0.0, 1.0]);
    let out_t = sample_times(times);
    let out_q = out_t
        .iter()
        .map(|&t| {
            let (i, s) = segment(times, t);
            normalize4(between(get(i), get(i.saturating_add(1)), s))
        })
        .collect();
    (out_t, out_q)
}

/// Spec 5.10's squad rule sampled at a fixed rate, since glTF has no squad.
fn resample_squad(times: &[f32], quats: &[[f32; 4]]) -> (Vec<f32>, Vec<[f32; 4]>) {
    if times.is_empty() {
        return (Vec::new(), Vec::new());
    }
    let n = quats.len();
    let corner = |i: usize| -> [f32; 4] {
        let q = quats.get(i).copied().unwrap_or([0.0, 0.0, 0.0, 1.0]);
        let prev = quats.get(i.saturating_sub(1)).copied().unwrap_or(q);
        let next = quats.get(i.saturating_add(1)).copied().unwrap_or(q);
        let inv = conjugate(q);
        let a = log_q(mul_q(inv, prev));
        let b = log_q(mul_q(inv, next));
        let sum = [
            (a[0] + b[0]) / -4.0,
            (a[1] + b[1]) / -4.0,
            (a[2] + b[2]) / -4.0,
        ];
        mul_q(q, exp_q(sum))
    };
    let corners: Vec<[f32; 4]> = (0..n).map(corner).collect();
    let get = |v: &[[f32; 4]], k: usize| v.get(k).copied().unwrap_or([0.0, 0.0, 0.0, 1.0]);
    let out_t = sample_times(times);
    let out_q = out_t
        .iter()
        .map(|&t| {
            let (i, s) = segment(times, t);
            let next = i.saturating_add(1);
            normalize4(slerp(
                slerp(get(quats, i), get(quats, next), s),
                slerp(get(&corners, i), get(&corners, next), s),
                2.0 * s * (1.0 - s),
            ))
        })
        .collect();
    (out_t, out_q)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn translation_at_each_interpolation() {
        let mut keys = KeyList {
            interpolation: TranslationInterpolation::Linear,
            looped: false,
            times: vec![0.0, 2.0, 4.0],
            values: vec![[0.0; 3], [0.0, 10.0, 0.0], [0.0, 10.0, 20.0]],
        };
        assert_eq!(translation_at(&keys, 1.0), [0.0, 5.0, 0.0]);
        // Before the first and after the last key the ends hold.
        assert_eq!(translation_at(&keys, -5.0), [0.0; 3]);
        assert_eq!(translation_at(&keys, 9.0), [0.0, 10.0, 20.0]);
        keys.interpolation = TranslationInterpolation::HermiteZeroTangents;
        assert_eq!(translation_at(&keys, 1.0), [0.0, 5.0, 0.0]);
        assert_eq!(
            translation_at(&keys, 0.5)[1],
            10.0 * (3.0 * 0.0625 - 2.0 * 0.015_625)
        );
        keys.interpolation = TranslationInterpolation::Hermite;
        // Keys are hit exactly; between them the curve follows the
        // central-difference tangents, overshooting the straight line.
        assert_eq!(translation_at(&keys, 2.0), [0.0, 10.0, 0.0]);
        assert!(translation_at(&keys, 3.0)[1] > 10.0);
        keys.values.truncate(1);
        keys.times.truncate(1);
        assert_eq!(translation_at(&keys, 3.0), [0.0; 3]);
    }

    #[test]
    fn hermite_tangents_match_the_spec_rule() {
        // Evenly spaced keys: the tangent is the central difference.
        let times = [0.0, 1.0, 2.0];
        let points = [[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [4.0, 0.0, 0.0]];
        let t = hermite_tangents(&times, &points, false);
        assert_eq!(t[0], [1.0, 0.0, 0.0]);
        assert_eq!(t[1], [2.0, 0.0, 0.0]);
        assert_eq!(t[2], [3.0, 0.0, 0.0]);
    }

    #[test]
    fn squad_through_equal_keys_stays_put() {
        let q = [0.0, 0.0, 0.0, 1.0];
        let (t, v) = resample_squad(&[0.0, 1.0], &[q, q]);
        assert_eq!(t.len(), 31);
        assert!(v.iter().all(|r| (r[3] - 1.0).abs() < 1e-6));
    }

    #[test]
    fn looped_hermite_ends_use_the_keys_across_the_seam() {
        // Spec 5.10, as read in SPEC_QUESTIONS.md Q-001: key n−2 comes
        // before key 0, and key 1 after the last key.
        let times = [0.0, 1.0, 2.0, 3.0];
        let points = [[0.0; 3], [1.0, 0.0, 0.0], [3.0, 0.0, 0.0], [0.0; 3]];
        let t = hermite_tangents(&times, &points, true);
        // (P1 − P2) / (t1 − (t2 − 3)) = −2 / 2 at both ends.
        assert_eq!(t[0], [-1.0, 0.0, 0.0]);
        assert_eq!(t[3], [-1.0, 0.0, 0.0]);
        assert_eq!(t[1], [1.5, 0.0, 0.0]);
        // Too few keys for a loop: plain end differences.
        let open = hermite_tangents(&times[..2], &points[..2], true);
        assert_eq!(open, vec![[1.0, 0.0, 0.0]; 2]);
        assert_eq!(hermite_tangents(&[0.0], &[[5.0; 3]], false), vec![[0.0; 3]]);
    }

    #[test]
    fn keys_at_the_same_time_are_dropped() {
        let mut notes = DecodeNotes::default();
        let (t, v) = increasing(&[0.0, 1.0, 1.0, 0.5, 2.0], &[0, 1, 2, 3, 4], &mut notes);
        assert_eq!(t, vec![0.0, 1.0, 2.0]);
        assert_eq!(v, vec![0, 1, 4]);
        assert!(notes.warnings[0].starts_with("2 motion keys"));
        assert_eq!(resample_squad(&[], &[]), (Vec::new(), Vec::new()));
    }
}
