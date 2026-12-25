//! Collects a level's triangles into one shape for the static world and
//! one per moving model.

use std::collections::BTreeMap;

use scene::glam::{Mat4, Vec3};
use scene::{Level, ModelId, Scene};

/// Triangles in one coordinate frame.
#[derive(Debug, Default, Clone, PartialEq)]
pub(crate) struct Triangles {
    pub(crate) vertices: Vec<Vec3>,
    pub(crate) indices: Vec<[u32; 3]>,
}

impl Triangles {
    fn add(&mut self, scene: &Scene, mesh: usize, matrix: Mat4) {
        let Some(mesh) = scene.meshes.get(mesh) else {
            return;
        };
        for primitive in &mesh.primitives {
            let Ok(base) = u32::try_from(self.vertices.len()) else {
                return;
            };
            self.vertices.extend(
                primitive
                    .positions
                    .iter()
                    .map(|&p| matrix.transform_point3(Vec3::from(p))),
            );
            let (triangles, _) = primitive.indices.as_chunks::<3>();
            self.indices
                .extend(triangles.iter().map(|t| t.map(|i| i.saturating_add(base))));
        }
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.indices.is_empty()
    }
}

/// A moving model's triangles, in the frame of its node.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ModelShape {
    pub(crate) id: ModelId,
    /// The model node's world matrix at rest.
    pub(crate) rest: Mat4,
    pub(crate) triangles: Triangles,
}

/// The static world's triangles in world space, and each moving model's.
///
/// Every mesh in the shown scene belongs to the nearest model node above
/// it (itself included). Meshes under model 0 or under no model are world.
pub(crate) fn level_shapes(level: &Level) -> (Triangles, Vec<ModelShape>) {
    let scene = &level.scene;
    let world = scene.world_matrices();
    let model_of_node: BTreeMap<usize, ModelId> =
        level.models.iter().map(|m| (m.node, m.id)).collect();
    let mut statics = Triangles::default();
    let mut models: BTreeMap<ModelId, ModelShape> = BTreeMap::new();
    for node in shown_nodes(scene) {
        let (Some(n), Some(&matrix)) = (scene.nodes.get(node), world.get(node)) else {
            continue;
        };
        let Some(mesh) = n.mesh else {
            continue;
        };
        match owning_model(scene, node, &model_of_node) {
            Some((id, model_node)) if id.0 != 0 => {
                let rest = world.get(model_node).copied().unwrap_or(Mat4::IDENTITY);
                let shape = models.entry(id).or_insert_with(|| ModelShape {
                    id,
                    rest,
                    triangles: Triangles::default(),
                });
                shape.triangles.add(scene, mesh, rest.inverse() * matrix);
            }
            _ => statics.add(scene, mesh, matrix),
        }
    }
    // Models without triangles still get an entry, so that the game can
    // place them and the walker can ride them without special cases.
    for model in level.moving_models() {
        let rest = world.get(model.node).copied().unwrap_or(Mat4::IDENTITY);
        models.entry(model.id).or_insert_with(|| ModelShape {
            id: model.id,
            rest,
            triangles: Triangles::default(),
        });
    }
    (statics, models.into_values().collect())
}

/// The nodes reachable from the scene's roots, each once.
fn shown_nodes(scene: &Scene) -> Vec<usize> {
    let mut seen = vec![false; scene.nodes.len()];
    let mut stack = scene.roots.clone();
    let mut out = Vec::new();
    while let Some(node) = stack.pop() {
        let Some(flag) = seen.get_mut(node) else {
            continue;
        };
        if std::mem::replace(flag, true) {
            continue;
        }
        out.push(node);
        if let Some(n) = scene.nodes.get(node) {
            stack.extend(&n.children);
        }
    }
    out
}

fn owning_model(
    scene: &Scene,
    mut node: usize,
    models: &BTreeMap<usize, ModelId>,
) -> Option<(ModelId, usize)> {
    for _ in 0..scene.nodes.len() {
        if let Some(&id) = models.get(&node) {
            return Some((id, node));
        }
        node = scene.nodes.get(node)?.parent?;
    }
    None
}
