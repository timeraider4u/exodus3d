//! Finding what to draw: culling, light selection and draw order.

use std::cmp::Ordering;

use scene::glam::Mat4;

use super::Renderer;
use crate::camera::Frustum;
use crate::frame::{Frame, FrameStats};
use crate::pipeline::{JOINTS_SIZE, PipelineKey};
use crate::{MAX_LIGHTS_PER_DRAW, lights};

/// One piece to draw, found while walking the frame's items.
pub(super) struct Record {
    pub(super) key: PipelineKey,
    pub(super) model: usize,
    pub(super) mesh: usize,
    pub(super) primitive: usize,
    pub(super) chunk: usize,
    pub(super) material: usize,
    pub(super) draw_block: u32,
    pub(super) joint_block: u32,
    pub(super) distance: f32,
}

impl Renderer {
    /// Walks the items, culls pieces out of view, picks their lights and
    /// fills the per-draw blocks.
    pub(super) fn collect(
        &mut self,
        frame: &Frame<'_>,
        size: (u32, u32),
        stats: &mut FrameStats,
    ) -> Vec<Record> {
        let frustum = Frustum::new(frame.camera.view_projection(size.0, size.1));
        let eye = frame.camera.position();
        self.blocks.draw_data.clear();
        self.blocks.joint_data.clear();
        self.blocks.joint_data.resize(JOINTS_SIZE as usize, 0); // block 0: unused by static draws
        let mut records = Vec::new();
        for item in frame.items {
            let Some(model) = self.models.get(item.model.0).and_then(Option::as_ref) else {
                continue;
            };
            for placement in &model.placements {
                let Some(&node_matrix) = item.nodes.get(placement.node) else {
                    continue;
                };
                let Some(primitives) = model.meshes.get(placement.mesh) else {
                    continue;
                };
                let skin = placement.skin.and_then(|s| model.skins.get(s));
                let (joint_block, skinned_box) = match skin {
                    Some(skin) => {
                        let (block, b) = self.blocks.push_joints(skin, item.nodes);
                        (block, Some(b))
                    }
                    None => (0, None),
                };
                for (p_index, primitive) in primitives.iter().enumerate() {
                    let Some(material) = model.materials.get(primitive.material) else {
                        continue;
                    };
                    let skinned = primitive.skinned && skin.is_some();
                    let key = PipelineKey {
                        blend: material.blend,
                        skinned,
                        double_sided: material.double_sided,
                    };
                    for (c_index, chunk) in primitive.chunks.iter().enumerate() {
                        let (lo, hi) = match (skinned, skinned_box) {
                            (true, Some(b)) => b,
                            _ => scene::transformed_box(&node_matrix, chunk.min, chunk.max),
                        };
                        if !frustum.may_see(lo, hi) {
                            stats.culled += 1;
                            continue;
                        }
                        lights::select(
                            frame.lights,
                            lo,
                            hi,
                            item.world,
                            MAX_LIGHTS_PER_DRAW,
                            &mut self.selected,
                        );
                        let model_matrix = if skinned { Mat4::IDENTITY } else { node_matrix };
                        let draw_block =
                            self.blocks
                                .push_draw(model_matrix, frame.lights, &self.selected);
                        records.push(Record {
                            key,
                            model: item.model.0,
                            mesh: placement.mesh,
                            primitive: p_index,
                            chunk: c_index,
                            material: primitive.material,
                            draw_block,
                            joint_block: if skinned { joint_block } else { 0 },
                            distance: ((lo + hi) * 0.5).distance(eye),
                        });
                    }
                }
            }
        }
        records.sort_by(draw_order);
        records
    }
}

/// Opaque pieces first, grouped by pipeline and material; then blended
/// ones, far to near.
fn draw_order(a: &Record, b: &Record) -> Ordering {
    a.key.blend.cmp(&b.key.blend).then_with(|| {
        if a.key.blend {
            b.distance.total_cmp(&a.distance)
        } else {
            a.key.cmp(&b.key).then(a.material.cmp(&b.material))
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record(blend: bool, skinned: bool, material: usize, distance: f32) -> Record {
        Record {
            key: PipelineKey {
                blend,
                skinned,
                double_sided: false,
            },
            model: 0,
            mesh: 0,
            primitive: 0,
            chunk: 0,
            material,
            draw_block: 0,
            joint_block: 0,
            distance,
        }
    }

    #[test]
    fn opaque_pieces_come_first_then_blended_ones_far_to_near() {
        let mut records = [
            record(true, false, 0, 5.0),
            record(false, true, 1, 1.0),
            record(true, false, 0, 20.0),
            record(false, false, 2, 3.0),
            record(false, false, 1, 9.0),
        ];
        records.sort_by(draw_order);
        let order: Vec<_> = records
            .iter()
            .map(|r| (r.key.blend, r.key.skinned, r.material, r.distance))
            .collect();
        assert_eq!(
            order,
            [
                (false, false, 1, 9.0),
                (false, false, 2, 3.0),
                (false, true, 1, 1.0),
                (true, false, 0, 20.0),
                (true, false, 0, 5.0),
            ]
        );
    }
}
