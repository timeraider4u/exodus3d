//! Checks between the chunks of a compiled level (spec 4.21).
//!
//! After these checks, every stored index and range in a [`Level`] points
//! inside the list it refers to.

use crate::error::invalid;
use crate::{ParseError, ParseResult};

use super::chunk::{self, Offsets};
use super::{Child, Level};

/// Whether `first + count` items fit in a list of `len`.
fn within(first: u32, count: u32, len: usize) -> bool {
    u64::from(first).saturating_add(u64::from(count)) <= len as u64
}

/// Whether `value` is an index into a list of `len`.
fn below(value: u32, len: usize) -> bool {
    (value as usize) < len
}

/// Builds the errors: each names the chunk of the element at fault.
struct Fail<'a>(&'a Offsets);

impl Fail<'_> {
    fn at(&self, kind: i32, what: &str, i: usize, reason: impl Into<String>) -> ParseError {
        invalid(self.0.of(kind), format!("{what} {i}: {}", reason.into()))
    }
}

impl Level {
    /// Checks every index and offset between the chunks (spec 4.21).
    pub(super) fn check(&self, offsets: &Offsets) -> ParseResult<()> {
        let fail = Fail(offsets);
        self.check_faces(&fail)?;
        self.check_lists(&fail)?;
        self.check_textures(&fail)?;
        self.check_tree(&fail)?;
        self.check_visibility(&fail)
    }

    fn check_faces(&self, fail: &Fail<'_>) -> ParseResult<()> {
        for (i, face) in self.faces.iter().enumerate() {
            let err = |reason: String| fail.at(chunk::FACES, "face", i, reason);
            let (first, count) = face.vertices;
            if !within(first, count, self.vertex_indices.len()) {
                return Err(err(format!(
                    "vertices {first}+{count} outside the index list"
                )));
            }
            if !below(face.plane, self.planes.len()) {
                return Err(err(format!("plane {} does not exist", face.plane)));
            }
            if !below(face.surface, self.surfaces.len()) {
                return Err(err(format!("surface {} does not exist", face.surface)));
            }
            if let Some(map) = face.lightmap {
                let styles = face.styles.len().max(1) as u64;
                // Both sides are at most MAX_LIGHTMAP_SIDE and styles at most 4.
                let samples = u64::from(map.width)
                    .saturating_mul(u64::from(map.height))
                    .saturating_mul(3)
                    .saturating_mul(styles);
                let end = u64::from(map.offset)
                    .saturating_add(1)
                    .saturating_add(samples);
                if end > self.light_data.len() as u64 {
                    return Err(err("lightmap outside the light data".to_owned()));
                }
                let format = usize::try_from(map.offset)
                    .ok()
                    .and_then(|o| self.light_data.get(o));
                if format != Some(&1) {
                    return Err(err(format!("lightmap format {format:?}, expected 1")));
                }
            }
        }
        Ok(())
    }

    /// The flat index lists: vertex indices, vertex colours, leaf faces,
    /// leaf sides.
    fn check_lists(&self, fail: &Fail<'_>) -> ParseResult<()> {
        if self.vertex_colors.len() != self.vertex_indices.len() {
            return Err(fail.at(
                chunk::VERTEX_COLORS,
                "vertex colours",
                0,
                format!(
                    "{} colours for {} vertex indices",
                    self.vertex_colors.len(),
                    self.vertex_indices.len()
                ),
            ));
        }
        let bad = |list: &[u32], len: usize| list.iter().position(|v| !below(*v, len));
        if let Some(i) = bad(&self.vertex_indices, self.vertices.len()) {
            let v = self.vertex_indices.get(i).copied().unwrap_or_default();
            return Err(fail.at(
                chunk::VERTEX_INDICES,
                "vertex index",
                i,
                format!("vertex {v} does not exist"),
            ));
        }
        if let Some(i) = bad(&self.leaf_faces, self.faces.len()) {
            let f = self.leaf_faces.get(i).copied().unwrap_or_default();
            return Err(fail.at(
                chunk::LEAF_FACES,
                "leaf face",
                i,
                format!("face {f} does not exist"),
            ));
        }
        if let Some(i) = self
            .leaf_sides
            .iter()
            .position(|(p, _)| !below(*p, self.planes.len()))
        {
            return Err(fail.at(chunk::LEAF_SIDES, "leaf side", i, "plane does not exist"));
        }
        Ok(())
    }

    /// Surfaces, textures and their pixels and palettes (spec 4.7, 4.11).
    fn check_textures(&self, fail: &Fail<'_>) -> ParseResult<()> {
        for (i, s) in self.surfaces.iter().enumerate() {
            if !below(s.texture, self.textures.len()) {
                return Err(fail.at(
                    chunk::SURFACES,
                    "surface",
                    i,
                    format!("texture {} does not exist", s.texture),
                ));
            }
        }
        for (i, t) in self.textures.iter().enumerate() {
            let err = |reason: String| fail.at(chunk::TEXTURES, "texture", i, reason);
            // Four mip levels back to back (spec 4.11).
            let full = u64::from(t.width).saturating_mul(u64::from(t.height));
            let all = full
                .saturating_add(full / 4)
                .saturating_add(full / 16)
                .saturating_add(full / 64);
            if u64::from(t.offset).saturating_add(all) > self.texture_pixels.len() as u64 {
                return Err(err("pixels outside the pixel data".to_owned()));
            }
            if !below(t.palette, self.palettes.len()) {
                return Err(err(format!("palette {} does not exist", t.palette)));
            }
        }
        if let Some(t) = self
            .sky
            .textures
            .iter()
            .flatten()
            .find(|t| !below(**t, self.textures.len()))
        {
            return Err(fail.at(
                chunk::SKY,
                "sky settings",
                0,
                format!("texture {t} does not exist"),
            ));
        }
        Ok(())
    }

    /// Models, render nodes and leaves (spec 4.8, 4.10, 4.15).
    fn check_tree(&self, fail: &Fail<'_>) -> ParseResult<()> {
        if self.models.is_empty() {
            return Err(fail.at(chunk::MODELS, "models", 0, "the world model is missing"));
        }
        for (i, m) in self.models.iter().enumerate() {
            let err = |reason: &str| fail.at(chunk::MODELS, "model", i, reason);
            if !below(m.root_node, self.nodes.len()) && !(m.root_node == 0 && self.nodes.is_empty())
            {
                return Err(err("root node does not exist"));
            }
            if !within(m.faces.0, m.faces.1, self.faces.len()) {
                return Err(err("faces outside the face list"));
            }
            if !within(m.leaves.0, m.leaves.1, self.leaves.len()) {
                return Err(err("leaves outside the leaf list"));
            }
            if !within(m.clusters.0, m.clusters.1, self.clusters.len()) {
                return Err(err("clusters outside the cluster list"));
            }
        }
        for (i, n) in self.nodes.iter().enumerate() {
            let err = |reason: String| fail.at(chunk::NODES, "node", i, reason);
            for c in n.children {
                match c {
                    Child::Node(k) if !below(k, self.nodes.len()) => {
                        return Err(err(format!("child node {k} does not exist")));
                    }
                    Child::Leaf(k) if !below(k, self.leaves.len()) => {
                        return Err(err(format!("child leaf {k} does not exist")));
                    }
                    _ => {}
                }
            }
            if !within(n.faces.0, n.faces.1, self.faces.len()) {
                return Err(err("faces outside the face list".to_owned()));
            }
            if !below(n.plane, self.planes.len()) {
                return Err(err(format!("plane {} does not exist", n.plane)));
            }
        }
        for (i, l) in self.leaves.iter().enumerate() {
            let err = |reason: &str| fail.at(chunk::LEAVES, "leaf", i, reason);
            if !within(l.faces.0, l.faces.1, self.leaf_faces.len()) {
                return Err(err("faces outside the leaf face list"));
            }
            if l.cluster.is_some_and(|c| !below(c, self.clusters.len())) {
                return Err(err("cluster does not exist"));
            }
            if !below(l.area, self.areas.len()) && !(l.area == 0 && self.areas.is_empty()) {
                return Err(err("area does not exist"));
            }
            if !within(l.sides.0, l.sides.1, self.leaf_sides.len()) {
                return Err(err("sides outside the leaf side list"));
            }
        }
        Ok(())
    }

    /// Clusters, visibility rows, areas and area portals (spec 4.13, 4.14).
    fn check_visibility(&self, fail: &Fail<'_>) -> ParseResult<()> {
        // Visibility rows: one bit per cluster of the world model, padded to
        // 4 bytes (spec 4.13).
        let world_clusters = self.models.first().map_or(0, |m| m.clusters.1 as usize);
        let row = world_clusters.div_ceil(8).next_multiple_of(4);
        for (i, c) in self.clusters.iter().enumerate() {
            if let Some(offset) = c
                && (*offset as usize).saturating_add(row) > self.visibility.len()
            {
                return Err(fail.at(
                    chunk::CLUSTERS,
                    "cluster",
                    i,
                    "visibility row outside the data",
                ));
            }
        }
        for (i, (count, first)) in self.areas.iter().enumerate() {
            if !within(*first, *count, self.area_portals.len()) {
                return Err(fail.at(chunk::AREAS, "area", i, "portals outside the portal list"));
            }
        }
        for (i, (model, area)) in self.area_portals.iter().enumerate() {
            if !below(*model, self.models.len()) || !below(*area, self.areas.len()) {
                return Err(fail.at(
                    chunk::AREA_PORTALS,
                    "area portal",
                    i,
                    "model or area does not exist",
                ));
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::super::{Child, Lightmap};
    use super::*;
    use crate::writers;

    type Damage = Box<dyn FnOnce(&mut Level)>;

    fn level() -> Level {
        Level::parse(&writers::level(None)).unwrap()
    }

    /// Checks `level` after `damage` and returns the error text.
    fn reason(damage: impl FnOnce(&mut Level)) -> String {
        let mut level = level();
        damage(&mut level);
        match level.check(&Offsets::default()) {
            Err(ParseError::Invalid { reason, .. }) => reason,
            other => panic!("expected an error, got {other:?}"),
        }
    }

    #[test]
    fn the_sample_level_passes() {
        level().check(&Offsets::default()).unwrap();
    }

    #[test]
    fn every_broken_reference_is_named() {
        let cases: Vec<(&str, Damage)> = vec![
            (
                "vertices 0+9 outside",
                Box::new(|l| l.faces[0].vertices.1 = 9),
            ),
            ("plane 7 does not exist", Box::new(|l| l.faces[0].plane = 7)),
            ("surface 7", Box::new(|l| l.faces[0].surface = 7)),
            (
                "lightmap outside",
                Box::new(|l| l.faces[0].lightmap.as_mut().unwrap().offset = 999),
            ),
            (
                "lightmap format Some(200)",
                Box::new(|l| l.light_data[0] = 200),
            ),
            ("2 colours for 8", Box::new(|l| l.vertex_colors.truncate(2))),
            (
                "vertex 99 does not exist",
                Box::new(|l| l.vertex_indices[3] = 99),
            ),
            ("face 9 does not exist", Box::new(|l| l.leaf_faces[1] = 9)),
            (
                "leaf side 0: plane",
                Box::new(|l| l.leaf_sides.push((9, false))),
            ),
            (
                "texture 4 does not exist",
                Box::new(|l| l.surfaces[1].texture = 4),
            ),
            (
                "pixels outside",
                Box::new(|l| l.textures[0].offset = 10_000),
            ),
            ("palette 3", Box::new(|l| l.textures[0].palette = 3)),
            (
                "sky settings 0: texture 5",
                Box::new(|l| l.sky.textures[2] = Some(5)),
            ),
            ("world model is missing", Box::new(|l| l.models.clear())),
            ("root node", Box::new(|l| l.models[1].root_node = 4)),
            (
                "model 1: faces outside",
                Box::new(|l| l.models[1].faces = (1, 5)),
            ),
            ("leaves outside", Box::new(|l| l.models[0].leaves = (0, 3))),
            (
                "clusters outside",
                Box::new(|l| l.models[0].clusters = (0, 2)),
            ),
            (
                "child node 3",
                Box::new(|l| l.nodes[0].children[0] = Child::Node(3)),
            ),
            (
                "child leaf 3",
                Box::new(|l| l.nodes[0].children[1] = Child::Leaf(3)),
            ),
            (
                "node 0: faces outside",
                Box::new(|l| l.nodes[0].faces = (2, 1)),
            ),
            ("node 0: plane 5", Box::new(|l| l.nodes[0].plane = 5)),
            ("leaf face list", Box::new(|l| l.leaves[0].faces = (1, 2))),
            (
                "cluster does not exist",
                Box::new(|l| l.leaves[0].cluster = Some(4)),
            ),
            ("area does not exist", Box::new(|l| l.leaves[0].area = 6)),
            ("leaf side list", Box::new(|l| l.leaves[0].sides = (0, 1))),
            ("visibility row", Box::new(|l| l.clusters[0] = Some(1))),
            ("portal list", Box::new(|l| l.areas[0] = (1, 0))),
            ("model or area", Box::new(|l| l.area_portals.push((5, 0)))),
        ];
        for (expected, damage) in cases {
            let got = reason(damage);
            assert!(got.contains(expected), "{expected:?} not in {got:?}");
        }
    }

    #[test]
    fn lightmaps_need_room_for_every_style() {
        let got = reason(|l| {
            l.faces[0].styles = vec![0, 1];
            l.faces[0].lightmap = Some(Lightmap {
                offset: 0,
                width: 5,
                height: 5,
            });
        });
        assert!(got.contains("lightmap outside"), "{got}");
    }
}
