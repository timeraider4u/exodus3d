use glam::{Mat4, Quat, Vec3};

/// A node's placement relative to its parent: scale, then rotation, then
/// translation, as in glTF.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Transform {
    /// Offset from the parent's origin, in metres.
    pub translation: Vec3,
    /// Rotation about the node's origin.
    pub rotation: Quat,
    /// Scale along each axis.
    pub scale: Vec3,
}

impl Transform {
    /// No offset, no rotation, scale 1.
    pub const IDENTITY: Self = Self {
        translation: Vec3::ZERO,
        rotation: Quat::IDENTITY,
        scale: Vec3::ONE,
    };

    /// A transform that only moves.
    #[must_use]
    pub fn from_translation(translation: Vec3) -> Self {
        Self {
            translation,
            ..Self::IDENTITY
        }
    }

    /// The transform as a matrix.
    #[must_use]
    pub fn matrix(&self) -> Mat4 {
        Mat4::from_scale_rotation_translation(self.scale, self.rotation, self.translation)
    }

    /// Splits a matrix into scale, rotation and translation. Shear is lost.
    #[must_use]
    pub fn from_matrix(matrix: Mat4) -> Self {
        let (scale, rotation, translation) = matrix.to_scale_rotation_translation();
        Self {
            translation,
            rotation,
            scale,
        }
    }

    /// Blends from `self` (weight 0) to `other` (weight 1): positions and
    /// scales linearly, rotations along the shorter arc.
    #[must_use]
    pub fn blend(&self, other: &Self, weight: f32) -> Self {
        Self {
            translation: self.translation.lerp(other.translation, weight),
            rotation: self.rotation.slerp(other.rotation, weight),
            scale: self.scale.lerp(other.scale, weight),
        }
    }
}

impl Default for Transform {
    fn default() -> Self {
        Self::IDENTITY
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matrix_round_trip() {
        let t = Transform {
            translation: Vec3::new(1.0, 2.0, 3.0),
            rotation: Quat::from_rotation_y(0.5),
            scale: Vec3::splat(2.0),
        };
        let back = Transform::from_matrix(t.matrix());
        assert!(back.translation.abs_diff_eq(t.translation, 1e-5));
        assert!(back.rotation.abs_diff_eq(t.rotation, 1e-5));
        assert!(back.scale.abs_diff_eq(t.scale, 1e-5));
    }

    #[test]
    fn blend_ends_and_middle() {
        let a = Transform::IDENTITY;
        let b = Transform {
            translation: Vec3::X * 2.0,
            rotation: Quat::from_rotation_z(1.0),
            scale: Vec3::splat(3.0),
        };
        assert_eq!(a.blend(&b, 0.0), a);
        let mid = a.blend(&b, 0.5);
        assert!(mid.translation.abs_diff_eq(Vec3::X, 1e-6));
        assert!(mid.rotation.abs_diff_eq(Quat::from_rotation_z(0.5), 1e-5));
        assert!(mid.scale.abs_diff_eq(Vec3::splat(2.0), 1e-6));
    }
}
