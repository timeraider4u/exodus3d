use glam::Mat4;

use crate::{Animation, Keys, Scene, Transform};

/// A changeable set of node transforms: one actor instance's or one level
/// model's current pose (requirements 6.1–6.4).
///
/// A pose starts at the scene's rest transforms. [`apply`](Self::apply)
/// poses it from an animation; applying a second animation with a weight
/// below 1 blends the two. Single nodes can then be overridden with
/// [`set_local`](Self::set_local) before the matrices are taken.
#[derive(Debug, Clone, PartialEq)]
pub struct Pose {
    locals: Vec<Transform>,
}

impl Pose {
    /// The scene's rest pose.
    #[must_use]
    pub fn rest(scene: &Scene) -> Self {
        Self {
            locals: scene.nodes.iter().map(|n| n.transform).collect(),
        }
    }

    /// Each node's local transform, by node index.
    #[must_use]
    pub fn locals(&self) -> &[Transform] {
        &self.locals
    }

    /// A node's local transform.
    #[must_use]
    pub fn local(&self, node: usize) -> Option<Transform> {
        self.locals.get(node).copied()
    }

    /// Replaces a node's local transform, for example to turn a turret's
    /// top bone on its own. Unknown nodes are ignored.
    pub fn set_local(&mut self, node: usize, transform: Transform) {
        if let Some(local) = self.locals.get_mut(node) {
            *local = transform;
        }
    }

    /// Poses every node the animation drives at `time` (seconds, as the
    /// animation counts them; see [`Animation::wrap_time`]), blended with
    /// the current pose by `weight`: 1 replaces it, 0 leaves it.
    pub fn apply(&mut self, animation: &Animation, time: f32, weight: f32) {
        let weight = weight.clamp(0.0, 1.0);
        for channel in &animation.channels {
            let Some(local) = self.locals.get_mut(channel.node) else {
                continue;
            };
            let mut target = *local;
            let sampled = match &channel.keys {
                Keys::Translation(track) => track.sample(time).map(|v| target.translation = v),
                Keys::Rotation(track) => track.sample(time).map(|v| target.rotation = v),
                Keys::Scale(track) => track.sample(time).map(|v| target.scale = v),
            };
            if sampled.is_some() {
                *local = local.blend(&target, weight);
            }
        }
    }

    /// Each node's world matrix, with `root` placed before the scene's own
    /// root transforms (the instance's position, rotation and scale).
    #[must_use]
    pub fn world_matrices(&self, scene: &Scene, root: Mat4) -> Vec<Mat4> {
        scene
            .world_matrices_from(&self.locals)
            .into_iter()
            .map(|m| root * m)
            .collect()
    }

    /// The matrices a skinned mesh is drawn with: for each joint of the
    /// skin, its world matrix times its inverse bind matrix. `world` comes
    /// from [`world_matrices`](Self::world_matrices).
    #[must_use]
    pub fn joint_matrices(scene: &Scene, skin: usize, world: &[Mat4]) -> Vec<Mat4> {
        let Some(skin) = scene.skins.get(skin) else {
            return Vec::new();
        };
        skin.joints
            .iter()
            .zip(&skin.inverse_bind)
            .map(|(&joint, inverse)| world.get(joint).copied().unwrap_or(Mat4::IDENTITY) * *inverse)
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use glam::{Quat, Vec3};

    use super::*;
    use crate::{Channel, Interpolation, Node, Skin, Track};

    fn node(children: Vec<usize>, parent: Option<usize>) -> Node {
        Node {
            name: None,
            transform: Transform::from_translation(Vec3::X),
            parent,
            children,
            mesh: None,
            skin: None,
            light: None,
            extras: None,
        }
    }

    fn two_bones() -> Scene {
        Scene {
            nodes: vec![node(vec![1], None), node(vec![], Some(0))],
            roots: vec![0],
            skins: vec![Skin {
                name: None,
                joints: vec![0, 1],
                inverse_bind: vec![Mat4::IDENTITY, Mat4::from_translation(-Vec3::X * 2.0)],
            }],
            ..Scene::default()
        }
    }

    fn lift(to: Vec3) -> Animation {
        Animation {
            name: Some("Lift".into()),
            channels: vec![Channel {
                node: 0,
                keys: Keys::Translation(Track {
                    times: vec![0.0, 1.0],
                    values: vec![Vec3::ZERO, to],
                    interpolation: Interpolation::Linear,
                }),
            }],
            start: 0.0,
            end: 1.0,
            extras: None,
        }
    }

    #[test]
    fn rest_pose_world_and_joints() {
        let scene = two_bones();
        let pose = Pose::rest(&scene);
        let world = pose.world_matrices(&scene, Mat4::IDENTITY);
        assert_eq!(world[1].transform_point3(Vec3::ZERO), Vec3::X * 2.0);
        // At rest, joint matrices undo the bind pose: identity here.
        let joints = Pose::joint_matrices(&scene, 0, &world);
        assert!(joints[1].abs_diff_eq(Mat4::IDENTITY, 1e-6));
        assert!(Pose::joint_matrices(&scene, 9, &world).is_empty());
    }

    #[test]
    fn apply_blend_and_override() {
        let scene = two_bones();
        let mut pose = Pose::rest(&scene);
        pose.apply(&lift(Vec3::Y * 2.0), 0.5, 1.0);
        assert_eq!(pose.local(0).unwrap().translation, Vec3::Y);
        pose.apply(&lift(Vec3::ZERO), 1.0, 0.5); // half-way back to zero
        assert_eq!(pose.local(0).unwrap().translation, Vec3::Y * 0.5);

        let turned = Transform {
            rotation: Quat::from_rotation_z(std::f32::consts::FRAC_PI_2),
            ..Transform::IDENTITY
        };
        pose.set_local(0, turned);
        pose.set_local(42, turned); // ignored
        let world = pose.world_matrices(&scene, Mat4::from_translation(Vec3::Z));
        let tip = world[1].transform_point3(Vec3::ZERO);
        assert!(tip.abs_diff_eq(Vec3::new(0.0, 1.0, 1.0), 1e-6), "{tip}");
    }

    #[test]
    fn rotation_and_scale_channels_pose_their_node() {
        let scene = two_bones();
        let mut pose = Pose::rest(&scene);
        let quarter = Quat::from_rotation_z(std::f32::consts::FRAC_PI_2);
        let step = |keys| Channel { node: 1, keys };
        let animation = Animation {
            channels: vec![
                step(Keys::Rotation(Track {
                    times: vec![0.0],
                    values: vec![quarter],
                    interpolation: Interpolation::Step,
                })),
                step(Keys::Scale(Track {
                    times: vec![0.0],
                    values: vec![Vec3::splat(3.0)],
                    interpolation: Interpolation::Step,
                })),
                // A node the scene does not have, and a track with no keys.
                Channel {
                    node: 99,
                    keys: Keys::Scale(Track {
                        times: vec![0.0],
                        values: vec![Vec3::ZERO],
                        interpolation: Interpolation::Step,
                    }),
                },
                step(Keys::Translation(Track {
                    times: Vec::new(),
                    values: Vec::new(),
                    interpolation: Interpolation::Linear,
                })),
            ],
            ..lift(Vec3::ZERO)
        };
        pose.apply(&animation, 0.0, 1.0);
        let local = pose.locals()[1];
        assert!(
            local.rotation.abs_diff_eq(quarter, 1e-6),
            "{}",
            local.rotation
        );
        assert!(
            local.scale.abs_diff_eq(Vec3::splat(3.0), 1e-6),
            "{}",
            local.scale
        );
        assert_eq!(local.translation, scene.nodes[1].transform.translation);
        assert_eq!(pose.locals().len(), scene.nodes.len());
    }
}
