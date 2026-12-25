use glam::{Mat4, Vec3};
use serde_json::Value as Json;

use crate::{Animation, Image, Material, Mesh, Transform};

/// One node of the scene tree.
#[derive(Debug, Clone, PartialEq)]
pub struct Node {
    /// The node's name, if it has one (for actors, the bone name).
    pub name: Option<String>,
    /// Placement relative to the parent, at rest.
    pub transform: Transform,
    /// The parent node, or `None` for a root.
    pub parent: Option<usize>,
    /// Child nodes.
    pub children: Vec<usize>,
    /// Index into [`Scene::meshes`].
    pub mesh: Option<usize>,
    /// Index into [`Scene::skins`], for a skinned mesh.
    pub skin: Option<usize>,
    /// Index into [`Scene::lights`].
    pub light: Option<usize>,
    /// The node's `extras`, if any.
    pub extras: Option<Json>,
}

/// The kind of a light.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum LightKind {
    /// Light from a point in all directions.
    Point,
    /// Light from a point in a cone along the node's −Z axis.
    Spot {
        /// Angle from the axis where the light starts to fade, in radians.
        inner_cone: f32,
        /// Angle from the axis where the light ends, in radians.
        outer_cone: f32,
    },
    /// Parallel light along the node's −Z axis.
    Directional,
}

/// A light, from glTF's `KHR_lights_punctual`.
#[derive(Debug, Clone, PartialEq)]
pub struct Light {
    /// The light's name, if it has one.
    pub name: Option<String>,
    /// Linear RGB colour.
    pub color: Vec3,
    /// Candela for point and spot lights, lux for directional lights.
    pub intensity: f32,
    /// Distance in metres beyond which the light has no effect, if set.
    pub range: Option<f32>,
    /// Point, spot or directional.
    pub kind: LightKind,
    /// The light's `extras`, if any.
    pub extras: Option<Json>,
}

/// A light placed in the world by its node.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlacedLight {
    /// Index into [`Scene::lights`].
    pub light: usize,
    /// The node it hangs on.
    pub node: usize,
    /// World position.
    pub position: Vec3,
    /// World direction the light points to (the node's −Z axis).
    pub direction: Vec3,
}

/// The joints of a skinned mesh.
#[derive(Debug, Clone, PartialEq)]
pub struct Skin {
    /// The skin's name, if it has one.
    pub name: Option<String>,
    /// The joint nodes, in the order the mesh's joint indices count them.
    pub joints: Vec<usize>,
    /// For each joint, the matrix from mesh space into the joint's rest
    /// space.
    pub inverse_bind: Vec<Mat4>,
}

/// Everything one `.glb` file describes, as plain data.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Scene {
    /// All nodes; indices are those of the file.
    pub nodes: Vec<Node>,
    /// The nodes at the top of the shown scene.
    pub roots: Vec<usize>,
    /// Meshes.
    pub meshes: Vec<Mesh>,
    /// Materials.
    pub materials: Vec<Material>,
    /// Decoded images.
    pub images: Vec<Image>,
    /// Skins.
    pub skins: Vec<Skin>,
    /// Animations.
    pub animations: Vec<Animation>,
    /// Lights; nodes place them.
    pub lights: Vec<Light>,
    /// The shown scene's `extras`, if any.
    pub extras: Option<Json>,
}

impl Scene {
    /// Each node's world matrix in the rest pose, by node index.
    #[must_use]
    pub fn world_matrices(&self) -> Vec<Mat4> {
        let locals: Vec<Transform> = self.nodes.iter().map(|n| n.transform).collect();
        self.world_matrices_from(&locals)
    }

    /// Each node's world matrix for the given local transforms (one per
    /// node, as a [`Pose`](crate::Pose) holds them). Nodes outside the shown
    /// scene get their own local matrix.
    #[must_use]
    pub fn world_matrices_from(&self, locals: &[Transform]) -> Vec<Mat4> {
        let mut world: Vec<Mat4> = locals.iter().map(Transform::matrix).collect();
        world.resize(self.nodes.len(), Mat4::IDENTITY);
        let mut stack: Vec<(usize, Mat4)> =
            self.roots.iter().map(|&r| (r, Mat4::IDENTITY)).collect();
        let mut visited = vec![false; self.nodes.len()];
        while let Some((index, parent)) = stack.pop() {
            let (Some(node), Some(seen)) = (self.nodes.get(index), visited.get_mut(index)) else {
                continue;
            };
            if std::mem::replace(seen, true) {
                continue; // a node reached twice: the file is not a tree
            }
            let local = locals.get(index).map_or(Mat4::IDENTITY, Transform::matrix);
            let matrix = parent * local;
            world[index] = matrix;
            stack.extend(node.children.iter().map(|&c| (c, matrix)));
        }
        world
    }

    /// Every light that a node in the shown scene places, at rest.
    #[must_use]
    pub fn placed_lights(&self) -> Vec<PlacedLight> {
        let world = self.world_matrices();
        self.nodes
            .iter()
            .zip(&world)
            .enumerate()
            .filter_map(|(node, (n, m))| {
                let light = n.light?;
                Some(PlacedLight {
                    light,
                    node,
                    position: m.transform_point3(Vec3::ZERO),
                    direction: m.transform_vector3(Vec3::NEG_Z).normalize_or_zero(),
                })
            })
            .collect()
    }

    /// The first node with this name.
    #[must_use]
    pub fn node_by_name(&self, name: &str) -> Option<usize> {
        self.nodes
            .iter()
            .position(|n| n.name.as_deref() == Some(name))
    }

    /// The first animation with this name, compared without regard to
    /// letter case (requirement 6.3).
    #[must_use]
    pub fn animation_by_name(&self, name: &str) -> Option<usize> {
        self.animations.iter().position(|a| {
            a.name
                .as_deref()
                .is_some_and(|n| n.eq_ignore_ascii_case(name))
        })
    }

    /// The smallest and largest corner of the box around all meshes in the
    /// rest pose, in world space, or `None` without meshes.
    #[must_use]
    pub fn bounds(&self) -> Option<(Vec3, Vec3)> {
        let world = self.world_matrices();
        let mut out: Option<(Vec3, Vec3)> = None;
        for (node, matrix) in self.nodes.iter().zip(&world) {
            let Some(mesh) = node.mesh.and_then(|m| self.meshes.get(m)) else {
                continue;
            };
            for p in mesh.primitives.iter().flat_map(|p| &p.positions) {
                let w = matrix.transform_point3(Vec3::from(*p));
                out = Some(out.map_or((w, w), |(lo, hi)| (lo.min(w), hi.max(w))));
            }
        }
        out
    }
}
