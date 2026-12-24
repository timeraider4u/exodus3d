//! Model motions as glTF animations (spec 4.19, 5.10).

use std::collections::BTreeMap;

use gltf_json as json;
use json::validation::Checked::Valid;
use legacy_formats::DecodeNotes;
use legacy_formats::motion::{
    KeyList, ModelMotion, RotationInterpolation, TranslationInterpolation,
};
use serde_json::json as value;

use super::LevelWriter;
use crate::glb::{channel, raw};
use crate::math::{Vec3, add, conjugate, dot4, exp_q, log_q, mul_q, normalize4, slerp, sub};

/// Frames per second for motions that glTF cannot express directly.
const RESAMPLE_RATE: f32 = 30.0;

impl LevelWriter<'_> {
    /// Model motions as animations (spec 4.19, 5.10).
    pub(super) fn animations(
        &mut self,
        model_nodes: &BTreeMap<u32, json::Index<json::Node>>,
    ) -> Result<(), String> {
        let motions = match self.level.model_motions() {
            Ok(m) => m,
            Err(e) => {
                self.notes.warnings.push(format!(
                    "the model motions cannot be read, none were written: {e}"
                ));
                return Ok(());
            }
        };
        for ModelMotion { model, motion } in motions {
            let Some(&node) = model_nodes.get(&model) else {
                self.notes.warnings.push(format!(
                    "a motion for model {model}, which does not exist, was left out"
                ));
                continue;
            };
            let origin = self
                .level
                .models
                .get(model as usize)
                .map_or([0.0; 3], |m| m.origin);
            if motion.paths.len() > 1 {
                self.notes.warnings.push(format!(
                    "the motion of model {model} has {} paths; only the first moves a model",
                    motion.paths.len()
                ));
            }
            let Some(path) = motion.paths.first() else {
                continue;
            };
            let mut samplers = Vec::new();
            let mut channels = Vec::new();
            let mut looped = false;
            if let Some(keys) = &path.translation {
                looped |= keys.looped;
                let sampler = self.translation_sampler(keys, origin);
                channels.push(channel(
                    &mut samplers,
                    sampler,
                    node,
                    json::animation::Property::Translation,
                ));
            }
            if let Some(keys) = &path.rotation {
                looped |= keys.looped;
                let sampler = self.rotation_sampler(keys);
                channels.push(channel(
                    &mut samplers,
                    sampler,
                    node,
                    json::animation::Property::Rotation,
                ));
            }
            if channels.is_empty() {
                continue;
            }
            let name = self
                .glb
                .root
                .nodes
                .get(node.value())
                .and_then(|n| n.name.clone());
            let extras = value!({ "model": model, "looped": looped, "motion": motion.name });
            self.glb.root.push(json::Animation {
                extensions: None,
                extras: raw(&extras)?,
                channels,
                name,
                samplers,
            });
        }
        Ok(())
    }

    /// Translation keys, relative to the model's stored place (spec 4.19),
    /// made absolute by adding the model's origin.
    pub(super) fn translation_sampler(
        &mut self,
        keys: &KeyList<[f32; 3], TranslationInterpolation>,
        origin: Vec3,
    ) -> json::animation::Sampler {
        let (times, values) = increasing(&keys.times, &keys.values, self.notes);
        let points: Vec<[f32; 3]> = values
            .iter()
            .map(|v| self.scaled(add(origin, *v)))
            .collect();
        let (interpolation, output): (_, Vec<[f32; 3]>) = match keys.interpolation {
            TranslationInterpolation::Linear => (json::animation::Interpolation::Linear, points),
            TranslationInterpolation::Hermite | TranslationInterpolation::HermiteZeroTangents => {
                let zero = keys.interpolation == TranslationInterpolation::HermiteZeroTangents;
                let tangents = if zero {
                    vec![[0.0; 3]; points.len()]
                } else {
                    hermite_tangents(&times, &points, keys.looped)
                };
                // glTF cubic spline: in-tangent, value, out-tangent per key.
                let mut out = Vec::with_capacity(points.len().saturating_mul(3));
                for (p, t) in points.iter().zip(&tangents) {
                    out.extend([*t, *p, *t]);
                }
                (json::animation::Interpolation::CubicSpline, out)
            }
        };
        let input = self.glb.time_accessor(&times);
        let output = self.glb.accessor(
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

    /// Rotation keys about the model's origin (spec 5.8, 5.10).
    pub(super) fn rotation_sampler(
        &mut self,
        keys: &KeyList<[f32; 4], RotationInterpolation>,
    ) -> json::animation::Sampler {
        let (times, values) = increasing(&keys.times, &keys.values, self.notes);
        // Stored W, X, Y, Z (spec 5.8); each key turned to the side of the
        // one before it (spec 5.10).
        let mut quats: Vec<[f32; 4]> = Vec::with_capacity(values.len());
        for &[w, x, y, z] in &values {
            let mut q = normalize4([x, y, z, w]);
            if let Some(prev) = quats.last()
                && dot4(*prev, q) < 0.0
            {
                q = q.map(|c| -c);
            }
            quats.push(q);
        }
        let (times, quats) = match keys.interpolation {
            RotationInterpolation::Slerp => (times, quats),
            RotationInterpolation::Linear => {
                self.notes.warnings.push(
                    "a linear rotation channel is written as spherical; the speed between keys differs slightly"
                        .to_owned(),
                );
                (times, quats)
            }
            RotationInterpolation::Squad => resample_squad(&times, &quats),
        };
        let input = self.glb.time_accessor(&times);
        let output = self.glb.accessor(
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

/// Spec 5.10's squad rule sampled at a fixed rate, since glTF has no squad.
fn resample_squad(times: &[f32], quats: &[[f32; 4]]) -> (Vec<f32>, Vec<[f32; 4]>) {
    let (Some(&start), Some(&end)) = (times.first(), times.last()) else {
        return (Vec::new(), Vec::new());
    };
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
    let mut out_t = Vec::new();
    let mut out_q = Vec::new();
    let steps = ((end - start) * RESAMPLE_RATE).ceil().max(1.0) as u32;
    for step in 0..=steps {
        let t = (start + step as f32 / RESAMPLE_RATE).min(end);
        let i = times
            .windows(2)
            .position(|w| matches!(w, [a, b] if t >= *a && t <= *b))
            .unwrap_or(0);
        let (t0, t1) = (
            times.get(i).copied().unwrap_or(t),
            times.get(i.saturating_add(1)).copied().unwrap_or(t),
        );
        let s = if t1 > t0 { (t - t0) / (t1 - t0) } else { 0.0 };
        let get = |v: &[[f32; 4]], k: usize| v.get(k).copied().unwrap_or([0.0, 0.0, 0.0, 1.0]);
        let q = slerp(
            slerp(get(quats, i), get(quats, i.saturating_add(1)), s),
            slerp(get(&corners, i), get(&corners, i.saturating_add(1)), s),
            2.0 * s * (1.0 - s),
        );
        if out_t.last().is_some_and(|&last: &f32| t <= last) {
            continue;
        }
        out_t.push(t);
        out_q.push(normalize4(q));
    }
    (out_t, out_q)
}

#[cfg(test)]
mod tests {
    use super::*;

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
