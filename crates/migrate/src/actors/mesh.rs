//! The body as a skinned mesh, with its materials (spec 5.3, 5.4, 5.8).

use std::collections::{BTreeMap, HashMap};

use gltf_json as json;
use json::validation::Checked::Valid;
use legacy_formats::bmp::Bmp;
use legacy_formats::gebm::{Bitmap, Format18};
use legacy_formats::{DecodeNotes, RgbaImage};
use serde_json::json as value;

use super::ActorWriter;
use super::skeleton::Skeleton;
use crate::glb::{pbr_material, raw, texture};
use crate::math::{Vec3, bounds, dot};

/// The vertices of one primitive, one per distinct vertex and normal pair.
#[derive(Default)]
struct Corners {
    positions: Vec<Vec3>,
    normals: Vec<Vec3>,
    uvs: Vec<[f32; 2]>,
    joints: Vec<[u16; 4]>,
    indices: Vec<u32>,
    seen: HashMap<(u16, u16), u32>,
}

impl ActorWriter<'_> {
    /// The highest detail level as one mesh, one primitive per material, or
    /// `None` without triangles.
    pub(super) fn mesh(
        &mut self,
        skeleton: &Skeleton,
    ) -> Result<Option<json::Index<json::Mesh>>, String> {
        let body = self.body;
        let Some(triangles) = body.levels.first().filter(|t| !t.is_empty()) else {
            return Ok(None);
        };
        let mut groups: BTreeMap<u16, Corners> = BTreeMap::new();
        let mut zero_normals = 0usize;
        let mut other_bone = 0usize;
        for t in triangles {
            let corners = groups.entry(t.material).or_default();
            for (&v, &n) in t.vertices.iter().zip(&t.normals) {
                if let Some(&index) = corners.seen.get(&(v, n)) {
                    corners.indices.push(index);
                    continue;
                }
                // The reader checked every index (spec 5.4).
                let vertex = body.vertices.get(usize::from(v)).ok_or("vertex index")?;
                let normal = body.normals.get(usize::from(n)).ok_or("normal index")?;
                let vertex_rest = skeleton.rest.get(usize::from(vertex.bone));
                let normal_rest = skeleton.rest.get(usize::from(normal.bone));
                let (Some(vertex_rest), Some(normal_rest)) = (vertex_rest, normal_rest) else {
                    return Err("a bone index is out of range".to_owned());
                };
                // Spec 5.8: drawn at W(bone) · position; the normal turned by
                // the rotation part of W(its bone).
                let position = vertex_rest.apply(vertex.position.map(|c| c * self.scale));
                let mut direction = normal_rest.rotate(normal.normal);
                let length = dot(direction, direction).sqrt();
                if length > 1e-6 {
                    direction = direction.map(|c| c / length);
                } else {
                    zero_normals = zero_normals.saturating_add(1);
                    direction = [0.0, 0.0, 1.0];
                }
                let index = u32::try_from(corners.positions.len())
                    .map_err(|_| "too many vertices".to_owned())?;
                corners.positions.push(position);
                corners.normals.push(direction);
                // FN-004: v = 0 is the top row, as in glTF.
                corners.uvs.push(vertex.uv);
                // FN-005: the normal follows the same bone in all samples.
                if normal.bone != vertex.bone {
                    other_bone = other_bone.saturating_add(1);
                }
                corners.joints.push([vertex.bone, 0, 0, 0]);
                corners.indices.push(index);
                corners.seen.insert((v, n), index);
            }
        }
        if other_bone > 0 {
            self.notes.warnings.push(format!(
                "{other_bone} corners have a normal on another bone than their vertex; it follows the vertex's bone"
            ));
        }
        if zero_normals > 0 {
            self.notes.warnings.push(format!(
                "{zero_normals} corners have a zero normal; written as +Z"
            ));
        }
        let mut primitives = Vec::new();
        let mut materials = HashMap::new();
        for (material, corners) in &groups {
            let (index, textured) = match materials.get(material) {
                Some(&m) => m,
                None => {
                    let m = self.material(*material)?;
                    materials.insert(*material, m);
                    m
                }
            };
            primitives.push(self.primitive(corners, index, textured));
        }
        Ok(Some(self.glb.root.push(json::Mesh {
            extensions: None,
            extras: None,
            name: Some("body".to_owned()),
            primitives,
            weights: None,
        })))
    }

    fn primitive(
        &mut self,
        corners: &Corners,
        material: json::Index<json::Material>,
        textured: bool,
    ) -> json::mesh::Primitive {
        let vertex = Some(json::buffer::Target::ArrayBuffer);
        let (min, max) = bounds(&corners.positions);
        let count = corners.positions.len();
        let positions = self.glb.accessor(
            corners.positions.as_flattened(),
            count,
            json::accessor::Type::Vec3,
            Some((min.to_vec(), max.to_vec())),
            vertex,
        );
        let normals = self.glb.accessor(
            corners.normals.as_flattened(),
            count,
            json::accessor::Type::Vec3,
            None,
            vertex,
        );
        let uvs = textured.then(|| {
            self.glb.accessor(
                corners.uvs.as_flattened(),
                count,
                json::accessor::Type::Vec2,
                None,
                vertex,
            )
        });
        let joints = self.glb.joints_accessor(&corners.joints);
        // Spec 5.8: each vertex follows exactly one bone.
        let weights: Vec<f32> = (0..count).flat_map(|_| [1.0, 0.0, 0.0, 0.0]).collect();
        let weights = self
            .glb
            .accessor(&weights, count, json::accessor::Type::Vec4, None, vertex);
        let indices = self.glb.index_accessor(&corners.indices);
        let mut attributes = BTreeMap::new();
        attributes.insert(Valid(json::mesh::Semantic::Positions), positions);
        attributes.insert(Valid(json::mesh::Semantic::Normals), normals);
        if let Some(uvs) = uvs {
            attributes.insert(Valid(json::mesh::Semantic::TexCoords(0)), uvs);
        }
        attributes.insert(Valid(json::mesh::Semantic::Joints(0)), joints);
        attributes.insert(Valid(json::mesh::Semantic::Weights(0)), weights);
        json::mesh::Primitive {
            attributes,
            extensions: None,
            extras: None,
            indices: Some(indices),
            material: Some(material),
            // Spec 5.4: counter-clockwise from the front, as in glTF.
            mode: Valid(json::mesh::Mode::Triangles),
            targets: None,
        }
    }

    /// A material record (spec 5.4): its colour ÷ 255 times its bitmap.
    /// Also says whether it has a texture.
    fn material(&mut self, index: u16) -> Result<(json::Index<json::Material>, bool), String> {
        let record = self
            .body
            .materials
            .get(usize::from(index))
            .ok_or("material index")?;
        let texture = if record.has_bitmap {
            match self.body.bitmap(usize::from(index)) {
                Some(bytes) => match decode_bitmap(bytes) {
                    Ok((image, notes)) => {
                        for w in notes.warnings {
                            self.notes
                                .warnings
                                .push(format!("bitmap of material {:?}: {w}", record.name));
                        }
                        Some(texture(&mut self.glb, &image, Some(record.name.clone()))?)
                    }
                    Err(e) => {
                        self.notes.warnings.push(format!(
                            "the bitmap of material {:?} cannot be read, so it is left out: {e}",
                            record.name
                        ));
                        None
                    }
                },
                None => {
                    self.notes.warnings.push(format!(
                        "material {:?} names a bitmap, but \"Bitmaps\" has none for it",
                        record.name
                    ));
                    None
                }
            }
        } else {
            None
        };
        let [r, g, b] = record.color.map(|c| (c / 255.0).clamp(0.0, 1.0));
        let extras = value!({ "material": index });
        let material = self.glb.root.push(json::Material {
            extras: raw(&extras)?,
            ..pbr_material(record.name.clone(), [r, g, b, 1.0], texture)
        });
        Ok((material, texture.is_some()))
    }
}

/// A bitmap member: a native bitmap or a Windows bitmap (spec 5.3).
fn decode_bitmap(bytes: &[u8]) -> Result<(RgbaImage, DecodeNotes), String> {
    if bytes.starts_with(b"BM") {
        let (bmp, notes) = Bmp::parse(bytes).map_err(|e| e.to_string())?;
        Ok((bmp.image, notes))
    } else {
        Bitmap::parse(bytes)
            .and_then(|b| b.to_rgba(Format18::AsSpecified))
            .map_err(|e| e.to_string())
    }
}
