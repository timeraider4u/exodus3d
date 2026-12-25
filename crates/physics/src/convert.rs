//! Conversions between the engine's math types (glam 0.34) and rapier's
//! (glam 0.33, through `glamx`). The two glam versions are distinct types,
//! so values pass through arrays.

use rapier3d::math::{Pose, Rotation, Vector};
use scene::glam::{Mat4, Quat, Vec3};

pub(crate) fn to_rapier(v: Vec3) -> Vector {
    Vector::from_array(v.to_array())
}

pub(crate) fn from_rapier(v: Vector) -> Vec3 {
    Vec3::from_array(v.to_array())
}

/// A rigid pose from a matrix: rotation and translation; scale is dropped.
pub(crate) fn pose_from_matrix(matrix: Mat4) -> Pose {
    let (_, rotation, translation) = matrix.to_scale_rotation_translation();
    pose(rotation, translation)
}

pub(crate) fn pose(rotation: Quat, translation: Vec3) -> Pose {
    let rotation = Rotation::from_array(rotation.normalize().to_array());
    Pose::from_parts(to_rapier(translation), rotation)
}

pub(crate) fn pose_to_matrix(pose: &Pose) -> Mat4 {
    let rotation = Quat::from_array(pose.rotation.to_array());
    Mat4::from_rotation_translation(rotation, from_rapier(pose.translation))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn poses_round_trip() {
        let rotation = Quat::from_rotation_y(0.7);
        let matrix = Mat4::from_scale_rotation_translation(
            Vec3::splat(2.0),
            rotation,
            Vec3::new(1.0, 2.0, 3.0),
        );
        let back = pose_to_matrix(&pose_from_matrix(matrix));
        let expected = Mat4::from_rotation_translation(rotation, Vec3::new(1.0, 2.0, 3.0));
        assert!(back.abs_diff_eq(expected, 1e-5));
        assert_eq!(from_rapier(to_rapier(Vec3::X)), Vec3::X);
    }
}
