//! Model motions: key curves of spec 5.10, which the editor's moving
//! models keep.

/// A point or offset in single precision, as motion keys store them.
type P3 = [f32; 3];

fn sub(a: P3, b: P3) -> P3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

/// Tangents per second for spec 5.10's Hermite rule, in the form glTF's
/// cubic spline wants. Spec 5.10 scales each tangent by the length of the
/// segment it is used in; divided by that length, the in- and out-tangent
/// of a key are the same: (Pᵢ₊₁ − Pᵢ₋₁) / (tᵢ₊₁ − tᵢ₋₁).
pub fn hermite_tangents(times: &[f32], points: &[P3], looped: bool) -> Vec<P3> {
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
    fn keys_at_the_same_time_have_no_tangent() {
        let t = hermite_tangents(&[1.0, 1.0], &[[0.0; 3], [5.0, 0.0, 0.0]], false);
        assert_eq!(t, vec![[0.0; 3]; 2]);
    }
}
