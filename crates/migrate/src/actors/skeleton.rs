//! Bones as glTF nodes and skin (spec 5.4, 5.8).

use gltf_json as json;
use legacy_formats::actor::Transform;

use super::ActorWriter;
use crate::glb::empty_node;
use crate::math::{Vec3, add, normalize4};

/// A rotation and a translation: p ↦ R·p + t (spec 5.8), R row by row.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Rigid {
    pub(super) r: [[f32; 3]; 3],
    pub(super) t: Vec3,
}

impl Rigid {
    pub(super) const IDENTITY: Self = Self {
        r: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
        t: [0.0; 3],
    };

    /// `self` after `inner`: p ↦ self(inner(p)).
    pub(super) fn after(self, inner: Self) -> Self {
        Self {
            r: std::array::from_fn(|i| {
                std::array::from_fn(|j| (0..3).map(|k| self.r[i][k] * inner.r[k][j]).sum())
            }),
            t: self.apply(inner.t),
        }
    }

    pub(super) fn rotate(self, v: Vec3) -> Vec3 {
        self.r
            .map(|row| row[0] * v[0] + row[1] * v[1] + row[2] * v[2])
    }

    pub(super) fn apply(self, p: Vec3) -> Vec3 {
        add(self.rotate(p), self.t)
    }

    /// The inverse; R is a rotation, so its inverse is its transpose.
    pub(super) fn inverse(self) -> Self {
        let r: [[f32; 3]; 3] = std::array::from_fn(|i| std::array::from_fn(|j| self.r[j][i]));
        let back = Self { r, t: [0.0; 3] };
        Self {
            r,
            t: back.rotate(self.t).map(|c| -c),
        }
    }

    /// The 4 × 4 matrix, column by column, as glTF stores matrices.
    pub(super) fn column_major(self) -> [f32; 16] {
        let [r0, r1, r2] = self.r;
        let [x, y, z] = self.t;
        [
            r0[0], r1[0], r2[0], 0.0, r0[1], r1[1], r2[1], 0.0, r0[2], r1[2], r2[2], 0.0, x, y, z,
            1.0,
        ]
    }

    /// The rotation as a unit quaternion, glTF order X, Y, Z, W (the
    /// matrix of spec 5.8 read backwards).
    pub(super) fn quaternion(self) -> [f32; 4] {
        let [[a, b, c], [d, e, f], [g, h, i]] = self.r;
        let trace = a + e + i;
        let q = if trace > 0.0 {
            let s = (trace + 1.0).sqrt() * 2.0;
            [(h - f) / s, (c - g) / s, (d - b) / s, s / 4.0]
        } else if a > e && a > i {
            let s = (1.0 + a - e - i).sqrt() * 2.0;
            [s / 4.0, (b + d) / s, (c + g) / s, (h - f) / s]
        } else if e > i {
            let s = (1.0 + e - a - i).sqrt() * 2.0;
            [(b + d) / s, s / 4.0, (f + h) / s, (c - g) / s]
        } else {
            let s = (1.0 + i - a - e).sqrt() * 2.0;
            [(c + g) / s, (f + h) / s, s / 4.0, (d - b) / s]
        };
        normalize4(q)
    }

    /// The rotation matrix of a unit quaternion X, Y, Z, W (spec 5.8).
    pub(super) fn from_quaternion([x, y, z, w]: [f32; 4], t: Vec3) -> Self {
        Self {
            r: [
                [
                    1.0 - 2.0 * (y * y + z * z),
                    2.0 * (x * y - z * w),
                    2.0 * (x * z + y * w),
                ],
                [
                    2.0 * (x * y + z * w),
                    1.0 - 2.0 * (x * x + z * z),
                    2.0 * (y * z - x * w),
                ],
                [
                    2.0 * (x * z - y * w),
                    2.0 * (y * z + x * w),
                    1.0 - 2.0 * (x * x + y * y),
                ],
            ],
            t,
        }
    }
}

/// Whether `r` is a rotation: its rows are unit length and at right
/// angles, and it does not mirror.
fn is_rotation(r: [[f32; 3]; 3]) -> bool {
    let rigid = Rigid { r, t: [0.0; 3] };
    let product = rigid.after(rigid.inverse());
    let close = (0..3).all(|i| {
        (0..3).all(|j| {
            let want = if i == j { 1.0 } else { 0.0 };
            (product.r[i][j] - want).abs() < 1e-3
        })
    });
    let [[a, b, c], [d, e, f], [g, h, i]] = r;
    let det = a * (e * i - f * h) - b * (d * i - f * g) + c * (d * h - e * g);
    close && det > 0.0
}

/// The bones as nodes, with each bone's placement.
pub(super) struct Skeleton {
    /// The node of each bone, in bone order.
    pub(super) nodes: Vec<json::Index<json::Node>>,
    /// The nodes of the root bones.
    pub(super) roots: Vec<json::Index<json::Node>>,
    /// Each bone's attachment, scaled (spec 5.4).
    pub(super) local: Vec<Rigid>,
    /// Each bone's place in the rest pose, scaled: W = W(parent) · A
    /// (spec 5.8, with every motion transform the identity).
    pub(super) rest: Vec<Rigid>,
}

impl ActorWriter<'_> {
    /// One node per bone (spec 5.4), its attachment as rotation and
    /// translation (spec 5.8).
    pub(super) fn skeleton(&mut self) -> Result<Skeleton, String> {
        let mut skeleton = Skeleton {
            nodes: Vec::new(),
            roots: Vec::new(),
            local: Vec::new(),
            rest: Vec::new(),
        };
        let mut bent = 0usize;
        for bone in &self.body.bones {
            let local = self.attachment(&bone.attachment, &mut bent);
            let parent = bone.parent.map(usize::from);
            let parent_rest = match parent {
                None => Rigid::IDENTITY,
                // Spec 5.4: a parent always comes before its children; the
                // reader checks that.
                Some(p) => *skeleton
                    .rest
                    .get(p)
                    .ok_or("a bone's parent comes after it")?,
            };
            let node = self.glb.root.push(json::Node {
                name: Some(bone.name.clone()),
                rotation: Some(json::scene::UnitQuaternion(local.quaternion())),
                translation: Some(local.t),
                ..empty_node()
            });
            match parent.and_then(|p| skeleton.nodes.get(p)) {
                Some(&p) => {
                    if let Some(n) = self.glb.root.nodes.get_mut(p.value()) {
                        n.children.get_or_insert_with(Vec::new).push(node);
                    }
                }
                None => skeleton.roots.push(node),
            }
            skeleton.nodes.push(node);
            skeleton.local.push(local);
            skeleton.rest.push(parent_rest.after(local));
        }
        if bent > 0 {
            self.notes.warnings.push(format!(
                "{bent} bone attachments are not pure rotations; written as the nearest rotation"
            ));
        }
        Ok(skeleton)
    }

    /// A bone attachment, scaled; one that is not a rotation is replaced by
    /// the nearest rotation, since glTF bones can only turn (FN-005: all
    /// sample attachments are rotations).
    fn attachment(&self, a: &Transform, bent: &mut usize) -> Rigid {
        let t = a.translation.map(|c| c * self.scale);
        let rigid = Rigid { r: a.rotation, t };
        if is_rotation(a.rotation) {
            return rigid;
        }
        *bent = bent.saturating_add(1);
        Rigid::from_quaternion(rigid.quaternion(), t)
    }

    /// The skin: every bone is a joint, and its inverse bind matrix undoes
    /// its rest placement.
    pub(super) fn skin(&mut self, skeleton: &Skeleton) -> json::Index<json::Skin> {
        let matrices: Vec<f32> = skeleton
            .rest
            .iter()
            .flat_map(|w| w.inverse().column_major())
            .collect();
        let inverse = self.glb.accessor(
            &matrices,
            skeleton.rest.len(),
            json::accessor::Type::Mat4,
            None,
            None,
        );
        self.glb.root.push(json::Skin {
            extensions: None,
            extras: None,
            inverse_bind_matrices: Some(inverse),
            joints: skeleton.nodes.clone(),
            name: Some("skeleton".to_owned()),
            // A common root only exists with one root bone.
            skeleton: match skeleton.roots.as_slice() {
                [root] => Some(*root),
                _ => None,
            },
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: &[f32], b: &[f32]) -> bool {
        a.iter().zip(b).all(|(x, y)| (x - y).abs() < 1e-5)
    }

    #[test]
    fn quaternions_and_matrices_agree() {
        let turns = [
            [0.0, 0.0, 0.0, 1.0],
            normalize4([0.3, -0.2, 0.9, 0.1]),
            normalize4([1.0, 0.0, 0.0, 0.0]),
            normalize4([0.0, 1.0, 0.0, 0.01]),
            normalize4([0.0, 0.0, 1.0, 0.01]),
        ];
        for q in turns {
            let m = Rigid::from_quaternion(q, [1.0, 2.0, 3.0]);
            assert!(is_rotation(m.r));
            let back = m.quaternion();
            let same = close(&back, &q) || close(&back, &q.map(|c| -c));
            assert!(same, "{q:?} -> {back:?}");
            let round = m.after(m.inverse());
            assert!(close(
                round.r.as_flattened(),
                Rigid::IDENTITY.r.as_flattened()
            ));
            assert!(close(&round.t, &[0.0; 3]));
        }
    }

    #[test]
    fn composition_applies_the_inner_transform_first() {
        // A quarter turn about Z (spec 5.8: counter-clockwise seen from +Z).
        let s = std::f32::consts::FRAC_1_SQRT_2;
        let turn = Rigid::from_quaternion([0.0, 0.0, s, s], [0.0; 3]);
        assert!(close(&turn.apply([1.0, 0.0, 0.0]), &[0.0, 1.0, 0.0]));
        let shift = Rigid {
            t: [1.0, 0.0, 0.0],
            ..Rigid::IDENTITY
        };
        assert!(close(&turn.after(shift).apply([0.0; 3]), &[0.0, 1.0, 0.0]));
        assert!(close(&shift.after(turn).apply([0.0; 3]), &[1.0, 0.0, 0.0]));
        let m = turn.after(shift).column_major();
        assert!(close(&m[12..15], &[0.0, 1.0, 0.0]));
        assert!(close(&m[0..4], &[0.0, 1.0, 0.0, 0.0]));
    }

    #[test]
    fn mirrors_and_stretches_are_not_rotations() {
        assert!(!is_rotation([
            [-1.0, 0.0, 0.0],
            [0.0, 1.0, 0.0],
            [0.0, 0.0, 1.0]
        ]));
        assert!(!is_rotation([
            [2.0, 0.0, 0.0],
            [0.0, 1.0, 0.0],
            [0.0, 0.0, 1.0]
        ]));
    }
}
