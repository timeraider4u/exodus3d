//! Builds small levels in memory: solid boxes as world or as models.

#![allow(
    dead_code,
    unreachable_pub,
    reason = "each test file uses a different part of this module"
)]

use physics::glam::Vec3;
use scene::{Level, Mesh, Node, Primitive, Scene, Transform};
use serde_json::json;

/// The 12 triangles of a box with corners `lo` and `hi`.
pub fn cuboid(lo: Vec3, hi: Vec3) -> Primitive {
    let corner = |i: usize| {
        [
            if i & 1 == 0 { lo.x } else { hi.x },
            if i & 2 == 0 { lo.y } else { hi.y },
            if i & 4 == 0 { lo.z } else { hi.z },
        ]
    };
    let positions: Vec<[f32; 3]> = (0..8).map(corner).collect();
    let quads = [
        [0, 2, 3, 1],
        [4, 5, 7, 6],
        [0, 1, 5, 4],
        [2, 6, 7, 3],
        [0, 4, 6, 2],
        [1, 3, 7, 5],
    ];
    let indices = quads
        .iter()
        .flat_map(|[a, b, c, d]| [*a, *b, *c, *a, *c, *d])
        .collect();
    Primitive {
        normals: vec![[0.0, 1.0, 0.0]; 8],
        uvs: vec![[0.0; 2]; 8],
        positions,
        indices,
        min: lo,
        max: hi,
        ..Primitive::default()
    }
}

/// A ramp rising along +x from `lo` (its low edge) to `hi` (its top edge).
pub fn ramp(lo: Vec3, hi: Vec3) -> Primitive {
    let positions = vec![
        [lo.x, lo.y, lo.z],
        [lo.x, lo.y, hi.z],
        [hi.x, lo.y, lo.z],
        [hi.x, lo.y, hi.z],
        [hi.x, hi.y, lo.z],
        [hi.x, hi.y, hi.z],
    ];
    let indices = vec![
        0, 1, 5, 0, 5, 4, // slope
        2, 4, 5, 2, 5, 3, // back
        0, 2, 3, 0, 3, 1, // bottom
        0, 4, 2, 1, 3, 5, // sides
    ];
    Primitive {
        normals: vec![[0.0, 1.0, 0.0]; 6],
        uvs: vec![[0.0; 2]; 6],
        positions,
        indices,
        min: lo,
        max: hi,
        ..Primitive::default()
    }
}

/// Builds a level node by node.
#[derive(Default)]
pub struct LevelBuilder {
    scene: Scene,
}

impl LevelBuilder {
    fn node(
        &mut self,
        name: &str,
        mesh: Option<Vec<Primitive>>,
        at: Vec3,
        model: Option<u32>,
    ) -> usize {
        let mesh = mesh.map(|primitives| {
            self.scene.meshes.push(Mesh {
                name: None,
                primitives,
            });
            self.scene.meshes.len() - 1
        });
        self.scene.nodes.push(Node {
            name: Some(name.to_owned()),
            transform: Transform::from_translation(at),
            parent: None,
            children: Vec::new(),
            mesh,
            skin: None,
            light: None,
            extras: model.map(|m| json!({ "model": m })),
        });
        let index = self.scene.nodes.len() - 1;
        self.scene.roots.push(index);
        index
    }

    /// Solid boxes in the static world (model 0).
    pub fn world(mut self, boxes: &[(Vec3, Vec3)]) -> Self {
        let parts = boxes.iter().map(|&(lo, hi)| cuboid(lo, hi)).collect();
        self.node("world", Some(parts), Vec3::ZERO, Some(0));
        self
    }

    /// Ramps in the static world, with a floor.
    pub fn ramps(mut self, ramps: &[(Vec3, Vec3)]) -> Self {
        let (lo, hi) = floor();
        let mut parts = vec![cuboid(lo, hi)];
        parts.extend(ramps.iter().map(|&(lo, hi)| ramp(lo, hi)));
        self.node("world", Some(parts), Vec3::ZERO, Some(0));
        self
    }

    /// A moving model whose node sits at `at`; the box is relative to it.
    pub fn model(mut self, number: u32, at: Vec3, lo: Vec3, hi: Vec3) -> Self {
        self.node(
            &format!("model {number}"),
            Some(vec![cuboid(lo, hi)]),
            at,
            Some(number),
        );
        self
    }

    /// A moving model with no mesh.
    pub fn bare_model(mut self, number: u32, at: Vec3) -> Self {
        self.node(&format!("model {number}"), None, at, Some(number));
        self
    }

    /// A box on a child node of the last node added, offset by `offset`.
    pub fn child(mut self, offset: Vec3, lo: Vec3, hi: Vec3) -> Self {
        let parent = self.scene.nodes.len() - 1;
        let child = self.node("child", Some(vec![cuboid(lo, hi)]), offset, None);
        self.scene.roots.pop();
        self.scene.nodes[child].parent = Some(parent);
        self.scene.nodes[parent].children.push(child);
        self
    }

    /// A node outside the shown scene, which must not collide.
    pub fn hidden(mut self, lo: Vec3, hi: Vec3) -> Self {
        self.node("hidden", Some(vec![cuboid(lo, hi)]), Vec3::ZERO, None);
        self.scene.roots.pop();
        self
    }

    pub fn build(self) -> Level {
        Level::new(self.scene)
    }
}

/// A 20 m square floor, 1 m thick, with its top at y = 0.
pub fn floor() -> (Vec3, Vec3) {
    (Vec3::new(-10.0, -1.0, -10.0), Vec3::new(10.0, 0.0, 10.0))
}

pub fn v(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}
